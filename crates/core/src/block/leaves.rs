//! Leaves rot when no log is within four steps. Logs and leaves that vanish wake the leaves around them.
use super::ids::*;
use super::Behavior;
use crate::world::World;
use crate::BlockPos;
use std::cell::Cell;

/// Metadata bit of leaves that must check for a log at their next tick.
const CHECK: u8 = 8;
/// How far leaves may be from a log, in steps from leaf to leaf.
const REACH: i32 = 4;

thread_local! {
    /// Was the last leaf that looked for a log within reach of one? Beta works this out in a table shared by
    /// all leaves and fills it only when the land around is loaded, so a leaf at the edge of the loaded
    /// land shares the fate of the leaf before it.
    static LAST_FED: Cell<bool> = const { Cell::new(true) };
}

/// Mark leaves within `r` as needing a check.
fn wake_leaves(w: &mut World, p: BlockPos, r: i32) {
    if !w.loaded_around(p, r + 1) { return; }
    for dx in -r..=r { for dy in -r..=r { for dz in -r..=r {
        let q = p.offset(dx, dy, dz);
        if w.id_at(q) == LEAVES { w.set_meta_raw(q.x, q.y, q.z, w.meta_at(q) | CHECK); }
    } } }
}

/// Is there a log within reach, going only through leaves?
fn has_log(w: &World, p: BlockPos) -> bool {
    const SIDE: usize = (2 * REACH + 1) as usize;
    let mut seen = [false; SIDE * SIDE * SIDE];
    let slot = |q: BlockPos| {
        let d = [q.x - p.x + REACH, q.y - p.y + REACH, q.z - p.z + REACH];
        d.iter().all(|v| (0..=2 * REACH).contains(v)).then(|| (d[0] as usize * SIDE + d[1] as usize) * SIDE + d[2] as usize)
    };
    let mut edge = vec![p];
    for _ in 0..REACH {
        let mut next = Vec::new();
        for q in edge.iter().flat_map(|from| (0..6).map(|face| from.side(face))) {
            let Some(i) = slot(q) else { continue };
            if std::mem::replace(&mut seen[i], true) { continue; }
            match w.id_at(q) {
                LOG => return true,
                LEAVES => next.push(q),
                _ => {}
            }
        }
        edge = next;
    }
    false
}

pub struct Log;
impl Behavior for Log {
    fn on_removed(&self, w: &mut World, p: BlockPos, _: u8) { wake_leaves(w, p, REACH) }
}

pub struct Leaves;
impl Behavior for Leaves {
    fn on_removed(&self, w: &mut World, p: BlockPos, _: u8) { wake_leaves(w, p, 1) }
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        if w.remote { return; }
        let meta = w.meta_at(p);
        if meta & CHECK == 0 { return; }
        if w.loaded_around(p, REACH + 1) { LAST_FED.set(has_log(w, p)); }
        if LAST_FED.get() {
            w.set_meta_raw(p.x, p.y, p.z, meta & !CHECK);
        } else {
            super::plants::uproot(w, p, id);
        }
    }
}
