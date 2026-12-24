//! Beta 1.7.3 large oak: a bare trunk with branches that each end in a ball of leaves.

use crate::java_random::JavaRandom;
use crate::populate::GenWorld;

const LOG: u8 = 17;
const LEAVES: u8 = 18;
/// Leaf ball height in generated terrain, also the free height each ball needs.
const BALL_HEIGHT: i32 = 5;
/// The same for a tree grown from a sapling.
// SWARM-STUB (agent 1): added by the blocks agent; saplings leave Beta's default of 4.
pub const SAPLING_BALL_HEIGHT: i32 = 4;
const MIN_HEIGHT: i32 = 6;

type Pos = [i32; 3];

struct Branch {
    end: Pos,
    /// Height at which the branch leaves the trunk.
    trunk_y: i32,
}

pub fn generate<W: GenWorld + ?Sized>(world: &mut W, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    generate_with(world, rand, x, y, z, BALL_HEIGHT)
}

pub fn generate_with<W: GenWorld + ?Sized>(world: &mut W, rand: &mut JavaRandom, x: i32, y: i32, z: i32, ball: i32) -> bool {
    // The tree draws one value from the caller and then runs on its own sequence.
    let mut rand = JavaRandom::new(rand.next_long());
    let base = [x, y, z];
    let mut height = 5 + rand.next_i32_bound(12);
    if !matches!(world.block_id(x, y - 1, z), 2 | 3) {
        return false;
    }
    if let Some(free) = obstruction(world, base, [x, y + height - 1, z]) {
        if free < MIN_HEIGHT {
            return false;
        }
        height = free;
    }

    let trunk_height = ((height as f64 * 0.618) as i32).min(height - 1);
    let branches = plan_branches(world, &mut rand, base, height, y + trunk_height, ball);
    for b in &branches {
        leaf_ball(world, b.end, ball);
    }
    line(world, base, [x, y + trunk_height, z], LOG);
    for b in &branches {
        if (b.trunk_y - y) as f64 >= height as f64 * 0.2 {
            line(world, [x, b.trunk_y, z], b.end, LOG);
        }
    }
    true
}

fn plan_branches<W: GenWorld + ?Sized>(world: &mut W, rand: &mut JavaRandom, base: Pos, height: i32, trunk_top: i32, ball: i32) -> Vec<Branch> {
    let [x, y, z] = base;
    let density = height as f64 / 13.0;
    let per_layer = ((1.382 + density * density) as i32).max(1);
    let top = height - ball;
    let mut branches = vec![Branch { end: [x, y + top, z], trunk_y: trunk_top }];
    // The layer counter starts one above the height used for placement, as in Beta.
    for layer in (0..=top).rev() {
        let by = y + layer - 1;
        let Some(radius) = crown_radius(height, layer) else { continue };
        for _ in 0..per_layer {
            let reach = radius as f64 * (rand.next_f32() as f64 + 0.328);
            let angle = rand.next_f32() as f64 * 2.0 * 3.14159;
            let bx = (reach * angle.sin() + x as f64 + 0.5).floor() as i32;
            let bz = (reach * angle.cos() + z as f64 + 0.5).floor() as i32;
            let end = [bx, by, bz];
            if obstruction(world, end, [bx, by + ball, bz]).is_some() {
                continue;
            }
            let (dx, dz) = ((x - bx) as f64, (z - bz) as f64);
            let drop = (dx * dx + dz * dz).sqrt() * 0.381;
            let joint = by as f64 - drop;
            let trunk_y = if joint > trunk_top as f64 { trunk_top } else { joint as i32 };
            if obstruction(world, [x, trunk_y, z], end).is_none() {
                branches.push(Branch { end, trunk_y });
            }
        }
    }
    branches
}

/// Horizontal reach of the crown at `layer`, or `None` below the crown.
fn crown_radius(height: i32, layer: i32) -> Option<f32> {
    if (layer as f64) < height as f64 * 0.3 {
        return None;
    }
    let half = height as f32 / 2.0;
    let off = half - layer as f32;
    let radius = if off == 0.0 {
        half
    } else if off.abs() >= half {
        0.0
    } else {
        (half as f64 * half as f64 - off as f64 * off as f64).sqrt() as f32
    };
    Some(radius * 0.5)
}

fn leaf_ball<W: GenWorld + ?Sized>(world: &mut W, [x, y, z]: Pos, ball: i32) {
    for layer in 0..ball {
        let radius = if layer == 0 || layer == ball - 1 { 2.0f64 } else { 3.0 };
        let r = (radius + 0.618) as i32;
        for dx in -r..=r {
            for dz in -r..=r {
                let (ax, az) = (dx.abs() as f64 + 0.5, dz.abs() as f64 + 0.5);
                if (ax * ax + az * az).sqrt() > radius {
                    continue;
                }
                if matches!(world.block_id(x + dx, y + layer, z + dz), 0 | LEAVES) {
                    world.place(x + dx, y + layer, z + dz, LEAVES);
                }
            }
        }
    }
}

/// Longest axis of a line and the slopes of all axes along it. Ties go to the earlier axis.
struct Stepper {
    main: usize,
    delta: i32,
    slope: [f64; 3],
}

impl Stepper {
    fn new(from: Pos, to: Pos) -> Self {
        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let mut main = 0;
        for i in 1..3 {
            if d[i].abs() > d[main].abs() {
                main = i;
            }
        }
        let slope = d.map(|v| v as f64 / d[main] as f64);
        Self { main, delta: d[main], slope }
    }

    fn steps(&self) -> impl Iterator<Item = i32> {
        let sign = self.delta.signum();
        (0..=self.delta.abs()).map(move |i| i * sign)
    }

    fn at(&self, from: Pos, step: i32, bias: f64) -> Pos {
        let mut p = from;
        for i in 0..3 {
            p[i] = if i == self.main { from[i] + step } else { (from[i] as f64 + step as f64 * self.slope[i] + bias).floor() as i32 };
        }
        p
    }
}

fn line<W: GenWorld + ?Sized>(world: &mut W, from: Pos, to: Pos, id: u8) {
    let s = Stepper::new(from, to);
    if s.delta == 0 {
        return;
    }
    for step in s.steps() {
        let [x, y, z] = s.at(from, step, 0.5);
        world.place(x, y, z, id);
    }
}

/// Distance to the first block that is neither air nor leaves, if there is one on the line.
fn obstruction<W: GenWorld + ?Sized>(world: &mut W, from: Pos, to: Pos) -> Option<i32> {
    let s = Stepper::new(from, to);
    if s.delta == 0 {
        return None;
    }
    s.steps()
        .find(|&step| {
            let [x, y, z] = s.at(from, step, 0.0);
            !matches!(world.block_id(x, y, z), 0 | LEAVES)
        })
        .map(i32::abs)
}
