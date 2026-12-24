//! Statistics and achievements: the registry, the counters and how the values are shown.
//!
//! A statistic is its number in the save format. Translation keys are `stat.<name>` for the general
//! ones and `achievement.<name>` (plus `.desc`) for achievements. Saving belongs to `crate::save`.

use crate::container::MadeIn;
use crate::item::{def, ItemKind};
use std::collections::BTreeMap;

pub type StatId = i32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format { Count, Time, Distance }

/// A line of the "General" page of the statistics screen.
#[derive(Debug, Clone, Copy)]
pub struct GeneralStat { pub id: StatId, pub name: &'static str, pub format: Format }

macro_rules! general_stats {
    ($($konst:ident = $id:literal, $name:literal, $format:ident;)*) => {
        $(pub const $konst: StatId = $id;)*
        /// In the order of the statistics screen.
        pub const GENERAL: &[GeneralStat] = &[$(GeneralStat { id: $id, name: $name, format: Format::$format }),*];
    };
}

general_stats! {
    START_GAME = 1000, "startGame", Count;
    CREATE_WORLD = 1001, "createWorld", Count;
    LOAD_WORLD = 1002, "loadWorld", Count;
    JOIN_MULTIPLAYER = 1003, "joinMultiplayer", Count;
    LEAVE_GAME = 1004, "leaveGame", Count;
    PLAY_ONE_MINUTE = 1100, "playOneMinute", Time;
    WALK_ONE_CM = 2000, "walkOneCm", Distance;
    SWIM_ONE_CM = 2001, "swimOneCm", Distance;
    FALL_ONE_CM = 2002, "fallOneCm", Distance;
    CLIMB_ONE_CM = 2003, "climbOneCm", Distance;
    FLY_ONE_CM = 2004, "flyOneCm", Distance;
    DIVE_ONE_CM = 2005, "diveOneCm", Distance;
    MINECART_ONE_CM = 2006, "minecartOneCm", Distance;
    BOAT_ONE_CM = 2007, "boatOneCm", Distance;
    PIG_ONE_CM = 2008, "pigOneCm", Distance;
    JUMP = 2010, "jump", Count;
    DROP = 2011, "drop", Count;
    DAMAGE_DEALT = 2020, "damageDealt", Count;
    DAMAGE_TAKEN = 2021, "damageTaken", Count;
    DEATHS = 2022, "deaths", Count;
    MOB_KILLS = 2023, "mobKills", Count;
    PLAYER_KILLS = 2024, "playerKills", Count;
    FISH_CAUGHT = 2025, "fishCaught", Count;
}

const MINED: StatId = 0x100_0000;
const CRAFTED: StatId = 0x101_0000;
const USED: StatId = 0x102_0000;
const BROKEN: StatId = 0x103_0000;
const ACHIEVEMENT: StatId = 0x50_0000;

/// Blocks that count as one: (variant, main form). Flowing and still lava stay apart.
const SAME_BLOCK: [(i16, i16); 10] =
    [(9, 8), (91, 86), (62, 61), (74, 73), (94, 93), (76, 75), (40, 39), (43, 44), (2, 3), (60, 3)];

/// Statistic of an item in one group, following [`SAME_BLOCK`]: the variant counts for the main form, unless
/// only the variant is in the group; then the main form counts for the variant.
fn grouped(base: StatId, id: i16, member: impl Fn(i16) -> bool) -> Option<StatId> {
    for (variant, main) in SAME_BLOCK {
        if id != variant && id != main { continue; }
        if member(main) { return Some(base + main as i32); }
        if member(variant) { return Some(base + variant as i32); }
    }
    member(id).then_some(base + id as i32)
}

fn mined_member(id: i16) -> bool {
    (1..=95).contains(&id)
        && !matches!(id, 7..=11 | 18 | 26 | 51 | 52 | 55 | 59 | 63 | 64 | 68 | 71 | 83 | 92..=94)
}

fn crafted_member(id: i16) -> bool {
    crate::crafting::recipes().iter().any(|r| r.output.id == id) || (1..=359).any(|i| crate::furnace::smelt_result(i).is_some_and(|s| s.id == id))
}

pub fn mined(block: u8) -> Option<StatId> { grouped(MINED, block as i16, mined_member) }
pub fn crafted(item: i16) -> Option<StatId> { grouped(CRAFTED, item, crafted_member) }
pub fn used(item: i16) -> Option<StatId> { grouped(USED, item, |i| def(i).is_some()) }
pub fn broken(item: i16) -> Option<StatId> { grouped(BROKEN, item, |i| def(i).is_some_and(|d| d.max_damage > 0 && !d.subtypes)) }

/// Rows of the "Blocks" page: block IDs with their own mining statistic.
pub fn block_rows() -> Vec<i16> { (1..=95).filter(|&id| mined(id as u8) == Some(MINED + id as i32)).collect() }

/// Rows of the "Items" page.
pub fn item_rows() -> Vec<i16> { (256..=2257).filter(|&id| def(id).is_some_and(|d| d.kind != ItemKind::Block)).collect() }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Achievement {
    pub id: StatId,
    pub name: &'static str,
    /// Cell on the achievements map.
    pub column: i32,
    pub row: i32,
    /// Item or block shown as the icon.
    pub icon: i16,
    pub parent: Option<StatId>,
    /// Drawn with the spiked frame.
    pub special: bool,
}

const fn goal(n: i32, name: &'static str, column: i32, row: i32, icon: i16, parent: i32) -> Achievement {
    let parent = if parent < 0 { None } else { Some(ACHIEVEMENT + parent) };
    Achievement { id: ACHIEVEMENT + n, name, column, row, icon, parent, special: matches!(n, 11 | 15) }
}

pub const ACHIEVEMENTS: [Achievement; 16] = [
    goal(0, "openInventory", 0, 0, 340, -1),
    goal(1, "mineWood", 2, 1, 17, 0),
    goal(2, "buildWorkBench", 4, -1, 58, 1),
    goal(3, "buildPickaxe", 4, 2, 270, 2),
    goal(4, "buildFurnace", 3, 4, 62, 3),
    goal(5, "acquireIron", 1, 4, 265, 4),
    goal(6, "buildHoe", 2, -3, 290, 2),
    goal(7, "makeBread", -1, -3, 297, 6),
    goal(8, "bakeCake", 0, -5, 354, 6),
    goal(9, "buildBetterPickaxe", 6, 2, 274, 3),
    goal(10, "cookFish", 2, 6, 350, 4),
    goal(11, "onARail", 2, 3, 66, 5),
    goal(12, "buildSword", 6, -1, 268, 2),
    goal(13, "killEnemy", 8, -1, 352, 12),
    goal(14, "killCow", 7, -3, 334, 12),
    goal(15, "flyPig", 8, -4, 329, 14),
];

pub const OPEN_INVENTORY: StatId = ACHIEVEMENT;
/// Counted by the client itself, also in the world of a server: times, distances, jumps, drops, opened inventories.
pub fn is_counted_by_client(id: StatId) -> bool { matches!(id, 1000..=1004 | 1100 | 2000..=2011) || id == OPEN_INVENTORY }
pub const MINE_WOOD: StatId = ACHIEVEMENT + 1;
pub const ON_A_RAIL: StatId = ACHIEVEMENT + 11;
pub const KILL_ENEMY: StatId = ACHIEVEMENT + 13;
pub const KILL_COW: StatId = ACHIEVEMENT + 14;
pub const FLY_PIG: StatId = ACHIEVEMENT + 15;

pub fn achievement(id: StatId) -> Option<&'static Achievement> { ACHIEVEMENTS.get(usize::try_from(id - ACHIEVEMENT).ok()?) }

/// Achievement for taking this item out of a crafting grid or a furnace.
pub fn achievement_for(item: i16, made_in: MadeIn) -> Option<StatId> {
    let n = match (made_in, item) {
        (MadeIn::Grid, 58) => 2,
        (MadeIn::Grid, 270) => 3,
        (MadeIn::Grid, 61) => 4,
        (MadeIn::Grid, 290) => 6,
        (MadeIn::Grid, 297) => 7,
        (MadeIn::Grid, 354) => 8,
        (MadeIn::Grid, 274) => 9,
        (MadeIn::Grid, 268) => 12,
        (MadeIn::Furnace, 265) => 5,
        (MadeIn::Furnace, 350) => 10,
        _ => return None,
    };
    Some(ACHIEVEMENT + n)
}

/// Is this number a statistic or achievement the game knows?
pub fn exists(id: StatId) -> bool {
    let item = (id & 0xffff) as i16;
    let own = |stat: Option<StatId>| stat == Some(id);
    match id & !0xffff {
        MINED => item < 256 && own(mined(item as u8)),
        CRAFTED => own(crafted(item)),
        USED => own(used(item)),
        BROKEN => own(broken(item)),
        _ => achievement(id).is_some() || GENERAL.iter().any(|g| g.id == id),
    }
}

/// The counters of one player.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    /// Counted here and not yet confirmed by a stats server; this part is what the save file holds.
    pub unsent: BTreeMap<StatId, i32>,
    totals: BTreeMap<StatId, i32>,
    /// Set by every change; the owner clears it after saving.
    pub changed: bool,
}

impl Stats {
    pub fn new() -> Self { Self::default() }

    /// Counters read from the unsent file.
    pub fn from_saved(saved: impl IntoIterator<Item = (StatId, i32)>) -> Self {
        let mut stats = Self::new();
        for (id, value) in saved { stats.count(id, value); }
        stats
    }

    /// Statistics a server knows of. They are shown and unlock achievements, but are not saved again.
    pub fn add_synced(&mut self, synced: impl IntoIterator<Item = (StatId, i32)>) {
        for (id, value) in synced {
            let own = self.unsent.get(&id).copied().unwrap_or(0);
            self.totals.insert(id, value.wrapping_add(own));
        }
    }

    fn count(&mut self, id: StatId, amount: i32) {
        for map in [&mut self.unsent, &mut self.totals] {
            let value = map.entry(id).or_insert(0);
            *value = value.wrapping_add(amount);
        }
        self.changed = true;
    }

    /// Add to a statistic. An achievement is refused while its parent is missing. Returns the achievement
    /// when this call unlocked it, so that the client can show its banner.
    pub fn add(&mut self, id: StatId, amount: i32) -> Option<&'static Achievement> {
        let new = match achievement(id) {
            Some(a) if !self.can_unlock(a) => return None,
            Some(a) => (!self.has(id)).then_some(a),
            None => None,
        };
        self.count(id, amount);
        new
    }

    pub fn get(&self, id: StatId) -> i32 { self.totals.get(&id).copied().unwrap_or(0) }

    /// Everything counted so far, by number.
    pub fn iter(&self) -> impl Iterator<Item = (StatId, i32)> + '_ { self.totals.iter().map(|(&id, &n)| (id, n)) }

    pub fn has(&self, id: StatId) -> bool { self.totals.contains_key(&id) }

    pub fn can_unlock(&self, achievement: &Achievement) -> bool { achievement.parent.is_none_or(|p| self.has(p)) }
}

impl Format {
    pub fn of(id: StatId) -> Self { GENERAL.iter().find(|g| g.id == id).map_or(Self::Count, |g| g.format) }

    pub fn show(self, value: i32) -> String {
        match self {
            Self::Count => with_commas(value),
            Self::Distance => {
                let meters = value as f64 / 100.0;
                let kilometers = meters / 1000.0;
                if kilometers > 0.5 { format!("{kilometers:.2} km") } else if meters > 0.5 { format!("{meters:.2} m") } else { format!("{value} cm") }
            }
            Self::Time => {
                let seconds = value as f64 / 20.0;
                let minutes = seconds / 60.0;
                let hours = minutes / 60.0;
                let days = hours / 24.0;
                let years = days / 365.0;
                for (amount, unit) in [(years, "y"), (days, "d"), (hours, "h"), (minutes, "m")] {
                    if amount > 0.5 { return format!("{amount:.2} {unit}"); }
                }
                format!("{} s", java_double(seconds))
            }
        }
    }
}

fn with_commas(value: i32) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::from(if value < 0 { "-" } else { "" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 { out.push(','); }
        out.push(c);
    }
    out
}

/// A double the way Java prints it: "0.35", "-3.0", "-1.05E7".
fn java_double(value: f64) -> String {
    if value.abs() < 1e7 { return format!("{value:?}"); }
    let text = format!("{value:E}");
    let (mantissa, exponent) = text.split_once('E').unwrap_or((&text, "0"));
    if mantissa.contains('.') { format!("{mantissa}E{exponent}") } else { format!("{mantissa}.0E{exponent}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn achievements_need_their_parent() {
        let mut stats = Stats::new();
        assert_eq!(stats.add(MINE_WOOD, 1), None);
        assert!(!stats.has(MINE_WOOD));
        assert!(stats.add(OPEN_INVENTORY, 1).is_some());
        assert!(stats.add(OPEN_INVENTORY, 1).is_none());
        assert_eq!(stats.add(MINE_WOOD, 1).map(|a| a.name), Some("mineWood"));
        assert_eq!(stats.get(OPEN_INVENTORY), 2);
    }
}
