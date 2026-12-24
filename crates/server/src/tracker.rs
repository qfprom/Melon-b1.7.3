//! Tells players about the entities around them: spawn, movement, velocity, equipment and removal.

use melon_core::net::entity::{angle_floor, fixed, EntityKind, EntityView, Tracking};
use melon_core::net::wire::{MetaValue, WireItem};
use melon_core::packets::Packet;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// A player who may see entities.
#[derive(Clone, Copy)]
pub struct Watcher {
    pub id: i32,
    pub pos: [f64; 3],
}

/// Packets with the player that gets them.
pub type Outbox = Vec<(i32, Packet)>;

struct Tracked {
    rules: Tracking,
    is_player: bool,
    /// The spawn packet carries the watched values.
    has_values: bool,
    /// State that the viewers know.
    at: [i32; 3],
    yaw: i32,
    pitch: i32,
    motion: [f64; 3],
    seen: EntityView,
    /// Place where the viewers were last worked out.
    checked_at: [f64; 3],
    age: u32,
    since_teleport: u32,
    viewers: BTreeSet<i32>,
}

/// Entities of one dimension.
#[derive(Default)]
pub struct Tracker {
    entities: BTreeMap<i32, Tracked>,
}

fn distance_squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

fn equipment_packet(id: i32, slot: usize, item: Option<WireItem>) -> Packet {
    let (item_id, damage) = item.map_or((-1, 0), |i| (i.id, i.damage));
    Packet::EntityEquipment { entity_id: id, slot: slot as i16, item_id, damage }
}

impl Tracked {
    fn new(view: &EntityView) -> Self {
        let is_mob = matches!(view.kind, EntityKind::Mob(_));
        Self {
            rules: view.kind.tracking(),
            is_player: matches!(view.kind, EntityKind::Player { .. }),
            has_values: is_mob,
            at: view.pos.map(fixed),
            yaw: angle_floor(view.yaw),
            pitch: angle_floor(view.pitch),
            motion: view.motion,
            seen: EntityView {
                // Only mobs bring their values along when they appear.
                metadata: if is_mob { view.metadata.clone() } else { vec![(0, MetaValue::Byte(0))] },
                ..view.clone()
            },
            checked_at: view.pos,
            age: 0,
            since_teleport: 0,
            viewers: BTreeSet::new(),
        }
    }

    fn check_viewer(&mut self, view: &EntityView, watcher: &Watcher, limit: i32, out: &mut Outbox) {
        if watcher.id == view.id {
            return;
        }
        let range = self.rules.range.min(limit) as f64;
        let near = [0, 2].iter().all(|&i| (watcher.pos[i] - self.at[i] as f64 / 32.0).abs() <= range);
        if !near {
            if self.viewers.remove(&watcher.id) {
                out.push((watcher.id, Packet::DestroyEntity { entity_id: view.id }));
            }
        } else if self.viewers.insert(watcher.id) {
            // The viewer starts from the state that the other viewers have, so that relative moves fit.
            let known = EntityView { pos: self.at.map(|v| v as f64 / 32.0), ..view.clone() };
            out.push((watcher.id, known.spawn_packet()));
            // The spawn packet of a mob holds its values. For the others, tell what is not as at the start.
            let is_plain = |v: &(u8, MetaValue)| *v == (0, MetaValue::Byte(0));
            if !self.has_values && !self.seen.metadata.iter().all(is_plain) {
                out.push((watcher.id, Packet::EntityMetadata { entity_id: view.id, metadata: self.seen.metadata.clone() }));
            }
            if self.rules.velocity {
                out.push((watcher.id, view.velocity_packet()));
            }
            if self.is_player || view.equipment.iter().any(Option::is_some) {
                out.extend((0..5).map(|slot| (watcher.id, equipment_packet(view.id, slot, view.equipment[slot]))));
            }
            if let Some((x, y, z)) = view.bed {
                out.push((watcher.id, Packet::UseBed { entity_id: view.id, in_bed: 0, x, y: y as i8, z }));
            }
        }
    }

    fn report_movement(&mut self, view: &EntityView) -> Vec<Packet> {
        let entity_id = view.id;
        let at = view.pos.map(fixed);
        let (yaw, pitch) = (angle_floor(view.yaw), angle_floor(view.pitch));
        let delta: [i32; 3] = std::array::from_fn(|i| at[i].wrapping_sub(self.at[i]));
        // The original tests the position here and not the step, so nearly every report counts as a move.
        let moved = at.iter().any(|v| v.unsigned_abs() >= 8);
        let turned = yaw.abs_diff(self.yaw) >= 8 || pitch.abs_diff(self.pitch) >= 8;
        let [dx, dy, dz] = delta.map(|v| v as i8);
        let mut out = Vec::new();
        let short = delta.iter().all(|v| (-128..128).contains(v));
        if !short || self.since_teleport > 400 {
            self.since_teleport = 0;
            let [x, y, z] = at;
            out.push(Packet::EntityTeleport { entity_id, x, y, z, yaw: yaw as i8, pitch: pitch as i8 });
        } else if moved && turned {
            out.push(Packet::EntityMoveLook { entity_id, dx, dy, dz, yaw: yaw as i8, pitch: pitch as i8 });
        } else if moved {
            out.push(Packet::EntityMove { entity_id, dx, dy, dz });
        } else if turned {
            out.push(Packet::EntityLook { entity_id, yaw: yaw as i8, pitch: pitch as i8 });
        }
        if self.rules.velocity {
            let change = distance_squared(view.motion, self.motion);
            if change > 0.02 * 0.02 || change > 0.0 && view.motion == [0.0; 3] {
                self.motion = view.motion;
                out.insert(0, view.velocity_packet());
            }
        }
        if moved || !short {
            self.at = at;
        }
        if turned || !short {
            (self.yaw, self.pitch) = (yaw, pitch);
        }
        out
    }
}

impl Tracker {
    /// One tick. `views` holds every entity of the dimension, `limit` is the reach of the view distance in blocks.
    pub fn update(&mut self, views: &[EntityView], watchers: &[Watcher], limit: i32, out: &mut Outbox) {
        let alive: HashSet<i32> = views.iter().map(|v| v.id).collect();
        let gone: Vec<i32> = self.entities.keys().filter(|id| !alive.contains(id)).copied().collect();
        gone.into_iter().for_each(|id| self.remove(id, out));

        // Players who moved far enough look at everything again.
        let mut refresh = HashSet::new();
        let mut fresh = HashSet::new();
        for view in views {
            let mut is_new = false;
            let tracked = self.entities.entry(view.id).or_insert_with(|| {
                is_new = true;
                Tracked::new(view)
            });
            if is_new || distance_squared(view.pos, tracked.checked_at) > 16.0 {
                tracked.checked_at = view.pos;
                fresh.insert(view.id);
                if tracked.is_player {
                    refresh.insert(view.id);
                }
            }
        }
        let watcher_ids: HashSet<i32> = watchers.iter().map(|w| w.id).collect();
        for view in views {
            let Some(tracked) = self.entities.get_mut(&view.id) else { continue };
            tracked.viewers.retain(|id| watcher_ids.contains(id));
            for watcher in watchers {
                if fresh.contains(&view.id) || refresh.contains(&watcher.id) {
                    tracked.check_viewer(view, watcher, limit, out);
                }
            }
            tracked.since_teleport += 1;
            tracked.age += 1;
            let mut news = Vec::new();
            let mut news_with_self = Vec::new();
            if tracked.age % tracked.rules.interval == 0 {
                news = tracked.report_movement(view);
                let known = &tracked.seen.metadata;
                let metadata: Vec<_> = view.metadata.iter().filter(|value| !known.contains(value)).cloned().collect();
                if !metadata.is_empty() {
                    news_with_self.push(Packet::EntityMetadata { entity_id: view.id, metadata });
                    tracked.seen.metadata.clone_from(&view.metadata);
                }
            }
            for slot in 0..5 {
                let known = tracked.seen.equipment[slot];
                if known.map(|i| (i.id, i.damage)) != view.equipment[slot].map(|i| (i.id, i.damage)) {
                    news.push(equipment_packet(view.id, slot, view.equipment[slot]));
                }
            }
            tracked.seen.equipment = view.equipment;
            if view.knocked {
                news_with_self.push(view.velocity_packet());
            }
            let viewers = &tracked.viewers;
            out.extend(news.iter().flat_map(|p| viewers.iter().map(move |id| (*id, p.clone()))));
            let own = watcher_ids.get(&view.id);
            out.extend(news_with_self.iter().flat_map(|p| viewers.iter().chain(own).map(move |id| (*id, p.clone()))));
        }
    }

    /// Forget an entity and take it away from its viewers. A player also loses sight of the others.
    ///
    /// The player is told about that. The game's client handles a second spawn under a living ID badly: the older
    /// entity waits in a queue and comes back as a ghost once the newer one is destroyed.
    pub fn remove(&mut self, id: i32, out: &mut Outbox) {
        if let Some(tracked) = self.entities.remove(&id) {
            out.extend(tracked.viewers.iter().map(|viewer| (*viewer, Packet::DestroyEntity { entity_id: id })));
        }
        for (other, tracked) in &mut self.entities {
            if tracked.viewers.remove(&id) {
                out.push((id, Packet::DestroyEntity { entity_id: *other }));
            }
        }
    }

    /// Send to everyone who sees the entity.
    pub fn send(&self, id: i32, packet: Packet, out: &mut Outbox) {
        if let Some(tracked) = self.entities.get(&id) {
            out.extend(tracked.viewers.iter().map(|viewer| (*viewer, packet.clone())));
        }
    }

    pub fn send_with_self(&self, id: i32, packet: Packet, out: &mut Outbox) {
        self.send(id, packet.clone(), out);
        out.push((id, packet));
    }

    #[cfg(test)]
    fn viewers(&self) -> BTreeMap<i32, Vec<i32>> {
        self.entities.iter().map(|(id, t)| (*id, t.viewers.iter().copied().collect())).collect()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn view(id: i32, kind: EntityKind, x: f64) -> EntityView {
        EntityView {
            id, kind, pos: [x, 64.0, 0.0], motion: [0.0; 3], yaw: 0.0, pitch: 0.0, metadata: vec![],
            equipment: [None; 5], bed: None, knocked: false,
        }
    }

    /// A client that follows the packets ends within a step of the real position.
    #[test]
    fn viewer_follows_and_loses_an_item() {
        let mut tracker = Tracker::default();
        let mut item = view(9, EntityKind::Item(WireItem::new(4, 1, 0)), 0.0);
        let player = view(1, EntityKind::Player { name: "A".into() }, 0.0);
        let mut known: Option<[i32; 3]> = None;
        for tick in 0..2000 {
            item.pos[0] += if tick % 100 == 50 { 6.0 } else { 0.03 };
            let mut out = Vec::new();
            let watcher = Watcher { id: 1, pos: player.pos };
            tracker.update(&[player.clone(), item.clone()], &[watcher], 144, &mut out);
            for (to, packet) in out {
                assert_eq!(to, 1);
                match packet {
                    Packet::SpawnItem { x, y, z, .. } => known = Some([x, y, z]),
                    Packet::EntityMove { dx, dy, dz, .. } => {
                        let k = known.as_mut().expect("spawned");
                        for (k, d) in k.iter_mut().zip([dx, dy, dz]) { *k += d as i32 }
                    }
                    Packet::EntityTeleport { x, y, z, .. } => known = Some([x, y, z]),
                    Packet::DestroyEntity { .. } => known = None,
                    _ => {}
                }
            }
            if let (Some(k), 19) = (known, tick % 20) {
                assert!((k[0] as f64 / 32.0 - item.pos[0]).abs() < 0.04, "tick {tick}");
            }
        }
        assert!(item.pos[0] > 64.0);
        assert_eq!(known, None);
        assert_eq!(tracker.viewers()[&9], Vec::<i32>::new());
    }
}
