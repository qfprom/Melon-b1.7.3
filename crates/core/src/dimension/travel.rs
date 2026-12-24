//! Moving between dimensions: standing in a portal, coordinate scaling, finding or building the exit portal,
//! and the two ways the Nether refuses sleep and respawn.

use super::blocks::*;
use super::space::EditSpace;
use super::Dimension;
use crate::java_random::JavaRandom;

/// Blocks in the overworld per block in the Nether.
pub const SCALE: f64 = 8.0;

/// Player's contact with portals. Create one per spawned player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalTimer {
    /// Ticks before a portal can act again.
    pub cooldown: i32,
    /// Progress to teleport and strength of the screen distortion, 0.0..=1.0.
    pub charge: f32,
    pub prev_charge: f32,
    touching: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortalStep {
    /// Close any open screen and leave any vehicle.
    pub interrupts: bool,
    /// Play `portal.trigger`, volume 1, pitch from [`portal_pitch`].
    pub trigger_sound: bool,
    /// Switch dimension now, and play `portal.travel` with a second [`portal_pitch`].
    pub travel: bool,
}

/// Pitch of the trigger and travel sounds, drawn from the player's generator.
pub fn portal_pitch(rand: &mut JavaRandom) -> f32 {
    rand.next_f32() * 0.4 + 0.8
}

impl Default for PortalTimer {
    fn default() -> Self {
        Self { cooldown: 20, charge: 0.0, prev_charge: 0.0, touching: false }
    }
}

impl PortalTimer {
    /// A portal block overlapped the player. Not called while riding or ridden. Staying inside after arrival
    /// keeps the cooldown up, so the player has to step out first.
    pub fn touch(&mut self) {
        if self.cooldown > 0 {
            self.cooldown = 10;
        } else {
            self.touching = true;
        }
    }

    /// One tick, run before the player moves.
    pub fn tick(&mut self) -> PortalStep {
        let mut step = PortalStep::default();
        self.prev_charge = self.charge;
        if self.touching {
            step.interrupts = true;
            step.trigger_sound = self.charge == 0.0;
            self.charge += 0.0125;
            if self.charge >= 1.0 {
                self.charge = 1.0;
                self.cooldown = 10;
                step.travel = true;
            }
            self.touching = false;
        } else {
            self.charge = (self.charge - 0.05).max(0.0);
        }
        self.cooldown = (self.cooldown - 1).max(0);
        step
    }
}

/// Height of a player's position above the feet.
const EYE_HEIGHT: f64 = 1.62f32 as f64;

/// Where a portal leads: out of the Nether to the overworld, from anywhere else into the Nether. `eye` is the
/// player's position including eye height. Pass the result to [`Teleporter::arrive`].
///
/// The switch places the player twice and adds the eye height again each time, so the search for a portal is
/// centred 3.24 blocks above the player. That decides which of several portals is nearest.
pub fn destination(from: Dimension, eye: [f64; 3]) -> (Dimension, [f64; 3]) {
    let y = eye[1] + EYE_HEIGHT + EYE_HEIGHT;
    if from == Dimension::Nether {
        (Dimension::Overworld, [eye[0] * SCALE, y, eye[2] * SCALE])
    } else {
        (Dimension::Nether, [eye[0] / SCALE, y, eye[2] / SCALE])
    }
}

/// Dimension a dead player comes back in. The world spawn or bed there decides the position.
pub fn respawn_dimension(died_in: Dimension) -> Dimension {
    if died_in.allows_respawn() {
        died_in
    } else {
        destination(died_in, [0.0; 3]).0
    }
}

pub const BED_BLAST_POWER: f32 = 5.0;

/// A bed used where players cannot respawn. Removes its head and returns the centre of a burning explosion of
/// [`BED_BLAST_POWER`]. `None` when the bed is half missing.
///
/// The centre is one block past the pillow: the real game steps along the bed once more than needed.
pub fn blow_up_bed(w: &mut impl EditSpace, (mut x, y, mut z): (i32, i32, i32), meta: u8) -> Option<[f64; 3]> {
    let (dx, dz) = [(0, 1), (-1, 0), (0, -1), (1, 0)][(meta & 3) as usize];
    if meta & 8 == 0 {
        x += dx;
        z += dz;
        if w.id(x, y, z) != BED {
            return None;
        }
    }
    w.set(x, y, z, AIR);
    x += dx;
    z += dz;
    if w.id(x, y, z) == BED {
        w.set(x, y, z, AIR);
    }
    Some([x, y, z].map(|c| (c as f32 + 0.5) as f64))
}

/// Finds or builds the portal a traveller arrives at. Keep one per arrival: its generator picks the
/// orientation of new portals and is seeded at random in the real game.
pub struct Teleporter {
    rand: JavaRandom,
}

/// How many blocks each way a traveller looks for a portal.
pub const SEARCH: i32 = 128;
const BUILD: i32 = 16;

fn centre(c: i32) -> f64 {
    c as f64 + 0.5
}

fn square_distance(at: [f64; 3], x: i32, y: i32, z: i32) -> f64 {
    let d = [centre(x) - at[0], centre(y) - at[1], centre(z) - at[2]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// A place for a portal: base cell and which way its plane runs.
#[derive(Clone, Copy)]
struct Site {
    at: (i32, i32, i32),
    turn: i32,
}

impl Site {
    /// Step along the portal plane.
    fn along(&self) -> (i32, i32) {
        let (dx, dz) = (self.turn % 2, 1 - self.turn % 2);
        if self.turn % 4 >= 2 {
            (-dx, -dz)
        } else {
            (dx, dz)
        }
    }

    /// World cell: `a` along the plane (0 and 3 are the posts), `out` in front of it, `up` above the floor.
    fn cell(&self, a: i32, out: i32, up: i32) -> (i32, i32, i32) {
        let (dx, dz) = self.along();
        let (x, y, z) = self.at;
        (x + (a - 1) * dx + out * dz, y + up, z + (a - 1) * dz - out * dx)
    }

    /// Solid floor and free air for the frame, `depth` blocks deep.
    fn is_free(&self, w: &impl EditSpace, depth: i32) -> bool {
        (0..depth).all(|out| {
            (0..4).all(|a| {
                (-1..4).all(|up| {
                    let (x, y, z) = self.cell(a, out, up);
                    let id = w.id(x, y, z);
                    if up < 0 {
                        is_solid(id)
                    } else {
                        id == AIR
                    }
                })
            })
        })
    }
}

impl Teleporter {
    pub fn new(seed: i64) -> Self {
        Self { rand: JavaRandom::new(seed) }
    }

    pub fn rand(&mut self) -> &mut JavaRandom {
        &mut self.rand
    }

    /// Returns where to put the feet of a traveller who arrives at `at`, building a portal if none is near.
    /// `at` is the traveller's position including eye offset. The caller keeps yaw, sets pitch to 0 and stops
    /// all motion. All chunks within 128 blocks should be loaded first; missing ones count as empty.
    pub fn arrive(&mut self, w: &mut impl EditSpace, at: [f64; 3]) -> Option<[f64; 3]> {
        if let Some(spot) = Self::find(w, at) {
            return Some(spot);
        }
        self.build(w, at);
        Self::find(w, at)
    }

    /// Nearest portal in a 257x257 column. The first one found wins a tie.
    pub fn find(w: &impl EditSpace, at: [f64; 3]) -> Option<[f64; 3]> {
        let (px, pz) = (floor(at[0]), floor(at[2]));
        let mut best: Option<(f64, (i32, i32, i32))> = None;
        for x in px - SEARCH..=px + SEARCH {
            for z in pz - SEARCH..=pz + SEARCH {
                if !w.chunk_loaded(x >> 4, z >> 4) {
                    continue;
                }
                let mut y = 127;
                while y >= 0 {
                    if w.id(x, y, z) == PORTAL {
                        while w.id(x, y - 1, z) == PORTAL {
                            y -= 1;
                        }
                        let d = square_distance(at, x, y, z);
                        if best.is_none_or(|(b, _)| d < b) {
                            best = Some((d, (x, y, z)));
                        }
                    }
                    y -= 1;
                }
            }
        }
        let (_, (x, y, z)) = best?;
        // Stand between the two columns of the portal.
        let lean = |dx, dz| if w.id(x + dx, y, z + dz) == PORTAL { 0.5 } else { 0.0 };
        Some([
            centre(x) - lean(-1, 0) + lean(1, 0),
            centre(y),
            centre(z) - lean(0, -1) + lean(0, 1),
        ])
    }

    /// Builds a portal at the closest site with room around it, else the closest site that just fits, else on a
    /// small platform in mid air.
    pub fn build(&mut self, w: &mut impl EditSpace, at: [f64; 3]) {
        let first = self.rand.next_i32_bound(4);
        let mut site = Self::nearest_site(w, at, first, 4, 3);
        if site.is_none() {
            site = Self::nearest_site(w, at, first, 2, 1);
        }
        let site = site.unwrap_or_else(|| {
            let y = floor(at[1]).clamp(70, 118);
            let site = Site { at: (floor(at[0]), y, floor(at[2])), turn: 0 };
            for out in -1..=1 {
                for a in 1..3 {
                    for up in -1..3 {
                        let (x, y, z) = site.cell(a, out, up);
                        w.set(x, y, z, if up < 0 { OBSIDIAN } else { AIR });
                    }
                }
            }
            site
        });
        // Four passes, so that anything the neighbour updates knocked out is put back.
        for _ in 0..4 {
            w.mute(true);
            for a in 0..4 {
                for up in -1..4 {
                    let (x, y, z) = site.cell(a, 0, up);
                    let frame = a == 0 || a == 3 || up == -1 || up == 3;
                    w.set(x, y, z, if frame { OBSIDIAN } else { PORTAL });
                }
            }
            w.mute(false);
            for a in 0..4 {
                for up in -1..4 {
                    let (x, y, z) = site.cell(a, 0, up);
                    let id = w.id(x, y, z);
                    w.notify_neighbors(x, y, z, id);
                }
            }
        }
    }

    /// Tries `turns` directions starting at `first` on every floor within 16 blocks. When one direction does
    /// not fit, the remaining ones on that floor are skipped.
    fn nearest_site(w: &impl EditSpace, at: [f64; 3], first: i32, turns: i32, depth: i32) -> Option<Site> {
        let (px, pz) = (floor(at[0]), floor(at[2]));
        let mut best: Option<(f64, Site)> = None;
        for x in px - BUILD..=px + BUILD {
            for z in pz - BUILD..=pz + BUILD {
                let mut y = 127;
                while y >= 0 {
                    if w.id(x, y, z) == AIR {
                        // Beta's search for a small site (`turns` 2) does not stop at the bottom, and never
                        // ends in a column that is open to the void.
                        while y > 0 && w.id(x, y - 1, z) == AIR {
                            y -= 1;
                        }
                        for turn in first..first + turns {
                            let site = Site { at: (x, y, z), turn: turn % turns };
                            if !site.is_free(w, depth) {
                                break;
                            }
                            let d = square_distance(at, x, y, z);
                            if best.is_none_or(|(b, _)| d < b) {
                                best = Some((d, site));
                            }
                        }
                    }
                    y -= 1;
                }
            }
        }
        best.map(|(_, site)| site)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_in_a_portal_takes_four_seconds() {
        let mut t = PortalTimer { cooldown: 0, ..Default::default() };
        let mut ticks = 0;
        loop {
            t.touch();
            let step = t.tick();
            assert_eq!(step.trigger_sound, ticks == 0);
            ticks += 1;
            if step.travel {
                break;
            }
        }
        // 80 steps of 0.0125 fall just short of 1.0 in single precision.
        assert_eq!(ticks, 81);
        assert_eq!(t.cooldown, 9);
    }

    #[test]
    fn arrival_portal_waits_until_the_player_leaves() {
        let mut t = PortalTimer::default();
        for _ in 0..100 {
            t.touch();
            assert!(!t.tick().travel);
        }
        for _ in 0..9 {
            t.tick();
        }
        t.touch();
        assert!(t.tick().trigger_sound);
    }

    #[test]
    fn scaling_and_respawn() {
        let (dim, at) = destination(Dimension::Overworld, [80.0, 64.0, -16.0]);
        assert_eq!((dim, at[0], at[2]), (Dimension::Nether, 10.0, -2.0));
        let (dim, at) = destination(Dimension::Nether, [10.0, 64.0, -2.0]);
        assert_eq!((dim, at[0], at[2]), (Dimension::Overworld, 80.0, -16.0));
        assert_eq!(respawn_dimension(Dimension::Nether), Dimension::Overworld);
        assert_eq!(respawn_dimension(Dimension::Overworld), Dimension::Overworld);
    }
}
