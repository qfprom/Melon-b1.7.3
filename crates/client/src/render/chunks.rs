//! The grid of 16x16x16 sections around the viewer: which exist, when they are rebuilt, and drawing them.
//!
//! Sections close to the viewer are rebuilt at once so that digging never lags; the rest go to worker threads.

use super::batch::{PackedVertex, State};
use super::block_info as info;
use super::block_info::Neighbours;
use super::block_mesh::{Mesher, Options};
use super::camera::Frustum;
use super::canvas::Canvas;
use super::mat::{Mat, IDENTITY};
use super::snapshot::{ColumnColor, Snapshot};
use super::source::{WorldSource, HEIGHT};
use super::tint::ColorMaps;
use super::util::floor;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub const SIZE: i32 = 16;
const LAYERS: i32 = HEIGHT / SIZE;
/// Beta rebuilds sections whose centre is within this squared distance in the same frame.
const NEAR: f64 = 256.0;

/// Corner of a section in blocks.
type Corner = [i32; 3];

struct Job {
    corner: Corner,
    version: u64,
    blocks: Snapshot,
    options: Options,
}

struct Built {
    corner: Corner,
    version: u64,
    /// Solid and translucent quads.
    quads: [Vec<PackedVertex>; 2],
}

/// Fast graphics draw the translucent pass flat shaded: each triangle takes the colour of its last corner.
/// Both triangles of a quad become a quad of their own, folded flat.
fn flat_shaded(quads: &[PackedVertex]) -> Vec<PackedVertex> {
    let mut out = Vec::with_capacity(quads.len());
    for q in quads.chunks_exact(4) {
        if q[2].color == q[3].color {
            out.extend(q.iter().map(|v| PackedVertex { color: q[3].color, ..*v }));
        } else {
            for corners in [[0, 1, 2, 2], [0, 2, 3, 3]] {
                out.extend(corners.map(|i| PackedVertex { color: q[corners[3]].color, ..q[i] }));
            }
        }
    }
    out
}

fn build(job: &Job) -> Built {
    let [x0, y0, z0] = job.corner;
    let mut solid = Mesher::new(&job.blocks, job.options, job.corner);
    let mut clear = Mesher::new(&job.blocks, job.options, job.corner);
    for y in y0..y0 + SIZE {
        for z in z0..z0 + SIZE {
            for x in x0..x0 + SIZE {
                match job.blocks.id(x, y, z) {
                    0 => {}
                    id if info::translucent(id) => drop(clear.block(x, y, z)),
                    _ => drop(solid.block(x, y, z)),
                }
            }
        }
    }
    let mut quads = [solid.out, clear.out];
    if job.options.smooth && !job.options.fancy {
        quads[1] = flat_shaded(&quads[1]);
    }
    Built { corner: job.corner, version: job.version, quads }
}

struct Workers {
    /// Dropping the sender ends the threads.
    jobs: Sender<Job>,
    done: Receiver<Built>,
    running: usize,
    limit: usize,
}

impl Workers {
    fn start() -> Self {
        let count = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2).clamp(1, 8));
        let (jobs, queue) = channel::<Job>();
        let (finished, done) = channel();
        let queue = Arc::new(Mutex::new(queue));
        for i in 0..count {
            let (queue, finished) = (queue.clone(), finished.clone());
            let work = move || loop {
                let job = match queue.lock() {
                    Ok(q) => q.recv(),
                    Err(_) => return,
                };
                let Ok(job) = job else { return };
                if finished.send(build(&job)).is_err() {
                    return;
                }
            };
            std::thread::Builder::new().name(format!("mesher {i}")).spawn(work).expect("start mesher thread");
        }
        Self { jobs, done, running: 0, limit: count * 4 }
    }
}

struct Section<M> {
    /// Counts changes; a mesh is current when its version equals this.
    version: u64,
    /// Version last handed to a mesher.
    asked: u64,
    drawn: u64,
    /// Contains skylight, so it changes with the time of day.
    skylit: bool,
    /// In view when last looked at, see `Chunks::look`.
    seen: bool,
    /// Known to hold nothing to draw.
    empty: bool,
    meshes: [Option<M>; 2],
}

impl<M> Section<M> {
    fn new(seen: bool) -> Self {
        Self { version: 1, asked: 0, drawn: 0, skylit: false, seen, empty: false, meshes: [None, None] }
    }
}

pub struct Chunks<C: Canvas> {
    sections: HashMap<Corner, Section<C::Mesh>>,
    /// Nearest first. Sections equally far keep the order they had before.
    order: Vec<Corner>,
    /// Where the viewer was when the grid was last moved.
    center: Option<[f64; 3]>,
    /// Views looked at so far, two per frame with the anaglyph option.
    looks: usize,
    /// Render distance, fancy and smooth of the current meshes.
    settings: Option<(u8, bool, bool)>,
    sky_dimming: u8,
    colors: HashMap<(i32, i32), Box<[ColumnColor; 256]>>,
    workers: Workers,
    updates: u32,
    counts: Cell<Counts>,
}

/// Sections in the grid, for the debug screen.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub all: usize,
    pub empty: usize,
    /// Outside the view.
    pub hidden: usize,
    pub drawn: usize,
}

impl<C: Canvas> Default for Chunks<C> {
    fn default() -> Self {
        Self {
            sections: HashMap::new(),
            order: Vec::new(),
            center: None,
            looks: 0,
            settings: None,
            sky_dimming: 0,
            colors: HashMap::new(),
            workers: Workers::start(),
            updates: 0,
            counts: Cell::default(),
        }
    }
}

fn distance2(corner: Corner, p: [f64; 3]) -> f64 {
    (0..3).map(|i| (p[i] - f64::from(corner[i] + SIZE / 2)).powi(2)).sum()
}

/// Stable sort in which differences below 1/1024 count as none. That is no proper order, which `sort_by` may
/// answer with a panic.
fn by_distance(mut list: Vec<(f64, Corner)>) -> Vec<(f64, Corner)> {
    if list.len() < 2 {
        return list;
    }
    let right = by_distance(list.split_off(list.len() / 2));
    let mut out = Vec::with_capacity(list.len() + right.len());
    let (mut left, mut right) = (by_distance(list).into_iter().peekable(), right.into_iter().peekable());
    while let (Some(l), Some(r)) = (left.peek(), right.peek()) {
        out.extend(if ((l.0 - r.0) * 1024.0) as i32 <= 0 { left.next() } else { right.next() });
    }
    out.extend(left);
    out.extend(right);
    out
}

/// Sections per side of the grid.
fn grid_width(render_distance: u8) -> i32 {
    (64 << (3 - i32::from(render_distance))).min(400) / SIZE + 1
}

impl<C: Canvas> Chunks<C> {
    /// Forgets every mesh, for a new world.
    pub fn clear(&mut self) {
        self.reset();
        self.center = None;
    }

    fn reset(&mut self) {
        self.sections.clear();
        self.order.clear();
        self.colors.clear();
    }

    /// Notes which sections are in view. A section in view is looked at again only every 16th time, as in Beta, so
    /// it is still drawn for a moment after it left. That matters: `draw` orders its regions by first section.
    pub fn look(&mut self, eye: [f64; 3], frustum: &Frustum, render_distance: u8) {
        const MARGIN: f64 = 6.0;
        let width = grid_width(render_distance);
        for (corner, s) in &mut self.sections {
            // Beta's place of a section in its array: the grid wraps around as the viewer moves
            let [x, y, z] = corner.map(|c| c / SIZE);
            let place = (z.rem_euclid(width) * LAYERS + y) * width + x.rem_euclid(width);
            if s.empty || s.seen && (place as usize + self.looks) % 16 != 0 {
                continue;
            }
            s.seen = frustum.sees(std::array::from_fn(|i| {
                let low = f64::from(corner[i % 3]) - eye[i % 3];
                if i < 3 { low - MARGIN } else { low + f64::from(SIZE) + MARGIN }
            }));
        }
        self.looks += 1;
    }

    /// Blocks between two corners changed. Their neighbours may look different too.
    pub fn mark(&mut self, min: [i32; 3], max: [i32; 3]) {
        let low = min.map(|v| (v - 1).div_euclid(SIZE));
        let high = max.map(|v| (v + 1).div_euclid(SIZE));
        for x in low[0]..=high[0] {
            for y in low[1].max(0)..=high[1].min(LAYERS - 1) {
                for z in low[2]..=high[2] {
                    if let Some(s) = self.sections.get_mut(&[x * SIZE, y * SIZE, z * SIZE]) {
                        s.version += 1;
                    }
                }
            }
        }
    }

    /// What the last frame found in the grid.
    pub fn counts(&self) -> Counts {
        self.counts.get()
    }

    /// Sections rebuilt since the last call.
    pub fn take_updates(&mut self) -> u32 {
        std::mem::take(&mut self.updates)
    }

    /// Moves the grid along when the viewer has gone more than four blocks.
    fn follow(&mut self, viewer: [f64; 3], width: i32) {
        let moved = self.center.is_none_or(|c| (0..3).map(|i| (viewer[i] - c[i]).powi(2)).sum::<f64>() > 16.0);
        if moved {
            self.center = Some(viewer);
        } else if !self.order.is_empty() {
            return;
        }
        let half = width * SIZE / 2;
        let first = |v: f64| (floor(v) - 8 - half + SIZE - 1).div_euclid(SIZE);
        let (x0, z0) = (first(viewer[0]), first(viewer[2]));
        if self.order.is_empty() {
            let slots = (0..width).flat_map(|z| (0..LAYERS).flat_map(move |y| (0..width).map(move |x| [x, y, z])));
            self.order = slots.map(|c| c.map(|v| v * SIZE)).collect();
            // Beta starts with this grid at the origin and everything in view; what moves away from there loses the mark
            self.sections = self.order.iter().map(|c| (*c, Section::new(true))).collect();
        }
        let mut old = std::mem::take(&mut self.sections);
        for x in x0..x0 + width {
            for y in 0..LAYERS {
                for z in z0..z0 + width {
                    let corner = [x * SIZE, y * SIZE, z * SIZE];
                    let section = old.remove(&corner).unwrap_or_else(|| Section::new(false));
                    self.sections.insert(corner, section);
                }
            }
        }
        for c in &mut self.order {
            c[0] = (x0 + (c[0] / SIZE - x0).rem_euclid(width)) * SIZE;
            c[2] = (z0 + (c[2] / SIZE - z0).rem_euclid(width)) * SIZE;
        }
        let keyed = self.order.iter().map(|c| (distance2(*c, viewer), *c)).collect();
        self.order = by_distance(keyed).into_iter().map(|(_, c)| c).collect();
        let reach = |c: i32, first: i32| c >= first - 1 && c <= first + width + 2;
        self.colors.retain(|&(cx, cz), _| reach(cx, x0) && reach(cz, z0));
    }

    fn snapshot(&mut self, w: &dyn WorldSource, maps: &ColorMaps, corner: Corner) -> Snapshot {
        let colors = &mut self.colors;
        Snapshot::new(
            corner,
            [SIZE; 3],
            w.sky_dimming(),
            w.dimension().brightness_table(),
            |x, y, z| w.cell(x, y, z),
            |x, z| {
                let (cx, cz) = (x >> 4, z >> 4);
                colors.entry((cx, cz)).or_insert_with(|| {
                    Box::new(std::array::from_fn(|i| maps.column(w, cx * 16 + (i as i32 & 15), cz * 16 + (i as i32 >> 4))))
                })[((z & 15) * 16 + (x & 15)) as usize]
            },
        )
    }

    /// Follows the viewer and rebuilds what changed. With `wait`, returns only when every section is current.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        r: &mut C,
        w: &dyn WorldSource,
        maps: &ColorMaps,
        viewer: [f64; 3],
        render_distance: u8,
        options: Options,
        wait: bool,
    ) {
        // the anaglyph option is left out: Beta keeps finished sections as they are and only new ones follow it
        let settings = (render_distance, options.fancy, options.smooth);
        if self.settings.replace(settings) != Some(settings) {
            self.reset();
        }
        if w.sky_dimming() != self.sky_dimming {
            self.sky_dimming = w.sky_dimming();
            self.sections.values_mut().filter(|s| s.skylit).for_each(|s| s.version += 1);
        }
        // a moved grid shows its new sections one frame later, unless the caller wants all of them now
        if wait || self.order.is_empty() {
            self.follow(viewer, grid_width(render_distance));
        }
        while let Ok(built) = self.workers.done.try_recv() {
            self.workers.running -= 1;
            self.accept(r, built);
        }
        for i in 0..self.order.len() {
            let corner = self.order[i];
            let s = &self.sections[&corner];
            if s.asked == s.version {
                continue;
            }
            if !w.chunk_loaded(corner[0] >> 4, corner[2] >> 4) {
                let s = self.sections.get_mut(&corner).expect("section in order list");
                s.empty = true;
                s.meshes = [None, None];
                if s.drawn + 1 != s.version {
                    // what a worker still makes of the old blocks comes too late now
                    s.version += 1;
                    s.drawn = s.version - 1;
                }
                continue;
            }
            let near = distance2(corner, viewer) <= NEAR;
            if !near && !wait && self.workers.running >= self.workers.limit {
                break;
            }
            let version = s.version;
            let blocks = self.snapshot(w, maps, corner);
            let skylit = blocks.has_skylight();
            let s = self.sections.get_mut(&corner).expect("section in order list");
            s.asked = version;
            s.skylit = skylit;
            let job = Job { corner, version, blocks, options };
            if job.blocks.is_empty() {
                self.accept(r, Built { corner, version, quads: Default::default() });
            } else if near {
                self.accept(r, build(&job));
            } else if self.workers.jobs.send(job).is_ok() {
                self.workers.running += 1;
            }
        }
        while wait && self.workers.running > 0 {
            let Ok(built) = self.workers.done.recv() else { break };
            self.workers.running -= 1;
            self.accept(r, built);
        }
        self.follow(viewer, grid_width(render_distance));
    }

    fn accept(&mut self, r: &mut C, built: Built) {
        let Some(s) = self.sections.get_mut(&built.corner) else { return };
        if built.version <= s.drawn {
            return;
        }
        s.drawn = built.version;
        s.empty = built.quads.iter().all(Vec::is_empty);
        s.meshes = built.quads.map(|q| (!q.is_empty()).then(|| r.store(&q)));
        self.updates += 1;
    }

    /// Draws one pass (0 solid, 1 translucent), nearest sections first within each 1024 block region.
    pub fn draw(&self, r: &mut C, pass: usize, eye: [f64; 3], state: &State) {
        const REGION: i32 = 1024;
        /// Hides the seams between sections.
        const GROW: f32 = 1.000001;
        let mut regions: Vec<([i32; 2], Vec<(Corner, &C::Mesh)>)> = Vec::new();
        let mut counts = Counts { all: self.order.len(), ..Counts::default() };
        for corner in &self.order {
            let section = &self.sections[corner];
            let Some(mesh) = &section.meshes[pass] else {
                counts.empty += 1;
                continue;
            };
            if !section.seen {
                counts.hidden += 1;
                continue;
            }
            counts.drawn += 1;
            let region = [corner[0].div_euclid(REGION), corner[2].div_euclid(REGION)];
            match regions.iter_mut().find(|(at, _)| *at == region) {
                Some((_, list)) => list.push((*corner, mesh)),
                None => regions.push((region, vec![(*corner, mesh)])),
            }
        }
        if pass == 0 {
            self.counts.set(counts);
        }
        let (projection, view) = r.camera();
        for ([rx, rz], list) in regions {
            // Beta subtracts the eye from the region in single precision, so terrain jitters far from the origin
            let base = [rx * REGION, 0, rz * REGION];
            let shift: [f32; 3] = std::array::from_fn(|i| base[i] as f32 - eye[i] as f32);
            for (corner, mesh) in list {
                let half = SIZE as f32 / 2.0;
                let [x, y, z] = std::array::from_fn(|i| (corner[i] - base[i]) as f32);
                let m = Mat(view)
                    .translate(shift[0], shift[1], shift[2])
                    .translate(x, y, z)
                    .translate(-half, -half, -half)
                    .scale(GROW, GROW, GROW)
                    .translate(half, half, half);
                r.set_camera(&projection, &m.0);
                r.mesh("terrain.png", mesh, &IDENTITY, state);
            }
        }
        r.set_camera(&projection, &view);
    }
}
