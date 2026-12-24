//! The hand-held map: its pixels, the players shown on it, and how it updates while carried.
//!
//! Files belong to `crate::save`, drawing to the client. Checked by `tools/test_map_parity.py`.

use super::stack::ItemStack;
use std::collections::HashMap;

/// Pixels per side.
pub const MAP_SIZE: i32 = 128;
const PIXELS: usize = (MAP_SIZE * MAP_SIZE) as usize;
const NEW_MAP_SCALE: u8 = 3;

/// RGB of each map colour. A pixel byte is `colour * 4 + shade`.
pub const MAP_COLORS: [u32; 14] = [
    0x000000, 0x7fb238, 0xf7e9a3, 0xa7a7a7, 0xff0000, 0xa0a0ff, 0xa7a7a7, 0x007c00, 0xffffff, 0xa4a8b8, 0xb76a2f, 0x707070, 0x4040ff, 0x685332,
];
const WATER_COLOR: u8 = 12;

/// Map colour of a block's material.
pub fn map_color(block: u8) -> u8 {
    match block {
        2 => 1,
        12 | 13 | 88 => 2,
        19 | 26 | 30 | 35 => 3,
        10 | 11 | 46 => 4,
        79 => 5,
        41 | 42 | 57 | 71 => 6,
        6 | 18 | 31 | 32 | 37..=40 | 59 | 81 | 83 | 86 | 91 => 7,
        78 | 80 => 8,
        82 => 9,
        3 | 60 => 10,
        1 | 4 | 7 | 14..=16 | 21..=24 | 29 | 33 | 34 | 36 | 43..=45 | 48 | 49 | 52 | 56 | 61 | 62 | 67 | 70 | 73 | 74 | 87 | 89 => 11,
        8 | 9 => WATER_COLOR,
        5 | 17 | 25 | 47 | 53 | 54 | 58 | 63 | 64 | 68 | 72 | 84 | 85 | 95 | 96 => 13,
        _ => 0,
    }
}

fn is_liquid(block: u8) -> bool { matches!(block, 8..=11) }

/// The land a map looks at.
pub trait MapTerrain {
    fn dimension(&self) -> i32;
    /// The dimension has a roof (Nether): maps show noise and see half as far.
    fn no_sky(&self) -> bool;
    /// First Y at the top of the column where light still passes unhindered.
    fn height(&self, x: i32, z: i32) -> i32;
    fn block(&self, x: i32, y: i32, z: i32) -> u8;
    /// Called before each pixel is looked at. Drawing a map makes land that nobody has been to.
    fn reach(&mut self, _x: i32, _z: i32) {}
}

/// A player marker. `x` and `z` are half pixels from the centre, `turn` is in sixteenths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapMarker { pub kind: i8, pub x: i8, pub z: i8, pub turn: i8 }

/// What a map needs to know about someone who carries it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapHolder {
    pub id: i32,
    pub x: f64, pub z: f64,
    pub yaw: f32,
    pub dimension: i32,
}

/// Rows of each column that one player has not been sent yet.
#[derive(Debug, Clone, PartialEq)]
struct Viewer {
    id: i32,
    /// First and last changed row, or -1.
    first: [i16; MAP_SIZE as usize],
    last: [i16; MAP_SIZE as usize],
    markers_in: i32,
    next_column: i32,
    sent_markers: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapData {
    pub center_x: i32,
    pub center_z: i32,
    pub dimension: i8,
    /// One pixel covers `1 << scale` blocks.
    pub scale: u8,
    pub pixels: Vec<u8>,
    /// Counts updates; each redraws every 16th column.
    pub updates: i32,
    pub markers: Vec<MapMarker>,
    /// Needs saving.
    pub changed: bool,
    viewers: Vec<Viewer>,
}

impl Default for MapData {
    fn default() -> Self {
        Self {
            center_x: 0, center_z: 0, dimension: 0, scale: 0, pixels: vec![0; PIXELS], updates: 0, markers: Vec::new(), changed: false, viewers: Vec::new(),
        }
    }
}

impl MapData {
    /// A fresh map. A crafted one is centred on its maker; a map without data on the world's spawn point.
    pub fn new(center_x: i32, center_z: i32, dimension: i32) -> Self {
        Self { center_x, center_z, dimension: dimension as i8, scale: NEW_MAP_SCALE, changed: true, ..Self::default() }
    }

    /// Name of the data file for a map item.
    pub fn file_name(stack: &ItemStack) -> String { format!("map_{}", stack.damage) }

    /// Note who carries the map and place the markers. Runs every tick for every copy in a player's inventory.
    /// `carrier` answers for a player who is alive and has an equal stack.
    pub fn update_markers(&mut self, holder: &MapHolder, carrier: impl Fn(i32) -> Option<MapHolder>) {
        if !self.viewers.iter().any(|v| v.id == holder.id) { self.viewers.push(Viewer::new(holder.id)); }
        self.markers.clear();
        let mut i = 0;
        while i < self.viewers.len() {
            match carrier(self.viewers[i].id) {
                Some(player) => self.markers.extend(self.marker(holder, &player)),
                // The game skips the player after a removed one until the next tick.
                None => { self.viewers.remove(i); }
            }
            i += 1;
        }
    }

    /// All markers turn with whoever triggered the update, not with their own player.
    fn marker(&self, holder: &MapHolder, player: &MapHolder) -> Option<MapMarker> {
        let blocks = (1 << self.scale) as f32;
        let x = (player.x - self.center_x as f64) as f32 / blocks;
        let z = (player.z - self.center_z as f64) as f32 / blocks;
        let edge = (MAP_SIZE / 2) as f32;
        if x < -edge || z < -edge || x > edge || z > edge || player.dimension != self.dimension as i32 { return None; }
        let round = |v: f64| (v + 0.5) as i32 as i8;
        let turn = if self.dimension < 0 {
            // Compass needles spin in the Nether.
            let n = self.updates / 10;
            ((n.wrapping_mul(n).wrapping_mul(34187121).wrapping_add(n.wrapping_mul(121)) >> 15) & 15) as i8
        } else {
            round((holder.yaw * 16.0 / 360.0) as f64)
        };
        Some(MapMarker { kind: 0, x: round((x * 2.0) as f64), z: round((z * 2.0) as f64), turn })
    }

    /// Draw every 16th column of the circle around the player. Runs each tick while the map is in hand.
    pub fn explore(&mut self, land: &mut dyn MapTerrain, x: f64, z: f64) {
        if land.dimension() != self.dimension as i32 { return; }
        let blocks = 1 << self.scale;
        let half = MAP_SIZE / 2;
        let column = (x - self.center_x as f64).floor() as i32 / blocks + half;
        let row = (z - self.center_z as f64).floor() as i32 / blocks + half;
        let radius = MAP_SIZE / blocks / if land.no_sky() { 2 } else { 1 };
        self.updates = self.updates.wrapping_add(1);
        for px in column - radius + 1..column + radius {
            if px & 15 == self.updates & 15 && (0..MAP_SIZE).contains(&px) { self.draw_column(land, px, column, row, radius); }
        }
    }

    fn draw_column(&mut self, land: &mut dyn MapTerrain, px: i32, column: i32, row: i32, radius: i32) {
        let blocks = 1 << self.scale;
        let world = |center: i32, pixel: i32| (center / blocks + pixel - MAP_SIZE / 2) * blocks;
        let (mut first, mut last) = (255, 0);
        // Shading compares each pixel with the one north of it, so the walk starts one row early.
        let mut north = 0.0;
        for pz in (row - radius - 1).max(-1)..(row + radius).min(MAP_SIZE) {
            let (x, z) = (world(self.center_x, px), world(self.center_z, pz));
            land.reach(x, z);
            let area = Area::survey(land, x, z, blocks);
            let checker = (px + pz) & 1;
            let pixel = area.pixel(north, blocks, checker);
            north = area.height;
            let distance = (px - column).pow(2) + (pz - row).pow(2);
            // The rim of the circle is drawn as a checkerboard.
            let rim = distance > (radius - 2) * (radius - 2);
            if pz < 0 || distance >= radius * radius || (rim && checker == 0) { continue; }
            let old = &mut self.pixels[(px + pz * MAP_SIZE) as usize];
            if *old != pixel {
                *old = pixel;
                first = first.min(pz);
                last = last.max(pz);
            }
        }
        if first <= last { self.mark_dirty(px as usize, first as i16, last as i16); }
    }

    fn mark_dirty(&mut self, column: usize, first: i16, last: i16) {
        self.changed = true;
        for v in &mut self.viewers {
            if v.first[column] < 0 || v.first[column] > first { v.first[column] = first; }
            if v.last[column] < 0 || v.last[column] < last { v.last[column] = last; }
        }
    }

    /// Per viewer, in the order they picked the map up: entity ID, first and last unsent row of every column (-1 none).
    pub fn unsent_rows(&self) -> impl Iterator<Item = (i32, &[i16; 128], &[i16; 128])> { self.viewers.iter().map(|v| (v.id, &v.first, &v.last)) }

    /// Apply a map packet from the server: one column of pixels (type 0) or all markers (type 1).
    pub fn apply_packet(&mut self, data: &[u8]) {
        match data {
            [0, column, start, rows @ ..] => {
                for (i, &pixel) in rows.iter().enumerate() {
                    if let Some(p) = self.pixels.get_mut((i + *start as usize) * MAP_SIZE as usize + *column as usize) { *p = pixel; }
                }
                self.changed = true;
            }
            [1, markers @ ..] => {
                self.markers = markers
                    .chunks_exact(3)
                    .map(|m| MapMarker { kind: m[0] as i8 % 16, x: m[1] as i8, z: m[2] as i8, turn: m[0] as i8 / 16 })
                    .collect();
            }
            _ => {}
        }
    }

    /// Next packet for a player who holds the map: the markers every fifth call if they moved, else a changed column.
    /// This is server code, which the client jar does not contain, so no harness checks it.
    pub fn next_packet(&mut self, player: i32) -> Option<Vec<u8>> {
        let markers: Vec<u8> = std::iter::once(1)
            .chain(self.markers.iter().flat_map(|m| [m.kind.wrapping_add(m.turn.wrapping_mul(16)) as u8, m.x as u8, m.z as u8]))
            .collect();
        let v = self.viewers.iter_mut().find(|v| v.id == player)?;
        v.markers_in -= 1;
        if v.markers_in < 0 {
            v.markers_in = 4;
            if v.sent_markers != markers {
                v.sent_markers = markers.clone();
                return Some(markers);
            }
        }
        for _ in 0..10 {
            let column = (v.next_column * 11 % MAP_SIZE) as usize;
            v.next_column += 1;
            let (first, last) = (v.first[column], v.last[column]);
            if first < 0 { continue; }
            (v.first[column], v.last[column]) = (-1, -1);
            let mut packet = vec![0, column as u8, first as u8];
            packet.extend((first..=last).map(|row| self.pixels[row as usize * MAP_SIZE as usize + column]));
            return Some(packet);
        }
        None
    }
}

impl Viewer {
    fn new(id: i32) -> Self {
        // A new viewer has seen nothing yet.
        Self { id, first: [0; 128], last: [127; 128], markers_in: 0, next_column: 0, sent_markers: Vec::new() }
    }
}

/// Every map of a world, by the number in its item's damage value.
#[derive(Debug, Clone, PartialEq)]
pub struct MapStore {
    pub maps: HashMap<i16, MapData>,
    /// Number of the newest map, -1 before the first. Saved in `idcounts.dat`.
    pub last_id: i16,
}

impl Default for MapStore {
    fn default() -> Self { Self { maps: HashMap::new(), last_id: -1 } }
}

impl MapStore {
    /// Register a new map and return its number. `x`/`z` is the maker's position.
    pub fn craft(&mut self, x: f64, z: f64, dimension: i32) -> i16 { self.insert(MapData::new(x.floor() as i32, z.floor() as i32, dimension)) }

    fn insert(&mut self, map: MapData) -> i16 {
        self.last_id = self.last_id.wrapping_add(1);
        self.maps.insert(self.last_id, map);
        self.last_id
    }

    /// Is the data of this map here? If not it may still be in the save.
    pub fn is_known(&self, id: i16) -> bool { self.maps.contains_key(&id) }

    /// The data behind a map item. An item without data gets a new number and a map around the world's spawn.
    pub fn of(&mut self, stack: &mut ItemStack, spawn: (i32, i32), dimension: i32) -> &mut MapData {
        if !self.maps.contains_key(&stack.damage) { stack.damage = self.insert(MapData::new(spawn.0, spawn.1, dimension)); }
        self.maps.entry(stack.damage).or_default()
    }

    /// Client: the map that a packet for map `id` goes to. Beta's client does not know the number, so it makes a map
    /// with its own next one, and does so again with every packet until its count reaches `id`.
    pub fn received(&mut self, id: i16) -> &mut MapData {
        let id = if self.maps.contains_key(&id) { id } else { self.insert(MapData::default()) };
        self.maps.entry(id).or_default()
    }

    /// Inventory tick of a map, on the server or in single player. The one in hand is also [`MapStore::explore`]d.
    pub fn tick(
        &mut self, stack: &mut ItemStack, holder: &MapHolder, spawn: (i32, i32), dimension: i32,
        carrier: impl Fn(i32, &ItemStack) -> Option<MapHolder>,
    ) {
        self.of(stack, spawn, dimension).update_markers(holder, |id| carrier(id, stack));
    }

    /// Draw the land around whoever holds map `id`.
    pub fn explore(&mut self, id: i16, land: &mut dyn MapTerrain, holder: &MapHolder) {
        if let Some(map) = self.maps.get_mut(&id) { map.explore(land, holder.x, holder.z); }
    }
}

/// What the ground under one pixel looks like.
struct Area { height: f64, block: u8, water_depth: i32 }

impl Area {
    fn survey(land: &dyn MapTerrain, x: i32, z: i32, blocks: i32) -> Self {
        if land.no_sky() {
            let n = x.wrapping_add(z.wrapping_mul(231871));
            let n = n.wrapping_mul(n).wrapping_mul(31287121).wrapping_add(n.wrapping_mul(11));
            return Self { height: 100.0, block: if (n >> 20) & 1 == 0 { 3 } else { 1 }, water_depth: 0 };
        }
        let mut seen = [0u16; 256];
        let (mut height, mut depth) = (0.0, 0);
        for dx in 0..blocks {
            for dz in 0..blocks {
                let (top, block, water) = Self::surface(land, x + dx, z + dz);
                height += top as f64 / (blocks * blocks) as f64;
                depth += water;
                seen[block as usize] += 1;
            }
        }
        // The most common block wins, the lowest ID on a tie.
        let most = *seen.iter().max().unwrap_or(&0);
        let block = seen.iter().position(|&n| n == most).unwrap_or(0) as u8;
        Self { height, block, water_depth: depth / (blocks * blocks) }
    }

    /// (height, block, liquid depth) of the highest block that shows on maps.
    fn surface(land: &dyn MapTerrain, x: i32, z: i32) -> (i32, u8, i32) {
        let mut top = land.height(x, z) + 1;
        if top <= 1 { return (top, 0, 0); }
        let mut block = land.block(x, top - 1, z);
        // Glass, torches and rails do not show.
        while top > 0 && (block == 0 || map_color(block) == 0) {
            top -= 1;
            block = land.block(x, top - 1, z);
        }
        let mut depth = 0;
        if is_liquid(block) {
            let mut y = top - 1;
            loop {
                let below = land.block(x, y, z);
                y -= 1;
                depth += 1;
                if y <= 0 || !is_liquid(below) { break; }
            }
        }
        (top, block, depth)
    }

    fn pixel(&self, north: f64, blocks: i32, checker: i32) -> u8 {
        let color = map_color(self.block);
        // Dark, middle or bright; the checker term dithers between them.
        let shade = if self.block > 0 && color == WATER_COLOR {
            let depth = self.water_depth as f64 * 0.1 + checker as f64 * 0.2;
            if depth < 0.5 { 2 } else if depth > 0.9 { 0 } else { 1 }
        } else {
            let slope = (self.height - north) * 4.0 / (blocks + 4) as f64 + (checker as f64 - 0.5) * 0.4;
            if slope > 0.6 { 2 } else if slope < -0.6 { 0 } else { 1 }
        };
        color * 4 + shade
    }
}
