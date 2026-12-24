use crate::nbt::{self, NamedTag, NbtTag};
use crate::region::RegionFile;
use crate::world::{Chunk, World};
use crate::Result;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub fn save_world(world:&World, dir:&Path, seed:i64) -> Result<()> {
    save_world_meta(world, dir, seed, 0, 0, 64, 0)
}

pub fn save_world_meta(world:&World, dir:&Path, seed:i64, time:i64, spawn_x:i32, spawn_y:i32, spawn_z:i32) -> Result<()> {
    fs::create_dir_all(dir.join("region"))?;
    let mut data = BTreeMap::new();
    data.insert("RandomSeed".into(), NbtTag::Long(seed));
    data.insert("Time".into(), NbtTag::Long(time));
    data.insert("SpawnX".into(), NbtTag::Int(spawn_x));
    data.insert("SpawnY".into(), NbtTag::Int(spawn_y));
    data.insert("SpawnZ".into(), NbtTag::Int(spawn_z));
    let mut root = BTreeMap::new();
    root.insert("Data".into(), NbtTag::Compound(data));
    let named = NamedTag::new("", NbtTag::Compound(root));
    fs::write(dir.join("level.dat"), nbt::write_gzip(&named)?)?;

    let mut regions: BTreeMap<(i32,i32), Vec<(i32,i32)>> = BTreeMap::new();
    for (&(cx,cz), _) in &world.chunks {
        let rx = cx.div_euclid(32); let rz = cz.div_euclid(32);
        regions.entry((rx,rz)).or_default().push((cx,cz));
    }
    for ((rx,rz), chunks) in regions {
        let path = dir.join("region").join(format!("r.{}.{}.mcr", rx, rz));
        let mut rf = if path.exists() { RegionFile::load(&path)? } else { RegionFile::new() };
        for (cx,cz) in chunks {
            if let Some(chunk) = world.get_chunk(cx,cz) {
                let named = chunk.to_nbt(0, true);
                let local_x = cx.rem_euclid(32);
                let local_z = cz.rem_euclid(32);
                rf.write_chunk_nbt(local_x, local_z, &named, 0)?;
            }
        }
        rf.save(&path)?;
    }
    Ok(())
}

pub fn load_world(dir:&Path) -> Result<(World, i64)> {
    let (w, seed, _, _, _, _) = load_world_meta(dir)?;
    Ok((w, seed))
}

pub fn load_world_meta(dir:&Path) -> Result<(World, i64, i64, i32, i32, i32)> {
    let mut world = World::new();
    let mut seed = 1i64;
    let mut time = 0i64;
    let mut spawn_x = 0i32; let mut spawn_y = 64i32; let mut spawn_z = 0i32;
    let level_path = dir.join("level.dat");
    if level_path.exists() {
        let bytes = fs::read(&level_path)?;
        let named = nbt::read_gzip(&bytes)?;
        if let NbtTag::Compound(root) = &named.tag {
            if let Some(NbtTag::Compound(data)) = root.get("Data") {
                if let Some(NbtTag::Long(s)) = data.get("RandomSeed") { seed=*s; }
                if let Some(NbtTag::Long(t)) = data.get("Time") { time=*t; }
                if let Some(NbtTag::Int(v)) = data.get("SpawnX") { spawn_x=*v; }
                if let Some(NbtTag::Int(v)) = data.get("SpawnY") { spawn_y=*v; }
                if let Some(NbtTag::Int(v)) = data.get("SpawnZ") { spawn_z=*v; }
            }
        }
    }
    let region_dir = dir.join("region");
    if region_dir.exists() {
        for entry in fs::read_dir(&region_dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("r.") || !name.ends_with(".mcr") { continue; }
            let rf = RegionFile::load(&entry.path())?;
            for lz in 0..32i32 { for lx in 0..32i32 {
                if let Some(named) = rf.read_chunk_nbt(lx,lz)? {
                    if let Ok(chunk) = Chunk::from_nbt(&named) { world.put_chunk(chunk); }
                }
            }}
        }
    }
    Ok((world, seed, time, spawn_x, spawn_y, spawn_z))
}

// SWARM-STUB: agent 10 (saves) brings player data; the old client keeps its own copy until then.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;
    #[test]
    fn save_reload_roundtrip() {
        let mut world = World::new();
        let mut c = Chunk::new(0,0);
        c.set_block_id(1,64,2,3).unwrap();
        c.recalc_heightmap().unwrap();
        world.put_chunk(c);
        let dir = std::env::temp_dir().join(format!("melon_save_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        save_world(&world, &dir, 123).unwrap();
        let (w2, seed) = load_world(&dir).unwrap();
        assert_eq!(seed, 123);
        let c2 = w2.get_chunk(0,0).unwrap();
        assert_eq!(c2.get_block_id(1,64,2).unwrap(), 3);
        let _ = fs::remove_dir_all(&dir);
    }
}
