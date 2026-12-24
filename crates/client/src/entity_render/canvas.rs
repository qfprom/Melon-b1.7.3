//! Matrix stack, draw state and vertex lighting for entity drawing.

use crate::render::batch::{Batch, Blend, Renderer, State, Vertex};
use crate::render::mat::{apply, Mat, Mat4, IDENTITY};

/// Fixed directions of Beta's two entity lights, before normalising.
const LIGHTS: [[f32; 3]; 2] = [[0.2, 1.0, -0.7], [-0.2, 1.0, 0.7]];
const AMBIENT: f32 = 0.4;
const DIFFUSE: f32 = 0.6;

/// A batch plus the state a [`Batch`] cannot express. The batch's matrix takes it to eye space.
#[derive(Clone, Debug)]
pub struct Layer {
    pub batch: Batch,
    pub cull: bool,
    /// Discard fragments with alpha of 0.1 or less.
    pub alpha_test: bool,
    /// Draw only where the depth buffer already holds this exact surface: tints over a model just drawn.
    pub depth_equal: bool,
}

fn moved(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let [x, y, z, _] = apply(m, [p[0], p[1], p[2], 1.0]);
    [x, y, z]
}

impl Layer {
    fn same_state(&self, other: &Self) -> bool {
        let key = |l: &Self| (l.batch.blend, l.batch.depth_test, l.batch.depth_write, l.cull, l.alpha_test, l.depth_equal);
        self.batch.texture == other.batch.texture && key(self) == key(other)
    }

    /// Draw state for [`Renderer::draw_vertices`].
    pub fn state(&self, fog: bool) -> State {
        State {
            blend: self.batch.blend,
            depth_test: self.batch.depth_test,
            depth_equal: self.depth_equal,
            depth_write: self.batch.depth_write,
            cull: self.cull,
            alpha_ref: if self.alpha_test { 0.1 } else { -1.0 },
            fog,
            ..State::default()
        }
    }
}

/// Connected line segments.
#[derive(Clone, Debug)]
pub struct LineStrip {
    pub points: Vec<[f32; 3]>,
    pub color: [f32; 4],
    pub transform: Mat4,
}

/// Draw state. Copied out and restored freely by the drawing code.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    pub texture: String,
    pub color: [f32; 4],
    pub blend: Blend,
    pub lit: bool,
    pub cull: bool,
    pub alpha_test: bool,
    pub depth_test: bool,
    pub depth_write: bool,
    pub depth_equal: bool,
    /// Keep normals unit length under scaling. Without it, small models are lit brighter and large ones darker.
    pub rescale: bool,
    pub uv_offset: [f32; 2],
}

impl Default for Paint {
    fn default() -> Self {
        Self {
            texture: String::new(),
            color: [1.0; 4],
            blend: Blend::None,
            lit: true,
            cull: true,
            alpha_test: true,
            depth_test: true,
            depth_write: true,
            depth_equal: false,
            rescale: false,
            uv_offset: [0.0; 2],
        }
    }
}

pub struct Canvas {
    pub paint: Paint,
    /// Normals keep length 1 under any scaling. Beta switches this on with the first slime it draws, and never off.
    pub normalize: bool,
    m: Mat,
    stack: Vec<Mat>,
    lights: [[f32; 3]; 2],
    layers: Vec<Layer>,
    lines: Vec<LineStrip>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

fn normalized(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|c| c / l)
}

/// Normals are stored as signed bytes in one integer, with two flaws that show in the lighting. Positive x uses a
/// factor of 128, which wraps: faces pointing exactly along +x are lit as if they pointed along -x. And a negative
/// component sets every bit above its own byte, so the components after it come out one less.
fn normal_bytes(n: [f32; 3]) -> [i8; 3] {
    let byte = |v: f32, k: f32| (v * k) as i32 as i8 as i32;
    let packed = byte(n[0], 128.0) | byte(n[1], 127.0) << 8 | byte(n[2], 127.0) << 16;
    [0, 8, 16].map(|s| (packed >> s) as i8)
}

/// The normal of a face drawn from vertex arrays: blocks, icons, paintings. The driver doubles each byte to 16 bits,
/// so 127 falls a little short of 1. `tools/test_gl_lighting.py` measures this and [`listed_normal`].
pub fn packed_normal(n: [f32; 3]) -> [f32; 3] {
    normal_bytes(n).map(|b| f32::from(i16::from_ne_bytes([b as u8; 2])) / 32767.0)
}

/// The normal of a face kept in a display list, which all models are. Here the driver uses OpenGL's old rule for
/// signed bytes, which has no exact zero.
pub fn listed_normal(n: [f32; 3]) -> [f32; 3] {
    normal_bytes(n).map(|b| (2.0 * f32::from(b) + 1.0) / 255.0)
}

impl Canvas {
    pub fn new() -> Self {
        Self { paint: Paint::default(), normalize: false, m: Mat::identity(), stack: Vec::new(), lights: LIGHTS.map(normalized), layers: Vec::new(), lines: Vec::new() }
    }

    /// Starts under a view matrix, with the lights fixed in the world.
    pub fn under(view: Mat4) -> Self {
        let mut c = Self::in_space(view, LIGHTS);
        c.place_lights();
        c
    }

    /// Starts in another space, with the directions to both lights in it.
    pub fn in_space(matrix: Mat4, lights: [[f32; 3]; 2]) -> Self {
        Self { m: Mat(matrix), lights: lights.map(normalized), ..Self::new() }
    }

    /// Fixes the lights in the current coordinate space. The default is world space; first-person drawing calls this
    /// under the view rotation, GUI item icons under a 120 degree tilt.
    pub fn place_lights(&mut self) {
        self.lights = LIGHTS.map(|l| {
            let d = apply(&self.m.0, [l[0], l[1], l[2], 0.0]);
            normalized([d[0], d[1], d[2]])
        });
    }

    pub fn push(&mut self) {
        self.stack.push(self.m);
    }
    pub fn pop(&mut self) {
        self.m = self.stack.pop().expect("unbalanced pop");
    }
    pub fn translate(&mut self, x: f32, y: f32, z: f32) {
        self.m = self.m.translate(x, y, z);
    }
    pub fn scale(&mut self, x: f32, y: f32, z: f32) {
        self.m = self.m.scale(x, y, z);
    }
    pub fn scale_all(&mut self, s: f32) {
        self.scale(s, s, s);
    }
    pub fn turn_x(&mut self, degrees: f32) {
        self.m = self.m.rotate(degrees, 1.0, 0.0, 0.0);
    }
    pub fn turn_y(&mut self, degrees: f32) {
        self.m = self.m.rotate(degrees, 0.0, 1.0, 0.0);
    }
    pub fn turn_z(&mut self, degrees: f32) {
        self.m = self.m.rotate(degrees, 0.0, 0.0, 1.0);
    }

    pub fn texture(&mut self, path: &str) {
        self.paint.texture.clear();
        self.paint.texture.push_str(path);
    }
    pub fn grey(&mut self, v: f32) {
        self.paint.color = [v, v, v, 1.0];
    }
    pub fn tint(&mut self, rgb: u32, light: f32) {
        let ch = |s: u32| (rgb >> s & 255) as f32 / 255.0 * light;
        self.paint.color = [ch(16), ch(8), ch(0), 1.0];
    }

    fn shade(&self, color: [f32; 4], n: [f32; 3]) -> [f32; 4] {
        if !self.paint.lit {
            return color.map(|c| c.clamp(0.0, 1.0));
        }
        // Inverse transpose of the upper 3x3, as cofactors over the determinant.
        let m = &self.m.0;
        let cross = |a: [f32; 4], b: [f32; 4]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let it = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
        let det = m[0][0] * it[0][0] + m[0][1] * it[0][1] + m[0][2] * it[0][2];
        let mut k = 1.0 / det;
        if self.paint.rescale {
            // GL scales by the third row of the inverse, which is exact only for uniform scaling.
            k /= it[2].iter().map(|v| (v / det).powi(2)).sum::<f32>().sqrt();
        }
        let mut eye: [f32; 3] = std::array::from_fn(|r| (it[0][r] * n[0] + it[1][r] * n[1] + it[2][r] * n[2]) * k);
        if self.normalize {
            eye = normalized(eye);
        }
        let light = AMBIENT + DIFFUSE * self.lights.iter().map(|l| (l[0] * eye[0] + l[1] * eye[1] + l[2] * eye[2]).max(0.0)).sum::<f32>();
        let ch = |i: usize| (color[i].clamp(0.0, 1.0) * light).min(1.0);
        [ch(0), ch(1), ch(2), color[3].clamp(0.0, 1.0)]
    }

    fn layer(&mut self) -> &mut Layer {
        let p = &self.paint;
        let fits = self.layers.last().is_some_and(|l| {
            let b = &l.batch;
            b.transform == self.m.0
                && b.texture == p.texture
                && b.blend == p.blend
                && b.depth_test == p.depth_test
                && b.depth_write == p.depth_write
                && l.cull == p.cull
                && l.alpha_test == p.alpha_test
                && l.depth_equal == p.depth_equal
        });
        if !fits {
            let batch = Batch { blend: p.blend, depth_test: p.depth_test, depth_write: p.depth_write, transform: self.m.0, ..Batch::new(&p.texture) };
            self.layers.push(Layer { batch, cull: p.cull, alpha_test: p.alpha_test, depth_equal: p.depth_equal });
        }
        self.layers.last_mut().unwrap()
    }

    /// Adds a quad of `[x, y, z, u, v]` corners with one normal and per-corner colours.
    pub fn quad_colors(&mut self, q: [[f32; 5]; 4], normal: [f32; 3], colors: [[f32; 4]; 4]) {
        let s = self.paint.uv_offset;
        let verts: [Vertex; 4] = std::array::from_fn(|i| Vertex {
            pos: [q[i][0], q[i][1], q[i][2]],
            uv: [q[i][3] + s[0], q[i][4] + s[1]],
            color: self.shade(colors[i], normal),
        });
        self.layer().batch.quad(verts);
    }

    /// Adds a quad in the current colour.
    pub fn quad(&mut self, q: [[f32; 5]; 4], normal: [f32; 3]) {
        self.quad_colors(q, normal, [self.paint.color; 4]);
    }

    /// Adds ready-made triangles in the current space, moved by `offset`, keeping their own colours.
    pub fn triangles(&mut self, verts: &[Vertex], offset: [f32; 3]) {
        let moved = verts.iter().map(|v| Vertex { pos: std::array::from_fn(|i| v.pos[i] + offset[i]), ..*v });
        self.layer().batch.verts.extend(moved);
    }

    pub fn line_strip(&mut self, points: impl Iterator<Item = [f32; 3]>, color: [f32; 4]) {
        self.lines.push(LineStrip { points: points.collect(), color, transform: self.m.0 });
    }

    /// Runs `f` and then restores the matrix and draw state.
    pub fn scoped(&mut self, f: impl FnOnce(&mut Self)) {
        let paint = self.paint.clone();
        self.push();
        f(self);
        self.pop();
        self.paint = paint;
    }

    /// Everything drawn so far with all points in eye space, and layers of equal state joined.
    pub fn take_layers(&mut self) -> (Vec<Layer>, Vec<LineStrip>) {
        let mut layers: Vec<Layer> = Vec::new();
        for mut l in self.layers.drain(..) {
            let m = std::mem::replace(&mut l.batch.transform, IDENTITY);
            l.batch.verts.iter_mut().for_each(|v| v.pos = moved(&m, v.pos));
            match layers.last_mut() {
                Some(last) if last.same_state(&l) => last.batch.verts.append(&mut l.batch.verts),
                _ => layers.push(l),
            }
        }
        let mut lines = std::mem::take(&mut self.lines);
        for l in &mut lines {
            let m = std::mem::replace(&mut l.transform, IDENTITY);
            l.points.iter_mut().for_each(|p| *p = moved(&m, *p));
        }
        (layers, lines)
    }

    /// Sends everything drawn so far to the renderer. The camera's view must be the one this canvas started with. The
    /// graphics card moves the points, as in Beta, because faces of neighbouring parts often share a plane, and then
    /// the rounding of each part's own matrix decides which one shows.
    pub fn present(&mut self, r: &mut Renderer, fog: bool) {
        let (layers, lines) = (std::mem::take(&mut self.layers), std::mem::take(&mut self.lines));
        let (projection, view) = r.camera();
        r.set_camera(&projection, &IDENTITY);
        for l in &layers {
            r.draw_vertices(&l.batch.texture, &l.batch.verts, &l.batch.transform, &l.state(fog));
        }
        for l in &lines {
            let segments: Vec<_> = l.points.windows(2).flat_map(|p| [(p[0], l.color), (p[1], l.color)]).collect();
            r.draw_lines(&segments, 1.0, &l.transform, &State { fog, ..State::default() });
        }
        r.set_camera(&projection, &view);
    }

    /// Everything drawn, as plain batches in order.
    pub fn finish(mut self) -> (Vec<Batch>, Vec<LineStrip>) {
        let (layers, lines) = self.take_layers();
        (layers.into_iter().map(|l| l.batch).collect(), lines)
    }
}
