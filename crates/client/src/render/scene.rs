//! Draws the world in Beta's order and runs the effects that tick with it.

use super::anaglyph::{self, Eye};
use super::animated::{Animated, Bearings};
use super::batch::{Blend, Fog, Renderer, State};
use super::block_info::Fluid;
use super::block_mesh::{self, Mesher};
use super::camera::{projection, view_distance, Frustum, Viewer};
use super::canvas::{blended, world_state, Canvas, Channels, NO_ALPHA_TEST};
use super::chunks::Chunks;
use super::environment::{Dimension, Environment};
use super::jar::Image;
use super::mat::{mul, Mat, IDENTITY};
use super::particles::{Facing, Particles, Tint};
use super::sky::{draw_clouds, Sky};
use super::snapshot::{ColumnColor, Snapshot};
use super::source::{brightness, cell, fluid_at_eyes, Sound, WorldSource};
use super::tint::ColorMaps;
use super::util::floor;
use super::weather::{self, Splashes};
use std::rc::Rc;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SceneOptions {
    /// 0 far, 1 normal, 2 short, 3 tiny.
    pub render_distance: u8,
    pub fancy: bool,
    pub smooth: bool,
    pub bobbing: bool,
    pub third_person: bool,
    /// Draw one picture per eye for red-cyan glasses. Goes together with `Renderer::set_anaglyph`.
    pub anaglyph: bool,
}

impl Default for SceneOptions {
    fn default() -> Self {
        Self { render_distance: 0, fancy: true, smooth: true, bobbing: true, third_person: false, anaglyph: false }
    }
}

impl SceneOptions {
    /// What blocks drawn outside the terrain need to look the same as in it.
    pub fn mesh(&self) -> block_mesh::Options {
        block_mesh::Options { fancy: self.fancy, smooth: self.smooth, anaglyph: self.anaglyph }
    }
}

/// The block under the crosshair.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Target {
    pub block: [i32; 3],
    /// How far it is dug, 0..1.
    pub progress: f32,
}

/// One frame's input.
#[derive(Copy, Clone)]
pub struct View<'a> {
    pub world: &'a dyn WorldSource,
    pub viewer: &'a Viewer,
    pub partial: f32,
    pub options: SceneOptions,
    pub target: Option<Target>,
}

/// Moments at which the caller draws its own things. The camera is already set.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Entities, tile entities and items being picked up, relative to the viewer's eye.
    Entities,
    /// The held item, moving with the bobbing. First person only; not drawn when the interface is hidden.
    Hand,
    /// Fire, water and in-block overlays. First person only.
    Overlays,
}

/// `C` is what it draws to: `Scene<Renderer>` in the game.
pub struct Scene<C: Canvas> {
    pub chunks: Chunks<C>,
    pub particles: Particles,
    maps: Rc<ColorMaps>,
    sky: Sky,
    splashes: Splashes,
    animated: Animated,
    /// Ticks since the client started.
    ticks: i32,
    /// Light around the viewer, followed slowly: the fog darkens in caves.
    glow: f32,
    prev_glow: f32,
    /// Finish all section meshes before drawing. For tests and screenshots.
    pub wait_for_chunks: bool,
}

/// What a frame looks like before any geometry: used by the renderer and by the parity harness.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Air {
    pub fog_color: [f32; 3],
    pub sky_color: [f32; 3],
    pub fluid: Option<Fluid>,
}

impl Air {
    pub fn new(env: &Environment, view: &View, glow: f32) -> Self {
        let w = view.world;
        let pos = view.viewer.pos;
        let climate = w.climate(floor(pos[0]), floor(pos[2]));
        let sky_color = env.sky_color(climate.sky);
        let fluid = fluid_at_eyes(w, pos);
        let color = match fluid {
            Some(Fluid::Water) => [0.02, 0.02, 0.2],
            Some(Fluid::Lava) => [0.6, 0.1, 0.0],
            None => env.fog_color(climate.sky, view.options.render_distance),
        };
        let mix = |c| if view.options.anaglyph { anaglyph::mix(c) } else { c };
        Self { fog_color: mix(color.map(|c| c * glow)), sky_color: mix(sky_color), fluid }
    }

    /// Fog for the world, or the thicker one the sky fades into.
    pub fn fog(&self, dimension: Dimension, render_distance: u8, for_sky: bool) -> Fog {
        let color = self.fog_color;
        match self.fluid {
            Some(Fluid::Water) => return Fog::Exp { color, density: 0.1 },
            Some(Fluid::Lava) => return Fog::Exp { color, density: 2.0 },
            None => {}
        }
        let far = view_distance(render_distance);
        let (start, end) = if for_sky { (0.0, far * 0.8) } else { (far * 0.25, far) };
        Fog::Linear { color, start: if dimension == Dimension::Nether { 0.0 } else { start }, end }
    }
}

pub fn environment(w: &dyn WorldSource, partial: f32) -> Environment {
    Environment {
        dimension: w.dimension(),
        time: w.time(),
        partial,
        rain: w.rain(partial),
        thunder: w.thunder(partial),
        flash: w.sky_flash(),
    }
}

fn color_maps(r: &Renderer) -> ColorMaps {
    let image = |name: &str| r.image(name).unwrap_or(Image { width: 0, height: 0, rgba: Vec::new() });
    ColorMaps::new(&image("misc/grasscolor.png"), &image("misc/foliagecolor.png"))
}

impl Scene<Renderer> {
    /// Loads colour tables and animated textures. `seed` starts the randomness of effects.
    pub fn new(r: &mut Renderer, seed: i64) -> Self {
        let maps = color_maps(r);
        let builtin = |name: &str| r.builtin_image(name).unwrap_or(Image { width: 0, height: 0, rgba: Vec::new() });
        let animated = Animated::new(seed, &builtin("gui/items.png"), &builtin("misc/dial.png"));
        let mut scene = Self::from_parts(maps, animated, seed);
        // Beta runs each of these once when it registers them. This also covers the jar's placeholder tiles.
        scene.tick_textures(r, None);
        scene
    }

    /// Takes the colour tables of another texture pack.
    pub fn textures_changed(&mut self, r: &Renderer) {
        self.maps = Rc::new(color_maps(r));
    }

    /// Ticks the animated textures. Runs every client tick, with or without a world.
    pub fn tick_textures(&mut self, r: &mut Renderer, view: Option<&View>) {
        let bearings = view.map(|v| Bearings {
            player: v.viewer.pos,
            yaw: v.viewer.yaw,
            spawn: v.world.spawn(),
            sun_angle: environment(v.world, 1.0).sun_angle(),
            nether: v.world.dimension() == Dimension::Nether,
        });
        for u in self.animated.tick(bearings.as_ref()) {
            let (x, y) = (u32::from(u.tile % 16) * 16, u32::from(u.tile / 16) * 16);
            for i in 0..u.repeat * u.repeat {
                r.update_texture(u.texture, x + i % u.repeat * 16, y + i / u.repeat * 16, &u.pixels);
            }
        }
    }
}

impl<C: Canvas> Scene<C> {
    pub fn from_parts(maps: ColorMaps, animated: Animated, seed: i64) -> Self {
        Self {
            chunks: Chunks::default(),
            particles: Particles::new(seed),
            maps: Rc::new(maps),
            sky: Sky::default(),
            splashes: Splashes::default(),
            animated,
            ticks: 0,
            glow: 0.0,
            prev_glow: 0.0,
            wait_for_chunks: false,
        }
    }

    pub fn world_changed(&mut self) {
        self.chunks.clear();
        self.particles.clear();
    }

    /// Biome colours, for blocks drawn outside the chunk meshes.
    pub fn color_maps(&self) -> Rc<ColorMaps> {
        self.maps.clone()
    }

    pub fn ticks(&self) -> i32 {
        self.ticks
    }

    /// One world tick, after the world itself. Returns sounds to play.
    pub fn tick(&mut self, view: &View) -> Vec<Sound> {
        let mut sounds: Vec<Sound> = self.tick_air(view).into_iter().collect();
        sounds.extend(self.tick_particles(view));
        sounds
    }

    /// The part of a tick that Beta runs before the world: light in caves and rain on the ground.
    pub fn tick_air(&mut self, view: &View) -> Option<Sound> {
        let (w, pos) = (view.world, view.viewer.pos);
        self.prev_glow = self.glow;
        let light = brightness(w, floor(pos[0]), floor(pos[1]), floor(pos[2]));
        let lift = (3 - i32::from(view.options.render_distance)) as f32 / 3.0;
        self.glow += (light * (1.0 - lift) + lift - self.glow) * 0.1;
        self.ticks += 1;
        self.splashes.tick(w, pos, self.ticks, view.options.fancy, &mut self.particles)
    }

    /// The part that comes after the world.
    pub fn tick_particles(&mut self, view: &View) -> Vec<Sound> {
        self.particles.tick(view.world, view.viewer.pos);
        self.particles.take_sounds()
    }

    /// Crumbs of a broken block: its id, its metadata, and the metadata that the world had there as it broke.
    pub fn block_broken(&mut self, w: &dyn WorldSource, at: [i32; 3], block: (u8, u8, u8), fancy: bool) {
        self.particles.block_broken(w, Tint { maps: &self.maps, fancy }, at, block);
    }

    /// Crumbs of the block being dug. `face` is 0 bottom, 1 top, 2 north, 3 south, 4 west, 5 east.
    pub fn block_hit(&mut self, w: &dyn WorldSource, at: [i32; 3], face: u8, fancy: bool) {
        self.particles.block_hit(w, Tint { maps: &self.maps, fancy }, at, face);
    }

    /// The colour the frame starts with; pass it to `Renderer::begin_frame`.
    pub fn clear_color(&self, view: &View) -> [f32; 4] {
        let [r, g, b] = self.air(view).fog_color;
        [r, g, b, 0.0]
    }

    fn air(&self, view: &View) -> Air {
        let glow = self.prev_glow + (self.glow - self.prev_glow) * view.partial;
        Air::new(&environment(view.world, view.partial), view, glow)
    }

    /// Draws the world. Call between `begin_frame` and `end_frame`; the depth buffer is left as the hand needs it.
    /// With the anaglyph option everything is drawn once per eye, so `extra` runs twice for each stage.
    pub fn draw(&mut self, r: &mut C, view: &View, extra: &mut dyn FnMut(Stage, &mut C)) {
        if !view.options.anaglyph {
            return self.draw_eye(r, view, None, extra);
        }
        for eye in Eye::BOTH {
            if eye == Eye::Red {
                // the first eye never touched red, so the clear colour is still there
                r.clear_depth();
            }
            r.set_channels(eye.channels());
            self.draw_eye(r, view, Some(eye), extra);
        }
        r.set_channels(Channels::All);
    }

    fn draw_eye(&mut self, r: &mut C, view: &View, side: Option<Eye>, extra: &mut dyn FnMut(Stage, &mut C)) {
        let View { world: w, viewer, partial, options, target } = *view;
        let picture = Mat::identity().translate(side.map_or(0.0, Eye::picture_shift), 0.0, 0.0).0;
        let head = side.map_or(Mat::identity(), |s| Mat::identity().translate(s.view_shift(), 0.0, 0.0));
        let env = environment(w, partial);
        let air = self.air(view);
        let eye = viewer.eye(partial);
        let far = options.render_distance;
        let size = r.size();
        let project = |fov: f32| mul(&picture, &projection(fov, size, far));
        let fov = viewer.fov(partial, air.fluid);
        let hand_proj = project(fov);
        #[cfg(feature = "extras")]
        let fov = crate::extras::world_fov(fov);
        let proj = project(fov);
        let look = viewer.view(head, w, partial, self.ticks, options.bobbing, options.third_person);
        let frustum = Frustum::new(&proj, &look);
        r.set_camera(&proj, &look);

        if far < 2 {
            r.set_fog( air.fog(env.dimension, far, true));
            self.sky.draw(r, &env, air.sky_color, options.anaglyph);
        }
        r.set_fog( air.fog(env.dimension, far, false));

        let mesh = options.mesh();
        self.chunks.enter(eye, &frustum, viewer.pos, far);
        if !self.wait_for_chunks {
            self.chunks.look(eye, &frustum);
        }
        if side != Some(Eye::Red) {
            self.chunks.update(r, w, &self.maps, viewer.pos, far, mesh, self.wait_for_chunks);
        }
        if self.wait_for_chunks {
            self.chunks.look(eye, &frustum);
        }
        self.chunks.draw(r, 0, eye, &world_state());

        extra(Stage::Entities, r);
        r.set_camera(&proj, &look);
        self.particles.draw_footprints(r, w, partial);
        self.particles.draw(r, w, eye, &Facing::new(viewer.yaw, viewer.pitch), partial);

        let submerged = air.fluid == Some(Fluid::Water);
        let marks = target.map(|t| marks(w, &t, mesh, eye));
        let draw_marks = |r: &mut C| {
            if let Some(m) = &marks {
                m.draw(r);
            }
        };
        if submerged {
            draw_marks(r);
        }
        let water = State { cull: false, ..blended(Blend::Alpha) };
        if options.fancy {
            // depth first, so that only the nearest water surface shows
            self.chunks.draw(r, 1, eye, &State { color_write: false, ..water });
        }
        self.chunks.draw(r, 1, eye, &water);
        if !submerged {
            draw_marks(r);
        }
        weather::draw(r, w, viewer.pos, eye, self.ticks, partial, options.fancy);
        let [cloud_x, _, cloud_z] = viewer.moved_eye(partial);
        draw_clouds(r, &env, [cloud_x, eye[1], cloud_z], self.ticks, options.fancy, options.anaglyph);

        r.set_fog( Fog::Off);
        r.clear_depth();
        if !options.third_person && !viewer.sleeping {
            r.set_camera(&hand_proj, &viewer.hand_view(head, partial, options.bobbing));
            extra(Stage::Hand, r);
            r.set_camera(&hand_proj, &head.0);
            extra(Stage::Overlays, r);
        }
    }
}

/// Cracks and outline on the targeted block.
pub struct Marks {
    cracks: Vec<super::batch::Vertex>,
    outline: Vec<([f32; 3], [f32; 4])>,
}

pub fn marks(w: &dyn WorldSource, t: &Target, options: block_mesh::Options, eye: [f64; 3]) -> Marks {
    let [x, y, z] = t.block;
    let id = cell(w, x, y, z).id;
    let mut cracks = Vec::new();
    if t.progress > 0.0 {
        const FIRST_CRACK: i32 = 240;
        const STONE: u8 = 1;
        let around = Snapshot::new(
            t.block,
            [1; 3],
            w.sky_dimming(),
            w.dimension().brightness_table(),
            |x, y, z| w.cell(x, y, z),
            |_, _| ColumnColor::default(),
        );
        let mut mesher = Mesher::new(&around, options, t.block);
        let tile = (FIRST_CRACK + (t.progress * 10.0) as i32) as u8;
        mesher.set_tile(Some(tile));
        if id == 0 {
            mesher.block_as(STONE, 0, x, y, z);
        } else {
            mesher.block(x, y, z);
        }
        let q_at = |q: &[super::batch::PackedVertex]| -> [[f32; 3]; 4] {
            std::array::from_fn(|i| std::array::from_fn(|k| (f64::from(q[i].pos[k]) + (f64::from(t.block[k]) - eye[k])) as f32))
        };
        for q in mesher.out.chunks_exact(4) {
            super::canvas::push_quad(
                &mut cracks,
                q_at(q),
                std::array::from_fn(|i| q[i].uv),
                [1.0; 4],
            );
        }
    }
    let outline = if id == 0 { Vec::new() } else { outline(w.selection_box(x, y, z), eye) };
    Marks { cracks, outline }
}

/// The twelve edges of a box, slightly grown.
fn outline(b: [f64; 6], eye: [f64; 3]) -> Vec<([f32; 3], [f32; 4])> {
    const GROW: f64 = 0.002f32 as f64;
    let at = |corner: [usize; 3]| {
        let p = std::array::from_fn(|i| {
            let v = if corner[i] == 0 { b[i] - GROW } else { b[i + 3] + GROW };
            (v - eye[i]) as f32
        });
        (p, [1.0; 4])
    };
    const RING: [[usize; 2]; 5] = [[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]];
    let mut out = Vec::with_capacity(24);
    for y in 0..2 {
        for pair in RING.windows(2) {
            out.extend(pair.iter().map(|[x, z]| at([*x, y, *z])));
        }
    }
    for [x, z] in &RING[..4] {
        out.extend([at([*x, 0, *z]), at([*x, 1, *z])]);
    }
    out
}

impl Marks {
    pub fn draw(&self, c: &mut impl Canvas) {
        if !self.cracks.is_empty() {
            let state = State { offset: true, color: [1.0, 1.0, 1.0, 0.5], ..blended(Blend::Multiply) };
            c.triangles("terrain.png", &self.cracks, &IDENTITY, &state);
        }
        if !self.outline.is_empty() {
            let state = State {
                depth_write: false,
                alpha_ref: NO_ALPHA_TEST,
                color: [0.0, 0.0, 0.0, 0.4],
                ..blended(Blend::Alpha)
            };
            c.lines(&self.outline, 2.0, &IDENTITY, &state);
        }
    }
}
