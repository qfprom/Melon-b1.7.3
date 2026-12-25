//! Puts the core's entities, tile entities and held item into the entity drawing.

use crate::entity_render::hand::{self, Hand, MAP_TEXTURE};
use crate::entity_render::item::Stack;
use crate::entity_render::living::{self, ArmorPoses, Cape, Living, Mob, Player, Sleep, Wolf};
use crate::entity_render::objects::{self, Angler, Body, CartKind, DroppedItem, Rocking, Track};
use crate::entity_render::tiles::{self, MovingPiston, DRAW_DISTANCE};
use crate::entity_render::{Canvas, Font, Span, Surroundings, View};
use crate::gui::EntityView;
use crate::options::Options;
use crate::plug::{EntityModels, HandAction, Image, PickedUp, Session, Sight, Stage, WorldFrame};
use crate::render::particles::Pickup;
use melon_core::block;
use melon_core::entity::kind::EntityKind;
use melon_core::entity::objects::minecart::{track_point, track_point_ahead};
use melon_core::entity::{mobs, Entity, PlayerData, FLAG_RIDING};
use melon_core::item::ItemStack;
use melon_core::tile_entity::TileEntity;
use melon_core::world::World;
use melon_core::Vec3d;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

const BED: u8 = 26;
const WALL_SIGN: u8 = 68;
const SNOWBALL: i32 = 332;
const EGG: i32 = 344;
const MAP_SIDE: u32 = 128;
/// How fast the held item moves up and down when it changes, per tick.
const RAISE_STEP: f32 = 0.4;

pub struct Figures {
    font: Rc<Font>,
    /// The item in the hand on screen, which lags behind the selected one.
    held: Option<ItemStack>,
    /// Slot that `held` lies in.
    from: usize,
    /// Slot the hand has settled on. It stays the old one when an equal item is taken over from another slot.
    slot: usize,
    /// [`PlayerData::worn`] as of the last tick.
    worn: i32,
    raised: Span<f32>,
    /// Colours of the map picture that is loaded.
    /// Pixels of the map in hand, and whether its picture is mixed for 3D glasses.
    map: (Vec<u8>, bool),
    textures: Vec<(String, Image)>,
    /// The mobs that turn inside spawners, by name.
    caged: HashMap<String, Option<(Entity, Living)>>,
    armor_poses: Rc<Cell<ArmorPoses>>,
    /// A slime has been drawn, see [`Canvas::normalize`].
    normalize: bool,
    /// Entities drawn in the last frame.
    drawn: usize,
}

fn stack(s: ItemStack) -> Stack {
    Stack { id: s.id.into(), damage: s.damage.into(), count: s.count.into() }
}

fn array(v: Vec3d) -> [f64; 3] {
    [v.x, v.y, v.z]
}

fn position(e: &Entity) -> Span<[f64; 3]> {
    Span(e.drawn_from, [e.x, e.y, e.z])
}

/// Direction of the bed a player lies in.
pub fn bed_direction(world: &World, p: &PlayerData) -> Option<u8> {
    let (x, y, z) = p.bed.filter(|_| p.sleeping)?;
    (world.block_id(x, y, z) == BED).then(|| world.block_meta(x, y, z) & 3)
}

fn body(e: &Entity, world: &World) -> Body {
    Body {
        pos: position(e),
        yaw: Span(e.prev_yaw, e.yaw),
        pitch: Span(e.prev_pitch, e.pitch),
        light: e.brightness(world),
        burning: e.is_burning(),
        width: e.width,
        height: e.height,
        feet: e.y_offset - e.y_slide,
    }
}

fn player(e: &Entity, p: &PlayerData, world: &World) -> Player {
    Player {
        name: p.name.clone(),
        skin: None,
        sneaking: e.is_sneaking(),
        local: p.local,
        y_offset: e.y_offset,
        armor: p.inventory.armor.map(|s| s.map(stack)),
        sleeping: p.sleeping.then(|| Sleep {
            offset: [p.bed_shift.0, 0.0, p.bed_shift.1],
            // Beta takes the direction from whatever block is there, also when the bed is gone.
            yaw: p.bed.map_or(0.0, |(x, y, z)| [90.0, 0.0, 270.0, 180.0][usize::from(world.block_meta(x, y, z) & 3)]),
        }),
        fishing: p.fishing_hook.is_some(),
        armor_poses: Rc::default(),
        // Beta downloads capes from a server that is long gone.
        cape: None::<Cape>,
    }
}

fn mob(e: &Entity, world: &World) -> Option<Mob> {
    Some(match &e.kind {
        EntityKind::Player(p) => Mob::Player(player(e, p, world)),
        // Beta draws whatever has no look of its own as a person.
        EntityKind::Mob | EntityKind::Monster => Mob::Generic,
        EntityKind::Creeper(c) => Mob::Creeper { charged: c.powered, fuse: Span(c.prev_fuse, c.fuse) },
        EntityKind::Skeleton => Mob::Skeleton,
        EntityKind::Spider => Mob::Spider,
        EntityKind::Giant => Mob::Giant,
        EntityKind::Zombie => Mob::Zombie,
        EntityKind::PigZombie(_) => Mob::PigZombie,
        EntityKind::Slime(s) => Mob::Slime { size: s.size, squish: Span(s.prev_squish, s.squish) },
        EntityKind::Ghast(g) => Mob::Ghast { firing: g.charging, charge: Span(g.prev_attack_counter, g.attack_counter) },
        EntityKind::Pig(p) => Mob::Pig { saddled: p.saddled },
        EntityKind::Sheep(s) => Mob::Sheep { wool: s.color, sheared: s.sheared },
        EntityKind::Cow => Mob::Cow,
        EntityKind::Chicken(c) => Mob::Chicken { flap: Span(c.prev_wing, c.wing), spread: Span(c.prev_wing_target, c.wing_target) },
        EntityKind::Squid(s) => {
            Mob::Squid { tilt: Span(s.prev_pitch, s.pitch), spin: Span(s.prev_roll, s.roll), tentacles: Span(s.prev_tentacle, s.tentacle) }
        }
        EntityKind::Wolf(w) => Mob::Wolf(Wolf {
            sitting: w.sitting,
            angry: w.angry,
            tame: w.tamed,
            health: w.shown_health,
            tilt: Span(w.prev_beg, w.beg),
            wet: w.wet,
            shake: Span(w.prev_shake, w.shake),
        }),
        _ => return None,
    })
}

/// A creature as the drawing code wants it. `None` for things that are not alive.
pub fn creature(e: &Entity, world: &World) -> Option<Living> {
    let l = &e.living;
    Some(Living {
        pos: position(e),
        body_yaw: Span(l.prev_body_yaw, l.body_yaw),
        head_yaw: Span(e.prev_yaw, e.yaw),
        pitch: Span(e.prev_pitch, e.pitch),
        limb: l.limb_swing,
        limb_speed: Span(l.prev_limb_speed, l.limb_speed),
        swing: Span(l.prev_swing, l.swing),
        age: e.ticks_existed,
        hurt_time: l.hurt_time,
        death_time: l.death_time,
        light: e.brightness(world),
        riding: e.vehicle.is_some() || e.flag(FLAG_RIDING),
        burning: e.is_burning(),
        width: e.width,
        height: e.height,
        feet: e.y_offset - e.y_slide,
        held: e.behavior().held_item(e).map(stack),
        label: None,
        mob: mob(e, world)?,
    })
}

/// Beta skips what is too far away for its size.
fn in_range(e: &Entity, eye: [f64; 3]) -> bool {
    let b = &e.aabb;
    let size = ((b.max_x - b.min_x) + (b.max_y - b.min_y) + (b.max_z - b.min_z)) / 3.0;
    let weight = match &e.kind {
        EntityKind::Player(p) if !p.local => 10.0,
        EntityKind::Snowball(_) | EntityKind::Egg(_) | EntityKind::Fireball(_) | EntityKind::FishingHook(_) => 4.0,
        _ => 1.0,
    };
    let reach = size * 64.0 * weight;
    e.distance_sq(eye[0], eye[1], eye[2]) < reach * reach
}

fn view(frame: &WorldFrame, options: &Options, camera: [f64; 3]) -> View {
    let (p, partial) = (&frame.player, frame.partial);
    let a = &p.angles;
    let world = frame.session.world();
    let sleeper = frame.session.player_entity().and_then(|e| bed_direction(world, e.player()));
    let (yaw, pitch) = match sleeper {
        Some(d) => (f32::from(d) * 90.0 + 180.0, 0.0),
        None => (Span(a.prev_yaw, a.yaw).at(partial), Span(a.prev_pitch, a.pitch).at(partial)),
    };
    View { partial, yaw, pitch, camera, viewer: p.pos, shadows: options.fancy_graphics, third_person: frame.camera.third_person }
}

impl Figures {
    pub fn new(font: Rc<Font>) -> Self {
        Self {
            font,
            held: None,
            from: 0,
            slot: 0,
            worn: 0,
            raised: Span::default(),
            map: (Vec::new(), false),
            textures: Vec::new(),
            caged: HashMap::new(),
            armor_poses: Rc::default(),
            normalize: false,
            drawn: 0,
        }
    }

    /// All players share their models, the one on the inventory screen too.
    fn dress(&self, living: &mut Living) {
        if let Mob::Player(p) = &mut living.mob {
            p.armor_poses = self.armor_poses.clone();
        }
    }

    /// The item in the hand on screen, and how far it is raised.
    pub fn in_hand(&self) -> (Option<ItemStack>, Span<f32>) {
        (self.held, self.raised)
    }

    fn entity(&self, c: &mut Canvas, e: &Entity, frame: &WorldFrame, view: &View, sight: &Sight) {
        let world = frame.session.world();
        if let Some(mut living) = creature(e, world) {
            self.dress(&mut living);
            if let EntityKind::Player(p) = &e.kind {
                living.label = (!p.local && !frame.hide_hud).then(|| p.name.clone());
            } else if frame.show_debug {
                living.label = Some(e.id.to_string());
            }
            living::draw(c, view, sight.world, &self.font, &living);
            return;
        }
        let b = body(e, world);
        match &e.kind {
            EntityKind::Item(i) => {
                let item = DroppedItem { body: b, stack: stack(i.stack), age: i.age, phase: i.hover_start };
                objects::dropped_item(c, view, sight.world, &item);
            }
            EntityKind::Painting(p) => objects::painting(c, view, sight.world, &b, p.art, p.direction),
            EntityKind::Arrow(a) => objects::arrow(c, view, &b, a.shake),
            EntityKind::Snowball(_) => objects::thrown_item(c, view, &b, SNOWBALL),
            EntityKind::Egg(_) => objects::thrown_item(c, view, &b, EGG),
            EntityKind::Fireball(_) => objects::fireball(c, view, &b),
            EntityKind::FishingHook(h) => {
                let angler = h.projectile.shooter.and_then(|id| world.entity(id)).map(|a| Angler {
                    pos: Span([a.prev_x, a.prev_y, a.prev_z], [a.x, a.y, a.z]),
                    yaw: Span(a.prev_yaw, a.yaw),
                    pitch: Span(a.prev_pitch, a.pitch),
                    body_yaw: Span(a.living.prev_body_yaw, a.living.body_yaw),
                    swing: swing_at(a, view.partial),
                });
                objects::fishing_hook(c, view, &b, angler.as_ref());
            }
            EntityKind::FallingSand(f) => objects::falling_block(c, view, sight.world, &b, f.block_id.into()),
            EntityKind::PrimedTnt(t) => objects::primed_tnt(c, view, sight.world, &b, t.fuse),
            EntityKind::Boat(boat) => {
                let rocking = Rocking { time: boat.time_since_hit, damage: boat.damage, direction: boat.rocking_direction };
                objects::boat(c, view, sight.world, &b, rocking);
            }
            EntityKind::Minecart(cart) => {
                const APART: f64 = 0.3f32 as f64;
                let [x, y, z] = b.pos.at(view.partial);
                let beside = |d: f64| track_point_ahead(world, x, y, z, d).map(array);
                let track = track_point(world, x, y, z).map(|p| Track { here: array(p), ahead: beside(APART), behind: beside(-APART) });
                let kind = [CartKind::Empty, CartKind::Chest, CartKind::Furnace][cart.cart_type.clamp(0, 2) as usize];
                let rocking = Rocking { time: cart.time_since_hit, damage: cart.damage, direction: cart.rocking_direction };
                objects::minecart(c, view, sight.world, &b, kind, rocking, track.as_ref());
            }
            _ => {}
        }
    }

    fn tile_entities(&mut self, c: &mut Canvas, frame: &WorldFrame, view: &View, sight: &Sight) {
        let world = frame.session.world();
        let near = |(x, y, z): (i32, i32, i32)| {
            let middle = [x, y, z].map(|v| f64::from(v) + 0.5);
            (0..3).map(|i| (middle[i] - sight.camera[i]).powi(2)).sum::<f64>() < DRAW_DISTANCE * DRAW_DISTANCE
        };
        for (at, tile) in world.tile_entities.iter() {
            let ((x, y, z), pos) = (at, [at.0, at.1, at.2]);
            if !near(at) {
                continue;
            }
            let light = sight.world.brightness(x, y, z);
            match tile {
                TileEntity::Sign(s) => {
                    let sign = tiles::Sign {
                        pos,
                        meta: world.block_meta(x, y, z).into(),
                        post: world.block_id(x, y, z) != WALL_SIGN,
                        lines: s.lines.clone(),
                        editing: s.editing,
                        light,
                    };
                    tiles::sign(c, view, &self.font, &sign);
                }
                TileEntity::MobSpawner(s) => {
                    let figure = self.caged.entry(s.mob.clone()).or_insert_with(|| caged(&s.mob, world));
                    if let Some((e, figure)) = figure {
                        // Beta puts the mob where the block is seen from the eye, which is somewhere near the middle
                        // of the world, and only the eyes of a spider take their light from there.
                        let [x, y, z]: [f64; 3] = std::array::from_fn(|i| f64::from(pos[i]) - view.camera[i]);
                        e.place(x, y, z, 0.0, 0.0);
                        figure.light = e.brightness(world);
                        tiles::spawner(c, view, pos, Span(s.prev_yaw, s.yaw), light, figure);
                    }
                }
                _ => {}
            }
        }
        for (at, m) in world.tile_entities.all_moving().filter(|(at, _)| near(*at)) {
            let piston = MovingPiston {
                pos: [at.0, at.1, at.2],
                id: m.block.into(),
                meta: m.meta.into(),
                facing: m.facing.into(),
                extending: m.extending,
                is_piston: m.is_base,
                progress: Span(m.last_progress, m.progress),
            };
            tiles::moving_piston(c, view, sight.blocks, &piston);
        }
    }

    fn held_item(&mut self, c: &mut Canvas, frame: &WorldFrame, view: &View, sight: &Sight, anaglyph: bool) {
        let Some(e) = frame.session.player_entity() else { return };
        let block = |v: f64| v.floor() as i32;
        let map = self.held.as_ref().and_then(|s| frame.session.map(s)).map(|(view, colors)| {
            if self.map.0 != colors || self.map.1 != anaglyph {
                self.map = (colors.to_vec(), anaglyph);
                let rgba = hand::map_pixels(colors, anaglyph);
                self.textures.push((MAP_TEXTURE.into(), Image { width: MAP_SIDE, height: MAP_SIDE, rgba }));
            }
            view
        });
        let held = Hand {
            item: self.held.map(stack),
            raised: self.raised,
            swing: Span(e.living.prev_swing, e.living.swing),
            yaw: view.yaw,
            pitch: view.pitch,
            light: sight.world.brightness(block(e.x), block(e.y), block(e.z)),
            entity_light: e.brightness(frame.session.world()),
            fishing: e.player().fishing_hook.is_some(),
            riding: self.armor_poses.get().body_rides,
            map,
            ..Hand::default()
        };
        hand::draw(c, view.partial, &held, &self.font);
    }

    fn overlays(&self, c: &mut Canvas, frame: &WorldFrame) {
        let world = frame.session.world();
        let Some(e) = frame.session.player_entity() else { return };
        if e.is_burning() {
            hand::fire_overlay(c);
        }
        if e.is_inside_block(world) {
            if let Some(tile) = block_at_head(e, world) {
                hand::block_overlay(c, tile);
            }
        }
        if e.eyes_in_water(world) {
            hand::water_overlay(c, e.brightness(world), e.yaw, e.pitch);
        }
    }
}

/// Arm swing between two ticks. The counter starts over when a swing ends.
fn swing_at(e: &Entity, partial: f32) -> f32 {
    let mut delta = e.living.swing - e.living.prev_swing;
    if delta < 0.0 {
        delta += 1.0;
    }
    e.living.prev_swing + delta * partial
}

/// Terrain cell of the block around the player's head: the one at the eyes, else the last corner of the head
/// that is in a full block.
fn block_at_head(e: &Entity, world: &World) -> Option<i32> {
    let (x, y, z) = (e.x.floor() as i32, e.y.floor() as i32, e.z.floor() as i32);
    let mut id = world.block_id(x, y, z);
    if !world.is_normal_cube(x, y, z) {
        for corner in 0..8 {
            let side = |bit: i32, size: f32| ((corner >> bit & 1) as f32 - 0.5) * size;
            let at = |v: i32, d: f32| (v as f32 + d).floor() as i32;
            let (x, y, z) = (at(x, side(0, e.width) * 0.9), at(y, side(1, e.height) * 0.2), at(z, side(2, e.width) * 0.9));
            if world.is_normal_cube(x, y, z) {
                id = world.block_id(x, y, z);
            }
        }
    }
    const NORTH: u8 = 2;
    (id != 0).then(|| block::texture(id, NORTH, 0))
}

/// A fresh mob of this name, standing still.
fn caged(name: &str, world: &World) -> Option<(Entity, Living)> {
    let mut e = mobs::new_by_name(name)?;
    (e.yaw, e.prev_yaw) = (0.0, 0.0);
    let mut living = creature(&e, world)?;
    living.body_yaw = Span::default();
    Some((e, living))
}

impl EntityModels for Figures {
    fn drawn(&self) -> usize {
        self.drawn
    }

    fn normalizes(&self) -> bool {
        self.normalize
    }

    fn draw(&mut self, stage: Stage, frame: &WorldFrame, options: &Options, sight: &Sight, c: &mut Canvas) {
        c.normalize = self.normalize;
        let view = view(frame, options, sight.camera);
        match stage {
            Stage::Entities => {
                let world = frame.session.world();
                self.drawn = world.bolts.len();
                for bolt in world.bolts.iter().filter(|b| b.visible >= 0) {
                    let at = Body { pos: Span::still([bolt.x, bolt.y, bolt.z]), ..Body::default() };
                    objects::lightning(c, &view, &at, bolt.shape);
                }
                let viewer = frame.session.player_entity().map(|e| e.id);
                for e in &world.entities {
                    let b = &e.aabb;
                    let sees = matches!(e.kind, EntityKind::FishingHook(_))
                        || (sight.sees)([b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z]);
                    let is_shown = Some(e.id) != viewer || frame.camera.third_person || frame.player.sleeping;
                    if in_range(e, sight.camera) && sees && is_shown && world.counts_as_loaded(e.x.floor() as i32 >> 4, e.z.floor() as i32 >> 4) {
                        self.drawn += 1;
                        self.entity(c, e, frame, &view, sight);
                    }
                }
                self.tile_entities(c, frame, &view, sight);
            }
            Stage::Hand if !frame.hide_hud => self.held_item(c, frame, &view, sight, options.anaglyph),
            Stage::Hand => {}
            Stage::Overlays => self.overlays(c, frame),
        }
        self.normalize = c.normalize;
    }

    fn picked_up(&mut self, item: &PickedUp, at: [f64; 3], frame: &WorldFrame, options: &Options, sight: &Sight, c: &mut Canvas) {
        let block = |v: f64| v.floor() as i32;
        let light = sight.world.brightness(block(at[0]), block(at[1] + f64::from(Pickup::LIGHT_HEIGHT)), block(at[2]));
        let view = view(frame, options, sight.camera);
        let pos = Span::still(at);
        match &item.kind {
            EntityKind::Item(i) => {
                let body = Body { pos, light, width: 0.25, height: 0.25, feet: 0.125, ..Body::default() };
                let item = DroppedItem { body, stack: stack(i.stack), age: i.age, phase: i.hover_start };
                objects::dropped_item(c, &view, sight.world, &item);
            }
            EntityKind::Arrow(a) => {
                let [yaw, pitch] = item.turn.map(Span::still);
                objects::arrow(c, &view, &Body { pos, yaw, pitch, light, width: 0.5, height: 0.5, ..Body::default() }, a.shake);
            }
            _ => {}
        }
    }

    fn figure(&mut self, figure: &EntityView, frame: &WorldFrame, options: &Options, world: &dyn Surroundings, c: &mut Canvas) {
        let Some(e) = frame.session.player_entity() else { return };
        let Some(mut living) = creature(e, frame.session.world()) else { return };
        self.dress(&mut living);
        c.normalize |= self.normalize;
        // The shadow fades with the distance between the eye of this frame and where the player will be. The model
        // itself stands at the origin.
        let eye = living.pos.at(frame.partial);
        living.pos = Span::still(living.pos.1);
        living.light = 1.0;
        living.body_yaw = Span::still(figure.body_yaw);
        living.head_yaw = Span::still(figure.yaw);
        living.pitch = Span::still(figure.pitch);
        let view = View {
            partial: 1.0,
            yaw: 180.0,
            pitch: 0.0,
            camera: eye,
            viewer: living.pos.1,
            shadows: options.fancy_graphics,
            third_person: frame.camera.third_person,
        };
        let [x, y, z]: [f64; 3] = std::array::from_fn(|i| eye[i] - living.pos.1[i]);
        c.push();
        c.translate(x as f32, y as f32, z as f32);
        living::draw(c, &view, world, &self.font, &living);
        c.pop();
    }

    fn take_textures(&mut self) -> Vec<(String, Image)> {
        std::mem::take(&mut self.textures)
    }

    fn hand(&mut self, _: HandAction) {
        self.raised.1 = 0.0;
    }

    fn before_hand(&mut self, session: &mut dyn Session) {
        const MAP: i16 = 358;
        if let Some(stack) = self.held.as_mut().filter(|s| s.id == MAP) {
            session.number_map(stack, self.slot);
        }
    }

    fn tick(&mut self, session: &dyn Session) {
        let Some(e) = session.player_entity() else { return };
        let p = e.player();
        let (now, selected) = (p.held(), p.inventory.selected);
        // The wear of the thing in hand is no change of things. A new body starts to count at 0.
        let wear = (p.worn - std::mem::replace(&mut self.worn, p.worn)).max(0);
        if let (Some(held), Some(there)) = (&mut self.held, p.inventory.slots[self.from]) {
            if there.id == held.id && i32::from(there.damage) == i32::from(held.damage) + wear {
                held.damage = there.damage;
            }
        }
        let is_equal = self.held.zip(now).is_some_and(|(a, b)| (a.id, a.damage) == (b.id, b.damage));
        // An equal item in another slot is taken over at once, and only the next tick notices the other slot.
        let is_taken_over = is_equal && self.from != selected;
        let is_same = is_taken_over || is_equal && self.slot == selected || self.held.is_none() && now.is_none();
        if is_equal {
            (self.held, self.from) = (now, selected);
        }
        let target = if is_same { 1.0 } else { 0.0 };
        self.raised.0 = self.raised.1;
        self.raised.1 += (target - self.raised.1).clamp(-RAISE_STEP, RAISE_STEP);
        if self.raised.1 < 0.1 {
            (self.held, self.from, self.slot) = (now, selected, selected);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use melon_core::entity::player::new_player;

    #[test]
    fn a_sleeper_without_his_bed_lies_as_in_beta() {
        let mut e = new_player("Player");
        e.player_mut().sleeping = true;
        e.player_mut().bed = Some((0, 64, 0));
        let yaw = player(&e, e.player(), &World::new()).sleeping.map(|s| s.yaw);
        assert_eq!(yaw, Some(90.0));
    }
}
