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

pub fn save_player(dir:&Path, player:&crate::game::Player, inv:&crate::items::Inventory) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut data = BTreeMap::new();
    data.insert("X".into(), NbtTag::Double(player.x));
    data.insert("Y".into(), NbtTag::Double(player.y));
    data.insert("Z".into(), NbtTag::Double(player.z));
    data.insert("Yaw".into(), NbtTag::Float(player.yaw));
    data.insert("Pitch".into(), NbtTag::Float(player.pitch));
    data.insert("Health".into(), NbtTag::Short(player.health as i16));
    data.insert("Air".into(), NbtTag::Short(player.air as i16));
    data.insert("SelectedSlot".into(), NbtTag::Int(inv.selected as i32));
    // inventory
    let mut items = Vec::new();
    for (i, slot) in inv.slots.iter().enumerate() {
        if let Some(s) = slot {
            let mut m = BTreeMap::new();
            m.insert("Slot".into(), NbtTag::Byte(i as i8));
            m.insert("id".into(), NbtTag::Short(s.id as i16));
            m.insert("Count".into(), NbtTag::Byte(s.count as i8));
            m.insert("Damage".into(), NbtTag::Short(s.damage as i16));
            items.push(NbtTag::Compound(m));
        }
    }
    data.insert("Inventory".into(), NbtTag::List { element_type: 10, items });
    let named = NamedTag::new("", NbtTag::Compound(data));
    fs::write(dir.join("player.dat"), nbt::write_gzip(&named)?)?;
    Ok(())
}

pub fn load_player(dir:&Path) -> Result<Option<(crate::game::Player, crate::items::Inventory)>> {
    let path = dir.join("player.dat");
    if !path.exists() { return Ok(None); }
    let named = nbt::read_gzip(&fs::read(path)?)?;
    let NbtTag::Compound(data) = &named.tag else { return Ok(None); };
    let mut p = crate::game::Player::default();
    if let Some(NbtTag::Double(v)) = data.get("X") { p.x=*v; }
    if let Some(NbtTag::Double(v)) = data.get("Y") { p.y=*v; }
    if let Some(NbtTag::Double(v)) = data.get("Z") { p.z=*v; }
    if let Some(NbtTag::Float(v)) = data.get("Yaw") { p.yaw=*v; }
    if let Some(NbtTag::Float(v)) = data.get("Pitch") { p.pitch=*v; }
    if let Some(NbtTag::Short(v)) = data.get("Health") { p.health=*v as i32; }
    if let Some(NbtTag::Short(v)) = data.get("Air") { p.air=*v as i32; }
    let mut inv = crate::items::Inventory::new();
    if let Some(NbtTag::Int(v)) = data.get("SelectedSlot") { let s = *v as usize; if s < inv.slots.len() { inv.selected = s; } }
    if let Some(NbtTag::List{items,..}) = data.get("Inventory") {
        for it in items {
            if let NbtTag::Compound(m) = it {
                let slot = match m.get("Slot") { Some(NbtTag::Byte(v)) => *v as usize, _ => continue };
                let id = match m.get("id") { Some(NbtTag::Short(v)) => *v as u16, _ => continue };
                let count = match m.get("Count") { Some(NbtTag::Byte(v)) => *v as u8, _ => continue };
                let damage = match m.get("Damage") { Some(NbtTag::Short(v)) => *v as u16, _ => 0 };
                if slot < inv.slots.len() { inv.slots[slot] = Some(crate::items::ItemStack::new(id as i16,count as i8,damage as i16)); }
            }
        }
    }
    Ok(Some((p, inv)))
}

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
    #[test]
    fn save_reload_blocks_and_inventory() {
        let mut g = crate::game::Game::new(42);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32, g.player.z.floor() as i32);
        g.world.set_block(x,y-2,z,5,0);
        g.inventory = crate::items::Inventory::new();
        g.inventory.add(crate::items::ItemStack::new(3,12,0));
        let dir = std::env::temp_dir().join(format!("melon_save_inv_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        save_world(&g.world, &dir, g.seed).unwrap();
        save_player(&dir, &g.player, &g.inventory).unwrap();
        let (w2, seed) = load_world(&dir).unwrap();
        let (p2, inv2) = load_player(&dir).unwrap().unwrap();
        assert_eq!(seed, 42);
        assert_eq!(w2.get_block(x,y-2,z), Some(5));
        assert_eq!(p2.x, g.player.x);
        assert_eq!(inv2.slots[0].unwrap(), crate::items::ItemStack::new(3,12,0));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn save_reload_meta_and_health() {
        let mut g = crate::game::Game::new(99);
        g.world_time = 12345;
        g.spawn_x = 10; g.spawn_y = 70; g.spawn_z = -5;
        g.player.health = 13;
        let dir = std::env::temp_dir().join(format!("melon_save_meta_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        g.save_to(&dir).unwrap();
        let g2 = crate::game::Game::load_from(&dir).unwrap();
        assert_eq!(g2.seed, 99);
        assert_eq!(g2.world_time, 12345);
        assert_eq!(g2.spawn_x, 10);
        assert_eq!(g2.spawn_z, -5);
        assert_eq!(g2.player.health, 13);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_reload_selected_slot_and_air() {
        let mut g = crate::game::Game::new(77);
        g.player.air = 123;
        g.inventory = crate::items::Inventory::new();
        g.inventory.selected = 5;
        g.inventory.add(crate::items::ItemStack::new(1,1,0));
        let dir = std::env::temp_dir().join(format!("melon_save_sel_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        g.save_to(&dir).unwrap();
        let g2 = crate::game::Game::load_from(&dir).unwrap();
        assert_eq!(g2.player.air, 123);
        assert_eq!(g2.inventory.selected, 5);
        let _ = fs::remove_dir_all(&dir);
    }
}
