//! Probe for tools/test_nbt_save_parity.py: Melon's side of the tools/oracle/src/SaveOracle.java commands.

use melon_core::dimension::Dimension;
use melon_core::nbt::{self, Compound};
use melon_core::region::{RegionCache, RegionFile};
use melon_core::save::*;
use melon_core::world::World;
use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead, Write};
use std::path::Path;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Positions of all chunks in a folder of region files.
fn stored_chunks(regions: &Path) -> Res<Vec<(i32, i32)>> {
    let mut out = Vec::new();
    if !regions.is_dir() { return Ok(out); }
    for entry in fs::read_dir(regions)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let Some((x, z)) = name.strip_prefix("r.").and_then(|n| n.strip_suffix(".mcr")).and_then(|n| n.split_once('.')) else { continue };
        let (rx, rz): (i32, i32) = (x.parse()?, z.parse()?);
        let region = RegionFile::load(&path)?;
        for i in 0..1024 {
            let (x, z) = (i & 31, i >> 5);
            if region.read_chunk(x as _, z as _)?.is_some() { out.push((rx * 32 + x, rz * 32 + z)); }
        }
    }
    Ok(out)
}

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let dir = Path::new(arg(1));
    let mut out = String::new();
    match arg(0) {
        "cases" => for_lines(|line| {
            let (kind, input) = line.split_once(' ').unwrap();
            writeln!(out, "{}", case(kind, unhex(input)).unwrap_or_else(|_| "ERR".into())).unwrap();
        }),
        "region" => region(dir, arg(2), &mut out)?,
        "dump" => dump(&dir.join(arg(2)), &mut out)?,
        "rewrite" => rewrite(dir, arg(2), arg(3))?,
        // What the live game does: load the world into live structs, then save it.
        "live-resave" => {
            let (save, is_new) = WorldSave::open(dir, arg(2), "", 0)?;
            if is_new { return Err("no such world".into()); }
            for dimension in [Dimension::Overworld, Dimension::Nether] {
                let regions = dir.join(arg(2)).join(dimension.save_folder().unwrap_or("")).join("region");
                let mut world = World::with_seed(save.level().seed);
                (world.dimension, world.store) = (dimension.id(), Some(save.chunks(dimension)));
                world.read_level(&save.level());
                for (x, z) in stored_chunks(&regions)? { world.load_chunk(x, z); }
                for chunk in world.chunks.values_mut() { chunk.modified = true; }
                if !world.save_chunks(true) { return Err("not saved".into()); }
            }
        }
        "open" => open(dir, arg(2), &mut out)?,
        "list" => {
            for w in list_worlds(dir)? {
                writeln!(out, "{} {} {} {} {}", hex(w.folder.as_bytes()), hex(w.name.as_bytes()), w.last_played, w.size_on_disk, w.needs_conversion)?;
            }
        }
        "rename" => rename_world(dir, arg(2), &String::from_utf8(unhex(arg(3)))?)?,
        "delete" => delete_world(dir, arg(2))?,
        "convert" => {
            writeln!(out, "old {}", is_old_format(dir, arg(2)))?;
            let mut seen = Vec::new();
            if is_old_format(dir, arg(2)) { convert_world(dir, arg(2), |p| seen.push(p))?; }
            writeln!(out, "old {}", is_old_format(dir, arg(2)))?;
            writeln!(out, "progress {seen:?}")?;
        }
        "names" => for_lines(|line| {
            let (name, seed) = line.split_once(' ').unwrap();
            let text = |h: &str| String::from_utf8(unhex(h)).unwrap();
            let folder = folder_for_name(dir, &text(name));
            writeln!(out, "{} {name} {}", hex(folder.as_bytes()), parse_seed(&text(seed), i64::MIN + 1)).unwrap();
        }),
        "ids" => {
            let storage = WorldStorage::open(dir, arg(2), false)?;
            let mut maps = MapStorage::open(storage.dir());
            for kind in arg(3).split(',') { writeln!(out, "{kind} {}", maps.next_id(kind)?)?; }
        }
        // args: guid file. stdin: "user hex". Prints the values, then the same file written again.
        "stats" => {
            let guids = parse_guid_map(&fs::read_to_string(dir)?);
            let guid = |id: i32| guids.get(&id).cloned();
            for_lines(|line| {
                let (user, text) = line.split_once(' ').unwrap();
                let Ok(Some(mut stats)) = parse_stats(&String::from_utf8(unhex(text)).unwrap(), guid) else {
                    writeln!(out, "NONE").unwrap();
                    return;
                };
                let again = render_stats(user, &stats, guid);
                stats.sort();
                let list: Vec<String> = stats.iter().map(|(id, v)| format!("{id}={v}")).collect();
                writeln!(out, "{{{}}} {}", list.join(","), hex(again.as_bytes())).unwrap();
            });
        }
        other => return Err(format!("unknown command {other}").into()),
    }
    std::io::stdout().write_all(out.as_bytes())?;
    Ok(())
}

/// What entering the world does to a loaded entity: full turns are taken out.
fn enter(base: &mut EntityBase) { (base.yaw, base.pitch) = (base.yaw % 360.0, base.pitch % 360.0); }

fn case(kind: &str, input: Vec<u8>) -> Res<String> {
    let c = match kind {
        "zlib" => nbt::from_bytes(nbt::inflate(&input)?)?,
        "gzip" => nbt::read_gzip(&input)?.into_compound()?,
        _ => nbt::from_bytes(input)?,
    };
    let back = match kind {
        "nbt" | "zlib" | "gzip" => c,
        "entity" => match EntityRecord::from_nbt(&c)? {
            Some(mut e) => {
                let yaw = e.base.yaw;
                enter(&mut e.base);
                // A painting is turned to its wall after that.
                if matches!(e.data, EntityData::Painting { .. }) { e.base.yaw = yaw; }
                e.to_nbt()
            }
            None => return Ok("NONE".into()),
        },
        "tile" => match TileEntityRecord::from_nbt(&c)? {
            Some(t) => t.to_nbt(),
            None => return Ok("NONE".into()),
        },
        "player" => {
            let mut p = PlayerRecord::from_nbt(&c, is_known_item)?;
            p.wake();
            enter(&mut p.base);
            p.to_nbt()
        }
        "level" => {
            let mut level = LevelRecord::from_nbt(&c)?;
            level.last_played = 0;
            level.to_nbt()
        }
        "map" => MapRecord::from_nbt(&c)?.to_nbt(),
        other => return Err(format!("unknown kind {other}").into()),
    };
    Ok(hex(&nbt::to_bytes(&back)?))
}

fn region(file: &Path, ops: &str, out: &mut String) -> Res<()> {
    let mut region = RegionFile::open(file)?;
    let mut n = 0usize;
    for line in fs::read_to_string(ops)?.lines() {
        if line == "reopen" {
            drop(region);
            region = RegionFile::open(file)?;
            continue;
        }
        let p: Vec<usize> = line.split(',').map(|v| v.parse().unwrap()).collect();
        n += 1;
        let data: Vec<u8> = (0..p[2]).map(|i| (n * 31 + i * 7) as u8).collect();
        region.write_compressed(p[0] as i32, p[1] as i32, &data, 1)?;
        writeln!(out, "{}", region.take_growth())?;
    }
    Ok(())
}

fn region_files(dir: &Path) -> Res<Vec<(i32, i32)>> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(dir.join("region")) else { return Ok(found) };
    for entry in entries {
        let name = entry?.file_name().into_string().unwrap();
        let p: Vec<&str> = name.split('.').collect();
        if let ["r", x, z, "mcr"] = p[..] { found.push((x.parse()?, z.parse()?)); }
    }
    Ok(found)
}

fn dump(world: &Path, out: &mut String) -> Res<()> {
    let Some(mut level) = LevelRecord::read(world) else {
        writeln!(out, "no level")?;
        return Ok(());
    };
    (level.last_played, level.size_on_disk) = (0, 0);
    if let Some(tag) = &level.player {
        let mut player = PlayerRecord::from_nbt(tag, is_known_item)?;
        player.wake();
        enter(&mut player.base);
        level.player = Some(player.to_nbt());
    }
    let root = level.to_nbt();
    writeln!(out, "level {}", hex(&nbt::to_bytes(root.compound("Data")?.unwrap())?))?;
    for dim in ["", "DIM-1"] {
        let base = if dim.is_empty() { world.to_path_buf() } else { world.join(dim) };
        let mut cache = RegionCache::new();
        for (rx, rz) in region_files(&base)? {
            for i in 0..1024 {
                let (x, z) = (rx * 32 + i % 32, rz * 32 + i / 32);
                let Some(data) = cache.read(&base, x, z)? else { continue };
                let Some(loaded) = LoadedChunk::from_bytes(data, x, z)? else { continue };
                let mut chunk = loaded.record;
                let saved = std::mem::take(&mut chunk.last_update);
                chunk.tile_entities.sort_by_key(|t| (t.x, t.y, t.z));
                // The game drops these on load, so its dump cannot show them.
                chunk.other_entities.clear();
                chunk.other_tile_entities.clear();
                let root = chunk.to_nbt();
                let bytes = nbt::to_bytes(root.compound("Level")?.unwrap())?;
                if std::env::var_os("SAVE_FULL").is_some() { writeln!(out, "full {x} {z} {}", hex(&bytes))?; }
                let hash: String = md5(&bytes).iter().map(|b| format!("{b:02x}")).collect();
                writeln!(out, "chunk {dim} {x} {z} {hash} entities {} tiles {} saved {saved}", chunk.entities.len(), chunk.tile_entities.len())?;
            }
        }
    }
    let maps = MapStorage::open(world);
    for id in 0..64 {
        if let Some(map) = maps.load_map(id)? { writeln!(out, "map map_{id}.dat {}", hex(&nbt::to_bytes(&map.to_nbt())?))?; }
    }
    Ok(())
}

/// Reads world `from` and saves all of it as a new world `to`, through the records.
fn rewrite(saves: &Path, from: &str, to: &str) -> Res<()> {
    let mut source = WorldStorage::open(saves, from, false)?;
    let mut target = WorldStorage::open(saves, to, false)?;
    let old = source.load_level().ok_or("no level")?;
    let player = old.player.as_ref().map(|p| PlayerRecord::from_nbt(p, is_known_item)).transpose()?;
    let mut level = LevelRecord { player: None, size_on_disk: 0, ..old };
    for dim in [0, -1] {
        for (rx, rz) in region_files(&source.dimension_dir(dim))? {
            for (x, z) in (0..1024).map(|i| (rx * 32 + i % 32, rz * 32 + i / 32)) {
                if let Some(chunk) = source.load_chunk(dim, x, z)? { target.save_chunk(dim, &chunk.record, &mut level)?; }
            }
        }
    }
    target.save_level(&mut level, player.as_ref())?;
    let (maps, new_maps) = (MapStorage::open(source.dir()), MapStorage::open(target.dir()));
    for id in 0..64 {
        if let Some(map) = maps.load_map(id)? { new_maps.save_map(id, &map)?; }
    }
    if source.data_file("idcounts").exists() { fs::copy(source.data_file("idcounts"), target.data_file("idcounts"))?; }
    Ok(())
}

fn open(saves: &Path, name: &str, out: &mut String) -> Res<()> {
    let (storage, mut level, new) = open_world(saves, name, name, 99)?;
    let [x, y, z] = level.spawn;
    writeln!(out, "new {new} seed {} time {} spawn {x},{y},{z} rain {},{}", level.seed, level.time, level.raining, level.rain_time)?;
    let mut player = PlayerRecord::from_nbt(level.player.as_ref().unwrap_or(&Compound::new()), is_known_item)?;
    player.wake();
    enter(&mut player.base);
    writeln!(out, "player {}", hex(&nbt::to_bytes(&player.to_nbt())?))?;
    writeln!(out, "next map {}", MapStorage::open(storage.dir()).next_id("map")?)?;
    storage.save_level(&mut level, Some(&player))?;
    let saved = LevelRecord::read(storage.dir()).ok_or("no level")?;
    writeln!(out, "saved version {} player {}", saved.version, saved.player.is_some())?;
    Ok(())
}

fn for_lines(mut f: impl FnMut(&str)) {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        f(line.trim_end_matches('\r'));
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" { return Vec::new(); }
    s.as_bytes().chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap()).collect()
}
