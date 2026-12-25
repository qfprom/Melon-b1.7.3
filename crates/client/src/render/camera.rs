//! Field of view, view matrix with bobbing and hurt tilt, and the view frustum.

use super::block_info::Fluid;
use super::mat::{self, Mat, Mat4};
use super::source::WorldSource;
use super::util::{cos, sin};
use std::f32::consts::PI;

const STANDING_EYES: f32 = 1.62;

/// The player as the camera sees them, at this tick and the one before.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Viewer {
    pub pos: [f64; 3],
    pub prev_pos: [f64; 3],
    /// Where the picture starts to move from in this tick. The same as `prev_pos`, unless a server just moved him.
    pub drawn_from: [f64; 3],
    pub yaw: f32,
    pub prev_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
    /// Height of `pos` above the feet: 1.62, less in bed.
    pub eye_height: f32,
    pub health: i32,
    pub death_time: i32,
    pub hurt_time: i32,
    pub max_hurt_time: i32,
    /// Direction the last hit came from.
    pub hurt_yaw: f32,
    /// Distance walked, which drives the bobbing.
    pub walked: f32,
    pub prev_walked: f32,
    /// Sideways and vertical bobbing strength.
    pub bob: f32,
    pub prev_bob: f32,
    /// Extra pitch while jumping and falling.
    pub sway: f32,
    pub prev_sway: f32,
    /// Portal distortion, 0..1.
    pub portal: f32,
    pub prev_portal: f32,
    pub sleeping: bool,
    /// Direction of the bed the player sleeps in.
    pub bed: Option<u8>,
}

impl Default for Viewer {
    fn default() -> Self {
        Self {
            pos: [0.0; 3],
            prev_pos: [0.0; 3],
            drawn_from: [0.0; 3],
            yaw: 0.0,
            prev_yaw: 0.0,
            pitch: 0.0,
            prev_pitch: 0.0,
            eye_height: STANDING_EYES,
            health: 20,
            death_time: 0,
            hurt_time: 0,
            max_hurt_time: 0,
            hurt_yaw: 0.0,
            walked: 0.0,
            prev_walked: 0.0,
            bob: 0.0,
            prev_bob: 0.0,
            sway: 0.0,
            prev_sway: 0.0,
            portal: 0.0,
            prev_portal: 0.0,
            sleeping: false,
            bed: None,
        }
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Viewer {
    /// The eye that the world is drawn around.
    pub fn eye(&self, partial: f32) -> [f64; 3] {
        self.between(self.drawn_from, partial)
    }

    /// The eye that the camera backs away from and that clouds drift past. Right after a jump it is already there.
    pub fn moved_eye(&self, partial: f32) -> [f64; 3] {
        self.between(self.prev_pos, partial)
    }

    fn between(&self, from: [f64; 3], partial: f32) -> [f64; 3] {
        std::array::from_fn(|i| from[i] + (self.pos[i] - from[i]) * f64::from(partial))
    }

    /// Vertical field of view in degrees. Narrower under water, zooming in on death.
    pub fn fov(&self, partial: f32, in_fluid: Option<Fluid>) -> f32 {
        let fov = if in_fluid == Some(Fluid::Water) { 60.0 } else { 70.0 };
        if self.health > 0 {
            return fov;
        }
        let t = self.death_time as f32 + partial;
        fov / ((1.0 - 500.0 / (t + 500.0)) * 2.0 + 1.0)
    }

    /// Tilt from being hit, and falling over on death.
    fn hurt_tilt(&self, mut m: Mat, partial: f32) -> Mat {
        if self.health <= 0 {
            let t = self.death_time as f32 + partial;
            m = m.rotate(40.0 - 8000.0 / (t + 200.0), 0.0, 0.0, 1.0);
        }
        let left = self.hurt_time as f32 - partial;
        if left < 0.0 {
            return m;
        }
        let t = left / self.max_hurt_time as f32;
        let swing = sin(t * t * t * t * PI);
        m.rotate(-self.hurt_yaw, 0.0, 1.0, 0.0).rotate(-swing * 14.0, 0.0, 0.0, 1.0).rotate(self.hurt_yaw, 0.0, 1.0, 0.0)
    }

    fn bobbing(&self, m: Mat, partial: f32) -> Mat {
        let step = -(self.walked + (self.walked - self.prev_walked) * partial) * PI;
        let strength = mix(self.prev_bob, self.bob, partial);
        let sway = mix(self.prev_sway, self.sway, partial);
        m.translate(sin(step) * strength * 0.5, -(cos(step) * strength).abs(), 0.0)
            .rotate(sin(step) * strength * 3.0, 0.0, 0.0, 1.0)
            .rotate((cos(step - 0.2) * strength).abs() * 5.0, 1.0, 0.0, 0.0)
            .rotate(sway, 1.0, 0.0, 0.0)
    }

    /// Model-view matrix for the held item. `head` is what comes before it: the shift of an eye for 3D glasses. The
    /// hand moves with the bobbing but not with the view direction.
    pub fn hand_view(&self, head: Mat, partial: f32, bobbing: bool) -> Mat4 {
        let m = self.hurt_tilt(head, partial);
        if bobbing { self.bobbing(m, partial).0 } else { m.0 }
    }

    /// View matrix for camera-relative world coordinates (relative to `eye`). `ticks` counts rendered ticks,
    /// `head` as in [`Viewer::hand_view`].
    pub fn view(&self, head: Mat, w: &dyn WorldSource, partial: f32, ticks: i32, bobbing: bool, third_person: bool) -> Mat4 {
        let mut m = Mat(self.hand_view(head, partial, bobbing));
        let portal = mix(self.prev_portal, self.portal, partial);
        if portal > 0.0 {
            let squeeze = 5.0 / (portal * portal + 5.0) - portal * 0.04;
            let spin = (ticks as f32 + partial) * 20.0;
            m = m
                .rotate(spin, 0.0, 1.0, 1.0)
                .scale(1.0 / (squeeze * squeeze), 1.0, 1.0)
                .rotate(-spin, 0.0, 1.0, 1.0);
        }
        let mut lift = self.eye_height - STANDING_EYES;
        if self.sleeping {
            lift += 1.0;
            m = m.translate(0.0, 0.3, 0.0);
            if let Some(dir) = self.bed {
                m = m.rotate(f32::from(dir & 3) * 90.0, 0.0, 1.0, 0.0);
            }
            m = m
                .rotate(mix(self.prev_yaw, self.yaw, partial) + 180.0, 0.0, -1.0, 0.0)
                .rotate(mix(self.prev_pitch, self.pitch, partial), -1.0, 0.0, 0.0);
        } else if third_person {
            m = m.translate(0.0, 0.0, -(self.camera_distance(w, partial) as f32));
        } else {
            m = m.translate(0.0, 0.0, -0.1);
        }
        m.rotate(mix(self.prev_pitch, self.pitch, partial), 1.0, 0.0, 0.0)
            .rotate(mix(self.prev_yaw, self.yaw, partial) + 180.0, 0.0, 1.0, 0.0)
            .translate(0.0, lift, 0.0)
            .0
    }

    /// How far the third person camera can back away: four blocks, or less when something is behind the player.
    fn camera_distance(&self, w: &dyn WorldSource, partial: f32) -> f64 {
        const FAR: f64 = 4.0;
        let mut eye = self.moved_eye(partial);
        eye[1] -= f64::from(self.eye_height - STANDING_EYES);
        let (yaw, pitch) = (self.yaw / 180.0 * PI, self.pitch / 180.0 * PI);
        let ahead = [
            f64::from(-sin(yaw) * cos(pitch)) * FAR,
            f64::from(-sin(pitch)) * FAR,
            f64::from(cos(yaw) * cos(pitch)) * FAR,
        ];
        let mut best = FAR;
        for corner in 0..8 {
            let [x, y, z] = [0, 1, 2].map(|bit| f64::from(((corner >> bit & 1) * 2 - 1) as f32 * 0.1));
            let from = [eye[0] + x, eye[1] + y, eye[2] + z];
            // Beta mixes the x and z offsets here
            let to = [eye[0] - ahead[0] + x + z, eye[1] - ahead[1] + y, eye[2] - ahead[2] + z];
            if let Some(hit) = w.ray_hit(from, to) {
                let d: f64 = (0..3).map(|i| (hit[i] - eye[i]).powi(2)).sum();
                best = best.min(f64::from(d.sqrt() as f32));
            }
        }
        best
    }
}

/// How far the world is drawn, in blocks: 256 for far, down to 32 for tiny.
pub fn view_distance(render_distance: u8) -> f32 {
    (256 >> render_distance) as f32
}

pub fn projection(fov: f32, size: (u32, u32), render_distance: u8) -> Mat4 {
    mat::perspective(fov, size.0 as f32 / size.1 as f32, 0.05, view_distance(render_distance) * 2.0)
}

/// Six planes of the view volume in camera-relative coordinates.
#[derive(Copy, Clone, Debug)]
pub struct Frustum([[f32; 4]; 6]);

impl Frustum {
    pub fn new(projection: &Mat4, view: &Mat4) -> Self {
        let clip = mat::mul(projection, view);
        let row = |r: usize| [0, 1, 2, 3].map(|c| clip[c][r]);
        let w = row(3);
        let plane = |axis: usize, sign: f32| {
            let r = row(axis);
            let p = [0, 1, 2, 3].map(|i| w[i] + sign * r[i]);
            let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            p.map(|v| v / len)
        };
        Self([plane(0, -1.0), plane(0, 1.0), plane(1, 1.0), plane(1, -1.0), plane(2, -1.0), plane(2, 1.0)])
    }

    /// Whether any part of a box may be visible.
    pub fn sees(&self, b: [f64; 6]) -> bool {
        self.0.iter().all(|p| {
            // the corner furthest along the plane's normal decides
            let far = |i: usize| f64::from(p[i]) * if p[i] > 0.0 { b[i + 3] } else { b[i] };
            far(0) + far(1) + far(2) + f64::from(p[3]) > 0.0
        })
    }
}
