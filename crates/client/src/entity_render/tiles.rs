//! Block entities with their own drawing: signs, mob spawners and blocks moved by pistons.

use super::canvas::{Canvas, Paint};
use super::item::TERRAIN;
use super::living::{draw_model, Living};
use super::part::parts;
use super::tables::SIGN;
use super::{Font, Span, View};
use crate::render::batch::{Blend, Vertex};

/// Beta skips block entities further than this from the viewer.
pub const DRAW_DISTANCE: f64 = 64.0;

fn relative(pos: [i32; 3], view: &View) -> [f32; 3] {
    std::array::from_fn(|i| (pos[i] as f64 - view.camera[i]) as f32)
}

#[derive(Clone, Debug, Default)]
pub struct Sign {
    pub pos: [i32; 3],
    pub meta: i32,
    /// On a post (block 63) rather than on a wall (68).
    pub post: bool,
    pub lines: [String; 4],
    /// The line being typed, shown between arrows.
    pub editing: Option<usize>,
    pub light: f32,
}

pub fn sign(c: &mut Canvas, view: &View, font: &Font, s: &Sign) {
    const SIZE: f32 = 2.0 / 3.0;
    let at = relative(s.pos, view);
    c.scoped(|c| {
        c.paint = Paint::default();
        c.grey(s.light);
        c.translate(at[0] + 0.5, at[1] + 0.75 * SIZE, at[2] + 0.5);
        if s.post {
            c.turn_y(-((s.meta * 360) as f32 / 16.0));
        } else {
            c.turn_y(match s.meta {
                2 => -180.0,
                4 => -90.0,
                5 => 90.0,
                _ => 0.0,
            });
            c.translate(0.0, -0.3125, -0.4375);
        }
        c.texture("item/sign.png");
        c.push();
        c.scale(SIZE, -SIZE, -SIZE);
        for part in &parts(SIGN)[..if s.post { 2 } else { 1 }] {
            part.draw(c);
        }
        c.pop();
        let pixel = 0.016_666_668 * SIZE;
        c.translate(0.0, 0.5 * SIZE, 0.07 * SIZE);
        c.scale(pixel, -pixel, pixel);
        c.paint.depth_write = false;
        for (i, line) in s.lines.iter().enumerate() {
            let typed = format!("> {line} <");
            let text = if s.editing == Some(i) { &typed } else { line };
            font.draw_in_world(c, text, -font.width(text) / 2, i as i32 * 10 - 20, 0, [0.0, 0.0, -pixel]);
        }
    });
}

/// The small mob turning inside a spawner. `mob` is a freshly made entity at the origin facing yaw 0.
pub fn spawner(c: &mut Canvas, view: &View, pos: [i32; 3], spin: Span<f64>, light: f32, mob: &Living) {
    let at = relative(pos, view);
    c.scoped(|c| {
        c.translate(at[0] + 0.5, at[1], at[2] + 0.5);
        c.translate(0.0, 0.4, 0.0);
        c.turn_y(spin.at(view.partial) as f32 * 10.0);
        c.turn_x(-30.0);
        c.translate(0.0, -0.4, 0.0);
        c.scale_all(0.4375);
        draw_model(c, view, mob, light);
    });
}

/// A block in the shape the world mesher draws it, with every face present.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MovingShape {
    Block,
    /// A piston head (block 34) with a full or half length arm.
    Head { long_arm: bool, sticky: bool },
    /// A piston base drawn as extended, without its head.
    OpenBase,
}

/// Implemented by the world mesher. Vertices are relative to the block's corner and already lit.
pub trait BlockMesher {
    fn mesh(&self, pos: [i32; 3], id: i32, meta: i32, shape: MovingShape) -> Vec<Vertex>;
}

/// A block in transit (block 36).
#[derive(Copy, Clone, Debug, Default)]
pub struct MovingPiston {
    pub pos: [i32; 3],
    pub id: i32,
    pub meta: i32,
    /// Side the piston faces, 0 to 5: down, up, north, south, west, east.
    pub facing: usize,
    pub extending: bool,
    /// This entity is the piston itself, so it draws the head as well.
    pub is_piston: bool,
    pub progress: Span<f32>,
}

pub fn moving_piston(c: &mut Canvas, view: &View, mesher: &dyn BlockMesher, p: &MovingPiston) {
    const STEP: [[f32; 3]; 6] = [[0.0, -1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
    const HEAD: i32 = 34;
    const STICKY_PISTON: i32 = 29;
    let progress = p.progress.at(view.partial.min(1.0));
    if progress >= 1.0 || p.id == 0 {
        return;
    }
    let travel = if p.extending { progress - 1.0 } else { 1.0 - progress };
    let at = relative(p.pos, view);
    let moved: [f32; 3] = std::array::from_fn(|i| at[i] + STEP[p.facing][i] * travel);
    let short = progress < 0.5;
    c.scoped(|c| {
        c.paint = Paint { lit: false, cull: false, blend: Blend::Alpha, ..Paint::default() };
        c.texture(TERRAIN);
        let mut put = |offset: [f32; 3], id: i32, shape: MovingShape| c.triangles(&mesher.mesh(p.pos, id, p.meta, shape), offset);
        if p.id == HEAD && short {
            put(moved, HEAD, MovingShape::Head { long_arm: false, sticky: p.meta & 8 != 0 });
        } else if p.is_piston && !p.extending {
            put(moved, HEAD, MovingShape::Head { long_arm: short, sticky: p.id == STICKY_PISTON });
            put(at, p.id, MovingShape::OpenBase);
        } else if p.id == HEAD {
            put(moved, HEAD, MovingShape::Head { long_arm: true, sticky: p.meta & 8 != 0 });
        } else {
            put(moved, p.id, MovingShape::Block);
        }
    });
}
