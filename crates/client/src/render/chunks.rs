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
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub const SIZE: i32 = 16;
const LAYERS: i32 = HEIGHT / SIZE;
/// Beta rebuilds sections whose centre is within this squared distance in the same frame.
const NEAR: f64 = 256.0;

/// Corner of a section in blocks.
type Corner = [i32; 3];

struct Job {
    /// Times the grid had been reset when this was asked for. What comes from before the last time is of no use.
    epoch: u64,
    corner: Corner,
    version: u64,
    blocks: Snapshot,
    options: Options,
}

struct Built {
    epoch: u64,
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
    Built { epoch: job.epoch, corner: job.corner, version: job.version, quads }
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
    corner: Corner,
    /// Number of the last change, from `Chunks::versions`; a mesh is current when its version equals this.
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
    /// Look of the blocks last handed to a mesher, and the options it got.
    look: Option<(u64, Options)>,
    meshes: [Option<M>; 2],
}

impl<M> Section<M> {
    fn new(corner: Corner, seen: bool, version: u64) -> Self {
        let before = version - 1;
        Self { corner, version, asked: before, drawn: before, skylit: false, seen, empty: false, look: None, meshes: [None, None] }
    }
}

pub struct Chunks<C: Canvas> {
    /// The grid, laid out as Beta's array: it wraps around as the viewer moves, so a section keeps its place
    /// for as long as it is part of the grid.
    sections: Vec<Section<C::Mesh>>,
    /// Sections per side.
    width: i32,
    /// Last version given to any section. It never goes back, so what a mesher still makes for a section that has left
    /// the grid is older than whatever has come to its corner since.
    versions: u64,
    /// Times the grid was reset.
    epoch: u64,
    /// Places in `sections`, nearest first. Sections equally far keep the order they had before.
    order: Vec<u32>,
    /// Where the viewer was when the grid was last moved.
    center: Option<[f64; 3]>,
    /// Views looked at so far, two per frame with the anaglyph option.
    looks: usize,
    /// Render distance, fancy and smooth of the current meshes.
    settings: Option<(u8, bool, bool)>,
    sky_dimming: u8,
    colors: HashMap<(i32, i32), Rc<[ColumnColor; 256]>>,
    workers: Workers,
    updates: u32,
    /// Chunks at the middle of the land that Beta loads with the first picture of a world.
    first_land: Vec<(i32, i32)>,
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
            sections: Vec::new(),
            width: 0,
            versions: 0,
            epoch: 0,
            order: Vec::new(),
            center: None,
            looks: 0,
            settings: None,
            sky_dimming: 0,
            colors: HashMap::new(),
            workers: Workers::start(),
            updates: 0,
            first_land: Vec::new(),
            counts: Cell::default(),
        }
    }
}

/// A version that no section has had.
fn next(versions: &mut u64) -> u64 {
    *versions += 1;
    *versions
}

fn distance2(corner: Corner, p: [f64; 3]) -> f64 {
    (0..3).map(|i| (p[i] - f64::from(corner[i] + SIZE / 2)).powi(2)).sum()
}

/// Stable sort in which differences below 1/1024 count as none. That is no proper order, which `sort_by` may
/// answer with a panic.
fn by_distance(mut list: Vec<(f64, u32)>) -> Vec<(f64, u32)> {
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

/// Which of the sections that need a new mesh get it first, from their distance, whether they are in view, and place:
/// those around the viewer, then all that are in view, then what is behind him, each from near to far.
fn by_need(mut list: Vec<(f64, bool, u32)>) -> Vec<(f64, u32)> {
    let group = |&(distance, seen, _): &(f64, bool, u32)| if distance <= NEAR { 0 } else { 2 - i32::from(seen) };
    list.sort_by(|a, b| group(a).cmp(&group(b)).then(a.0.total_cmp(&b.0)));
    list.into_iter().map(|(distance, _, place)| (distance, place)).collect()
}

/// The box around a section, as seen from `eye`, that decides whether it is in view.
fn bounds(corner: Corner, eye: [f64; 3]) -> [f64; 6] {
    const MARGIN: f64 = 6.0;
    std::array::from_fn(|i| {
        let low = f64::from(corner[i % 3]) - eye[i % 3];
        if i < 3 { low - MARGIN } else { low + f64::from(SIZE) + MARGIN }
    })
}

/// Sections per side of the grid.
fn grid_width(render_distance: u8) -> i32 {
    (64 << (3 - i32::from(render_distance))).min(400) / SIZE + 1
}

/// Beta's grid of sections still lies at the origin when the first picture of a world is drawn, wherever the player is.
/// That picture makes the sections of it that are at most 16 blocks away, and one more: the nearest in view. Making a
/// section loads the chunks around it, so these stay in the world and live on. Returns the chunks in the middle of them,
/// in Beta's order. `looks` is the number of pictures drawn before.
fn first_sections(viewer: [f64; 3], width: i32, looks: usize, sees: impl Fn(Corner) -> bool) -> Vec<(i32, i32)> {
    let mut near = Vec::new();
    let mut far: Option<(bool, f32, Corner)> = None;
    for x in 0..width {
        for y in 0..LAYERS {
            for z in 0..width {
                let corner = [x, y, z].map(|c| c * SIZE);
                let place = ((z * LAYERS + y) * width + x) as usize;
                let seen = (place + looks) % 16 != 0 || sees(corner);
                let away: [f32; 3] = std::array::from_fn(|i| (viewer[i] - f64::from(corner[i] + SIZE / 2)) as f32);
                let distance = away[0] * away[0] + away[1] * away[1] + away[2] * away[2];
                if distance <= NEAR as f32 {
                    near.push((seen, distance, corner));
                } else if far.is_none_or(|(s, d, _)| (seen && !s) || (seen == s && distance < d)) {
                    far = Some((seen, distance, corner));
                }
            }
        }
    }
    near.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
    let mut out: Vec<_> = near.into_iter().chain(far).map(|(_, _, [x, _, z])| (x / SIZE, z / SIZE)).collect();
    out.dedup();
    out
}

impl<C: Canvas> Chunks<C> {
    /// Forgets every mesh, for a new world.
    pub fn clear(&mut self) {
        self.reset();
        self.center = None;
    }

    fn place(&self, corner: Corner) -> usize {
        let [x, y, z] = corner.map(|c| c.div_euclid(SIZE));
        ((z.rem_euclid(self.width) * LAYERS + y) * self.width + x.rem_euclid(self.width)) as usize
    }

    fn section_mut(&mut self, corner: Corner) -> Option<&mut Section<C::Mesh>> {
        if self.sections.is_empty() {
            return None;
        }
        let place = self.place(corner);
        self.sections.get_mut(place).filter(|s| s.corner == corner)
    }

    /// Meshers may still work for the old grid. `accept` drops what they make.
    fn reset(&mut self) {
        self.epoch += 1;
        self.sections.clear();
        self.order.clear();
        self.colors.clear();
    }

    /// Before the first picture of a world: notes the land that comes with it, see `first_sections`.
    pub fn enter(&mut self, eye: [f64; 3], frustum: &Frustum, viewer: [f64; 3], render_distance: u8) {
        if self.center.is_none() {
            let sees = |corner| frustum.sees(bounds(corner, eye));
            self.first_land = first_sections(viewer, grid_width(render_distance), self.looks, sees);
        }
    }

    /// Chunks at the middle of the land to load after the first picture of a world, once.
    pub fn take_first_land(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.first_land)
    }

    /// Notes which sections are in view. A section in view is looked at again only every 16th time, as in Beta, so
    /// it is still drawn for a moment after it left. That matters: `draw` orders its regions by first section.
    pub fn look(&mut self, eye: [f64; 3], frustum: &Frustum) {
        for (place, s) in self.sections.iter_mut().enumerate() {
            if s.empty || s.seen && (place + self.looks) % 16 != 0 {
                continue;
            }
            s.seen = frustum.sees(bounds(s.corner, eye));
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
                    let version = next(&mut self.versions);
                    if let Some(s) = self.section_mut([x * SIZE, y * SIZE, z * SIZE]) {
                        s.version = version;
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
            self.width = width;
            self.order = (0..(width * LAYERS * width) as u32).collect();
            // Beta starts with this grid at the origin and everything in view; what moves away from there loses the mark
            let versions = &mut self.versions;
            self.sections = slots.map(|c| Section::new(c.map(|v| v * SIZE), true, next(versions))).collect();
        }
        for s in &mut self.sections {
            let [x, y, z] = s.corner;
            let inside = |c: i32, first: i32| (first + (c / SIZE - first).rem_euclid(width)) * SIZE;
            let corner = [inside(x, x0), y, inside(z, z0)];
            if corner != s.corner {
                *s = Section::new(corner, false, next(&mut self.versions));
            }
        }
        let keyed = self.order.iter().map(|&i| (distance2(self.sections[i as usize].corner, viewer), i)).collect();
        self.order = by_distance(keyed).into_iter().map(|(_, i)| i).collect();
        let reach = |c: i32, first: i32| c >= first - 1 && c <= first + width + 2;
        self.colors.retain(|&(cx, cz), _| reach(cx, x0) && reach(cz, z0));
    }

    fn snapshot(&mut self, w: &dyn WorldSource, maps: &ColorMaps, corner: Corner) -> Snapshot {
        let colors = &mut self.colors;
        // Neighbouring columns are mostly in the same chunk.
        let mut last: Option<((i32, i32), Rc<[ColumnColor; 256]>)> = None;
        Snapshot::from_columns(
            corner,
            [SIZE; 3],
            w.sky_dimming(),
            w.dimension().brightness_table(),
            |x, z, y0, out| w.column(x, z, y0, out),
            |x, z| {
                let (cx, cz) = (x >> 4, z >> 4);
                if last.as_ref().is_none_or(|(at, _)| *at != (cx, cz)) {
                    let color = |i| maps.column(w, cx * 16 + (i as i32 & 15), cz * 16 + (i as i32 >> 4));
                    let chunk = colors.entry((cx, cz)).or_insert_with(|| Rc::new(std::array::from_fn(color)));
                    last = Some(((cx, cz), chunk.clone()));
                }
                last.as_ref().map_or_else(ColumnColor::default, |(_, c)| c[((z & 15) * 16 + (x & 15)) as usize])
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
            self.sections.iter_mut().filter(|s| s.skylit).for_each(|s| s.version = next(&mut self.versions));
        }
        // a moved grid shows its new sections one frame later, unless the caller wants all of them now
        if wait || self.order.is_empty() {
            self.follow(viewer, grid_width(render_distance));
        }
        while let Ok(built) = self.workers.done.try_recv() {
            self.workers.running -= 1;
            self.accept(r, built);
        }
        // Sections that keep their mesh count against the limit too, as copying their blocks takes time.
        let mut kept = 0;
        let stale = self.order.iter().map(|&i| (i, &self.sections[i as usize])).filter(|(_, s)| s.asked != s.version);
        for (distance, place) in by_need(stale.map(|(i, s)| (distance2(s.corner, viewer), s.seen, i)).collect()) {
            let place = place as usize;
            let s = &mut self.sections[place];
            let corner = s.corner;
            if !w.chunk_loaded(corner[0] >> 4, corner[2] >> 4) {
                s.empty = true;
                s.look = None;
                s.meshes = [None, None];
                if s.drawn + 1 != s.version {
                    // what a worker still makes of the old blocks comes too late now
                    s.version = next(&mut self.versions);
                    s.drawn = s.version - 1;
                }
                continue;
            }
            let near = distance <= NEAR;
            if !near && !wait && self.workers.running + kept >= self.workers.limit {
                break;
            }
            let version = s.version;
            let blocks = self.snapshot(w, maps, corner);
            let skylit = blocks.has_skylight();
            let look = (blocks.look(), options);
            let s = &mut self.sections[place];
            s.asked = version;
            s.skylit = skylit;
            // A mesh of the same blocks is there or on its way. It counts as an update, since Beta makes it anew.
            if s.look.replace(look) == Some(look) {
                self.updates += 1;
                kept += 1;
                continue;
            }
            let epoch = self.epoch;
            let job = Job { epoch, corner, version, blocks, options };
            if job.blocks.is_empty() {
                self.accept(r, Built { epoch, corner, version, quads: Default::default() });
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
        if built.epoch != self.epoch {
            return;
        }
        let Some(s) = self.section_mut(built.corner) else { return };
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
        for &place in &self.order {
            let section = &self.sections[place as usize];
            let corner = section.corner;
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
                Some((_, list)) => list.push((corner, mesh)),
                None => regions.push((region, vec![(corner, mesh)])),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::batch::{Fog, Vertex};
    use crate::render::canvas::Channels;
    use crate::render::environment::Dimension;
    use crate::render::source::Climate;
    use std::time::{Duration, Instant};
    use crate::render::jar::Image;
    use crate::render::mat::{perspective, Mat4};
    use crate::render::snapshot::{brightness_table, Cell as Block};
    use crate::render::source::fake::Cells;

    /// Draws nothing.
    struct Blank;

    impl Canvas for Blank {
        type Mesh = ();

        fn size(&self) -> (u32, u32) {
            (1, 1)
        }
        fn set_camera(&mut self, _: &Mat4, _: &Mat4) {}
        fn camera(&self) -> (Mat4, Mat4) {
            (IDENTITY, IDENTITY)
        }
        fn clear_depth(&mut self) {}
        fn set_channels(&mut self, _: Channels) {}
        fn store(&mut self, _: &[PackedVertex]) {}
        fn mesh(&mut self, _: &str, _: &(), _: &Mat4, _: &State) {}
        fn set_fog(&mut self, _: Fog) {}
        fn triangles(&mut self, _: &str, _: &[Vertex], _: &Mat4, _: &State) {}
        fn lines(&mut self, _: &[([f32; 3], [f32; 4])], _: f32, _: &Mat4, _: &State) {}
    }

    /// A box of random blocks, mostly liquid and air. `settled` turns flowing liquid into still.
    fn random_job(seed: u64, settled: bool, change: Option<[i32; 3]>) -> Job {
        let random = |x: i32, y: i32, z: i32| {
            let mut v = seed ^ (x as u64) << 40 ^ (y as u64) << 20 ^ z as u64;
            for _ in 0..3 {
                v = (v ^ v >> 29).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            }
            v ^ v >> 32
        };
        let block = |x, y, z| {
            const IDS: [u8; 16] = [0, 0, 0, 8, 9, 8, 9, 10, 11, 10, 11, 1, 2, 18, 20, 79];
            let v = random(x, y, z);
            let id = IDS[v as usize & 15];
            let id = if settled && matches!(id, 8 | 10) { id + 1 } else { id };
            let meta = if matches!(id, 8..=11) { (v >> 4) as u8 & 15 } else { 0 };
            let meta = if change == Some([x, y, z]) { meta ^ 1 } else { meta };
            Block { id, meta, sky: (v >> 8) as u8 & 15, block: (v >> 12) as u8 & 15 }
        };
        let color = |x, z| ColumnColor { grass: [random(x, 0, z) as u8; 3], foliage: [random(x, 1, z) as u8; 3] };
        let corner = [-16, 48, 32];
        let blocks = Snapshot::new(corner, [SIZE; 3], 3, brightness_table(false), block, color);
        let options = Options { fancy: seed & 1 == 0, smooth: seed & 2 == 0, anaglyph: false };
        Job { epoch: 0, corner, version: 1, blocks, options }
    }

    #[test]
    fn first_picture_of_a_world() {
        let all = |_: Corner| true;
        // Far from the grid at the origin: its nearest section. Seen in the real client with these two places.
        assert_eq!(first_sections([-191.5, 71.62, 512.5], 17, 0, all), [(0, 16)]);
        assert_eq!(first_sections([-28.5, 97.62, -214.5], 26, 0, all), [(0, 0)]);
        // Out of view counts as further away, but only for the sections that are looked at in this picture.
        let place = (16 * LAYERS + 4) * 17;
        assert_eq!(first_sections([-191.5, 71.62, 512.5], 17, (16 - place as usize % 16) % 16, |_| false), [(0, 16)]);
        // Inside the grid: what is around the player, and one more.
        let around = first_sections([40.0, 72.0, 40.0], 17, 0, all);
        assert_eq!(around[0], (2, 2));
        assert!(around.iter().all(|&(x, z)| (1..=3).contains(&x) && (1..=3).contains(&z)));
    }

    #[test]
    fn what_is_in_view_is_built_before_what_is_behind() {
        let list = vec![(300.0, false, 1), (100.0, false, 2), (5000.0, true, 3), (900.0, true, 4), (256.0, true, 5), (400.0, false, 6)];
        let places: Vec<u32> = by_need(list).into_iter().map(|(_, place)| place).collect();
        assert_eq!(places, [2, 5, 4, 3, 1, 6]);
    }

    #[test]
    fn an_update_asks_for_what_is_in_view_first() {
        let white = Image { width: 1, height: 1, rgba: vec![255; 4] };
        let maps = ColorMaps::new(&white, &white);
        let world = Cells(|_, _, _| Block { id: 1, ..Block::default() });
        let options = Options { fancy: true, smooth: false, anaglyph: false };
        let viewer = [8.0, 64.0, 8.0];
        let mut chunks = Chunks::<Blank>::default();
        chunks.settings = Some((3, true, false));
        chunks.follow(viewer, grid_width(3));
        // He looks north. A section in view is looked at again only every 16th time.
        let north = Frustum::new(&perspective(70.0, 1.0, 0.05, 512.0), &IDENTITY);
        (0..16).for_each(|_| chunks.look(viewer, &north));

        let far = |s: &&Section<()>| distance2(s.corner, viewer) > NEAR;
        let in_view = chunks.sections.iter().filter(far).filter(|s| s.seen).count();
        chunks.workers.limit = in_view / 2;
        chunks.update(&mut Blank, &world, &maps, viewer, 3, options, false);
        let (asked, left): (Vec<_>, Vec<_>) = chunks.sections.iter().filter(far).partition(|s| s.asked == s.version);
        assert_eq!(asked.len(), in_view / 2);
        assert!(asked.iter().all(|s| s.seen && s.corner[2] < 8));
        // There was something nearer behind him.
        let reach = asked.iter().map(|s| distance2(s.corner, viewer)).fold(0.0, f64::max);
        assert!(left.iter().any(|s| !s.seen && distance2(s.corner, viewer) < reach));
        assert!(chunks.sections.iter().filter(|s| !far(s)).all(|s| s.asked == s.version));
    }

    #[test]
    fn settled_liquid_looks_like_flowing_liquid() {
        for seed in 0..12 {
            let (flowing, settled) = (random_job(seed, false, None), random_job(seed, true, None));
            assert_eq!(flowing.blocks.look(), settled.blocks.look());
            let (a, b) = (build(&flowing).quads, build(&settled).quads);
            for (a, b) in a.iter().zip(&b) {
                assert!(!a.is_empty());
                assert!(bytemuck::cast_slice::<_, u8>(a) == bytemuck::cast_slice::<_, u8>(b), "seed {seed}");
            }
            // Any other difference shows, also in the blocks around the section.
            for at in [[-16, 48, 32], [-19, 45, 29], [2, 66, 50]] {
                assert_ne!(random_job(seed, false, Some(at)).blocks.look(), flowing.blocks.look());
            }
        }
    }

    /// Keeps the quads it gets.
    struct Paper;

    impl Canvas for Paper {
        type Mesh = Vec<PackedVertex>;

        fn store(&mut self, quads: &[PackedVertex]) -> Self::Mesh {
            quads.to_vec()
        }
        fn size(&self) -> (u32, u32) {
            unreachable!()
        }
        fn set_camera(&mut self, _: &Mat4, _: &Mat4) {}
        fn camera(&self) -> (Mat4, Mat4) {
            unreachable!()
        }
        fn clear_depth(&mut self) {}
        fn set_channels(&mut self, _: Channels) {}
        fn mesh(&mut self, _: &str, _: &Self::Mesh, _: &Mat4, _: &State) {}
        fn set_fog(&mut self, _: Fog) {}
        fn triangles(&mut self, _: &str, _: &[Vertex], _: &Mat4, _: &State) {}
        fn lines(&mut self, _: &[([f32; 3], [f32; 4])], _: f32, _: &Mat4, _: &State) {}
    }

    /// Level land of one block.
    struct Land(u8);

    impl WorldSource for Land {
        fn cell(&self, _: i32, y: i32, _: i32) -> Block {
            if y < 60 { Block { id: self.0, ..Block::default() } } else { Block { sky: 15, ..Block::default() } }
        }
        fn chunk_loaded(&self, _: i32, _: i32) -> bool {
            true
        }
        fn climate(&self, _: i32, _: i32) -> Climate {
            Climate::default()
        }
        fn dimension(&self) -> Dimension {
            Dimension::Overworld
        }
        fn sky_dimming(&self) -> u8 {
            0
        }
        fn time(&self) -> i64 {
            unreachable!()
        }
        fn rain(&self, _: f32) -> f32 {
            unreachable!()
        }
        fn thunder(&self, _: f32) -> f32 {
            unreachable!()
        }
        fn sky_flash(&self) -> i32 {
            unreachable!()
        }
        fn spawn(&self) -> [i32; 3] {
            unreachable!()
        }
        fn collision_boxes(&self, _: [f64; 6]) -> Vec<[f64; 6]> {
            unreachable!()
        }
        fn selection_box(&self, _: i32, _: i32, _: i32) -> [f64; 6] {
            unreachable!()
        }
        fn block_bounds(&self, _: i32, _: i32, _: i32) -> [f64; 6] {
            unreachable!()
        }
        fn ray_hit(&self, _: [f64; 3], _: [f64; 3]) -> Option<[f64; 3]> {
            unreachable!()
        }
    }

    const STONE: Land = Land(1);
    const DIRT: Land = Land(3);
    const VIEWER: [f64; 3] = [8.0, 70.0, 8.0];
    /// The smallest grid.
    const TINY: u8 = 3;
    /// In that grid around the viewer, holds the surface of the land, and is too far off to be built at once.
    const FAR: Corner = [32, 48, 0];

    fn update(chunks: &mut Chunks<Paper>, land: &Land, wait: bool) {
        let white = Image { width: 1, height: 1, rgba: vec![255; 4] };
        let options = Options { fancy: true, smooth: false, anaglyph: false };
        chunks.update(&mut Paper, land, &ColorMaps::new(&white, &white), VIEWER, TINY, options, wait);
    }

    /// A grid that is current, but for one far section that a mesher has just been asked for once more.
    fn waiting_for_far_section() -> Chunks<Paper> {
        let mut chunks = Chunks::default();
        update(&mut chunks, &STONE, true);
        let s = chunks.section_mut(FAR).expect("a section of the grid");
        // Or the mesh would be kept, as nothing has changed.
        s.look = None;
        chunks.mark(FAR.map(|c| c + 5), FAR.map(|c| c + 5));
        update(&mut chunks, &STONE, false);
        assert_eq!(chunks.workers.running, 1);
        chunks
    }

    /// Lets the frames go by until all is built, and compares with a grid that has never seen anything but dirt.
    fn assert_becomes_dirt(mut chunks: Chunks<Paper>) {
        let start = Instant::now();
        loop {
            update(&mut chunks, &DIRT, false);
            if chunks.workers.running == 0 && chunks.sections.iter().all(|s| s.asked == s.version) {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "{} jobs never came back", chunks.workers.running);
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut fresh = Chunks::default();
        update(&mut fresh, &DIRT, true);
        assert!(fresh.section_mut(FAR).is_some_and(|s| s.meshes[0].is_some()));
        for s in &fresh.sections {
            let ours = chunks.section_mut(s.corner).expect("the same grid");
            assert!(ours.meshes == s.meshes, "another mesh at {:?}", s.corner);
        }
    }

    #[test]
    fn late_meshes_of_the_last_world_are_dropped() {
        let mut chunks = waiting_for_far_section();
        chunks.clear();
        assert_becomes_dirt(chunks);
    }

    #[test]
    fn late_meshes_of_a_section_that_left_and_came_back_are_dropped() {
        let mut chunks = waiting_for_far_section();
        let width = chunks.width;
        chunks.follow([5000.0, 70.0, 8.0], width);
        assert!(chunks.section_mut(FAR).is_none());
        chunks.follow(VIEWER, width);
        assert_becomes_dirt(chunks);
    }
}
