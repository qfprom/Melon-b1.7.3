//! The player's statistics and achievements, kept over all worlds and saved in the `stats` folder.

use melon_core::save::{parse_guid_map, StatsStorage};
use melon_core::stats::{self, Achievement, Stats};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

pub struct Records {
    stats: Stats,
    storage: Option<StatsStorage>,
    /// IDs the files use, by statistic.
    guids: HashMap<i32, String>,
}

/// Place of an achievement in the list.
pub fn number(a: &Achievement) -> usize {
    (a.id - stats::OPEN_INVENTORY) as usize
}

pub type SharedRecords = Rc<RefCell<Records>>;

impl Records {
    /// `guid_map` is the jar's `achievement/map.txt`.
    pub fn open(game_dir: &Path, user: &str, guid_map: &str) -> Self {
        let guids = parse_guid_map(guid_map);
        let storage = StatsStorage::open(game_dir, user).ok();
        // Some statistics have no line in the map, such as crafted pistons. Beta counts them in the checksum as "null"
        // and reads them back; only numbers that are no statistic at all are skipped.
        let guid = |id| stats::exists(id).then(|| guids.get(&id).cloned().unwrap_or_else(|| "null".into()));
        let stats = storage.as_ref().map(|s| s.load_all(guid)).unwrap_or_default();
        Self { stats, storage, guids }
    }

    /// Statistics that are never written, for tests.
    pub fn in_memory() -> Self {
        Self { stats: Stats::new(), storage: None, guids: HashMap::new() }
    }

    /// Adds to a statistic. Returns the number of the achievement this unlocked.
    pub fn add(&mut self, stat: i32, amount: i32) -> Option<usize> {
        self.stats.add(stat, amount).map(number)
    }

    /// Lend the counters to a game, or take them back.
    pub fn swap(&mut self, stats: &mut Stats) {
        std::mem::swap(&mut self.stats, stats);
    }

    pub fn has(&self, stat: i32) -> bool {
        self.stats.has(stat)
    }

    pub fn all(&self) -> HashMap<i32, i32> {
        self.stats.iter().collect()
    }

    pub fn save(&mut self) {
        let Some(storage) = &self.storage else { return };
        if !std::mem::take(&mut self.stats.changed) {
            return;
        }
        let list: Vec<_> = self.stats.unsent.iter().map(|(&id, &n)| (id, n)).collect();
        if let Err(e) = storage.save(&list, |id| self.guids.get(&id).cloned()) {
            eprintln!("statistics not saved: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tall grass (31) has a statistic for mining, but the jar's map has no line for it.
    #[test]
    fn statistics_without_a_line_in_the_map_are_read_back() {
        let dir = std::env::temp_dir().join(format!("melon-records-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (jumps, tall_grass) = (2010, 16777216 + 31);
        let map = "2010,40fc5d6f-4ebc-4ddd-a4a8-13b0b4ccd2dc";
        let mut records = Records::open(&dir, "Player", map);
        records.add(jumps, 7);
        records.add(tall_grass, 3);
        records.save();
        let again = Records::open(&dir, "Player", map).all();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((again.get(&jumps), again.get(&tall_grass)), (Some(&7), Some(&3)));
    }
}
