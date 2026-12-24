//! Whole world folders through the public save API.

use melon_core::nbt::{self, NbtTag};
use melon_core::save::*;
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("melon_world_save_{}_{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_damaged_level_falls_back_to_the_previous_one() {
    let saves = temp_dir("level");
    let storage = WorldStorage::open(&saves, "w", false).unwrap();
    let mut level = LevelRecord::new(-5, "w");
    for time in [10, 20] {
        level.time = time;
        storage.save_level(&mut level, None).unwrap();
    }
    let dir = saves.join("w");
    assert_eq!(LevelRecord::read(&dir).unwrap().time, 20);
    fs::write(dir.join("level.dat"), b"damaged").unwrap();
    assert_eq!(LevelRecord::read(&dir).unwrap().time, 10);
    fs::remove_dir_all(&saves).unwrap();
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
