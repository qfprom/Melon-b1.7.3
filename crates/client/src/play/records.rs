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
        let saved = storage.as_ref().and_then(|s| s.load(|id| guids.get(&id).cloned())).unwrap_or_default();
        let mut stats = Stats::from_saved(saved);
        stats.changed = false;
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
        self.stats.unsent.iter().map(|(&id, &n)| (id, n)).collect()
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
