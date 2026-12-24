use melon_core::nbt;
use melon_core::region::RegionFile;
use melon_core::save::LoadedChunk;
use std::io::Write;
use std::path::PathBuf;

/// Reads a world folder that Beta itself wrote: `MELON_BETA_WORLD`. Without it there is nothing to test.
#[test]
fn load_real_beta_world_save() {
    let Some(base) = std::env::var_os("MELON_BETA_WORLD").map(PathBuf::from) else {
        // Written straight to the stream, because the test runner hides what a passing test prints.
        let _ = writeln!(std::io::stderr(), "SKIPPED load_real_beta_world_save: MELON_BETA_WORLD names no world folder");
        return;
    };
    // level.dat
    let level_bytes = std::fs::read(base.join("level.dat")).expect("read level.dat");
    let level = nbt::read_gzip(&level_bytes).expect("parse level.dat gzip nbt");
    let root = level.tag.as_compound().expect("root compound");
    let data = root.get("Data").and_then(|t| t.as_compound()).expect("Data compound");
    // print some fields
    if let Some(melon_core::nbt::NbtTag::Long(seed)) = data.get("RandomSeed") {
        eprintln!("RandomSeed={seed}");
    }
    if let Some(melon_core::nbt::NbtTag::Int(x)) = data.get("SpawnX") { eprintln!("SpawnX={x}"); }
    if let Some(melon_core::nbt::NbtTag::Int(y)) = data.get("SpawnY") { eprintln!("SpawnY={y}"); }
    if let Some(melon_core::nbt::NbtTag::Int(z)) = data.get("SpawnZ") { eprintln!("SpawnZ={z}"); }
    if let Some(melon_core::nbt::NbtTag::Long(t)) = data.get("Time") { eprintln!("Time={t}"); }
    assert!(data.contains_key("RandomSeed"));
    assert!(data.contains_key("SpawnX"));

    // regions
    let mut total = 0usize;
    for name in ["r.0.0.mcr","r.0.-1.mcr","r.-1.0.mcr","r.1.0.mcr","r.1.-1.mcr"] {
        let path = base.join("region").join(name);
        if !path.exists() { continue; }
        let region = RegionFile::load(&path).expect("load region");
        let mut found = 0usize;
        for z in 0..32 {
            for x in 0..32 {
                if let Some(tag) = region.read_chunk_nbt(x, z).expect("read chunk") {
                    let chunk = LoadedChunk::from_nbt(tag.tag.as_compound().expect("root"), x as i32, z as i32).expect("parse chunk").expect("has a level").record;
                    assert_eq!((chunk.x & 31) as i32, x as i32);
                    assert_eq!((chunk.z & 31) as i32, z as i32);
                    found += 1;
                }
            }
        }
        eprintln!("{name} chunks={found}");
        total += found;
    }
    eprintln!("total_chunks={total}");
    assert!(total > 0, "expected at least one chunk");
}
