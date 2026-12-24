//! Smoke, flames, bubbles, block crumbs and all other small sprites.
//!
//! Particles live in layers by texture: the particle sheet, terrain and item icons. A last layer holds things that
//! draw themselves: footprints and items flying to whoever picked them up.
//!
//! Two sources of chance are kept apart like in Beta: one shared stream, and one private stream per particle.

use super::batch::{Blend, Vertex};
use super::block_info::{self as info, Fluid};
use super::canvas::{blended, push_quad, world_state, Canvas};
use super::collide::{self, Box3};
use super::mat::IDENTITY;
use super::source::{brightness, cell, rained_on, Sound, WorldSource};
use super::tint::ColorMaps;
use super::util::{cos, floor, quantize, sin};
use melon_core::java_random::JavaRandom;
use std::collections::VecDeque;
use std::f32::consts::PI;

const LAYER_LIMIT: usize = 4000;
/// World effects further away than this are not created.
const SPAWN_RADIUS: f64 = 16.0;

const SNOWBALL_ICON: u8 = 14;
const SLIME_ICON: u8 = 30;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Smoke,
    LargeSmoke,
    SnowDust,
    RedDust,
    Explode,
    Flame,
    Lava,
    Bubble,
    Rain,
    Splash,
    Portal,
    Note,
    Heart,
    /// A piece of an item icon.
    ItemCrumb,
    /// A piece of a block.
    BlockCrumb,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Layer {
    Sheet,
    Terrain,
    Items,
}

/// How a kind moves each tick.
struct Motion {
    /// Added to the vertical speed.
    lift: f64,
    drag: f32,
    /// Speeds up sideways when it cannot rise or fall.
    spreads: bool,
    /// Runs backwards through the first eight sprites as it ages.
    puff: bool,
}

impl Kind {
    fn layer(self) -> Layer {
        match self {
            Kind::BlockCrumb => Layer::Terrain,
            Kind::ItemCrumb => Layer::Items,
            _ => Layer::Sheet,
        }
    }

    fn motion(self) -> Motion {
        let (lift, drag) = match self {
            Kind::Smoke | Kind::LargeSmoke => (0.004, 0.96),
            Kind::Explode => (0.004, 0.9),
            Kind::SnowDust => (-0.03, 0.99),
            Kind::RedDust | Kind::Flame => (0.0, 0.96),
            Kind::Lava => (-0.03, 0.999),
            Kind::Bubble => (0.002, 0.85),
            Kind::Note => (0.0, 0.66),
            Kind::Heart => (0.0, 0.86),
            Kind::Rain => (-f64::from(0.06f32), 0.98),
            Kind::Splash => (-f64::from(0.04f32), 0.98),
            Kind::BlockCrumb => (-0.04, 0.98),
            Kind::ItemCrumb => (-0.04, 0.98),
            Kind::Portal => (0.0, 1.0),
        };
        Motion {
            lift,
            drag,
            spreads: matches!(self, Kind::Smoke | Kind::LargeSmoke | Kind::RedDust | Kind::Note | Kind::Heart),
            puff: matches!(self, Kind::Smoke | Kind::LargeSmoke | Kind::RedDust | Kind::SnowDust | Kind::Explode),
        }
    }

    /// Passes through blocks.
    fn ghost(self) -> bool {
        matches!(self, Kind::Flame | Kind::Portal)
    }
}

#[derive(Clone, Debug)]
struct Particle {
    kind: Kind,
    rand: JavaRandom,
    pos: [f64; 3],
    prev: [f64; 3],
    speed: [f64; 3],
    bounds: Box3,
    /// Start of a portal particle's path.
    origin: [f64; 3],
    on_ground: bool,
    webbed: bool,
    /// Positive while burning.
    fire: i32,
    dead: bool,
    age: i32,
    life: i32,
    size: f32,
    color: [f32; 3],
    /// Tile on the sheet. A puff's last look is -1, one left of the first row, which wraps around.
    tile: i32,
    /// Which piece of a tile a crumb shows.
    piece: [f32; 2],
}

/// What a particle asks for while it ticks.
#[derive(Default)]
struct Wish {
    /// Position and speed of a puff of smoke.
    smoke: Option<([f64; 3], [f64; 3])>,
    /// Pitch of the hiss when rain puts it out.
    fizz: Option<f32>,
}

/// Half the size of a particle's box.
const HALF: f32 = 0.2 / 2.0;

impl Particle {
    /// The common start: a random direction added to `speed`, then scaled to a random length.
    fn new(kind: Kind, pos: [f64; 3], speed: [f64; 3], math: &mut JavaRandom, seed: i64) -> Self {
        let mut rand = JavaRandom::new(seed);
        let mut speed = speed.map(|v| v + f64::from((math.next_f64() * 2.0 - 1.0) as f32 * 0.4));
        let wanted = f64::from((math.next_f64() + math.next_f64() + 1.0) as f32 * 0.15);
        let len = f64::from((speed[0] * speed[0] + speed[1] * speed[1] + speed[2] * speed[2]).sqrt() as f32);
        speed = speed.map(|v| v / len * wanted * f64::from(0.4f32));
        speed[1] += f64::from(0.1f32);
        let piece = [rand.next_f32() * 3.0, rand.next_f32() * 3.0];
        let size = (rand.next_f32() * 0.5 + 0.5) * 2.0;
        let life = (4.0 / (rand.next_f32() * 0.9 + 0.1)) as i32;
        let half = f64::from(HALF);
        let foot = pos[1] - half;
        Self {
            kind,
            rand,
            pos,
            // Beta forgets to set this: drawn before its first tick, a particle comes from the world's origin
            prev: [0.0; 3],
            speed,
            bounds: [pos[0] - half, foot, pos[2] - half, pos[0] + half, foot + f64::from(0.2f32), pos[2] + half],
            origin: pos,
            on_ground: false,
            webbed: false,
            fire: 0,
            dead: false,
            age: 0,
            life,
            size,
            color: [1.0; 3],
            tile: 0,
            piece,
        }
    }

    fn scale_speed(&mut self, f: f32) {
        self.speed = self.speed.map(|v| v * f64::from(f));
    }

    fn step(&mut self, w: &dyn WorldSource, math: &mut JavaRandom) -> Wish {
        let mut wish = Wish::default();
        self.prev = self.pos;
        if self.kind == Kind::Portal {
            self.follow_portal_path();
            return wish;
        }
        let counts_down = matches!(self.kind, Kind::Bubble | Kind::Rain | Kind::Splash);
        if !counts_down {
            self.grow_older();
        }
        let motion = self.kind.motion();
        if self.kind == Kind::Lava && self.rand.next_f32() > self.age as f32 / self.life as f32 {
            wish.smoke = Some((self.pos, self.speed));
        }
        if motion.puff {
            self.tile = 7 - self.age * 8 / self.life;
        }
        self.speed[1] += motion.lift;
        wish.fizz = self.travel(w);
        if motion.spreads && self.pos[1] == self.prev[1] {
            self.speed[0] *= 1.1;
            self.speed[2] *= 1.1;
        }
        self.scale_speed(motion.drag);
        if counts_down {
            self.dead |= self.life <= 0;
            self.life -= 1;
        }
        let [x, y, z] = self.pos.map(floor);
        if self.kind == Kind::Bubble {
            self.dead |= info::fluid(cell(w, x, y, z).id) != Some(Fluid::Water);
            return wish;
        }
        if self.on_ground {
            if counts_down && math.next_f64() < 0.5 {
                self.dead = true;
            }
            self.speed[0] *= f64::from(0.7f32);
            self.speed[2] *= f64::from(0.7f32);
        }
        if counts_down {
            let c = cell(w, x, y, z);
            if info::fluid(c.id).is_some() || info::material_solid(c.id) {
                self.dead |= self.pos[1] < f64::from((y + 1) as f32 - info::fluid_gap(c.meta));
            }
        }
        wish
    }

    fn grow_older(&mut self) {
        self.dead |= self.age >= self.life;
        self.age += 1;
    }

    /// Portal particles start away from the portal and are drawn in along a curve.
    fn follow_portal_path(&mut self) {
        let t = self.age as f32 / self.life as f32;
        let along = f64::from(1.0 - (-t + t * t * 2.0));
        self.pos = std::array::from_fn(|i| self.origin[i] + self.speed[i] * along);
        self.pos[1] += f64::from(1.0 - t);
        self.grow_older();
    }

    fn center(&mut self) {
        let b = &self.bounds;
        self.pos = [(b[0] + b[3]) / 2.0, b[1] + f64::from(HALF), (b[2] + b[5]) / 2.0];
    }

    /// Moves by the current speed. Returns the pitch of a hiss if rain just put out the particle.
    fn travel(&mut self, w: &dyn WorldSource) -> Option<f32> {
        if self.kind.ghost() {
            self.bounds = collide::shifted(self.bounds, self.speed);
            self.center();
            return None;
        }
        let mut wanted = self.speed;
        if std::mem::take(&mut self.webbed) {
            wanted = [wanted[0] * 0.25, wanted[1] * f64::from(0.05f32), wanted[2] * 0.25];
            self.speed = [0.0; 3];
        }
        let done = collide::slide(w, &mut self.bounds, wanted);
        self.center();
        self.on_ground = wanted[1] != done[1] && wanted[1] < 0.0;
        for i in 0..3 {
            if wanted[i] != done[i] {
                self.speed[i] = 0.0;
            }
        }
        let (min, max) = collide::corners(&self.bounds, 0.001);
        collide::for_blocks(w, min, max, |id| match id {
            30 => self.webbed = true,
            88 => {
                self.speed[0] *= 0.4;
                self.speed[2] *= 0.4;
            }
            _ => {}
        });
        self.burn(w)
    }

    fn burn(&mut self, w: &dyn WorldSource) -> Option<f32> {
        let (min, _) = collide::corners(&self.bounds, 0.001);
        let max = std::array::from_fn(|i| floor(self.bounds[i + 3] - 0.001 + 1.0));
        let mut hot = false;
        if collide::area_loaded(w, min, max) {
            for x in min[0]..max[0] {
                for y in min[1]..max[1] {
                    for z in min[2]..max[2] {
                        hot |= matches!(cell(w, x, y, z).id, 10 | 11 | 51);
                    }
                }
            }
        }
        let wet = rained_on(w, floor(self.pos[0]), floor(self.pos[1]), floor(self.pos[2]));
        if hot {
            if !wet {
                self.fire += 1;
                if self.fire == 0 {
                    self.fire = 300;
                }
            }
        } else if self.fire <= 0 {
            self.fire = -1;
        }
        if wet && self.fire > 0 {
            self.fire = -1;
            return Some(1.6 + (self.rand.next_f32() - self.rand.next_f32()) * 0.4);
        }
        None
    }

    fn progress(&self, partial: f32) -> f32 {
        (self.age as f32 + partial) / self.life as f32
    }

    fn drawn_size(&self, partial: f32) -> f32 {
        let t = self.progress(partial);
        match self.kind {
            Kind::Smoke | Kind::LargeSmoke | Kind::SnowDust | Kind::RedDust | Kind::Note | Kind::Heart => {
                self.size * (t * 32.0).clamp(0.0, 1.0)
            }
            Kind::Flame => self.size * (1.0 - t * t * 0.5),
            Kind::Lava => self.size * (1.0 - t * t),
            Kind::Portal => self.size * (1.0 - (1.0 - t) * (1.0 - t)),
            _ => self.size,
        }
    }

    fn light(&self, w: &dyn WorldSource, partial: f32) -> f32 {
        if self.kind == Kind::Lava {
            return 1.0;
        }
        let b = &self.bounds;
        let (min, max) = collide::corners(b, 0.0);
        let level = if collide::area_loaded(w, min, max) {
            let y = self.pos[1] - f64::from(HALF) + (b[4] - b[1]) * 0.66;
            brightness(w, floor(self.pos[0]), floor(y), floor(self.pos[2]))
        } else {
            0.0
        };
        match self.kind {
            Kind::Flame => {
                let t = self.progress(partial).clamp(0.0, 1.0);
                level * t + (1.0 - t)
            }
            Kind::Portal => {
                let t = self.age as f32 / self.life as f32;
                let t = t * t * (t * t);
                level * (1.0 - t) + t
            }
            _ => level,
        }
    }

    fn draw(&self, out: &mut Vec<Vertex>, w: &dyn WorldSource, eye: [f64; 3], facing: &Facing, partial: f32) {
        let half = 0.1 * self.drawn_size(partial);
        let at: [f32; 3] = std::array::from_fn(|i| {
            (self.prev[i] + (self.pos[i] - self.prev[i]) * f64::from(partial) - eye[i]) as f32
        });
        let (column, row) = ((self.tile % 16) as f32, (self.tile / 16) as f32);
        let ([left, right], [top, bottom]) = if self.kind.layer() == Layer::Sheet {
            const SPRITE: f32 = 0.0624375;
            let (u, v) = (column / 16.0, row / 16.0);
            ([u + SPRITE, u], [v, v + SPRITE])
        } else {
            // a quarter of a tile
            const PIECE: f32 = 0.015609375;
            let (u, v) = ((column + self.piece[0] / 4.0) / 16.0, (row + self.piece[1] / 4.0) / 16.0);
            ([u, u + PIECE], [v, v + PIECE])
        };
        let light = self.light(w, partial);
        let [r, g, b] = self.color.map(|c| c * light);
        let corner = |a: f32, b: f32| {
            [
                at[0] + a * facing.side[0] * half + b * facing.up[0] * half,
                at[1] + b * facing.up[1] * half,
                at[2] + a * facing.side[1] * half + b * facing.up[2] * half,
            ]
        };
        push_quad(
            out,
            [corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0)],
            [[left, bottom], [left, top], [right, top], [right, bottom]],
            quantize([r, g, b, 1.0]),
        );
    }
}

/// Directions in which sprites extend so that they face the viewer.
pub struct Facing {
    /// x and z of the sideways direction.
    side: [f32; 2],
    up: [f32; 3],
}

impl Facing {
    pub fn new(yaw: f32, pitch: f32) -> Self {
        let (yaw, pitch) = (yaw * PI / 180.0, pitch * PI / 180.0);
        let (c, s, tilt) = (cos(yaw), sin(yaw), sin(pitch));
        Self { side: [c, s], up: [-s * tilt, cos(pitch), c * tilt] }
    }
}

#[derive(Clone, Debug)]
struct Footprint {
    pos: [f64; 3],
    age: i32,
}

/// An item on its way to the player or mob that picked it up. The entity renderer draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pickup {
    /// Chosen by the caller, to find the item again.
    pub item: u32,
    pub collector: u32,
    pub from: [f64; 3],
    /// Height above the collector's position it flies to.
    pub lift: f32,
    age: i32,
}

impl Pickup {
    const FLIGHT: i32 = 3;

    /// Where the item is now, given the collector's interpolated position.
    pub fn position(&self, collector: [f64; 3], partial: f32) -> [f64; 3] {
        let t = (self.age as f32 + partial) / Self::FLIGHT as f32;
        let t = f64::from(t * t);
        let to = [collector[0], collector[1] + f64::from(self.lift), collector[2]];
        std::array::from_fn(|i| self.from[i] + (to[i] - self.from[i]) * t)
    }

    /// Height above [`Self::position`] at which the light is read.
    pub const LIGHT_HEIGHT: f32 = 0.1 / 2.0;
}

#[derive(Clone, Debug)]
enum Special {
    Footprint(Footprint),
    Pickup(Pickup),
}

/// What block crumbs need to know about block looks.
#[derive(Copy, Clone)]
pub struct Tint<'a> {
    pub maps: &'a ColorMaps,
    pub fancy: bool,
}

pub struct Particles {
    layers: [VecDeque<Particle>; 3],
    specials: VecDeque<Special>,
    /// Shared chance.
    math: JavaRandom,
    /// Chance of block crumbs.
    crumbs: JavaRandom,
    seeds: Seeds,
    sounds: Vec<Sound>,
    last_eye: [f64; 3],
}

/// Start values for private streams. Neighbouring seeds would give look-alike particles, so they are spread out.
struct Seeds {
    state: i64,
    base: i64,
}

impl Seeds {
    fn next(&mut self) -> i64 {
        self.state = self.state.wrapping_mul(1181783497276652981);
        self.state ^ self.base
    }
}

impl Particles {
    pub fn new(seed: i64) -> Self {
        let mut seeds = Seeds { state: 8682522807148012, base: seed };
        Self {
            layers: Default::default(),
            specials: VecDeque::new(),
            math: JavaRandom::new(seed),
            crumbs: JavaRandom::new(seeds.next()),
            seeds,
            sounds: Vec::new(),
            last_eye: [0.0; 3],
        }
    }

    pub fn clear(&mut self) {
        self.layers.iter_mut().for_each(VecDeque::clear);
        self.specials.clear();
        self.sounds.clear();
    }

    /// The number on the debug screen.
    pub fn count(&self) -> usize {
        self.layers.iter().map(VecDeque::len).sum()
    }

    /// The eye position that footprints and [`Pickup`]s are drawn relative to. Beta draws them before it notes the new
    /// eye, so they trail one frame behind the camera.
    pub fn trailing_eye(&self) -> [f64; 3] {
        self.last_eye
    }

    pub fn pickups(&self) -> impl Iterator<Item = &Pickup> {
        self.specials.iter().filter_map(|s| match s {
            Special::Pickup(p) => Some(p),
            Special::Footprint(_) => None,
        })
    }

    /// Hisses of particles put out by rain.
    pub fn take_sounds(&mut self) -> Vec<Sound> {
        std::mem::take(&mut self.sounds)
    }

    fn start(&mut self, kind: Kind, pos: [f64; 3], speed: [f64; 3]) -> Particle {
        let seed = self.seeds.next();
        Particle::new(kind, pos, speed, &mut self.math, seed)
    }

    fn push(&mut self, p: Particle) {
        let layer = &mut self.layers[p.kind.layer() as usize];
        if layer.len() >= LAYER_LIMIT {
            layer.pop_front();
        }
        layer.push_back(p);
    }

    fn push_special(&mut self, s: Special) {
        if self.specials.len() >= LAYER_LIMIT {
            self.specials.pop_front();
        }
        self.specials.push_back(s);
    }

    /// A named effect of the world, dropped if far from the viewer. `speed` doubles as colour or pitch for some.
    pub fn spawn(&mut self, name: &str, pos: [f64; 3], speed: [f64; 3], viewer: [f64; 3]) {
        let d: [f64; 3] = std::array::from_fn(|i| viewer[i] - pos[i]);
        if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > SPAWN_RADIUS * SPAWN_RADIUS {
            return;
        }
        match name {
            "smoke" => self.add_smoke(pos, speed, 1.0),
            "largesmoke" => self.add_smoke(pos, speed, 2.5),
            "bubble" => self.add_bubble(pos, speed),
            "note" => self.add_note(pos, speed[0]),
            "portal" => self.add_portal(pos, speed),
            "explode" => self.add_explode(pos, speed),
            "flame" => self.add_flame(pos, speed),
            "lava" => self.add_lava(pos),
            "footstep" => self.add_footprint(pos),
            "splash" => self.add_splash(pos, speed),
            "reddust" => self.add_red_dust(pos, speed.map(|v| v as f32)),
            "snowballpoof" => self.add_item_crumb(pos, SNOWBALL_ICON),
            "slime" => self.add_item_crumb(pos, SLIME_ICON),
            "snowshovel" => self.add_snow_dust(pos, speed),
            "heart" => self.add_heart(pos),
            _ => {}
        }
    }

    /// Life of 8 to 40 ticks, short ones being likelier. Kept as a float for kinds that scale it.
    fn short_life(&mut self) -> f64 {
        8.0 / (self.math.next_f64() * 0.8 + 0.2)
    }

    pub fn add_smoke(&mut self, pos: [f64; 3], speed: [f64; 3], scale: f32) {
        let kind = if scale > 1.0 { Kind::LargeSmoke } else { Kind::Smoke };
        let mut p = self.start(kind, pos, [0.0; 3]);
        p.scale_speed(0.1);
        p.speed = std::array::from_fn(|i| p.speed[i] + speed[i]);
        p.color = [(self.math.next_f64() * f64::from(0.3f32)) as f32; 3];
        p.size = p.size * 0.75 * scale;
        p.life = (self.short_life() as i32 as f32 * scale) as i32;
        self.push(p);
    }

    fn add_snow_dust(&mut self, pos: [f64; 3], speed: [f64; 3]) {
        let mut p = self.start(Kind::SnowDust, pos, speed);
        p.scale_speed(0.1);
        p.speed = std::array::from_fn(|i| p.speed[i] + speed[i]);
        p.color = [1.0 - (self.math.next_f64() * f64::from(0.3f32)) as f32; 3];
        p.size *= 0.75;
        p.life = self.short_life() as i32;
        self.push(p);
    }

    fn add_red_dust(&mut self, pos: [f64; 3], mut color: [f32; 3]) {
        let mut p = self.start(Kind::RedDust, pos, [0.0; 3]);
        p.scale_speed(0.1);
        if color[0] == 0.0 {
            color[0] = 1.0;
        }
        let shade = self.math.next_f64() as f32 * 0.4 + 0.6;
        p.color = color.map(|c| ((self.math.next_f64() * f64::from(0.2f32)) as f32 + 0.8) * c * shade);
        p.size *= 0.75;
        p.life = self.short_life() as i32;
        self.push(p);
    }

    fn add_explode(&mut self, pos: [f64; 3], speed: [f64; 3]) {
        let mut p = self.start(Kind::Explode, pos, speed);
        p.speed = speed.map(|v| v + f64::from((self.math.next_f64() * 2.0 - 1.0) as f32 * 0.05));
        p.color = [p.rand.next_f32() * 0.3 + 0.7; 3];
        p.size = p.rand.next_f32() * p.rand.next_f32() * 6.0 + 1.0;
        p.life = (16.0 / (f64::from(p.rand.next_f32()) * 0.8 + 0.2)) as i32 + 2;
        self.push(p);
    }

    fn add_flame(&mut self, pos: [f64; 3], speed: [f64; 3]) {
        let mut p = self.start(Kind::Flame, pos, speed);
        p.speed = std::array::from_fn(|i| p.speed[i] * f64::from(0.01f32) + speed[i]);
        p.life = self.short_life() as i32 + 4;
        p.tile = 48;
        self.push(p);
    }

    fn add_lava(&mut self, pos: [f64; 3]) {
        let mut p = self.start(Kind::Lava, pos, [0.0; 3]);
        p.scale_speed(0.8);
        p.speed[1] = f64::from(p.rand.next_f32() * 0.4 + 0.05);
        p.size *= p.rand.next_f32() * 2.0 + 0.2;
        p.life = (16.0 / (self.math.next_f64() * 0.8 + 0.2)) as i32;
        p.tile = 49;
        self.push(p);
    }

    fn add_bubble(&mut self, pos: [f64; 3], speed: [f64; 3]) {
        let mut p = self.start(Kind::Bubble, pos, speed);
        p.size *= p.rand.next_f32() * 0.6 + 0.2;
        p.speed = speed
            .map(|v| v * f64::from(0.2f32) + f64::from((self.math.next_f64() * 2.0 - 1.0) as f32 * 0.02));
        p.life = self.short_life() as i32;
        p.tile = 32;
        self.push(p);
    }

    fn droplet(&mut self, kind: Kind, pos: [f64; 3]) -> Particle {
        let mut p = self.start(kind, pos, [0.0; 3]);
        p.scale_speed(0.3);
        p.speed[1] = f64::from(self.math.next_f64() as f32 * 0.2 + 0.1);
        p.tile = 19 + p.rand.next_i32_bound(4);
        p.life = self.short_life() as i32;
        p
    }

    pub fn add_rain(&mut self, pos: [f64; 3]) {
        let p = self.droplet(Kind::Rain, pos);
        self.push(p);
    }

    fn add_splash(&mut self, pos: [f64; 3], speed: [f64; 3]) {
        let mut p = self.droplet(Kind::Splash, pos);
        p.tile += 1;
        if speed[1] == 0.0 && (speed[0] != 0.0 || speed[2] != 0.0) {
            p.speed = [speed[0], speed[1] + 0.1, speed[2]];
        }
        self.push(p);
    }

    fn add_portal(&mut self, pos: [f64; 3], speed: [f64; 3]) {
        let mut p = self.start(Kind::Portal, pos, speed);
        p.speed = speed;
        let shade = p.rand.next_f32() * 0.6 + 0.4;
        p.size = p.rand.next_f32() * 0.2 + 0.5;
        p.color = [shade * 0.9, shade * 0.3, shade];
        p.life = (self.math.next_f64() * 10.0) as i32 + 40;
        p.tile = (self.math.next_f64() * 8.0) as i32;
        self.push(p);
    }

    /// `pitch` runs from 0 to 1 and picks the colour.
    fn add_note(&mut self, pos: [f64; 3], pitch: f64) {
        let mut p = self.start(Kind::Note, pos, [0.0; 3]);
        p.scale_speed(0.01);
        p.speed[1] += 0.2;
        p.color = [0.0, 0.33333334, 0.6666667].map(|phase| sin((pitch as f32 + phase) * PI * 2.0) * 0.65 + 0.35);
        p.size = p.size * 0.75 * 2.0;
        p.life = 6;
        p.tile = 64;
        self.push(p);
    }

    fn add_heart(&mut self, pos: [f64; 3]) {
        let mut p = self.start(Kind::Heart, pos, [0.0; 3]);
        p.scale_speed(0.01);
        p.speed[1] += 0.1;
        p.size = p.size * 0.75 * 2.0;
        p.life = 16;
        p.tile = 80;
        self.push(p);
    }

    fn add_item_crumb(&mut self, pos: [f64; 3], icon: u8) {
        let mut p = self.start(Kind::ItemCrumb, pos, [0.0; 3]);
        p.tile = i32::from(icon);
        p.size /= 2.0;
        self.push(p);
    }

    fn add_footprint(&mut self, pos: [f64; 3]) {
        // footprints never move, but their creation still uses up chance
        let _ = self.start(Kind::Smoke, pos, [0.0; 3]);
        self.push_special(Special::Footprint(Footprint { pos, age: 0 }));
    }

    pub fn add_pickup(&mut self, item: u32, collector: u32, from: [f64; 3], speed: [f64; 3], lift: f32) {
        let _ = self.start(Kind::Smoke, from, speed);
        self.push_special(Special::Pickup(Pickup { item, collector, from, lift, age: 0 }));
    }

    fn crumb(&mut self, w: &dyn WorldSource, tint: Tint, at: [i32; 3], pos: [f64; 3], speed: [f64; 3], (id, meta, found): (u8, u8, u8)) -> Particle {
        let mut p = self.start(Kind::BlockCrumb, pos, speed);
        p.tile = info::tile(id, 0, meta, tint.fancy).index.into();
        // grass crumbs are plain dirt
        let color = if id == 2 { [255; 3] } else { tint.maps.block(w, id, found, at) };
        p.color = color.map(|c| 0.6 * (f32::from(c) / 255.0));
        p.size /= 2.0;
        p
    }

    /// A block falls to pieces. `found` is the metadata that the world had there at that moment. It gives the colour.
    pub fn block_broken(&mut self, w: &dyn WorldSource, tint: Tint, at: [i32; 3], (id, meta, found): (u8, u8, u8)) {
        if id == 0 {
            return;
        }
        const PIECES: i32 = 4;
        let corner = at.map(f64::from);
        for i in 0..PIECES.pow(3) {
            let step = [i / (PIECES * PIECES), i / PIECES % PIECES, i % PIECES];
            let pos: [f64; 3] = std::array::from_fn(|k| corner[k] + (f64::from(step[k]) + 0.5) / f64::from(PIECES));
            let speed = std::array::from_fn(|k| pos[k] - corner[k] - 0.5);
            self.crumbs.next_i32_bound(6);
            let p = self.crumb(w, tint, at, pos, speed, (id, meta, found));
            self.push(p);
        }
    }

    /// Crumbs from the face being dug.
    pub fn block_hit(&mut self, w: &dyn WorldSource, tint: Tint, at: [i32; 3], face: u8) {
        let c = cell(w, at[0], at[1], at[2]);
        if c.id == 0 {
            return;
        }
        const GAP: f32 = 0.1;
        let shape = w.selection_box(at[0], at[1], at[2]);
        let edge = |i: usize| (shape[i] - f64::from(at[i % 3])) as f32;
        let mut pos: [f64; 3] = std::array::from_fn(|i| {
            let (low, high) = (edge(i), edge(i + 3));
            f64::from(at[i]) + self.crumbs.next_f64() * f64::from(high - low - GAP * 2.0) + f64::from(GAP) + f64::from(low)
        });
        let axis = [1, 1, 2, 2, 0, 0][usize::from(face.min(5))];
        pos[axis] = if face % 2 == 0 {
            f64::from(at[axis]) + f64::from(edge(axis)) - f64::from(GAP)
        } else {
            f64::from(at[axis]) + f64::from(edge(axis + 3)) + f64::from(GAP)
        };
        let mut p = self.crumb(w, tint, at, pos, [0.0; 3], (c.id, c.meta, c.meta));
        let slow = f64::from(0.2f32);
        let rise = f64::from(0.1f32);
        p.speed = [p.speed[0] * slow, (p.speed[1] - rise) * slow + rise, p.speed[2] * slow];
        p.size *= 0.6;
        self.push(p);
    }

    pub fn tick(&mut self, w: &dyn WorldSource, viewer: [f64; 3]) {
        for layer in 0..self.layers.len() {
            let mut i = 0;
            while i < self.layers[layer].len() {
                let p = &mut self.layers[layer][i];
                let wish = p.step(w, &mut self.math);
                let (pos, dead) = (p.pos, p.dead);
                if let Some(pitch) = wish.fizz {
                    let pos = [pos[0], pos[1] - f64::from(HALF), pos[2]];
                    self.sounds.push(Sound { name: "random.fizz", pos, volume: 0.7, pitch });
                }
                if let Some((pos, speed)) = wish.smoke {
                    self.spawn("smoke", pos, speed, viewer);
                }
                if dead {
                    self.layers[layer].remove(i);
                } else {
                    i += 1;
                }
            }
        }
        for s in &mut self.specials {
            match s {
                Special::Footprint(f) => f.age += 1,
                Special::Pickup(p) => p.age += 1,
            }
        }
        self.specials.retain(|s| match s {
            Special::Footprint(f) => f.age < Self::FOOTPRINT_LIFE,
            Special::Pickup(p) => p.age < Pickup::FLIGHT,
        });
    }
    /// Sprites, crumbs and item pieces. Drawn unlit, after entities.
    pub fn draw(&mut self, c: &mut impl Canvas, w: &dyn WorldSource, eye: [f64; 3], facing: &Facing, partial: f32) {
        self.last_eye = eye;
        for (layer, texture) in self.layers.iter().zip(["particles.png", "terrain.png", "gui/items.png"]) {
            if layer.is_empty() {
                continue;
            }
            let mut verts = Vec::with_capacity(layer.len() * 6);
            layer.iter().for_each(|p| p.draw(&mut verts, w, eye, facing, partial));
            c.triangles(texture, &verts, &IDENTITY, &world_state());
        }
    }

    const FOOTPRINT_LIFE: i32 = 200;

    pub fn draw_footprints(&self, c: &mut impl Canvas, w: &dyn WorldSource, partial: f32) {
        let eye = self.last_eye;
        const HALF: f32 = 0.125;
        let mut verts = Vec::new();
        for s in &self.specials {
            let Special::Footprint(f) = s else { continue };
            let t = (f.age as f32 + partial) / Self::FOOTPRINT_LIFE as f32;
            let alpha = (2.0 - t * t * 2.0).min(1.0) * 0.2;
            let [x, y, z]: [f32; 3] = std::array::from_fn(|i| (f.pos[i] - eye[i]) as f32);
            let light = brightness(w, floor(f.pos[0]), floor(f.pos[1]), floor(f.pos[2]));
            push_quad(
                &mut verts,
                [[x - HALF, y, z + HALF], [x + HALF, y, z + HALF], [x + HALF, y, z - HALF], [x - HALF, y, z - HALF]],
                [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                quantize([light, light, light, alpha]),
            );
        }
        if !verts.is_empty() {
            c.triangles("misc/footprint.png", &verts, &IDENTITY, &blended(Blend::Alpha));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::source::{Climates, Source};
    use melon_core::world::World;

    /// Over a chunk that is not there, a particle has the darkest light of a server's world, and none at all in a
    /// world of our own.
    #[test]
    fn light_without_a_chunk() {
        let light = |remote, dimension| {
            let mut world = World::with_seed(7);
            world.set_dimension(dimension);
            world.remote = remote;
            let w = Source { world: &world, climates: &Climates::new(7) };
            Particle::new(Kind::Explode, [8.5, 70.0, 8.5], [0.0; 3], &mut JavaRandom::new(1), 2).light(&w, 0.0)
        };
        assert_eq!((light(true, 0), light(true, -1)), (0.05, 0.1));
        assert_eq!((light(false, 0), light(false, -1)), (0.0, 0.0));
    }

    /// On the edge of the last chunk that is there, the lava in it sets a particle alight only in a server's world.
    #[test]
    fn lava_beside_a_missing_chunk() {
        let fire = |remote| {
            let mut world = World::with_seed(7);
            world.put_chunk(melon_core::game::finished_chunk(7, 0, 0));
            world.set_block_raw(15, 120, 8, 11, 0);
            world.remote = remote;
            let w = Source { world: &world, climates: &Climates::new(7) };
            let mut p = Particle::new(Kind::Explode, [16.0, 120.5, 8.5], [0.0; 3], &mut JavaRandom::new(1), 2);
            p.burn(&w);
            p.fire
        };
        assert_eq!((fire(true), fire(false)), (1, -1));
    }
}
