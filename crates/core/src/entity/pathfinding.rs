//! A* over whole blocks, for creatures that walk.
//!
//! The search expands the node with the least `cost so far + straight-line distance`. Ties are settled by the
//! shape of the binary heap, so the heap here mirrors the sift rules of Beta's own queue.

use super::Entity;
use crate::math_helper::floor_d as floor;
use crate::world::{CoordBuild, World};
use std::collections::HashMap;

/// The blocks a creature will visit, in order, and how far along it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub points: Vec<(i32, i32, i32)>,
    pub next: usize,
}

impl Path {
    pub fn is_done(&self) -> bool { self.next >= self.points.len() }
    pub fn end(&self) -> Option<(i32, i32, i32)> { self.points.last().copied() }

    /// Where to steer for: the middle of the body standing on the next block.
    pub fn next_position(&self, width: f32) -> (f64, f64, f64) {
        let (x, y, z) = self.points[self.next];
        let mid = (width + 1.0) as i32 as f64 * 0.5;
        (x as f64 + mid, y as f64, z as f64 + mid)
    }
}

/// Path to another entity's feet, at most `range` away.
pub fn to_entity(world: &World, walker: &Entity, target: &Entity, range: f32) -> Option<Path> {
    search(world, walker, (target.x, target.aabb.min_y, target.z), range)
}

/// Path to a block.
pub fn to_block(world: &World, walker: &Entity, x: i32, y: i32, z: i32, range: f32) -> Option<Path> {
    let mid = |v: i32| (v as f32 + 0.5) as f64;
    search(world, walker, (mid(x), mid(y), mid(z)), range)
}

const NOT_QUEUED: usize = usize::MAX;

struct Node {
    pos: (i32, i32, i32),
    cost: f32,
    to_goal: f32,
    rank: f32,
    from: Option<usize>,
    slot: usize,
    closed: bool,
}

fn distance(a: (i32, i32, i32), b: (i32, i32, i32)) -> f32 {
    let (dx, dy, dz) = ((b.0 - a.0) as f32, (b.1 - a.1) as f32, (b.2 - a.2) as f32);
    ((dx * dx + dy * dy + dz * dz) as f64).sqrt() as f32
}

/// Beta packs a position into 32 bits and lets distant blocks share a key.
fn key((x, y, z): (i32, i32, i32)) -> i32 {
    (y & 255) | (x & 32767) << 8 | (z & 32767) << 24 | if x < 0 { i32::MIN } else { 0 } | if z < 0 { 32768 } else { 0 }
}

#[derive(PartialEq, Clone, Copy)]
enum Room { Clear, Blocked, Water, Lava }

struct Search<'w> {
    world: &'w World,
    nodes: Vec<Node>,
    index: HashMap<i32, usize, CoordBuild>,
    heap: Vec<usize>,
    /// Blocks the body covers along x, y and z.
    size: (i32, i32, i32),
}

fn search(world: &World, walker: &Entity, goal: (f64, f64, f64), range: f32) -> Option<Path> {
    let ceil_size = |v: f32| floor((v + 1.0) as f64);
    let half = (walker.width / 2.0) as f64;
    let mut s = Search {
        world, nodes: Vec::new(), index: HashMap::default(), heap: Vec::new(),
        size: (ceil_size(walker.width), ceil_size(walker.height), ceil_size(walker.width)),
    };
    let start = s.node((floor(walker.aabb.min_x), floor(walker.aabb.min_y), floor(walker.aabb.min_z)));
    let goal = s.node((floor(goal.0 - half), floor(goal.1), floor(goal.2 - half)));
    s.run(start, goal, range)
}

impl Search<'_> {
    fn node(&mut self, pos: (i32, i32, i32)) -> usize {
        let nodes = &mut self.nodes;
        *self.index.entry(key(pos)).or_insert_with(|| {
            nodes.push(Node { pos, cost: 0.0, to_goal: 0.0, rank: 0.0, from: None, slot: NOT_QUEUED, closed: false });
            nodes.len() - 1
        })
    }

    fn gap(&self, a: usize, b: usize) -> f32 { distance(self.nodes[a].pos, self.nodes[b].pos) }

    fn run(&mut self, start: usize, goal: usize, range: f32) -> Option<Path> {
        let h = self.gap(start, goal);
        self.nodes[start].to_goal = h;
        self.nodes[start].rank = h;
        self.push(start);
        let mut nearest = start;
        while let Some(at) = self.pop() {
            if self.nodes[at].pos == self.nodes[goal].pos { return Some(self.trace(goal)); }
            if self.gap(at, goal) < self.gap(nearest, goal) { nearest = at; }
            self.nodes[at].closed = true;
            let (options, n) = self.neighbours(at, goal, range);
            for &next in &options[..n] {
                let cost = self.nodes[at].cost + self.gap(at, next);
                let queued = self.nodes[next].slot != NOT_QUEUED;
                if queued && cost >= self.nodes[next].cost { continue; }
                let to_goal = self.gap(next, goal);
                let node = &mut self.nodes[next];
                (node.from, node.cost, node.to_goal) = (Some(at), cost, to_goal);
                let rank = cost + to_goal;
                if queued {
                    let old = std::mem::replace(&mut node.rank, rank);
                    let slot = node.slot;
                    if rank < old { self.sift_up(slot) } else { self.sift_down(slot) }
                } else {
                    node.rank = rank;
                    self.push(next);
                }
            }
        }
        (nearest != start).then(|| self.trace(nearest))
    }

    fn trace(&self, end: usize) -> Path {
        let mut points = vec![self.nodes[end].pos];
        let mut at = end;
        while let Some(prev) = self.nodes[at].from {
            points.push(self.nodes[prev].pos);
            at = prev;
        }
        points.reverse();
        Path { points, next: 0 }
    }

    /// The open steps from `at`, looked at in the order +z, -x, +x, -z.
    fn neighbours(&mut self, at: usize, goal: usize, range: f32) -> ([usize; 4], usize) {
        let (x, y, z) = self.nodes[at].pos;
        let climb = (self.room(x, y + 1, z) == Room::Clear) as i32;
        let mut out = ([0; 4], 0);
        let around = [(x, z + 1), (x - 1, z), (x + 1, z), (x, z - 1)].map(|(nx, nz)| self.landing(nx, y, nz, climb));
        for n in around.into_iter().flatten() {
            if !self.nodes[n].closed && self.gap(n, goal) < range {
                out.0[out.1] = n;
                out.1 += 1;
            }
        }
        out
    }

    /// Where a step into this column ends up: level, one up, or down a drop of at most three blocks.
    fn landing(&mut self, x: i32, mut y: i32, z: i32, climb: i32) -> Option<usize> {
        if self.room(x, y, z) != Room::Clear {
            if climb == 0 || self.room(x, y + climb, z) != Room::Clear { return None; }
            y += climb;
        }
        let mut dropped = 0;
        let mut below = Room::Blocked;
        let mut node = self.node((x, y, z));
        while y > 0 {
            below = self.room(x, y - 1, z);
            if below != Room::Clear { break; }
            dropped += 1;
            if dropped >= 4 { return None; }
            y -= 1;
            if y > 0 { node = self.node((x, y, z)); }
        }
        (below != Room::Lava).then_some(node)
    }

    /// Does the whole body fit with its low corner here? The first obstacle met decides.
    fn room(&self, x: i32, y: i32, z: i32) -> Room {
        for bx in x..x + self.size.0 {
            for by in y..y + self.size.1 {
                for bz in z..z + self.size.2 {
                    match self.world.block_id(bx, by, bz) {
                        0 => {}
                        // Doors block only while shut.
                        64 | 71 => if self.world.block_meta(bx, by, bz) & 4 == 0 { return Room::Blocked; },
                        8 | 9 => return Room::Water,
                        10 | 11 => return Room::Lava,
                        id if crate::entity::blocks_movement(id) => return Room::Blocked,
                        _ => {}
                    }
                }
            }
        }
        Room::Clear
    }

    // --- the queue ---

    fn push(&mut self, n: usize) {
        self.nodes[n].slot = self.heap.len();
        self.heap.push(n);
        self.sift_up(self.heap.len() - 1);
    }

    fn pop(&mut self) -> Option<usize> {
        let top = *self.heap.first()?;
        let last = self.heap.pop()?;
        if !self.heap.is_empty() {
            self.heap[0] = last;
            self.sift_down(0);
        }
        self.nodes[top].slot = NOT_QUEUED;
        Some(top)
    }

    fn put(&mut self, slot: usize, n: usize) {
        self.heap[slot] = n;
        self.nodes[n].slot = slot;
    }

    fn sift_up(&mut self, mut slot: usize) {
        let n = self.heap[slot];
        while slot > 0 {
            let parent = (slot - 1) / 2;
            let p = self.heap[parent];
            if self.nodes[n].rank >= self.nodes[p].rank { break; }
            self.put(slot, p);
            slot = parent;
        }
        self.put(slot, n);
    }

    fn sift_down(&mut self, mut slot: usize) {
        let n = self.heap[slot];
        let rank = self.nodes[n].rank;
        loop {
            let left = 2 * slot + 1;
            if left >= self.heap.len() { break; }
            let child_rank = |i: usize| self.heap.get(i).map_or(f32::INFINITY, |&c| self.nodes[c].rank);
            // The right child wins ties.
            let child = if child_rank(left) < child_rank(left + 1) { left } else { left + 1 };
            if child_rank(child) >= rank { break; }
            let c = self.heap[child];
            self.put(slot, c);
            slot = child;
        }
        self.put(slot, n);
    }
}
