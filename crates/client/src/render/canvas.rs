//! Where world effects draw to: the renderer, or a recorder in the parity harness.

use super::batch::{Blend, Fog, Renderer, State, Vertex};
use super::mat::Mat4;

/// Alpha reference that lets everything through.
pub const NO_ALPHA_TEST: f32 = -1.0;

pub trait Canvas {
    fn set_fog(&mut self, fog: Fog);
    /// Independent triangles.
    fn triangles(&mut self, texture: &str, verts: &[Vertex], transform: &Mat4, state: &State);
    /// Independent line segments, two points each.
    fn lines(&mut self, points: &[([f32; 3], [f32; 4])], width: f32, transform: &Mat4, state: &State);
}

impl Canvas for Renderer {
    fn set_fog(&mut self, fog: Fog) {
        Renderer::set_fog(self, fog);
    }
    fn triangles(&mut self, texture: &str, verts: &[Vertex], transform: &Mat4, state: &State) {
        self.draw_vertices(texture, verts, transform, state);
    }
    fn lines(&mut self, points: &[([f32; 3], [f32; 4])], width: f32, transform: &Mat4, state: &State) {
        self.draw_lines(points, width, transform, state);
    }
}

/// The state world drawing starts from: back faces culled, everything else default.
pub fn world_state() -> State {
    State { cull: true, ..State::default() }
}

pub fn blended(blend: Blend) -> State {
    State { blend, ..world_state() }
}

/// Appends a quad (GL corner order) as two triangles.
pub fn push_quad(out: &mut Vec<Vertex>, pos: [[f32; 3]; 4], uv: [[f32; 2]; 4], color: [f32; 4]) {
    for i in [0, 1, 2, 0, 2, 3] {
        out.push(Vertex { pos: pos[i], uv: uv[i], color });
    }
}
