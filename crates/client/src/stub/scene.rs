//! Draws chunks from the old mesher and the batches of the other parts.

use super::mesher;
use crate::options::Options;
use crate::plug::{Frame, Image, Pick, Renderer, ScaledSize, Session, WorldEvent, WorldFrame};
use crate::render::mat::{self, Mat, IDENTITY};
use crate::render::{Mesh, PackedVertex, Renderer as Surface, State};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const MESHES_PER_FRAME: usize = 2;
const SKY: [f32; 4] = [0.5, 0.7, 1.0, 1.0];

pub struct Scene {
    surface: Surface,
    meshes: HashMap<(i32, i32), Arc<Mesh>>,
    stale: HashSet<(i32, i32)>,
    updates: u32,
}

impl Scene {
    pub fn new(surface: Surface) -> Self {
        Scene { surface, meshes: HashMap::new(), stale: HashSet::new(), updates: 0 }
    }

    fn update_meshes(&mut self, world: &WorldFrame) {
        let chunks = &world.session.world().chunks;
        self.meshes.retain(|key, _| chunks.contains_key(key));
        let near = (world.player.pos[0].floor() as i32 >> 4, world.player.pos[2].floor() as i32 >> 4);
        let mut wanted: Vec<_> =
            chunks.keys().copied().filter(|k| self.stale.contains(k) || !self.meshes.contains_key(k)).collect();
        wanted.sort_by_key(|k| (k.0 - near.0).pow(2) + (k.1 - near.1).pow(2));
        for key in wanted.into_iter().take(MESHES_PER_FRAME) {
            let source = world.session.world();
            let triangles = mesher::mesh_chunk(&chunks[&key], |x, y, z| source.get_block(x, y, z).unwrap_or(0));
            let quads: Vec<PackedVertex> = triangles
                .chunks_exact(6)
                .flat_map(|t| [t[0], t[1], t[2], t[5]])
                .map(|v| PackedVertex {
                    pos: [v.pos[0] - (key.0 * 16) as f32, v.pos[1], v.pos[2] - (key.1 * 16) as f32],
                    uv: v.uv,
                    color: [(v.color[0] * 255.0) as u8, (v.color[1] * 255.0) as u8, (v.color[2] * 255.0) as u8, 255],
                })
                .collect();
            self.meshes.insert(key, self.surface.create_mesh(&quads));
            self.stale.remove(&key);
            self.updates += 1;
        }
    }

    fn draw_world(&mut self, world: &WorldFrame, size: ScaledSize, batches: &[crate::plug::Batch]) {
        let p = &world.player;
        let partial = world.partial;
        let mut eye = [0.0; 3];
        for (i, e) in eye.iter_mut().enumerate() {
            *e = p.prev_pos[i] + (p.pos[i] - p.prev_pos[i]) * partial as f64;
        }
        let yaw = p.angles.prev_yaw + (p.angles.yaw - p.angles.prev_yaw) * partial;
        let pitch = p.angles.prev_pitch + (p.angles.pitch - p.angles.prev_pitch) * partial;
        let back = if world.camera.third_person { -4.0 } else { 0.0 };
        let view = Mat::identity().translate(0.0, 0.0, back).rotate(pitch, 1.0, 0.0, 0.0).rotate(yaw + 180.0, 0.0, 1.0, 0.0);
        let aspect = size.window.0 as f32 / size.window.1 as f32;
        self.surface.set_camera(&mat::perspective(70.0, aspect, 0.05, 512.0), &view.0);

        let state = State { cull: false, ..State::default() };
        for (key, mesh) in &self.meshes {
            let corner = [(key.0 * 16) as f64 - eye[0], -eye[1], (key.1 * 16) as f64 - eye[2]].map(|v| v as f32);
            let place = Mat::identity().translate(corner[0], corner[1], corner[2]);
            self.surface.draw_mesh("terrain.png", mesh, &place.0, &state);
        }
        self.surface.draw_batches(batches);
        if let (Some(Pick::Block { x, y, z, .. }), false) = (world.pick, world.hide_hud) {
            let corner = [x as f64 - eye[0], y as f64 - eye[1], z as f64 - eye[2]].map(|v| v as f32);
            self.surface.draw_lines(&outline(corner), 2.0, &IDENTITY, &State::default());
        }
    }
}

fn outline(corner: [f32; 3]) -> Vec<([f32; 3], [f32; 4])> {
    let at = |bits: usize| {
        let axis = |i: usize| corner[i] + if bits >> i & 1 == 1 { 1.002 } else { -0.002 };
        ([axis(0), axis(1), axis(2)], [0.0, 0.0, 0.0, 0.4])
    };
    let mut lines = Vec::new();
    for from in 0..8 {
        for i in (0..3).filter(|i| from >> i & 1 == 0) {
            lines.push(at(from));
            lines.push(at(from | 1 << i));
        }
    }
    lines
}

impl Renderer for Scene {
    fn resize(&mut self, width: u32, height: u32) {
        self.surface.resize(width, height);
    }

    fn world_changed(&mut self) {
        self.meshes.clear();
        self.stale.clear();
    }

    fn block_changed(&mut self, x: i32, _: i32, z: i32) {
        // A block on a chunk edge also changes the neighbour's faces.
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            self.stale.insert(((x + dx) >> 4, (z + dz) >> 4));
        }
    }

    fn reload_chunks(&mut self) {
        self.meshes.clear();
    }

    fn reload_textures(&mut self) {}

    fn tick(&mut self, _: Option<&dyn Session>, _: &Options, _: &mut Vec<WorldEvent>) {}

    fn world_event(&mut self, _: &WorldEvent, _: &dyn Session) {}

    fn draw(&mut self, frame: &Frame) {
        self.surface.begin_frame(if frame.world.is_some() { SKY } else { [0.0, 0.0, 0.0, 1.0] });
        if let Some(world) = &frame.world {
            self.update_meshes(world);
            self.draw_world(world, frame.size, frame.entities);
        }
        self.surface.begin_gui();
        let (w, h) = frame.size.exact;
        let view = Mat::identity().translate(0.0, 0.0, -2000.0);
        self.surface.set_camera(&mat::ortho(0.0, w as f32, h as f32, 0.0, 1000.0, 3000.0), &view.0);
        self.surface.draw_batches(frame.gui);
        self.surface.end_frame();
    }

    fn read_pixels(&mut self) -> Option<Image> {
        Some(self.surface.read_image())
    }

    fn take_chunk_updates(&mut self) -> u32 {
        std::mem::take(&mut self.updates)
    }
}
