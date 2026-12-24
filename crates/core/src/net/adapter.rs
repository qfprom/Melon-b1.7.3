//! The only file that ties the network code to `World`, generation, saves, item tables and crafting.
//!
//! Everything the client and the server need from the game goes through [`ClientWorld`] and [`ServerWorld`].
//! Marks of `SWARM-STUB` show where a small local version stands in until the owning module provides the real one.

use super::entity::{EntityKind, EntityView};
use super::geom::{move_box, Aabb};
use super::region::{ChunkArrays, ChunkArraysMut, Region, WORLD_HEIGHT};
use super::wire::WireItem;
use crate::java_random::JavaRandom;
use crate::packets::Packet;
use crate::nbt::{self, Compound, NamedTag, NbtTag};
use crate::region::RegionFile;
use crate::save::{ChunkRecord, LoadedChunk};
use crate::world::{Chunk, NibbleArray, World};
use crate::Result;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub type Pos = (i32, i32, i32);

fn chunk_of(x: i32, z: i32) -> (i32, i32) {
    (x >> 4, z >> 4)
}

// ---------------------------------------------------------------------------------------------------------------
// Client side

/// World operations that server packets cause on a client.
pub trait ClientWorld {
    /// Create an empty chunk, also in place of one that is there, or drop one.
    fn prepare_chunk(&mut self, cx: i32, cz: i32, load: bool);
    /// Overwrite a box with blocks, metadata and light.
    fn apply_region(&mut self, region: &Region, raw: &[u8]);
    fn set_block(&mut self, x: i32, y: i32, z: i32, block: u8, meta: u8);
    fn block(&self, x: i32, y: i32, z: i32) -> (u8, u8);
    /// Forget every chunk: login or another dimension.
    fn reset(&mut self, dimension: i8);
    /// A piston moves or a note block plays. A world that shows this changes the blocks by itself.
    fn act_on_block(&mut self, _at: (i32, i32, i32), _a: u8, _b: u8) {}
    /// An explosion packet. False when the world leaves it to the client to take the blocks away.
    fn explode(&mut self, _packet: &Packet) -> bool {
        false
    }
    /// Blocks that the world changed by itself since the last call, with what was there before.
    fn take_guesses(&mut self) -> Vec<((i32, i32, i32), (u8, u8))> {
        Vec::new()
    }
}

impl ClientWorld for World {
    fn prepare_chunk(&mut self, cx: i32, cz: i32, load: bool) {
        self.tile_entities.take_chunk(cx, cz);
        if !load {
            self.remove_chunk(cx, cz);
        } else {
            let mut chunk = Chunk::new(cx, cz);
            // The game fills new client chunks with full sky light.
            chunk.sky_light = NibbleArray::from_raw(vec![0xFF; chunk.sky_light.as_raw().len()]);
            self.put_chunk(chunk);
        }
    }

    fn apply_region(&mut self, region: &Region, raw: &[u8]) {
        region.distribute(raw, |cx, cz, apply| {
            let Some(chunk) = self.chunks.get_mut(&(cx, cz)) else { return };
            let mut meta = chunk.data.as_raw().to_vec();
            let mut block_light = chunk.block_light.as_raw().to_vec();
            let mut sky_light = chunk.sky_light.as_raw().to_vec();
            apply(ChunkArraysMut {
                blocks: &mut chunk.blocks,
                meta: &mut meta,
                block_light: &mut block_light,
                sky_light: &mut sky_light,
            });
            chunk.data = NibbleArray::from_raw(meta);
            chunk.block_light = NibbleArray::from_raw(block_light);
            chunk.sky_light = NibbleArray::from_raw(sky_light);
            let _ = chunk.recalc_heightmap();
        });
    }

    fn set_block(&mut self, x: i32, y: i32, z: i32, block: u8, meta: u8) {
        if self.set_block_raw(x, y, z, block, meta) {
            self.mark_block_changed(x, y, z);
        }
    }

    fn block(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        (self.get_block(x, y, z).unwrap_or(0), self.get_block_meta(x, y, z).unwrap_or(0))
    }

    fn reset(&mut self, dimension: i8) {
        self.chunks.clear();
        self.tile_entities.clear();
        self.set_dimension(dimension as i32);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Items

/// Item facts and recipes.
pub mod items {
    use super::WireItem;
    use crate::items::ItemStack;

    fn core(item: WireItem) -> ItemStack {
        ItemStack::new(item.id, item.count, item.damage)
    }

    fn wire(item: ItemStack) -> WireItem {
        WireItem::new(item.id, item.count, item.damage)
    }

    /// Whether the client knows this ID.
    pub fn exists(id: i32) -> bool {
        match id {
            1..=96 => true,
            256..=359 | 2256 | 2257 => true,
            _ => false,
        }
    }

    pub fn max_stack(item: &WireItem) -> i8 {
        core(*item).max_stack()
    }

    pub fn max_damage(id: i16) -> i16 {
        core(WireItem::new(id, 1, 0)).max_damage()
    }

    /// Items whose damage value names a kind, not wear.
    pub fn has_kinds(id: i16) -> bool {
        matches!(id, 6 | 17 | 18 | 35 | 44 | 263 | 351)
    }

    /// Armor slot from 0, the helmet, to 3, the boots.
    pub fn armor_slot(id: i16) -> Option<usize> {
        match id {
            298..=317 => Some((id as usize - 298) % 4),
            86 => Some(0),
            _ => None,
        }
    }

    /// Protection points of one armor piece.
    pub fn armor_points(id: i16) -> i32 {
        if (298..=317).contains(&id) { [3, 8, 6, 3][(id as usize - 298) % 4] } else { 0 }
    }

    /// Result of a square crafting grid.
    pub fn craft(grid: &[Option<WireItem>]) -> Option<WireItem> {
        let side = if grid.len() == 9 { 3 } else { 2 };
        let cells: Vec<_> = grid.iter().map(|c| c.map(core)).collect();
        crate::crafting::craft(&cells, side).map(wire)
    }

    /// What stays in the grid after crafting: a bucket for a filled bucket.
    pub fn crafting_remainder(id: i16) -> Option<WireItem> {
        matches!(id, 326 | 327 | 335).then(|| WireItem::new(325, 1, 0))
    }

    pub fn smelt(id: i16) -> Option<WireItem> {
        crate::furnace::smelt_result(id).map(wire)
    }

    pub fn fuel_ticks(id: i16) -> i16 {
        crate::furnace::fuel_ticks(id) as i16
    }

    /// Hearts restored in half hearts, and what the hand holds afterwards.
    // SWARM-STUB: item use belongs to the items owner.
    pub fn eat(item: WireItem) -> Option<(i32, Option<WireItem>)> {
        let heal = match item.id {
            260 => 4,
            282 => return Some((10, Some(WireItem::new(281, 1, 0)))),
            297 => 5,
            319 => 3,
            320 => 8,
            322 => 42,
            349 => 2,
            350 => 5,
            357 => 1,
            _ => return None,
        };
        let rest = (item.count > 1).then(|| WireItem { count: item.count - 1, ..item });
        Some((heal, rest))
    }

    /// Damage of a hit with this item, in half hearts.
    // SWARM-STUB: tool damage belongs to the items owner.
    pub fn attack_damage(id: i16) -> i32 {
        const TIERS: [(i16, i32); 4] = [(267, 2), (268, 0), (272, 1), (276, 3)];
        if let Some((_, tier)) = TIERS.iter().find(|(sword, _)| *sword == id) {
            return 4 + tier * 2;
        }
        let tier = match id {
            256..=258 => 2,
            269..=271 | 284..=286 => 0,
            273..=275 => 1,
            277..=279 => 3,
            283 => return 4,
            _ => return 1,
        };
        // Axes hit harder than pickaxes, and those harder than shovels.
        let class = match id { 258 | 271 | 275 | 279 | 286 => 3, 257 | 270 | 274 | 278 | 285 => 2, _ => 1 };
        class + tier
    }

    pub fn split(item: &mut Option<WireItem>, n: i8) -> Option<WireItem> {
        let whole = (*item)?;
        if whole.count <= n {
            return item.take();
        }
        *item = Some(WireItem { count: whole.count - n, ..whole });
        Some(WireItem { count: n, ..whole })
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Server side

/// Content of a block with extra state.
#[derive(Debug, Clone, PartialEq)]
pub enum Tile {
    Chest(Vec<Option<WireItem>>),
    Dispenser(Vec<Option<WireItem>>),
    Furnace(Furnace),
    Sign([String; 4]),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Furnace {
    /// Input, fuel, output.
    pub slots: Vec<Option<WireItem>>,
    pub burn: i16,
    pub burn_total: i16,
    pub cook: i16,
}

impl Tile {
    pub fn slots(&self) -> &[Option<WireItem>] {
        match self {
            Tile::Chest(s) | Tile::Dispenser(s) => s,
            Tile::Furnace(f) => &f.slots,
            Tile::Sign(_) => &[],
        }
    }

    pub fn slots_mut(&mut self) -> &mut [Option<WireItem>] {
        match self {
            Tile::Chest(s) | Tile::Dispenser(s) => s,
            Tile::Furnace(f) => &mut f.slots,
            Tile::Sign(_) => &mut [],
        }
    }
}

/// Something in the world that clients have to hear about.
#[derive(Debug, Clone, PartialEq)]
pub enum Signal {
    Block(Pos),
    /// Sound or particles. `except` already played it.
    Effect { id: i32, at: Pos, data: i32, except: Option<i32> },
    Action { at: Pos, a: u8, b: u8 },
    Rain(bool),
}

/// Outcome of a right click on a block.
#[derive(Debug, Clone, PartialEq)]
pub enum Activation {
    /// The block does nothing. The held item gets its turn.
    None,
    Done,
    Workbench,
    /// Chests with the given parts, upper half first.
    Chest(Vec<Pos>),
    Furnace(Pos),
    Dispenser(Pos),
    /// Position of the bed's head.
    Bed(Pos),
}

/// The acting player as far as block rules care.
#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub id: i32,
    pub yaw: f32,
    pub held: Option<WireItem>,
    pub on_ground: bool,
}

pub struct ItemState {
    pub stack: WireItem,
    pub age: i32,
    pub pickup_delay: i32,
    pub on_ground: bool,
}

pub struct WorldEntity {
    pub view: EntityView,
    /// Set for dropped items.
    pub item: Option<ItemState>,
    pub dead: bool,
}

/// Facts from `level.dat` that all dimensions share.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelInfo {
    pub seed: i64,
    pub time: i64,
    pub spawn: Pos,
    pub raining: bool,
    pub rain_time: i32,
    pub thundering: bool,
    pub thunder_time: i32,
}

/// One dimension of the server.
pub struct ServerWorld {
    pub world: World,
    pub dimension: i8,
    pub level: LevelInfo,
    pub tiles: HashMap<Pos, Tile>,
    pub entities: Vec<WorldEntity>,
    pub signals: Vec<Signal>,
    pub random: JavaRandom,
    /// Folder that holds `region`.
    folder: PathBuf,
    regions: HashMap<(i32, i32), RegionFile>,
    dirty: HashSet<(i32, i32)>,
    /// Saved entities and tiles that this server does not understand. They are written back unchanged.
    foreign: HashMap<(i32, i32), (Vec<NbtTag>, Vec<NbtTag>)>,
}

const ITEM_LIFETIME: i32 = 6000;

/// Collision boxes of a block, relative to its corner.
// SWARM-STUB: `block::collision_boxes` of the blocks owner replaces this table.
fn block_boxes(id: u8, meta: u8) -> Vec<[f64; 6]> {
    const FULL: [f64; 6] = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    const T: f64 = 0.1875;
    let low = |h: f64| vec![[0.0, 0.0, 0.0, 1.0, h, 1.0]];
    match id {
        0 | 6 | 8..=11 | 27 | 28 | 30..=32 | 37..=40 | 50 | 51 | 55 | 59 | 63 | 66 | 68..=70 | 72 | 75..=78 | 83 | 90 => {
            if id == 78 && meta & 7 >= 3 { low(0.5) } else { vec![] }
        }
        26 => low(0.5625),
        44 => low(0.5),
        53 | 67 => {
            let (a, b) = match meta & 3 {
                0 => ([0.5, 0.0, 0.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 0.5, 0.5, 1.0]),
                1 => ([0.0, 0.0, 0.0, 0.5, 1.0, 1.0], [0.5, 0.0, 0.0, 1.0, 0.5, 1.0]),
                2 => ([0.0, 0.0, 0.5, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0, 0.5, 0.5]),
                _ => ([0.0, 0.0, 0.0, 1.0, 1.0, 0.5], [0.0, 0.0, 0.5, 1.0, 0.5, 1.0]),
            };
            vec![a, b]
        }
        64 | 71 => {
            let side = if meta & 4 == 0 { meta.wrapping_sub(1) & 3 } else { meta & 3 };
            vec![match side {
                0 => [0.0, 0.0, 0.0, 1.0, 1.0, T],
                1 => [1.0 - T, 0.0, 0.0, 1.0, 1.0, 1.0],
                2 => [0.0, 0.0, 1.0 - T, 1.0, 1.0, 1.0],
                _ => [0.0, 0.0, 0.0, T, 1.0, 1.0],
            }]
        }
        65 => vec![match meta {
            2 => [0.0, 0.0, 0.875, 1.0, 1.0, 1.0],
            3 => [0.0, 0.0, 0.0, 1.0, 1.0, 0.125],
            4 => [0.875, 0.0, 0.0, 1.0, 1.0, 1.0],
            _ => [0.0, 0.0, 0.0, 0.125, 1.0, 1.0],
        }],
        81 => vec![[0.0625, 0.0, 0.0625, 0.9375, 0.9375, 0.9375]],
        85 => low(1.5),
        88 => low(0.875),
        92 => vec![[(1.0 + 2.0 * meta as f64) / 16.0, 0.0, 0.0625, 0.9375, 0.4375, 0.9375]],
        93 | 94 => low(0.125),
        96 => vec![match (meta & 4 != 0, meta & 3) {
            (false, _) => [0.0, 0.0, 0.0, 1.0, T, 1.0],
            (true, 0) => [0.0, 0.0, 1.0 - T, 1.0, 1.0, 1.0],
            (true, 1) => [0.0, 0.0, 0.0, 1.0, 1.0, T],
            (true, 2) => [1.0 - T, 0.0, 0.0, 1.0, 1.0, 1.0],
            (true, _) => [0.0, 0.0, 0.0, T, 1.0, 1.0],
        }],
        _ => vec![FULL],
    }
}

/// Blocks that a new block may overwrite.
fn is_replaceable(id: u8) -> bool {
    matches!(id, 0 | 8..=11 | 51 | 78)
}

/// Neighbor cell on the given face.
pub fn offset(at: Pos, face: u8) -> Pos {
    let (x, y, z) = at;
    match face {
        0 => (x, y - 1, z),
        1 => (x, y + 1, z),
        2 => (x, y, z - 1),
        3 => (x, y, z + 1),
        4 => (x - 1, y, z),
        5 => (x + 1, y, z),
        _ => at,
    }
}

/// Horizontal step of a bed's direction, from foot to head.
pub fn bed_step(meta: u8) -> (i32, i32) {
    [(0, 1), (-1, 0), (0, -1), (1, 0)][(meta & 3) as usize]
}

impl ServerWorld {
    /// Open a dimension of the save in `dir`. `level` comes from [`load_level`].
    pub fn open(dir: &Path, dimension: i8, level: LevelInfo) -> Result<Self> {
        let folder = if dimension == 0 { dir.to_path_buf() } else { dir.join(format!("DIM{dimension}")) };
        fs::create_dir_all(folder.join("region"))?;
        // SWARM-STUB: this server has its own block rules, so the world only stores blocks and light.
        let mut world = World::new();
        world.set_dimension(dimension as i32);
        world.block_hook = Some(std::sync::Arc::new(|_, _, _, _, _, _| {}));
        Ok(Self {
            world,
            dimension,
            random: JavaRandom::new(level.seed ^ 0x6d656c6f6e ^ dimension as i64),
            level,
            tiles: HashMap::new(),
            entities: Vec::new(),
            signals: Vec::new(),
            folder,
            regions: HashMap::new(),
            dirty: HashSet::new(),
            foreign: HashMap::new(),
        })
    }

    // Chunks

    pub fn is_loaded(&self, cx: i32, cz: i32) -> bool {
        self.world.has_chunk(cx, cz)
    }

    /// Load or generate a chunk. `ids` hands out entity IDs for saved items.
    pub fn load_chunk(&mut self, cx: i32, cz: i32, ids: &mut EntityIds) {
        if self.is_loaded(cx, cz) {
            return;
        }
        if let Some(chunk) = self.read_chunk(cx, cz, ids) {
            self.world.put_chunk(chunk);
            return;
        }
        let chunk = generate_chunk(self.dimension, self.level.seed, cx, cz);
        self.world.put_chunk(chunk);
        self.dirty.insert((cx, cz));
    }

    fn region(&mut self, cx: i32, cz: i32) -> Result<&mut RegionFile> {
        let key = (cx >> 5, cz >> 5);
        let path = self.region_path(key);
        match self.regions.entry(key) {
            Entry::Occupied(open) => Ok(open.into_mut()),
            Entry::Vacant(slot) => Ok(slot.insert(RegionFile::open(&path)?)),
        }
    }

    fn region_path(&self, (rx, rz): (i32, i32)) -> PathBuf {
        self.folder.join("region").join(format!("r.{rx}.{rz}.mcr"))
    }

    fn read_chunk(&mut self, cx: i32, cz: i32, ids: &mut EntityIds) -> Option<Chunk> {
        let root = self.region(cx, cz).ok()?.read_chunk_nbt(cx & 31, cz & 31).ok()??.into_compound().ok()?;
        let record = LoadedChunk::from_nbt(&root, cx, cz).ok()??.record;
        let mut chunk = Chunk::from_blocks(cx, cz, record.blocks);
        chunk.data = NibbleArray::from_raw(record.data);
        chunk.sky_light = NibbleArray::from_raw(record.sky_light);
        chunk.block_light = NibbleArray::from_raw(record.block_light);
        chunk.populated = record.terrain_populated;
        chunk.rebuild_heights();
        let level = root.get("Level")?.as_compound()?;
        let list = |name: &str| match level.get(name) {
            Some(NbtTag::List { items, .. }) => items.clone(),
            _ => Vec::new(),
        };
        let mut unknown = (Vec::new(), Vec::new());
        for tag in list("Entities") {
            match tag.as_compound().and_then(|c| read_item_entity(c, ids)) {
                Some(entity) => self.entities.push(entity),
                None => unknown.0.push(tag),
            }
        }
        for tag in list("TileEntities") {
            match tag.as_compound().and_then(read_tile) {
                Some((at, tile)) => { self.tiles.insert(at, tile); }
                None => unknown.1.push(tag),
            }
        }
        self.foreign.insert((cx, cz), unknown);
        Some(chunk)
    }

    fn store_chunk(&mut self, cx: i32, cz: i32) -> Result<()> {
        let Some(chunk) = self.world.get_chunk(cx, cz) else { return Ok(()) };
        let mut root = ChunkRecord {
            last_update: self.level.time,
            blocks: chunk.blocks.clone(),
            data: chunk.data.as_raw().to_vec(),
            sky_light: chunk.sky_light.as_raw().to_vec(),
            block_light: chunk.block_light.as_raw().to_vec(),
            height_map: chunk.height_map.to_vec(),
            terrain_populated: true,
            ..ChunkRecord::empty(cx, cz)
        }
        .to_nbt();
        let (mut entities, mut tiles) = self.foreign.get(&(cx, cz)).cloned().unwrap_or_default();
        entities.extend(self.entities.iter().filter(|e| !e.dead && entity_chunk(e) == (cx, cz)).filter_map(write_item_entity));
        tiles.extend(self.tiles.iter().filter(|(at, _)| chunk_of(at.0, at.2) == (cx, cz)).map(|(at, t)| write_tile(*at, t)));
        if let Some(NbtTag::Compound(level)) = root.get_mut("Level") {
            level.insert("Entities".into(), NbtTag::List { element_type: 10, items: entities });
            level.insert("TileEntities".into(), NbtTag::List { element_type: 10, items: tiles });
        }
        let now = unix_seconds() as u32;
        self.region(cx, cz)?.write_chunk_nbt(cx & 31, cz & 31, &NamedTag::root(root), now)
    }

    /// Drop a chunk from memory, keeping its content for the save.
    pub fn unload_chunk(&mut self, cx: i32, cz: i32) -> Result<()> {
        if self.is_dirty(cx, cz) {
            self.store_chunk(cx, cz)?;
        }
        self.world.remove_chunk(cx, cz);
        self.tiles.retain(|at, _| chunk_of(at.0, at.2) != (cx, cz));
        self.entities.retain(|e| entity_chunk(e) != (cx, cz));
        self.foreign.remove(&(cx, cz));
        Ok(())
    }

    fn is_dirty(&self, cx: i32, cz: i32) -> bool {
        self.dirty.contains(&(cx, cz))
            || self.entities.iter().any(|e| entity_chunk(e) == (cx, cz))
            || self.tiles.keys().any(|at| chunk_of(at.0, at.2) == (cx, cz))
    }

    /// Write every changed chunk to disk.
    pub fn save(&mut self) -> Result<()> {
        let loaded: Vec<_> = self.world.chunks.keys().copied().collect();
        for (cx, cz) in loaded {
            if self.is_dirty(cx, cz) {
                self.store_chunk(cx, cz)?;
            }
        }
        self.dirty.clear();
        Ok(())
    }

    /// Raw payload of a map chunk packet.
    pub fn region_payload(&self, region: &Region) -> Vec<u8> {
        region.collect(|cx, cz| {
            self.world.get_chunk(cx, cz).map(|c| ChunkArrays {
                blocks: &c.blocks,
                meta: c.data.as_raw(),
                block_light: c.block_light.as_raw(),
                sky_light: c.sky_light.as_raw(),
            })
        })
    }

    // Blocks

    pub fn block(&self, (x, y, z): Pos) -> (u8, u8) {
        ClientWorld::block(&self.world, x, y, z)
    }

    /// Change a block and tell the clients.
    pub fn set_block(&mut self, at: Pos, id: u8, meta: u8) {
        let (cx, cz) = chunk_of(at.0, at.2);
        if !(0..WORLD_HEIGHT).contains(&at.1) || !self.is_loaded(cx, cz) || self.block(at) == (id, meta) {
            return;
        }
        self.world.set_block(at.0, at.1, at.2, id, meta);
        self.world.finish_lighting();
        self.world.events.clear();
        self.dirty.insert((cx, cz));
        self.signals.push(Signal::Block(at));
    }

    /// Solid boxes that touch `area`.
    pub fn collision_boxes(&self, area: &Aabb) -> Vec<Aabb> {
        let lo = area.min.map(|v| v.floor() as i32);
        let hi = area.max.map(|v| (v + 1.0).floor() as i32);
        let mut out = Vec::new();
        for x in lo[0]..hi[0] {
            for z in lo[2]..hi[2] {
                // One block lower as well: fences are taller than their cell.
                for y in lo[1] - 1..hi[1] {
                    let (id, mut meta) = self.block((x, y, z));
                    if id == 0 {
                        continue;
                    }
                    if matches!(id, 64 | 71) && meta & 8 != 0 {
                        meta = self.block((x, y - 1, z)).1;
                    }
                    for b in block_boxes(id, meta) {
                        let shape = Aabb::new(b[0], b[1], b[2], b[3], b[4], b[5]).moved([x as f64, y as f64, z as f64]);
                        if shape.intersects(area) {
                            out.push(shape);
                        }
                    }
                }
            }
        }
        out
    }

    /// Whether any block, solid or not, lies in `area`.
    pub fn has_blocks(&self, area: &Aabb) -> bool {
        self.any_block(area, |id| id != 0)
    }

    pub fn any_block(&self, area: &Aabb, test: impl Fn(u8) -> bool) -> bool {
        let lo = area.min.map(|v| v.floor() as i32);
        let hi = area.max.map(|v| (v + 1.0).floor() as i32);
        (lo[0]..hi[0]).any(|x| (lo[1]..hi[1]).any(|y| (lo[2]..hi[2]).any(|z| test(self.block((x, y, z)).0))))
    }

    /// First free height for a player above a solid block.
    pub fn surface(&self, x: i32, z: i32) -> i32 {
        (1..WORLD_HEIGHT)
            .rev()
            .find(|&y| !block_boxes(self.block((x, y - 1, z)).0, 0).is_empty())
            .unwrap_or(64)
    }

    /// Progress per tick when `actor` mines this block. 1 or more breaks it at once.
    pub fn mining_speed(&self, at: Pos, actor: &Actor, in_water: bool) -> f32 {
        let id = self.block(at).0;
        let hardness = crate::blocks::def(id).hardness;
        if hardness < 0.0 {
            return 0.0;
        }
        let tool = actor.held.map_or(0, |i| i.id as u16);
        if !can_harvest(tool, id) {
            return 1.0 / hardness / 100.0;
        }
        let mut speed = crate::tools::tool_speed(tool, id);
        if in_water {
            speed /= 5.0;
        }
        if !actor.on_ground {
            speed /= 5.0;
        }
        speed / hardness / 30.0
    }

    /// Break a block for a player. Returns the worn tool.
    // SWARM-STUB: drops and tool wear belong to the blocks and items owners.
    pub fn harvest(&mut self, at: Pos, actor: &Actor, ids: &mut EntityIds) -> Option<WireItem> {
        let (id, meta) = self.block(at);
        if id == 0 {
            return actor.held;
        }
        self.signals.push(Signal::Effect { id: 2001, at, data: id as i32 | (meta as i32) << 8, except: Some(actor.id) });
        let mut held = actor.held;
        let hardness = crate::blocks::def(id).hardness;
        if let Some(tool) = &mut held {
            let limit = items::max_damage(tool.id);
            if limit > 0 && hardness != 0.0 {
                tool.damage += if matches!(tool.id, 267 | 268 | 272 | 276 | 283) { 2 } else { 1 };
                if tool.damage > limit {
                    held = None;
                }
            }
        }
        let drops = can_harvest(actor.held.map_or(0, |i| i.id as u16), id);
        self.remove_block(at);
        if drops {
            let drop_id = crate::blocks::def(id).drop_id as i16;
            let is_upper_half = matches!(id, 26 | 64 | 71) && meta & 8 != 0;
            if drop_id > 0 && !is_upper_half {
                let damage = if matches!(id, 17 | 35 | 43 | 44) { meta as i16 } else { 0 };
                let count = if id == 43 { 2 } else { 1 };
                self.drop_in_block(at, WireItem::new(drop_id, count, damage), ids);
            }
        }
        if let Some(tile) = self.tiles.remove(&at) {
            for item in tile.slots().iter().flatten() {
                self.drop_in_block(at, *item, ids);
            }
        }
        held
    }

    /// Remove a block with its other half.
    fn remove_block(&mut self, at: Pos) {
        let (id, meta) = self.block(at);
        self.set_block(at, 0, 0);
        let other = match id {
            64 | 71 => if meta & 8 != 0 { offset(at, 0) } else { offset(at, 1) },
            26 => {
                let (dx, dz) = bed_step(meta);
                let sign = if meta & 8 != 0 { -1 } else { 1 };
                (at.0 + dx * sign, at.1, at.2 + dz * sign)
            }
            _ => return,
        };
        if self.block(other).0 == id {
            self.set_block(other, 0, 0);
        }
    }

    /// Hit a block without breaking it yet.
    pub fn punch(&mut self, at: Pos, face: u8) {
        let next = offset(at, face);
        if self.block(next).0 == 51 {
            self.signals.push(Signal::Effect { id: 1004, at: next, data: 0, except: None });
            self.set_block(next, 0, 0);
        }
        if matches!(self.block(at).0, 64 | 69 | 77 | 96) {
            self.activate(at, None);
        }
    }

    /// Right click on a block.
    // SWARM-STUB: `block::on_activated` replaces the state changes in here.
    pub fn activate(&mut self, at: Pos, actor: Option<&Actor>) -> Activation {
        let (id, meta) = self.block(at);
        let except = actor.map(|a| a.id);
        let blocked = |w: &Self, p: Pos| crate::block::is_opaque_cube(w.block(offset(p, 1)).0) && w.block(offset(p, 1)).0 != 54;
        match id {
            23 => Activation::Dispenser(at),
            58 => Activation::Workbench,
            61 | 62 => Activation::Furnace(at),
            54 => {
                let mut parts = vec![at];
                for (face, first) in [(4, true), (5, false), (2, true), (3, false)] {
                    let other = offset(at, face);
                    if self.block(other).0 == 54 {
                        if first { parts.insert(0, other) } else { parts.push(other) }
                    }
                }
                if parts.iter().any(|p| blocked(self, *p)) { Activation::Done } else { Activation::Chest(parts) }
            }
            26 => {
                let (dx, dz) = bed_step(meta);
                let head = if meta & 8 != 0 { at } else { (at.0 + dx, at.1, at.2 + dz) };
                if self.block(head).0 == 26 { Activation::Bed(head) } else { Activation::Done }
            }
            64 => {
                let bottom = if meta & 8 != 0 { offset(at, 0) } else { at };
                let meta = self.block(bottom).1 ^ 4;
                self.set_block(bottom, 64, meta);
                if self.block(offset(bottom, 1)).0 == 64 {
                    self.set_block(offset(bottom, 1), 64, meta | 8);
                }
                self.signals.push(Signal::Effect { id: 1003, at, data: 0, except });
                Activation::Done
            }
            96 => {
                self.set_block(at, 96, meta ^ 4);
                self.signals.push(Signal::Effect { id: 1003, at, data: 0, except });
                Activation::Done
            }
            69 => {
                self.set_block(at, 69, meta ^ 8);
                Activation::Done
            }
            93 | 94 => {
                self.set_block(at, id, (meta & 3) | (meta + 4 & 12));
                Activation::Done
            }
            71 | 77 | 25 | 84 | 92 => Activation::Done,
            _ => Activation::None,
        }
    }

    /// Use the held item on a block face. Returns the new stack when something happened.
    // SWARM-STUB: `on_placed`, `can_place_at` and item use of the blocks and items owners replace this.
    pub fn use_item_on(&mut self, at: Pos, face: u8, actor: &Actor, bodies: &[Aabb]) -> Option<Option<WireItem>> {
        let item = actor.held.filter(|i| i.count > 0)?;
        let clicked = self.block(at).0;
        let consumed = items::split(&mut Some(item), i8::MAX).map(|i| (i.count > 1).then(|| WireItem { count: i.count - 1, ..i }));
        let turn = |steps: f32, shift: f32| ((actor.yaw * steps / 360.0) as f64 + shift as f64).floor() as i32;
        if (290..=294).contains(&item.id) {
            if !matches!(clicked, 2 | 3) || face == 0 || self.block(offset(at, 1)).0 != 0 {
                return None;
            }
            self.set_block(at, 60, 0);
            let worn = WireItem { damage: item.damage + 1, ..item };
            return Some((worn.damage <= items::max_damage(item.id)).then_some(worn));
        }
        if item.id == 44 && face == 1 && self.block(at) == (44, item.damage as u8) {
            self.set_block(at, 43, item.damage as u8);
            return consumed;
        }
        let (target, face) = if clicked == 78 { (at, 0) } else { (offset(at, face), face) };
        let below = self.block(offset(target, 0)).0;
        let solid_below = crate::block::is_opaque_cube(below);
        let plan: Vec<(Pos, u8, u8)> = match item.id {
            323 => {
                if face == 0 || !crate::blocks::is_solid(clicked) {
                    return None;
                }
                if face == 1 {
                    vec![(target, 63, (((actor.yaw + 180.0) * 16.0 / 360.0) as f64 + 0.5).floor() as i32 as u8 & 15)]
                } else {
                    vec![(target, 68, face)]
                }
            }
            324 | 330 => {
                if face != 1 || !solid_below {
                    return None;
                }
                let block = if item.id == 324 { 64 } else { 71 };
                let meta = (((actor.yaw + 180.0) * 4.0 / 360.0) as f64 - 0.5).floor() as i32 as u8 & 3;
                vec![(target, block, meta), (offset(target, 1), block, meta | 8)]
            }
            355 => {
                let meta = turn(4.0, 0.5) as u8 & 3;
                let (dx, dz) = bed_step(meta);
                let head = (target.0 + dx, target.1, target.2 + dz);
                if face != 1 || !solid_below || !crate::block::is_opaque_cube(self.block(offset(head, 0)).0) {
                    return None;
                }
                vec![(target, 26, meta), (head, 26, meta | 8)]
            }
            295 => {
                if face != 1 || clicked != 60 {
                    return None;
                }
                vec![(target, 59, 0)]
            }
            331 if solid_below => vec![(target, 55, 0)],
            338 if matches!(below, 2 | 3 | 12 | 83) => vec![(target, 83, 0)],
            354 if solid_below => vec![(target, 92, 0)],
            356 if solid_below => vec![(target, 93, (turn(4.0, 0.5) as u8 + 2) & 3)],
            1..=255 => {
                let block = item.id as u8;
                let meta = match block {
                    6 | 17 | 35 | 44 => item.damage as u8,
                    18 => item.damage as u8 | 8,
                    50 | 75 | 76 if face != 0 && crate::block::is_opaque_cube(clicked) => [0, 5, 4, 3, 2, 1][face.min(5) as usize],
                    65 if face >= 2 && crate::block::is_opaque_cube(clicked) => face,
                    69 | 77 if face >= 2 && crate::block::is_opaque_cube(clicked) => 6 - face,
                    69 if face == 1 => 5,
                    96 if face >= 2 && crate::block::is_opaque_cube(clicked) => face - 2,
                    50 | 65 | 69 | 75..=77 | 96 => return None,
                    53 | 67 => [2, 1, 3, 0][(turn(4.0, 0.5) & 3) as usize],
                    23 | 61 | 62 => [2, 5, 3, 4][(turn(4.0, 0.5) & 3) as usize],
                    86 | 91 => turn(4.0, 2.5) as u8 & 3,
                    37 | 38 if !matches!(below, 2 | 3 | 60) => return None,
                    70 | 72 | 78 if !solid_below => return None,
                    _ => 0,
                };
                vec![(target, block, meta)]
            }
            _ => return None,
        };
        for (cell, block, meta) in &plan {
            if cell.1 >= WORLD_HEIGHT || !is_replaceable(self.block(*cell).0) {
                return None;
            }
            let corner = [cell.0 as f64, cell.1 as f64, cell.2 as f64];
            let hits_body = block_boxes(*block, *meta).iter().any(|b| {
                let shape = Aabb::new(b[0], b[1], b[2], b[3], b[4], b[5]).moved(corner);
                bodies.iter().any(|body| body.intersects(&shape))
            });
            if hits_body {
                return None;
            }
        }
        for (cell, block, meta) in &plan {
            self.set_block(*cell, *block, *meta);
            if let Some(tile) = new_tile(*block) {
                self.tiles.insert(*cell, tile);
            }
        }
        consumed
    }

    /// The block's stored content, created on demand for blocks that must have one.
    pub fn tile_mut(&mut self, at: Pos) -> Option<&mut Tile> {
        let fresh = new_tile(self.block(at).0)?;
        self.dirty.insert(chunk_of(at.0, at.2));
        Some(self.tiles.entry(at).or_insert(fresh))
    }

    /// Pick the world spawn: a column near the origin with sand on top.
    // SWARM-STUB: the game asks the raw terrain, without a limit. The attempt limit keeps the start of a server short.
    pub fn find_spawn(&mut self, ids: &mut EntityIds) -> Pos {
        let (mut x, mut z) = (0, 0);
        for _ in 0..60 {
            self.load_chunk(x >> 4, z >> 4, ids);
            let y = self.surface(x, z);
            if self.block((x, y - 1, z)).0 == 12 {
                return (x, 64, z);
            }
            x += self.random.next_i32_bound(64) - self.random.next_i32_bound(64);
            z += self.random.next_i32_bound(64) - self.random.next_i32_bound(64);
        }
        (0, 64, 0)
    }

    /// A free place next to a bed for its owner, or `None` when the bed is gone or walled in.
    pub fn bed_exit(&self, head: Pos) -> Option<Pos> {
        let (id, meta) = self.block(head);
        if id != 26 {
            return None;
        }
        let (dx, dz) = bed_step(meta);
        let open = |at: Pos| !crate::blocks::is_solid(self.block(at).0);
        (0..=1).find_map(|half| {
            let (cx, cz) = (head.0 - dx * half, head.2 - dz * half);
            (cx - 1..=cx + 1).flat_map(|x| (cz - 1..=cz + 1).map(move |z| (x, head.1, z))).find(|&at| {
                crate::block::is_opaque_cube(self.block(offset(at, 0)).0) && open(at) && open(offset(at, 1))
            })
        })
    }

    /// Where a traveler to this dimension comes out, building a portal when none is near.
    // SWARM-STUB: the portal search and frame builder of the dimensions owner replace this.
    pub fn portal_exit(&mut self, x: f64, z: f64, ids: &mut EntityIds) -> [f64; 3] {
        let (bx, bz) = (x.floor() as i32, z.floor() as i32);
        let (cx, cz) = chunk_of(bx, bz);
        for ox in -1..=1 {
            for oz in -1..=1 {
                self.load_chunk(cx + ox, cz + oz, ids);
            }
        }
        let near = (bx - 16..=bx + 16)
            .flat_map(|x| (bz - 16..=bz + 16).flat_map(move |z| (1..WORLD_HEIGHT).map(move |y| (x, y, z))))
            .filter(|&at| self.block(at).0 == 90 && self.block(offset(at, 0)).0 != 90)
            .min_by_key(|at| (at.0 - bx).pow(2) + (at.2 - bz).pow(2));
        let at = near.unwrap_or_else(|| {
            let top = if self.dimension == 0 { WORLD_HEIGHT - 6 } else { 100 };
            let floor = (30..top).find(|&y| {
                crate::blocks::is_solid(self.block((bx, y - 1, bz)).0) && (y..y + 3).all(|y| self.block((bx, y, bz)).0 == 0)
            });
            let y = floor.unwrap_or(70);
            for dx in -1..=2 {
                for dy in -1..=3 {
                    for dz in -1..=1 {
                        let frame = dx == -1 || dx == 2 || dy == -1 || dy == 3;
                        let block = match (dz == 0, frame) { (true, true) => 49, (true, false) => 90, _ if dy == -1 => 49, _ => 0 };
                        self.set_block((bx + dx, y + dy, bz + dz), block, 0);
                    }
                }
            }
            (bx, y, bz)
        });
        [at.0 as f64 + 0.5, at.1 as f64, at.2 as f64 + 0.5]
    }

    // Entities

    pub fn spawn_item(&mut self, pos: [f64; 3], motion: [f64; 3], stack: WireItem, pickup_delay: i32, ids: &mut EntityIds) -> i32 {
        let id = ids.next();
        self.entities.push(item_entity(id, pos, motion, ItemState { stack, age: 0, pickup_delay, on_ground: false }));
        id
    }

    /// Drop a stack at a random place inside a block.
    pub fn drop_in_block(&mut self, at: Pos, stack: WireItem, ids: &mut EntityIds) {
        let mut spot = || self.random.next_f32() as f64 * 0.7 + 0.15;
        let pos = [at.0 as f64 + spot(), at.1 as f64 + spot(), at.2 as f64 + spot()];
        let mut push = || self.random.next_f64() * 0.2 - 0.1;
        let motion = [push(), 0.2, push()];
        self.spawn_item(pos, motion, stack, 10, ids);
    }

    // Time

    /// One game tick. Players are not part of the world here.
    // SWARM-STUB: `World::tick` of the world owner joins in here: block ticks, liquids, mobs, spawning.
    pub fn tick(&mut self, ids: &mut EntityIds) {
        self.level.time += 1;
        if self.dimension == 0 {
            self.tick_weather();
        }
        self.tick_items();
        self.tick_furnaces();
        let _ = ids;
    }

    fn tick_weather(&mut self) {
        let level = &mut self.level;
        weather_timer(&mut self.random, &mut level.thunder_time, &mut level.thundering, 3600);
        if weather_timer(&mut self.random, &mut level.rain_time, &mut level.raining, 12000) {
            self.signals.push(Signal::Rain(self.level.raining));
        }
    }

    /// Clear the sky. The next tick draws the length of the dry spell.
    pub fn stop_weather(&mut self) {
        if self.level.raining {
            self.signals.push(Signal::Rain(false));
        }
        self.level.raining = false;
        self.level.thundering = false;
        (self.level.rain_time, self.level.thunder_time) = (0, 0);
    }

    fn tick_items(&mut self) {
        let mut entities = std::mem::take(&mut self.entities);
        for entity in &mut entities {
            let Some(item) = &mut entity.item else { continue };
            let [x, y, z] = entity.view.pos;
            if !self.is_loaded((x.floor() as i32) >> 4, (z.floor() as i32) >> 4) {
                continue;
            }
            item.pickup_delay = (item.pickup_delay - 1).max(0);
            let mut m = entity.view.motion;
            m[1] -= 0.04;
            // The item's position is the middle of its 0.25 box.
            let shape = Aabb::standing(x, y - 0.125, z, 0.25, 0.25);
            let step = move_box(shape, m, item.on_ground, false, 0.0, |area| self.collision_boxes(area));
            let feet = step.shape.feet();
            entity.view.pos = [feet[0], feet[1] + 0.125, feet[2]];
            item.on_ground = step.on_ground;
            for axis in 0..3 {
                if step.blocked[axis] {
                    m[axis] = 0.0;
                }
            }
            let mut friction = 0.98;
            if item.on_ground {
                let ground = self.block((feet[0].floor() as i32, feet[1].floor() as i32 - 1, feet[2].floor() as i32)).0;
                friction *= if ground == 79 { 0.98 } else { 0.6 };
            }
            m = [m[0] * friction, m[1] * 0.98, m[2] * friction];
            if item.on_ground {
                m[1] *= -0.5;
            }
            entity.view.motion = m;
            item.age += 1;
            entity.dead |= item.age >= ITEM_LIFETIME || feet[1] < -64.0;
        }
        entities.retain(|e| !e.dead);
        entities.append(&mut self.entities);
        self.entities = entities;
    }

    // SWARM-STUB: the furnace tile entity of the items owner replaces this.
    fn tick_furnaces(&mut self) {
        let mut lit = Vec::new();
        for (at, tile) in &mut self.tiles {
            let Tile::Furnace(f) = tile else { continue };
            let was_burning = f.burn > 0;
            f.burn = (f.burn - 1).max(0);
            let result = f.slots[0].and_then(|i| items::smelt(i.id)).filter(|r| match f.slots[2] {
                None => true,
                Some(o) => o.id == r.id && o.damage == r.damage && o.count < items::max_stack(&o),
            });
            if f.burn == 0 && result.is_some() {
                if let Some(fuel) = f.slots[1] {
                    f.burn = items::fuel_ticks(fuel.id);
                    f.burn_total = f.burn;
                    if f.burn > 0 {
                        items::split(&mut f.slots[1], 1);
                    }
                }
            }
            match result {
                Some(result) if f.burn > 0 => {
                    f.cook += 1;
                    if f.cook == 200 {
                        f.cook = 0;
                        items::split(&mut f.slots[0], 1);
                        f.slots[2] = Some(WireItem { count: f.slots[2].map_or(0, |o| o.count) + 1, ..result });
                    }
                }
                _ => f.cook = 0,
            }
            if was_burning != (f.burn > 0) {
                lit.push((*at, f.burn > 0));
            }
        }
        for (at, burning) in lit {
            let (id, meta) = self.block(at);
            if matches!(id, 61 | 62) {
                self.set_block(at, if burning { 62 } else { 61 }, meta);
            }
        }
    }

    /// Light lost to the time of day and the weather, 0 to 11.
    pub fn sky_darkness(&self) -> i32 {
        let day = (self.level.time.rem_euclid(24000) as f32 + 1.0) / 24000.0 - 0.25;
        let day = if day < 0.0 { day + 1.0 } else { day };
        let curve = 1.0 - (((day as f64 * std::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
        let angle = day + (curve - day) / 3.0;
        let mut light = ((angle * std::f32::consts::TAU).cos() * 2.0 + 0.5).clamp(0.0, 1.0);
        light *= 1.0 - self.level.raining as i32 as f32 * 5.0 / 16.0;
        light *= 1.0 - self.level.thundering as i32 as f32 * 5.0 / 16.0;
        ((1.0 - light) * 11.0) as i32
    }

    pub fn is_day(&self) -> bool {
        self.sky_darkness() < 4
    }
}

/// One tick of rain or thunder. An empty timer gets a new length, a running one flips the state at its end.
fn weather_timer(random: &mut JavaRandom, timer: &mut i32, active: &mut bool, shortest: i32) -> bool {
    if *timer <= 0 {
        *timer = if *active { random.next_i32_bound(12000) + shortest } else { random.next_i32_bound(168000) + 12000 };
        return false;
    }
    *timer -= 1;
    if *timer == 0 {
        *active = !*active;
    }
    *timer == 0
}

fn can_harvest(tool: u16, block: u8) -> bool {
    use crate::tools::can_harvest as tool_can;
    let needs_tool = tool_can(278, block) || tool_can(277, block) || block == 30;
    !needs_tool || (tool != 0 && tool_can(tool, block))
}

fn new_tile(block: u8) -> Option<Tile> {
    Some(match block {
        23 => Tile::Dispenser(vec![None; 9]),
        54 => Tile::Chest(vec![None; 27]),
        61 | 62 => Tile::Furnace(Furnace { slots: vec![None; 3], ..Default::default() }),
        63 | 68 => Tile::Sign(Default::default()),
        _ => return None,
    })
}

fn generate_chunk(dimension: i8, seed: i64, cx: i32, cz: i32) -> Chunk {
    if dimension == 0 {
        return crate::game::finished_chunk(seed, cx, cz);
    }
    // SWARM-STUB: `dimension::` generation of the dimensions owner replaces this hollow netherrack layer.
    let mut chunk = Chunk::new(cx, cz);
    for column in 0..256 {
        for y in 0..128 {
            chunk.blocks[column << 7 | y] = match y {
                0 | 127 => 7,
                1..=39 | 80..=126 => 87,
                _ => 0,
            };
        }
    }
    let _ = chunk.recalc_heightmap();
    chunk
}

/// Entity IDs, unique over all dimensions.
#[derive(Debug, Default)]
pub struct EntityIds(i32);

impl EntityIds {
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> i32 {
        self.0 += 1;
        self.0
    }
}

fn entity_chunk(e: &WorldEntity) -> (i32, i32) {
    chunk_of(e.view.pos[0].floor() as i32, e.view.pos[2].floor() as i32)
}

fn item_entity(id: i32, pos: [f64; 3], motion: [f64; 3], item: ItemState) -> WorldEntity {
    WorldEntity {
        view: EntityView {
            id,
            kind: EntityKind::Item(item.stack),
            pos,
            motion,
            yaw: 0.0,
            pitch: 0.0,
            metadata: Vec::new(),
            equipment: [None; 5],
            vehicle: None,
            knocked: false,
        },
        item: Some(item),
        dead: false,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Saves

fn unix_seconds() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn doubles(values: [f64; 3]) -> NbtTag {
    NbtTag::List { element_type: 6, items: values.iter().map(|v| NbtTag::Double(*v)).collect() }
}

fn read_doubles(tag: Option<&NbtTag>) -> Option<[f64; 3]> {
    let Some(NbtTag::List { items, .. }) = tag else { return None };
    let mut out = [0.0; 3];
    for (slot, item) in out.iter_mut().zip(items) {
        let NbtTag::Double(v) = item else { return None };
        *slot = *v;
    }
    (items.len() == 3).then_some(out)
}

/// Any whole number tag.
fn number(map: &Compound, key: &str) -> Option<i64> {
    match map.get(key)? {
        NbtTag::Byte(v) => Some(*v as i64),
        NbtTag::Short(v) => Some(*v as i64),
        NbtTag::Int(v) => Some(*v as i64),
        NbtTag::Long(v) => Some(*v),
        _ => None,
    }
}

fn write_stack(item: &WireItem) -> Compound {
    Compound::from([
        ("id".into(), NbtTag::Short(item.id)),
        ("Count".into(), NbtTag::Byte(item.count)),
        ("Damage".into(), NbtTag::Short(item.damage)),
    ])
}

fn read_stack(map: &Compound) -> Option<WireItem> {
    let item = WireItem::new(number(map, "id")? as i16, number(map, "Count")? as i8, number(map, "Damage")? as i16);
    items::exists(item.id as i32).then_some(item)
}

fn write_slots(slots: impl Iterator<Item = (usize, Option<WireItem>)>) -> NbtTag {
    let items = slots
        .filter_map(|(slot, item)| {
            let mut map = write_stack(&item?);
            map.insert("Slot".into(), NbtTag::Byte(slot as u8 as i8));
            Some(NbtTag::Compound(map))
        })
        .collect();
    NbtTag::List { element_type: 10, items }
}

fn read_slots(tag: Option<&NbtTag>) -> Vec<(usize, WireItem)> {
    let Some(NbtTag::List { items, .. }) = tag else { return Vec::new() };
    items
        .iter()
        .filter_map(|t| {
            let map = t.as_compound()?;
            Some((number(map, "Slot")? as u8 as usize, read_stack(map)?))
        })
        .collect()
}

fn read_item_entity(map: &Compound, ids: &mut EntityIds) -> Option<WorldEntity> {
    if map.get("id") != Some(&NbtTag::String("Item".into())) {
        return None;
    }
    let stack = read_stack(map.get("Item")?.as_compound()?)?;
    let state = ItemState { stack, age: number(map, "Age").unwrap_or(0) as i32, pickup_delay: 0, on_ground: false };
    let motion = read_doubles(map.get("Motion")).unwrap_or_default();
    Some(item_entity(ids.next(), read_doubles(map.get("Pos"))?, motion, state))
}

fn write_item_entity(entity: &WorldEntity) -> Option<NbtTag> {
    let item = entity.item.as_ref()?;
    Some(NbtTag::Compound(Compound::from([
        ("id".into(), NbtTag::String("Item".into())),
        ("Pos".into(), doubles(entity.view.pos)),
        ("Motion".into(), doubles(entity.view.motion)),
        ("Rotation".into(), NbtTag::List { element_type: 5, items: vec![NbtTag::Float(0.0), NbtTag::Float(0.0)] }),
        ("FallDistance".into(), NbtTag::Float(0.0)),
        ("Fire".into(), NbtTag::Short(-1)),
        ("Air".into(), NbtTag::Short(300)),
        ("OnGround".into(), NbtTag::Byte(item.on_ground as i8)),
        ("Health".into(), NbtTag::Short(5)),
        ("Age".into(), NbtTag::Short(item.age as i16)),
        ("Item".into(), NbtTag::Compound(write_stack(&item.stack))),
    ])))
}

fn read_tile(map: &Compound) -> Option<(Pos, Tile)> {
    let at = (number(map, "x")? as i32, number(map, "y")? as i32, number(map, "z")? as i32);
    let Some(NbtTag::String(id)) = map.get("id") else { return None };
    let mut tile = match id.as_str() {
        "Chest" => new_tile(54)?,
        "Trap" => new_tile(23)?,
        "Furnace" => new_tile(61)?,
        "Sign" => Tile::Sign(std::array::from_fn(|i| match map.get(&format!("Text{}", i + 1)) {
            Some(NbtTag::String(s)) => s.chars().take(15).collect(),
            _ => String::new(),
        })),
        _ => return None,
    };
    for (slot, item) in read_slots(map.get("Items")) {
        if let Some(cell) = tile.slots_mut().get_mut(slot) {
            *cell = Some(item);
        }
    }
    if let Tile::Furnace(f) = &mut tile {
        f.burn = number(map, "BurnTime").unwrap_or(0) as i16;
        f.cook = number(map, "CookTime").unwrap_or(0) as i16;
        f.burn_total = f.slots[1].map_or(0, |i| items::fuel_ticks(i.id));
    }
    Some((at, tile))
}

fn write_tile((x, y, z): Pos, tile: &Tile) -> NbtTag {
    let mut map = Compound::from([
        ("x".into(), NbtTag::Int(x)),
        ("y".into(), NbtTag::Int(y)),
        ("z".into(), NbtTag::Int(z)),
    ]);
    let id = match tile {
        Tile::Chest(_) => "Chest",
        Tile::Dispenser(_) => "Trap",
        Tile::Furnace(f) => {
            map.insert("BurnTime".into(), NbtTag::Short(f.burn));
            map.insert("CookTime".into(), NbtTag::Short(f.cook));
            "Furnace"
        }
        Tile::Sign(lines) => {
            for (i, line) in lines.iter().enumerate() {
                map.insert(format!("Text{}", i + 1), NbtTag::String(line.clone()));
            }
            "Sign"
        }
    };
    map.insert("id".into(), NbtTag::String(id.into()));
    if !matches!(tile, Tile::Sign(_)) {
        map.insert("Items".into(), write_slots(tile.slots().iter().copied().enumerate()));
    }
    NbtTag::Compound(map)
}

fn read_file(path: &Path) -> Option<Compound> {
    let named = nbt::read_gzip(&fs::read(path).ok()?).ok()?;
    match named.tag {
        NbtTag::Compound(map) => Some(map),
        _ => None,
    }
}

/// Write to a second file first, so that a crash never leaves half a file.
fn write_file(path: &Path, map: Compound) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("dat_new");
    fs::write(&temporary, nbt::write_gzip(&NamedTag::new("", NbtTag::Compound(map)))?)?;
    fs::rename(&temporary, path)?;
    Ok(())
}

fn level_data(dir: &Path) -> Compound {
    match read_file(&dir.join("level.dat")).and_then(|mut root| root.remove("Data")) {
        Some(NbtTag::Compound(data)) => data,
        _ => Compound::new(),
    }
}

/// Read `level.dat`, or make a new level from `seed`.
pub fn load_level(dir: &Path, seed: i64) -> LevelInfo {
    let data = level_data(dir);
    let int = |key: &str, default: i64| number(&data, key).unwrap_or(default);
    LevelInfo {
        seed: int("RandomSeed", seed),
        time: int("Time", 0),
        spawn: (int("SpawnX", 0) as i32, int("SpawnY", -1) as i32, int("SpawnZ", 0) as i32),
        raining: int("raining", 0) != 0,
        rain_time: int("rainTime", 0) as i32,
        thundering: int("thundering", 0) != 0,
        thunder_time: int("thunderTime", 0) as i32,
    }
}

pub fn save_level(dir: &Path, name: &str, level: &LevelInfo) -> Result<()> {
    let mut data = level_data(dir);
    data.extend([
        ("RandomSeed".into(), NbtTag::Long(level.seed)),
        ("Time".into(), NbtTag::Long(level.time)),
        ("SpawnX".into(), NbtTag::Int(level.spawn.0)),
        ("SpawnY".into(), NbtTag::Int(level.spawn.1)),
        ("SpawnZ".into(), NbtTag::Int(level.spawn.2)),
        ("raining".into(), NbtTag::Byte(level.raining as i8)),
        ("rainTime".into(), NbtTag::Int(level.rain_time)),
        ("thundering".into(), NbtTag::Byte(level.thundering as i8)),
        ("thunderTime".into(), NbtTag::Int(level.thunder_time)),
        ("LastPlayed".into(), NbtTag::Long(unix_seconds() as i64 * 1000)),
        ("LevelName".into(), NbtTag::String(name.into())),
        ("version".into(), NbtTag::Int(19132)),
    ]);
    if !data.contains_key("SizeOnDisk") {
        data.put("SizeOnDisk", 0i64);
    }
    write_file(&dir.join("level.dat"), Compound::from([("Data".into(), NbtTag::Compound(data))]))
}

/// What a player file keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerRecord {
    /// Feet position.
    pub pos: [f64; 3],
    pub motion: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub fall_distance: f32,
    pub health: i16,
    pub air: i16,
    pub fire: i16,
    pub dimension: i32,
    pub sleeping: bool,
    pub bed: Option<Pos>,
    /// 36 slots, the hotbar first, then boots, leggings, chestplate and helmet.
    pub inventory: Vec<Option<WireItem>>,
}

pub const INVENTORY_SIZE: usize = 40;

fn player_path(dir: &Path, name: &str) -> PathBuf {
    dir.join("players").join(format!("{name}.dat"))
}

pub fn load_player(dir: &Path, name: &str) -> Option<PlayerRecord> {
    let map = read_file(&player_path(dir, name))?;
    let rotation = |i: usize| match map.get("Rotation") {
        Some(NbtTag::List { items, .. }) => match items.get(i) {
            Some(NbtTag::Float(v)) => *v,
            _ => 0.0,
        },
        _ => 0.0,
    };
    let int = |key: &str, default: i64| number(&map, key).unwrap_or(default);
    let mut inventory = vec![None; INVENTORY_SIZE];
    for (slot, item) in read_slots(map.get("Inventory")) {
        let index = match slot { 0..=35 => slot, 100..=103 => slot - 64, _ => continue };
        inventory[index] = Some(item);
    }
    let bed = match (number(&map, "SpawnX"), number(&map, "SpawnY"), number(&map, "SpawnZ")) {
        (Some(x), Some(y), Some(z)) => Some((x as i32, y as i32, z as i32)),
        _ => None,
    };
    Some(PlayerRecord {
        pos: read_doubles(map.get("Pos"))?,
        motion: read_doubles(map.get("Motion")).unwrap_or_default(),
        yaw: rotation(0),
        pitch: rotation(1),
        on_ground: int("OnGround", 0) != 0,
        fall_distance: match map.get("FallDistance") { Some(NbtTag::Float(v)) => *v, _ => 0.0 },
        health: int("Health", 20) as i16,
        air: int("Air", 300) as i16,
        fire: int("Fire", -20) as i16,
        dimension: int("Dimension", 0) as i32,
        sleeping: int("Sleeping", 0) != 0,
        bed,
        inventory,
    })
}

pub fn save_player(dir: &Path, name: &str, p: &PlayerRecord) -> Result<()> {
    let path = player_path(dir, name);
    let mut map = read_file(&path).unwrap_or_default();
    let slot_number = |i: usize| if i < 36 { i } else { i + 64 };
    map.extend([
        ("Pos".into(), doubles(p.pos)),
        ("Motion".into(), doubles(p.motion)),
        ("Rotation".into(), NbtTag::List { element_type: 5, items: vec![NbtTag::Float(p.yaw), NbtTag::Float(p.pitch)] }),
        ("OnGround".into(), NbtTag::Byte(p.on_ground as i8)),
        ("FallDistance".into(), NbtTag::Float(p.fall_distance)),
        ("Health".into(), NbtTag::Short(p.health)),
        ("Air".into(), NbtTag::Short(p.air)),
        ("Fire".into(), NbtTag::Short(p.fire)),
        ("HurtTime".into(), NbtTag::Short(0)),
        ("DeathTime".into(), NbtTag::Short(0)),
        ("AttackTime".into(), NbtTag::Short(0)),
        ("Dimension".into(), NbtTag::Int(p.dimension)),
        ("Sleeping".into(), NbtTag::Byte(p.sleeping as i8)),
        ("SleepTimer".into(), NbtTag::Short(0)),
        ("Inventory".into(), write_slots(p.inventory.iter().copied().enumerate().map(|(i, s)| (slot_number(i), s)))),
    ]);
    for (key, value) in ["SpawnX", "SpawnY", "SpawnZ"].iter().zip(p.bed.map_or([None; 3], |b| [Some(b.0), Some(b.1), Some(b.2)])) {
        match value {
            Some(v) => map.insert(key.to_string(), NbtTag::Int(v)),
            None => map.remove(key),
        };
    }
    write_file(&path, map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("melon_net_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn world_survives_a_restart() {
        let dir = temporary("world");
        let mut ids = EntityIds::default();
        let level = load_level(&dir, 5);
        let mut w = ServerWorld::open(&dir, -1, level.clone()).unwrap();
        w.load_chunk(-1, 2, &mut ids);
        w.set_block((-3, 50, 40), 54, 0);
        w.tile_mut((-3, 50, 40)).unwrap().slots_mut()[4] = Some(WireItem::new(264, 3, 0));
        w.spawn_item([-4.0, 45.0, 41.0], [0.0; 3], WireItem::new(5, 2, 0), 0, &mut ids);
        w.save().unwrap();
        save_level(&dir, "world", &level).unwrap();
        assert_eq!(load_level(&dir, 99).seed, 5);
        let mut w = ServerWorld::open(&dir, -1, level).unwrap();
        w.load_chunk(-1, 2, &mut ids);
        assert_eq!(w.block((-3, 50, 40)), (54, 0));
        assert_eq!(w.tiles[&(-3, 50, 40)].slots()[4], Some(WireItem::new(264, 3, 0)));
        assert_eq!(w.entities.len(), 1);
        w.unload_chunk(-1, 2).unwrap();
        assert!(w.entities.is_empty() && w.tiles.is_empty());
        w.load_chunk(-1, 2, &mut ids);
        assert_eq!(w.entities.len(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn player_file_round_trip() {
        let dir = temporary("player");
        let mut inventory = vec![None; INVENTORY_SIZE];
        inventory[0] = Some(WireItem::new(276, 1, 40));
        inventory[39] = Some(WireItem::new(310, 1, 0));
        let record = PlayerRecord {
            pos: [1.5, 64.0, -7.25], motion: [0.0, -0.1, 0.0], yaw: 90.0, pitch: -3.0, on_ground: true,
            fall_distance: 0.5, health: 13, air: 200, fire: -20, dimension: -1, sleeping: false,
            bed: Some((4, 70, 5)), inventory,
        };
        save_player(&dir, "Alex", &record).unwrap();
        assert_eq!(load_player(&dir, "Alex"), Some(record));
        assert_eq!(load_player(&dir, "Steve"), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn items_fall_and_rest() {
        let dir = temporary("items");
        let mut ids = EntityIds::default();
        let mut w = ServerWorld::open(&dir, -1, load_level(&dir, 1)).unwrap();
        w.load_chunk(0, 0, &mut ids);
        w.spawn_item([8.0, 45.0, 8.0], [0.1, 0.2, 0.0], WireItem::new(4, 1, 0), 10, &mut ids);
        (0..100).for_each(|_| w.tick(&mut ids));
        let e = &w.entities[0];
        assert!((e.view.pos[1] - 40.125).abs() < 0.05, "{:?}", e.view.pos);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn day_and_night() {
        let dir = temporary("time");
        let mut w = ServerWorld::open(&dir, -1, load_level(&dir, 1)).unwrap();
        w.level.time = 6000;
        assert_eq!(w.sky_darkness(), 0);
        w.level.time = 18000;
        assert_eq!(w.sky_darkness(), 11);
        assert!(!w.is_day());
        fs::remove_dir_all(&dir).unwrap();
    }
}
