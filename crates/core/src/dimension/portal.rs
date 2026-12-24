//! Portal blocks: lighting a frame, staying valid, shape and effects.

use super::blocks::*;
use super::space::EditSpace;
use crate::java_random::JavaRandom;

/// Axis of the portal plane as an x/z step.
type Step = (i32, i32);

/// Fire stays on a full block or next to something that burns.
pub(super) fn fire_can_stay(w: &impl EditSpace, x: i32, y: i32, z: i32) -> bool {
    is_normal_cube(w.id(x, y - 1, z))
        || [(1, 0, 0), (-1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)]
            .iter()
            .any(|&(dx, dy, dz)| is_flammable(w.id(x + dx, y + dy, z + dz)))
}

/// Fills a 2x3 frame with portal blocks when fire is lit in one of its two bottom cells.
///
/// The fire must touch obsidian on exactly one axis. Corners of the frame are not checked, and the inside may
/// only hold air or fire.
pub fn try_ignite(w: &mut impl EditSpace, mut x: i32, y: i32, mut z: i32) -> bool {
    let obsidian = |x, z| w.id(x, y, z) == OBSIDIAN;
    let along_x = obsidian(x - 1, z) || obsidian(x + 1, z);
    let along_z = obsidian(x, z - 1) || obsidian(x, z + 1);
    if along_x == along_z {
        return false;
    }
    let (dx, dz): Step = if along_x { (1, 0) } else { (0, 1) };
    if w.id(x - dx, y, z - dz) == AIR {
        x -= dx;
        z -= dz;
    }
    for i in -1..=2 {
        for j in -1..=3 {
            let side = i == -1 || i == 2;
            let cap = j == -1 || j == 3;
            if side && cap {
                continue;
            }
            let id = w.id(x + dx * i, y + j, z + dz * i);
            let fits = if side || cap { id == OBSIDIAN } else { id == AIR || id == FIRE };
            if !fits {
                return false;
            }
        }
    }
    w.mute(true);
    for i in 0..2 {
        for j in 0..3 {
            w.set(x + dx * i, y + j, z + dz * i, PORTAL);
        }
    }
    w.mute(false);
    true
}

/// Whether a portal block survives a change next to it. When it does not, removing it notifies the next
/// portal block, which takes the whole portal down.
pub fn is_supported(w: &impl EditSpace, x: i32, y: i32, z: i32) -> bool {
    let portal = |x, y, z| w.id(x, y, z) == PORTAL;
    let on_x = portal(x - 1, y, z) || portal(x + 1, y, z);
    let on_z = portal(x, y, z - 1) || portal(x, y, z + 1);
    let (dx, dz): Step = if on_x { (1, 0) } else { (0, 1) };
    let mut bottom = y;
    while portal(x, bottom - 1, z) {
        bottom -= 1;
    }
    if w.id(x, bottom - 1, z) != OBSIDIAN {
        return false;
    }
    let height = 1 + (1..4).take_while(|h| portal(x, bottom + h, z)).count() as i32;
    if height != 3 || w.id(x, bottom + height, z) != OBSIDIAN || (on_x && on_z) {
        return false;
    }
    let (ahead, behind) = (w.id(x + dx, y, z + dz), w.id(x - dx, y, z - dz));
    (ahead == OBSIDIAN && behind == PORTAL) || (behind == OBSIDIAN && ahead == PORTAL)
}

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
