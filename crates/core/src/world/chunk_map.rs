//! The loaded chunks by position. Blocks are read through this all the time, so finding a chunk has to be
//! quick: a 64x64 table, addressed by the low bits of the position, answers for every chunk of an area up to
//! 64 chunks wide. Only chunks whose place was taken by one 64 chunks away need the hash map.

use super::{Chunk, CoordBuild};
use std::collections::{hash_map, HashMap};
use std::ops::Index;

type At = (i32, i32);

const SIDE: i32 = 64;
const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Place { at: At, index: u32 }

const VACANT: Place = Place { at: (0, 0), index: NONE };

#[inline]
fn slot((x, z): At) -> usize { ((x & SIDE - 1) * SIDE | z & SIDE - 1) as usize }

pub struct ChunkMap {
    list: Vec<Chunk>,
    /// Position of each chunk in `list`, by the key it was stored under.
    index: HashMap<At, u32, CoordBuild>,
    near: Box<[Place; (SIDE * SIDE) as usize]>,
    /// How many chunks are not in `near`.
    hidden: usize,
}

impl Default for ChunkMap {
    fn default() -> Self { Self { list: Vec::new(), index: HashMap::default(), near: Box::new([VACANT; (SIDE * SIDE) as usize]), hidden: 0 } }
}

impl ChunkMap {
    #[inline]
    fn find(&self, at: At) -> Option<usize> {
        let place = &self.near[slot(at)];
        if place.at == at && place.index != NONE { return Some(place.index as usize); }
        if self.hidden == 0 { return None; }
        self.index.get(&at).map(|&i| i as usize)
    }

    #[inline]
    pub fn get(&self, at: &At) -> Option<&Chunk> { self.find(*at).map(|i| &self.list[i]) }
    /// A chunk to do anything with. What was noted about its blocks is forgotten, as they may be changed.
    pub fn get_mut(&mut self, at: &At) -> Option<&mut Chunk> {
        let c = self.edit(at)?;
        c.tick_layers = None;
        Some(c)
    }
    /// The quick `get_mut`, for code that keeps [`Chunk::tick_layers`] right when it changes blocks.
    #[inline]
    pub(crate) fn edit(&mut self, at: &At) -> Option<&mut Chunk> { self.find(*at).map(|i| &mut self.list[i]) }
    #[inline]
    pub fn contains_key(&self, at: &At) -> bool { self.find(*at).is_some() }

    pub fn len(&self) -> usize { self.list.len() }
    pub fn is_empty(&self) -> bool { self.list.is_empty() }

    /// Store a chunk. The newest chunk always gets the quick table, since that is where the player is.
    pub fn insert(&mut self, at: At, chunk: Chunk) -> Option<Chunk> {
        if let Some(i) = self.find(at) { return Some(std::mem::replace(&mut self.list[i], chunk)); }
        let index = self.list.len() as u32;
        self.list.push(chunk);
        self.index.insert(at, index);
        let place = &mut self.near[slot(at)];
        if place.index != NONE { self.hidden += 1; }
        *place = Place { at, index };
        None
    }

    pub fn remove(&mut self, at: &At) -> Option<Chunk> {
        let gone = self.index.remove(at)?;
        self.leave_table(*at);
        let chunk = self.list.swap_remove(gone as usize);
        // The last chunk of the list has moved into the gap.
        let moved = self.list.len() as u32;
        if moved != gone {
            if let Some((&at, i)) = self.index.iter_mut().find(|(_, i)| **i == moved) {
                *i = gone;
                let place = &mut self.near[slot(at)];
                if place.at == at && place.index != NONE { place.index = gone; }
            }
        }
        Some(chunk)
    }

    fn leave_table(&mut self, at: At) {
        let place = &mut self.near[slot(at)];
        if place.at == at && place.index != NONE { *place = VACANT; } else { self.hidden -= 1; }
    }

    pub fn keys(&self) -> impl Iterator<Item = &At> { self.index.keys() }
    pub fn values(&self) -> impl Iterator<Item = &Chunk> { self.list.iter() }
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Chunk> { self.list.iter_mut().map(|c| { c.tick_layers = None; c }) }
    pub fn iter(&self) -> Iter<'_> { Iter { index: self.index.iter(), list: &self.list } }

    pub fn clear(&mut self) { *self = Self::default(); }

    /// Take everything out.
    pub fn drain(&mut self) -> impl Iterator<Item = (At, Chunk)> {
        let Self { list, mut index, .. } = std::mem::take(self);
        let mut at = vec![(0, 0); list.len()];
        for (k, i) in index.drain() { at[i as usize] = k; }
        at.into_iter().zip(list)
    }
}

/// All chunks with their positions, in no particular order.
pub struct Iter<'a> { index: hash_map::Iter<'a, At, u32>, list: &'a [Chunk] }

impl<'a> Iterator for Iter<'a> {
    type Item = (&'a At, &'a Chunk);
    fn next(&mut self) -> Option<Self::Item> { self.index.next().map(|(at, &i)| (at, &self.list[i as usize])) }
    fn size_hint(&self) -> (usize, Option<usize>) { self.index.size_hint() }
}

impl<'a> IntoIterator for &'a ChunkMap {
    type Item = (&'a At, &'a Chunk);
    type IntoIter = Iter<'a>;
    fn into_iter(self) -> Iter<'a> { self.iter() }
}

impl Index<&At> for ChunkMap {
    type Output = Chunk;
    #[inline]
    fn index(&self, at: &At) -> &Chunk { self.get(at).expect("the chunk is loaded") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::java_random::JavaRandom;

    #[test]
    fn behaves_like_a_hash_map() {
        let mut rand = JavaRandom::new(3);
        let (mut ours, mut model) = (ChunkMap::default(), HashMap::new());
        for n in 0..4000 {
            // Few enough positions that chunks 64 apart fight for the same place all the time.
            let mut c = || (rand.next_i32_bound(4) - 2) * 64 + rand.next_i32_bound(3);
            let at = (c(), c());
            if rand.next_i32_bound(5) < 3 {
                let mut chunk = Chunk::from_blocks(at.0, at.1, vec![0; super::super::CHUNK_BLOCK_COUNT]);
                chunk.last_save = n;
                assert_eq!(ours.insert(at, chunk).map(|c| c.last_save), model.insert(at, n));
            } else {
                assert_eq!(ours.remove(&at).map(|c| c.last_save), model.remove(&at));
            }
            let at = (rand.next_i32_bound(4) * 64 - 128, rand.next_i32_bound(3));
            assert_eq!(ours.get(&at).map(|c| c.last_save), model.get(&at).copied());
            assert_eq!(ours.len(), model.len());
        }
        let mut left: Vec<_> = ours.iter().map(|(k, c)| (*k, c.last_save)).collect();
        left.sort_unstable();
        let mut wanted: Vec<_> = model.into_iter().collect();
        wanted.sort_unstable();
        assert_eq!(left, wanted);
        assert_eq!(ours.drain().map(|(k, c)| (k, c.last_save)).collect::<HashMap<_, _>>().len(), wanted.len());
        assert!(ours.is_empty() && !ours.contains_key(&(0, 0)));
    }
}
