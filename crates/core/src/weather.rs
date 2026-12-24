//! Day and night, rain, thunder and lightning.

use crate::events::Event;
use crate::java_random::JavaRandom;
use crate::math_helper::cos;
use crate::physics::Aabb;
use crate::world::{tables, World};
use std::f32::consts::PI;

pub const DAY_LENGTH: i64 = 24000;

/// Timers run down to zero, then the matching flag flips. A timer at zero gets a new random length.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Weather {
    pub raining: bool,
    pub rain_time: i32,
    pub thundering: bool,
    pub thunder_time: i32,
    /// How far rain and thunder have faded in, 0 to 1, now and one tick ago (for drawing).
    pub rain_strength: f32,
    pub prev_rain_strength: f32,
    pub thunder_strength: f32,
    pub prev_thunder_strength: f32,
    /// Ticks for which the sky flashes white. Lightning sets it, the client loop counts it down.
    pub flash: i32,
    /// Set by a strike and counted down each tick.
    pub since_strike: i32,
}

/// Run one timer. `on` is the longest random part of the active spell and `least` its minimum.
fn run_timer(rand: &mut JavaRandom, timer: &mut i32, active: &mut bool, on: i32, least: i32) {
    if *timer <= 0 {
        *timer = if *active { rand.next_i32_bound(on) + least } else { rand.next_i32_bound(168_000) + 12_000 };
    } else {
        *timer -= 1;
        if *timer == 0 { *active = !*active; }
    }
}

/// One tick of fading. The step is a double, so the float result is rounded as in Beta.
fn fade(value: f32, up: bool) -> f32 {
    let step = if up { 0.01f64 } else { -0.01 };
    ((value as f64 + step) as f32).clamp(0.0, 1.0)
}

impl Weather {
    pub fn tick(&mut self, rand: &mut JavaRandom) {
        if self.since_strike > 0 { self.since_strike -= 1; }
        run_timer(rand, &mut self.thunder_time, &mut self.thundering, 12_000, 3_600);
        run_timer(rand, &mut self.rain_time, &mut self.raining, 12_000, 12_000);
        self.prev_rain_strength = self.rain_strength;
        self.rain_strength = fade(self.rain_strength, self.raining);
        self.prev_thunder_strength = self.thunder_strength;
        self.thunder_strength = fade(self.thunder_strength, self.thundering);
    }

    /// Full strength at once if it was raining when the world was saved.
    pub fn resume(&mut self) {
        if self.raining {
            self.rain_strength = 1.0;
            if self.thundering { self.thunder_strength = 1.0; }
        }
    }

    /// Fair weather, as after sleeping.
    pub fn clear(&mut self) {
        (self.rain_time, self.raining, self.thunder_time, self.thundering) = (0, false, 0, false);
    }

    pub fn rain_at(&self, partial: f32) -> f32 {
        self.prev_rain_strength + (self.rain_strength - self.prev_rain_strength) * partial
    }

    /// Thunder counts only as far as it rains.
    pub fn thunder_at(&self, partial: f32) -> f32 {
        (self.prev_thunder_strength + (self.thunder_strength - self.prev_thunder_strength) * partial) * self.rain_at(partial)
    }

    pub fn is_raining(&self) -> bool { self.rain_at(1.0) as f64 > 0.2 }
    pub fn is_thundering(&self) -> bool { self.thunder_at(1.0) as f64 > 0.9 }
}

/// Where the sun stands, 0 at noon to 1, for a world time in the overworld. The path is a circle
/// bent a third of the way towards a cosine, which makes dawn and dusk linger.
pub fn overworld_sun(time: i64, partial: f32) -> f32 {
    let tick = (time % DAY_LENGTH) as i32;
    let mut turn = (tick as f32 + partial) / 24000.0 - 0.25;
    if turn < 0.0 { turn += 1.0; }
    if turn > 1.0 { turn -= 1.0; }
    let bent = 1.0 - (((turn as f64 * std::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
    turn + (bent - turn) / 3.0
}

/// Brightness drawn for each light level: 0 dark to 1 full. `floor` is what light level 0 still shows.
pub fn brightness_table(floor: f32) -> [f32; 16] {
    std::array::from_fn(|level| {
        let dark = 1.0 - level as f32 / 15.0;
        (1.0 - dark) / (dark * 3.0 + 1.0) * (1.0 - floor) + floor
    })
}

impl World {
    /// Sun position for this dimension: fixed in the Nether and in the sky dimension.
    pub fn sun_angle(&self, partial: f32) -> f32 {
        match self.dimension { -1 => 0.5, 1 => 0.0, _ => overworld_sun(self.time, partial) }
    }

    /// Daylight as drawn: 0 at night, 1 by day, before weather. `base` moves the curve.
    fn daylight(&self, partial: f32, base: f32) -> f32 {
        (cos(self.sun_angle(partial) * PI * 2.0) * 2.0 + base).clamp(0.0, 1.0)
    }

    /// How many levels sky light loses to night and weather: 0 to 11.
    pub fn compute_sky_darkening(&self, partial: f32) -> i32 {
        let dim = |light: f32, weather: f32| (light as f64 * (1.0 - (weather * 5.0) as f64 / 16.0)) as f32;
        // Written as Beta rounds it: darkness clamped first, then turned into light.
        let dark = (1.0 - (cos(self.sun_angle(partial) * PI * 2.0) * 2.0 + 0.5)).clamp(0.0, 1.0);
        let light = dim(dim(1.0 - dark, self.weather.rain_at(partial)), self.weather.thunder_at(partial));
        ((1.0 - light) * 11.0) as i32
    }

    /// By day monsters burn and beds refuse.
    pub fn is_day(&self) -> bool { self.sky_darkening < 4 }

    pub fn star_brightness(&self, partial: f32) -> f32 {
        let dark = (1.0 - (cos(self.sun_angle(partial) * PI * 2.0) * 2.0 + 0.75)).clamp(0.0, 1.0);
        dark * dark * 0.5
    }

    /// Sky colour for a player standing where the biome's clear sky is `clear`.
    pub fn sky_color(&self, clear: [f32; 3], partial: f32) -> [f32; 3] {
        let day = self.daylight(partial, 0.5);
        let mut c = clear.map(|v| v * day);
        c = grey(c, self.weather.rain_at(partial), 0.6, 0.75);
        c = grey(c, self.weather.thunder_at(partial), 0.2, 0.75);
        if self.weather.flash > 0 {
            let f = (self.weather.flash as f32 - partial).min(1.0) * 0.45;
            c = [c[0] * (1.0 - f) + 0.8 * f, c[1] * (1.0 - f) + 0.8 * f, c[2] * (1.0 - f) + f];
        }
        c
    }

    pub fn cloud_color(&self, partial: f32) -> [f32; 3] {
        let day = self.daylight(partial, 0.5);
        let c = grey([1.0; 3], self.weather.rain_at(partial), 0.6, 0.95);
        let c = [c[0] * (day * 0.9 + 0.1), c[1] * (day * 0.9 + 0.1), c[2] * (day * 0.85 + 0.15)];
        grey(c, self.weather.thunder_at(partial), 0.2, 0.95)
    }

    pub fn fog_color(&self, partial: f32) -> [f32; 3] {
        let day = self.daylight(partial, 0.5);
        let scale = [day * 0.94 + 0.06, day * 0.94 + 0.06, day * 0.91 + 0.09];
        let base = match self.dimension {
            -1 => return [0.2, 0.03, 0.03],
            1 => [128.0 / 255.0, 128.0 / 255.0, 160.0 / 255.0],
            _ => [0.752_941_2, 0.847_058_83, 1.0],
        };
        [base[0] * scale[0], base[1] * scale[1], base[2] * scale[2]]
    }

    /// Sunrise and sunset glow, red green blue alpha, or nothing outside those hours.
    pub fn sunrise_color(&self, partial: f32) -> Option<[f32; 4]> {
        if self.dimension == 1 { return None; }
        let height = cos(self.sun_angle(partial) * PI * 2.0);
        if !(-0.4..=0.4).contains(&height) { return None; }
        let t = height / 0.4 * 0.5 + 0.5;
        let a = 1.0 - (1.0 - crate::math_helper::sin(t * PI)) * 0.99;
        Some([t * 0.3 + 0.7, t * t * 0.7 + 0.2, 0.2, a * a])
    }

    /// First y rain or snow does not pass, or -1 for a column of air.
    pub fn rain_height(&self, x: i32, z: i32) -> i32 {
        (1..128).rev().find(|&y| {
            let id = self.block_id(x, y, z);
            tables::blocks_movement(id) || tables::is_liquid(id)
        }).map_or(-1, |y| y + 1)
    }

    /// Does rain (not snow) fall on this cell right now?
    pub fn is_rained_on(&self, x: i32, y: i32, z: i32) -> bool {
        if !self.weather.is_raining() || !self.can_see_sky(x, y, z) || self.rain_height(x, z) > y { return false; }
        let climate = self.climate(x, z);
        climate.rains && !climate.snows
    }

    /// A bolt strikes at this block: it exists for a few ticks, flashes the sky and starts fires.
    pub fn strike_lightning(&mut self, x: f64, y: f64, z: f64) {
        let id = self.take_entity_id();
        // Beta gives every entity a clock-seeded random of its own. Ours repeats for a given world.
        let mut rand = JavaRandom::new(self.time ^ (id as i64) << 32 ^ (x as i64) << 20 ^ z as i64);
        let shape = rand.next_long();
        let flashes = rand.next_i32_bound(3) + 1;
        let mut bolt = Bolt { id, x, y, z, shape, visible: 2, flashes, rand };
        if self.difficulty >= 2 {
            bolt.ignite(self, 0, 0, 0);
            for _ in 0..4 {
                let mut off = || bolt.rand.next_i32_bound(3) - 1;
                let (dx, dy, dz) = (off(), off(), off());
                bolt.ignite(self, dx, dy, dz);
            }
        }
        self.bolts.push(bolt);
        self.events.push(Event::Lightning { id, x, y, z });
    }

    pub(crate) fn tick_bolts(&mut self) {
        let mut bolts = std::mem::take(&mut self.bolts);
        bolts.retain_mut(|bolt| bolt.tick(self));
        bolts.append(&mut self.bolts);
        self.bolts = bolts;
    }
}

/// A lightning bolt. It is drawn while `visible` is at least 0 and may light up again.
#[derive(Debug, Clone)]
pub struct Bolt {
    pub id: i32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Seed of the drawn zigzag; it changes with each flash.
    pub shape: i64,
    pub visible: i32,
    flashes: i32,
    rand: JavaRandom,
}

impl Bolt {
    fn ignite(&self, world: &mut World, dx: i32, dy: i32, dz: i32) {
        let (x, y, z) = (self.x.floor() as i32, self.y.floor() as i32, self.z.floor() as i32);
        if !world.area_loaded(x - 10, y - 10, z - 10, x + 10, y + 10, z + 10) { return; }
        let (x, y, z) = (x + dx, y + dy, z + dz);
        if world.block_id(x, y, z) == 0 && crate::block::can_place_at(world, x, y, z, 51) {
            world.set_block_id_notify(x, y, z, 51);
        }
    }

    /// Returns false once the bolt is gone.
    fn tick(&mut self, world: &mut World) -> bool {
        if self.visible == 2 {
            let pitch = 0.8 + self.rand.next_f32() * 0.2;
            world.play_sound(self.x, self.y, self.z, "ambient.weather.thunder", 10000.0, pitch);
            let pitch = 0.5 + self.rand.next_f32() * 0.2;
            world.play_sound(self.x, self.y, self.z, "random.explode", 2.0, pitch);
        }
        let mut alive = true;
        self.visible -= 1;
        if self.visible < 0 {
            if self.flashes == 0 {
                alive = false;
            } else if self.visible < -self.rand.next_i32_bound(10) {
                self.flashes -= 1;
                self.visible = 1;
                self.shape = self.rand.next_long();
                self.ignite(world, 0, 0, 0);
            }
        }
        if self.visible >= 0 {
            let area = Aabb::new(self.x - 3.0, self.y - 3.0, self.z - 3.0, self.x + 3.0, self.y + 9.0, self.z + 3.0);
            for id in world.entities_in_aabb(&area) { crate::entity::struck_by_lightning(world, id); }
            world.weather.flash = 2;
        }
        alive
    }
}

/// Pull a colour towards a grey of `level` times its own brightness.
fn grey(c: [f32; 3], strength: f32, level: f32, most: f32) -> [f32; 3] {
    if strength <= 0.0 { return c; }
    let tone = (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11) * level;
    let keep = 1.0 - strength * most;
    c.map(|v| v * keep + tone * (1.0 - keep))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_flips_its_flag_when_it_runs_out() {
        let mut w = Weather { rain_time: 1, thunder_time: 100, ..Default::default() };
        let mut rand = JavaRandom::new(42);
        w.tick(&mut rand);
        assert!(w.raining && w.rain_time == 0 && !w.thundering);
        w.tick(&mut rand);
        assert!((12_000..24_000).contains(&w.rain_time));
        assert!(w.rain_strength > 0.019 && w.rain_strength < 0.021);
    }

    #[test]
    fn noon_is_bright_and_midnight_dark() {
        let mut w = World::new();
        w.time = 6000;
        assert_eq!(w.compute_sky_darkening(1.0), 0);
        w.time = 18000;
        assert_eq!(w.compute_sky_darkening(1.0), 11);
    }
}
