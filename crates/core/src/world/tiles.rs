//! The world's tile entities: where they are, and the order they tick in.
//!
//! Beta keeps two views that can disagree for a while. The *map* answers "what is at this cell". The
//! *list* is what ticks, in the order things were added; blocks pistons move are in it like all others.
//! While the list is being ticked:
//! - something new waits outside both views until the pass is over;
//! - something removed is only marked. It leaves the list at its next turn, and then takes along
//!   whatever the map holds at its cell, even if that is something newer.
//!
//! Pistons that trigger each other depend on all of this.

use super::CoordBuild;
use crate::tile_entity::{Piston, TileEntity};
use std::collections::{HashMap, HashSet};

type Pos = (i32, i32, i32);

#[derive(Debug, Clone)]
struct Record {
    pos: Pos,
    /// `None` while it is lifted out for its turn.
    tile: Option<TileEntity>,
    done: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TileEntities {
    records: HashMap<u32, Record, CoordBuild>,
    at: HashMap<Pos, u32, CoordBuild>,
    order: Vec<u32>,
    late: Vec<u32>,
    ticking: bool,
    next: u32,
}

impl TileEntities {
    // --- the map ---

    fn key(&self, p: &Pos) -> Option<u32> {
        self.at.get(p).copied().filter(|k| self.records.get(k).is_some_and(|r| !r.done))
    }

    pub fn get(&self, p: &Pos) -> Option<&TileEntity> { self.records.get(&self.key(p)?)?.tile.as_ref() }
    pub fn get_mut(&mut self, p: &Pos) -> Option<&mut TileEntity> { self.records.get_mut(&self.key(p)?)?.tile.as_mut() }
    pub fn contains_key(&self, p: &Pos) -> bool { self.key(p).is_some() }
    pub fn len(&self) -> usize { self.iter().count() }
    pub fn is_empty(&self) -> bool { self.iter().next().is_none() }

    /// Everything still in use, in ticking order.
    pub fn iter(&self) -> impl Iterator<Item = (Pos, &TileEntity)> {
        self.order.iter().chain(&self.late).filter_map(|k| self.records.get(k)).filter(|r| !r.done)
            .filter_map(|r| Some((r.pos, r.tile.as_ref()?)))
    }

    /// What a piston moves through this cell.
    pub fn moving(&self, p: &Pos) -> Option<&Piston> {
        match self.get(p) { Some(TileEntity::Piston(m)) => Some(m), _ => None }
    }

    /// Everything pistons are moving, for drawing.
    pub fn all_moving(&self) -> impl Iterator<Item = (Pos, &Piston)> {
        self.iter().filter_map(|(p, t)| match t { TileEntity::Piston(m) => Some((p, m)), _ => None })
    }

    /// Store a tile entity. One that is already here is replaced and keeps its place in the order.
    pub fn insert(&mut self, p: Pos, tile: TileEntity) -> Option<TileEntity> {
        if let Some(r) = self.key(&p).and_then(|k| self.records.get_mut(&k)) { return r.tile.replace(tile); }
        self.add(p, tile, true);
        None
    }

    /// Add a tile entity on top of what the cell has: the older one leaves the map but still ticks.
    /// Without `here` the new one stays out of the map, as its cell holds no block that wants one.
    pub fn add(&mut self, p: Pos, tile: TileEntity, here: bool) {
        let k = self.next;
        self.next = self.next.wrapping_add(1);
        self.records.insert(k, Record { pos: p, tile: Some(tile), done: false });
        if self.ticking { return self.late.push(k); }
        self.order.push(k);
        if here { self.at.insert(p, k); }
    }

    pub fn remove(&mut self, p: &Pos) -> Option<TileEntity> {
        let found = self.key(p);
        let tile = found.and_then(|k| self.records.get_mut(&k)?.tile.take());
        if let Some(k) = found {
            self.finish(k);
            if self.ticking { return tile; }
            self.order.retain(|o| *o != k);
        }
        if let Some(k) = self.at.remove(p) { self.finish(k); }
        self.collect();
        tile
    }

    pub fn clear(&mut self) { *self = Self { next: self.next, ..Self::default() }; }

    // --- chunks ---

    /// Tile entities of a chunk, in the order Beta's chunk lists them.
    pub fn in_chunk(&self, cx: i32, cz: i32) -> Vec<(Pos, &TileEntity)> {
        let mut keys: Vec<u32> = self.at.iter().filter(|(p, _)| p.0 >> 4 == cx && p.2 >> 4 == cz).map(|(_, k)| *k).collect();
        keys.sort_unstable();
        let mut out: Vec<_> = keys.iter().filter_map(|k| self.records.get(k)).filter(|r| !r.done)
            .filter_map(|r| Some((r.pos, r.tile.as_ref()?))).collect();
        java_map_order(&mut out);
        out
    }

    /// Take out everything in a chunk that is being unloaded.
    pub fn take_chunk(&mut self, cx: i32, cz: i32) -> Vec<(Pos, TileEntity)> {
        let out = self.in_chunk(cx, cz).into_iter().map(|(p, t)| (p, t.clone())).collect();
        let inside = |p: &Pos| p.0 >> 4 == cx && p.2 >> 4 == cz;
        self.at.retain(|p, _| !inside(p));
        self.records.retain(|_, r| !inside(&r.pos));
        let Self { order, late, records, .. } = self;
        order.retain(|k| records.contains_key(k));
        late.retain(|k| records.contains_key(k));
        out
    }

    // --- ticking, driven by `World::tick_tile_entities` ---

    pub(super) fn start_pass(&mut self) -> bool {
        self.ticking = !self.order.is_empty();
        self.ticking
    }
    /// The record whose turn is number `turn`: its key, cell, and whether it is a block on the move.
    pub(super) fn turn(&self, turn: usize) -> Option<(u32, Pos, bool)> {
        let k = *self.order.get(turn)?;
        let r = self.records.get(&k)?;
        Some((k, r.pos, matches!(r.tile, Some(TileEntity::Piston(_)))))
    }
    /// A turn is over. Something that is done leaves, and clears its cell in the map. Returns true if it left.
    pub(super) fn end_turn(&mut self, turn: usize) -> bool {
        let k = self.order[turn];
        if !self.is_done(k) { return false; }
        self.order.remove(turn);
        if let Some(p) = self.records.get(&k).map(|r| r.pos) {
            if let Some(there) = self.at.remove(&p) { self.finish(there); }
        }
        true
    }
    /// The pass is over. Returns the newcomers that now join the list; [`Self::place`] puts them in the map.
    pub(super) fn end_pass(&mut self) -> Vec<(u32, Pos)> {
        self.ticking = false;
        let new: Vec<_> = std::mem::take(&mut self.late).into_iter()
            .filter_map(|k| self.records.get(&k).filter(|r| !r.done).map(|r| (k, r.pos))).collect();
        self.order.extend(new.iter().map(|n| n.0));
        new
    }
    pub(super) fn place(&mut self, k: u32, p: Pos) { self.at.insert(p, k); }

    pub(super) fn lift(&mut self, k: u32) -> Option<TileEntity> { self.records.get_mut(&k)?.tile.take() }
    /// Put a lifted tile entity back. If its block was swapped meanwhile, this undoes the removal and drops
    /// the fresh one the new block made.
    pub(super) fn put_back(&mut self, k: u32, tile: TileEntity) {
        let Some(r) = self.records.get_mut(&k) else { return };
        let (p, was_removed) = (r.pos, std::mem::replace(&mut r.done, false));
        r.tile = Some(tile);
        if was_removed {
            let Self { late, records, .. } = self;
            late.retain(|l| records.get(l).is_some_and(|r| r.pos != p) || { records.remove(l); false });
        }
        self.at.insert(p, k);
    }

    // --- records, for pistons, which hold on to one while the world changes ---

    pub(crate) fn key_at(&self, p: &Pos) -> Option<u32> { self.key(p) }
    pub(crate) fn is_done(&self, k: u32) -> bool { self.records.get(&k).is_none_or(|r| r.done) }
    pub(crate) fn piston(&self, k: u32) -> Option<(Pos, &Piston)> {
        match self.records.get(&k) { Some(Record { pos, tile: Some(TileEntity::Piston(m)), .. }) => Some((*pos, m)), _ => None }
    }
    pub(crate) fn piston_mut(&mut self, k: u32) -> Option<(Pos, &mut Piston)> {
        match self.records.get_mut(&k) { Some(Record { pos, tile: Some(TileEntity::Piston(m)), .. }) => Some((*pos, m)), _ => None }
    }
    pub(crate) fn finish(&mut self, k: u32) { if let Some(r) = self.records.get_mut(&k) { r.done = true; } }

    /// Drop records nothing refers to any more.
    pub(crate) fn collect(&mut self) {
        if self.records.len() <= self.order.len() + self.late.len() { return; }
        let used: HashSet<u32> = self.order.iter().chain(&self.late).chain(self.at.values()).copied().collect();
        self.records.retain(|k, _| used.contains(k));
    }
}

/// Sort cells the way a Java 8 or later `HashMap` with Beta's cell hash lists them. `cells` come in insertion order.
/// Beta adds the tile entities of a loaded chunk to the ticking list in this order.
pub(super) fn java_map_order<T>(cells: &mut [(Pos, T)]) {
    let mut buckets = 16u32;
    while cells.len() as u32 > buckets / 4 * 3 { buckets *= 2; }
    cells.sort_by_key(|((x, y, z), _)| {
        // Beta's chunks know their cells by the place inside the chunk.
        let h = (x & 15).wrapping_mul(8_976_890).wrapping_add(y.wrapping_mul(981_131)).wrapping_add(z & 15) as u32;
        (h ^ h >> 16) & (buckets - 1)
    });
}
