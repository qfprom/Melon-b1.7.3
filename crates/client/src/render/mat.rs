//! Small OpenGL-style matrix helpers.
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
            *cell = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    out
}

pub fn apply(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    for (r, cell) in out.iter_mut().enumerate() {
        *cell = (0..4).map(|c| m[c][r] * v[c]).sum();
    }
    out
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
        let (s, c) = degrees.to_radians().sin_cos();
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
    let f = 1.0 / (fov_y.to_radians() * 0.5).tan();
    let d = near - far;
    [
        [f / aspect, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, (far + near) / d, -1.0],
        [0.0, 0.0, 2.0 * far * near / d, 0.0],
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
