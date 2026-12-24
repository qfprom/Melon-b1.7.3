//! World for tools/test_server_session_parity.py and tests/client_session.rs.
//!
//! `make DIR`: a flat save with the blocks and players that the session needs.
//! `zoo DIR`: the same with animals, monsters, vehicles, rails, water and redstone.
//! `storm DIR`: the first one under a thunderstorm that does not end.
//! `entities DIR`: name and position of every saved entity, one per line. `map DIR`: a hash of the first map.
//! `hash DIR`: a hash of the block and metadata arrays of every saved chunk around the origin.

use melon_core::dimension::Dimension;
use melon_core::entity::mobs::new_mob;
use melon_core::entity::objects::{boat, dropped_item, minecart};
use melon_core::entity::player::new_player;
use melon_core::entity::{CreeperData, Entity, EntityKind, PigData, PigZombieData, SheepData, SlimeData, SquidData, WolfData};
use melon_core::item::ItemStack;
use melon_core::save::{MapStorage, WorldSave};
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

fn storm(dir: &Path) {
    make(dir);
    let (save, mut world) = open(dir);
    world.read_level(&save.level());
    let w = &mut world.weather;
    (w.raining, w.thundering, w.rain_time, w.thunder_time) = (true, true, 1_000_000, 1_000_000);
    assert!(world.save_chunks(true), "the world was not saved");
}

fn load_all(world: &mut World) {
    for cx in -RADIUS..=RADIUS {
        for cz in -RADIUS..=RADIUS {
            assert!(world.load_saved_chunk(cx, cz), "chunk {cx},{cz} is not in the save");
        }
    }
}

/// Walls around the block columns x..=x+1, z..=z+1.
fn pen(world: &mut World, x: i32, z: i32, wall: u8, height: i32) {
    for (px, pz) in (x - 1..=x + 2).flat_map(|px| (z - 1..=z + 2).map(move |pz| (px, pz))) {
        if !((x..=x + 1).contains(&px) && (z..=z + 1).contains(&pz)) {
            (64..64 + height).for_each(|y| { world.set_block(px, y, pz, wall, 0); });
        } else if height > 1 {
            // A roof keeps the sun off.
            world.set_block(px, 64 + height, pz, wall, 0);
        }
    }
}

fn put(world: &mut World, mut e: Entity, x: f64, y: f64, z: f64) {
    e.place(x, y, z, 0.0, 0.0);
    world.spawn_entity(e);
}

pub fn zoo(dir: &Path) {
    const FENCE: u8 = 85;
    const COBBLE: u8 = 4;
    make(dir);
    let (save, mut world) = open(dir);
    world.read_level(&save.level());
    world.weather.rain_time = 1_000_000;
    load_all(&mut world);
    let wolf = WolfData { owner: "alice".into(), sitting: true, tamed: true, ..Default::default() };
    let animals = [
        EntityKind::Pig(PigData { saddled: true }), EntityKind::Sheep(SheepData { color: 14, sheared: false }), EntityKind::Cow,
        EntityKind::Chicken(Default::default()), EntityKind::Slime(SlimeData::default()), EntityKind::Wolf(wolf),
    ];
    for (i, kind) in animals.into_iter().enumerate() {
        let x = -14 + 4 * i as i32;
        pen(&mut world, x, -7, FENCE, 1);
        // Slimes roll their size.
        let mut rolls = std::iter::repeat_with(|| new_mob(kind.clone()));
        let mut e = rolls.find(|e| !matches!(&e.kind, EntityKind::Slime(s) if s.size != 2)).expect("a roll");
        if matches!(e.kind, EntityKind::Wolf(_)) { e.living.health = 20; }
        put(&mut world, e, x as f64 + 1.0, 64.0, -6.0);
    }
    let monsters = [
        EntityKind::Creeper(CreeperData { powered: true, ..Default::default() }), EntityKind::Skeleton, EntityKind::Zombie,
        EntityKind::Spider, EntityKind::PigZombie(PigZombieData::default()),
    ];
    for (i, kind) in monsters.into_iter().enumerate() {
        let x = -10 + 4 * i as i32;
        pen(&mut world, x, 26, COBBLE, 2);
        put(&mut world, new_mob(kind), x as f64 + 1.0, 64.0, 27.0);
    }
    // Pools: one for the squid, one for the boat.
    let mut pool = |x0: i32, x1: i32, z0: i32, z1: i32, y0: i32| {
        for (x, y, z) in (x0..=x1).flat_map(|x| (y0..=63).flat_map(move |y| (z0..=z1).map(move |z| (x, y, z)))) {
            world.set_block_raw(x, y, z, 9, 0);
        }
    };
    pool(10, 13, -8, -5, 61);
    pool(22, 28, 0, 6, 63);
    put(&mut world, new_mob(EntityKind::Squid(SquidData::default())), 12.0, 62.0, -6.0);
    world.spawn_entity(boat(25.5, 64.0, 3.5));
    // One on land for carol, where nobody pushes it. The block marks the chunk, or it would not be saved again.
    world.set_block(-5, 64, 14, COBBLE, 0);
    world.spawn_entity(boat(-2.5, 64.0, 12.5));
    // Rails. The first two take power from a lever.
    world.set_block(1, 64, 16, COBBLE, 0);
    world.set_block(19, 64, 16, COBBLE, 0);
    (2..=18).for_each(|x| { world.set_block(x, 64, 16, if x < 4 { 27 } else { 66 }, 1); });
    [6, 7, 10, 11].into_iter().for_each(|x| { world.set_block(x, 64, 18, 66, 1); });
    world.set_block(2, 64, 15, 69, 5);
    world.spawn_entity(minecart(2.5, 64.0, 16.5, 0));
    let mut chest = minecart(6.5, 64.0, 18.5, 1);
    if let EntityKind::Minecart(c) = &mut chest.kind { c.cargo[0] = stack(264, 5); }
    world.spawn_entity(chest);
    world.spawn_entity(minecart(10.5, 64.0, 18.5, 2));
    let mut item = dropped_item(0.5, 64.2, 20.5, ItemStack::new(264, 7, 0));
    // It would roll away by chance.
    (item.motion_x, item.motion_y, item.motion_z) = (0.0, 0.0, 0.0);
    world.spawn_entity(item);
    // A wall for paintings.
    (12..=15).flat_map(|x| (64..=66).map(move |y| (x, y))).for_each(|(x, y)| { world.set_block(x, y, 20, 1, 0); });
    // A piston that lifts a stone, a note block, a fire that does not go out, and two charges at the end of a wire.
    world.set_block(28, 64, 12, 33, 1);
    world.set_block(28, 65, 12, 1, 0);
    world.set_block(27, 64, 12, 69, 5);
    world.set_block(28, 64, 14, 25, 0);
    world.set_block(30, 63, 14, 87, 0);
    world.set_block(30, 64, 14, 51, 0);
    world.set_block(33, 64, 0, 69, 5);
    (34..=35).for_each(|x| { world.set_block(x, 64, 0, 55, 0); });
    [36, 38].into_iter().for_each(|x| { world.set_block(x, 64, 0, 46, 0); });
    world.finish_lighting();
    assert!(world.save_chunks(true), "the world was not saved");
    player(&save, "alice", [8.5, 64.0, 8.5], &[
        (276, 1), (359, 1), (325, 1), (261, 1), (332, 16), (346, 1), (321, 2), (352, 1), (358, 1), (262, 32),
    ]);
    player(&save, "carol", [-2.5, 64.0, 10.5], &[]);
    player(&save, "bob", [10.5, 64.0, 8.5], &[(326, 1), (344, 16), (4, 64)]);
}

fn entities(dir: &Path) {
    let (_save, mut world) = open(dir);
    load_all(&mut world);
    for e in &world.entities {
        println!("{} {:.3} {:.3} {:.3}", e.kind.save_name().unwrap_or("?"), e.x, e.aabb.min_y, e.z);
    }
}

fn java(a: &[u8]) -> i32 {
    a.iter().fold(1i32, |h, v| h.wrapping_mul(31).wrapping_add(*v as i8 as i32))
}

fn map(dir: &Path) {
    let map = MapStorage::open(dir).load_map(0).expect("map").unwrap_or_default();
    println!("{} {}", java(&map.colors), map.colors.iter().filter(|c| **c != 0).count());
}

fn hash(dir: &Path) {
    let (_save, mut world) = open(dir);
    for cx in -RADIUS..=RADIUS {
        for cz in -RADIUS..=RADIUS {
            assert!(world.load_saved_chunk(cx, cz), "chunk {cx},{cz} is not in the save");
            let c = &world.chunks[&(cx, cz)];
            let hex = |a: &[u8]| a.iter().map(|b| format!("{b:02x}")).collect::<String>();
            let (blocks, data) = (java(&c.blocks), java(c.data.as_raw()));
            println!("{cx},{cz} {blocks} {data} {} {}", hex(c.sky_light.as_raw()), hex(c.block_light.as_raw()));
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["make", dir] => make(Path::new(dir)),
        ["hash", dir] => hash(Path::new(dir)),
        ["zoo", dir] => zoo(Path::new(dir)),
        ["storm", dir] => storm(Path::new(dir)),
        ["entities", dir] => entities(Path::new(dir)),
        ["map", dir] => map(Path::new(dir)),
        _ => panic!("usage: session_world make|zoo|storm|hash|entities|map DIR"),
    }
}
