//! Whole world folders through the public save API.

use melon_core::nbt::{self, NbtTag};
use melon_core::save::*;
use melon_core::world::{Chunk, World};
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("melon_world_save_{}_{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_live_world_survives_saving() {
    let dir = temp_dir("live");
    let mut world = World::new();
    for (x, z) in [(0, 0), (-1, 0), (31, 32), (-33, -1)] {
        let mut chunk = Chunk::new(x, z);
        chunk.generate_simple_terrain(12345).unwrap();
        world.put_chunk(chunk);
    }
    // Twice: the second save goes over existing chunks and keeps a level.dat_old.
    for time in [10, 20] { save_world_meta(&world, &dir, -5, time, 1, 65, -2).unwrap(); }
    let (loaded, seed, time, x, y, z) = load_world_meta(&dir).unwrap();
    assert_eq!((seed, time, x, y, z), (-5, 20, 1, 65, -2));
    assert_eq!(loaded.chunks.len(), 4);
    for (at, chunk) in &world.chunks { assert_eq!(&loaded.chunks[at], chunk); }

    // A damaged level.dat falls back to the previous one.
    fs::write(dir.join("level.dat"), b"damaged").unwrap();
    assert_eq!(LevelRecord::read(&dir).unwrap().time, 10);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn another_program_opening_the_world_stops_saves() {
    let saves = temp_dir("lock");
    let storage = WorldStorage::open(&saves, "w", false).unwrap();
    let mut level = LevelRecord::new(1, "w");
    storage.save_level(&mut level, None).unwrap();
    fs::write(saves.join("w").join("session.lock"), 1i64.to_be_bytes()).unwrap();
    assert!(storage.save_level(&mut level, None).unwrap_err().to_string().contains("accessed from another location"));
    fs::remove_dir_all(&saves).unwrap();
}

#[test]
fn server_players_round_trip_and_cannot_leave_the_folder() {
    let saves = temp_dir("players");
    let storage = WorldStorage::open(&saves, "w", true).unwrap();
    assert_eq!(storage.load_player("Notch").unwrap(), None);
    let mut player = PlayerRecord::default();
    player.main[3] = Some(ItemRecord::new(276, 1, 9));
    for _ in 0..2 { storage.save_player("Notch", &player).unwrap(); }
    let tag = storage.load_player("Notch").unwrap().unwrap();
    assert_eq!(PlayerRecord::from_nbt(&tag, is_known_item).unwrap(), player);
    for bad in ["", "..", "../level", "a\\b", "C:x"] { assert!(storage.load_player(bad).is_err(), "{bad}"); }
    fs::remove_dir_all(&saves).unwrap();
}

#[test]
fn renaming_keeps_tags_melon_does_not_know() {
    let saves = temp_dir("rename");
    let storage = WorldStorage::open(&saves, "w", false).unwrap();
    storage.save_level(&mut LevelRecord::new(1, "old"), None).unwrap();
    let path = saves.join("w").join("level.dat");
    let mut root = nbt::read_gzip(&fs::read(&path).unwrap()).unwrap().into_compound().unwrap();
    let Some(NbtTag::Compound(data)) = root.get_mut("Data") else { panic!("no Data") };
    data.put("Modded", 5i32);
    fs::write(&path, nbt::write_gzip(&nbt::NamedTag::root(root)).unwrap()).unwrap();
    rename_world(&saves, "w", " new ").unwrap();
    let root = nbt::read_gzip(&fs::read(&path).unwrap()).unwrap().into_compound().unwrap();
    let data = root.compound("Data").unwrap().unwrap();
    assert_eq!((data.string("LevelName").unwrap(), data.int("Modded").unwrap()), ("new", 5));
    fs::remove_dir_all(&saves).unwrap();
}
