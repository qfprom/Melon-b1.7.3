use crate::world::World;
use std::collections::BTreeMap;

/// Overworld flow timing and reach. Water ticks every 5 game ticks and flows 7 blocks from a source;
/// lava ticks every 30 and flows 3 blocks. (Reach values are from memory of Beta behaviour, not yet
/// measured against the jar; see KNOWN_DIFFERENCES.)
pub const WATER_DELAY: u64 = 5;
pub const LAVA_DELAY: u64 = 30;
const WATER_REACH: u8 = 7;
const LAVA_REACH: u8 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Water, Lava }

fn kind_of(id: u8) -> Option<Kind> {
    match id { 8 | 9 => Some(Kind::Water), 10 | 11 => Some(Kind::Lava), _ => None }
}
fn flowing_id(k: Kind) -> u8 { match k { Kind::Water => 8, Kind::Lava => 10 } }
fn delay(k: Kind) -> u64 { match k { Kind::Water => WATER_DELAY, Kind::Lava => LAVA_DELAY } }
fn reach(k: Kind) -> u8 { match k { Kind::Water => WATER_REACH, Kind::Lava => LAVA_REACH } }

/// Flow level: 0 for sources (still blocks, or meta 0), otherwise the flowing meta value.
fn level(id: u8, meta: u8) -> u8 {
    if id == 9 || id == 11 || meta == 0 { 0 } else { meta.min(7) }
}

/// Advances every fluid block within `r` of (cx,cy,cz). Call once per game tick; each fluid
/// only acts on its own delay. `tick` is the global game tick.
pub fn tick_fluids_around(world: &mut World, cx: i32, cy: i32, cz: i32, r: i32, tick: u64) {
    // Collect all changes first so flow advances one block per step, not across the whole area at once.
    // Key: position. Value: (id, meta). When two writes hit one cell, keep the lower flow level.
    let mut writes: BTreeMap<(i32, i32, i32), (u8, u8)> = BTreeMap::new();
    let mut put = |w: &mut BTreeMap<(i32, i32, i32), (u8, u8)>, p: (i32, i32, i32), id: u8, meta: u8| {
        let keep = match w.get(&p) {
            Some(&(oid, ometa)) => kind_of(oid).is_some() && level(oid, ometa) <= level(id, meta),
            None => false,
        };
        if !keep { w.insert(p, (id, meta)); }
    };
    for y in (cy - r).max(1)..=(cy + r).min(126) {
        for z in (cz - r)..=(cz + r) {
            for x in (cx - r)..=(cx + r) {
                let id = world.get_block(x, y, z).unwrap_or(0);
                let Some(k) = kind_of(id) else { continue };
                if tick % delay(k) != 0 { continue; }
                let meta = world.get_block_meta(x, y, z).unwrap_or(0);
                let lvl = level(id, meta);
                // Falling: a fluid cell over air pours straight down and does not spread sideways.
                let below = world.get_block(x, y - 1, z).unwrap_or(1);
                if below == 0 {
                    put(&mut writes, (x, y - 1, z), flowing_id(k), 1);
                    continue;
                }
                if let Some(other) = kind_of(below) {
                    if other != k {
                        put(&mut writes, (x, y - 1, z), 4, 0);
                        continue;
                    }
                    // same fluid below: no vertical pour, but allow sideways spread
                }
                let next = lvl + 1;
                if next > reach(k) { continue; }
                for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                    let nid = world.get_block(nx, y, nz).unwrap_or(1);
                    if nid == 0 {
                        put(&mut writes, (nx, y, nz), flowing_id(k), next);
                    } else if let Some(other) = kind_of(nid) {
                        // Opposite fluid meeting this one turns into cobblestone (Beta behaviour).
                        if other != k {
                            put(&mut writes, (nx, y, nz), 4, 0);
                        }
                    } else if nid == 0 {
                        // unreachable: air handled above
                    }
                }
            }
        }
    }
    for ((x, y, z), (id, meta)) in writes {
        // Only overwrite air or fluid; never replace solid blocks with a fluid.
        let cur = world.get_block(x, y, z).unwrap_or(1);
        if cur == 0 || kind_of(cur).is_some() || (id == 4 && kind_of(cur).is_some()) {
            world.set_block(x, y, z, id, meta);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;

    fn floor_world(y_floor: usize) -> World {
        let mut w = World::new();
        let mut c = Chunk::new(0, 0);
        for x in 0..16 { for z in 0..16 { c.set_block_id(x, y_floor, z, 1).unwrap(); } }
        w.put_chunk(c);
        w
    }

    #[test]
    fn water_flows_down_and_sideways() {
        let mut w = floor_world(40);
        w.set_block(8, 45, 8, 9, 0); // water source
        for k in 1..=10 { tick_fluids_around(&mut w, 8, 45, 8, 6, k * WATER_DELAY); }
        assert_eq!(w.get_block(8, 44, 8), Some(8));
        assert_eq!(w.get_block(9, 45, 8), Some(8));
    }

    #[test]
    fn lava_flows_only_three_blocks() {
        let mut w = floor_world(40);
        w.set_block(8, 41, 8, 11, 0); // lava source on the floor
        for k in 1..=8 { tick_fluids_around(&mut w, 8, 41, 8, 8, k * LAVA_DELAY); }
        assert_eq!(w.get_block(11, 41, 8), Some(10), "reaches 3 blocks");
        assert_eq!(w.get_block(12, 41, 8), Some(0), "stops at 3 blocks");
    }

    #[test]
    fn water_meeting_lava_makes_cobblestone() {
        let mut w = floor_world(40);
        w.set_block(8, 41, 8, 9, 0); // water source
        w.set_block(9, 41, 8, 11, 0); // lava source next to it
        tick_fluids_around(&mut w, 8, 41, 8, 4, LAVA_DELAY); // multiple of 5 and 30
        assert_eq!(w.get_block(9, 41, 8), Some(4));
    }

    #[test]
    fn water_falling_into_lava_makes_cobblestone() {
        let mut w = floor_world(40);
        w.set_block(8, 42, 8, 11, 0); // lava below
        w.set_block(8, 43, 8, 9, 0);  // water above
        tick_fluids_around(&mut w, 8, 43, 8, 4, WATER_DELAY);
        assert_eq!(w.get_block(8, 42, 8), Some(4));
    }
}
