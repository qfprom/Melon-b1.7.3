//! Textured boxes, the building block of every entity model.

use super::canvas::{listed_normal, Canvas};

/// Model units per block.
pub const UNIT: f32 = 1.0 / 16.0;
const DEG: f32 = 57.295_776;

/// Static data of one box, in texels. All entity textures are laid out for a 64x32 sheet.
#[derive(Copy, Clone, Debug)]
pub struct BoxDef {
    pub tex: [i32; 2],
    pub mirror: bool,
    pub origin: [f32; 3],
    pub size: [i32; 3],
    /// Grows the box on every side without changing its texture area.
    pub inflate: f32,
    pub pivot: [f32; 3],
    /// Radians about x, y, z.
    pub rot: [f32; 3],
}

/// A box with its pose for the current frame.
#[derive(Copy, Clone, Debug)]
pub struct Part {
    pub def: &'static BoxDef,
    pub pivot: [f32; 3],
    pub rot: [f32; 3],
    pub visible: bool,
    /// Apply yaw outermost (yaw, pitch, roll) instead of the usual roll, yaw, pitch.
    pub yaw_first: bool,
}

/// Fresh parts at their rest pose.
pub fn parts(defs: &'static [BoxDef]) -> Vec<Part> {
    defs.iter().map(|def| Part { def, pivot: def.pivot, rot: def.rot, visible: true, yaw_first: false }).collect()
}

/// Corners are numbered by bits: 1 = far x, 2 = far y, 4 = far z. Each face lists its corners starting at the
/// top right of its texture rectangle, going counterclockwise in texture space.
const FACES: [[usize; 4]; 6] = [[5, 1, 3, 7], [0, 4, 6, 2], [5, 4, 0, 1], [3, 2, 6, 7], [1, 0, 2, 3], [4, 5, 7, 6]];

impl BoxDef {
    /// Texture rectangles in texels `[u0, v0, u1, v1]`, in the order of [`FACES`].
    fn rects(&self) -> [[i32; 4]; 6] {
        let ([u, v], [w, h, d]) = (self.tex, self.size);
        let (side, end) = (v + d, v + d + h);
        [
            [u + d + w, side, u + d + w + d, end],
            [u, side, u + d, end],
            [u + d, v, u + d + w, side],
            [u + d + w, v, u + d + w + w, side],
            [u + d, side, u + d + w, end],
            [u + d + w + d, side, u + d + w + d + w, end],
        ]
    }

    pub fn draw(&self, c: &mut Canvas) {
        let lo: [f32; 3] = std::array::from_fn(|i| self.origin[i] - self.inflate);
        let hi: [f32; 3] = std::array::from_fn(|i| self.origin[i] + self.size[i] as f32 + self.inflate);
        let (x0, x1) = if self.mirror { (hi[0], lo[0]) } else { (lo[0], hi[0]) };
        let corner = |i: usize| [if i & 1 != 0 { x1 } else { x0 }, if i & 2 != 0 { hi[1] } else { lo[1] }, if i & 4 != 0 { hi[2] } else { lo[2] }];
        for (face, r) in FACES.iter().zip(self.rects()) {
            // Pulled in by a tenth of a texel so neighbouring faces do not bleed.
            let (u0, u1) = (r[0] as f32 / 64.0 + 0.1 / 64.0, r[2] as f32 / 64.0 - 0.1 / 64.0);
            let (v0, v1) = (r[1] as f32 / 32.0 + 0.1 / 32.0, r[3] as f32 / 32.0 - 0.1 / 32.0);
            let uv = [[u1, v0], [u0, v0], [u0, v1], [u1, v1]];
            let mut q: [[f32; 5]; 4] = std::array::from_fn(|i| {
                let p = corner(face[i]);
                [p[0] * UNIT, p[1] * UNIT, p[2] * UNIT, uv[i][0], uv[i][1]]
            });
            if self.mirror {
                q.reverse();
            }
            let edge = |a: usize| -> [f32; 3] { std::array::from_fn(|k| q[a][k] - q[1][k]) };
            let (a, b) = (edge(2), edge(0));
            let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let n = if len < 1e-4 { [0.0; 3] } else { n.map(|v| v / len) };
            c.quad(q, listed_normal(n));
        }
    }
}

impl Part {
    /// Moves the canvas into this part's space, for things attached to it.
    pub fn attach(&self, c: &mut Canvas) {
        c.translate(self.pivot[0] * UNIT, self.pivot[1] * UNIT, self.pivot[2] * UNIT);
        let [x, y, z] = self.rot.map(|r| r * DEG);
        if self.yaw_first {
            c.turn_y(y);
            c.turn_x(x);
            c.turn_z(z);
        } else {
            c.turn_z(z);
            c.turn_y(y);
            c.turn_x(x);
        }
    }

    pub fn draw(&self, c: &mut Canvas) {
        if !self.visible {
            return;
        }
        let at = self.pivot.map(|v| v * UNIT);
        if self.rot == [0.0; 3] && !self.yaw_first {
            // Beta goes there and back without keeping the matrix, and what rounding leaves behind moves the parts
            // that follow. It decides which of two touching legs shows.
            if at != [0.0; 3] {
                c.translate(at[0], at[1], at[2]);
            }
            self.def.draw(c);
            if at != [0.0; 3] {
                c.translate(-at[0], -at[1], -at[2]);
            }
        } else {
            c.push();
            self.attach(c);
            self.def.draw(c);
            c.pop();
        }
    }
}
