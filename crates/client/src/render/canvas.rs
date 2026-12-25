//! Where world effects draw to: the renderer, or a recorder in the parity harness.

use super::batch::{self, Blend, Fog, PackedVertex, Renderer, State, Vertex};
use super::mat::Mat4;
use std::sync::Arc;

/// Alpha reference that lets everything through.
pub const NO_ALPHA_TEST: f32 = -1.0;

/// Colour channels that drawing changes.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Channels {
    #[default]
    All,
    Red,
    /// Green and blue.
    Cyan,
}

pub trait Canvas {
    /// Quads kept for many frames.
    type Mesh;

    /// Size of the picture in pixels.
    fn size(&self) -> (u32, u32);
    fn set_camera(&mut self, projection: &Mat4, view: &Mat4);
    /// Projection and view as last set.
    fn camera(&self) -> (Mat4, Mat4);
    fn clear_depth(&mut self);
    /// Limits following draws to some colour channels. All of them at frame start.
    fn set_channels(&mut self, channels: Channels);
    /// Stores quads, four vertices each.
    fn store(&mut self, quads: &[PackedVertex]) -> Self::Mesh;
    fn mesh(&mut self, texture: &str, mesh: &Self::Mesh, transform: &Mat4, state: &State);
    fn set_fog(&mut self, fog: Fog);
    /// Independent triangles.
    fn triangles(&mut self, texture: &str, verts: &[Vertex], transform: &Mat4, state: &State);
    /// Independent line segments, two points each.
    fn lines(&mut self, points: &[([f32; 3], [f32; 4])], width: f32, transform: &Mat4, state: &State);
}

impl Canvas for Renderer {
    type Mesh = Arc<batch::Mesh>;

    fn size(&self) -> (u32, u32) {
        Renderer::size(self)
    }
    fn set_camera(&mut self, projection: &Mat4, view: &Mat4) {
        Renderer::set_camera(self, projection, view);
    }
    fn camera(&self) -> (Mat4, Mat4) {
        Renderer::camera(self)
    }
    fn clear_depth(&mut self) {
        Renderer::clear_depth(self);
    }
    fn set_channels(&mut self, channels: Channels) {
        Renderer::set_channels(self, channels);
    }
    fn store(&mut self, quads: &[PackedVertex]) -> Self::Mesh {
        self.create_mesh(quads)
    }
    fn mesh(&mut self, texture: &str, mesh: &Self::Mesh, transform: &Mat4, state: &State) {
        self.draw_mesh(texture, mesh, transform, state);
    }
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
