//! Textures Beta computes every tick: fluids, fire, the portal, the compass and the clock.
//!
//! Each writes one 16x16 tile (or a 2x2 block of tiles) into a texture sheet.

use super::jar::Image;
use super::util::sin;
use melon_core::java_random::JavaRandom;
use std::f32::consts::PI;

const SIDE: usize = 16;
const TEXELS: usize = SIDE * SIDE;
type Pixels = [[u8; 4]; TEXELS];

const WATER: u8 = 205;
const LAVA: u8 = 237;
const PORTAL: u8 = 14;
const FIRE: u8 = 31;
const COMPASS: u8 = 54;
const CLOCK: u8 = 70;

/// `(int)` cast followed by a byte cast.
fn byte(v: f32) -> u8 {
    v as i32 as u8
}

/// A grid of cells that wraps around at its edges, with heat welling up at random spots.
struct Liquid {
    level: [f32; TEXELS],
    next: [f32; TEXELS],
    heat: [f32; TEXELS],
    surge: [f32; TEXELS],
    ticks: usize,
}

impl Default for Liquid {
    fn default() -> Self {
        let zero = [0.0; TEXELS];
        Self { level: zero, next: zero, heat: zero, surge: zero, ticks: 0 }
    }
}

fn wrap(x: i32, y: i32) -> usize {
    ((x & 15) + (y & 15) * 16) as usize
}

impl Liquid {
    fn water(&mut self, flowing: bool, math: &mut JavaRandom) {
        self.ticks += 1;
        // still water blurs sideways, flowing water downwards
        let (spread, cooling, chance) = if flowing { (3.2, 0.3, 0.2) } else { (3.3, 0.1, 0.05) };
        for x in 0..16 {
            for y in 0..16 {
                let near = if flowing {
                    [wrap(x, y - 2), wrap(x, y - 1), wrap(x, y)]
                } else {
                    [wrap(x - 1, y), wrap(x, y), wrap(x + 1, y)]
                };
                let sum = near.iter().fold(0.0, |s, &i| s + self.level[i]);
                let i = wrap(x, y);
                self.next[i] = sum / spread + self.heat[i] * 0.8;
            }
        }
        for x in 0..16 {
            for y in 0..16 {
                let i = wrap(x, y);
                self.heat[i] = (self.heat[i] + self.surge[i] * 0.05).max(0.0);
                self.surge[i] -= cooling;
                if math.next_f64() < chance {
                    self.surge[i] = 0.5;
                }
            }
        }
        std::mem::swap(&mut self.level, &mut self.next);
    }

    fn lava(&mut self, math: &mut JavaRandom) {
        self.ticks += 1;
        let wave = |v: i32| (sin(v as f32 * PI * 2.0 / 16.0) * 1.2) as i32;
        for x in 0..16 {
            for y in 0..16 {
                let (dx, dy) = (wave(y), wave(x));
                let mut sum = 0.0;
                for nx in x - 1..=x + 1 {
                    for ny in y - 1..=y + 1 {
                        sum += self.level[wrap(nx + dx, ny + dy)];
                    }
                }
                let heat = self.heat[wrap(x, y)]
                    + self.heat[wrap(x + 1, y)]
                    + self.heat[wrap(x + 1, y + 1)]
                    + self.heat[wrap(x, y + 1)];
                let i = wrap(x, y);
                self.next[i] = sum / 10.0 + heat / 4.0 * 0.8;
                // later cells of this pass already see the new heat
                self.heat[i] = (self.heat[i] + self.surge[i] * 0.01).max(0.0);
                self.surge[i] -= 0.06;
                if math.next_f64() < 0.005 {
                    self.surge[i] = 1.5;
                }
            }
        }
        std::mem::swap(&mut self.level, &mut self.next);
    }

    /// Levels shifted down by `rows`, for textures that flow.
    fn pixels(&self, rows: usize, shade: impl Fn(f32) -> [u8; 4]) -> Pixels {
        std::array::from_fn(|i| shade(self.level[i.wrapping_sub(rows * SIDE) & 0xff]))
    }
}

fn water_shade(level: f32) -> [u8; 4] {
    let v = level.clamp(0.0, 1.0);
    let v = v * v;
    [byte(32.0 + v * 32.0), byte(50.0 + v * 64.0), 255, byte(146.0 + v * 50.0)]
}

fn lava_shade(level: f32) -> [u8; 4] {
    let v = (level * 2.0).clamp(0.0, 1.0);
    [byte(v * 100.0 + 155.0), byte(v * v * 255.0), byte(v * v * v * v * 128.0), 255]
}

/// Heat rising from random embers in the hidden rows below the tile.
struct Fire {
    level: [f32; Self::CELLS],
}

impl Fire {
    const ROWS: usize = 20;
    const CELLS: usize = SIDE * Self::ROWS;

    fn tick(&mut self, math: &mut JavaRandom) {
        let mut next = [0.0; Self::CELLS];
        for x in 0..SIDE as i32 {
            for y in 0..Self::ROWS as i32 {
                let below = (y + 1) % Self::ROWS as i32;
                let mut sum = self.level[(x + below * 16) as usize] * 18.0;
                for nx in x - 1..=x + 1 {
                    for ny in y..=y + 1 {
                        if (0..SIDE as i32).contains(&nx) && ny < Self::ROWS as i32 {
                            sum += self.level[(nx + ny * 16) as usize];
                        }
                    }
                }
                const WEIGHT: f32 = 18.0 + 6.0;
                next[(x + y * 16) as usize] = if y == Self::ROWS as i32 - 1 {
                    let ember = math.next_f64() * math.next_f64() * math.next_f64() * 4.0;
                    (ember + math.next_f64() * f64::from(0.1f32) + f64::from(0.2f32)) as f32
                } else {
                    sum / (WEIGHT * 1.06)
                };
            }
        }
        self.level = next;
    }

    fn pixels(&self) -> Pixels {
        std::array::from_fn(|i| {
            let v = (self.level[i] * 1.8).clamp(0.0, 1.0);
            let white = (1..10).fold(v, |p, _| p * v);
            [byte(v * 155.0 + 100.0), byte(v * v * 255.0), byte(white * 255.0), if v < 0.5 { 0 } else { 255 }]
        })
    }
}

/// All 32 frames of the portal: two spirals turning against each other, with fixed noise.
fn portal_frames() -> Vec<Pixels> {
    const FRAMES: usize = 32;
    let mut noise = JavaRandom::new(100);
    // distance to a spiral's centre, wrapped to -1..1
    let wrapped = |v: i32, center: f32| {
        let d = (v as f32 - center) / 16.0 * 2.0;
        if d < -1.0 {
            d + 2.0
        } else if d >= 1.0 {
            d - 2.0
        } else {
            d
        }
    };
    (0..FRAMES)
        .map(|frame| {
            let mut out = [[0; 4]; TEXELS];
            for x in 0..16 {
                for y in 0..16 {
                    let mut v = 0.0;
                    for arm in 0..2i32 {
                        let center = (arm * 8) as f32;
                        let (dx, dy) = (wrapped(x, center), wrapped(y, center));
                        let d2 = dx * dx + dy * dy;
                        let turn = frame as f32 / FRAMES as f32 * PI * 2.0 - d2 * 10.0 + (arm * 2) as f32;
                        let angle = f64::from(dy).atan2(f64::from(dx)) as f32 + turn * (arm * 2 - 1) as f32;
                        v += (sin(angle) + 1.0) / 2.0 / (d2 + 1.0) * 0.5;
                    }
                    v += noise.next_f32() * 0.1;
                    let bright = byte(v * 100.0 + 155.0);
                    out[wrap(x, y)] = [byte(v * v * 200.0 + 55.0), byte(v * v * v * v * 255.0), bright, bright];
                }
            }
            out
        })
        .collect()
}

/// A dial that swings towards its target and overshoots.
#[derive(Default)]
struct Needle {
    angle: f64,
    speed: f64,
}

impl Needle {
    fn chase(&mut self, target: f64) {
        use std::f64::consts::PI;
        let mut off = target - self.angle;
        while off < -PI {
            off += PI * 2.0;
        }
        while off >= PI {
            off -= PI * 2.0;
        }
        self.speed += off.clamp(-1.0, 1.0) * 0.1;
        self.speed *= 0.8;
        self.angle += self.speed;
    }
}

fn icon(sheet: &Image, index: u8) -> Pixels {
    let (cx, cy) = (usize::from(index % 16) * SIDE, usize::from(index / 16) * SIDE);
    std::array::from_fn(|i| {
        let at = ((cy + i / SIDE) * sheet.width as usize + cx + i % SIDE) * 4;
        sheet.rgba.get(at..at + 4).map_or([0; 4], |p| [p[0], p[1], p[2], p[3]])
    })
}

/// What compass and clock point at.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Bearings {
    pub player: [f64; 3],
    pub yaw: f32,
    pub spawn: [i32; 3],
    pub sun_angle: f32,
    pub nether: bool,
}

/// One finished tile: texture, tile index, how many tiles wide and high it is repeated, pixels.
pub struct Update {
    pub texture: &'static str,
    pub tile: u8,
    pub repeat: u32,
    pub pixels: Image,
}

pub struct Animated {
    math: JavaRandom,
    lava: Liquid,
    lava_flow: Liquid,
    water: Liquid,
    water_flow: Liquid,
    fires: [Fire; 2],
    portal: Vec<Pixels>,
    frame: usize,
    compass_face: Pixels,
    compass: Needle,
    clock_face: Pixels,
    clock_dial: Pixels,
    clock: Needle,
}

impl Animated {
    /// `items` and `dial` come from the game's own resources, not from a texture pack: Beta never asks the pack.
    pub fn new(seed: i64, items: &Image, dial: &Image) -> Self {
        Self {
            math: JavaRandom::new(seed),
            lava: Liquid::default(),
            lava_flow: Liquid::default(),
            water: Liquid::default(),
            water_flow: Liquid::default(),
            fires: [0, 1].map(|_| Fire { level: [0.0; Fire::CELLS] }),
            portal: portal_frames(),
            frame: 0,
            compass_face: icon(items, COMPASS),
            compass: Needle::default(),
            clock_face: icon(items, CLOCK),
            clock_dial: icon(dial, 0),
            clock: Needle::default(),
        }
    }

    /// One tick. `bearings` is missing while no world is loaded.
    pub fn tick(&mut self, bearings: Option<&Bearings>) -> Vec<Update> {
        const TERRAIN: &str = "terrain.png";
        const ITEMS: &str = "gui/items.png";
        let mut out = Vec::with_capacity(9);
        let mut put = |texture, tile, repeat, pixels: Pixels| {
            let pixels = Image { width: 16, height: 16, rgba: pixels.concat() };
            out.push(Update { texture, tile, repeat, pixels });
        };
        self.lava.lava(&mut self.math);
        put(TERRAIN, LAVA, 1, self.lava.pixels(0, lava_shade));
        self.water.water(false, &mut self.math);
        put(TERRAIN, WATER, 1, self.water.pixels(0, water_shade));
        self.frame += 1;
        put(TERRAIN, PORTAL, 1, self.portal[self.frame % self.portal.len()]);
        put(ITEMS, COMPASS, 1, self.compass(bearings));
        put(ITEMS, CLOCK, 1, self.clock(bearings));
        self.water_flow.water(true, &mut self.math);
        put(TERRAIN, WATER + 1, 2, self.water_flow.pixels(self.water_flow.ticks, water_shade));
        self.lava_flow.lava(&mut self.math);
        put(TERRAIN, LAVA + 1, 2, self.lava_flow.pixels(self.lava_flow.ticks / 3, lava_shade));
        for (i, fire) in self.fires.iter_mut().enumerate() {
            fire.tick(&mut self.math);
            put(TERRAIN, FIRE + 16 * i as u8, 1, fire.pixels());
        }
        out
    }

    fn compass(&mut self, bearings: Option<&Bearings>) -> Pixels {
        use std::f64::consts::PI;
        let target = bearings.map_or(0.0, |b| {
            if b.nether {
                return self.math.next_f64() * f64::from(std::f32::consts::PI) * 2.0;
            }
            let (dx, dz) = (f64::from(b.spawn[0]) - b.player[0], f64::from(b.spawn[2]) - b.player[2]);
            f64::from(b.yaw - 90.0) * PI / 180.0 - dz.atan2(dx)
        });
        self.compass.chase(target);
        let (s, c) = self.compass.angle.sin_cos();
        let mut out = self.compass_face;
        let mut dot = |x: f64, y: f64, color: [u8; 4]| out[(7.5 + y) as usize * SIDE + (8.5 + x) as usize] = color;
        for i in -4..=4 {
            let d = f64::from(i);
            dot(c * d * 0.3, -(s * d * 0.3 * 0.5), [100, 100, 100, 255]);
        }
        for i in -8..=16 {
            let d = f64::from(i);
            dot(s * d * 0.3, c * d * 0.3 * 0.5, if i >= 0 { [255, 20, 20, 255] } else { [100, 100, 100, 255] });
        }
        out
    }

    fn clock(&mut self, bearings: Option<&Bearings>) -> Pixels {
        let target = bearings.map_or(0.0, |b| {
            if b.nether {
                self.math.next_f64() * f64::from(std::f32::consts::PI) * 2.0
            } else {
                f64::from(-b.sun_angle * std::f32::consts::PI * 2.0)
            }
        });
        self.clock.chase(target);
        let (s, c) = self.clock.angle.sin_cos();
        std::array::from_fn(|i| {
            let [r, g, b, a] = self.clock_face[i];
            // the dial shows through where the icon is pure purple
            if r != b || g != 0 || b == 0 {
                return [r, g, b, a];
            }
            let x = -((i % SIDE) as f64 / 15.0 - 0.5);
            let y = (i / SIDE) as f64 / 15.0 - 0.5;
            let u = ((x * c + y * s + 0.5) * 16.0) as i32;
            let v = ((y * c - x * s + 0.5) * 16.0) as i32;
            let [dr, dg, db, da] = self.clock_dial[wrap(u, v)];
            let dim = |v: u8| (u32::from(v) * u32::from(r) / 255) as u8;
            [dim(dr), dim(dg), dim(db), da]
        })
    }
}
