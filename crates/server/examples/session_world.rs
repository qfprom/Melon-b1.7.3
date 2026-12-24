//! World for tools/test_server_session_parity.py and tests/client_session.rs.
//!
//! `make DIR`: a flat save with the blocks and players that the session needs.
//! `hash DIR`: a hash of the block and metadata arrays of every saved chunk around the origin.

use melon_core::net::adapter::{self, EntityIds, PlayerRecord, ServerWorld, Tile, INVENTORY_SIZE};
use melon_core::net::window::Slot;
use melon_core::net::wire::WireItem;
use melon_core::world::{Chunk, NibbleArray};
use std::path::Path;

/// Half the width of the flat area in chunks.
const RADIUS: i32 = 5;
const GROUND: usize = 64;

fn flat_chunk(cx: i32, cz: i32) -> Chunk {
    let mut chunk = Chunk::new(cx, cz);
    let mut sky = vec![0u8; 16384];
    for column in 0..256 {
        for y in 0..128 {
            chunk.blocks[column << 7 | y] = match y { 0 => 7, 1..=59 => 1, 60..GROUND => 3, _ => 0 };
            if y >= GROUND {
                sky[(column << 7 | y) >> 1] |= if y % 2 == 0 { 0x0F } else { 0xF0 };
            }
        }
    }
    chunk.sky_light = NibbleArray::from_raw(sky);
    let _ = chunk.recalc_heightmap();
    chunk
}

fn stack(id: i16, count: i8) -> Slot {
    Some(WireItem::new(id, count, 0))
}

fn player(dir: &Path, name: &str, pos: [f64; 3], items: &[(usize, Slot)]) {
    let mut inventory = vec![None; INVENTORY_SIZE];
    items.iter().for_each(|(i, s)| inventory[*i] = *s);
    let record = PlayerRecord {
        pos, motion: [0.0; 3], yaw: 0.0, pitch: 0.0, on_ground: true, fall_distance: 0.0, health: 20, air: 300,
        fire: -20, dimension: 0, sleeping: false, bed: None, inventory,
    };
    adapter::save_player(dir, name, &record).expect("player");
}

pub fn make(dir: &Path) {
    let mut level = adapter::load_level(dir, 1);
    level.spawn = (0, 64, 0);
    level.time = 1000;
    level.rain_time = 1200;
    level.thunder_time = 100_000;
    let mut world = ServerWorld::open(dir, 0, level.clone()).expect("world");
    for cx in -RADIUS..=RADIUS {
        for cz in -RADIUS..=RADIUS {
            world.world.put_chunk(flat_chunk(cx, cz));
            // The change also marks the chunk for saving.
            (0..16).for_each(|x| (0..16).for_each(|z| world.world.set_block(cx * 16 + x, 63, cz * 16 + z, 3, 0)));
            world.set_block((cx * 16, 62, cz * 16), 1, 0);
        }
    }
    world.set_block((6, 64, 12), 58, 0);
    world.set_block((8, 64, 12), 54, 0);
    world.set_block((10, 64, 12), 61, 2);
    world.set_block((12, 64, 12), 23, 2);
    if let Some(Tile::Chest(slots)) = world.tile_mut((8, 64, 12)) {
        slots[0] = stack(17, 8);
        slots[1] = stack(264, 3);
        slots[13] = stack(306, 1);
    }
    // Two beds. The head lies at +z.
    for x in [4, 14] {
        world.set_block((x, 64, 4), 26, 0);
        world.set_block((x, 64, 5), 26, 8);
    }
    // A tower to fall from: the top is ten blocks above the ground.
    (64..74).for_each(|y| world.set_block((30, y, 8), 4, 0));
    // A portal in its frame.
    for x in 19..=22 {
        for y in 64..=68 {
            let frame = x == 19 || x == 22 || y == 64 || y == 68;
            world.set_block((x, y, -10), if frame { 49 } else { 90 }, 0);
        }
    }
    world.save().expect("save");
    adapter::save_level(dir, "world", &level).expect("level");
    player(dir, "alice", [8.5, 64.0, 8.5], &[
        (0, stack(4, 64)), (1, stack(50, 16)), (2, stack(323, 1)), (3, stack(277, 1)), (4, stack(53, 8)), (5, stack(15, 4)),
        (6, stack(263, 4)), (7, stack(324, 1)), (8, stack(320, 1)),
    ]);
    player(dir, "bob", [12.5, 64.0, 8.5], &[(0, stack(276, 1)), (1, stack(44, 10))]);
    player(dir, "carol", [30.5, 74.0, 8.5], &[]);
}

fn hash(dir: &Path) {
    let level = adapter::load_level(dir, 1);
    let mut world = ServerWorld::open(dir, 0, level).expect("world");
    let mut ids = EntityIds::default();
    let java = |a: &[u8]| a.iter().fold(1i32, |h, v| h.wrapping_mul(31).wrapping_add(*v as i8 as i32));
    for cx in -RADIUS..=RADIUS {
        for cz in -RADIUS..=RADIUS {
            world.load_chunk(cx, cz, &mut ids);
            let c = &world.world.chunks[&(cx, cz)];
            println!("{cx},{cz} {} {}", java(&c.blocks), java(c.data.as_raw()));
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["make", dir] => make(Path::new(dir)),
        ["hash", dir] => hash(Path::new(dir)),
        _ => panic!("usage: session_world make|hash DIR"),
    }
}
