//! The shell's renderer: the world scene, entities from the entity drawing, and the interface on top.

use crate::entity_render::world_blocks::WorldBlocks;
use crate::entity_render::Canvas;
use crate::figures::bed_direction;
use crate::gui::{gui_camera, screens::splash, Pack, Scaled};
use crate::options::Options;
use crate::play::source::{Climates, Source};
use crate::plug::{self, EntityModels, Frame, GuiLayer, Image, PickedUp, Pick, Session, Sight, Span, WorldEvent, WorldFrame};
use crate::render::camera::{Frustum, Viewer};
use crate::render::mat::mul;
use crate::render::particles::Particles;
use crate::render::scene::{Scene, SceneOptions, Stage, Target, View};
use crate::render::source::Sound;
use crate::render::texture_pack::TexturePacks;
use crate::render::Renderer;
use melon_core::entity::Entity;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Height at which a picked up item disappears, from the eyes.
const PICKUP_LIFT: f32 = -0.5;
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// Beta draws no entities in the first two pictures after it starts the land anew: in a new world or dimension, and
/// after a change of the graphics or the distance. With 3D glasses each eye is a picture.
#[derive(Default)]
struct Pause(u8);

impl Pause {
    fn start(&mut self) {
        self.0 = 2;
    }

    /// Whether this picture has no entities.
    fn skips(&mut self) -> bool {
        let skips = self.0 > 0;
        self.0 = self.0.saturating_sub(1);
        skips
    }
}

pub struct Painter {
    surface: Renderer,
    scene: Scene<Renderer>,
    packs: TexturePacks,
    climates: Climates,
    /// Items on their way to whoever took them, by a number of our own.
    taken: HashMap<u32, PickedUp>,
    next_taken: u32,
    pause: Pause,
    /// Render distance of the last picture.
    distance: i32,
    pub wait_for_chunks: bool,
    // SWARM-STUB: only the picture scripts set this.
    /// Particles of each world start from this seed, for scripts that compare pictures.
    pub fixed_seed: Option<i64>,
}

fn scene_options(o: &Options, third_person: bool) -> SceneOptions {
    SceneOptions {
        render_distance: o.render_distance.clamp(0, 3) as u8,
        fancy: o.fancy_graphics,
        smooth: o.ambient_occlusion,
        bobbing: o.view_bobbing,
        third_person,
        anaglyph: o.anaglyph,
    }
}

/// The player as the camera follows him.
pub fn viewer(session: &dyn Session) -> Viewer {
    let v = session.player();
    let base = Viewer {
        pos: v.pos,
        prev_pos: v.prev_pos,
        drawn_from: v.drawn_from,
        yaw: v.angles.yaw,
        prev_yaw: v.angles.prev_yaw,
        pitch: v.angles.pitch,
        prev_pitch: v.angles.prev_pitch,
        health: v.health,
        sleeping: v.sleeping,
        ..Viewer::default()
    };
    let Some(e) = session.player_entity() else { return base };
    let (l, p) = (&e.living, e.player());
    Viewer {
        eye_height: e.y_offset,
        death_time: l.death_time,
        hurt_time: l.hurt_time,
        max_hurt_time: l.max_hurt_time,
        hurt_yaw: l.attacked_yaw,
        walked: e.walked,
        prev_walked: e.prev_walked,
        bob: p.bob,
        prev_bob: p.prev_bob,
        sway: l.camera_pitch,
        prev_sway: l.prev_camera_pitch,
        portal: p.portal.charge,
        prev_portal: p.portal.prev_charge,
        bed: bed_direction(session.world(), p),
        ..base
    }
}

fn to_event(s: Sound) -> WorldEvent {
    let [x, y, z] = s.pos;
    WorldEvent::Sound { name: s.name.into(), x, y, z, volume: s.volume, pitch: s.pitch }
}

fn between(e: &Entity, partial: f32) -> [f64; 3] {
    let mix = |a: f64, b: f64| a + (b - a) * f64::from(partial);
    [mix(e.prev_x, e.x), mix(e.prev_y, e.y), mix(e.prev_z, e.z)]
}

impl Painter {
    /// `dir` holds the texture packs, `options` names the one in use.
    pub fn new(mut surface: Renderer, dir: &Path, options: &Options, seed: i64) -> Self {
        let packs = TexturePacks::new(dir, &options.texture_pack);
        packs.apply(&mut surface);
        surface.set_vsync(false);
        let scene = Scene::new(&mut surface, seed);
        Self {
            surface,
            scene,
            packs,
            climates: Climates::new(0),
            taken: HashMap::new(),
            next_taken: 0,
            pause: Pause::default(),
            distance: options.render_distance,
            wait_for_chunks: false,
            fixed_seed: None,
        }
    }

    fn textures_changed(&mut self) {
        self.scene.textures_changed(&self.surface);
    }

    fn draw_world(&mut self, w: &WorldFrame, options: &Options, models: &mut dyn EntityModels) {
        if std::mem::replace(&mut self.distance, options.render_distance) != options.render_distance {
            self.pause.start();
        }
        let Self { surface, scene, climates, taken, pause, .. } = self;
        let world = w.session.world();
        let source = Source { world, climates };
        let viewer = viewer(w.session);
        let scene_options = scene_options(options, w.camera.third_person);
        let target = w.pick.and_then(|p| match p {
            Pick::Block { x, y, z, .. } => Some(Target { block: [x, y, z], progress: w.dig_progress }),
            Pick::Entity(_) => None,
        });
        let view = View { world: &source, viewer: &viewer, partial: w.partial, options: scene_options, target };
        let eye = viewer.eye(w.partial);

        let maps = scene.color_maps();
        let blocks = WorldBlocks { world: &source, maps: &maps, options: scene_options.mesh() };
        let trailing = scene.particles.trailing_eye();
        let pickups: Vec<_> = scene.particles.pickups().cloned().collect();
        taken.retain(|id, _| pickups.iter().any(|p| p.item == *id));

        scene.wait_for_chunks = self.wait_for_chunks;
        scene.draw(surface, &view, &mut |stage, r| {
            let (projection, look) = r.camera();
            let frustum = Frustum::new(&projection, &look);
            let sees = |b: [f64; 6]| frustum.sees(std::array::from_fn(|i| b[i] - eye[i % 3]));
            let sight = Sight { camera: eye, sees: &sees, world: &source, blocks: &blocks };
            let mut c = Canvas::under(look);
            if stage != Stage::Entities || !pause.skips() {
                models.draw(stage, w, options, &sight, &mut c);
            }
            if stage == Stage::Entities {
                for p in &pickups {
                    let Some((item, by)) = taken.get(&p.item).and_then(|i| Some((i, world.entity(i.by)?))) else { continue };
                    let at = p.position(between(by, w.partial), w.partial);
                    models.picked_up(item, at, w, options, &Sight { camera: trailing, ..sight }, &mut c);
                }
            }
            for (name, image) in models.take_textures() {
                r.set_texture(&name, &image);
            }
            c.present(r, stage == Stage::Entities);
        });
    }

    fn draw_gui(&mut self, frame: &Frame, models: &mut dyn EntityModels) {
        let Self { surface, climates, .. } = self;
        surface.begin_gui();
        for GuiLayer { layer, span } in frame.gui {
            let (w, h) = match span {
                Span::Visible => (frame.size.exact.0 as f32, frame.size.exact.1 as f32),
                Span::Whole => (frame.size.width as f32, frame.size.height as f32),
                Span::Window => (frame.size.window.0 as f32, frame.size.window.1 as f32),
            };
            let (projection, view) = gui_camera(w, h);
            surface.clear_depth();
            surface.set_camera(&projection, &view);
            layer.render(surface, models.normalizes(), |r, figure| {
                let Some(w) = &frame.world else { return };
                let mut c = Canvas::in_space(mul(&view, &figure.matrix), figure.lights);
                models.figure(figure, w, frame.options, &Source { world: w.session.world(), climates }, &mut c);
                c.present(r, false);
            });
        }
    }
}

/// Show the logo while everything else loads.
pub fn show_splash(surface: &mut Renderer, dir: &Path, options: &Options, (width, height): (i32, i32)) {
    TexturePacks::new(dir, &options.texture_pack).apply(surface);
    surface.set_anaglyph(options.anaglyph);
    let size = Scaled::new(options.gui_scale, width, height);
    let (projection, view) = size.camera();
    surface.begin_frame(BLACK);
    surface.begin_gui();
    surface.set_camera(&projection, &view);
    splash(size).render(surface, false, |_, _| {});
    surface.end_frame();
}

impl plug::Renderer for Painter {
    fn finish_chunks(&mut self) {
        self.wait_for_chunks = true;
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.surface.resize(width, height);
    }

    fn world_changed(&mut self) {
        self.scene.world_changed();
        self.pause.start();
        if let Some(seed) = self.fixed_seed {
            self.scene.particles = Particles::new(seed);
        }
        self.taken.clear();
    }

    fn block_changed(&mut self, x: i32, y: i32, z: i32) {
        self.scene.chunks.mark([x, y, z], [x, y, z]);
    }

    fn area_changed(&mut self, min: [i32; 3], max: [i32; 3]) {
        self.scene.chunks.mark(min, max);
    }

    fn reload_chunks(&mut self) {
        self.scene.chunks.clear();
        self.pause.start();
    }

    fn reload_textures(&mut self) {
        self.packs.apply(&mut self.surface);
        self.textures_changed();
    }

    fn tick(&mut self, session: Option<&dyn Session>, options: &Options, out: &mut Vec<WorldEvent>) {
        // Before the animated tiles, which a change of it would put back to the first picture.
        self.surface.set_anaglyph(options.anaglyph);
        let Some(s) = session else { return self.scene.tick_textures(&mut self.surface, None) };
        self.climates.follow(s.world().seed);
        let viewer = viewer(s);
        let source = Source { world: s.world(), climates: &self.climates };
        let view = View { world: &source, viewer: &viewer, partial: 1.0, options: scene_options(options, false), target: None };
        self.scene.tick_textures(&mut self.surface, Some(&view));
        out.extend(self.scene.tick_air(&view).map(to_event));
    }

    fn tick_particles(&mut self, s: &dyn Session, options: &Options, out: &mut Vec<WorldEvent>) {
        let viewer = viewer(s);
        let source = Source { world: s.world(), climates: &self.climates };
        let view = View { world: &source, viewer: &viewer, partial: 1.0, options: scene_options(options, false), target: None };
        out.extend(self.scene.tick_particles(&view).into_iter().map(to_event));
    }

    fn world_event(&mut self, event: &WorldEvent, s: &dyn Session) {
        let source = Source { world: s.world(), climates: &self.climates };
        let fancy = melon_core::block::fancy_leaves();
        match event {
            WorldEvent::Particle { name, pos, motion } => self.scene.particles.spawn(name, *pos, *motion, s.player().pos),
            WorldEvent::BlockHit { x, y, z, face } => self.scene.block_hit(&source, [*x, *y, *z], *face as u8, fancy),
            WorldEvent::Effect { id: 2001, x, y, z, data } => {
                // The effect came before the block went, so the world had this metadata.
                let meta = (*data >> 8) as u8;
                self.scene.block_broken(&source, [*x, *y, *z], (*data as u8, meta, meta), fancy);
            }
            WorldEvent::PickedUp(p) => {
                self.next_taken = self.next_taken.wrapping_add(1);
                self.scene.particles.add_pickup(self.next_taken, p.by as u32, p.at, p.motion, PICKUP_LIFT);
                self.taken.insert(self.next_taken, p.clone());
            }
            _ => {}
        }
    }

    fn draw(&mut self, frame: &Frame, models: &mut dyn EntityModels) {
        let clear = match &frame.world {
            Some(w) => {
                self.climates.follow(w.session.world().seed);
                let viewer = viewer(w.session);
                let source = Source { world: w.session.world(), climates: &self.climates };
                let options = scene_options(frame.options, w.camera.third_person);
                self.scene.clear_color(&View { world: &source, viewer: &viewer, partial: w.partial, options, target: None })
            }
            None => BLACK,
        };
        self.surface.set_anaglyph(frame.options.anaglyph);
        self.surface.begin_frame(clear);
        if let Some(w) = &frame.world {
            self.draw_world(w, frame.options, models);
        }
        self.draw_gui(frame, models);
        self.surface.end_frame();
    }

    fn read_pixels(&mut self) -> Option<Image> {
        Some(self.surface.read_image())
    }

    fn take_chunk_updates(&mut self) -> u32 {
        self.scene.chunks.take_updates()
    }

    fn take_first_land(&mut self) -> Vec<(i32, i32)> {
        self.scene.chunks.take_first_land()
    }

    fn debug_lines(&self) -> [String; 2] {
        let c = self.scene.chunks.counts();
        [
            format!("C: {}/{}. F: {}, O: 0, E: {}", c.drawn, c.all, c.hidden, c.empty),
            format!("P: {}", self.scene.particles.count()),
        ]
    }

    fn packs(&self) -> (Vec<Pack>, usize) {
        let show = |p: &crate::render::texture_pack::TexturePack| Pack {
            name: p.name.clone(),
            lines: p.description.clone(),
            icon: p.icon_name(),
        };
        (self.packs.list().iter().map(show).collect(), self.packs.selected())
    }

    fn refresh_packs(&mut self) {
        self.packs.refresh();
        for pack in self.packs.list() {
            pack.icon_texture(&mut self.surface);
        }
    }

    fn select_pack(&mut self, index: usize) -> Option<String> {
        if !self.packs.select(index, &mut self.surface) {
            return None;
        }
        self.textures_changed();
        Some(self.packs.selected_name().into())
    }

    fn pack_folder(&self) -> Option<PathBuf> {
        Some(self.packs.folder().into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::jar::encode_png;
    use crate::render::texture_pack::tests::stored_zip;

    #[test]
    fn the_logo_at_the_start_comes_from_the_texture_pack() {
        let dir = std::env::temp_dir().join(format!("melon-splash-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("texturepacks")).unwrap();
        let green = Image { width: 2, height: 2, rgba: [0, 200, 0, 255].repeat(4) };
        std::fs::write(dir.join("texturepacks/Green.zip"), stored_zip(&[("title/mojang.png", encode_png(&green))])).unwrap();
        match Renderer::try_offscreen(320, 240) {
            Ok(mut r) => {
                show_splash(&mut r, &dir, &Options { texture_pack: "Green.zip".into(), ..Options::default() }, (320, 240));
                assert_eq!(r.read_image().pixel(160, 120), [0, 200, 0, 255]);
            }
            Err(e) if e.starts_with("No graphics card") => {
                // Written straight to the stream, because the test runner hides what a passing test prints.
                let _ = std::io::Write::write_all(&mut std::io::stderr(), format!("SKIPPED the_logo_at_the_start_comes_from_the_texture_pack: {e}\n").as_bytes());
            }
            Err(e) => panic!("{e}"),
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn two_pictures_without_entities_follow_a_new_start() {
        let mut pause = Pause::default();
        assert!(!pause.skips());
        pause.start();
        assert_eq!([(); 4].map(|()| pause.skips()), [true, true, false, false]);
    }
}
