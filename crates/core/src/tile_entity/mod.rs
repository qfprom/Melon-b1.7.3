//! Blocks with data of their own: containers, signs, spawners, jukeboxes, note blocks and moving piston blocks.
//!
//! `World::tile_entities` maps a position to one of these. The position itself is not stored here.

mod piston;
mod sign;

pub use piston::Piston;
pub use sign::{Sign, LINE_CHARS};
pub use crate::entity::spawner::MobSpawner;

use crate::container::{capped, Storage};
use crate::furnace::Furnace;
use crate::item::ItemStack;
use crate::java_random::JavaRandom;
use crate::world::World;

pub const CHEST_SLOTS: usize = 27;
pub const DISPENSER_SLOTS: usize = 9;

#[derive(Debug, Clone, PartialEq)]
pub enum TileEntity {
    Furnace(Furnace),
    Chest(Chest),
    Dispenser(Dispenser),
    Sign(Sign),
    MobSpawner(MobSpawner),
    /// `record` is an item ID, 0 when empty.
    Jukebox { record: i32 },
    /// `note` 0..=24; `powered` is not saved.
    Note { note: u8, powered: bool },
    /// A block on its way. The piston module ticks it.
    Piston(Piston),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chest { pub slots: [Option<ItemStack>; CHEST_SLOTS] }

impl Storage for Chest {
    fn len(&self) -> usize { CHEST_SLOTS }
    fn get(&self, slot: usize) -> Option<ItemStack> { self.slots[slot] }
    fn set(&mut self, slot: usize, stack: Option<ItemStack>) { self.slots[slot] = capped(stack); }
}

#[derive(Debug, Clone)]
pub struct Dispenser {
    pub slots: [Option<ItemStack>; DISPENSER_SLOTS],
    /// Picks the slot to fire from. Beta makes one per dispenser and does not save it.
    pub rand: JavaRandom,
}

impl Default for Dispenser {
    fn default() -> Self { Self { slots: Default::default(), rand: crate::entity::unseeded::new_random() } }
}
impl PartialEq for Dispenser { fn eq(&self, other: &Self) -> bool { self.slots == other.slots } }

impl Storage for Dispenser {
    fn len(&self) -> usize { DISPENSER_SLOTS }
    fn get(&self, slot: usize) -> Option<ItemStack> { self.slots[slot] }
    fn set(&mut self, slot: usize, stack: Option<ItemStack>) { self.slots[slot] = capped(stack); }
}

impl Dispenser {
    /// Take one item from a random filled slot. The game keeps a separate `Random` per dispenser.
    pub fn take_random(&mut self, rand: &mut JavaRandom) -> Option<ItemStack> {
        let mut chosen = None;
        let filled = (0..DISPENSER_SLOTS).filter(|&i| self.slots[i].is_some());
        // Filled slot number n replaces the choice with chance 1/n, so all are equally likely.
        for (n, slot) in filled.enumerate() {
            if rand.next_i32_bound(n as i32 + 1) == 0 { chosen = Some(slot); }
        }
        self.take(chosen?, 1)
    }
}

impl TileEntity {
    /// The tile entity a freshly placed block starts with.
    pub fn for_block(id: u8) -> Option<Self> {
        Some(match id {
            23 => Self::Dispenser(Dispenser::default()),
            25 => Self::Note { note: 0, powered: false },
            52 => Self::MobSpawner(MobSpawner::default()),
            54 => Self::Chest(Chest::default()),
            61 | 62 => Self::Furnace(Furnace::default()),
            63 | 68 => Self::Sign(Sign::default()),
            84 => Self::Jukebox { record: 0 },
            _ => return None,
        })
    }

    pub fn storage(&self) -> Option<&dyn Storage> {
        match self {
            Self::Furnace(f) => Some(f),
            Self::Chest(c) => Some(c),
            Self::Dispenser(d) => Some(d),
            _ => None,
        }
    }

    pub fn storage_mut(&mut self) -> Option<&mut dyn Storage> {
        match self {
            Self::Furnace(f) => Some(f),
            Self::Chest(c) => Some(c),
            Self::Dispenser(d) => Some(d),
            _ => None,
        }
    }

    /// Title of the container window, as in the network's open-window packet.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Furnace(_) => "Furnace",
            Self::Chest(_) => "Chest",
            Self::Dispenser(_) => "Trap",
            _ => "",
        }
    }

    /// One game tick. The world takes the tile entity out of its map while this runs and puts it back after,
    /// unless the block was replaced by something else.
    pub fn tick(&mut self, world: &mut World, x: i32, y: i32, z: i32) -> bool {
        match self {
            Self::Furnace(furnace) => {
                let step = furnace.step(world.remote);
                if let Some(lit) = step.lit {
                    let meta = world.block_meta(x, y, z);
                    world.set_block_id_notify(x, y, z, if lit { 62 } else { 61 });
                    // Placing the block turned it to face away from its neighbours; turn it back.
                    world.set_meta_notify(x, y, z, meta);
                }
                if step.changed {
                    world.touch_tile_entity(x, y, z);
                    world.events.push(crate::events::Event::TileEntityChanged { x, y, z });
                }
                step.lit.is_some()
            }
            Self::MobSpawner(spawner) => { spawner.tick(world, x, y, z); false }
            _ => false,
        }
    }
}
