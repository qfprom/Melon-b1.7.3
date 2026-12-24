//! Position helpers and the position-based world access the block rules use.
use crate::world::World;
use crate::BlockPos;

/// Faces and directions, numbered as Beta does: 0 down, 1 up, 2 north (-z), 3 south (+z), 4 west (-x), 5 east (+x).
pub const FACE_OFFSETS: [(i32, i32, i32); 6] = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];
pub const DOWN: u8 = 0;
pub const UP: u8 = 1;
pub const NORTH: u8 = 2;
pub const SOUTH: u8 = 3;
pub const WEST: u8 = 4;
pub const EAST: u8 = 5;
/// The four horizontal faces in the order Beta usually checks them: west, east, north, south.
pub const SIDES: [u8; 4] = [WEST, EAST, NORTH, SOUTH];

pub const fn opposite(face: u8) -> u8 { face ^ 1 }

impl BlockPos {
    pub const fn offset(self, dx: i32, dy: i32, dz: i32) -> Self { Self::new(self.x + dx, self.y + dy, self.z + dz) }
    pub const fn up(self) -> Self { self.offset(0, 1, 0) }
    pub const fn down(self) -> Self { self.offset(0, -1, 0) }
    /// The neighbour on the given face.
    pub const fn side(self, face: u8) -> Self {
        let (dx, dy, dz) = FACE_OFFSETS[face as usize];
        self.offset(dx, dy, dz)
    }
}

impl World {
    pub fn id_at(&self, p: BlockPos) -> u8 { self.block_id(p.x, p.y, p.z) }
    pub fn meta_at(&self, p: BlockPos) -> u8 { self.block_meta(p.x, p.y, p.z) }
    pub fn material_at(&self, p: BlockPos) -> super::Material { super::info(self.id_at(p)).material }
    /// Is this an opaque-material full cube, the kind torches and levers can hang on?
    pub fn solid_cube_at(&self, p: BlockPos) -> bool { super::info(self.id_at(p)).solid_cube() }

    /// Store a block with metadata 0 and notify. Nothing happens if the same ID is already there.
    pub fn put_id(&mut self, p: BlockPos, id: u8) -> bool {
        self.id_at(p) != id && self.set_block_notify(p.x, p.y, p.z, id, 0)
    }
    pub fn put(&mut self, p: BlockPos, id: u8, meta: u8) -> bool { self.set_block_notify(p.x, p.y, p.z, id, meta) }
    pub fn clear(&mut self, p: BlockPos) -> bool { self.put_id(p, 0) }
    pub fn put_meta(&mut self, p: BlockPos, meta: u8) { self.set_meta_notify(p.x, p.y, p.z, meta) }
    pub fn tick_later(&mut self, p: BlockPos, id: u8, delay: i32) { self.schedule_tick(p.x, p.y, p.z, id, delay) }
    pub(crate) fn loaded_around(&self, p: BlockPos, r: i32) -> bool {
        self.area_loaded(p.x - r, p.y - r, p.z - r, p.x + r, p.y + r, p.z + r)
    }
}
