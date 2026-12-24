//! Entities and players in NBT. Names, types and load-time clamps match the game.
//!
//! Records hold what the game holds just after loading. For a live entity, `pos[1]` is the
//! entity's y plus its smoothed step offset (`ySize`), as the game writes it.

use super::item::{expect_compound, read_slots, write_slots, ItemRecord};
use crate::nbt::{Compound, NbtTag};
use crate::{MelonError, Result};

pub const MINECART_SLOTS: usize = 27;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EntityBase {
    pub pos: [f64; 3],
    pub motion: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fall_distance: f32,
    pub fire: i16,
    pub air: i16,
    pub on_ground: bool,
}

impl EntityBase {
    fn from_nbt(c: &Compound) -> Result<Self> {
        // The game drops any motion component faster than 10 blocks per tick.
        let slow = |v: f64| if v.abs() > 10.0 { 0.0 } else { v };
        let motion = c.list("Motion")?;
        let pos = c.list("Pos")?;
        let rotation = c.list("Rotation")?;
        Ok(Self {
            motion: [slow(double_at(motion, 0)?), slow(double_at(motion, 1)?), slow(double_at(motion, 2)?)],
            pos: [double_at(pos, 0)?, double_at(pos, 1)?, double_at(pos, 2)?],
            // As saved, with every full turn in it. `Entity::place_exactly` starts drawing there, then wraps.
            yaw: float_at(rotation, 0)?,
            pitch: float_at(rotation, 1)?,
            fall_distance: c.float("FallDistance")?,
            fire: c.short("Fire")?,
            air: c.short("Air")?,
            on_ground: c.bool("OnGround")?,
        })
    }

    fn write(&self, c: &mut Compound) {
        c.put("Pos", self.pos.map(NbtTag::Double).to_vec());
        c.put("Motion", self.motion.map(NbtTag::Double).to_vec());
        c.put("Rotation", vec![NbtTag::Float(self.yaw), NbtTag::Float(self.pitch)]);
        c.put("FallDistance", self.fall_distance);
        c.put("Fire", self.fire);
        c.put("Air", self.air);
        c.put("OnGround", self.on_ground);
    }
}

fn double_at(list: &[NbtTag], i: usize) -> Result<f64> {
    match list.get(i) {
        Some(NbtTag::Double(v)) => Ok(*v),
        _ => Err(MelonError::Parse(format!("entity list has no double at {i}"))),
    }
}
fn float_at(list: &[NbtTag], i: usize) -> Result<f32> {
    match list.get(i) {
        Some(NbtTag::Float(v)) => Ok(*v),
        _ => Err(MelonError::Parse(format!("entity list has no float at {i}"))),
    }
}

/// Fields shared by everything with health.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LivingRecord {
    pub health: i16,
    pub hurt_time: i16,
    pub death_time: i16,
    pub attack_time: i16,
}

impl LivingRecord {
    fn from_nbt(c: &Compound) -> Result<Self> {
        let health = if c.contains_key("Health") { c.short("Health")? } else { 10 };
        Ok(Self { health, hurt_time: c.short("HurtTime")?, death_time: c.short("DeathTime")?, attack_time: c.short("AttackTime")? })
    }
    fn write(&self, c: &mut Compound) {
        c.put("Health", self.health);
        c.put("HurtTime", self.hurt_time);
        c.put("DeathTime", self.death_time);
        c.put("AttackTime", self.attack_time);
    }
}

/// Fields shared by arrows and snowballs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StuckRecord {
    pub tile: [i16; 3],
    pub in_tile: u8,
    pub shake: u8,
    pub in_ground: bool,
}

impl StuckRecord {
    fn from_nbt(c: &Compound) -> Result<Self> {
        Ok(Self {
            tile: [c.short("xTile")?, c.short("yTile")?, c.short("zTile")?],
            in_tile: c.byte("inTile")? as u8,
            shake: c.byte("shake")? as u8,
            in_ground: c.byte("inGround")? == 1,
        })
    }
    fn write(&self, c: &mut Compound) {
        c.put("xTile", self.tile[0]);
        c.put("yTile", self.tile[1]);
        c.put("zTile", self.tile[2]);
        c.put("inTile", self.in_tile as i8);
        c.put("shake", self.shake as i8);
        c.put("inGround", self.in_ground);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MinecartRecord {
    Empty,
    Chest(Vec<Option<ItemRecord>>),
    Furnace { push_x: f64, push_z: f64, fuel: i16 },
    /// Any other `Type`. The game keeps the number.
    Unknown(i32),
}

/// Paintings: name, width and height in pixels, in the game's order.
pub const PAINTINGS: [(&str, i32, i32); 25] = [
    ("Kebab", 16, 16), ("Aztec", 16, 16), ("Alban", 16, 16), ("Aztec2", 16, 16), ("Bomb", 16, 16),
    ("Plant", 16, 16), ("Wasteland", 16, 16), ("Pool", 32, 16), ("Courbet", 32, 16), ("Sea", 32, 16),
    ("Sunset", 32, 16), ("Creebet", 32, 16), ("Wanderer", 16, 32), ("Graham", 16, 32), ("Match", 32, 32),
    ("Bust", 32, 32), ("Stage", 32, 32), ("Void", 32, 32), ("SkullAndRoses", 32, 32), ("Fighters", 64, 32),
    ("Pointer", 64, 64), ("Pigscene", 64, 64), ("BurningSkull", 64, 64), ("Skeleton", 64, 48), ("DonkeyKong", 64, 48),
];

/// Centre of a painting hung on side `dir` of the wall block `tile`.
pub fn painting_position(dir: i8, width: i32, height: i32, tile: [i32; 3]) -> [f64; 3] {
    let shift = |size: i32| if size == 32 || size == 64 { 0.5f32 } else { 0.0 };
    let [mut x, y, mut z] = tile.map(|v| v as f32 + 0.5);
    match dir {
        0 => { z -= 0.5625; x -= shift(width); }
        1 => { x -= 0.5625; z += shift(width); }
        2 => { z += 0.5625; x += shift(width); }
        3 => { x += 0.5625; z -= shift(width); }
        _ => {}
    }
    [x as f64, (y + shift(height)) as f64, z as f64]
}

#[derive(Debug, Clone, PartialEq)]
pub enum EntityData {
    /// `health` is saved through a signed byte.
    Item { health: u8, age: i16, stack: ItemRecord },
    /// `motive` indexes `PAINTINGS`.
    Painting { dir: i8, motive: usize, tile: [i32; 3] },
    Arrow { stuck: StuckRecord, in_data: u8, from_player: bool },
    Snowball(StuckRecord),
    PrimedTnt { fuse: i8 },
    FallingSand { tile: u8 },
    Minecart(MinecartRecord),
    Boat,
    /// Mobs with nothing beyond the living fields. `name` is one of `PLAIN_MOBS`.
    Mob { name: &'static str, living: LivingRecord },
    Creeper { living: LivingRecord, powered: bool },
    /// `size` is 1, 2 or 4 for natural slimes. The file holds `size - 1`.
    Slime { living: LivingRecord, size: i8 },
    PigZombie { living: LivingRecord, anger: i16 },
    Pig { living: LivingRecord, saddle: bool },
    Sheep { living: LivingRecord, sheared: bool, color: u8 },
    /// A wolf is tame when `owner` is not empty.
    Wolf { living: LivingRecord, angry: bool, sitting: bool, owner: String },
}

/// "Monster" is a registered base class and never occurs naturally. "Mob" is registered too, but the
/// game cannot create one.
pub const PLAIN_MOBS: [&str; 9] =
    ["Monster", "Skeleton", "Spider", "Giant", "Zombie", "Ghast", "Cow", "Chicken", "Squid"];

#[derive(Debug, Clone, PartialEq)]
pub struct EntityRecord {
    pub base: EntityBase,
    pub data: EntityData,
}

impl EntityData {
    /// The `id` string. Entities without one here (thrown eggs, fireballs, fish hooks, lightning,
    /// other players) are never saved.
    pub fn id(&self) -> &'static str {
        match self {
            Self::Item { .. } => "Item",
            Self::Painting { .. } => "Painting",
            Self::Arrow { .. } => "Arrow",
            Self::Snowball(_) => "Snowball",
            Self::PrimedTnt { .. } => "PrimedTnt",
            Self::FallingSand { .. } => "FallingSand",
            Self::Minecart(_) => "Minecart",
            Self::Boat => "Boat",
            Self::Mob { name, .. } => name,
            Self::Creeper { .. } => "Creeper",
            Self::Slime { .. } => "Slime",
            Self::PigZombie { .. } => "PigZombie",
            Self::Pig { .. } => "Pig",
            Self::Sheep { .. } => "Sheep",
            Self::Wolf { .. } => "Wolf",
        }
    }
}

impl EntityRecord {
    /// `None` for an id the game does not know: it skips those.
    pub fn from_nbt(c: &Compound) -> Result<Option<Self>> {
        let id = c.string("id")?;
        let living = || LivingRecord::from_nbt(c);
        let data = match id {
            "Item" => EntityData::Item {
                health: c.short("Health")? as u8,
                age: c.short("Age")?,
                stack: c.compound("Item")?.map_or(Ok(ItemRecord::default()), ItemRecord::from_nbt)?,
            },
            "Painting" => {
                let name = c.string("Motive")?;
                EntityData::Painting {
                    dir: c.byte("Dir")?,
                    motive: PAINTINGS.iter().position(|p| p.0 == name).unwrap_or(0),
                    tile: [c.int("TileX")?, c.int("TileY")?, c.int("TileZ")?],
                }
            }
            "Arrow" => EntityData::Arrow {
                stuck: StuckRecord::from_nbt(c)?,
                in_data: c.byte("inData")? as u8,
                from_player: c.bool("player")?,
            },
            "Snowball" => EntityData::Snowball(StuckRecord::from_nbt(c)?),
            "PrimedTnt" => EntityData::PrimedTnt { fuse: c.byte("Fuse")? },
            "FallingSand" => EntityData::FallingSand { tile: c.byte("Tile")? as u8 },
            "Minecart" => EntityData::Minecart(match c.int("Type")? {
                0 => MinecartRecord::Empty,
                1 => MinecartRecord::Chest(read_slots(c.list("Items")?, MINECART_SLOTS)?),
                2 => MinecartRecord::Furnace { push_x: c.double("PushX")?, push_z: c.double("PushZ")?, fuel: c.short("Fuel")? },
                other => MinecartRecord::Unknown(other),
            }),
            "Boat" => EntityData::Boat,
            "Creeper" => EntityData::Creeper { living: living()?, powered: c.bool("powered")? },
            "Slime" => {
                // Setting the size also sets the health, so the saved health is lost.
                let size = c.int("Size")?.wrapping_add(1);
                let living = LivingRecord { health: size.wrapping_mul(size) as i16, ..living()? };
                EntityData::Slime { living, size: size as i8 }
            }
            "PigZombie" => EntityData::PigZombie { living: living()?, anger: c.short("Anger")? },
            "Pig" => EntityData::Pig { living: living()?, saddle: c.bool("Saddle")? },
            "Sheep" => EntityData::Sheep { living: living()?, sheared: c.bool("Sheared")?, color: c.byte("Color")? as u8 & 15 },
            "Wolf" => EntityData::Wolf {
                living: living()?,
                angry: c.bool("Angry")?,
                sitting: c.bool("Sitting")?,
                owner: c.string("Owner")?.to_string(),
            },
            _ => match PLAIN_MOBS.iter().find(|&&m| m == id) {
                Some(name) => EntityData::Mob { name, living: living()? },
                None => return Ok(None),
            },
        };
        let mut base = EntityBase::from_nbt(c)?;
        if let EntityData::Painting { dir, motive, tile } = data {
            // A loaded painting snaps to its wall.
            let (_, width, height) = PAINTINGS[motive];
            base.pos = painting_position(dir, width, height, tile);
            base.yaw = (dir as i32 * 90) as f32;
        }
        Ok(Some(Self { base, data }))
    }

    pub fn to_nbt(&self) -> Compound {
        let mut c = Compound::new();
        c.put("id", self.data.id());
        self.base.write(&mut c);
        match &self.data {
            EntityData::Item { health, age, stack } => {
                c.put("Health", *health as i8 as i16);
                c.put("Age", *age);
                let mut item = Compound::new();
                stack.write(&mut item);
                c.put("Item", item);
            }
            EntityData::Painting { dir, motive, tile } => {
                c.put("Dir", *dir);
                c.put("Motive", PAINTINGS[*motive].0);
                c.put("TileX", tile[0]);
                c.put("TileY", tile[1]);
                c.put("TileZ", tile[2]);
            }
            EntityData::Arrow { stuck, in_data, from_player } => {
                stuck.write(&mut c);
                c.put("inData", *in_data as i8);
                c.put("player", *from_player);
            }
            EntityData::Snowball(stuck) => stuck.write(&mut c),
            EntityData::PrimedTnt { fuse } => c.put("Fuse", *fuse),
            EntityData::FallingSand { tile } => c.put("Tile", *tile as i8),
            EntityData::Minecart(cart) => match cart {
                MinecartRecord::Empty => c.put("Type", 0),
                MinecartRecord::Unknown(ty) => c.put("Type", *ty),
                MinecartRecord::Chest(items) => {
                    c.put("Type", 1);
                    let mut list = Vec::new();
                    write_slots(items, 0, &mut list);
                    c.put("Items", list);
                }
                MinecartRecord::Furnace { push_x, push_z, fuel } => {
                    c.put("Type", 2);
                    c.put("PushX", *push_x);
                    c.put("PushZ", *push_z);
                    c.put("Fuel", *fuel);
                }
            },
            EntityData::Boat => {}
            EntityData::Mob { living, .. } => living.write(&mut c),
            EntityData::Creeper { living, powered } => {
                living.write(&mut c);
                if *powered { c.put("powered", true); }
            }
            EntityData::Slime { living, size } => {
                living.write(&mut c);
                c.put("Size", *size as i32 - 1);
            }
            EntityData::PigZombie { living, anger } => {
                living.write(&mut c);
                c.put("Anger", *anger);
            }
            EntityData::Pig { living, saddle } => {
                living.write(&mut c);
                c.put("Saddle", *saddle);
            }
            EntityData::Sheep { living, sheared, color } => {
                living.write(&mut c);
                c.put("Sheared", *sheared);
                c.put("Color", *color as i8);
            }
            EntityData::Wolf { living, angry, sitting, owner } => {
                living.write(&mut c);
                c.put("Angry", *angry);
                c.put("Sitting", *sitting);
                c.put("Owner", owner.as_str());
            }
        }
        c
    }

    /// Which of a chunk's 8 entity lists holds this entity. The game saves list 0 first.
    pub fn chunk_section(&self) -> usize { ((self.base.pos[1] / 16.0).floor() as i32).clamp(0, 7) as usize }
}

/// The `Player` tag of level.dat, and the root of `players/<name>.dat` on a server.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerRecord {
    pub base: EntityBase,
    pub living: LivingRecord,
    /// 36 slots, the hotbar first.
    pub main: Vec<Option<ItemRecord>>,
    /// 4 slots, boots first. Saved as slots 100..103.
    pub armor: Vec<Option<ItemRecord>>,
    pub dimension: i32,
    pub sleeping: bool,
    pub sleep_timer: i16,
    /// Bed position, when one is set.
    pub spawn: Option<[i32; 3]>,
    pub score: i32,
}

impl Default for PlayerRecord {
    fn default() -> Self {
        Self {
            base: EntityBase { air: 300, ..Default::default() },
            living: LivingRecord { health: 20, ..Default::default() },
            main: vec![None; 36],
            armor: vec![None; 4],
            dimension: 0,
            sleeping: false,
            sleep_timer: 0,
            spawn: None,
            score: 0,
        }
    }
}

impl PlayerRecord {
    /// `known_item` says whether an item id exists. The game drops stacks of unknown items.
    pub fn from_nbt(c: &Compound, known_item: impl Fn(i16) -> bool) -> Result<Self> {
        let mut main = vec![None; 36];
        let mut armor = vec![None; 4];
        for tag in c.list("Inventory")? {
            let stack = expect_compound(tag)?;
            let item = ItemRecord::from_nbt(stack)?;
            if !known_item(item.id) { continue; }
            match stack.byte("Slot")? as u8 as usize {
                slot @ 0..=35 => main[slot] = Some(item),
                slot @ 100..=103 => armor[slot - 100] = Some(item),
                _ => {}
            }
        }
        let has_spawn = ["SpawnX", "SpawnY", "SpawnZ"].iter().all(|k| c.contains_key(k));
        Ok(Self {
            base: EntityBase::from_nbt(c)?,
            living: LivingRecord::from_nbt(c)?,
            main,
            armor,
            dimension: c.int("Dimension")?,
            sleeping: c.bool("Sleeping")?,
            sleep_timer: c.short("SleepTimer")?,
            spawn: if has_spawn { Some([c.int("SpawnX")?, c.int("SpawnY")?, c.int("SpawnZ")?]) } else { None },
            score: c.int("Score")?,
        })
    }

    /// A player saved asleep is woken as soon as it loads. Live code must also move it off the bed
    /// when the block at its feet is one.
    pub fn wake(&mut self) {
        if self.sleeping {
            self.sleeping = false;
            self.sleep_timer = 0;
        }
    }

    pub fn to_nbt(&self) -> Compound {
        let mut c = Compound::new();
        self.base.write(&mut c);
        self.living.write(&mut c);
        let mut inventory = Vec::new();
        write_slots(&self.main, 0, &mut inventory);
        write_slots(&self.armor, 100, &mut inventory);
        c.put("Inventory", inventory);
        c.put("Dimension", self.dimension);
        c.put("Sleeping", self.sleeping);
        c.put("SleepTimer", self.sleep_timer);
        if let Some([x, y, z]) = self.spawn {
            c.put("SpawnX", x);
            c.put("SpawnY", y);
            c.put("SpawnZ", z);
        }
        c.put("Score", self.score);
        c
    }
}
