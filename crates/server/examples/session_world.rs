//! World for tools/test_session_parity.py and tests/client_session.rs.
//!
//! `make DIR`: a flat save with the blocks and players that the session needs.
//! `hash DIR`: a hash of the block and metadata arrays of every saved chunk around the origin.

use melon_core::dimension::Dimension;
use melon_core::entity::player::new_player;
use melon_core::item::ItemStack;
use melon_core::save::WorldSave;
use melon_core::tile_entity::TileEntity;
use melon_core::world::{Chunk, NibbleArray, World};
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
    (chunk.populated, chunk.modified) = (true, true);
    chunk
}

fn stack(id: i16, count: i8) -> Option<ItemStack> {
    Some(ItemStack::new(id, count, 0))
}

fn player(save: &WorldSave, name: &str, [x, y, z]: [f64; 3], items: &[(i16, i8)]) {
    let mut e = new_player(name);
    // The file of a server holds the height of the feet.
    e.y_offset = 0.0;
    e.place_exactly(x, y, z, 0.0, 0.0);
    e.on_ground = true;
    for (slot, (id, count)) in items.iter().enumerate() {
        e.player_mut().inventory.slots[slot] = stack(*id, *count);
    }
    save.save_player(name, &e).expect("player");
}

/// The overworld of a save, without anything that could make new chunks.
fn open(dir: &Path) -> (WorldSave, World) {
    let (root, folder) = (dir.parent().expect("parent"), dir.file_name().expect("name").to_string_lossy());
    let (save, _) = WorldSave::open_served(root, &folder, "world", 1).expect("save");
    let mut world = World::with_seed(1);
    world.store = Some(save.chunks(Dimension::Overworld));
    (save, world)
}

pub fn make(dir: &Path) {
    let (save, mut world) = open(dir);
    world.spawn = (0, 64, 0);
    world.time = 1000;
    (world.weather.rain_time, world.weather.thunder_time) = (1200, 100_000);
    for cx in -RADIUS..=RADIUS {
        for cz in -RADIUS..=RADIUS {
            world.put_chunk(flat_chunk(cx, cz));
        }
    }
    for (x, id, meta) in [(6, 58, 0), (8, 54, 0), (10, 61, 2), (12, 23, 2)] {
        world.set_block(x, 64, 12, id, meta);
    }
    if let Some(TileEntity::Chest(chest)) = world.tile_entity_mut(8, 64, 12) {
        (chest.slots[0], chest.slots[1], chest.slots[13]) = (stack(17, 8), stack(264, 3), stack(306, 1));
    }
    // Two beds. The head lies at +z.
    for x in [4, 14] {
        world.set_block_raw(x, 64, 4, 26, 0);
        world.set_block_raw(x, 64, 5, 26, 8);
    }
    // A tower to fall from: the top is ten blocks above the ground.
    (64..74).for_each(|y| world.set_block(30, y, 8, 4, 0));
    // A portal in its frame. The frame first, or the portal breaks.
    let cells = || (19..=22).flat_map(|x| (64..=68).map(move |y| (x, y)));
    let is_frame = |(x, y): (i32, i32)| x == 19 || x == 22 || y == 64 || y == 68;
    cells().filter(|c| is_frame(*c)).for_each(|(x, y)| world.set_block(x, y, -10, 49, 0));
    cells().filter(|c| !is_frame(*c)).for_each(|(x, y)| { world.set_block_raw(x, y, -10, 90, 0); });
    world.finish_lighting();
    assert!(world.save_chunks(true), "the world was not saved");
    player(&save, "alice", [8.5, 64.0, 8.5], &[
        (4, 64), (50, 16), (323, 1), (277, 1), (53, 8), (15, 4), (263, 4), (324, 1), (320, 1),
    ]);
    player(&save, "bob", [12.5, 64.0, 8.5], &[(276, 1), (44, 10)]);
    player(&save, "carol", [30.5, 74.0, 8.5], &[]);
}

fn hash(dir: &Path) {
    let (_save, mut world) = open(dir);
    let java = |a: &[u8]| a.iter().fold(1i32, |h, v| h.wrapping_mul(31).wrapping_add(*v as i8 as i32));
    for cx in -RADIUS..=RADIUS {
        for cz in -RADIUS..=RADIUS {
            assert!(world.load_saved_chunk(cx, cz), "chunk {cx},{cz} is not in the save");
            let c = &world.chunks[&(cx, cz)];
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
