//! Players and mobs: placement, animation, overlay layers, held items, damage tint, name tags, shadow and fire.

use std::cell::Cell;
use std::rc::Rc;
use super::canvas::{Canvas, Paint};
use super::item::{cell, draw_held, grip, item_look, Stack, TERRAIN};
use super::part::{parts, BoxDef, Part};
use super::pose::{self, biped, Motion, WolfPose};
use super::tables::*;
use super::text::Font;
use super::{block, Span, Surroundings, View};
use crate::render::batch::Blend;
use crate::render::util::quantize;
use melon_core::math_helper::{cos, sin};
use std::f32::consts::PI;

const FISHING_ROD_CAST_STAND_IN: i32 = 280;
const FIRE_CELL: i32 = 31;
/// Scale of one font pixel in a name tag.
const TAG_PIXEL: f32 = 0.016_666_668 * 1.6;

/// State shared by every living entity. Copy the fields straight from the entity.
#[derive(Clone, Debug)]
pub struct Living {
    /// World position at the last two ticks.
    pub pos: Span<[f64; 3]>,
    pub body_yaw: Span<f32>,
    pub head_yaw: Span<f32>,
    pub pitch: Span<f32>,
    /// Walk cycle position now, and its speed at the last two ticks.
    pub limb: f32,
    pub limb_speed: Span<f32>,
    /// Attack swing progress, 0 to 1.
    pub swing: Span<f32>,
    /// Ticks existed.
    pub age: i32,
    pub hurt_time: i32,
    pub death_time: i32,
    /// Brightness at the entity, 0 to 1.
    pub light: f32,
    pub riding: bool,
    pub burning: bool,
    pub width: f32,
    pub height: f32,
    /// Distance from the bottom of the bounding box up to `pos`.
    pub feet: f32,
    pub held: Option<Stack>,
    /// Name tag text. Leave empty for the local player and when the HUD is hidden.
    pub label: Option<String>,
    pub mob: Mob,
}

impl Default for Living {
    fn default() -> Self {
        Self {
            pos: Span::default(),
            body_yaw: Span::default(),
            head_yaw: Span::default(),
            pitch: Span::default(),
            limb: 0.0,
            limb_speed: Span::default(),
            swing: Span::default(),
            age: 0,
            hurt_time: 0,
            death_time: 0,
            light: 1.0,
            riding: false,
            burning: false,
            width: 0.6,
            height: 1.8,
            feet: 0.0,
            held: None,
            label: None,
            mob: Mob::Generic,
        }
    }
}

/// What is specific to each kind.
#[derive(Clone, Debug)]
pub enum Mob {
    /// An unspecialised living entity: a player body with the default skin.
    Generic,
    Player(Player),
    Pig { saddled: bool },
    Sheep { wool: u8, sheared: bool },
    Cow,
    Wolf(Wolf),
    /// Wing angle and how far the wings are out.
    Chicken { flap: Span<f32>, spread: Span<f32> },
    Creeper { charged: bool, fuse: Span<i32> },
    Skeleton,
    Zombie,
    PigZombie,
    Giant,
    Spider,
    Slime { size: i32, squish: Span<f32> },
    Ghast { firing: bool, charge: Span<i32> },
    Squid { tilt: Span<f32>, spin: Span<f32>, tentacles: Span<f32> },
}

#[derive(Clone, Debug, Default)]
pub struct Wolf {
    pub sitting: bool,
    pub angry: bool,
    pub tame: bool,
    pub health: i32,
    /// Begging head tilt, 0 to 1.
    pub tilt: Span<f32>,
    pub wet: bool,
    /// Progress of shaking off water.
    pub shake: Span<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct Player {
    pub name: String,
    /// Registered texture name of a downloaded skin.
    pub skin: Option<String>,
    pub sneaking: bool,
    /// The player controlled by this client.
    pub local: bool,
    /// Height of `pos` above the feet: 1.62 for the local player (0.2 in bed), 0 for others.
    pub y_offset: f32,
    /// Boots, leggings, chestplate, helmet.
    pub armor: [Option<Stack>; 4],
    /// Shared by all players that are drawn one after the other.
    pub armor_poses: Rc<Cell<ArmorPoses>>,
    pub sleeping: Option<Sleep>,
    /// A fishing line is out.
    pub fishing: bool,
    pub cape: Option<Cape>,
}

/// What the models of players keep. Beta has one body and one pair of armour models for all players. It tells a new swing
/// and riding only to the armour model of the last piece it drew. The other keeps what it had, even from another player.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct ArmorPoses {
    /// Of the model for boots, chestplates and helmets, and the one for leggings.
    poses: [(f32, bool); 2],
    last: Option<usize>,
    /// The last player drawn was riding. The arm in first person is of the same body, and so it stays in that pose.
    pub body_rides: bool,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct Sleep {
    pub offset: [f32; 3],
    /// Direction of the bed: 90, 0, 270, 180 degrees for bed directions 0 to 3.
    pub yaw: f32,
}

#[derive(Clone, Debug)]
pub struct Cape {
    pub texture: String,
    /// The point trailing behind the player.
    pub pos: Span<[f64; 3]>,
    /// Walk bob strength and distance walked.
    pub bob: Span<f32>,
    pub walked: Span<f32>,
}

impl Wolf {
    fn shake_roll(&self, partial: f32, delay: f32) -> f32 {
        let t = ((self.shake.at(partial) + delay) / 1.8).clamp(0.0, 1.0);
        sin(t * PI) * sin(t * PI * 11.0) * 0.15 * PI
    }
    fn pose(&self, partial: f32) -> WolfPose {
        WolfPose {
            sitting: self.sitting,
            angry: self.angry,
            tilt: self.tilt.at(partial) * 0.15 * PI,
            shake: [0.0, -0.08, -0.16, -0.2].map(|d| self.shake_roll(partial, d)),
        }
    }
    fn tail(&self) -> f32 {
        if self.angry {
            1.539_380_4
        } else if self.tame {
            (0.55 - (20 - self.health) as f32 * 0.02) * PI
        } else {
            PI / 5.0
        }
    }
}

fn creeper_fuse(fuse: Span<i32>, partial: f32) -> f32 {
    (fuse.0 as f32 + (fuse.1 - fuse.0) as f32 * partial) / 28.0
}

impl Mob {
    fn texture(&self) -> &str {
        match self {
            Mob::Generic => "mob/char.png",
            Mob::Player(p) => p.skin.as_deref().unwrap_or("mob/char.png"),
            Mob::Pig { .. } => "mob/pig.png",
            Mob::Sheep { .. } => "mob/sheep.png",
            Mob::Cow => "mob/cow.png",
            Mob::Wolf(w) if w.tame => "mob/wolf_tame.png",
            Mob::Wolf(w) if w.angry => "mob/wolf_angry.png",
            Mob::Wolf(_) => "mob/wolf.png",
            Mob::Chicken { .. } => "mob/chicken.png",
            Mob::Creeper { .. } => "mob/creeper.png",
            Mob::Skeleton => "mob/skeleton.png",
            Mob::Zombie | Mob::Giant => "mob/zombie.png",
            Mob::PigZombie => "mob/pigzombie.png",
            Mob::Spider => "mob/spider.png",
            Mob::Slime { .. } => "mob/slime.png",
            Mob::Ghast { firing: true, .. } => "mob/ghast_fire.png",
            Mob::Ghast { .. } => "mob/ghast.png",
            Mob::Squid { .. } => "mob/squid.png",
        }
    }

    fn model(&self) -> &'static [BoxDef] {
        match self {
            Mob::Generic | Mob::Player(_) | Mob::Zombie | Mob::PigZombie | Mob::Giant => BIPED,
            Mob::Pig { .. } => PIG,
            Mob::Sheep { .. } => SHEEP,
            Mob::Cow => COW,
            Mob::Wolf(_) => WOLF,
            Mob::Chicken { .. } => CHICKEN,
            Mob::Creeper { .. } => CREEPER,
            Mob::Skeleton => SKELETON,
            Mob::Spider => SPIDER,
            Mob::Slime { .. } => SLIME_CORE,
            Mob::Ghast { .. } => GHAST,
            Mob::Squid { .. } => SQUID,
        }
    }

    pub fn shadow_radius(&self) -> f32 {
        match self {
            Mob::Pig { .. } | Mob::Sheep { .. } | Mob::Cow | Mob::Squid { .. } => 0.7,
            Mob::Chicken { .. } => 0.3,
            Mob::Spider => 1.0,
            Mob::Slime { .. } => 0.25,
            Mob::Giant => 3.0,
            _ => 0.5,
        }
    }

    fn two_legged(&self) -> bool {
        matches!(self, Mob::Generic | Mob::Player(_) | Mob::Skeleton | Mob::Zombie | Mob::PigZombie | Mob::Giant)
    }

    /// Boxes drawn as part of the body; the rest (hat of a creeper, ears, cape) are drawn separately or never.
    fn drawn(&self) -> usize {
        match self {
            Mob::Creeper { .. } => 6,
            _ if self.two_legged() => 7,
            _ => usize::MAX,
        }
    }

    fn posed(&self, defs: &'static [BoxDef], m: &Motion, partial: f32) -> Vec<Part> {
        let mut p = parts(defs);
        match self {
            Mob::Generic | Mob::Player(_) => pose::biped(&mut p, m),
            Mob::Skeleton | Mob::Zombie | Mob::PigZombie | Mob::Giant => pose::undead(&mut p, m),
            Mob::Pig { .. } | Mob::Sheep { .. } | Mob::Cow => pose::quadruped(&mut p, m),
            Mob::Wolf(w) => pose::wolf(&mut p, m, &w.pose(partial)),
            Mob::Chicken { .. } => pose::chicken(&mut p, m),
            Mob::Creeper { .. } => pose::creeper(&mut p, m),
            Mob::Spider => pose::spider(&mut p, m),
            Mob::Slime { .. } => {}
            Mob::Ghast { .. } => pose::ghast(&mut p, m),
            Mob::Squid { .. } => pose::squid(&mut p, m),
        }
        p
    }
}

/// One frame of one entity, with everything interpolated.
struct Frame<'a> {
    e: &'a Living,
    view: &'a View,
    motion: Motion,
}

impl Frame<'_> {
    fn draw_parts(&self, c: &mut Canvas, p: &[Part]) {
        for part in p.iter().take(self.e.mob.drawn()) {
            part.draw(c);
        }
    }

    /// Armour comes in two sizes, each its own model.
    fn armor_layer(&self, p: &Player, slot: usize) -> Option<Vec<Part>> {
        use biped::*;
        p.armor[slot].filter(|s| item_look(s.id, s.damage).armor >= 0)?;
        let is_leggings = slot == 1;
        let mut shared = p.armor_poses.get();
        shared.last = Some(usize::from(is_leggings));
        p.armor_poses.set(shared);
        let (swing, riding) = shared.poses[usize::from(is_leggings)];
        let m = Motion { swing, riding, ..self.motion };
        let mut parts = self.e.mob.posed(if is_leggings { BIPED_LEGGINGS } else { BIPED_ARMOR }, &m, self.view.partial);
        let shown: &[usize] = match slot {
            3 => &[HEAD, HAT],
            2 => &[BODY, ARM_R, ARM_L],
            1 => &[BODY, LEG_R, LEG_L],
            _ => &[LEG_R, LEG_L],
        };
        for (i, part) in parts.iter_mut().enumerate() {
            part.visible = shown.contains(&i);
        }
        Some(parts)
    }

    /// Prepares overlay pass `i` of 4 and returns the model to draw for it, if any.
    /// `tint` is set for the damage pass, which skips the creeper charge.
    fn layer(&self, c: &mut Canvas, i: usize, tint: bool) -> Option<Vec<Part>> {
        let partial = self.view.partial;
        let posed = |defs| self.e.mob.posed(defs, &self.motion, partial);
        match &self.e.mob {
            Mob::Player(p) => {
                let slot = 3 - i;
                let layer = self.armor_layer(p, slot)?;
                let look = p.armor[slot]?.look();
                let material = ["cloth", "chain", "iron", "diamond", "gold"][look.armor as usize];
                c.texture(&format!("armor/{material}_{}.png", if slot == 1 { 2 } else { 1 }));
                Some(layer)
            }
            Mob::Pig { saddled: true } if i == 0 => {
                c.texture("mob/saddle.png");
                Some(posed(PIG_SADDLE))
            }
            Mob::Sheep { wool, sheared: false } if i == 0 => {
                c.texture("mob/sheep_fur.png");
                let [r, g, b] = WOOL[*wool as usize & 15].map(|v| v * self.e.light);
                c.paint.color = [r, g, b, 1.0];
                Some(posed(SHEEP_WOOL))
            }
            Mob::Spider if i == 0 => {
                c.texture("mob/spider_eyes.png");
                c.paint.blend = Blend::Alpha;
                c.paint.alpha_test = false;
                c.paint.color = [1.0, 1.0, 1.0, (1.0 - self.e.light) * 0.5];
                Some(posed(SPIDER))
            }
            Mob::Slime { .. } if i == 0 => {
                c.normalize = true;
                c.paint.blend = Blend::Alpha;
                Some(posed(SLIME_SHELL))
            }
            Mob::Slime { .. } if i == 1 => {
                c.paint.blend = Blend::None;
                c.paint.color = [1.0; 4];
                None
            }
            Mob::Creeper { charged: true, .. } if i == 1 && !tint => {
                c.texture("armor/power.png");
                let drift = (self.e.age as f32 + partial) * 0.01;
                c.paint.uv_offset = [drift; 2];
                c.paint.color = [0.5, 0.5, 0.5, 1.0];
                c.paint.lit = false;
                c.paint.blend = Blend::AddColor;
                Some(posed(CREEPER_CHARGE))
            }
            Mob::Creeper { .. } if i == 2 => {
                c.paint.uv_offset = [0.0; 2];
                c.paint.lit = true;
                None
            }
            _ => None,
        }
    }

    /// Things carried or worn that are not model layers.
    fn attachments(&self, c: &mut Canvas, body: &[Part]) {
        let (e, partial) = (self.e, self.view.partial);
        let mut held = e.held;
        let mut is_player = false;
        if let Mob::Player(p) = &e.mob {
            is_player = true;
            if let Some(hat) = p.armor[3].filter(|s| s.id < 256) {
                c.push();
                body[biped::HEAD].attach(c);
                if hat.block().is_some() {
                    c.translate(0.0, -0.25, 0.0);
                    c.turn_y(180.0);
                    c.scale(0.625, -0.625, 0.625);
                }
                draw_held(c, hat, 0, e.light);
                c.pop();
            }
            if let (Some(skin), "deadmau5") = (&p.skin, p.name.as_str()) {
                c.texture(skin);
                let yaw = e.head_yaw.at(partial) - e.body_yaw.at(partial);
                let pitch = e.pitch.at(partial);
                for side in [-1.0, 1.0] {
                    c.push();
                    c.turn_y(yaw);
                    c.turn_x(pitch);
                    c.translate(0.375 * side, 0.0, 0.0);
                    c.translate(0.0, -0.375, 0.0);
                    c.turn_x(-pitch);
                    c.turn_y(-yaw);
                    c.scale_all(4.0 / 3.0);
                    Part { rot: body[biped::HEAD].rot, pivot: [0.0; 3], ..body[biped::EARS] }.draw(c);
                    c.pop();
                }
            }
            if let Some(cape) = &p.cape {
                self.cape(c, p, cape, &body[biped::CLOAK]);
            }
            if held.is_some() && p.fishing {
                held = Some(Stack::new(FISHING_ROD_CAST_STAND_IN, 0));
            }
        }
        if let (Some(stack), true) = (held, e.mob.two_legged()) {
            c.push();
            body[biped::ARM_R].attach(c);
            grip(c, stack, is_player);
            draw_held(c, stack, 0, e.light);
            c.pop();
        }
    }

    fn cape(&self, c: &mut Canvas, p: &Player, cape: &Cape, cloak: &Part) {
        let partial = self.view.partial;
        let (trail, here) = (cape.pos.at(partial), self.e.pos.at(partial));
        let [dx, dy, dz]: [f64; 3] = std::array::from_fn(|i| trail[i] - here[i]);
        let yaw = self.e.body_yaw.at(partial) * PI / 180.0;
        let (fx, fz) = (sin(yaw) as f64, -cos(yaw) as f64);
        let back = ((dx * fx + dz * fz) as f32 * 100.0).max(0.0);
        let side = (dx * fz - dz * fx) as f32 * 100.0;
        let mut lift = (dy as f32 * 10.0).clamp(-6.0, 32.0);
        lift += sin(cape.walked.at(partial) * 6.0) * 32.0 * cape.bob.at(partial);
        if p.sneaking {
            lift += 25.0;
        }
        c.texture(&cape.texture);
        c.push();
        c.translate(0.0, 0.0, 0.125);
        c.turn_x(6.0 + back / 2.0 + lift);
        c.turn_z(side / 2.0);
        c.turn_y(-side / 2.0);
        c.turn_y(180.0);
        cloak.draw(c);
        c.pop();
    }

    /// White flash of a creeper about to explode.
    fn flash_alpha(&self) -> f32 {
        let Mob::Creeper { fuse, .. } = self.e.mob else { return 0.0 };
        let t = creeper_fuse(fuse, self.view.partial);
        if (t * 10.0) as i32 % 2 == 0 {
            return 0.0;
        }
        ((t * 0.2 * 255.0) as i32).clamp(0, 255) as f32 / 255.0
    }

    /// Redraws the visible surface in a flat colour: red when hurt or dying, white for the creeper flash.
    fn tints(&self, c: &mut Canvas, body: &[Part]) {
        let flash = self.flash_alpha();
        let hurt = self.e.hurt_time > 0 || self.e.death_time > 0;
        if flash <= 0.0 && !hurt {
            return;
        }
        c.paint.alpha_test = false;
        c.paint.blend = Blend::Alpha;
        c.paint.depth_equal = true;
        let red = [self.e.light, 0.0, 0.0, 0.4];
        for color in [hurt.then_some(red), (flash > 0.0).then_some([1.0, 1.0, 1.0, flash])].into_iter().flatten() {
            c.texture("");
            c.paint.color = color;
            self.draw_parts(c, body);
            for i in 0..4 {
                if let Some(layer) = self.layer(c, i, true) {
                    c.texture("");
                    c.paint.color = color;
                    self.draw_parts(c, &layer);
                }
            }
        }
        c.paint.depth_equal = false;
        c.paint.blend = Blend::None;
        c.paint.alpha_test = true;
    }

    /// Turns the canvas to face the body direction; dead mobs tip over.
    fn orient(&self, c: &mut Canvas) {
        let (e, partial) = (self.e, self.view.partial);
        let yaw = e.body_yaw.at(partial);
        match &e.mob {
            Mob::Squid { tilt, spin, .. } => {
                c.translate(0.0, 0.5, 0.0);
                c.turn_y(180.0 - yaw);
                c.turn_x(tilt.at(partial));
                c.turn_y(spin.at(partial));
                c.translate(0.0, -1.2, 0.0);
            }
            Mob::Player(Player { sleeping: Some(bed), .. }) => {
                c.turn_y(bed.yaw);
                c.turn_z(90.0);
                c.turn_y(270.0);
            }
            mob => {
                c.turn_y(180.0 - yaw);
                if e.death_time > 0 {
                    let fall = ((e.death_time as f32 + partial - 1.0) / 20.0 * 1.6).sqrt().min(1.0);
                    c.turn_z(fall * if matches!(mob, Mob::Spider) { 180.0 } else { 90.0 });
                }
            }
        }
    }

    /// Size changes, applied after the model has been flipped upright.
    fn stretch(&self, c: &mut Canvas) {
        let partial = self.view.partial;
        match self.e.mob {
            Mob::Player(_) => c.scale_all(0.9375),
            Mob::Giant => c.scale_all(6.0),
            Mob::Creeper { fuse, .. } => {
                let t = creeper_fuse(fuse, partial);
                let wobble = 1.0 + sin(t * 100.0) * t * 0.01;
                let swell = t.clamp(0.0, 1.0).powi(4);
                let wide = (1.0 + swell * 0.4) * wobble;
                c.scale(wide, (1.0 + swell * 0.1) / wobble, wide);
            }
            Mob::Slime { size, squish } => {
                let size = size as f32;
                let k = 1.0 / (squish.at(partial) / (size * 0.5 + 1.0) + 1.0);
                c.scale(k * size, 1.0 / k * size, k * size);
            }
            Mob::Ghast { charge, .. } => {
                let t = ((charge.0 as f32 + (charge.1 - charge.0) as f32 * partial) / 20.0).max(0.0);
                let k = 1.0 / (t.powi(5) * 2.0 + 1.0);
                let wide = (8.0 + 1.0 / k) / 2.0;
                c.scale(wide, (8.0 + k) / 2.0, wide);
                c.paint.color = [1.0; 4];
            }
            _ => {}
        }
    }
}

fn motion(e: &Living, partial: f32) -> Motion {
    let speed = e.limb_speed.at(partial).min(1.0);
    let age = match &e.mob {
        Mob::Wolf(w) => w.tail(),
        Mob::Chicken { flap, spread } => (sin(flap.at(partial)) + 1.0) * spread.at(partial),
        Mob::Squid { tentacles, .. } => tentacles.at(partial),
        _ => e.age as f32 + partial,
    };
    let mut swing = e.swing.1 - e.swing.0;
    if swing < 0.0 {
        swing += 1.0;
    }
    let player = if let Mob::Player(p) = &e.mob { Some(p) } else { None };
    Motion {
        limb: e.limb - e.limb_speed.1 * (1.0 - partial),
        amount: speed,
        age,
        yaw: e.head_yaw.at(partial) - e.body_yaw.at(partial),
        pitch: e.pitch.at(partial),
        swing: e.swing.0 + swing * partial,
        riding: e.riding,
        sneaking: player.is_some_and(|p| p.sneaking),
        holding: player.is_some() && e.held.is_some(),
    }
}

/// Draws the body, overlays and held item at the canvas origin. `base` is the brightness of the plain body, which
/// differs from the entity's own light only inside a mob spawner.
pub(super) fn draw_model(c: &mut Canvas, view: &View, e: &Living, base: f32) {
    let f = Frame { e, view, motion: motion(e, view.partial) };
    if let Mob::Player(p) = &e.mob {
        let mut shared = p.armor_poses.get();
        shared.body_rides = f.motion.riding;
        if let Some(last) = shared.last {
            shared.poses[last] = (f.motion.swing, f.motion.riding);
        }
        p.armor_poses.set(shared);
    }
    c.paint = Paint { cull: false, ..Paint::default() };
    c.grey(base);
    c.push();
    f.orient(c);
    c.paint.rescale = true;
    c.scale(-1.0, -1.0, 1.0);
    f.stretch(c);
    c.translate(0.0, -1.5 - 0.0078125, 0.0);
    if let Mob::Wolf(w) = &e.mob {
        if w.wet {
            c.grey(e.light * (0.75 + w.shake.at(view.partial) / 2.0 * 0.25));
        }
    }
    c.texture(e.mob.texture());
    let body = e.mob.posed(e.mob.model(), &f.motion, view.partial);
    f.draw_parts(c, &body);
    for i in 0..4 {
        if let Some(layer) = f.layer(c, i, false) {
            f.draw_parts(c, &layer);
            c.paint.blend = Blend::None;
            c.paint.alpha_test = true;
        }
    }
    f.attachments(c, &body);
    f.tints(c, &body);
    c.pop();
    c.paint = Paint::default();
}

/// Draws one player or mob with its name tag, shadow and fire.
pub fn draw(c: &mut Canvas, view: &View, world: &dyn Surroundings, font: &Font, e: &Living) {
    let at = relative(e.pos, view);
    let mut y = at[1];
    let mut lying = [0.0; 3];
    if let Mob::Player(p) = &e.mob {
        y -= p.y_offset as f64;
        if p.sneaking && !p.local {
            y -= 0.125;
        }
        lying = p.sleeping.map_or(lying, |s| s.offset);
    }

    c.push();
    c.translate(at[0] as f32 + lying[0], y as f32 + lying[1], at[2] as f32 + lying[2]);
    draw_model(c, view, e, e.light);
    c.pop();

    if let Some(text) = &e.label {
        let (sneaking, asleep, is_player) = match &e.mob {
            Mob::Player(p) => (p.sneaking, p.sleeping.is_some(), true),
            _ => (false, false, false),
        };
        let d = (0..3).map(|i| ((e.pos.1[i] - view.viewer[i]) as f32).powi(2)).sum::<f32>().sqrt();
        // The number of a mob also shows at the very limit.
        if d < if sneaking { 32.0 } else { 64.0 } || !is_player && d == 64.0 {
            let drop = if asleep && !sneaking { 1.5 } else { 0.0 };
            name_tag(c, view, font, text, [at[0] as f32, (y - drop) as f32, at[2] as f32], sneaking);
        }
    }
    let lift = if matches!(&e.mob, Mob::Player(p) if !p.local) { 0.0 } else { e.height / 2.0 };
    shadow(c, view, world, e.pos, lift, e.mob.shadow_radius(), 1.0);
    if e.burning {
        fire(c, view, e.pos, e.width, e.height, e.feet);
    }
}

pub(super) fn relative(pos: Span<[f64; 3]>, view: &View) -> [f64; 3] {
    let p = pos.at(view.partial);
    std::array::from_fn(|i| p[i] - view.camera[i])
}

/// Text floating over an entity. Sneaking players get a dim tag that walls hide.
pub fn name_tag(c: &mut Canvas, view: &View, font: &Font, text: &str, at: [f32; 3], sneaking: bool) {
    const FAINT: u32 = 0x20ff_ffff;
    const UP: [f32; 3] = [0.0, 1.0, 0.0];
    c.scoped(|c| {
        c.translate(at[0], at[1] + 2.3, at[2]);
        c.turn_y(-view.yaw);
        c.turn_x(view.pitch);
        c.scale(-TAG_PIXEL, -TAG_PIXEL, TAG_PIXEL);
        if sneaking {
            c.translate(0.0, 0.25 / TAG_PIXEL, 0.0);
        }
        c.paint.lit = false;
        c.paint.blend = Blend::Alpha;
        c.paint.depth_write = false;
        c.paint.depth_test = sneaking;
        // Clears the ears.
        let y = if text == "deadmau5" && !sneaking { -10 } else { 0 };
        let half = font.width(text) / 2;
        let (x0, x1, y0, y1) = ((-half - 1) as f32, (half + 1) as f32, (y - 1) as f32, (y + 8) as f32);
        c.texture("");
        c.paint.color = quantize([0.0, 0.0, 0.0, 0.25]);
        c.quad([[x0, y0, 0.0, 0.0, 0.0], [x0, y1, 0.0, 0.0, 0.0], [x1, y1, 0.0, 0.0, 0.0], [x1, y0, 0.0, 0.0, 0.0]], UP);
        if sneaking {
            c.paint.depth_write = true;
            font.draw_in_world(c, text, -half, y, FAINT, UP);
        } else {
            font.draw_in_world(c, text, -half, y, FAINT, UP);
            c.paint.depth_test = true;
            c.paint.depth_write = true;
            font.draw_in_world(c, text, -half, y, 0xffff_ffff, UP);
        }
    });
}

/// Round shadow on the blocks below. `lift` raises the point it is cast from.
pub fn shadow(c: &mut Canvas, view: &View, world: &dyn Surroundings, pos: Span<[f64; 3]>, lift: f32, radius: f32, strength: f32) {
    if !view.shadows {
        return;
    }
    let far: f64 = (0..3).map(|i| (pos.1[i] - view.camera[i]).powi(2)).sum();
    let opacity = ((1.0 - far / 256.0) * strength as f64) as f32;
    if opacity <= 0.0 {
        return;
    }
    let r = radius as f64;
    let [wx, wy, wz] = pos.at(view.partial);
    let wy = wy + lift as f64;
    let cam = view.camera;
    c.scoped(|c| {
        c.texture("%clamp%/misc/shadow.png");
        c.paint.lit = false;
        c.paint.blend = Blend::Alpha;
        c.paint.depth_write = false;
        for x in block(wx - r)..=block(wx + r) {
            for y in block(wy - r)..=block(wy) {
                for z in block(wz - r)..=block(wz + r) {
                    if world.light_level(x, y, z) <= 3 || !world.carries_shadow(x, y - 1, z) {
                        continue;
                    }
                    let alpha = (opacity as f64 - (wy - y as f64) / 2.0) * 0.5 * world.brightness(x, y, z) as f64;
                    if alpha < 0.0 {
                        continue;
                    }
                    let color = quantize([1.0, 1.0, 1.0, alpha.min(1.0) as f32]);
                    let corner = |dx: i32, dz: i32| {
                        let (px, pz) = ((x + dx) as f64, (z + dz) as f64);
                        let uv = |center: f64, p: f64| ((center - p) / 2.0 / r + 0.5) as f32;
                        [(px - cam[0]) as f32, (y as f64 - cam[1] + 1.0 / 64.0) as f32, (pz - cam[2]) as f32, uv(wx, px), uv(wz, pz)]
                    };
                    c.quad_colors([corner(0, 0), corner(0, 1), corner(1, 1), corner(1, 0)], [0.0, 1.0, 0.0], [color; 4]);
                }
            }
        }
    });
}

/// Flames in front of a burning entity: a stack of shrinking billboards.
pub fn fire(c: &mut Canvas, view: &View, pos: Span<[f64; 3]>, width: f32, height: f32, feet: f32) {
    let at = relative(pos, view);
    c.scoped(|c| {
        c.texture(TERRAIN);
        c.paint.lit = false;
        c.paint.color = [1.0; 4];
        let size = width * 1.4;
        let mut left = height / size;
        c.translate(at[0] as f32, at[1] as f32, at[2] as f32);
        c.scale_all(size);
        c.turn_y(-view.yaw);
        c.translate(0.0, 0.0, -0.3 + left as i32 as f32 * 0.02);
        let (mut y, mut half, mut z) = (-feet, 0.5, 0.0);
        let mut i = 0;
        while left > 0.0 {
            let [mut u0, v0, mut u1, v1] = cell(FIRE_CELL + i % 2 * 16, 15.99);
            if i / 2 % 2 == 0 {
                std::mem::swap(&mut u0, &mut u1);
            }
            c.quad([[half, y, z, u1, v1], [-half, y, z, u0, v1], [-half, y + 1.4, z, u0, v0], [half, y + 1.4, z, u1, v0]], [0.0, 0.0, 1.0]);
            left -= 0.45;
            y += 0.45;
            half *= 0.9;
            z += 0.03;
            i += 1;
        }
    });
}
