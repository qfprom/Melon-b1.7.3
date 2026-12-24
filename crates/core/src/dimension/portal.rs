//! Portal blocks: shape and effects. Lighting a frame and staying valid are in `block::fire`.

use super::blocks::*;
use crate::java_random::JavaRandom;

/// Render and selection box: a quarter-block slab across the portal plane. It has no collision box.
pub fn bounds(id_at: impl Fn(i32, i32, i32) -> u8, x: i32, y: i32, z: i32) -> [f32; 6] {
    let across_z = id_at(x - 1, y, z) == PORTAL || id_at(x + 1, y, z) == PORTAL;
    let (hx, hz) = if across_z { (0.5, 0.125) } else { (0.125, 0.5) };
    [0.5 - hx, 0.0, 0.5 - hz, 0.5 + hx, 1.0, 0.5 + hz]
}

/// Whether to draw the face seen from (x, y, z), the cell in front of it. Faces are 0 down, 1 up, 2 -z, 3 +z,
/// 4 -x, 5 +x. Only the two large faces show.
pub fn face_visible(id_at: impl Fn(i32, i32, i32) -> u8, x: i32, y: i32, z: i32, face: u8) -> bool {
    let portal = |dx, dz| id_at(x + dx, y, z + dz) == PORTAL;
    if portal(0, 0) {
        return false;
    }
    let edge = |dx: i32, dz: i32| portal(dx, dz) && !portal(dx * 2, dz * 2);
    match face {
        2 | 3 => edge(0, -1) || edge(0, 1),
        4 | 5 => edge(-1, 0) || edge(1, 0),
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalParticle {
    pub pos: [f64; 3],
    pub motion: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct PortalEffects {
    /// Pitch of `portal.portal`, volume 1, at the block centre.
    pub hum: Option<f32>,
    pub particles: [PortalParticle; 4],
}

/// Random display tick of a portal block.
pub fn effects(id_at: impl Fn(i32, i32, i32) -> u8, x: i32, y: i32, z: i32, r: &mut JavaRandom) -> PortalEffects {
    let hum = (r.next_i32_bound(100) == 0).then(|| r.next_f32() * 0.4 + 0.8);
    let plane_x = id_at(x - 1, y, z) == PORTAL || id_at(x + 1, y, z) == PORTAL;
    let particles = [(); 4].map(|_| {
        let mut pos = [x, y, z].map(|c| (c as f32 + r.next_f32()) as f64);
        let side = r.next_i32_bound(2) * 2 - 1;
        let mut motion = [(); 3].map(|_| (r.next_f32() as f64 - 0.5) * 0.5);
        // Particles start on one side of the plane and fly through it.
        let (axis, centre) = if plane_x { (2, z) } else { (0, x) };
        pos[axis] = centre as f64 + 0.5 + 0.25 * side as f64;
        motion[axis] = (r.next_f32() * 2.0 * side as f32) as f64;
        PortalParticle { pos, motion }
    });
    PortalEffects { hum, particles }
}
