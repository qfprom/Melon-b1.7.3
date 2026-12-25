//! Entities and tile entities inside the world: adding, finding, ticking, removing.

use super::{tables, World};
use crate::entity::objects::projectile::shot_by;
use crate::block::pistons;
use crate::entity::{Entity, EntityKind, PlayerData};
use crate::events::Event;
use crate::physics::Aabb;
use crate::tile_entity::TileEntity;
use crate::unwind::finally;

/// Entities stand still unless chunks this many blocks around them are loaded.
const ACTIVE_MARGIN: i32 = 32;

pub(super) fn distance_sq(e: &Entity, x: f64, y: f64, z: f64) -> f64 {
    let (dx, dy, dz) = (e.x - x, e.y - y, e.z - z);
    dx * dx + dy * dy + dz * dz
}

fn layer(y: f64) -> i32 { (y / 16.0).floor() as i32 }

/// Whether an entity holds on to another: as its target, as what it looks at, or as who sent it off.
fn knows(e: &Entity, id: i32) -> bool {
    let ghast = match &e.kind { EntityKind::Ghast(g) => g.target, _ => None };
    [e.living.target, e.living.look_target, ghast, shot_by(e)].contains(&Some(id))
}

impl World {
    pub fn take_entity_id(&mut self) -> i32 {
        self.next_entity_id += 1;
        self.next_entity_id - 1
    }

    /// Give out IDs from here on. The worlds of a server share one range.
    pub fn number_entities_from(&mut self, id: i32) { self.next_entity_id = self.next_entity_id.max(id); }

    /// Add an entity and return its ID, or -1 if its chunk is not loaded (players always enter, and the
    /// chunk is made for them).
    /// An ID of 0 asks the world to pick one.
    pub fn spawn_entity(&mut self, mut e: Entity) -> i32 {
        let (cx, cz) = ((e.x / 16.0).floor() as i32, (e.z / 16.0).floor() as i32);
        if e.id == 0 && (e.is_player() || self.counts_as_loaded(cx, cz)) { e.id = self.take_entity_id(); }
        self.spawn_numbered(e)
    }

    /// Add an entity that has its number from a server, where the first one is 0. Otherwise like
    /// [`World::spawn_entity`].
    pub fn spawn_numbered(&mut self, e: Entity) -> i32 {
        let (cx, cz) = ((e.x / 16.0).floor() as i32, (e.z / 16.0).floor() as i32);
        if !e.is_player() && !self.counts_as_loaded(cx, cz) { return -1; }
        self.next_entity_id = self.next_entity_id.max(e.id + 1);
        // A player brings his chunk with him. What lives there is in the list before he is.
        if !self.remote && !self.has_chunk(cx, cz) { self.load_chunk(cx, cz); }
        self.list_entity(e, cx, cz)
    }

    /// Add what a save holds in this chunk. As in Beta it belongs to this chunk until its next turn, even if it
    /// stands in the next one, which may not be loaded. IDs go by the order in the save, places in the list by height.
    pub(super) fn add_saved_entities(&mut self, cx: i32, cz: i32, mut entities: Vec<Entity>) {
        for e in &mut entities {
            if e.id == 0 { e.id = self.take_entity_id(); }
            self.next_entity_id = self.next_entity_id.max(e.id + 1);
        }
        entities.sort_by_key(|e| layer(e.y).clamp(0, 7));
        for e in entities { self.list_entity(e, cx, cz); }
    }

    fn list_entity(&mut self, e: Entity, cx: i32, cz: i32) -> i32 {
        self.departed.retain(|p| p.id != e.id);
        let id = e.id;
        self.enter_section(id, cx, layer(e.y), cz);
        self.entity_index.insert(id, self.entities.len());
        self.entities.push(e);
        self.events.push(Event::EntityAdded { id });
        id
    }

    /// Put an entity of a server back that left by itself or with its chunk. It goes on at once, while a new one
    /// in a missing chunk sits out its first tick.
    pub fn bring_back(&mut self, e: Entity) {
        let home = ((e.x / 16.0).floor() as i32, layer(e.y), (e.z / 16.0).floor() as i32);
        let id = self.spawn_numbered(e);
        self.entity_home.entry(id).or_insert(home);
    }

    /// Will this entity do something in the next [`World::update_entities`]? A new one in a missing chunk will not.
    pub fn has_turn(&self, id: i32) -> bool {
        self.entity_home.contains_key(&id) && self.entity(id).is_some_and(|e| !e.dead)
    }

    fn index_of(&self, id: i32) -> Option<usize> {
        match self.entity_index.get(&id) {
            Some(&i) if self.entities.get(i).is_some_and(|e| e.id == id) => Some(i),
            _ => self.entities.iter().position(|e| e.id == id),
        }
    }

    pub fn entity(&self, id: i32) -> Option<&Entity> { self.index_of(id).map(|i| &self.entities[i]) }
    pub fn entity_mut(&mut self, id: i32) -> Option<&mut Entity> { self.index_of(id).map(|i| &mut self.entities[i]) }

    /// An entity, or one that left but still matters: a dead player who is waiting to respawn, or whoever
    /// shot something that is still around.
    pub fn entity_or_departed(&self, id: i32) -> Option<&Entity> { self.entity(id).or_else(|| self.departed.iter().find(|e| e.id == id)) }

    /// Everyone who plays in this world, the dead included until they respawn.
    pub fn players(&self) -> impl Iterator<Item = &Entity> {
        self.entities.iter().chain(&self.departed).filter(|e| matches!(&e.kind, EntityKind::Player(p) if !p.gone))
    }

    /// A player who is in the world, or whose dead body has left it.
    pub fn player_or_departed_mut(&mut self, id: i32) -> Option<&mut PlayerData> {
        let e = match self.index_of(id) {
            Some(i) => &mut self.entities[i],
            None => self.departed.iter_mut().find(|e| e.id == id)?,
        };
        match &mut e.kind { EntityKind::Player(p) => Some(p), _ => None }
    }

    /// Mark an entity for removal. It leaves the list at its next turn, as in Beta. A player stops counting as
    /// one at once.
    pub fn remove_entity(&mut self, id: i32) {
        if let Some(r) = self.entity(id).and_then(|e| e.rider) { self.with_entity(r, |r, world| r.mount(world, None)); }
        self.with_entity(id, |e, world| if e.vehicle.is_some() { e.mount(world, None) });
        if let Some(e) = self.entities.iter_mut().chain(&mut self.departed).find(|e| e.id == id) {
            e.dead = true;
            if e.is_player() { e.player_mut().gone = true; }
        }
    }

    /// Drop every entity that is marked dead, without ticking anything (used on respawn).
    pub fn sweep_dead_entities(&mut self) {
        let dead: Vec<i32> = self.entities.iter().filter(|e| e.dead).map(|e| e.id).collect();
        for id in dead { self.forget_entity(id); }
    }

    /// Take an entity out at once.
    pub fn forget_entity(&mut self, id: i32) -> Option<Entity> {
        self.leave_section(id);
        let e = self.entities.remove(self.index_of(id)?);
        self.entity_index.remove(&id);
        self.events.push(Event::EntityRemoved { id });
        let still_flying = |id: i32| self.entities.iter().any(|p| shot_by(p) == Some(id));
        if e.is_player() && e.dead || still_flying(id) { self.departed.push(e.clone()); }
        if e.is_player() || shot_by(&e).is_some() {
            self.departed.retain(|d| match &d.kind {
                // The body of somebody who plays on in a new one goes once nothing asks for it any more.
                EntityKind::Player(p) if d.dead => !p.gone || !p.stats.is_empty() || self.entities.iter().any(|e| knows(e, d.id)),
                _ => still_flying(d.id),
            });
        }
        Some(e)
    }

    /// Run `f` with the entity lifted out of the world, so it can use both. A stand-in with the same
    /// ID, position and box stays behind. When something makes the stand-in get off its vehicle, or takes
    /// away its rider, the entity follows as soon as it is back. Nothing else that happens to a stand-in is
    /// passed on, so whatever may reach everybody around goes through [`World::once_all_are_back`].
    pub fn with_entity<R>(&mut self, id: i32, f: impl FnOnce(&mut Entity, &mut World) -> R) -> Option<R> {
        let i = self.index_of(id)?;
        let real = &self.entities[i];
        if real.kind == EntityKind::None {
            debug_assert!(false, "entity {id} is already lifted out of the world");
            return None;
        }
        let stand_in = Entity {
            id, x: real.x, y: real.y, z: real.z, width: real.width, height: real.height, y_offset: real.y_offset,
            aabb: real.aabb, rider: real.rider, vehicle: real.vehicle, ..Entity::default()
        };
        let seats = (stand_in.rider, stand_in.vehicle);
        let mut e = std::mem::replace(&mut self.entities[i], stand_in);
        self.lifted += 1;
        // The player must not get lost when the game fails, because the world is saved after that.
        let out = finally(&mut (&mut *self, &mut e), |(world, e)| f(e, world), |(world, e)| {
            world.lifted -= 1;
            world.follow_stand_in(e, seats);
            if let Some(i) = world.index_of(id) { std::mem::swap(&mut world.entities[i], *e); }
        });
        while self.lifted == 0 && !self.afterwards.is_empty() { self.afterwards.remove(0)(self); }
        Some(out)
    }

    /// Run `f` when no entity is lifted out of the world any more, which may be now.
    pub fn once_all_are_back(&mut self, f: impl FnOnce(&mut World) + Send + Sync + 'static) {
        if self.lifted == 0 { f(self) } else { self.afterwards.push(Box::new(f)) }
    }

    /// Pass on what happened to the stand-in of a lifted entity since it had this `(rider, vehicle)`: it died,
    /// was thrown out of its vehicle, or lost its rider. Done by itself at the end of [`World::with_entity`].
    pub fn follow_stand_in(&self, e: &mut Entity, (rider, vehicle): (Option<i32>, Option<i32>)) {
        let Some(left) = self.entity(e.id) else { return };
        e.dead |= left.dead;
        if left.rider != rider && e.rider == rider { e.rider = left.rider; }
        if left.vehicle != vehicle && e.vehicle == vehicle {
            e.vehicle = left.vehicle;
            e.set_position(left.x, left.y, left.z);
        }
    }

    // --- where entities are ---

    fn enter_section(&mut self, id: i32, cx: i32, layer: i32, cz: i32) {
        if let Some(c) = self.chunks.edit(&(cx, cz)) {
            let layer = layer.clamp(0, 7);
            c.sections[layer as usize].push(id);
            c.had_entities = true;
            self.entity_home.insert(id, (cx, layer, cz));
        }
    }

    fn leave_section(&mut self, id: i32) {
        let Some((cx, layer, cz)) = self.entity_home.remove(&id) else { return; };
        if let Some(c) = self.chunks.edit(&(cx, cz)) {
            let list = &mut c.sections[layer as usize];
            if let Some(i) = list.iter().position(|&e| e == id) { list.remove(i); }
        }
    }

    /// IDs of the entities whose box touches `area`, in Beta's order: chunk by chunk, layer by layer.
    pub fn entities_in_aabb(&self, area: &Aabb) -> Vec<i32> {
        let chunk = |v: f64| (v / 16.0).floor() as i32;
        let layers = chunk(area.min_y - 2.0).max(0)..=chunk(area.max_y + 2.0).min(7);
        let mut out = Vec::new();
        for cx in chunk(area.min_x - 2.0)..=chunk(area.max_x + 2.0) {
            for cz in chunk(area.min_z - 2.0)..=chunk(area.max_z + 2.0) {
                let Some(c) = self.chunks.get(&(cx, cz)) else { continue; };
                for layer in layers.clone() {
                    out.extend(c.sections[layer as usize].iter().copied()
                        .filter(|&id| self.entity(id).is_some_and(|e| e.bounding_box().intersects(area))));
                }
            }
        }
        out
    }

    pub fn entities_in_aabb_except(&self, area: &Aabb, except: i32) -> Vec<i32> {
        let mut found = self.entities_in_aabb(area);
        found.retain(|&id| id != except);
        found
    }

    /// May a block be placed over this box, or does a living thing stand in it?
    pub fn is_free_of_entities(&self, area: &Aabb) -> bool {
        self.entities_in_aabb(area).into_iter().filter_map(|id| self.entity(id)).all(|e| e.dead || !e.blocks_building())
    }

    /// ID of the player nearest to a point, no further than `range` (negative: any distance).
    pub fn closest_player(&self, x: f64, y: f64, z: f64, range: f64) -> Option<i32> {
        let mut best: Option<(f64, i32)> = None;
        for p in self.players() {
            let d = distance_sq(p, x, y, z);
            if (range < 0.0 || d < range * range) && best.is_none_or(|(b, _)| d < b) { best = Some((d, p.id)); }
        }
        best.map(|(_, id)| id)
    }

    // --- ticking ---

    fn index_entities(&mut self) { self.entity_index = self.entities.iter().enumerate().map(|(i, e)| (e.id, i)).collect(); }

    /// Tick lightning, all entities, then all tile entities. A player on his way to another dimension
    /// interrupts this: the result is his turn, and [`World::finish_round`] does what is left.
    pub fn update_entities(&mut self) -> Option<usize> {
        self.tick_bolts();
        self.index_entities();
        self.update_entities_from(0)
    }

    fn update_entities_from(&mut self, turn: usize) -> Option<usize> {
        let mut i = turn;
        while i < self.entities.len() {
            let id = self.entities[i].id;
            if let Some(v) = self.entities[i].vehicle {
                // Riders are ticked by what they ride.
                if self.entity(v).is_some_and(|v| !v.dead && v.rider == Some(id)) { i += 1; continue; }
                if let Some(v) = self.entity_mut(v) { v.rider = None; }
                self.entities[i].vehicle = None;
            }
            // What a connection's player rides moves when the client says so.
            let steered = self.entities[i].rider.and_then(|r| self.entity(r)).is_some_and(Entity::is_served);
            if !self.entities[i].dead && !steered { self.tick_entity(id, true); }
            // The server itself sends its players to other dimensions.
            if matches!(&self.entities[i].kind, EntityKind::Player(p) if p.wants_travel && p.served.is_none()) { return Some(i); }
            if self.entities[i].dead {
                let gone = self.forget_entity(id);
                if self.remote { self.left.extend(gone); }
                for (at, e) in self.entities.iter().enumerate().skip(i) { self.entity_index.insert(e.id, at); }
            } else {
                i += 1;
            }
        }
        self.tick_tile_entities();
        None
    }

    /// Do what is left of [`World::update_entities`] after a player's journey. He is still on the list of this
    /// dimension, but at his new place, which is what his fishing line looks at. Returns him as he is after that.
    pub fn finish_round(&mut self, turn: usize, mut player: Entity) -> Entity {
        let id = player.id;
        player.player_mut().gone = true;
        self.entities.insert(turn, player);
        self.index_entities();
        self.update_entities_from(turn + 1);
        let at = self.entities.iter().position(|e| e.id == id).expect("nobody removes a player who has left");
        let mut player = self.entities.remove(at);
        self.index_entities();
        player.player_mut().gone = false;
        player
    }

    /// A player who leaves is moved to his destination first and filed there, while still in this dimension.
    /// The chunk there, if any, counts as one with entities.
    pub fn note_departure(&mut self, x: f64, z: f64) {
        if let Some(c) = self.chunks.edit(&((x / 16.0).floor() as i32, (z / 16.0).floor() as i32)) { c.had_entities = true; }
    }

    /// The end of the turn of a player who has left for `new`. If his first step there led into another section,
    /// Beta files him under that one here, in the dimension he left. The lists of the new one stay as they are:
    /// he can be found where he arrived, not where he is, until he crosses into a section again. Without a chunk
    /// here at that place he belongs to none and loses a tick.
    pub fn file_departed_player(&mut self, id: i32, new: &mut World) {
        let Some(e) = new.entity(id) else { return };
        let now = ((e.x / 16.0).floor() as i32, layer(e.y), (e.z / 16.0).floor() as i32);
        if new.entity_home.get(&id) == Some(&now) { return; }
        if let Some(c) = self.chunks.edit(&(now.0, now.2)) {
            c.had_entities = true;
            new.entity_home.insert(id, (now.0, now.1.clamp(0, 7), now.2));
        } else {
            new.entity_home.remove(&id);
        }
    }

    /// Tick one entity and file it under its new section. Without `active` it is only filed.
    pub fn tick_entity(&mut self, id: i32, active: bool) {
        let Some(e) = self.entity(id) else { return; };
        let (x, z) = (e.x.floor() as i32, e.z.floor() as i32);
        const M: i32 = ACTIVE_MARGIN;
        if active && !self.area_loaded(x - M, 0, z - M, x + M, 128, z + M) { return; }
        let before = (e.x, e.y, e.z, e.yaw, e.pitch);
        if let Some(e) = self.entity_mut(id) { (e.prev_yaw, e.prev_pitch, e.drawn_from) = (e.yaw, e.pitch, [e.x, e.y, e.z]); }
        if active && self.entity_home.contains_key(&id) {
            self.with_entity(id, |e, world| if e.vehicle.is_some() { e.tick_ridden(world) } else { e.tick(world) });
        }
        let Some(e) = self.entity_mut(id) else { return; };
        // A broken position or angle falls back to the one before the tick.
        if !e.x.is_finite() { e.x = before.0; }
        if !e.y.is_finite() { e.y = before.1; }
        if !e.z.is_finite() { e.z = before.2; }
        if !e.yaw.is_finite() { e.yaw = before.3; }
        if !e.pitch.is_finite() { e.pitch = before.4; }

        let (now, rider) = (((e.x / 16.0).floor() as i32, layer(e.y), (e.z / 16.0).floor() as i32), e.rider);
        if self.entity_home.get(&id) != Some(&now) {
            self.leave_section(id);
            self.enter_section(id, now.0, now.1, now.2);
            if self.remote { self.entity_home.entry(id).or_insert(now); }
        }
        let Some(rider) = rider.filter(|_| active && self.entity_home.contains_key(&id)) else { return; };
        if self.entity(rider).is_some_and(|r| !r.dead && r.vehicle == Some(id)) {
            self.tick_entity(rider, true);
        } else {
            if let Some(r) = self.entity_mut(rider) { r.vehicle = None; }
            if let Some(e) = self.entity_mut(id) { e.rider = None; }
        }
    }

    // --- tile entities ---

    pub fn tile_entity(&self, x: i32, y: i32, z: i32) -> Option<&TileEntity> { self.tile_entities.get(&(x, y, z)) }
    pub fn tile_entity_mut(&mut self, x: i32, y: i32, z: i32) -> Option<&mut TileEntity> { self.tile_entities.get_mut(&(x, y, z)) }

    /// Somebody is about to use the block here. If its tile entity is missing, as in damaged and edited saves, it
    /// gets one now, just as if the block had been placed.
    pub fn want_tile_entity(&mut self, x: i32, y: i32, z: i32) {
        let id = self.block_id(x, y, z);
        if tables::has_tile_entity(id) && !self.tile_entities.contains_key(&(x, y, z)) { crate::block::on_placed(self, x, y, z, id); }
    }

    /// The same for all blocks of a chunk that is going to be drawn: drawing asks for each of them.
    pub fn want_chunk_tile_entities(&mut self, cx: i32, cz: i32) {
        let Some(chunk) = self.chunks.get(&(cx, cz)) else { return };
        let wanting: Vec<usize> = (0..chunk.blocks.len()).filter(|&i| tables::has_tile_entity(chunk.blocks[i])).collect();
        for i in wanting {
            let [x, y, z] = [i >> 11, i & 127, i >> 7 & 15].map(|v| v as i32);
            self.want_tile_entity(cx * 16 + x, y, cz * 16 + z);
        }
    }

    pub fn set_tile_entity(&mut self, x: i32, y: i32, z: i32, tile: TileEntity) { self.tile_entities.insert((x, y, z), tile); }
    pub fn remove_tile_entity(&mut self, x: i32, y: i32, z: i32) -> Option<TileEntity> { self.tile_entities.remove(&(x, y, z)) }

    /// What a tile entity holds has changed, so its chunk must be saved. Its block may be the same as before.
    pub fn touch_tile_entity(&mut self, x: i32, y: i32, z: i32) {
        if let Some(c) = self.chunks.edit(&(x >> 4, z >> 4)).filter(|_| (0..128).contains(&y)) { c.modified = true; }
    }

    /// Tick all tile entities, moving blocks included, in the order they were added.
    pub fn tick_tile_entities(&mut self) {
        if !self.tile_entities.start_pass() { return; }
        let mut turn = 0;
        while let Some((k, (x, y, z), moving)) = self.tile_entities.turn(turn) {
            if self.tile_entities.is_done(k) {
                // Removed since its last turn.
            } else if moving {
                pistons::tick_moving(self, k);
            } else if let Some(mut tile) = self.tile_entities.lift(k) {
                // Lifted out, so that swapping the block (a furnace going on or off) cannot spill what is inside.
                if tile.tick(self, x, y, z) {
                    self.tile_entities.put_back_swapped(k, tile);
                } else {
                    self.tile_entities.put_back(k, tile);
                }
            }
            if !self.tile_entities.end_turn(turn) { turn += 1; }
        }
        for (k, (x, y, z)) in self.tile_entities.end_pass() {
            if tables::has_tile_entity(self.block_id(x, y, z)) { self.tile_entities.place(k, (x, y, z)); }
            self.mark_block_changed(x, y, z);
        }
        self.tile_entities.collect();
    }
}
