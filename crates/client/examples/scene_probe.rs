//! Our side of `tools/test_scene_parity.py`: plays a scene script and writes down everything that is drawn.
//! Usage: `scene_probe draws.bin [picture-folder] < script`. The script is explained in `tools/oracle/scene/SceneOracle.java`.
//! With a picture folder, every frame is also rendered on the GPU.

use melon_client::render;
use render::animated::{Animated, Bearings};
use render::batch::{Blend, Fog, PackedVertex, State, Vertex};
use render::block_info as info;
use render::camera::Viewer;
use render::canvas::{Canvas, Channels};
use render::environment::Dimension;
use render::jar::{Archive, Image};
use render::mat::{self, Mat4, IDENTITY};
use render::scene::{environment, Scene, SceneOptions, Stage, Target, View};
use render::snapshot::Cell;
use render::source::{Climate, WorldSource};
use render::tint::ColorMaps;
use render::Renderer;
use std::collections::HashMap;
use std::io::{BufRead, Write};

// ---- the test world, block for block the one in SceneOracle.java ----

const SURFACE: [i32; 18] = [
    0x020, 0x030, 0x040, 0x0c0, 0x120, 0x121, 0x122, 0x140, 0x180, 0x2c0, 0x3c0, 0x4f0, 0x580, 0x590, 0x010, 0x020, 0x020,
    0x020,
];
const PLANTS: [i32; 15] = [
    0x1f1, 0x250, 0x325, 0x2c1, 0x1e0, 0x330, 0x4e0, 0x510, 0x550, 0x370, 0x1f2, 0x4c5, 0x060, 0x412, 0x351,
];
const REACH: i32 = 2;

#[derive(Default)]
struct TestWorld {
    seed: i32,
    base: [i32; 2],
    dimension: i32,
    climate: [f64; 3],
    time: i64,
    weather: [f32; 4],
    flash: i32,
    dim_sky: u8,
    chunks: HashMap<(i32, i32), Vec<Cell>>,
}

impl TestWorld {
    fn hash(&self, x: i32, y: i32, z: i32) -> i32 {
        let mut h = x.wrapping_mul(73856093)
            ^ y.wrapping_mul(19349663)
            ^ z.wrapping_mul(83492791)
            ^ self.seed.wrapping_mul(1000003);
        h ^= (h as u32 >> 13) as i32;
        h = h.wrapping_mul(1540483477);
        h ^ (h as u32 >> 15) as i32
    }

    fn block_at(&self, x: i32, y: i32, z: i32) -> i32 {
        let ground = 44 + (self.hash(x >> 2, 0, z >> 2) & 7);
        let h = self.hash(x, y, z);
        let pick = |list: &[i32], shift: u32| list[(h as u32 >> shift) as usize % list.len()];
        if y == 0 {
            return 0x070;
        }
        if y < ground {
            return 0x010;
        }
        if y == ground {
            return pick(&SURFACE, 1);
        }
        if self.hash(x >> 3, 1, z >> 3) & 3 == 0 && y <= 49 {
            return if self.hash(x >> 3, 2, z >> 3) & 7 == 0 {
                0x0b0
            } else if y == 49 && h & 15 == 0 {
                0x4f0
            } else {
                0x090
            };
        }
        if y == ground + 1 {
            return if h & 7 == 0 { pick(&PLANTS, 4) } else { 0 };
        }
        if y == 56 && h & 31 == 0 { 0x140 } else { 0 }
    }

    fn build(&mut self) {
        self.chunks.clear();
        for cx in self.base[0] - REACH..=self.base[0] + REACH {
            for cz in self.base[1] - REACH..=self.base[1] + REACH {
                let mut cells = vec![Cell::default(); 32768];
                for x in 0..16 {
                    for z in 0..16 {
                        let (wx, wz) = (cx * 16 + x, cz * 16 + z);
                        let top = (1..=60).rev().find(|&y| self.block_at(wx, y, wz) != 0).unwrap_or(0);
                        for y in 0..128 {
                            let b = self.block_at(wx, y, wz);
                            let h = self.hash(wx, y + 500, wz) as u32;
                            let sky = match (self.dimension, y > top) {
                                (-1, _) => 0,
                                (_, true) => 15,
                                _ => (h >> 4) % 15,
                            };
                            let block = if h >> 9 & 3 == 0 { h >> 12 & 15 } else { 0 };
                            cells[(x << 11 | z << 7 | y) as usize] =
                                Cell { id: (b >> 4) as u8, meta: (b & 15) as u8, sky: sky as u8, block: block as u8 };
                        }
                    }
                }
                self.chunks.insert((cx, cz), cells);
            }
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) {
        if let Some(c) = self.chunks.get_mut(&(x >> 4, z >> 4)) {
            let cell = &mut c[((x & 15) << 11 | (z & 15) << 7 | y) as usize];
            (cell.id, cell.meta) = (id, meta);
        }
    }
}

/// Collision heights of the blocks the test world uses.
fn solid_boxes(id: u8, meta: u8) -> Vec<[f64; 6]> {
    let edge = 0.0625;
    vec![match id {
        0 | 6 | 8..=11 | 30 | 31 | 37 | 50 | 51 | 55 | 76 | 78 => return Vec::new(),
        53 => return vec![[0.0, 0.0, 0.0, 0.5, 1.0, 1.0], [0.5, 0.0, 0.0, 1.0, 0.5, 1.0]], // only metadata 1 occurs
        44 => [0.0, 0.0, 0.0, 1.0, 0.5, 1.0],
        65 => match meta {
            2 => [0.0, 0.0, 0.875, 1.0, 1.0, 1.0],
            _ => return Vec::new(),
        },
        81 => [edge, 0.0, edge, 1.0 - edge, 1.0 - edge, 1.0 - edge],
        85 => [0.0, 0.0, 0.0, 1.0, 1.5, 1.0],
        88 => [0.0, 0.0, 0.0, 1.0, 0.875, 1.0],
        _ => [0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
    }]
}

fn outline_box(id: u8, meta: u8) -> [f64; 6] {
    let f = |v: f32| f64::from(v);
    let plant = |r: f32, h: f32| [f(0.5 - r), 0.0, f(0.5 - r), f(0.5 + r), f(h), f(0.5 + r)];
    match id {
        6 | 31 => plant(0.4, 0.8),
        37 => plant(0.2, 0.6),
        44 => [0.0, 0.0, 0.0, 1.0, 0.5, 1.0],
        50 | 76 if meta == 5 => plant(0.1, 0.6),
        55 => [0.0, 0.0, 0.0, 1.0, 0.0625, 1.0],
        60 => [0.0, 0.0, 0.0, 1.0, 0.9375, 1.0],
        65 if meta == 2 => [0.0, 0.0, 0.875, 1.0, 1.0, 1.0],
        78 => [0.0, 0.0, 0.0, 1.0, 0.125, 1.0],
        81 => [0.0625, 0.0, 0.0625, 0.9375, 1.0, 0.9375],
        _ => [0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
    }
}

fn moved(b: [f64; 6], at: [i32; 3]) -> [f64; 6] {
    std::array::from_fn(|i| b[i] + f64::from(at[i % 3]))
}

impl WorldSource for TestWorld {
    fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
        self.chunks.get(&(x >> 4, z >> 4)).map_or(Cell::default(), |c| c[((x & 15) << 11 | (z & 15) << 7 | y) as usize])
    }
    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool {
        self.chunks.contains_key(&(cx, cz))
    }
    fn climate(&self, x: i32, z: i32) -> Climate {
        let step = |v: i32| f64::from(v >> 3 & 7) * 0.03;
        Climate {
            temperature: (self.climate[0] + step(x)).min(1.0),
            humidity: (self.climate[1] + step(z)).min(1.0),
            sky: self.climate[2] + f64::from(x >> 4 & 3) * 0.1,
        }
    }
    fn dimension(&self) -> Dimension {
        Dimension::from_id(self.dimension)
    }
    fn time(&self) -> i64 {
        self.time
    }
    fn rain(&self, partial: f32) -> f32 {
        let [prev, now, ..] = self.weather;
        prev + (now - prev) * partial
    }
    fn thunder(&self, partial: f32) -> f32 {
        let [.., prev, now] = self.weather;
        (prev + (now - prev) * partial) * self.rain(partial)
    }
    fn sky_flash(&self) -> i32 {
        self.flash
    }
    fn sky_dimming(&self) -> u8 {
        self.dim_sky
    }
    fn spawn(&self) -> [i32; 3] {
        [0; 3]
    }
    fn collision_boxes(&self, area: [f64; 6]) -> Vec<[f64; 6]> {
        let mut out = Vec::new();
        for x in area[0].floor() as i32..(area[3] + 1.0).floor() as i32 {
            for z in area[2].floor() as i32..(area[5] + 1.0).floor() as i32 {
                for y in area[1].floor() as i32 - 1..(area[4] + 1.0).floor() as i32 {
                    let c = render::source::cell(self, x, y, z);
                    let boxes = solid_boxes(c.id, c.meta).into_iter().map(|b| moved(b, [x, y, z]));
                    out.extend(boxes.filter(|b| (0..3).all(|i| b[i + 3] > area[i] && b[i] < area[i + 3])));
                }
            }
        }
        out
    }
    fn selection_box(&self, x: i32, y: i32, z: i32) -> [f64; 6] {
        let c = self.cell(x, y, z);
        moved(outline_box(c.id, c.meta), [x, y, z])
    }
    /// A cactus has its full block, though its outline is narrower. A ladder keeps the bounds of the last ladder
    /// something touched; nothing has touched one in a fresh scene.
    fn block_bounds(&self, x: i32, y: i32, z: i32) -> [f64; 6] {
        let c = self.cell(x, y, z);
        if matches!(c.id, 65 | 81) { [0.0, 0.0, 0.0, 1.0, 1.0, 1.0] } else { outline_box(c.id, c.meta) }
    }
    /// Good enough for straight lines through full blocks: fine steps, then the exact face.
    fn ray_hit(&self, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
        let d: [f64; 3] = std::array::from_fn(|i| to[i] - from[i]);
        let mut at = from.map(|v| v.floor() as i32);
        let end = to.map(|v| v.floor() as i32);
        for _ in 0..200 {
            let c = render::source::cell(self, at[0], at[1], at[2]);
            // rays pass through fluids and fire
            if !matches!(c.id, 0 | 51) && info::fluid(c.id).is_none() {
                let b = moved(self.block_bounds(at[0], at[1], at[2]), at);
                let mut best: Option<f64> = None;
                for i in 0..3 {
                    for face in [b[i], b[i + 3]] {
                        let t = (face - from[i]) / d[i];
                        let p: [f64; 3] = std::array::from_fn(|k| from[k] + d[k] * t);
                        let inside = (0..3).all(|k| k == i || (p[k] >= b[k] && p[k] <= b[k + 3]));
                        if (0.0..=1.0).contains(&t) && inside && best.is_none_or(|o| t < o) {
                            best = Some(t);
                        }
                    }
                }
                if let Some(t) = best {
                    return Some(std::array::from_fn(|k| from[k] + d[k] * t));
                }
            }
            if at == end {
                return None;
            }
            let next = |i: usize| {
                let wall = f64::from(at[i]) + if d[i] > 0.0 { 1.0 } else { 0.0 };
                if d[i] == 0.0 { f64::INFINITY } else { (wall - from[i]) / d[i] }
            };
            let axis = (0..3).min_by(|a, b| next(*a).total_cmp(&next(*b)))?;
            at[axis] += if d[axis] > 0.0 { 1 } else { -1 };
        }
        None
    }
}

// ---- recording ----

struct Draw {
    state: String,
    verts: Vec<f32>,
}

struct Recorder {
    size: (u32, u32),
    projection: Mat4,
    view: Mat4,
    fog: Fog,
    channels: Channels,
    /// Projection at each clear.
    projections: Vec<Mat4>,
    draws: Vec<Draw>,
}

impl Recorder {
    fn state(&self, lines: Option<f32>, texture: &str, s: &State) -> String {
        let blend = match s.blend {
            Blend::None => "off",
            Blend::Alpha => "770,771",
            Blend::Additive => "770,1",
            Blend::AddColor => "1,1",
            Blend::Multiply => "774,768",
            Blend::Invert => "775,769",
            Blend::Darken => "0,769",
        };
        let color = |c: [f32; 3]| format!("{:.5} {:.5} {:.5}", c[0], c[1], c[2]);
        let fog = match self.fog {
            Fog::Linear { color: c, start, end } if s.fog => format!("linear {start:.4} {end:.4} {}", color(c)),
            Fog::Exp { color: c, density } if s.fog => format!("exp {density:.4} {}", color(c)),
            _ => "off".into(),
        };
        format!(
            "{} tex={texture} blend={blend} depth={}{} color={} cull={} offset={} alpha={} fog={fog}",
            lines.map_or("triangles".into(), |w| format!("lines {w:.1}")),
            u8::from(s.depth_test),
            u8::from(s.depth_test && s.depth_write),
            match self.channels {
                _ if !s.color_write => "000",
                Channels::All => "111",
                Channels::Red => "100",
                Channels::Cyan => "011",
            },
            u8::from(lines.is_none() && s.cull),
            if s.offset { -3 } else { 0 },
            if s.alpha_ref < 0.0 { "off".into() } else { format!("{:.4}", s.alpha_ref) },
        )
    }

    fn record(&mut self, state: String, transform: &Mat4, tint: [f32; 4], textured: bool, verts: impl Iterator<Item = Vertex>) {
        let m = mat::mul(&self.view, transform);
        if self.draws.last().is_none_or(|d| d.state != state) {
            self.draws.push(Draw { state, verts: Vec::new() });
        }
        let out = &mut self.draws.last_mut().expect("just pushed").verts;
        for v in verts {
            let p = mat::apply(&m, [v.pos[0], v.pos[1], v.pos[2], 1.0]);
            out.extend_from_slice(&p[..3]);
            out.extend(if textured { v.uv } else { [0.0; 2] });
            out.extend((0..4).map(|i| (v.color[i] * tint[i]).clamp(0.0, 1.0)));
        }
    }
}

impl Canvas for Recorder {
    type Mesh = Vec<PackedVertex>;

    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn set_camera(&mut self, projection: &Mat4, view: &Mat4) {
        (self.projection, self.view) = (*projection, *view);
    }
    fn camera(&self) -> (Mat4, Mat4) {
        (self.projection, self.view)
    }
    fn clear_depth(&mut self) {
        self.projections.push(self.projection);
        self.draws.push(Draw { state: "clear".into(), verts: Vec::new() });
    }
    fn set_channels(&mut self, channels: Channels) {
        self.channels = channels;
    }
    fn store(&mut self, quads: &[PackedVertex]) -> Self::Mesh {
        quads.to_vec()
    }
    fn mesh(&mut self, texture: &str, mesh: &Self::Mesh, transform: &Mat4, state: &State) {
        let verts = mesh.chunks_exact(4).flat_map(|q| {
            [[0, 1, 2], [0, 2, 3]]
                .into_iter()
                .filter(|t| q[t[1]].pos != q[t[2]].pos)
                .flatten()
                .map(|i| Vertex { pos: q[i].pos, uv: q[i].uv, color: q[i].color.map(|c| f32::from(c) / 255.0) })
        });
        self.record(self.state(None, texture, state), transform, state.color, true, verts);
    }
    fn set_fog(&mut self, fog: Fog) {
        self.fog = fog;
    }
    fn triangles(&mut self, texture: &str, verts: &[Vertex], transform: &Mat4, state: &State) {
        if !verts.is_empty() {
            self.record(self.state(None, texture, state), transform, state.color, !texture.is_empty(), verts.iter().copied());
        }
    }
    fn lines(&mut self, points: &[([f32; 3], [f32; 4])], width: f32, transform: &Mat4, state: &State) {
        let verts = points.iter().map(|&(pos, color)| Vertex { pos, uv: [0.0; 2], color });
        self.record(self.state(Some(width), "", state), transform, state.color, false, verts);
    }
}

// ---- the script ----

type Args = HashMap<String, String>;

fn nums(args: &Args, key: &str) -> Vec<f64> {
    args.get(key).map_or(Vec::new(), |v| v.split(',').map(|p| p.parse().expect("number")).collect())
}

fn num(args: &Args, key: &str) -> f64 {
    nums(args, key).first().copied().unwrap_or(0.0)
}

fn viewer(args: &Args, w: &TestWorld) -> Viewer {
    let p = nums(args, "pos");
    // keys are p.class.field, with Beta's names
    let f = |name: &str| args.get(&format!("p.{name}")).map_or(0.0f32, |v| v.parse().expect("float"));
    let field = |name: &str| f64::from(f(name));
    let bed = render::source::cell(w, p[3].floor() as i32, p[4].floor() as i32, p[5].floor() as i32);
    Viewer {
        pos: [p[3], p[4], p[5]],
        prev_pos: [p[0], p[1], p[2]],
        drawn_from: nums(args, "drawn").try_into().unwrap_or([p[0], p[1], p[2]]),
        yaw: f("sn.aS"),
        prev_yaw: f("sn.aU"),
        pitch: f("sn.aT"),
        prev_pitch: f("sn.aV"),
        eye_height: if args.contains_key("p.sn.bf") { f("sn.bf") } else { 1.62 },
        health: field("ls.Y") as i32,
        death_time: field("ls.ad") as i32,
        hurt_time: field("ls.aa") as i32,
        max_hurt_time: field("ls.ab") as i32,
        hurt_yaw: f("ls.ac"),
        walked: f("sn.bj"),
        prev_walked: f("sn.bi"),
        bob: f("gs.i"),
        prev_bob: f("gs.h"),
        sway: f("ls.ag"),
        prev_sway: f("ls.af"),
        portal: f("gs.B"),
        prev_portal: f("gs.C"),
        sleeping: field("gs.u") != 0.0,
        bed: (bed.id == 26).then_some(bed.meta),
    }
}

fn matrices(m: &[Mat4]) -> String {
    format!("[{}]", m.iter().flatten().flatten().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(","))
}

struct Player {
    world: TestWorld,
    scene: Option<Scene<Recorder>>,
    gpu: Option<(Renderer, Scene<Renderer>)>,
    maps: [Image; 2],
    icons: [Image; 2],
    target: Option<Target>,
    animated: Option<Animated>,
    args: Args,
}

impl Player {
    fn options(&self) -> SceneOptions {
        let on = |k: &str| num(&self.args, k) != 0.0;
        SceneOptions {
            render_distance: num(&self.args, "distance") as u8,
            fancy: on("fancy"),
            smooth: on("smooth"),
            bobbing: on("bob"),
            third_person: on("third"),
            anaglyph: on("ana"),
        }
    }

    fn weather(&mut self) {
        let a = &self.args;
        self.world.time = num(a, "time") as i64;
        self.world.weather = std::array::from_fn(|i| nums(a, "weather")[i] as f32);
        self.world.flash = num(a, "flash") as i32;
        self.world.dim_sky = num(a, "dim_sky") as u8;
    }

    fn start(&mut self) {
        let a = &self.args;
        self.world = TestWorld {
            seed: num(a, "seed") as i32,
            base: [num(a, "bx") as i32, num(a, "bz") as i32],
            dimension: num(a, "dim") as i32,
            climate: std::array::from_fn(|i| nums(a, "climate")[i]),
            ..TestWorld::default()
        };
        self.weather();
        self.world.build();
        let chance = num(&self.args, "chance") as i64;
        let mut scene = Scene::from_parts(ColorMaps::new(&self.maps[0], &self.maps[1]), self.icons(chance), chance);
        scene.wait_for_chunks = true;
        self.scene = Some(scene);
        self.target = None;
        if let Some((r, scene)) = &mut self.gpu {
            *scene = Scene::new(r, chance);
            scene.wait_for_chunks = true;
        }
    }

    fn icons(&self, chance: i64) -> Animated {
        Animated::new(chance, &self.icons[0], &self.icons[1])
    }

    /// Runs `f` on the recorded scene and, if there is one, on the GPU scene.
    fn both(&mut self, f: impl Fn(&mut dyn Act, &TestWorld, bool)) {
        let fancy = self.options().fancy;
        f(self.scene.as_mut().expect("scene line first"), &self.world, fancy);
        if let Some((_, s)) = &mut self.gpu {
            f(s, &self.world, fancy);
        }
    }

    fn act(&mut self, words: &[&str]) {
        let v: Vec<f64> = words.iter().map(|w| w.parse().unwrap_or(0.0)).collect();
        let block = |i: usize| [v[i] as i32, v[i + 1] as i32, v[i + 2] as i32];
        match words[0] {
            "spawn" => {
                let viewer = viewer(&self.args, &self.world).pos;
                self.both(|s, _, _| s.spawn(words[1], [v[2], v[3], v[4]], [v[5], v[6], v[7]], viewer));
            }
            "break" => self.both(|s, w, fancy| s.broken(w, block(1), v[4] as u8, v[5] as u8, fancy)),
            "hit" => self.both(|s, w, fancy| s.hit(w, block(1), v[4] as u8, fancy)),
            "set" => {
                let [x, y, z] = block(1);
                self.world.set(x, y, z, v[4] as u8, v[5] as u8);
                self.both(|s, _, _| s.mark(block(1)));
            }
            "anaglyph" => drop(self.args.insert("ana".into(), words[1].into())),
            "target" => self.target = (words.len() > 1).then(|| Target { block: block(1), progress: v[4] as f32 }),
            other => panic!("unknown action {other}"),
        }
    }

    fn frame(&mut self, out: &mut impl Write) -> String {
        let look = viewer(&self.args, &self.world);
        let view = View {
            world: &self.world,
            viewer: &look,
            partial: self.args.get("partial").map_or(1.0, |v| v.parse().expect("float")),
            options: self.options(),
            target: self.target,
        };
        let size = nums(&self.args, "size");
        let mut r = Recorder {
            size: (size[0] as u32, size[1] as u32),
            projection: IDENTITY,
            view: IDENTITY,
            fog: Fog::Off,
            channels: Channels::All,
            projections: Vec::new(),
            draws: Vec::new(),
        };
        let scene = self.scene.as_mut().expect("scene line first");
        let clear = scene.clear_color(&view);
        let mut hands = Vec::new();
        scene.draw(&mut r, &view, &mut |stage, r| {
            if stage != Stage::Entities {
                hands.push(r.view);
            }
        });
        let mut list = Vec::new();
        for d in &r.draws {
            list.push(format!("[\"{}\",{}]", d.state, d.verts.len()));
            out.write_all(bytemuck::cast_slice(&d.verts)).expect("write draws");
        }
        if let Some((r, scene)) = &mut self.gpu {
            r.resize(size[0] as u32, size[1] as u32);
            r.set_anaglyph(view.options.anaglyph);
            r.begin_frame(scene.clear_color(&view));
            scene.draw(r, &view, &mut |_, _| {});
            r.end_frame();
        }
        format!(
            "{{\"clear\":[{:?},{:?},{:?}],\"projection\":{},\"hand\":{},\"particles\":\"{}\",\"draws\":[{}]}}",
            clear[0],
            clear[1],
            clear[2],
            matrices(&r.projections.iter().step_by(2).copied().collect::<Vec<_>>()),
            matrices(&hands),
            scene_count(self.scene.as_ref()),
            list.join(",")
        )
    }

    fn tick(&mut self) -> String {
        let look = viewer(&self.args, &self.world);
        let view = View { world: &self.world, viewer: &look, partial: 1.0, options: self.options(), target: self.target };
        if let Some((r, s)) = &mut self.gpu {
            s.tick_textures(r, Some(&view));
            s.tick(&view);
        }
        let sounds = self.scene.as_mut().expect("scene line first").tick(&view);
        let list: Vec<String> = sounds
            .iter()
            .map(|s| format!("[\"{}\",{:?},{:?},{:?},{:?},{:?}]", s.name, s.pos[0], s.pos[1], s.pos[2], s.volume, s.pitch))
            .collect();
        format!("{{\"sounds\":[{}]}}", list.join(","))
    }

    fn textures(&mut self) -> String {
        let look = viewer(&self.args, &self.world);
        let bearings = Bearings {
            player: look.pos,
            yaw: look.yaw,
            spawn: [0; 3],
            sun_angle: environment(&self.world, 1.0).sun_angle(),
            nether: self.world.dimension == -1,
        };
        let mut updates = self.animated.as_mut().expect("textures line first").tick(Some(&bearings));
        if num(&self.args, "ana") != 0.0 {
            // the renderer does this on upload
            updates.iter_mut().for_each(|u| u.pixels = render::anaglyph::mixed(&u.pixels));
        }
        let list: Vec<String> = updates
            .iter()
            .map(|u| {
                let hex: String = u.pixels.rgba.iter().map(|b| format!("{b:02x}")).collect();
                format!("[{},{},{},\"{hex}\"]", u8::from(u.texture != "terrain.png"), u.tile, u.repeat)
            })
            .collect();
        format!("{{\"textures\":[{}]}}", list.join(","))
    }
}

/// Length and Java hash of the bytes the renderer sends for a picture file and for a map-like picture.
fn upload(img: &Image, anaglyph: bool) -> String {
    let sent = if anaglyph { render::anaglyph::mixed(img) } else { img.clone() };
    let hash = sent.rgba.iter().fold(1i32, |h, &b| h.wrapping_mul(31).wrapping_add(i32::from(b as i8)));
    format!("{{\"upload\":[{},{hash},{hash}]}}", sent.rgba.len())
}

fn scene_count(s: Option<&Scene<Recorder>>) -> usize {
    s.map_or(0, |s| s.particles.count())
}

/// The scene actions that do not depend on what is drawn to.
trait Act {
    fn spawn(&mut self, name: &str, pos: [f64; 3], speed: [f64; 3], viewer: [f64; 3]);
    fn broken(&mut self, w: &TestWorld, at: [i32; 3], id: u8, meta: u8, fancy: bool);
    fn hit(&mut self, w: &TestWorld, at: [i32; 3], face: u8, fancy: bool);
    fn mark(&mut self, at: [i32; 3]);
}

impl<C: Canvas> Act for Scene<C> {
    fn spawn(&mut self, name: &str, pos: [f64; 3], speed: [f64; 3], viewer: [f64; 3]) {
        self.particles.spawn(name, pos, speed, viewer);
    }
    fn broken(&mut self, w: &TestWorld, at: [i32; 3], id: u8, meta: u8, fancy: bool) {
        let found = w.cell(at[0], at[1], at[2]).meta;
        self.block_broken(w, at, (id, meta, found), fancy);
    }
    fn hit(&mut self, w: &TestWorld, at: [i32; 3], face: u8, fancy: bool) {
        self.block_hit(w, at, face, fancy);
    }
    fn mark(&mut self, at: [i32; 3]) {
        self.chunks.mark(at, at);
    }
}

fn main() {
    let mut argv = std::env::args().skip(1);
    let path = argv.next().expect("usage: scene_probe draws.bin [picture-folder]");
    let pictures = argv.next();
    let mut out = std::io::BufWriter::new(std::fs::File::create(path).expect("create draws file"));
    let jar = Archive::open_default().expect("Beta jar");
    let image = |name: &str| jar.image(name).expect("image in jar");
    let mut p = Player {
        world: TestWorld::default(),
        scene: None,
        gpu: pictures.as_ref().map(|_| {
            let mut r = Renderer::new_offscreen(640, 480);
            let s = Scene::new(&mut r, 0);
            (r, s)
        }),
        maps: [image("misc/grasscolor.png"), image("misc/foliagecolor.png")],
        icons: [image("gui/items.png"), image("misc/dial.png")],
        target: None,
        animated: None,
        args: Args::new(),
    };
    let mut frames = 0;
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("read script");
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(&verb) = words.first() else { continue };
        if verb == "scene" {
            p.args.clear();
        }
        p.args.extend(words.iter().filter_map(|w| w.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())));
        match verb {
            "scene" => p.start(),
            "view" => p.weather(),
            "tick" => println!("{}", p.tick()),
            "frame" => {
                println!("{}", p.frame(&mut out));
                if let (Some(dir), Some((r, _))) = (&pictures, &mut p.gpu) {
                    r.save_png(&format!("{dir}/{frames:03}.png")).expect("write picture");
                }
                frames += 1;
            }
            "textures" => p.animated = Some(p.icons(num(&p.args, "chance") as i64)),
            "upload" => println!("{}", upload(&image(words[1]), num(&p.args, "ana") != 0.0)),
            "texture" => println!("{}", p.textures()),
            _ => p.act(&words),
        }
    }
    // tells the reader that the file is whole
    out.write_all(b"done").and_then(|()| out.into_inner()?.sync_all()).expect("finish draws file");
}
