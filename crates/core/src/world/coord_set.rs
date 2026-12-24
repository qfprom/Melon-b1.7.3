//! A set of chunk coordinates that iterates in the order the Java game does.
//!
//! Beta keeps the chunks to tick (and the chunks to spawn mobs in) in a `java.util.HashSet`, and
//! draws from the shared world random while walking it. The walk order therefore decides which
//! chunk gets which random number, so it has to match: buckets in ascending order, each bucket in
//! link order. Crowded buckets turn into red-black trees, and inserting into those moves the tree
//! root to the front of the link order, so the tree shape is modelled as well.

const NIL: u32 = u32::MAX;
/// A bucket becomes a tree when it grows past this many entries.
const TREE_ABOVE: usize = 8;
/// A tree split in two by a table resize becomes a plain list again at or below this size.
const LIST_AT_MOST: usize = 6;
/// Tables smaller than this grow instead of making a tree.
const MIN_TREE_TABLE: usize = 64;

struct Node {
    hash: i32,
    pos: (i32, i32),
    next: u32,
    prev: u32,
    parent: u32,
    child: [u32; 2],
    red: bool,
}

#[derive(Clone, Copy)]
struct Bucket { head: u32, tree: bool }

const EMPTY: Bucket = Bucket { head: NIL, tree: false };

/// Insertion-only set of chunk positions with Java's iteration order.
#[derive(Default)]
pub struct ChunkCoordSet {
    nodes: Vec<Node>,
    table: Vec<Bucket>,
}

/// Beta's packed chunk key: sign bits kept apart, 15 bits for each coordinate.
pub fn chunk_key(cx: i32, cz: i32) -> i32 {
    let sign_x = if cx < 0 { i32::MIN } else { 0 };
    let sign_z = if cz < 0 { 0x8000 } else { 0 };
    sign_x | (cx & 0x7FFF) << 16 | sign_z | cz & 0x7FFF
}

impl ChunkCoordSet {
    pub fn new() -> Self { Self::default() }

    pub fn len(&self) -> usize { self.nodes.len() }
    pub fn is_empty(&self) -> bool { self.nodes.is_empty() }

    /// Forget all entries. The table keeps its size, as in Java, which affects later order.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.table.fill(EMPTY);
    }

    pub fn iter(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.table.iter().flat_map(move |b| self.links(b.head)).map(move |n| self.nodes[n as usize].pos)
    }

    /// Add a position. Returns false if it was already there.
    pub fn insert(&mut self, cx: i32, cz: i32) -> bool {
        if self.table.is_empty() { self.table = vec![EMPTY; 16]; }
        let key = chunk_key(cx, cz);
        let hash = key ^ ((key as u32) >> 16) as i32;
        let slot = hash as usize & (self.table.len() - 1);
        let bucket = self.table[slot];
        if self.links(bucket.head).any(|n| self.nodes[n as usize].pos == (cx, cz)) { return false; }

        let new = self.nodes.len() as u32;
        self.nodes.push(Node { hash, pos: (cx, cz), next: NIL, prev: NIL, parent: NIL, child: [NIL; 2], red: false });
        if bucket.tree {
            // The link order puts a new tree node right behind its parent, then the root goes first.
            let root = self.root_of(bucket.head);
            let parent = self.attach(root, new);
            let after = self.nodes[parent as usize].next;
            self.link(parent, new);
            self.link(new, after);
            let root = self.rebalance(root, new);
            self.root_to_front(slot, root);
        } else if bucket.head == NIL {
            self.table[slot].head = new;
        } else {
            let last = self.links(bucket.head).last().unwrap();
            self.link(last, new);
            if self.links(bucket.head).count() > TREE_ABOVE {
                if self.table.len() < MIN_TREE_TABLE { self.grow(); } else { self.make_tree(slot); }
            }
        }
        if self.nodes.len() > self.table.len() / 4 * 3 { self.grow(); }
        true
    }

    fn links(&self, head: u32) -> impl Iterator<Item = u32> + '_ {
        let mut at = head;
        std::iter::from_fn(move || {
            if at == NIL { return None; }
            let here = at;
            at = self.nodes[here as usize].next;
            Some(here)
        })
    }

    fn link(&mut self, a: u32, b: u32) {
        if a != NIL { self.nodes[a as usize].next = b; }
        if b != NIL { self.nodes[b as usize].prev = a; }
    }

    /// Double the table. Every bucket splits in two, each half keeping its link order.
    fn grow(&mut self) {
        let old = std::mem::take(&mut self.table);
        let bit = old.len();
        self.table = vec![EMPTY; bit * 2];
        for (slot, bucket) in old.into_iter().enumerate() {
            let members: Vec<u32> = self.links(bucket.head).collect();
            let (low, high): (Vec<u32>, Vec<u32>) =
                members.iter().partition(|&&n| self.nodes[n as usize].hash as usize & bit == 0);
            let whole = low.is_empty() || high.is_empty();
            for (slot, half) in [(slot, low), (slot + bit, high)] {
                let Some(&head) = half.first() else { continue; };
                self.table[slot].head = head;
                let keep_tree = bucket.tree && half.len() > LIST_AT_MOST;
                if keep_tree && whole { self.table[slot].tree = true; continue; }
                let mut before = NIL;
                for &n in &half { self.link(before, n); before = n; }
                self.link(before, NIL);
                if keep_tree { self.make_tree(slot); }
            }
        }
    }

    // --- red-black tree over the hashes of one bucket ---

    fn make_tree(&mut self, slot: usize) {
        self.table[slot].tree = true;
        let members: Vec<u32> = self.links(self.table[slot].head).collect();
        let mut root = NIL;
        for n in members {
            let node = &mut self.nodes[n as usize];
            (node.parent, node.child, node.red) = (NIL, [NIL; 2], false);
            if root == NIL { root = n; continue; }
            self.attach(root, n);
            root = self.rebalance(root, n);
        }
        self.root_to_front(slot, root);
    }

    fn root_of(&self, mut n: u32) -> u32 {
        while self.nodes[n as usize].parent != NIL { n = self.nodes[n as usize].parent; }
        n
    }

    /// Hang `new` below the leaf where it belongs and return that leaf.
    fn attach(&mut self, root: u32, new: u32) -> u32 {
        let hash = self.nodes[new as usize].hash;
        let mut at = root;
        loop {
            let side = (self.nodes[at as usize].hash <= hash) as usize;
            let below = self.nodes[at as usize].child[side];
            if below == NIL {
                self.nodes[at as usize].child[side] = new;
                self.nodes[new as usize].parent = at;
                return at;
            }
            at = below;
        }
    }

    fn is_red(&self, n: u32) -> bool { n != NIL && self.nodes[n as usize].red }

    fn side_of(&self, n: u32) -> usize {
        let parent = self.nodes[n as usize].parent;
        (self.nodes[parent as usize].child[1] == n) as usize
    }

    /// Rotate `top` down to `side`; its other child takes its place.
    fn rotate(&mut self, top: u32, side: usize) {
        let up = self.nodes[top as usize].child[1 - side];
        let moved = self.nodes[up as usize].child[side];
        let above = self.nodes[top as usize].parent;
        if above != NIL { let s = self.side_of(top); self.nodes[above as usize].child[s] = up; }
        self.nodes[up as usize].parent = above;
        self.nodes[top as usize].child[1 - side] = moved;
        if moved != NIL { self.nodes[moved as usize].parent = top; }
        self.nodes[up as usize].child[side] = top;
        self.nodes[top as usize].parent = up;
    }

    /// Standard red-black repair after inserting `n`. Returns the root.
    fn rebalance(&mut self, root: u32, mut n: u32) -> u32 {
        self.nodes[n as usize].red = true;
        loop {
            let parent = self.nodes[n as usize].parent;
            if parent == NIL { self.nodes[n as usize].red = false; return n; }
            let grand = self.nodes[parent as usize].parent;
            if !self.is_red(parent) || grand == NIL { return self.root_of(root); }
            let side = self.side_of(parent);
            let uncle = self.nodes[grand as usize].child[1 - side];
            if self.is_red(uncle) {
                self.nodes[uncle as usize].red = false;
                self.nodes[parent as usize].red = false;
                self.nodes[grand as usize].red = true;
                n = grand;
                continue;
            }
            let mut top = parent;
            if self.side_of(n) != side { self.rotate(parent, side); top = n; }
            self.nodes[top as usize].red = false;
            self.nodes[grand as usize].red = true;
            self.rotate(grand, 1 - side);
            return self.root_of(top);
        }
    }

    fn root_to_front(&mut self, slot: usize, root: u32) {
        let first = self.table[slot].head;
        if first == root { return; }
        let (before, after) = (self.nodes[root as usize].prev, self.nodes[root as usize].next);
        self.link(before, after);
        self.nodes[root as usize].prev = NIL;
        self.link(root, first);
        self.table[slot].head = root;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_each_position_once() {
        let mut set = ChunkCoordSet::new();
        for pass in 0..2 {
            for x in -9..=9 { for z in -9..=9 { assert_eq!(set.insert(x, z), pass == 0); } }
        }
        let mut all: Vec<_> = set.iter().collect();
        assert_eq!(all.len(), 361);
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 361);
    }
}
