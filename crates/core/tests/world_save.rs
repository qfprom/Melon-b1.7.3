use melon_core::nbt::{self, NbtTag, NamedTag};
use melon_core::region::RegionFile;
use melon_core::world::Chunk;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let mut p = PathBuf::from(r"C:\Users\liqui\AppData\Local\Temp\opencode");
    p.push("melon_world_tests");
    p.push(name);
    p
}

#[test]
fn save_and_load_minimal_world() {
    let base = temp_dir("world1");
    if base.exists() { fs::remove_dir_all(&base).unwrap(); }
    let region_dir = base.join("region");
    fs::create_dir_all(&region_dir).unwrap();

    // level.dat
    let mut data = BTreeMap::new();
    data.insert("RandomSeed".into(), NbtTag::Long(123456789));
    data.insert("SpawnX".into(), NbtTag::Int(0));
    data.insert("SpawnY".into(), NbtTag::Int(64));
    data.insert("SpawnZ".into(), NbtTag::Int(0));
    data.insert("Time".into(), NbtTag::Long(0));
    data.insert("Version".into(), NbtTag::Int(1));
    let mut root = BTreeMap::new();
    root.insert("Data".into(), NbtTag::Compound(data));
    let level = NamedTag::new("", NbtTag::Compound(root));
    let gz = nbt::write_gzip(&level).unwrap();
    fs::write(base.join("level.dat"), gz).unwrap();

    // region
    let mut chunk = Chunk::new(0, 0);
    chunk.generate_flat().unwrap();
    let mut region = RegionFile::new();
    region.write_chunk_nbt(0, 0, &chunk.to_nbt(0, true), 1).unwrap();
    region.save(&region_dir.join("r.0.0.mcr")).unwrap();

    // load back
    let level_bytes = fs::read(base.join("level.dat")).unwrap();
    let loaded_level = nbt::read_gzip(&level_bytes).unwrap();
    let root = loaded_level.tag.as_compound().unwrap();
    let data = root.get("Data").unwrap().as_compound().unwrap();
    match data.get("RandomSeed").unwrap() { NbtTag::Long(v) => assert_eq!(*v, 123456789), _ => panic!("seed") }

    let loaded_region = RegionFile::load(&region_dir.join("r.0.0.mcr")).unwrap();
    let chunk_tag = loaded_region.read_chunk_nbt(0,0).unwrap().expect("chunk");
    let loaded_chunk = Chunk::from_nbt(&chunk_tag).unwrap();
    assert_eq!(loaded_chunk.get_block_id(0,0,0).unwrap(), 7);
    assert_eq!(loaded_chunk.get_block_id(0,4,0).unwrap(), 2);

    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn save_and_load_seeded_simple_terrain_world() {
    let base = temp_dir("world_seeded1");
    if base.exists() { fs::remove_dir_all(&base).unwrap(); }
    let region_dir = base.join("region");
    fs::create_dir_all(&region_dir).unwrap();

    let mut chunk = Chunk::new(0, 0);
    chunk.generate_simple_terrain(12345).unwrap();
    // save
    let mut region = RegionFile::new();
    region.write_chunk_nbt(0, 0, &chunk.to_nbt(0, true), 1).unwrap();
    region.save(&region_dir.join("r.0.0.mcr")).unwrap();

    // load
    let loaded_region = RegionFile::load(&region_dir.join("r.0.0.mcr")).unwrap();
    let tag = loaded_region.read_chunk_nbt(0,0).unwrap().expect("chunk");
    let loaded = Chunk::from_nbt(&tag).unwrap();
    assert_eq!(loaded, chunk);

    // determinism: regenerate and compare
    let mut chunk2 = Chunk::new(0,0);
    chunk2.generate_simple_terrain(12345).unwrap();
    assert_eq!(loaded.blocks, chunk2.blocks);

    fs::remove_dir_all(&base).unwrap();
}
