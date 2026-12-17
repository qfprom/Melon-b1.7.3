use crate::java_random::JavaRandom;
use crate::noise::{OctaveNoise, OctaveSimplexNoise};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BetaBiome {
    Rainforest,
    Swampland,
    SeasonalForest,
    Forest,
    Savanna,
    Shrubland,
    Taiga,
    Desert,
    Plains,
    IceDesert,
    Tundra,
    Hell,
    Sky,
}

impl BetaBiome {
    /// Top/filler blocks (kd.p / kd.q). Evidence: kd ctor sets p=uu.v (grass), q=uu.w (dirt);
    /// kd.a() sets desert(h) and iceDesert(j) to p=q=uu.F (sand).
    pub fn top_filler(self) -> (u8, u8) {
        match self {
            BetaBiome::Desert | BetaBiome::IceDesert => (12, 12), // sand/sand
            _ => (2, 3), // grass/dirt
        }
    }
}

/// Mapped from kd.a(float temp, float hum) (bytecode). Input humidity is multiplied by temp inside.
/// kd biome lookup table (64x64), extracted from Beta 1.7.3 jar (kd static table).
/// Index = i + j*64 where i=(temp*63) and j=((hum*temp)*63), clamped 0..63.
const KD_BIOME_TABLE: [BetaBiome; 4096] = [
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Desert,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Desert,BetaBiome::Desert,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Savanna,BetaBiome::Savanna,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Plains,BetaBiome::Plains,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Shrubland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::SeasonalForest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::SeasonalForest,BetaBiome::Rainforest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Rainforest,BetaBiome::Rainforest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Rainforest,BetaBiome::Rainforest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Rainforest,BetaBiome::Rainforest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Rainforest,BetaBiome::Rainforest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Forest,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Rainforest,BetaBiome::Rainforest,
BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Tundra,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Taiga,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Swampland,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Forest,BetaBiome::Rainforest,BetaBiome::Rainforest,
];

/// Mapped from kd.a(float,float) bytecode (Beta 1.7.3).
/// Note: Java also has kd.a(double,double) table lookup; worldgen uses the float threshold version.
pub fn biome_from_climate(temp: f32, mut hum: f32) -> BetaBiome {
    hum *= temp;
    if temp < 0.1 { return BetaBiome::Tundra; } // k
    if hum < 0.2 {
        if temp < 0.5 { return BetaBiome::Tundra; } // k
        if temp < 0.95 { return BetaBiome::Savanna; } // e
        return BetaBiome::Desert; // h
    }
    if hum > 0.5 && temp < 0.7 { return BetaBiome::Swampland; } // b
    if temp < 0.5 { return BetaBiome::Taiga; } // g
    if temp < 0.97 {
        if hum < 0.35 { return BetaBiome::Shrubland; } // f
        return BetaBiome::Forest; // d
    }
    if hum < 0.45 { return BetaBiome::Plains; } // i
    if hum < 0.9 { return BetaBiome::SeasonalForest; } // c
    BetaBiome::Rainforest // a
}

/// Same as biome_from_climate (kept for call-site compatibility).
pub fn biome_from_climate_64(temp: f64, hum: f64) -> BetaBiome {
    biome_from_climate(temp as f32, hum as f32)
}

/// Biome climate source mapped from xv (WorldChunkManager).
/// Temperature/humidity noise generation is bytecode-mapped and real-jar hash-tested.
/// Biome lookup is bytecode-mapped from kd.a(float,float); top/filler wired for sand/grass-dirt.
#[derive(Clone, Debug)]
pub struct BiomeSource {
    e: OctaveSimplexNoise, // temp noise (seed*9871, 4)
    f: OctaveSimplexNoise, // humidity noise (seed*39811, 4)
    g: OctaveSimplexNoise, // detail noise (seed*543321, 2)
}

impl BiomeSource {
    pub fn new(seed: i64) -> Self {
        Self {
            e: OctaveSimplexNoise::new(&mut JavaRandom::new(seed.wrapping_mul(9871)), 4),
            f: OctaveSimplexNoise::new(&mut JavaRandom::new(seed.wrapping_mul(39811)), 4),
            g: OctaveSimplexNoise::new(&mut JavaRandom::new(seed.wrapping_mul(543321)), 2),
        }
    }

    /// Mapped from xv.a(double[], int x, int z, int xSize, int zSize) temperature formula.
    /// Reference: seed=12345, x=0,z=0,16x16 => hash 303456976401926490.
    pub fn get_temperatures(&self, x: i32, z: i32, x_size: i32, z_size: i32) -> Vec<f64> {
        let n = (x_size * z_size) as usize;
        let mut out = vec![0.0f64; n];
        self.e.fill_2d(&mut out, x as f64, z as f64, x_size, z_size, 0.02500000037252903, 0.02500000037252903, 0.25);
        let mut c = vec![0.0f64; n];
        self.g.fill_2d(&mut c, x as f64, z as f64, x_size, z_size, 0.25, 0.25, 0.5882352941176471);
        let mut idx = 0usize;
        for _xi in 0..x_size {
            for _zi in 0..z_size {
                let d9 = c[idx] * 1.1 + 0.5;
                let d11 = 0.01;
                let d13 = 1.0 - d11;
                let mut d15 = (out[idx] * 0.15 + 0.7) * d13 + d9 * d11;
                d15 = 1.0 - (1.0 - d15) * (1.0 - d15);
                if d15 < 0.0 { d15 = 0.0; }
                if d15 > 1.0 { d15 = 1.0; }
                out[idx] = d15;
                idx += 1;
            }
        }
        out
    }

    /// Mapped from xv humidity part of a(kd[],int,int,int,int).
    /// Not yet real-jar hash-validated (kd biome lookup blocks easy harness).
    pub fn get_humidities(&self, x: i32, z: i32, x_size: i32, z_size: i32) -> Vec<f64> {
        let n = (x_size * z_size) as usize;
        let mut out = vec![0.0f64; n];
        self.f.fill_2d(&mut out, x as f64, z as f64, x_size, z_size, 0.05000000074505806, 0.05000000074505806, 0.3333333333333333);
        let mut c = vec![0.0f64; n];
        self.g.fill_2d(&mut c, x as f64, z as f64, x_size, z_size, 0.25, 0.25, 0.5882352941176471);
        let mut idx = 0usize;
        for _xi in 0..x_size {
            for _zi in 0..z_size {
                let d9 = c[idx] * 1.1 + 0.5;
                let d11 = 0.002;
                let d13 = 1.0 - d11;
                let mut d17 = (out[idx] * 0.15 + 0.5) * d13 + d9 * d11;
                if d17 < 0.0 { d17 = 0.0; }
                if d17 > 1.0 { d17 = 1.0; }
                out[idx] = d17;
                idx += 1;
            }
        }
        out
    }

    /// Returns (temps, humidities, top_map, fill_map) for a 16x16 chunk.
    /// Temps/humidities are in xv layout (index = x*16+z, x outer / z inner).
    /// Top/fill maps are in yf-surface layout (index = x + z*16) for direct use by generate_surface.
    /// Biome top/filler is selected by bytecode-mapped kd.a(temp,hum) but still coarse (no rare biomes beyond formula).
    pub fn sample_chunk(&self, cx: i32, cz: i32) -> ([f64; 256], [f64; 256], [u8; 256], [u8; 256]) {
        let t = self.get_temperatures(cx * 16, cz * 16, 16, 16);
        let h = self.get_humidities(cx * 16, cz * 16, 16, 16);
        let mut temps = [0.5f64; 256];
        let mut hums = [0.5f64; 256];
        temps.copy_from_slice(&t);
        hums.copy_from_slice(&h);
        let mut top = [2u8; 256];
        let mut fill = [3u8; 256];
        for x in 0..16usize {
            for z in 0..16usize {
                let xv_idx = x * 16 + z;
                let biome = biome_from_climate(t[xv_idx] as f32, h[xv_idx] as f32);
                let (tp, fl) = biome.top_filler();
                let surf_idx = x + z * 16; // yf surface indexing
                top[surf_idx] = tp;
                fill[surf_idx] = fl;
            }
        }
        (temps, hums, top, fill)
    }
}

/// Early Beta terrain density generator mapped from yf (overworld ChunkProviderGenerate).
/// This is a partial, in-progress parity implementation. Density field is real-jar hash-matched
/// for one reference case; surface pass is bytecode-mapped but not jar-reference-validated.
pub struct BetaTerrainGenerator {
    k: OctaveNoise, // 16
    l: OctaveNoise, // 16
    m: OctaveNoise, // 8
    n: OctaveNoise, // 4
    o: OctaveNoise, // 4
    a: OctaveNoise, // 10
    b: OctaveNoise, // 16
    _c: OctaveNoise, // 8
    g: Vec<f64>,
    h: Vec<f64>,
    d: Vec<f64>,
    e: Vec<f64>,
    f: Vec<f64>,
    rand: JavaRandom,
}

impl BetaTerrainGenerator {
    pub fn new(seed: i64) -> Self {
        let mut rand = JavaRandom::new(seed);
        let k = OctaveNoise::new(&mut rand, 16);
        let l = OctaveNoise::new(&mut rand, 16);
        let m = OctaveNoise::new(&mut rand, 8);
        let n = OctaveNoise::new(&mut rand, 4);
        let o = OctaveNoise::new(&mut rand, 4);
        let a = OctaveNoise::new(&mut rand, 10);
        let b = OctaveNoise::new(&mut rand, 16);
        let c = OctaveNoise::new(&mut rand, 8);
        Self { k,l,m,n,o,a,b,_c:c, g:Vec::new(),h:Vec::new(),d:Vec::new(),e:Vec::new(),f:Vec::new(), rand }
    }

    /// Approx tree-density noise (yf field c usage in populate). Mapping not fully validated.
    pub fn tree_density_noise(&self, x: f64, z: f64) -> f64 {
        self._c.noise2(x, z)
    }

    /// Mapped from yf.a(double[], int x, int y, int z, int xSize, int ySize, int zSize)
    /// Reference: seed=12345, x=0,y=0,z=0,sx=5,sy=17,sz=5, const temp/humidity 0.5 => hash -4933882312571535651
    pub fn generate_density(&mut self, x: i32, y: i32, z: i32, x_size: i32, y_size: i32, z_size: i32, temps: &[f64], humidities: &[f64]) -> Vec<f64> {
        let len = (x_size * y_size * z_size) as usize;
        let mut out = vec![0.0f64; len];
        let d8 = 684.412f64;
        let d10 = 684.412f64;

        self.g = vec![0.0; (x_size * z_size) as usize];
        self.h = vec![0.0; (x_size * z_size) as usize];
        // 2D fills (uf.a(double[],int,int,int,int,double,double,double))
        self.a.fill_2d(&mut self.g, x, z, x_size, z_size, 1.121, 1.121, 0.5);
        self.b.fill_2d(&mut self.h, x, z, x_size, z_size, 200.0, 200.0, 0.5);

        self.d = vec![0.0; len];
        self.e = vec![0.0; len];
        self.f = vec![0.0; len];
        self.m.fill_3d(&mut self.d, x as f64, y as f64, z as f64, x_size, y_size, z_size, d8/80.0, d10/160.0, d8/80.0);
        self.k.fill_3d(&mut self.e, x as f64, y as f64, z as f64, x_size, y_size, z_size, d8, d10, d8);
        self.l.fill_3d(&mut self.f, x as f64, y as f64, z as f64, x_size, y_size, z_size, d8, d10, d8);

        let mut idx14 = 0usize;
        let mut idx15 = 0usize;
        let step16 = 16 / x_size; // integer division as in bytecode
        for xi in 0..x_size {
            let i18 = xi * step16 + step16 / 2;
            for zi in 0..z_size {
                let i20 = zi * step16 + step16 / 2;
                let biome_idx = (i18 * 16 + i20) as usize; // bytecode: i18*16 + i20 (x*16+z)
                let temp = temps.get(biome_idx).copied().unwrap_or(0.5);
                let hum = humidities.get(biome_idx).copied().unwrap_or(0.5);
                let d23 = hum * temp;
                let mut d25 = 1.0 - d23;
                d25 = d25 * d25;
                d25 = d25 * d25;
                d25 = 1.0 - d25;
                let mut d27 = (self.g[idx15] + 256.0) / 512.0;
                d27 *= d25;
                if d27 > 1.0 { d27 = 1.0; }
                let mut d29 = self.h[idx15] / 8000.0;
                if d29 < 0.0 { d29 = -d29 * 0.3; }
                d29 = d29 * 3.0 - 2.0;
                if d29 < 0.0 {
                    d29 /= 2.0;
                    if d29 < -1.0 { d29 = -1.0; }
                    d29 /= 1.4;
                    d29 /= 2.0;
                    d27 = 0.0;
                } else {
                    if d29 > 1.0 { d29 = 1.0; }
                    d29 /= 8.0;
                }
                if d27 < 0.0 { d27 = 0.0; }
                d27 += 0.5;
                d29 = d29 * (y_size as f64) / 16.0;
                let d31 = (y_size as f64) / 2.0 + d29 * 4.0;
                idx15 += 1;
                for yi in 0..y_size {
                    let mut d36 = ((yi as f64) - d31) * 12.0 / d27;
                    if d36 < 0.0 { d36 *= 4.0; }
                    let d38 = self.e[idx14] / 512.0;
                    let d40 = self.f[idx14] / 512.0;
                    let d42 = (self.d[idx14] / 10.0 + 1.0) / 2.0;
                    let mut val = if d42 < 0.0 { d38 }
                        else if d42 > 1.0 { d40 }
                        else { d38 + (d40 - d38) * d42 };
                    val -= d36;
                    if yi > y_size - 4 {
                        let d44 = (((yi - (y_size - 4)) as f32) / 3.0f32) as f64;
                        val = val * (1.0 - d44) + -10.0 * d44;
                    }
                    out[idx14] = val;
                    idx14 += 1;
                }
            }
        }
        out
    }

    /// Mapped from yf.a(int cx,int cz, byte[] blocks, kd[] biomes, double[] temps) shape pass.
/// NOTE: stone(1) when density>0 else air(0) per bytecode; biome/temps not used in this pass.
/// Not fully parity-validated; surface pass needed for water/grass/dirt/bedrock.
    pub fn generate_shape(&mut self, cx: i32, cz: i32, temps: &[f64], hums: &[f64]) -> Vec<u8> {
        let mut blocks = vec![0u8; 16*128*16];
        let q = self.generate_density(cx * 4, 0, cz * 4, 5, 17, 5, temps, hums);
        let mut _i11 = 0usize;
        for ix in 0..4 {
            for iz in 0..4 {
                for iy in 0..16 {
                    let step_y = 0.125f64;
                    let mut d16 = q[((ix + 0) * 5 + (iz + 0)) * 17 + (iy + 0)];
                    let mut d18 = q[((ix + 0) * 5 + (iz + 1)) * 17 + (iy + 0)];
                    let mut d20 = q[((ix + 1) * 5 + (iz + 0)) * 17 + (iy + 0)];
                    let mut d22 = q[((ix + 1) * 5 + (iz + 1)) * 17 + (iy + 0)];
                    let d24 = (q[((ix + 0) * 5 + (iz + 0)) * 17 + (iy + 1)] - d16) * step_y;
                    let d26 = (q[((ix + 0) * 5 + (iz + 1)) * 17 + (iy + 1)] - d18) * step_y;
                    let d28 = (q[((ix + 1) * 5 + (iz + 0)) * 17 + (iy + 1)] - d20) * step_y;
                    let d30 = (q[((ix + 1) * 5 + (iz + 1)) * 17 + (iy + 1)] - d22) * step_y;
                    for sy in 0..8 {
                        let step_x = 0.25f64;
                        let mut v35 = d16;
                        let mut v37 = d18;
                        let v39 = (d20 - d16) * step_x;
                        let v41 = (d22 - d18) * step_x;
                        for sx in 0..4 {
                            let mut index = ((sx + ix * 4) << 11) | ((iz * 4) << 7) | (iy * 8 + sy);

                            let step_z = 0.25f64;
                            let mut dens = v35;
                            let v50 = (v37 - v35) * step_z;
                            for sz in 0..4 {
                                let y = (iy * 8 + sy) as i32;
                                let mut block_id = 0u8;
                                if y < 64 { // i7 (sea level) in yf shape pass
                                    let tx = (ix * 4 + sx) as usize;
                                    let tz = (iz * 4 + sz) as usize;
                                    let tempv = temps[tx * 16 + tz];
                                    // Java: if (temp < 0.5 && y >= 63) ice (uu.aU=79) else water (uu.C=9)
                                    if tempv < 0.5 && y >= 63 {
                                        block_id = 79;
                                    } else {
                                        block_id = 9;
                                    }
                                }
                                if dens > 0.0 {
                                    block_id = 1; // stone
                                }
                                blocks[index as usize] = block_id;
                                index += 128;
                                dens += v50;
                            }
                            v35 += v39;
                            v37 += v41;
                        }
                        d16 += d24;
                        d18 += d26;
                        d20 += d28;
                        d22 += d30;
                    }
                    _i11 += 1;
                }
            }
        }
        blocks
    }

    /// Mapped from yf.a(int cx,int cz, byte[] blocks, kd[] biomes) surface pass.
    /// `top_map`/`fill_map` are per-column biome top/filler block IDs (index = x + z*16), matching kd.p/kd.q.
    /// Not full parity: no real biome objects/noise-biome placement, but uses per-column biome blocks.
    pub fn generate_surface(&mut self, cx: i32, cz: i32, blocks: &mut [u8], top_map: &[u8; 256], fill_map: &[u8; 256]) {
        // yf.b() seeds: cx*341873128712L + cz*132897987541L
        let seed = (cx as i64).wrapping_mul(341873128712i64).wrapping_add((cz as i64).wrapping_mul(132897987541i64));
        self.rand.set_seed(seed);
        let sea = 64i32;
        let mut r = vec![0.0f64; 256];
        let mut s = vec![0.0f64; 256];
        let mut t = vec![0.0f64; 256];
        let d6 = 0.03125f64;
        // Java yf.b(): n.a(r, i*16, i2*16, 0.0D, 16,16,1, d6,d6,1.0D) => x=cx*16,y=cz*16,z=0
        self.n.fill_3d(&mut r, (cx*16) as f64, (cz*16) as f64, 0.0, 16, 16, 1, d6, d6, 1.0);
        // n.a(s, i*16, 109.0134D, i2*16, 16,1,16, d6,1.0D,d6)
        self.n.fill_3d(&mut s, (cx*16) as f64, 109.0134, (cz*16) as f64, 16, 1, 16, d6, 1.0, d6);
        // o.a(t, i*16, i2*16, 0.0D, 16,16,1, d6*2, d6*2, d6*2)
        self.o.fill_3d(&mut t, (cx*16) as f64, (cz*16) as f64, 0.0, 16, 16, 1, d6*2.0, d6*2.0, d6*2.0);

        for x in 0..16i32 { // iload 8
            for z in 0..16i32 { // iload 9
                let idx2 = (x + z*16) as usize;
                let sand_noise = r[idx2] + self.rand.next_f64() * 0.2 > 0.0;
                let gravel_noise = s[idx2] + self.rand.next_f64() * 0.2 > 3.0;
                let depth = ((t[idx2] / 3.0) + 3.0 + self.rand.next_f64() * 0.25) as i32;
                let mut remaining = -1i32;
                let biome_top = top_map[idx2];
                let biome_fill = fill_map[idx2];
                let mut top_b = biome_top;
                let mut fill_b = biome_fill;
                for y in (0..=127i32).rev() {
                    let index = ((x * 16 + z) * 128 + y) as usize; // (x<<11 | z<<7 | y)
                    if y <= 0 + self.rand.next_i32_bound(5) {
                        blocks[index] = 7; // bedrock
                        continue;
                    }
                    let cur = blocks[index];
                    if cur == 0 {
                        remaining = -1;
                    } else if cur == 1 { // stone
                        if remaining == -1 {
                            if depth <= 0 {
                                top_b = 0;
                                fill_b = 1;
                            } else if y >= sea - 4 && y <= sea + 1 {
                                top_b = biome_top;
                                fill_b = biome_fill;
                                if gravel_noise { top_b = 0; fill_b = 13; } // gravel
                                if sand_noise { top_b = 12; fill_b = 12; } // sand
                            }
                            if y < sea && top_b == 0 {
                                top_b = 9; // water (D/E)
                            }
                            remaining = depth;
                            if y >= sea - 1 {
                                blocks[index] = top_b;
                            } else {
                                blocks[index] = fill_b;
                            }
                        } else if remaining > 0 {
                            remaining -= 1;
                            blocks[index] = fill_b;
                            if remaining == 0 && fill_b == 12 { // sand -> sandstone
                                remaining = self.rand.next_i32_bound(4);
                                fill_b = 24;
                            }
                        }
                    }
                }
            }
        }
    }
}
