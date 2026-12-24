//! Day and night, rain, thunder and lightning.

use crate::dimension::colors::SkyState;
use crate::events::Event;
use crate::java_random::JavaRandom;
use crate::physics::Aabb;
use crate::world::{tables, World};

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

impl World {
    /// What sky colours and darkness depend on right now. Pass it to the methods of [`World::rules`].
    pub fn sky_state(&self, partial: f32) -> SkyState {
        SkyState {
            time: self.time, partial, rain: self.weather.rain_at(partial),
            thunder: self.weather.thunder_at(partial), flash: self.weather.flash,
        }
    }

    /// Sun position, 0 at noon to 1. Fixed where there is no day.
    pub fn sun_angle(&self, partial: f32) -> f32 { self.rules().celestial_angle(self.time, partial) }

    /// How many levels sky light loses to night and weather: 0 to 11.
    pub fn compute_sky_darkening(&self, partial: f32) -> i32 {
        self.rules().sky_light_loss(&self.sky_state(partial)) as i32
    }

    /// By day monsters burn and beds refuse.
    pub fn is_day(&self) -> bool { self.sky_darkening < 4 }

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
