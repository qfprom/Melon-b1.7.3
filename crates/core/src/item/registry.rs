// SWARM-STUB: copy of agent 9's file so the player can use it. On merge take agent 9's version.
//! Every item in Beta 1.7.3. Checked field by field against the jar by `tools/test_item_table_parity.py`.

use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material { Wood, Stone, Iron, Diamond, Gold }

impl Material {
    pub fn max_uses(self) -> i16 {
        match self { Self::Wood => 59, Self::Stone => 131, Self::Iron => 250, Self::Diamond => 1561, Self::Gold => 32 }
    }
    pub fn speed(self) -> f32 {
        match self { Self::Wood => 2.0, Self::Stone => 4.0, Self::Iron => 6.0, Self::Diamond => 8.0, Self::Gold => 12.0 }
    }
    pub fn attack_bonus(self) -> i32 {
        match self { Self::Wood | Self::Gold => 0, Self::Stone => 1, Self::Iron => 2, Self::Diamond => 3 }
    }
    pub fn harvest_level(self) -> i32 { self.attack_bonus() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolClass { Shovel, Pickaxe, Axe }

impl ToolClass {
    fn base_attack(self) -> i32 { match self { Self::Shovel => 1, Self::Pickaxe => 2, Self::Axe => 3 } }
    /// Blocks this tool digs at its material speed. Anything else digs at bare-hand speed.
    fn digs(self, block: u8) -> bool {
        match self {
            Self::Shovel => matches!(block, 2 | 3 | 12 | 13 | 60 | 78 | 80 | 82),
            Self::Pickaxe => matches!(block, 1 | 4 | 14 | 15 | 16 | 21 | 22 | 24 | 41 | 42 | 43 | 44 | 48 | 56 | 57 | 79 | 87),
            Self::Axe => matches!(block, 5 | 17 | 47 | 54),
        }
    }
}

/// What makes an item behave differently from a plain one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Plain,
    /// An item that places the block with the same ID.
    Block,
    Tool(ToolClass, Material),
    Sword(Material),
    Hoe(Material),
    Shears,
    /// `slot` 0 helmet to 3 boots; `texture` picks the armour sheet.
    Armor { slot: u8, points: i32, texture: u8 },
    /// `wolf`: tame wolves eat it.
    Food { heal: i32, wolf: bool },
    /// Food that leaves a bowl.
    Soup(i32),
    /// `fluid`: 0 empty, 8 water, 10 lava, -1 milk.
    Bucket { fluid: i16 },
    FlintAndSteel, Bow, Coal, Painting, Sign, Saddle, Redstone, Snowball, Boat, Egg, FishingRod, Dye, Bed, Map,
    Seeds { crop: u8 },
    /// Places a block that is not a block item: reeds, cake, repeater.
    PlaceBlock { block: u8 },
    Door { block: u8 },
    Minecart { kind: u8 },
    Record(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct ItemDef {
    pub id: i16,
    /// Translation key without its "item." or "tile." prefix. `None` for the two moving-piston blocks.
    pub key: Option<&'static str>,
    pub icon: i32,
    pub max_stack: i8,
    pub max_damage: i16,
    pub kind: ItemKind,
    /// The damage value picks a variant, so different values do not stack.
    pub subtypes: bool,
    /// Held like a tool instead of flat.
    pub full3d: bool,
    /// Held turned around (fishing rod).
    pub flipped: bool,
    /// Item left in the grid when this one is used up in crafting.
    pub container: Option<i16>,
}

impl ItemDef {
    /// Half-hearts of damage when hitting an entity.
    pub fn attack_damage(&self) -> i32 {
        match self.kind {
            ItemKind::Tool(class, m) => class.base_attack() + m.attack_bonus(),
            ItemKind::Sword(m) => 4 + 2 * m.attack_bonus(),
            _ => 1,
        }
    }
    pub fn heal(&self) -> Option<i32> {
        match self.kind { ItemKind::Food { heal, .. } | ItemKind::Soup(heal) => Some(heal), _ => None }
    }
    pub fn is_block(&self) -> bool { self.id < 256 }
}

pub const DYE_NAMES: [&str; 16] = [
    "black", "red", "green", "brown", "blue", "purple", "cyan", "silver", "gray", "pink", "lime", "yellow", "lightBlue",
    "magenta", "orange", "white",
];
/// RGB per dye damage value. Silver shares cyan's colour in Beta 1.7.3.
pub const DYE_COLORS: [u32; 16] = [
    0x1e1b1b, 0xb3312c, 0x3b511a, 0x51301a, 0x253192, 0x7b2fbe, 0x287697, 0x287697, 0x434343, 0xd88198, 0x41cd34, 0xdecf2a,
    0x6689d3, 0xc354cd, 0xeb8844, 0xf0f0f0,
];
const SLAB_NAMES: [&str; 4] = ["stone", "sand", "wood", "cobble"];

fn item(id: i16, key: &'static str, icon: i32, max_stack: i8, max_damage: i16, kind: ItemKind) -> ItemDef {
    ItemDef {
        id, key: Some(key), icon, max_stack, max_damage, kind,
        subtypes: matches!(kind, ItemKind::Coal | ItemKind::Dye),
        full3d: matches!(kind, ItemKind::Tool(..) | ItemKind::Sword(_) | ItemKind::Hoe(_) | ItemKind::FishingRod)
            || matches!(id, 280 | 352 | 353),
        flipped: kind == ItemKind::FishingRod,
        container: matches!(id, 326 | 327 | 335).then_some(325),
    }
}

fn block_item(id: i16) -> ItemDef {
    let key = BLOCK_KEYS[id as usize];
    ItemDef {
        id, key: (!key.is_empty()).then_some(key), icon: BLOCK_ICONS[id as usize], max_stack: 64, max_damage: 0,
        kind: ItemKind::Block, subtypes: matches!(id, 6 | 17 | 18 | 35 | 44), full3d: false, flipped: false, container: None,
    }
}

const BLOCK_ITEMS: i16 = 97;

struct Table { low: Vec<ItemDef>, records: [ItemDef; 2] }

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| Table {
        low: item_rows(),
        records: [item(2256, "record", 240, 1, 0, ItemKind::Record("13")), item(2257, "record", 241, 1, 0, ItemKind::Record("cat"))],
    })
}

/// The definition of an item or block item, or `None` when the ID is unused.
pub fn def(id: i16) -> Option<&'static ItemDef> {
    static BLOCKS: OnceLock<Vec<ItemDef>> = OnceLock::new();
    match id {
        1..BLOCK_ITEMS => Some(&BLOCKS.get_or_init(|| (0..BLOCK_ITEMS).map(block_item).collect())[id as usize]),
        256..=359 => Some(&table().low[id as usize - 256]),
        2256 | 2257 => Some(&table().records[id as usize - 2256]),
        _ => None,
    }
}

/// Item IDs that place the block with the same ID.
pub fn blocks_with_items() -> std::ops::Range<i16> { 1..BLOCK_ITEMS }

pub fn name_key(id: i16, damage: i16) -> String {
    let Some(d) = def(id) else { return String::new() };
    let key = d.key.unwrap_or("null");
    let variant = (damage & 15) as usize;
    match id {
        35 => format!("tile.cloth.{}", DYE_NAMES[15 - variant]),
        44 => format!("tile.stoneSlab.{}", SLAB_NAMES[variant & 3]),
        263 => if damage == 1 { "item.charcoal".into() } else { "item.coal".into() },
        351 => format!("item.dyePowder.{}", DYE_NAMES[variant]),
        _ if d.is_block() => format!("tile.{key}"),
        _ => format!("item.{key}"),
    }
}

/// Tile index for the item at this damage value.
pub fn icon(id: i16, damage: i16) -> i32 {
    let Some(d) = def(id) else { return 0 };
    let v = damage as i32;
    match id {
        6 => match v & 3 { 1 => 63, 2 => 79, _ => 15 },
        17 => match v { 1 => 116, 2 => 117, _ => 20 },
        // Fancy-graphics leaves. The opaque versions sit one tile to the right.
        18 => if v & 3 == 1 { 132 } else { 52 },
        35 => if v == 15 { 64 } else { 113 + (v >> 3) + (v & 7) * 16 },
        44 => match v { 0 => 5, 1 => 192, 2 => 4, 3 => 16, _ => 6 },
        351 => d.icon + v % 8 * 16 + v / 8,
        _ => d.icon,
    }
}

/// Block metadata an item stores when it places its block.
pub fn placed_meta(id: i16, damage: i16) -> i16 {
    match id { 6 | 17 | 35 | 44 => damage, 18 => damage | 8, 29 | 33 => 7, _ => 0 }
}

/// Dig speed multiplier of the held item against a block; 1.0 is a bare hand.
pub fn dig_speed(id: i16, block: u8) -> f32 {
    match def(id).map(|d| d.kind) {
        Some(ItemKind::Tool(class, m)) if class.digs(block) => m.speed(),
        Some(ItemKind::Sword(_)) => if block == 30 { 15.0 } else { 1.5 },
        Some(ItemKind::Shears) => match block { 18 | 30 => 15.0, 35 => 5.0, _ => 1.0 },
        _ => 1.0,
    }
}

/// Does this item make a block that needs a tool drop something?
pub fn can_harvest(id: i16, block: u8) -> bool {
    match def(id).map(|d| d.kind) {
        Some(ItemKind::Tool(ToolClass::Shovel, _)) => matches!(block, 78 | 80),
        Some(ItemKind::Tool(ToolClass::Pickaxe, m)) => {
            let needed = match block {
                49 => 3,
                14 | 41 | 56 | 57 | 73 | 74 => 2,
                15 | 21 | 22 | 42 => 1,
                1 | 4 | 7 | 16 | 23 | 24 | 43 | 44 | 45 | 48 | 52 | 61 | 62 | 67 | 70 | 71 | 87 | 89 => 0,
                _ => return false,
            };
            m.harvest_level() >= needed
        }
        Some(ItemKind::Sword(_) | ItemKind::Shears) => block == 30,
        _ => false,
    }
}

const BLOCK_KEYS: [&str; BLOCK_ITEMS as usize] = [
    "", "stone", "grass", "dirt", "stonebrick", "wood", "sapling", "bedrock", "water", "water", "lava", "lava", "sand",
    "gravel", "oreGold", "oreIron", "oreCoal", "log", "leaves", "sponge", "glass", "oreLapis", "blockLapis",
    "dispenser", "sandStone", "musicBlock", "bed", "goldenRail", "detectorRail", "pistonStickyBase", "web", "tallgrass",
    "deadbush", "pistonBase", "", "cloth", "", "flower", "rose", "mushroom", "mushroom", "blockGold", "blockIron",
    "stoneSlab", "stoneSlab", "brick", "tnt", "bookshelf", "stoneMoss", "obsidian", "torch", "fire", "mobSpawner",
    "stairsWood", "chest", "redstoneDust", "oreDiamond", "blockDiamond", "workbench", "crops", "farmland", "furnace",
    "furnace", "sign", "doorWood", "ladder", "rail", "stairsStone", "sign", "lever", "pressurePlate", "doorIron",
    "pressurePlate", "oreRedstone", "oreRedstone", "notGate", "notGate", "button", "snow", "ice", "snow", "cactus",
    "clay", "reeds", "jukebox", "fence", "pumpkin", "hellrock", "hellsand", "lightgem", "portal", "litpumpkin", "cake",
    "diode", "diode", "lockedchest", "trapdoor",
];
/// Tile of the face shown in the inventory when the block is drawn flat.
const BLOCK_ICONS: [i32; BLOCK_ITEMS as usize] = [
    0, 1, 3, 2, 16, 4, 15, 17, 206, 206, 238, 238, 18, 19, 32, 33, 34, 20, 52, 48, 49, 160, 144, 45, 192, 74, 134, 179,
    195, 106, 11, 39, 55, 107, 107, 113, 0, 13, 12, 29, 28, 23, 22, 5, 5, 7, 8, 35, 36, 37, 80, 31, 65, 4, 26, 164, 50,
    24, 60, 88, 87, 45, 45, 4, 97, 83, 128, 16, 4, 96, 1, 98, 4, 51, 51, 115, 99, 1, 66, 67, 66, 70, 72, 73, 74, 4, 118,
    103, 104, 105, 14, 118, 122, 5, 5, 26, 84,
];

#[rustfmt::skip]
fn item_rows() -> Vec<ItemDef> {
    use ToolClass::{Axe, Pickaxe, Shovel};
    vec![
        item(256, "shovelIron", 82, 1, 250, ItemKind::Tool(Shovel, Material::Iron)),
        item(257, "pickaxeIron", 98, 1, 250, ItemKind::Tool(Pickaxe, Material::Iron)),
        item(258, "hatchetIron", 114, 1, 250, ItemKind::Tool(Axe, Material::Iron)),
        item(259, "flintAndSteel", 5, 1, 64, ItemKind::FlintAndSteel),
        item(260, "apple", 10, 1, 0, ItemKind::Food { heal: 4, wolf: false }),
        item(261, "bow", 21, 1, 0, ItemKind::Bow),
        item(262, "arrow", 37, 64, 0, ItemKind::Plain),
        item(263, "coal", 7, 64, 0, ItemKind::Coal),
        item(264, "emerald", 55, 64, 0, ItemKind::Plain),
        item(265, "ingotIron", 23, 64, 0, ItemKind::Plain),
        item(266, "ingotGold", 39, 64, 0, ItemKind::Plain),
        item(267, "swordIron", 66, 1, 250, ItemKind::Sword(Material::Iron)),
        item(268, "swordWood", 64, 1, 59, ItemKind::Sword(Material::Wood)),
        item(269, "shovelWood", 80, 1, 59, ItemKind::Tool(Shovel, Material::Wood)),
        item(270, "pickaxeWood", 96, 1, 59, ItemKind::Tool(Pickaxe, Material::Wood)),
        item(271, "hatchetWood", 112, 1, 59, ItemKind::Tool(Axe, Material::Wood)),
        item(272, "swordStone", 65, 1, 131, ItemKind::Sword(Material::Stone)),
        item(273, "shovelStone", 81, 1, 131, ItemKind::Tool(Shovel, Material::Stone)),
        item(274, "pickaxeStone", 97, 1, 131, ItemKind::Tool(Pickaxe, Material::Stone)),
        item(275, "hatchetStone", 113, 1, 131, ItemKind::Tool(Axe, Material::Stone)),
        item(276, "swordDiamond", 67, 1, 1561, ItemKind::Sword(Material::Diamond)),
        item(277, "shovelDiamond", 83, 1, 1561, ItemKind::Tool(Shovel, Material::Diamond)),
        item(278, "pickaxeDiamond", 99, 1, 1561, ItemKind::Tool(Pickaxe, Material::Diamond)),
        item(279, "hatchetDiamond", 115, 1, 1561, ItemKind::Tool(Axe, Material::Diamond)),
        item(280, "stick", 53, 64, 0, ItemKind::Plain),
        item(281, "bowl", 71, 64, 0, ItemKind::Plain),
        item(282, "mushroomStew", 72, 1, 0, ItemKind::Soup(10)),
        item(283, "swordGold", 68, 1, 32, ItemKind::Sword(Material::Gold)),
        item(284, "shovelGold", 84, 1, 32, ItemKind::Tool(Shovel, Material::Gold)),
        item(285, "pickaxeGold", 100, 1, 32, ItemKind::Tool(Pickaxe, Material::Gold)),
        item(286, "hatchetGold", 116, 1, 32, ItemKind::Tool(Axe, Material::Gold)),
        item(287, "string", 8, 64, 0, ItemKind::Plain),
        item(288, "feather", 24, 64, 0, ItemKind::Plain),
        item(289, "sulphur", 40, 64, 0, ItemKind::Plain),
        item(290, "hoeWood", 128, 1, 59, ItemKind::Hoe(Material::Wood)),
        item(291, "hoeStone", 129, 1, 131, ItemKind::Hoe(Material::Stone)),
        item(292, "hoeIron", 130, 1, 250, ItemKind::Hoe(Material::Iron)),
        item(293, "hoeDiamond", 131, 1, 1561, ItemKind::Hoe(Material::Diamond)),
        item(294, "hoeGold", 132, 1, 32, ItemKind::Hoe(Material::Gold)),
        item(295, "seeds", 9, 64, 0, ItemKind::Seeds { crop: 59 }),
        item(296, "wheat", 25, 64, 0, ItemKind::Plain),
        item(297, "bread", 41, 1, 0, ItemKind::Food { heal: 5, wolf: false }),
        item(298, "helmetCloth", 0, 1, 33, ItemKind::Armor { slot: 0, points: 3, texture: 0 }),
        item(299, "chestplateCloth", 16, 1, 48, ItemKind::Armor { slot: 1, points: 8, texture: 0 }),
        item(300, "leggingsCloth", 32, 1, 45, ItemKind::Armor { slot: 2, points: 6, texture: 0 }),
        item(301, "bootsCloth", 48, 1, 39, ItemKind::Armor { slot: 3, points: 3, texture: 0 }),
        item(302, "helmetChain", 1, 1, 66, ItemKind::Armor { slot: 0, points: 3, texture: 1 }),
        item(303, "chestplateChain", 17, 1, 96, ItemKind::Armor { slot: 1, points: 8, texture: 1 }),
        item(304, "leggingsChain", 33, 1, 90, ItemKind::Armor { slot: 2, points: 6, texture: 1 }),
        item(305, "bootsChain", 49, 1, 78, ItemKind::Armor { slot: 3, points: 3, texture: 1 }),
        item(306, "helmetIron", 2, 1, 132, ItemKind::Armor { slot: 0, points: 3, texture: 2 }),
        item(307, "chestplateIron", 18, 1, 192, ItemKind::Armor { slot: 1, points: 8, texture: 2 }),
        item(308, "leggingsIron", 34, 1, 180, ItemKind::Armor { slot: 2, points: 6, texture: 2 }),
        item(309, "bootsIron", 50, 1, 156, ItemKind::Armor { slot: 3, points: 3, texture: 2 }),
        item(310, "helmetDiamond", 3, 1, 264, ItemKind::Armor { slot: 0, points: 3, texture: 3 }),
        item(311, "chestplateDiamond", 19, 1, 384, ItemKind::Armor { slot: 1, points: 8, texture: 3 }),
        item(312, "leggingsDiamond", 35, 1, 360, ItemKind::Armor { slot: 2, points: 6, texture: 3 }),
        item(313, "bootsDiamond", 51, 1, 312, ItemKind::Armor { slot: 3, points: 3, texture: 3 }),
        item(314, "helmetGold", 4, 1, 66, ItemKind::Armor { slot: 0, points: 3, texture: 4 }),
        item(315, "chestplateGold", 20, 1, 96, ItemKind::Armor { slot: 1, points: 8, texture: 4 }),
        item(316, "leggingsGold", 36, 1, 90, ItemKind::Armor { slot: 2, points: 6, texture: 4 }),
        item(317, "bootsGold", 52, 1, 78, ItemKind::Armor { slot: 3, points: 3, texture: 4 }),
        item(318, "flint", 6, 64, 0, ItemKind::Plain),
        item(319, "porkchopRaw", 87, 1, 0, ItemKind::Food { heal: 3, wolf: true }),
        item(320, "porkchopCooked", 88, 1, 0, ItemKind::Food { heal: 8, wolf: true }),
        item(321, "painting", 26, 64, 0, ItemKind::Painting),
        item(322, "appleGold", 11, 1, 0, ItemKind::Food { heal: 42, wolf: false }),
        item(323, "sign", 42, 1, 0, ItemKind::Sign),
        item(324, "doorWood", 43, 1, 0, ItemKind::Door { block: 64 }),
        item(325, "bucket", 74, 1, 0, ItemKind::Bucket { fluid: 0 }),
        item(326, "bucketWater", 75, 1, 0, ItemKind::Bucket { fluid: 8 }),
        item(327, "bucketLava", 76, 1, 0, ItemKind::Bucket { fluid: 10 }),
        item(328, "minecart", 135, 1, 0, ItemKind::Minecart { kind: 0 }),
        item(329, "saddle", 104, 1, 0, ItemKind::Saddle),
        item(330, "doorIron", 44, 1, 0, ItemKind::Door { block: 71 }),
        item(331, "redstone", 56, 64, 0, ItemKind::Redstone),
        item(332, "snowball", 14, 16, 0, ItemKind::Snowball),
        item(333, "boat", 136, 1, 0, ItemKind::Boat),
        item(334, "leather", 103, 64, 0, ItemKind::Plain),
        item(335, "milk", 77, 1, 0, ItemKind::Bucket { fluid: -1 }),
        item(336, "brick", 22, 64, 0, ItemKind::Plain),
        item(337, "clay", 57, 64, 0, ItemKind::Plain),
        item(338, "reeds", 27, 64, 0, ItemKind::PlaceBlock { block: 83 }),
        item(339, "paper", 58, 64, 0, ItemKind::Plain),
        item(340, "book", 59, 64, 0, ItemKind::Plain),
        item(341, "slimeball", 30, 64, 0, ItemKind::Plain),
        item(342, "minecartChest", 151, 1, 0, ItemKind::Minecart { kind: 1 }),
        item(343, "minecartFurnace", 167, 1, 0, ItemKind::Minecart { kind: 2 }),
        item(344, "egg", 12, 16, 0, ItemKind::Egg),
        item(345, "compass", 54, 64, 0, ItemKind::Plain),
        item(346, "fishingRod", 69, 1, 64, ItemKind::FishingRod),
        item(347, "clock", 70, 64, 0, ItemKind::Plain),
        item(348, "yellowDust", 73, 64, 0, ItemKind::Plain),
        item(349, "fishRaw", 89, 1, 0, ItemKind::Food { heal: 2, wolf: false }),
        item(350, "fishCooked", 90, 1, 0, ItemKind::Food { heal: 5, wolf: false }),
        item(351, "dyePowder", 78, 64, 0, ItemKind::Dye),
        item(352, "bone", 28, 64, 0, ItemKind::Plain),
        item(353, "sugar", 13, 64, 0, ItemKind::Plain),
        item(354, "cake", 29, 1, 0, ItemKind::PlaceBlock { block: 92 }),
        item(355, "bed", 45, 1, 0, ItemKind::Bed),
        item(356, "diode", 86, 64, 0, ItemKind::PlaceBlock { block: 93 }),
        item(357, "cookie", 92, 8, 0, ItemKind::Food { heal: 1, wolf: false }),
        item(358, "map", 60, 1, 0, ItemKind::Map),
        item(359, "shears", 93, 1, 238, ItemKind::Shears),
    ]
}
