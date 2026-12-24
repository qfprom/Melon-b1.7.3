//! Events of the core's world as the shell plays and draws them.

use crate::plug::{PickedUp, WorldEvent};
use melon_core::events::Event;

/// `None` for what only servers care about.
pub fn convert(event: Event) -> Option<WorldEvent> {
    Some(match event {
        // Beta plays these two at the ear, whatever the position says.
        Event::Sound { name: name @ ("portal.trigger" | "portal.travel"), pitch, .. } => {
            WorldEvent::Interface { name: name.into(), pitch }
        }
        Event::Sound { name, x, y, z, volume, pitch } => WorldEvent::Sound { name: name.into(), x, y, z, volume, pitch },
        Event::Record { name, x, y, z } => WorldEvent::Record { name: name.map(Into::into), x, y, z },
        Event::Particle { name, x, y, z, vx, vy, vz } => {
            WorldEvent::Particle { name: name.into(), pos: [x, y, z], motion: [vx, vy, vz] }
        }
        Event::Aux { kind, x, y, z, data, .. } => WorldEvent::Effect { id: kind, x, y, z, data },
        Event::BlockChanged { x, y, z } => WorldEvent::BlockChanged { x, y, z },
        Event::AreaDirty { x0, y0, z0, x1, y1, z1 } => WorldEvent::AreaChanged { min: [x0, y0, z0], max: [x1, y1, z1] },
        Event::ChunkLoaded { cx, cz } | Event::ChunkUnloaded { cx, cz } => {
            let (x, z) = (cx.wrapping_mul(16), cz.wrapping_mul(16));
            WorldEvent::AreaChanged { min: [x, 0, z], max: [x + 15, 127, z + 15] }
        }
        Event::PickedUp { id, by, kind, at, motion, turn, .. } => WorldEvent::PickedUp(PickedUp { id, by, kind: *kind, at, motion, turn }),
        Event::Chat { text } => WorldEvent::Translated(text),
        Event::SaveFailed { error } => WorldEvent::Chat(format!("\u{a7}cThe world could not be saved: {error}")),
        Event::SaveConflict => WorldEvent::SaveConflict,
        // The tint follows the light level by itself, and the rest is for servers to pass on.
        Event::SkyDarkeningChanged | Event::BlockAction { .. } | Event::EntityAdded { .. } | Event::EntityRemoved { .. } => return None,
        Event::EntityStatus { .. } | Event::EntityAnimation { .. } | Event::Lightning { .. } | Event::RainChanged { .. } => return None,
        Event::TileEntityChanged { .. } | Event::Exploded(_) => return None,
    })
}
