//! Old names for block properties, kept for code that has not moved to [`crate::block`] yet.
use crate::block;

#[derive(Debug, Clone, Copy)]
pub struct BlockDef { pub id: u8, pub name: &'static str, pub hardness: f32, pub solid: bool, pub opaque: bool, pub drop_id: u16 }

pub fn def(id: u8) -> BlockDef {
    let b = block::info(id);
    BlockDef {
        id, name: b.name, hardness: b.hardness, solid: is_solid(id), opaque: block::is_opaque_cube(id),
        drop_id: usual_drop(id),
    }
}

/// Do entities collide with the block's material?
pub fn is_solid(id: u8) -> bool { block::info(id).material.blocks_movement() }

/// Item a block drops most of the time, 0 for none. Use [`block::drop_items`] for real drops.
fn usual_drop(id: u8) -> u16 {
    let mut rand = crate::java_random::JavaRandom::new(1);
    if block::drops::count(id, 0, &mut rand) == 0 { return 0; }
    block::drops::item(id, 0, &mut rand).map_or(0, |i| i as u16)
}
