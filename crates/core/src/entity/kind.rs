//! What an entity is, plus the state only that kind has. Shared motion and health state lives in
//! [`Entity`](super::Entity) and [`Living`](super::Living).
//!
//! Entities refer to each other by ID (`World::entities` owns them), never by pointer.
use super::player::PlayerData;
use crate::item::ItemStack;

/// Every Beta 1.7.3 entity. Names in `save_name` and numbers in `type_id` are the game's own.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum EntityKind {
    /// Stand-in left in `World::entities` while the real entity is being ticked.
    #[default]
    None,
    Player(Box<PlayerData>),
    // Objects (entity/objects)
    Item(ItemData),
    Painting(PaintingData),
    Arrow(ProjectileData),
    Snowball(ProjectileData),
    Egg(ProjectileData),
    Fireball(FireballData),
    FishingHook(FishingHookData),
    FallingSand(FallingSandData),
    PrimedTnt(PrimedTntData),
    Minecart(Box<MinecartData>),
    Boat(BoatData),
    Lightning(LightningData),
    /// A living thing with only the rules all of them share. Beta registers it but never spawns it.
    Mob,
    // Mobs (entity/mobs)
    Creeper(CreeperData),
    Skeleton,
    Spider,
    Giant,
    /// The bare monster class. Nothing makes one by itself, but saves and spawner blocks may name it.
    Monster,
    Zombie,
    Slime(SlimeData),
    Ghast(GhastData),
    PigZombie(PigZombieData),
    Pig(PigData),
    Sheep(SheepData),
    Cow,
    Chicken(ChickenData),
    Squid(SquidData),
    Wolf(WolfData),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemData {
    pub stack: ItemStack,
    pub age: i32,
    pub pickup_delay: i32,
    pub health: i32,
    /// Random phase of the bobbing animation.
    pub hover_start: f32,
    /// Another item that lies there with the very same stack, see `using::portal_shuts_window`. Not saved.
    pub twin: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaintingData {
    pub tick_counter: i32,
    pub direction: i32,
    pub x: i32, pub y: i32, pub z: i32,
    /// Index into the game's art list.
    pub art: usize,
}

/// Arrow, snowball and egg.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectileData {
    /// Block the projectile is stuck in, (-1, -1, -1) when flying.
    pub tile: (i32, i32, i32),
    pub in_tile: i32,
    pub in_data: i32,
    pub in_ground: bool,
    pub shake: i32,
    pub shooter: Option<i32>,
    /// Arrows only: may be picked up because a player shot it.
    pub from_player: bool,
    pub ticks_in_ground: i32,
    pub ticks_in_air: i32,
}
impl Default for ProjectileData {
    fn default() -> Self {
        Self { tile: (-1, -1, -1), in_tile: 0, in_data: 0, in_ground: false, shake: 0, shooter: None,
               from_player: false, ticks_in_ground: 0, ticks_in_air: 0 }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FireballData {
    pub projectile: ProjectileData,
    pub accel_x: f64, pub accel_y: f64, pub accel_z: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FishingHookData {
    /// `shooter` is the angler.
    pub projectile: ProjectileData,
    pub ticks_catchable: i32,
    pub hooked: Option<i32>,
    pub lerp: Lerp,
    pub lerp_motion: (f64, f64, f64),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FallingSandData { pub block_id: u8, pub fall_time: i32 }

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PrimedTntData { pub fuse: i32 }

#[derive(Debug, Clone, PartialEq)]
pub struct MinecartData {
    pub cargo: Vec<Option<ItemStack>>,
    pub damage: i32,
    pub time_since_hit: i32,
    pub rocking_direction: i32,
    pub flipped: bool,
    /// 0 empty, 1 chest, 2 furnace.
    pub cart_type: i32,
    pub fuel: i32,
    pub push_x: f64, pub push_z: f64,
    pub lerp: Lerp,
    pub lerp_motion: (f64, f64, f64),
}
impl Default for MinecartData {
    fn default() -> Self {
        Self { cargo: vec![None; 36], damage: 0, time_since_hit: 0, rocking_direction: 1, flipped: false,
               cart_type: 0, fuel: 0, push_x: 0.0, push_z: 0.0, lerp: Lerp::default(), lerp_motion: (0.0, 0.0, 0.0) }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoatData {
    pub damage: i32,
    pub time_since_hit: i32,
    pub rocking_direction: i32,
    pub lerp: Lerp,
    pub lerp_motion: (f64, f64, f64),
}
impl Default for BoatData {
    fn default() -> Self {
        Self { damage: 0, time_since_hit: 0, rocking_direction: 1, lerp: Lerp::default(), lerp_motion: (0.0, 0.0, 0.0) }
    }
}

/// Smoothing of positions received from a server.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lerp { pub steps: i32, pub x: f64, pub y: f64, pub z: f64, pub yaw: f64, pub pitch: f64 }

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LightningData { pub state: i32, pub flashes_left: i32, pub bolt_seed: i64 }

#[derive(Debug, Clone, PartialEq)]
pub struct CreeperData { pub fuse: i32, pub prev_fuse: i32, pub state: i32, pub powered: bool }
impl Default for CreeperData {
    fn default() -> Self { Self { fuse: 0, prev_fuse: 0, state: -1, powered: false } }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SlimeData { pub size: i32, pub squish: f32, pub prev_squish: f32, pub jump_delay: i32 }

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GhastData {
    pub course_cooldown: i32,
    pub way_x: f64, pub way_y: f64, pub way_z: f64,
    pub target: Option<i32>,
    pub aggro_cooldown: i32,
    pub prev_attack_counter: i32,
    pub attack_counter: i32,
    pub charging: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PigZombieData { pub anger: i32, pub sound_delay: i32 }

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PigData { pub saddled: bool }

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SheepData { pub color: u8, pub sheared: bool }

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChickenData {
    pub wing: f32, pub wing_target: f32, pub prev_wing_target: f32, pub prev_wing: f32, pub wing_speed: f32,
    pub egg_timer: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SquidData {
    pub pitch: f32, pub prev_pitch: f32, pub roll: f32, pub prev_roll: f32,
    pub phase: f32, pub prev_phase: f32, pub tentacle: f32, pub prev_tentacle: f32,
    pub thrust: f32, pub phase_speed: f32, pub turn_speed: f32,
    pub swim_x: f32, pub swim_y: f32, pub swim_z: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WolfData {
    pub owner: String,
    pub sitting: bool, pub angry: bool, pub tamed: bool,
    pub begging: bool, pub beg: f32, pub prev_beg: f32,
    pub wet: bool, pub shaking: bool, pub shake: f32, pub prev_shake: f32,
    /// Health as others see it, refreshed once per decision.
    pub shown_health: i32,
}

impl EntityKind {
    /// Everything with health, players included.
    pub fn is_living(&self) -> bool { self.is_mob() || matches!(self, Self::Player(_)) }

    pub fn is_player(&self) -> bool { matches!(self, Self::Player(_)) }

    pub fn is_mob(&self) -> bool {
        use EntityKind::*;
        matches!(self, Mob | Creeper(_) | Skeleton | Spider | Giant | Monster | Zombie | Slime(_) | Ghast(_) | PigZombie(_)
            | Pig(_) | Sheep(_) | Cow | Chicken(_) | Squid(_) | Wolf(_))
    }

    /// Hostile mobs of the game's Monster class. Slimes and ghasts are not part of it.
    pub fn is_monster(&self) -> bool {
        use EntityKind::*;
        matches!(self, Creeper(_) | Skeleton | Spider | Giant | Monster | Zombie | PigZombie(_))
    }

    /// Mob or object ID used in saves and, for mobs, in packets. 0 for kinds without one.
    pub fn type_id(&self) -> u8 { self.registry().map_or(0, |r| r.0) }

    /// Name used in saves and spawners. `None` means the kind is never saved.
    pub fn save_name(&self) -> Option<&'static str> { self.registry().map(|r| r.1) }

    fn registry(&self) -> Option<(u8, &'static str)> {
        use EntityKind::*;
        Some(match self {
            Item(_) => (1, "Item"), Painting(_) => (9, "Painting"), Arrow(_) => (10, "Arrow"),
            Snowball(_) => (11, "Snowball"), PrimedTnt(_) => (20, "PrimedTnt"), FallingSand(_) => (21, "FallingSand"),
            Minecart(_) => (40, "Minecart"), Boat(_) => (41, "Boat"),
            Mob => (48, "Mob"), Monster => (49, "Monster"), Creeper(_) => (50, "Creeper"), Skeleton => (51, "Skeleton"), Spider => (52, "Spider"), Giant => (53, "Giant"),
            Zombie => (54, "Zombie"), Slime(_) => (55, "Slime"), Ghast(_) => (56, "Ghast"), PigZombie(_) => (57, "PigZombie"),
            Pig(_) => (90, "Pig"), Sheep(_) => (91, "Sheep"), Cow => (92, "Cow"), Chicken(_) => (93, "Chicken"),
            Squid(_) => (94, "Squid"), Wolf(_) => (95, "Wolf"),
            None | Player(_) | Egg(_) | Fireball(_) | FishingHook(_) | Lightning(_) => return Option::None,
        })
    }

    /// Default state for a save name.
    pub fn from_save_name(name: &str) -> Option<Self> {
        use EntityKind::*;
        Some(match name {
            "Item" => Item(ItemData::new(ItemStack::new(0, 0, 0))),
            "Painting" => Painting(Default::default()), "Arrow" => Arrow(Default::default()),
            "Snowball" => Snowball(Default::default()), "PrimedTnt" => PrimedTnt(Default::default()),
            "FallingSand" => FallingSand(Default::default()), "Minecart" => Minecart(Default::default()),
            "Boat" => Boat(Default::default()), "Creeper" => Creeper(Default::default()), "Skeleton" => Skeleton,
            "Spider" => Spider, "Giant" => Giant, "Monster" => Monster, "Zombie" => Zombie,
            "Slime" => Slime(SlimeData { size: 1, ..Default::default() }),
            "Ghast" => Ghast(Default::default()), "PigZombie" => PigZombie(Default::default()), "Pig" => Pig(Default::default()),
            "Sheep" => Sheep(Default::default()), "Cow" => Cow, "Chicken" => Chicken(Default::default()),
            "Squid" => Squid(Default::default()), "Wolf" => Wolf(Default::default()),
            "Mob" => Mob,
            _ => return Option::None,
        })
    }

    pub(super) fn dimensions(&self) -> Dimensions {
        use EntityKind::*;
        let d = |width, height, eye: Anchor| Dimensions { width, height, anchor: eye };
        match self {
            Player(_) => d(0.6, 1.8, Anchor::Eyes),
            Item(_) => d(0.25, 0.25, Anchor::Center),
            Snowball(_) | Egg(_) | FishingHook(_) => d(0.25, 0.25, Anchor::Feet),
            Painting(_) | Arrow(_) => d(0.5, 0.5, Anchor::Feet),
            Fireball(_) => d(1.0, 1.0, Anchor::Feet),
            FallingSand(_) | PrimedTnt(_) => d(0.98, 0.98, Anchor::Center),
            Minecart(_) => d(0.98, 0.7, Anchor::Center),
            Boat(_) => d(1.5, 0.6, Anchor::Center),
            Spider => d(1.4, 0.9, Anchor::Feet),
            Giant => d(0.6f32 * 6.0, 1.8f32 * 6.0, Anchor::Feet),
            Slime(s) => d(0.6 * s.size as f32, 0.6 * s.size as f32, Anchor::Feet),
            Ghast(_) => d(4.0, 4.0, Anchor::Feet),
            Pig(_) => d(0.9, 0.9, Anchor::Feet),
            Sheep(_) | Cow => d(0.9, 1.3, Anchor::Feet),
            Chicken(_) => d(0.3, 0.4, Anchor::Feet),
            Squid(_) => d(0.95, 0.95, Anchor::Feet),
            Wolf(_) => d(0.8, 0.8, Anchor::Feet),
            _ => d(0.6, 1.8, Anchor::Feet),
        }
    }

    /// Starting (and for mobs, only) health.
    pub(super) fn start_health(&self) -> i32 {
        use EntityKind::*;
        match self {
            Player(_) | Monster | Creeper(_) | Skeleton | Spider | Zombie | PigZombie(_) => 20,
            Giant => 200,
            Slime(s) => s.size * s.size,
            Wolf(_) => 8,
            Chicken(_) => 4,
            _ => 10,
        }
    }

    pub(super) fn move_speed(&self) -> f32 {
        match self {
            Self::Spider => 0.8,
            Self::Giant | Self::Zombie | Self::PigZombie(_) => 0.5,
            Self::Wolf(_) => 1.1,
            _ => 0.7,
        }
    }

    /// Melee damage of monsters. 0 for mobs without a melee attack.
    pub(super) fn attack_strength(&self) -> i32 {
        match self {
            Self::Giant => 50,
            Self::Zombie | Self::PigZombie(_) => 5,
            k if k.is_monster() => 2,
            _ => 0,
        }
    }

    pub(super) fn immune_to_fire(&self) -> bool { matches!(self, Self::Ghast(_) | Self::PigZombie(_)) }

    /// Blocks cannot be placed over these.
    pub(super) fn prevents_spawning(&self) -> bool {
        self.is_living() || matches!(self, Self::FallingSand(_) | Self::PrimedTnt(_) | Self::Minecart(_) | Self::Boat(_))
    }

    pub fn texture(&self) -> &'static str {
        use EntityKind::*;
        match self {
            Creeper(_) => "/mob/creeper.png", Skeleton => "/mob/skeleton.png", Spider => "/mob/spider.png",
            Giant | Zombie => "/mob/zombie.png", Slime(_) => "/mob/slime.png", Ghast(_) => "/mob/ghast.png",
            PigZombie(_) => "/mob/pigzombie.png", Pig(_) => "/mob/pig.png", Sheep(_) => "/mob/sheep.png",
            Cow => "/mob/cow.png", Chicken(_) => "/mob/chicken.png", Squid(_) => "/mob/squid.png",
            Wolf(_) => "/mob/wolf.png", _ => "/mob/char.png",
        }
    }
}

impl ItemData {
    pub fn new(stack: ItemStack) -> Self {
        Self { stack, age: 0, pickup_delay: 0, health: 5, hover_start: 0.0, twin: None }
    }
}

pub(super) struct Dimensions { pub width: f32, pub height: f32, pub anchor: Anchor }

/// Where the entity position sits inside its box.
pub(super) enum Anchor { Feet, Center, Eyes }
