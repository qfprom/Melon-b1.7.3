//! Immediate-mode drawing into batches, with the fixed-function state the Beta GUI depends on.

use crate::render::mat::{apply, Mat, Mat4};
use crate::render::{Batch, Blend, Renderer, State, Vertex};

/// A batch plus the two states [`Batch`] does not carry.
#[derive(Clone, Debug)]
pub struct Draw {
    pub batch: Batch,
    pub alpha_test: bool,
    pub cull: bool,
}

/// Request to draw an entity model at this point of the draw list (the player in the inventory).
#[derive(Clone, Debug)]
pub struct EntityView {
    /// Number of draws that come before it.
    pub at: usize,
    /// GUI space matrix. The model's origin already includes the player's eye height offset.
    pub matrix: Mat4,
    pub body_yaw: f32,
    pub yaw: f32,
    pub pitch: f32,
    /// Directions towards the two GUI lights, in GUI space.
    pub lights: [[f32; 3]; 2],
}

/// Everything one layer draws, in order.
#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub draws: Vec<Draw>,
    /// Faces whose colour changes once the game keeps normals at unit length, by draw and first vertex.
    pub normalized: Vec<(usize, usize, [f32; 4])>,
    pub entities: Vec<EntityView>,
}

impl Layer {
    /// Draws the layer. The camera must be [`super::Scaled::camera`]. `entity` is called for each entity view.
    /// `normalize` is the state that slimes leave behind, see `entity_render::Canvas::normalize`.
    pub fn render(&self, r: &mut Renderer, normalize: bool, mut entity: impl FnMut(&mut Renderer, &EntityView)) {
        let mut views = self.entities.iter().peekable();
        let mut relit = self.normalized.iter().filter(|_| normalize).peekable();
        for (i, d) in self.draws.iter().enumerate() {
            while views.peek().is_some_and(|v| v.at <= i) {
                entity(r, views.next().unwrap());
            }
            let state = State {
                blend: d.batch.blend,
                depth_test: d.batch.depth_test || d.batch.depth_write,
                // See `target`: the canvas writes without a test only for `depth_always`.
                depth_always: d.batch.depth_write && !d.batch.depth_test,
                depth_write: d.batch.depth_write,
                cull: d.cull,
                alpha_ref: if d.alpha_test { 0.1 } else { -1.0 },
                fog: false,
                ..State::default()
            };
            let mut verts = std::borrow::Cow::from(&d.batch.verts);
            while let Some((_, at, color)) = relit.next_if(|f| f.0 == i) {
                for v in &mut verts.to_mut()[*at..at + 6] {
                    v.color = *color;
                }
            }
            r.draw_vertices(&d.batch.texture, &verts, &d.batch.transform, &state);
        }
        for v in views {
            entity(r, v);
        }
    }

    /// Plain batches, for callers that do not need the alpha test and culling flags.
    pub fn batches(self) -> Vec<Batch> {
        self.draws.into_iter().map(|d| d.batch).collect()
    }
}

/// 0xAARRGGBB to floats.
pub fn argb(c: u32) -> [f32; 4] {
    let f = |s: u32| (c >> s & 255) as f32 / 255.0;
    [f(16), f(8), f(0), f(24)]
}

/// 0xRRGGBB, opaque.
pub fn rgb(c: u32) -> [f32; 4] {
    argb(c | 0xff00_0000)
}

pub const WHITE: [f32; 4] = [1.0; 4];

pub struct Canvas {
    pub layer: Layer,
    matrix: Mat,
    stack: Vec<Mat>,
    pub blend: Blend,
    pub depth: bool,
    pub depth_mask: bool,
    /// Accept every depth but still write it.
    pub depth_always: bool,
    pub alpha_test: bool,
    pub cull: bool,
    pub color: [f32; 4],
    /// Depth of [`Canvas::tex`] rectangles.
    pub z: f32,
    lights: [[f32; 3]; 2],
    lit: bool,
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

/// Untransformed corner: position and texture coordinate.
pub type Corner = ([f32; 3], [f32; 2]);

impl Canvas {
    pub fn new() -> Self {
        Self {
            layer: Layer::default(),
            matrix: Mat::identity(),
            stack: Vec::new(),
            blend: Blend::None,
            depth: true,
            depth_mask: true,
            depth_always: false,
            alpha_test: true,
            cull: true,
            color: WHITE,
            z: 0.0,
            lights: [[0.0, 0.0, 1.0]; 2],
            lit: false,
        }
    }

    // Matrix.
    pub fn push(&mut self) {
        self.stack.push(self.matrix);
    }
    pub fn pop(&mut self) {
        self.matrix = self.stack.pop().unwrap_or_default();
    }
    pub fn translate(&mut self, x: f32, y: f32, z: f32) {
        self.matrix = self.matrix.translate(x, y, z);
    }
    pub fn scale(&mut self, x: f32, y: f32, z: f32) {
        self.matrix = self.matrix.scale(x, y, z);
    }
    pub fn rotate(&mut self, degrees: f32, x: f32, y: f32, z: f32) {
        self.matrix = self.matrix.rotate(degrees, x, y, z);
    }
    pub fn matrix(&self) -> Mat4 {
        self.matrix.0
    }

    // Lighting: two white 0.6 lights plus 0.4 ambient, multiplied into the vertex colour.
    /// Turns the item lights on, placed in a space rotated by `degrees` around an axis.
    pub fn lights_on(&mut self, degrees: f32, x: f32, y: f32, z: f32) {
        self.push();
        self.rotate(degrees, x, y, z);
        let len = (0.2f64 * 0.2 + 1.0 + 0.7 * 0.7).sqrt();
        let d = [(0.2 / len) as f32, (1.0 / len) as f32, (0.7 / len) as f32];
        for (i, s) in [1.0f32, -1.0].into_iter().enumerate() {
            let v = apply(&self.matrix.0, [d[0] * s, d[1], -d[2] * s, 0.0]);
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            self.lights[i] = [v[0] / n, v[1] / n, v[2] / n];
        }
        self.pop();
        self.lit = true;
    }
    pub fn set_lit(&mut self, on: bool) {
        self.lit = on;
    }

    /// Light on a face, as it is and with the normal brought to unit length.
    fn shade(&self, normal: [f32; 3]) -> [f32; 2] {
        let m = &self.matrix.0;
        let (a, b, c) = (m[0][0] as f64, m[1][0] as f64, m[2][0] as f64);
        let (d, e, f) = (m[0][1] as f64, m[1][1] as f64, m[2][1] as f64);
        let (g, h, i) = (m[0][2] as f64, m[1][2] as f64, m[2][2] as f64);
        // The inverse matrix, up to its determinant.
        let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
        let inv = [
            [e * i - f * h, c * h - b * i, b * f - c * e],
            [f * g - d * i, a * i - c * g, c * d - a * f],
            [d * h - e * g, b * g - a * h, a * e - b * d],
        ];
        // GL rescales by the third row of the inverse instead of normalising.
        let row = (inv[2][0] * inv[2][0] + inv[2][1] * inv[2][1] + inv[2][2] * inv[2][2]).sqrt();
        let k = det.signum() / row;
        let mut n = [0.0f32; 3];
        for (col, out) in n.iter_mut().enumerate() {
            *out = (k * (0..3).map(|r| normal[r] as f64 * inv[r][col]).sum::<f64>()) as f32;
        }
        let light = |n: [f32; 3]| self.lights.iter().fold(0.4, |sum, l| sum + 0.6 * (n[0] * l[0] + n[1] * l[1] + n[2] * l[2]).max(0.0));
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        [light(n), light(n.map(|v| v / len))]
    }

    // Primitives.
    fn target(&mut self, texture: &str) -> &mut Batch {
        let cull = self.cull && self.lit;
        let (test, write) = (self.depth && !self.depth_always, self.depth && self.depth_mask);
        let fits = self.layer.entities.last().map_or(true, |e| e.at < self.layer.draws.len())
            && self.layer.draws.last().is_some_and(|d| {
                d.batch.texture == texture
                    && d.batch.blend == self.blend
                    && d.batch.depth_test == test
                    && d.batch.depth_write == write
                    && d.alpha_test == self.alpha_test
                    && d.cull == cull
            });
        if !fits {
            let batch = Batch { blend: self.blend, depth_test: test, depth_write: write, ..Batch::new(texture) };
            self.layer.draws.push(Draw { batch, alpha_test: self.alpha_test, cull });
        }
        &mut self.layer.draws.last_mut().unwrap().batch
    }

    /// Quad in GL corner order with a colour per corner, unlit.
    pub fn quad_colors(&mut self, texture: &str, corners: [Corner; 4], colors: [[f32; 4]; 4]) {
        let m = self.matrix.0;
        let v = |i: usize| {
            let (p, uv) = corners[i];
            let q = apply(&m, [p[0], p[1], p[2], 1.0]);
            Vertex { pos: [q[0], q[1], q[2]], uv, color: colors[i].map(|c| c.clamp(0.0, 1.0)) }
        };
        let quad = [v(0), v(1), v(2), v(3)];
        self.target(texture).quad(quad);
    }

    /// Quad in GL corner order in one colour, unlit.
    pub fn quad(&mut self, texture: &str, corners: [Corner; 4], color: [f32; 4]) {
        self.quad_colors(texture, corners, [color; 4]);
    }

    /// Quad in the current colour, lit when lighting is on.
    pub fn quad_lit(&mut self, texture: &str, corners: [Corner; 4], normal: [f32; 3]) {
        let c = self.color;
        if !self.lit {
            return self.quad_colors(texture, corners, [c; 4]);
        }
        let [plain, normalized] = self.shade(normal).map(|k| [c[0] * k, c[1] * k, c[2] * k, c[3]].map(|v| v.clamp(0.0, 1.0)));
        self.quad_colors(texture, corners, [plain; 4]);
        if plain != normalized {
            let draw = self.layer.draws.len() - 1;
            self.layer.normalized.push((draw, self.layer.draws[draw].batch.verts.len() - 6, normalized));
        }
    }

    /// Part of a 256x256 sheet at its own size, in the current colour.
    #[allow(clippy::too_many_arguments)]
    pub fn tex(&mut self, texture: &str, x: i32, y: i32, u: i32, v: i32, w: i32, h: i32) {
        self.tex_scaled(texture, x, y, u, v, w, h, self.z, 1.0 / 256.0);
    }

    /// Like [`Canvas::tex`] with an explicit depth and texture coordinate scale.
    #[allow(clippy::too_many_arguments)]
    pub fn tex_scaled(&mut self, texture: &str, x: i32, y: i32, u: i32, v: i32, w: i32, h: i32, z: f32, s: f32) {
        let corner = |dx: i32, dy: i32| ([(x + dx) as f32, (y + dy) as f32, z], [(u + dx) as f32 * s, (v + dy) as f32 * s]);
        let color = self.color;
        self.quad(texture, [corner(0, h), corner(w, h), corner(w, 0), corner(0, 0)], color);
    }

    /// Rectangle in one ARGB colour. Leaves blending off and the colour set, as the original does.
    pub fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u32) {
        let (x0, x1) = (x0.max(x1) as f32, x0.min(x1) as f32);
        let (y0, y1) = (y0.max(y1) as f32, y0.min(y1) as f32);
        self.color = argb(color);
        self.blend = Blend::Alpha;
        let p = |x, y| ([x, y, 0.0], [0.0; 2]);
        self.quad("", [p(x0, y1), p(x1, y1), p(x1, y0), p(x0, y0)], argb(color));
        self.blend = Blend::None;
    }

    pub fn hline(&mut self, x0: i32, x1: i32, y: i32, color: u32) {
        self.fill(x0.min(x1), y, x0.max(x1) + 1, y + 1, color);
    }

    pub fn vline(&mut self, x: i32, y0: i32, y1: i32, color: u32) {
        self.fill(x, y0.min(y1) + 1, x + 1, y0.max(y1), color);
    }

    /// Vertical gradient between two ARGB colours.
    pub fn gradient(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, top: u32, bottom: u32) {
        let (x0, y0, x1, y1) = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
        let (t, b) = (argb(top), argb(bottom));
        self.blend = Blend::Alpha;
        self.alpha_test = false;
        let p = |x, y| ([x, y, 0.0], [0.0; 2]);
        self.quad_colors("", [p(x1, y0), p(x0, y0), p(x0, y1), p(x1, y1)], [t, t, b, b]);
        self.blend = Blend::None;
        self.alpha_test = true;
    }

    /// The dark dirt background behind menus.
    pub fn dirt(&mut self, w: i32, h: i32, offset: i32) {
        self.lit = false;
        self.color = WHITE;
        self.dirt_band(w, 0, h, offset, [rgb(0x404040); 2]);
    }

    /// Dirt from `y0` to `y1`, with colours for the top and bottom edge.
    pub fn dirt_band(&mut self, w: i32, y0: i32, y1: i32, offset: i32, colors: [[f32; 4]; 2]) {
        let p = |x: i32, y: i32| ([x as f32, y as f32, 0.0], [x as f32 / 32.0, y as f32 / 32.0 + offset as f32]);
        self.quad_colors("/gui/background.png", [p(0, y1), p(w, y1), p(w, y0), p(0, y0)], [colors[1], colors[1], colors[0], colors[0]]);
    }

    pub fn entity(&mut self, body_yaw: f32, yaw: f32, pitch: f32) {
        self.layer.entities.push(EntityView {
            at: self.layer.draws.len(),
            matrix: self.matrix.0,
            body_yaw,
            yaw,
            pitch,
            lights: self.lights,
        });
    }
}
