use crate::world::World;

pub fn overworld_to_nether(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(8), z.div_euclid(8))
}

pub fn nether_to_overworld(x: i32, z: i32) -> (i32, i32) {
    (x * 8, z * 8)
}

/// Checks if a 4x5 obsidian (id 49) portal frame exists with bottom-left at (x, y, z)
/// along either the X axis (x_axis = true) or Z axis (x_axis = false).
pub fn is_portal_frame(world: &World, x: i32, y: i32, z: i32, x_axis: bool) -> bool {
    let (dx, dz) = if x_axis { (1, 0) } else { (0, 1) };
    for u in 0..4 {
        for v in 0..5 {
            let is_border = u == 0 || u == 3 || v == 0 || v == 4;
            let is_corner = (u == 0 || u == 3) && (v == 0 || v == 4);
            if is_corner { continue; }
            let id = world.get_block(x + u * dx, y + v, z + u * dz).unwrap_or(0);
            if is_border && id != 49 {
                return false;
            }
            if !is_border && id != 0 && id != 90 {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;

    #[test]
    fn nether_coordinate_scaling() {
        assert_eq!(overworld_to_nether(80, -16), (10, -2));
        assert_eq!(nether_to_overworld(10, -2), (80, -16));
    }

    #[test]
    fn detects_4x5_obsidian_portal_frame() {
        let mut w = World::new();
        w.chunks.insert((0, 0), Chunk::new(0, 0));
        for u in 0..4 {
            for v in 0..5 {
                let is_border = u == 0 || u == 3 || v == 0 || v == 4;
                let is_corner = (u == 0 || u == 3) && (v == 0 || v == 4);
                if is_border && !is_corner {
                    w.set_block(4 + u, 64 + v, 4, 49, 0);
                }
            }
        }
        assert!(is_portal_frame(&w, 4, 64, 4, true));
        assert!(!is_portal_frame(&w, 4, 64, 4, false));
    }
}
