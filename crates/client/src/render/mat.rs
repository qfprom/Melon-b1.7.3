//! OpenGL's matrix functions, rounded the way the graphics driver rounds them.
//!
//! Where two surfaces touch, or a texel ends in the middle of a pixel, the last bit of a coordinate decides what one
//! sees. So the order of the operations below matters: it is the one of the driver this was measured on
//! (tools/test_gl_transform_parity.py), and matrices have to be built in the order in which Beta calls OpenGL.
//!
//! Matrices are column-major (`m[column][row]`), the same layout WGSL and `glLoadMatrix` use.
//! `mul(a, b)` applies `b` first, so a GL call sequence `translate; rotate; scale` is
//! `Mat::identity().translate(..).rotate(..).scale(..)`.

pub type Mat4 = [[f32; 4]; 4];

pub const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for (c, column) in out.iter_mut().enumerate() {
        for (r, cell) in column.iter_mut().enumerate() {
            *cell = (a[0][r] * b[c][0] + a[1][r] * b[c][1]) + (a[2][r] * b[c][2] + a[3][r] * b[c][3]);
        }
    }
    out
}

pub fn apply(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    for (r, cell) in out.iter_mut().enumerate() {
        *cell = m[3][r].mul_add(v[3], m[2][r].mul_add(v[2], m[1][r].mul_add(v[1], m[0][r] * v[0])));
    }
    out
}

/// The driver's sine: the distance to the nearest multiple of pi, in three steps, and then a short series. The
/// numbers were found by comparing thousands of answers; 99.9 % are equal in every bit.
fn sin(x: f32) -> f32 {
    const PI_PARTS: [f32; 3] = [3.140_625, 9.676_536e-4, 5.126_688e-12];
    const SERIES: [f32; 4] = [-0.166_666_6, 8.333_063e-3, -1.980_959_6e-4, 2.605_756e-6];
    let half_turns = (x * std::f32::consts::FRAC_1_PI).round_ties_even();
    let y = PI_PARTS.iter().fold(x, |y, part| (-half_turns).mul_add(*part, y));
    let square = y * y;
    let sum = SERIES.iter().rev().copied().reduce(|sum, k| sum * square + k).unwrap_or(0.0);
    let s = y + y * (square * sum);
    if half_turns % 2.0 == 0.0 { s } else { -s }
}

fn sin_cos(degrees: f32) -> (f32, f32) {
    if degrees == 0.0 {
        return (0.0, 1.0);
    }
    let angle = degrees * (std::f32::consts::PI / 180.0);
    (sin(angle), sin(angle.abs() + std::f32::consts::FRAC_PI_2))
}

/// A matrix with chainable GL-style post-multiplying operations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat(pub Mat4);

impl Default for Mat {
    fn default() -> Self {
        Mat(IDENTITY)
    }
}

impl Mat {
    pub fn identity() -> Self {
        Self::default()
    }
    pub fn then(self, other: &Mat4) -> Self {
        Mat(mul(&self.0, other))
    }
    pub fn translate(self, x: f32, y: f32, z: f32) -> Self {
        let mut m = IDENTITY;
        m[3] = [x, y, z, 1.0];
        self.then(&m)
    }
    pub fn scale(self, x: f32, y: f32, z: f32) -> Self {
        let mut m = IDENTITY;
        m[0][0] = x;
        m[1][1] = y;
        m[2][2] = z;
        self.then(&m)
    }
    /// `glRotatef(degrees, x, y, z)`. The axis is normalised like GL does.
    pub fn rotate(self, degrees: f32, x: f32, y: f32, z: f32) -> Self {
        let len = (x * x + y * y + z * z).sqrt();
        if len == 0.0 {
            return self;
        }
        let (x, y, z) = (x / len, y / len, z / len);
        let (s, c) = sin_cos(degrees);
        if let Some(axis) = [x, y, z].iter().position(|v| v.abs() == 1.0) {
            let s = s * [x, y, z][axis];
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let mut m = IDENTITY;
            (m[a][a], m[a][b], m[b][a], m[b][b]) = (c, s, -s, c);
            return self.then(&m);
        }
        let t = 1.0 - c;
        self.then(&[
            [t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0.0],
            [t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0.0],
            [t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }
}

/// `gluPerspective`: vertical field of view in degrees, OpenGL clip space (z from -w to w).
pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let half = f64::from(fov_y / 2.0 * std::f32::consts::PI / 180.0);
    let f = half.cos() as f32 / half.sin() as f32;
    let d = far - near;
    [
        [f / aspect, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, -(far + near) / d, -1.0],
        [0.0, 0.0, -2.0 * near * far / d, 0.0],
    ]
}

/// `glOrtho`, OpenGL clip space.
pub fn ortho(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> Mat4 {
    let (w, h, d) = (right - left, top - bottom, far - near);
    [
        [2.0 / w, 0.0, 0.0, 0.0],
        [0.0, 2.0 / h, 0.0, 0.0],
        [0.0, 0.0, -2.0 / d, 0.0],
        [-(right + left) / w, -(top + bottom) / h, -(far + near) / d, 1.0],
    ]
}
