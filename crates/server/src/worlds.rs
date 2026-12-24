//! The dimensions of the server and the save they share.

use crate::player::Seat;
use crate::properties::Properties;
use crate::tracker::Tracker;
use melon_core::dimension::Dimension;
use melon_core::entity::{Entity, EntityKind};
use melon_core::game::{load_square, start_workers, Nether, Overworld};
use melon_core::net::region::{compress, ChunkArrays, Region};
use melon_core::packets::{BlockRecord, Packet};
use melon_core::save::WorldSave;
use melon_core::tile_entity::TileEntity;
use melon_core::world::{Generator, World};
use melon_core::Result;
use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;

pub type Pos = (i32, i32, i32);

pub const NETHER: usize = 1;
/// Chunks around the spawn point that are always there.
const SPAWN_CHUNKS: i32 = 8;
/// Beta makes the chunks this far around a player tick, and so loads them.
const TICKING_CHUNKS: i32 = 9;
const UNLOADS_PER_TICK: usize = 100;
/// Block changes in one chunk and tick from which a whole region is sent.
const REGION_THRESHOLD: usize = 10;
/// Entities of the Nether count from here, so that no ID is there twice.
const NETHER_IDS: i32 = 1 << 30;

pub struct Place {
    pub world: World,
    pub tracker: Tracker,
    /// Changed blocks per chunk since the last flush.
    changes: HashMap<(i32, i32), Vec<Pos>>,
}

pub struct Worlds {
    places: Vec<Place>,
    pub save: WorldSave,
}

impl Worlds {
    /// Open the save, or make a new one, and load the land around the spawn point.
    pub fn open(root: &Path, properties: &Properties, seed: i64) -> Result<Self> {
        let name = properties.text("level-name");
        let (save, is_new) = WorldSave::open_served(root, name, name, seed)?;
        let level = save.level();
        let mut overworld = World::with_generator(level.seed, Arc::new(Overworld::new(level.seed)));
        overworld.store = Some(save.chunks(Dimension::Overworld));
        if is_new {
            overworld.find_spawn();
        } else {
            overworld.read_level(&level);
        }
        overworld.maps.last_id = overworld.store.as_ref().map_or(-1, |s| s.last_map());
        let mut worlds = vec![overworld];
        if properties.flag("allow-nether") {
            let generator: Arc<dyn Generator> = Arc::new(Nether::new(level.seed));
            let mut nether = worlds[0].sibling(Dimension::Nether, generator, Some(save.chunks(Dimension::Nether)));
            nether.number_entities_from(NETHER_IDS);
            worlds.push(nether);
        }
        let monsters = properties.flag("spawn-monsters");
        for world in &mut worlds {
            (world.difficulty, world.spawn_hostile) = (monsters as u8, monsters);
            world.spawn_peaceful = properties.flag("spawn-animals");
            let mut workers = start_workers(world);
            let center = (world.spawn.0 >> 4, world.spawn.2 >> 4);
            load_square(world, &mut workers, center, SPAWN_CHUNKS, |_| {});
            world.events.clear();
        }
        let places = worlds
            .into_iter()
            .map(|world| Place { world, tracker: Tracker::default(), changes: HashMap::new() })
            .collect();
        let mut out = Self { places, save };
        if is_new {
            out.save();
        }
        Ok(out)
    }

    pub fn len(&self) -> usize {
        self.places.len()
    }

    /// The place of a dimension as saves number them. Without a Nether everyone is in the overworld.
    pub fn index_of(&self, dimension: i32) -> usize {
        if dimension == -1 { NETHER.min(self.places.len() - 1) } else { 0 }
    }

    pub fn world(&self, index: usize) -> &World {
        &self.places[index].world
    }

    pub fn tracker(&mut self, index: usize) -> &mut Tracker {
        &mut self.places[index].tracker
    }

    /// Work on one world. Maps and the random of the items belong to the whole save, so they come along.
    pub fn with<R>(&mut self, index: usize, f: impl FnOnce(&mut World) -> R) -> R {
        let (first, others) = self.places.split_at_mut(1);
        let home = &mut first[0].world;
        let Some(place) = index.checked_sub(1).map(|i| &mut others[i]) else { return f(home) };
        let mut lend = |world: &mut World| {
            std::mem::swap(&mut home.maps, &mut world.maps);
            std::mem::swap(&mut home.item_rand, &mut world.item_rand);
        };
        lend(&mut place.world);
        let out = catch_unwind(AssertUnwindSafe(|| f(&mut place.world)));
        lend(&mut place.world);
        out.unwrap_or_else(|fault| resume_unwind(fault))
    }

    /// One tick of a world: weather, time, blocks, light, then everything that moves by itself.
    pub fn tick(&mut self, index: usize) {
        // All dimensions share the clock. The overworld has already counted this tick.
        let time = self.places[0].world.time - 1;
        self.with(index, |world| {
            if index > 0 {
                world.time = time;
            }
            world.tick();
            world.finish_lighting();
            if !world.spawn_peaceful {
                world.entities.iter_mut().filter(|e| is_animal(e)).for_each(|e| e.dead = true);
            }
            world.update_entities();
        });
    }

    pub fn set_time(&mut self, change: impl Fn(i64) -> i64) {
        for place in &mut self.places {
            place.world.time = change(place.world.time);
        }
    }

    /// Whether the worlds save by themselves.
    pub fn set_saving(&mut self, on: bool) {
        self.places.iter_mut().for_each(|p| p.world.hold_saves = !on);
    }

    /// Write everything that changed. False when something did not reach the disk.
    pub fn save(&mut self) -> bool {
        (0..self.places.len()).fold(true, |ok, i| self.with(i, |world| world.save_chunks(true)) && ok)
    }

    /// Drop chunks that nobody sees.
    pub fn unload(&mut self, seats: &[Seat], view: i32) {
        let radius = view.max(TICKING_CHUNKS) + 1;
        for index in 0..self.places.len() {
            let spawn = self.places[0].world.spawn;
            let mut centers: Vec<_> = seats.iter().filter(|s| s.world == index).map(|s| (s.chunk(), radius)).collect();
            centers.push(((spawn.0 >> 4, spawn.2 >> 4), SPAWN_CHUNKS));
            let near = |(x, z): (i32, i32)| centers.iter().any(|((cx, cz), r)| (x - cx).abs() <= *r && (z - cz).abs() <= *r);
            self.with(index, |world| world.unload_chunks(UNLOADS_PER_TICK, near));
        }
    }

    // --- what clients see of the blocks ---

    pub fn block_changed(&mut self, index: usize, at: Pos) {
        let list = self.places[index].changes.entry((at.0 >> 4, at.2 >> 4)).or_default();
        if !list.contains(&at) {
            list.push(at);
        }
    }

    /// Send the changed blocks to everyone who has their chunk.
    pub fn flush_blocks(&mut self, seats: &mut [Seat]) {
        for (index, place) in self.places.iter_mut().enumerate() {
            let world = &place.world;
            for (chunk, list) in place.changes.drain() {
                let mut watchers: Vec<_> = seats.iter_mut().filter(|s| s.world == index && s.has_chunk(chunk)).collect();
                if watchers.is_empty() {
                    continue;
                }
                for packet in change_packets(world, chunk, &list) {
                    watchers.iter_mut().for_each(|s| s.send(packet.clone()));
                }
            }
        }
    }

    /// The data of one chunk, with the texts of its signs. Makes the chunk when it is not there.
    pub fn chunk_packets(&mut self, index: usize, (cx, cz): (i32, i32)) -> Vec<Packet> {
        self.with(index, |world| {
            // Trees and ores come with the neighbors.
            for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
                world.load_chunk(cx + dx, cz + dz);
            }
            world.finish_lighting();
        });
        let region = Region::chunk(cx, cz);
        let world = self.world(index);
        let mut out = vec![region_packet(world, region)];
        out.extend(sign_packets(world, &region));
        out
    }
}

fn is_animal(e: &Entity) -> bool {
    use EntityKind::*;
    matches!(e.kind, Pig(_) | Sheep(_) | Cow | Chicken(_) | Wolf(_) | Squid(_))
}

pub fn block_packet(world: &World, at: Pos) -> Packet {
    let (block_type, block_metadata) = (world.block_id(at.0, at.1, at.2), world.block_meta(at.0, at.1, at.2));
    Packet::BlockChange { x: at.0, y: at.1 as u8, z: at.2, block_type, block_metadata }
}

fn region_packet(world: &World, region: Region) -> Packet {
    let raw = region.collect(|cx, cz| {
        world.chunks.get(&(cx, cz)).map(|c| ChunkArrays {
            blocks: &c.blocks,
            meta: c.data.as_raw(),
            block_light: c.block_light.as_raw(),
            sky_light: c.sky_light.as_raw(),
        })
    });
    Packet::MapChunk {
        x: region.x,
        y: region.y as i16,
        z: region.z,
        x_size_minus1: (region.size_x - 1) as u8,
        y_size_minus1: (region.size_y - 1) as u8,
        z_size_minus1: (region.size_z - 1) as u8,
        compressed_data: compress(&raw),
    }
}

/// Signs are the only blocks with content that every client sees.
fn sign_packet(world: &World, (x, y, z): Pos) -> Option<Packet> {
    match world.tile_entity(x, y, z) {
        Some(TileEntity::Sign(sign)) => Some(Packet::UpdateSign { x, y: y as i16, z, lines: sign.lines.clone() }),
        _ => None,
    }
}

fn sign_packets(world: &World, region: &Region) -> Vec<Packet> {
    let inside = |at: &Pos| {
        (region.x..region.x + region.size_x).contains(&at.0)
            && (region.y..region.y + region.size_y).contains(&at.1)
            && (region.z..region.z + region.size_z).contains(&at.2)
    };
    let mut places: Vec<Pos> = Vec::new();
    for (cx, cz) in region.chunks() {
        places.extend(world.chunk_tile_entities(cx, cz).into_iter().map(|(at, _)| at).filter(|at| inside(at)));
    }
    let mut seen = HashSet::new();
    places.into_iter().filter(|at| seen.insert(*at)).filter_map(|at| sign_packet(world, at)).collect()
}

fn change_packets(world: &World, (cx, cz): (i32, i32), list: &[Pos]) -> Vec<Packet> {
    if let [at] = list {
        return std::iter::once(block_packet(world, *at)).chain(sign_packet(world, *at)).collect();
    }
    if list.len() < REGION_THRESHOLD {
        let record = |at: &Pos| {
            BlockRecord::new(at.0, at.1, at.2, world.block_id(at.0, at.1, at.2), world.block_meta(at.0, at.1, at.2))
        };
        let records = list.iter().map(record).collect();
        let change = Packet::MultiBlockChange { chunk_x: cx, chunk_z: cz, records };
        return std::iter::once(change).chain(list.iter().filter_map(|at| sign_packet(world, *at))).collect();
    }
    let bounds = |part: fn(&Pos) -> i32| {
        let all = list.iter().map(part);
        (all.clone().min().unwrap_or(0), all.max().unwrap_or(0))
    };
    let (x, y, z) = (bounds(|p| p.0), bounds(|p| p.1), bounds(|p| p.2));
    // Half bytes force even heights.
    let (low, high) = (y.0 & !1, (y.1 | 1) + 1);
    let region = Region { x: x.0, y: low, z: z.0, size_x: x.1 - x.0 + 1, size_y: high - low, size_z: z.1 - z.0 + 1 };
    std::iter::once(region_packet(world, region)).chain(sign_packets(world, &region)).collect()
}
