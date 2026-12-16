#[derive(Debug, Clone, PartialEq)]
pub struct SoundEvent {
    pub name: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub volume: f32,
    pub pitch: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleEvent {
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub fn block_break_sound(block_id: u8) -> &'static str {
    match block_id {
        2 | 3 | 12 | 13 => "dig.grass",
        5 | 17 | 47 | 53 | 54 | 58 => "dig.wood",
        20 => "random.glass",
        _ => "dig.stone",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_name_for_block_break() {
        assert_eq!(block_break_sound(1), "dig.stone");
        assert_eq!(block_break_sound(2), "dig.grass");
        assert_eq!(block_break_sound(5), "dig.wood");
        assert_eq!(block_break_sound(20), "random.glass");
    }

    #[test]
    fn particle_event_records_position() {
        let p = ParticleEvent { kind: "smoke", x: 1.5, y: 64.0, z: -2.5 };
        assert_eq!(p.kind, "smoke");
        assert_eq!(p.y, 64.0);
    }
}
