//! Sounds blocks make when walked on, dug, placed and broken, and the numbered world effects.

use melon_core::java_random::JavaRandom;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockSound {
    /// Played when the block breaks or is placed.
    pub break_name: &'static str,
    /// Played for steps, landings and while digging.
    pub step_name: &'static str,
    pub volume: f32,
    pub pitch: f32,
}

impl BlockSound {
    const fn new(break_name: &'static str, step_name: &'static str, pitch: f32) -> Self {
        BlockSound { break_name, step_name, volume: 1.0, pitch }
    }
}

const STONE: BlockSound = BlockSound::new("step.stone", "step.stone", 1.0);
const METAL: BlockSound = BlockSound::new("step.stone", "step.stone", 1.5);
const WOOD: BlockSound = BlockSound::new("step.wood", "step.wood", 1.0);
const GRAVEL: BlockSound = BlockSound::new("step.gravel", "step.gravel", 1.0);
const GRASS: BlockSound = BlockSound::new("step.grass", "step.grass", 1.0);
const CLOTH: BlockSound = BlockSound::new("step.cloth", "step.cloth", 1.0);
const SAND: BlockSound = BlockSound::new("step.gravel", "step.sand", 1.0);
const GLASS: BlockSound = BlockSound::new("random.glass", "step.stone", 1.0);

pub fn block_sound(id: u8) -> BlockSound {
    match id {
        2 | 6 | 18 | 19 | 31 | 32 | 37..=40 | 46 | 59 | 83 => GRASS,
        3 | 13 | 60 | 82 => GRAVEL,
        12 | 88 => SAND,
        5 | 17 | 47 | 50 | 51 | 53 | 54 | 58 | 63..=65 | 68 | 69 | 72 | 75 | 76 | 85 | 86 | 91 | 93..=96 => WOOD,
        20 | 79 | 89 | 90 => GLASS,
        27 | 28 | 41 | 42 | 52 | 57 | 66 | 71 => METAL,
        35 | 78 | 80 | 81 | 92 => CLOTH,
        _ => STONE,
    }
}

/// A positioned sound ready to play.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    pub name: &'static str,
    pub pos: [f64; 3],
    pub volume: f32,
    pub pitch: f32,
}

fn centre(x: i32, y: i32, z: i32) -> [f64; 3] {
    [x, y, z].map(|v| (v as f32 + 0.5) as f64)
}

/// The tapping sound every fourth tick while a block is being dug.
pub fn digging(id: u8, x: i32, y: i32, z: i32) -> Cue {
    let s = block_sound(id);
    Cue { name: s.step_name, pos: centre(x, y, z), volume: (s.volume + 1.0) / 8.0, pitch: s.pitch * 0.5 }
}

pub fn breaking(id: u8, x: i32, y: i32, z: i32) -> Cue {
    let s = block_sound(id);
    Cue { name: s.break_name, pos: centre(x, y, z), volume: (s.volume + 1.0) / 2.0, pitch: s.pitch * 0.8 }
}

/// Sound of a numbered world effect. Records (1005) and smoke (2000) have none here.
/// `rng` is the world's generator; `coin` decides between the two door sounds.
pub fn effect(id: i32, x: i32, y: i32, z: i32, data: i32, rng: &mut JavaRandom, coin: f64) -> Option<Cue> {
    let corner = [x as f64, y as f64, z as f64];
    let middle = [x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5];
    Some(match id {
        1000 => Cue { name: "random.click", pos: corner, volume: 1.0, pitch: 1.0 },
        1001 => Cue { name: "random.click", pos: corner, volume: 1.0, pitch: 1.2 },
        1002 => Cue { name: "random.bow", pos: corner, volume: 1.0, pitch: 1.2 },
        1003 => {
            let name = if coin < 0.5 { "random.door_open" } else { "random.door_close" };
            Cue { name, pos: middle, volume: 1.0, pitch: rng.next_f32() * 0.1 + 0.9 }
        }
        1004 => {
            let spread = rng.next_f32() - rng.next_f32();
            Cue { name: "random.fizz", pos: centre(x, y, z), volume: 0.5, pitch: 2.6 + spread * 0.8 }
        }
        2001 if data & 255 > 0 => breaking((data & 255) as u8, x, y, z),
        _ => return None,
    })
}

/// Places and speeds of the smoke a dispenser blows out (effect 2000). `data` is the side it faces,
/// as a cell of a 3x3 grid. All ten puffs draw from the world's generator.
pub fn dispenser_smoke(x: i32, y: i32, z: i32, data: i32, rng: &mut JavaRandom) -> [([f64; 3], [f64; 3]); 10] {
    let side = [data % 3 - 1, data / 3 % 3 - 1].map(f64::from);
    let mouth = [x as f64 + side[0] * 0.6 + 0.5, y as f64 + 0.5, z as f64 + side[1] * 0.6 + 0.5];
    std::array::from_fn(|_| {
        let speed = rng.next_f64() * 0.2 + 0.01;
        let mut spread = || rng.next_f64() - 0.5;
        let pos = [
            mouth[0] + side[0] * 0.01 + spread() * side[1] * 0.5,
            mouth[1] + spread() * 0.5,
            mouth[2] + side[1] * 0.01 + spread() * side[0] * 0.5,
        ];
        let motion = [side[0] * speed, -0.03, side[1] * speed].map(|v| v + rng.next_gaussian() * 0.01);
        (pos, motion)
    })
}

/// Name of the record an item holds, for effect 1005.
pub fn record_name(item: i32) -> Option<&'static str> {
    match item {
        2256 => Some("13"),
        2257 => Some("cat"),
        _ => None,
    }
}
