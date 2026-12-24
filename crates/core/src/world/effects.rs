//! Numbered effects: a sound or smoke named by a code, such as the creak of a door.
//!
//! In Beta the world only passes the number on. A server sends it to its players; the client's renderer
//! answers at once, and three of its answers draw from the world's own random. So in single player a door
//! or dispenser moves every later random result of that tick, and on a server it does not.

use super::World;
use crate::entity::unseeded;
use crate::events::Event;

/// A door or trapdoor moves.
pub const DOOR: i32 = 1003;
/// A fire is put out by hand.
pub const FIRE_OUT: i32 = 1004;
/// Smoke from a dispenser. The data is the side it faces, as a cell of a 3x3 grid.
pub const SMOKE: i32 = 2000;

impl World {
    /// Something with a numbered effect happens.
    pub fn play_aux(&mut self, kind: i32, x: i32, y: i32, z: i32, data: i32) { self.effect(None, kind, x, y, z, data); }

    /// [`play_aux`](Self::play_aux) for something entity `except` already heard and saw locally.
    pub fn play_aux_except(&mut self, except: i32, kind: i32, x: i32, y: i32, z: i32, data: i32) {
        self.effect(Some(except), kind, x, y, z, data);
    }

    fn effect(&mut self, except: Option<i32>, kind: i32, x: i32, y: i32, z: i32, data: i32) {
        let middle = [x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5];
        match kind {
            DOOR if self.played_here => {
                let name = if unseeded::math_random() < 0.5 { "random.door_open" } else { "random.door_close" };
                let pitch = self.rand.next_f32() * 0.1 + 0.9;
                self.play_sound(middle[0], middle[1], middle[2], name, 1.0, pitch);
            }
            FIRE_OUT if self.played_here => {
                let [x, y, z] = [x, y, z].map(|v| (v as f32 + 0.5) as f64);
                let spread = self.rand.next_f32() - self.rand.next_f32();
                self.play_sound(x, y, z, "random.fizz", 0.5, 2.6 + spread * 0.8);
            }
            SMOKE if self.played_here => self.blow_smoke(x, y, z, data),
            _ => self.events.push(Event::Aux { except, kind, x, y, z, data }),
        }
    }

    /// Ten puffs out of the side a dispenser faces. The slit lets them spread sideways and up.
    fn blow_smoke(&mut self, x: i32, y: i32, z: i32, side: i32) {
        let (dx, dz) = ((side % 3 - 1) as f64, (side / 3 % 3 - 1) as f64);
        let (x, y, z) = (x as f64 + dx * 0.6 + 0.5, y as f64 + 0.5, z as f64 + dz * 0.6 + 0.5);
        for _ in 0..10 {
            let r = &mut self.rand;
            let speed = r.next_f64() * 0.2 + 0.01;
            let px = x + dx * 0.01 + (r.next_f64() - 0.5) * dz * 0.5;
            let py = y + (r.next_f64() - 0.5) * 0.5;
            let pz = z + dz * 0.01 + (r.next_f64() - 0.5) * dx * 0.5;
            let vx = dx * speed + r.next_gaussian() * 0.01;
            let vy = -0.03 + r.next_gaussian() * 0.01;
            let vz = dz * speed + r.next_gaussian() * 0.01;
            self.spawn_particle("smoke", px, py, pz, vx, vy, vz);
        }
    }
}
