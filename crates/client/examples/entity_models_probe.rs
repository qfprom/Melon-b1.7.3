//! Draws the cases of `tools/test_entity_models_parity.py` and prints every vertex as JSON, one line per case.
//! Input lines are `kind key=value ...`.


use melon_client::entity_render::{hand, item, living, objects, text, tiles, Canvas, Font, Span, Surroundings, View};
use melon_client::render::{batch::Blend, jar::Archive, Vertex};
use std::collections::HashMap;
use std::io::BufRead;

struct Args(HashMap<String, String>);

impl Args {
    fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }
    fn text(&self, k: &str) -> Option<String> {
        let mut out = Vec::new();
        let mut it = self.get(k)?.bytes();
        while let Some(b) = it.next() {
            if b == b'%' {
                let hex = [it.next().unwrap(), it.next().unwrap()];
                out.push(u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap());
            } else {
                out.push(b);
            }
        }
        Some(String::from_utf8(out).unwrap())
    }
    fn nums(&self, k: &str) -> Vec<f64> {
        self.get(k).map_or(vec![0.0; 16], |v| v.split(',').map(|n| n.parse().unwrap()).collect())
    }
    fn f(&self, k: &str) -> f32 {
        self.get(k).map_or(0.0, |v| v.parse().unwrap())
    }
    fn i(&self, k: &str) -> i32 {
        self.get(k).map_or(0, |v| v.parse().unwrap())
    }
    fn on(&self, k: &str) -> bool {
        self.get(k) == Some("1")
    }
    /// Parsed as f32 directly: rounding twice through f64 would differ from Beta's floats.
    fn span(&self, k: &str) -> Span<f32> {
        self.get(k).map_or(Span(0.0, 0.0), |v| {
            let (a, b) = v.split_once(',').unwrap();
            Span(a.parse().unwrap(), b.parse().unwrap())
        })
    }
    fn span_i(&self, k: &str) -> Span<i32> {
        let s = self.span(k);
        Span(s.0 as i32, s.1 as i32)
    }
    fn path(&self, k: &str) -> Span<[f64; 3]> {
        let n = self.nums(k);
        Span([n[0], n[1], n[2]], [n[3], n[4], n[5]])
    }
    fn vec3(&self, k: &str) -> [f64; 3] {
        let n = self.nums(k);
        [n[0], n[1], n[2]]
    }
    fn tile(&self) -> [i32; 3] {
        self.vec3("tile").map(|v| v as i32)
    }
    fn stack(&self, k: &str) -> Option<item::Stack> {
        let p: Vec<i32> = self.get(k)?.split(':').map(|n| n.parse().unwrap()).collect();
        Some(item::Stack { id: p[0], damage: p[1], count: p.get(2).copied().unwrap_or(1) })
    }
}

/// The same made-up world as in the oracle.
struct World;

fn hash(x: i32, y: i32, z: i32) -> u32 {
    let h = (x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ z.wrapping_mul(83492791)) as u32;
    h ^ h >> 13
}

impl Surroundings for World {
    fn carries_shadow(&self, x: i32, y: i32, z: i32) -> bool {
        hash(x, y, z) & 3 != 0
    }
    fn light_level(&self, x: i32, y: i32, z: i32) -> i32 {
        (hash(x, y, z) >> 4 & 15) as i32
    }
    fn brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        (hash(x, y, z) >> 8 & 255) as f32 / 255.0
    }
}

/// Marks where each shape was placed; the runner moves the oracle's meshes there.
struct Marker;

impl tiles::BlockMesher for Marker {
    fn mesh(&self, _: [i32; 3], id: i32, _: i32, shape: tiles::MovingShape) -> Vec<Vertex> {
        let (kind, sticky) = match shape {
            tiles::MovingShape::Block => (0.0, false),
            tiles::MovingShape::Head { long_arm: true, sticky } => (1.0, sticky),
            tiles::MovingShape::Head { long_arm: false, sticky } => (2.0, sticky),
            tiles::MovingShape::OpenBase => (3.0, false),
        };
        vec![Vertex { pos: [0.0; 3], uv: [kind, sticky as i32 as f32], color: [id as f32, 0.0, 0.0, 0.0] }]
    }
}

fn mob(a: &Args) -> living::Mob {
    use living::Mob::*;
    match a.get("mob").unwrap() {
        "player" => Player(living::Player {
            name: a.text("name").unwrap_or_default(),
            skin: a.text("skin"),
            sneaking: a.on("sneaking"),
            local: a.on("local"),
            y_offset: a.f("yoff"),
            armor: [0, 1, 2, 3].map(|i| a.stack(&format!("armor{i}"))),
            armor_poses: Default::default(),
            sleeping: a.get("bedyaw").map(|_| living::Sleep { offset: a.vec3("lying").map(|v| v as f32), yaw: a.f("bedyaw") }),
            fishing: a.on("fishing"),
            cape: a.text("cape").map(|texture| living::Cape { texture, pos: a.path("capepos"), bob: a.span("bob"), walked: a.span("walked") }),
        }),
        "generic" => Generic,
        "pig" => Pig { saddled: a.on("saddled") },
        "sheep" => Sheep { wool: a.i("wool") as u8, sheared: a.on("sheared") },
        "cow" => Cow,
        "wolf" => Wolf(living::Wolf {
            sitting: a.on("sitting"),
            angry: a.on("angry"),
            tame: a.on("tame"),
            health: a.i("health"),
            tilt: a.span("tilt"),
            wet: a.on("wet"),
            shake: a.span("shake"),
        }),
        "chicken" => Chicken { flap: a.span("flap"), spread: a.span("spread") },
        "creeper" => Creeper { charged: a.on("charged"), fuse: a.span_i("fuse") },
        "skeleton" => Skeleton,
        "zombie" => Zombie,
        "pigzombie" => PigZombie,
        "giant" => Giant,
        "spider" => Spider,
        "slime" => Slime { size: a.i("size"), squish: a.span("squish") },
        "ghast" => Ghast { firing: a.on("firing"), charge: a.span_i("charge") },
        "squid" => Squid { tilt: a.span("tilt"), spin: a.span("spin"), tentacles: a.span("tentacles") },
        other => panic!("unknown mob {other}"),
    }
}

fn living(a: &Args) -> living::Living {
    living::Living {
        pos: a.path("pos"),
        body_yaw: a.span("body"),
        head_yaw: a.span("head"),
        pitch: a.span("pitch"),
        limb: a.f("limb"),
        limb_speed: a.span("speed"),
        swing: a.span("swing"),
        age: a.i("age"),
        hurt_time: a.i("hurt"),
        death_time: a.i("death"),
        light: a.f("light"),
        riding: a.on("riding"),
        burning: a.on("burning"),
        width: a.f("width"),
        height: a.f("height"),
        feet: a.f("feet"),
        held: a.stack("held"),
        label: a.text("label"),
        mob: mob(a),
    }
}

fn body(a: &Args) -> objects::Body {
    objects::Body {
        pos: a.path("pos"),
        yaw: a.span("yaw"),
        pitch: a.span("pitch"),
        light: a.f("light"),
        burning: a.on("burning"),
        width: a.f("width"),
        height: a.f("height"),
        feet: a.f("feet"),
    }
}

fn rocking(a: &Args) -> objects::Rocking {
    objects::Rocking { time: a.i("rock"), damage: a.i("damage"), direction: a.i("rockdir") }
}

fn draw(kind: &str, a: &Args, font: &Font) -> (Canvas, String) {
    let mut c = Canvas::new();
    c.normalize = a.on("norm");
    let mut extra = String::new();
    let view = View {
        partial: a.f("pt"),
        yaw: a.f("vyaw"),
        pitch: a.f("vpitch"),
        camera: a.vec3("cam"),
        viewer: a.vec3("viewer"),
        shadows: a.on("shadows"),
        third_person: a.on("third"),
    };
    let (c_, v, w) = (&mut c, &view, &World);
    match kind {
        "living" => {
            let e = living(a);
            if let living::Mob::Player(p) = &e.mob {
                // The armour models remember who was drawn before: another player, or this one in the last frame.
                let mut before = e.clone();
                if let (true, living::Mob::Player(other)) = (a.on("other"), &mut before.mob) {
                    other.armor = [0, 1, 2, 3].map(|i| a.stack(&format!("other{i}")));
                    (before.swing, before.riding) = (a.span("otherswing"), a.on("otherriding"));
                }
                debug_assert!(matches!(&before.mob, living::Mob::Player(o) if std::rc::Rc::ptr_eq(&o.armor_poses, &p.armor_poses)));
                living::draw(&mut Canvas::new(), v, w, font, &before);
            }
            living::draw(c_, v, w, font, &e)
        }
        "item" => {
            let e = objects::DroppedItem { body: body(a), stack: a.stack("stack").unwrap(), age: a.i("age"), phase: a.f("phase") };
            objects::dropped_item(c_, v, w, &e)
        }
        "thrown" => objects::thrown_item(c_, v, &body(a), a.i("item")),
        "fireball" => objects::fireball(c_, v, &body(a)),
        "arrow" => objects::arrow(c_, v, &body(a), a.i("shake")),
        "hook" => {
            let swing = a.span("aswing");
            let delta = swing.1 - swing.0;
            let angler = objects::Angler {
                pos: a.path("apos"),
                yaw: a.span("ayaw"),
                pitch: a.span("apitch"),
                body_yaw: a.span("abody"),
                swing: swing.0 + if delta < 0.0 { delta + 1.0 } else { delta } * v.partial,
            };
            objects::fishing_hook(c_, v, &body(a), a.on("angler").then_some(&angler))
        }
        "tnt" => objects::primed_tnt(c_, v, w, &body(a), a.i("fuse")),
        "falling" => objects::falling_block(c_, v, w, &body(a), a.i("id")),
        "boat" => objects::boat(c_, v, w, &body(a), rocking(a)),
        "cart" => {
            use objects::CartKind::*;
            let track = a.get("track").map(|_| {
                let t = a.nums("track");
                objects::Track {
                    here: [t[0], t[1], t[2]],
                    ahead: a.on("ahead").then(|| [t[3], t[4], t[5]]),
                    behind: a.on("behind").then(|| [t[6], t[7], t[8]]),
                }
            });
            let kind = [Empty, Chest, Furnace][a.i("kind") as usize];
            objects::minecart(c_, v, w, &body(a), kind, rocking(a), track.as_ref())
        }
        "painting" => objects::painting(c_, v, w, &body(a), a.i("painting") as usize, a.i("direction")),
        "lightning" => objects::lightning(c_, v, &body(a), a.get("seed").unwrap().parse().unwrap()),
        "sign" => {
            let s = tiles::Sign {
                pos: a.tile(),
                meta: a.i("meta"),
                post: a.i("id") == 63,
                lines: [0, 1, 2, 3].map(|i| a.text(&format!("line{i}")).unwrap_or_default()),
                editing: usize::try_from(a.i("editing")).ok(),
                light: a.f("light"),
            };
            tiles::sign(c_, v, font, &s)
        }
        "spawner" => {
            let spin = a.nums("spin");
            tiles::spawner(c_, v, a.tile(), Span(spin[0], spin[1]), a.f("tileLight"), &living(a))
        }
        "piston" => {
            let p = tiles::MovingPiston {
                pos: a.tile(),
                id: a.i("id"),
                meta: a.i("meta"),
                facing: a.i("facing") as usize,
                extending: a.on("extending"),
                is_piston: a.on("isPiston"),
                progress: a.span("progress"),
            };
            tiles::moving_piston(c_, v, &Marker, &p)
        }
        "hand" => {
            let map = a.text("mapName").map(|name| hand::MapView {
                name,
                markers: a.get("markers").map_or(vec![], |m| {
                    m.split(';')
                        .map(|m| {
                            let n: Vec<i8> = m.split(',').map(|n| n.parse().unwrap()).collect();
                            hand::MapMarker { icon: n[0] as u8, x: n[1], z: n[2], turn: n[3] }
                        })
                        .collect()
                }),
            });
            if let Some(cells) = a.get("mapIn") {
                let cells: Vec<u8> = cells.split(',').map(|n| n.parse().unwrap()).collect();
                extra = format!(",\"mapOut\":{:?}", hand::map_pixels(&cells, a.get("ana").is_some()));
            }
            let h = hand::Hand {
                item: a.stack("held"),
                raised: a.span("raised"),
                swing: a.span("swing"),
                yaw: a.span("head").at(v.partial),
                pitch: a.span("pitch").at(v.partial),
                light: a.f("worldLight"),
                entity_light: a.f("light"),
                skin: "mob/char.png".into(),
                fishing: a.on("fishing"),
                map,
            };
            hand::draw(c_, v.partial, &h, font)
        }
        "overlay" => match a.get("which").unwrap() {
            "fire" => hand::fire_overlay(c_),
            "water" => hand::water_overlay(c_, a.f("light"), a.span("head").1, a.span("pitch").1),
            _ => hand::block_overlay(c_, a.i("tex")),
        },
        "gui" => {
            item::gui_lights(c_);
            item::draw_gui(c_, a.stack("stack").unwrap(), a.i("x"), a.i("y"))
        }
        other => panic!("unknown kind {other}"),
    }
    (c, extra)
}

fn blend(b: Blend) -> &'static str {
    match b {
        Blend::None => "off",
        Blend::Alpha => "770,771",
        Blend::Additive => "770,1",
        Blend::AddColor => "1,1",
        _ => "other",
    }
}

fn main() {
    let jar = Archive::open_default().expect("Beta jar not found");
    let chars = String::from_utf8(jar.read("font.txt").unwrap()).unwrap();
    let mut font = Font::new(&jar.image(text::FONT_SHEET).unwrap(), melon_client::gui::lang::allowed_chars(&chars));
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut parts = line.split(' ');
        let kind = parts.next().unwrap();
        let args = Args(parts.map(|p| p.split_once('=').unwrap()).map(|(k, v)| (k.into(), v.into())).collect());
        font.set_anaglyph(args.get("ana").is_some());
        let (mut c, extra) = draw(kind, &args, &font);
        let (layers, lines) = c.take_layers();
        let on = |b: bool, yes: &'static str, no: &'static str| if b { yes } else { no };
        let mut out: Vec<String> = Vec::new();
        for l in layers.iter().filter(|l| !l.batch.verts.is_empty()) {
            let b = &l.batch;
            let depth = if !b.depth_test { "off" } else { on(l.depth_equal, "equal", "lequal") };
            let state = [
                b.texture.as_str(),
                blend(b.blend),
                depth,
                on(b.depth_write, "write", "nowrite"),
                on(l.alpha_test, "alpha", "noalpha"),
                on(l.cull, "cull", "nocull"),
            ]
            .join("|");
            let v: Vec<f32> = b.verts.iter().flat_map(|v| [&v.pos[..], &v.uv, &v.color].concat()).collect();
            out.push(format!("[{state:?},4,{v:?}]"));
        }
        for l in &lines {
            let v: Vec<f32> = l.points.iter().flat_map(|p| [&p[..], &[0.0, 0.0], &l.color].concat()).collect();
            out.push(format!("[\"line\",3,{v:?}]"));
        }
        println!("{{\"draws\":[{}]{extra}}}", out.join(","));
    }
}
