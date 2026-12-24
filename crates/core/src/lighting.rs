//! Sky and block light, updated a little at a time.
//!
//! A change does not recompute light at once. It queues a box of cells to look at again. Working on
//! a box sets each cell to its own source (open sky or a glowing block) or the brightest neighbour
//! minus its opacity, whichever is more, and queues the neighbours of every cell that changed. That
//! handles getting darker as well as brighter, and crosses chunk borders without special cases.
//!
//! Newest boxes go first, boxes that nearly coincide are merged, and only so many are done per call.
//! These choices follow Beta: they decide what light looks like while an update is still spreading.

use crate::events::Event;
use crate::world::{cell, Chunk, World};
use std::collections::BTreeMap;

const fn padded(list: [u8; 97]) -> [u8; 256] {
    let mut out = [0; 256];
    let mut i = 0;
    while i < 97 { out[i] = list[i]; i += 1; }
    out
}

/// How much light each block takes away.
static OPACITY: [u8; 256] = padded([
    0, 255, 255, 255, 255, 255, 0, 255, 3, 3, 255, 255, 255, 255, 255, 255, 255, 255, 1, 255, 0,
    255, 255, 255, 255, 255, 0, 0, 0, 0, 1, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 0, 0, 0, 255, 255, 0, 255, 255, 255, 0, 255, 255, 255, 0, 0, 0, 0, 255, 0,
    0, 0, 0, 0, 255, 255, 0, 0, 0, 0, 3, 255, 0, 255, 0, 255, 0, 255, 255, 255, 255, 0, 255, 0, 0,
    0, 255, 0,
]);
/// How much light each block gives off.
static EMISSION: [u8; 256] = padded([
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 15, 15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 14, 15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    13, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 15, 11, 15, 0,
    0, 9, 15, 0,
]);

pub fn block_emission(id: u8) -> u8 { EMISSION[id as usize] }
pub fn opacity(id: u8) -> u8 { OPACITY[id as usize] }

/// Boxes handled by one `update_lighting` call.
const BOXES_PER_CALL: usize = 499;
/// How many of the newest boxes a new one may merge with.
const MERGE_WINDOW: usize = 5;
/// Boxes with more cells than this are dropped.
const MAX_CELLS: i32 = 32768;
/// When the queue gets longer than this it is thrown away.
const MAX_QUEUE: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightKind { Sky, Block }

/// Inclusive box of cells whose light must be looked at again.
#[derive(Debug, Clone, Copy)]
struct LightBox { kind: LightKind, lo: [i32; 3], hi: [i32; 3] }

impl LightBox {
    /// Does this box cover the other one, if need be after growing by a cell or two?
    fn absorb(&mut self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        let within = |margin: i32| (0..3).all(|a| lo[a] >= self.lo[a] - margin && hi[a] <= self.hi[a] + margin);
        if within(0) { return true; }
        if !within(1) { return false; }
        let (mut new_lo, mut new_hi) = (self.lo, self.hi);
        for a in 0..3 {
            new_lo[a] = new_lo[a].min(lo[a]);
            new_hi[a] = new_hi[a].max(hi[a]);
        }
        // Beta measures the size as the product of the corner distances, one short on each side.
        let size = |lo: [i32; 3], hi: [i32; 3]| (0..3).map(|a| hi[a] - lo[a]).product::<i32>();
        if size(new_lo, new_hi) - size(self.lo, self.hi) > 2 { return false; }
        (self.lo, self.hi) = (new_lo, new_hi);
        true
    }
}

/// Waiting light work, and which cells changed since the last redraw event.
#[derive(Default)]
pub struct LightQueue {
    boxes: Vec<LightBox>,
    /// Per 16-cube section: the box of cells whose light changed.
    touched: BTreeMap<(i32, i32, i32), ([i32; 3], [i32; 3])>,
    /// Boxes and cells worked on so far, for measuring.
    done: (u64, u64),
}

impl LightQueue {
    pub fn len(&self) -> usize { self.boxes.len() }
    pub fn is_empty(&self) -> bool { self.boxes.is_empty() }

    fn touch(&mut self, x: i32, y: i32, z: i32) {
        let at = [x, y, z];
        let (lo, hi) = self.touched.entry((x >> 4, y >> 4, z >> 4)).or_insert((at, at));
        for a in 0..3 { lo[a] = lo[a].min(at[a]); hi[a] = hi[a].max(at[a]); }
    }
}

impl World {
    pub fn light(&self, kind: LightKind, x: i32, y: i32, z: i32) -> u8 {
        match kind { LightKind::Sky => self.sky_light(x, y, z), LightKind::Block => self.block_light(x, y, z) }
    }

    /// Set stored light directly.
    pub fn set_light(&mut self, kind: LightKind, x: i32, y: i32, z: i32, value: u8) {
        if !(0..128).contains(&y) { return; }
        let Some(c) = self.chunks.get_mut(&(x >> 4, z >> 4)) else { return; };
        let i = cell((x & 15) as usize, y as usize, (z & 15) as usize);
        match kind { LightKind::Sky => c.sky_light.put(i, value), LightKind::Block => c.block_light.put(i, value) }
        c.modified = true;
        self.light.touch(x, y, z);
    }

    /// Queue a box of cells (corners inclusive) to have its light worked out again.
    pub fn queue_light(&mut self, kind: LightKind, lo: [i32; 3], hi: [i32; 3]) {
        if kind == LightKind::Sky && !self.has_sky() { return; }
        // Only the chunk under the middle of the box has to be there.
        if !self.has_chunk(((lo[0] + hi[0]) / 2) >> 4, ((lo[2] + hi[2]) / 2) >> 4) { return; }
        let boxes = &mut self.light.boxes;
        let recent = boxes.len().saturating_sub(MERGE_WINDOW);
        if boxes[recent..].iter_mut().rev().any(|b| b.kind == kind && b.absorb(lo, hi)) { return; }
        boxes.push(LightBox { kind, lo, hi });
        if boxes.len() > MAX_QUEUE { boxes.clear(); }
    }

    /// A neighbour now shines `value` onto this cell. Queue it if that is not what is stored.
    fn offer_light(&mut self, kind: LightKind, x: i32, y: i32, z: i32, value: u8) {
        if !(0..128).contains(&y) { return; }
        let Some(c) = self.chunks.get(&(x >> 4, z >> 4)) else { return; };
        let (stored, own) = cell_light(c, kind, x, y, z);
        if stored != value.max(own) { self.queue_light(kind, [x, y, z], [x, y, z]); }
    }

    /// Do a batch of queued light work. Returns true if there is more to do.
    pub fn update_lighting(&mut self) -> bool {
        for _ in 0..BOXES_PER_CALL {
            let Some(work) = self.light.boxes.pop() else { break; };
            self.relight_box(work);
        }
        for (_, (lo, hi)) in std::mem::take(&mut self.light.touched) {
            self.events.push(Event::AreaDirty { x0: lo[0], y0: lo[1], z0: lo[2], x1: hi[0], y1: hi[1], z1: hi[2] });
        }
        !self.light.is_empty()
    }

    /// Work until the queue is empty.
    pub fn finish_lighting(&mut self) { while self.update_lighting() {} }

    pub fn pending_light(&self) -> usize { self.light.len() }

    /// Boxes and cells worked on since the world was made.
    pub fn light_work(&self) -> (u64, u64) { self.light.done }

    fn relight_box(&mut self, LightBox { kind, lo, hi }: LightBox) {
        if (0..3).map(|a| hi[a] - lo[a] + 1).fold(1i32, |n, d| n.wrapping_mul(d)) > MAX_CELLS { return; }
        let (y0, y1) = (lo[1].max(0), hi[1].min(127));
        self.light.done.0 += 1;
        for x in lo[0]..=hi[0] {
            for z in lo[2]..=hi[2] {
                // Light needs the chunks one block around the column. Mostly that is only its own.
                let inside = |v: i32| (1..15).contains(&(v & 15));
                let ready = if inside(x) && inside(z) { self.has_chunk(x >> 4, z >> 4) } else { self.area_loaded(x - 1, 0, z - 1, x + 1, 1, z + 1) };
                if !ready { continue; }
                self.light.done.1 += (y1 - y0 + 1).max(0) as u64;
                self.relight_column(kind, x, z, y0, y1, [hi[0], y1, hi[2]]);
            }
        }
    }

    /// Set each cell of a column to the light it should have, from the bottom up.
    fn relight_column(&mut self, kind: LightKind, x: i32, z: i32, mut y0: i32, y1: i32, hi: [i32; 3]) {
        while let Some((y, value)) = self.first_wrong(kind, x, z, y0, y1) {
            self.set_light(kind, x, y, z, value);
            self.offer_around(kind, [x, y, z], hi, value.saturating_sub(1));
            y0 = y + 1;
        }
    }

    /// The lowest cell from `y0` to `y1` that does not have the light it should have, and that light.
    fn first_wrong(&self, kind: LightKind, x: i32, z: i32, y0: i32, y1: i32) -> Option<(i32, u8)> {
        let c = self.chunks.get(&(x >> 4, z >> 4))?;
        let (lx, lz) = ((x & 15) as usize, (z & 15) as usize);
        let blocks = &c.blocks[cell(lx, 0, lz)..][..128];
        let here = c.light(kind).column(lx, lz);
        // Everything from here up is open to the sky.
        let open = if kind == LightKind::Sky { c.height_map[lz << 4 | lx] as usize } else { 128 };
        let mut around = None;
        (y0..=y1).find_map(|y| {
            let at = y as usize;
            let id = blocks[at];
            let own = if at >= open { 15 } else if kind == LightKind::Block { block_emission(id) } else { 0 };
            let dim = opacity(id).max(1);
            // The neighbours only matter where they could add something. That leaves out most cells.
            let value = if dim >= 15 || own == 15 { own } else {
                let around = around.get_or_insert_with(|| {
                    [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)].map(|(nx, nz)| self.light_column(kind, nx, nz))
                });
                // Above the top and below the bottom Beta reads the edge cell itself.
                let along = half(here, at.saturating_sub(1)).max(half(here, (at + 1).min(127)));
                around.iter().fold(along, |best, side| best.max(half(side, at))).saturating_sub(dim).max(own)
            };
            (half(here, at) != value).then_some((y, value))
        })
    }

    /// Stored light of a whole column, two cells to a byte.
    fn light_column(&self, kind: LightKind, x: i32, z: i32) -> &[u8; 64] {
        if !self.in_columns(x, z) { return if kind == LightKind::Sky { &[0xFF; 64] } else { &[0; 64] }; }
        self.chunks.get(&(x >> 4, z >> 4)).map_or(&[0; 64], |c| c.light(kind).column((x & 15) as usize, (z & 15) as usize))
    }

    /// Queue the neighbours of a changed cell that do not have the light they should get from it.
    fn offer_around(&mut self, kind: LightKind, [x, y, z]: [i32; 3], hi: [i32; 3], pass: u8) {
        self.offer_light(kind, x - 1, y, z, pass);
        self.offer_light(kind, x, y - 1, z, pass);
        self.offer_light(kind, x, y, z - 1, pass);
        // Cells further along in this box get their turn anyway.
        if x + 1 >= hi[0] { self.offer_light(kind, x + 1, y, z, pass); }
        if y + 1 >= hi[1] { self.offer_light(kind, x, y + 1, z, pass); }
        if z + 1 >= hi[2] { self.offer_light(kind, x, y, z + 1, pass); }
    }

    // --- what block edits and new chunks queue ---

    /// A block changed at a cell of a loaded chunk: move the height of its column, which was `height`
    /// before the change, and queue light. Without a `height` it is left alone.
    pub(crate) fn relight_after_edit(&mut self, x: i32, y: i32, z: i32, id: u8, height: Option<i32>) {
        if let Some(h) = height {
            if opacity(id) != 0 {
                if y >= h { self.move_height(x, z, y + 1); }
            } else if y == h - 1 {
                self.move_height(x, z, y);
            }
        }
        self.queue_light(LightKind::Sky, [x, y, z], [x, y, z]);
        self.queue_light(LightKind::Block, [x, y, z], [x, y, z]);
        self.queue_height_steps(x, z);
    }

    /// Find a column's height again, looking down from `from` or the old height.
    fn move_height(&mut self, x: i32, z: i32, from: i32) {
        let Some(c) = self.chunks.get_mut(&(x >> 4, z >> 4)) else { return; };
        let (lx, lz) = ((x & 15) as usize, (z & 15) as usize);
        let old = c.height_map[lz << 4 | lx] as usize;
        let new = c.scan_height(lx, lz, old.max(from as usize));
        if new == old { return; }
        c.height_map[lz << 4 | lx] = new as u8;
        c.lowest_height = if (new as u8) < c.lowest_height { new as u8 } else { c.height_map.iter().copied().min().unwrap_or(0).min(127) };

        let base = cell(lx, 0, lz);
        for y in new.min(old)..new.max(old) { c.sky_light.put(base + y, if new < old { 15 } else { 0 }); }
        // A quick guess for the cells below the new top; the queued box puts it right.
        let (mut y, mut light) = (new, 15u8);
        while y > 0 && light > 0 {
            y -= 1;
            light = light.saturating_sub(opacity(c.blocks[base + y]).max(1));
            c.sky_light.put(base + y, light);
        }
        while y > 0 && opacity(c.blocks[base + y - 1]) == 0 { y -= 1; }
        c.modified = true;

        let (new, old, y) = (new as i32, old as i32, y as i32);
        self.events.push(Event::AreaDirty { x0: x, y0: new.min(old), z0: z, x1: x, y1: new.max(old), z1: z });
        if new > old { self.queue_light(LightKind::Sky, [x, old, z], [x, new, z]); }
        if y != new { self.queue_light(LightKind::Sky, [x - 1, y, z - 1], [x + 1, new, z + 1]); }
    }

    /// Queue the side walls between this column and its four neighbours of another height.
    pub(crate) fn queue_height_steps(&mut self, x: i32, z: i32) {
        let h = self.height(x, z);
        self.queue_steps_around(x, z, h);
    }

    /// Same for a column whose chunk is not in the world yet. A missing neighbour has height 0.
    pub fn queue_steps_around(&mut self, x: i32, z: i32, h: i32) {
        for (nx, nz) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
            let other = self.height(nx, nz);
            if other != h { self.queue_light(LightKind::Sky, [nx, other.min(h), nz], [nx, other.max(h), nz]); }
        }
    }
}

/// The value of cell `y` in a column with two cells to a byte.
#[inline(always)]
fn half(column: &[u8; 64], y: usize) -> u8 { column[y >> 1 & 63] >> ((y & 1) * 4) & 15 }

/// Stored light of a cell, and the light it makes itself (open sky or glow).
fn cell_light(c: &Chunk, kind: LightKind, x: i32, y: i32, z: i32) -> (u8, u8) {
    let (lx, lz) = ((x & 15) as usize, (z & 15) as usize);
    let i = cell(lx, y as usize, lz);
    match kind {
        LightKind::Sky => (c.sky_light.at(i), if y >= c.height_map[lz << 4 | lx] as i32 { 15 } else { 0 }),
        LightKind::Block => (c.block_light.at(i), block_emission(c.blocks[i])),
    }
}
