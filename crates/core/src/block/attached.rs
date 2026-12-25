//! Blocks that hang on a neighbour: torch, ladder, signs.
use super::glue;
use super::ids::*;
use super::plants::uproot;
use super::pos::{EAST, NORTH, SIDES, SOUTH, UP, WEST};
use super::Behavior;
use crate::world::World;
use crate::BlockPos;

pub struct Torch;

/// Side the torch leans on, by metadata 1..=4.
const TORCH_WALLS: [u8; 4] = [WEST, EAST, NORTH, SOUTH];

/// First wall or floor that can hold a torch, as metadata.
fn torch_support(w: &World, p: BlockPos) -> Option<u8> {
    let wall = TORCH_WALLS.iter().position(|&s| w.solid_cube_at(p.side(s))).map(|i| i as u8 + 1);
    wall.or_else(|| glue::is_torch_floor(w, p.down()).then_some(5))
}

/// Remove the torch if nothing at all can hold it. True if it is still there.
fn torch_holds(w: &mut World, p: BlockPos, id: u8) -> bool {
    let holds = w.look(|w| torch_support(w, p)).is_some();
    if !holds { uproot(w, p, id); }
    holds
}

/// Torch rules, shared with the redstone torch.
impl Behavior for Torch {
    fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool { torch_support(w, p).is_some() }
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) {
        if let Some(meta) = w.look(|w| torch_support(w, p)) { w.put_meta(p, meta); }
        torch_holds(w, p, id);
    }
    fn on_placed_on_face(&self, w: &mut World, p: BlockPos, _: u8, face: u8) {
        let holds = w.look(|w| match face {
            UP => glue::is_torch_floor(w, p.down()),
            NORTH..=EAST => w.solid_cube_at(p.side(super::pos::opposite(face))),
            _ => false,
        });
        let meta = if holds { 6 - face } else { w.meta_at(p) };
        w.put_meta(p, meta);
    }
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        if w.meta_at(p) == 0 { self.on_placed(w, p, id); }
    }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) {
        if !torch_holds(w, p, id) { return; }
        // All four walls are looked at, whichever holds the torch, because looking makes missing chunks.
        let walls = w.look(|w| TORCH_WALLS.map(|s| w.solid_cube_at(p.side(s))));
        let lost = match w.meta_at(p) {
            m @ 1..=4 => !walls[m as usize - 1],
            5 => !glue::is_torch_floor(w, p.down()),
            _ => false,
        };
        if lost { uproot(w, p, id); }
    }
    fn random_display_tick(&self, w: &mut World, p: BlockPos, _: u8) {
        let (x, y, z) = flame_position(p, w.meta_at(p), [0.0; 3]);
        w.spawn_particle("smoke", x, y, z, 0.0, 0.0, 0.0);
        w.spawn_particle("flame", x, y, z, 0.0, 0.0, 0.0);
    }
}

/// Tip of a torch: the middle of the block, or up and towards the wall it hangs on. `jitter` moves the middle, and so is
/// added first: the order shows in the last bit.
pub fn flame_position(p: BlockPos, meta: u8, jitter: [f64; 3]) -> (f64, f64, f64) {
    let x = (p.x as f32 + 0.5f32) as f64 + jitter[0];
    let y = (p.y as f32 + 0.7f32) as f64 + jitter[1];
    let z = (p.z as f32 + 0.5f32) as f64 + jitter[2];
    let (up, out) = (0.22f32 as f64, 0.27f32 as f64);
    match meta {
        1 => (x - out, y + up, z),
        2 => (x + out, y + up, z),
        3 => (x, y + up, z - out),
        4 => (x, y + up, z + out),
        _ => (x, y, z),
    }
}

/// Ladder metadata is the face it was placed on; the wall is on the other side.
pub struct Ladder;
impl Behavior for Ladder {
    fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool { SIDES.iter().any(|&s| w.solid_cube_at(p.side(s))) }
    fn on_placed_on_face(&self, w: &mut World, p: BlockPos, _: u8, face: u8) {
        let meta = w.look(|w| (NORTH..=EAST).fold(w.meta_at(p), |meta, f| {
            if (meta == 0 || face == f) && w.solid_cube_at(p.side(super::pos::opposite(f))) { f } else { meta }
        }));
        w.put_meta(p, meta);
    }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) {
        let meta = w.meta_at(p);
        let holds = (NORTH..=EAST).contains(&meta) && w.look(|w| w.solid_cube_at(p.side(super::pos::opposite(meta))));
        if !holds { uproot(w, p, id); }
    }
}

pub struct Sign;
impl Behavior for Sign {
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { glue::add_tile_entity(w, p, id) }
    fn on_removed(&self, w: &mut World, p: BlockPos, _: u8) { glue::remove_tile_entity(w, p) }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) {
        let meta = w.meta_at(p);
        let support = match (id, meta) {
            (SIGN_POST, _) => Some(p.down()),
            (_, NORTH..=EAST) => Some(p.side(super::pos::opposite(meta))),
            _ => None,
        };
        if !support.is_some_and(|q| w.look(|w| w.material_at(q).is_solid())) { uproot(w, p, id); }
    }
}
