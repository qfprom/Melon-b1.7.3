//! Dimensions: the rules that differ between them, Nether generation, portals and travel.
//!
//! The Sky dimension exists in the real game's code but nothing leads to it. It is kept here for parity of
//! that code and must not be offered to players.

pub mod blocks;
pub mod colors;
pub mod needle;
pub mod nether;
mod nether_caves;
mod perlin;
pub mod portal;
pub mod sky;
pub mod space;
pub mod travel;

pub use nether::NetherGenerator;
pub use sky::SkyGenerator;
pub use space::{BlockStorage, EditSpace, Reactor};

use blocks::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dimension {
    Nether,
    Overworld,
    /// Unreachable in normal play.
    Sky,
}

impl Dimension {
    /// Id used in saves and packets.
    pub fn id(self) -> i32 {
        match self {
            Self::Nether => -1,
            Self::Overworld => 0,
            Self::Sky => 1,
        }
    }

    pub fn from_id(id: i32) -> Option<Self> {
        [Self::Nether, Self::Overworld, Self::Sky].into_iter().find(|d| d.id() == id)
    }

    /// Sub-folder of the world folder that holds the region files.
    pub fn save_folder(self) -> Option<&'static str> {
        (self == Self::Nether).then_some("DIM-1")
    }

    /// Brightness per light level 0..=15. The Nether is never fully dark.
    pub fn brightness(self) -> [f32; 16] {
        let floor = if self == Self::Nether { 0.1f32 } else { 0.05 };
        std::array::from_fn(|level| {
            let dark = 1.0 - level as f32 / 15.0;
            (1.0 - dark) / (dark * 3.0 + 1.0) * (1.0 - floor) + floor
        })
    }

    /// Sky, sun, moon, stars and clouds are drawn, and beds, clocks and compasses work.
    pub fn has_visible_sky(self) -> bool {
        self != Self::Nether
    }

    /// Fog starts at the camera instead of a quarter of the view distance.
    pub fn fog_starts_at_camera(self) -> bool {
        self == Self::Nether
    }

    /// Blocks carry sky light. When false, sky light stays 0 and no sky light updates run.
    pub fn has_sky_light(self) -> bool {
        self != Self::Nether
    }

    /// A water bucket empties into steam. See [`EVAPORATE_VOLUME`].
    pub fn evaporates_water(self) -> bool {
        self == Self::Nether
    }

    /// Levels a lava flow loses per block.
    pub fn lava_step(self) -> u8 {
        if self == Self::Nether {
            1
        } else {
            2
        }
    }

    /// Players can respawn here and beds are safe. When false a bed explodes and death leads out.
    pub fn allows_respawn(self) -> bool {
        self != Self::Nether
    }

    /// The lower half of the sky is tinted darker than the upper half.
    pub fn has_dark_horizon(self) -> bool {
        self != Self::Sky
    }

    pub fn cloud_height(self) -> f32 {
        if self == Self::Sky {
            8.0
        } else {
            108.0
        }
    }

    /// Whether the world spawn may sit on this ground block (the first block at y 63 or above with air on top).
    pub fn can_spawn_on(self, ground: u8) -> bool {
        match self {
            Self::Overworld => ground == SAND,
            Self::Nether => ground != BEDROCK && is_opaque_cube(ground),
            Self::Sky => blocks_movement(ground),
        }
    }

    /// Position of the sun in 0.0..=1.0: 0 noon, 0.5 midnight.
    pub fn celestial_angle(self, time: i64, partial: f32) -> f32 {
        match self {
            Self::Nether => 0.5,
            Self::Sky => 0.0,
            Self::Overworld => {
                let mut day = ((time % 24000) as i32 as f32 + partial) / 24000.0 - 0.25;
                if day < 0.0 {
                    day += 1.0;
                }
                if day > 1.0 {
                    day -= 1.0;
                }
                let eased = 1.0 - (((day as f64 * std::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
                day + (eased - day) / 3.0
            }
        }
    }
}

/// Sound of water boiling away: `random.fizz` at this volume, with [`evaporate_pitch`] and 8 `largesmoke`.
pub const EVAPORATE_VOLUME: f32 = 0.5;

pub fn evaporate_pitch(rand: &mut crate::java_random::JavaRandom) -> f32 {
    2.6 + (rand.next_f32() - rand.next_f32()) * 0.8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for d in [Dimension::Nether, Dimension::Overworld, Dimension::Sky] {
            assert_eq!(Dimension::from_id(d.id()), Some(d));
        }
        assert_eq!(Dimension::from_id(2), None);
    }
}
