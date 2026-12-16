use crate::world::World;

pub const MAX_PISTON_PUSH: usize = 12;

fn is_immovable(id: u8) -> bool {
    matches!(id, 7 | 49) // bedrock, obsidian
}

/// Attempts to push up to 12 blocks starting at (x + dx, y + dy, z + dz) along (dx, dy, dz).
/// Returns true if the push succeeded.
pub fn push_line(world: &mut World, x: i32, y: i32, z: i32, dx: i32, dy: i32, dz: i32) -> bool {
    let mut chain = Vec::new();
    for step in 1..=(MAX_PISTON_PUSH as i32 + 1) {
        let cx = x + dx * step;
        let cy = y + dy * step;
        let cz = z + dz * step;
        if cy < 0 || cy >= 128 {
            return false;
        }
        let id = world.get_block(cx, cy, cz).unwrap_or(0);
        if id == 0 {
            for i in (0..chain.len()).rev() {
                let (bx, by, bz, bid) = chain[i];
                world.set_block(bx + dx, by + dy, bz + dz, bid, 0);
                world.set_block(bx, by, bz, 0, 0);
            }
            return true;
        }
        if is_immovable(id) || chain.len() >= MAX_PISTON_PUSH {
            return false;
        }
        chain.push((cx, cy, cz, id));
    }
    false
}

/// Retracts the block at (x + 2*dx, y + 2*dy, z + 2*dz) into (x + dx, y + dy, z + dz)
/// for a sticky piston. Returns true if a block was retracted.
pub fn retract_sticky(world: &mut World, x: i32, y: i32, z: i32, dx: i32, dy: i32, dz: i32) -> bool {
    let tx = x + dx * 2;
    let ty = y + dy * 2;
    let tz = z + dz * 2;
    if ty < 0 || ty >= 128 {
        return false;
    }
    let id = world.get_block(tx, ty, tz).unwrap_or(0);
    if id == 0 || is_immovable(id) {
        return false;
    }
    world.set_block(x + dx, y + dy, z + dz, id, 0);
    world.set_block(tx, ty, tz, 0, 0);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;

    #[test]
    fn piston_pushes_up_to_12_blocks() {
        let mut w = World::new();
        w.chunks.insert((0, 0), Chunk::new(0, 0));
        for i in 1..=12 {
            w.set_block(i, 64, 4, 1, 0);
        }
        assert!(push_line(&mut w, 0, 64, 4, 1, 0, 0));
        assert_eq!(w.get_block(1, 64, 4).unwrap(), 0);
        assert_eq!(w.get_block(13, 64, 4).unwrap(), 1);
    }

    #[test]
    fn piston_blocked_by_obsidian_or_13_blocks() {
        let mut w = World::new();
        w.chunks.insert((0, 0), Chunk::new(0, 0));
        w.set_block(1, 64, 4, 49, 0); // obsidian
        assert!(!push_line(&mut w, 0, 64, 4, 1, 0, 0));

        for i in 1..=13 {
            w.set_block(i, 65, 4, 1, 0);
        }
        assert!(!push_line(&mut w, 0, 65, 4, 1, 0, 0));
    }

    #[test]
    fn sticky_piston_retracts_adjacent_block() {
        let mut w = World::new();
        w.chunks.insert((0, 0), Chunk::new(0, 0));
        w.set_block(2, 64, 4, 1, 0);
        assert!(retract_sticky(&mut w, 0, 64, 4, 1, 0, 0));
        assert_eq!(w.get_block(1, 64, 4).unwrap(), 1);
        assert_eq!(w.get_block(2, 64, 4).unwrap(), 0);
    }
}
