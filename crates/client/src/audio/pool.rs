//! Sound files grouped by name, with random variants.
//!
//! The resources folder decides everything: `newsound/step/grass1.ogg` and `newsound/step/grass2.ogg`
//! are two variants of the sound `step.grass`.

use melon_core::java_random::JavaRandom;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Name with folder and extension, such as `step/grass1.ogg`.
    pub file: String,
    pub path: PathBuf,
}

#[derive(Debug)]
pub struct SoundPool {
    /// Treat a trailing number as a variant number. Off for records, whose names contain digits.
    numbered_variants: bool,
    groups: HashMap<String, Vec<usize>>,
    entries: Vec<Entry>,
    rng: JavaRandom,
}

impl SoundPool {
    pub fn new(numbered_variants: bool, seed: i64) -> Self {
        SoundPool { numbered_variants, groups: HashMap::new(), entries: Vec::new(), rng: JavaRandom::new(seed) }
    }

    /// Returns false when the name cannot be used, because it has no extension or is nothing but a variant number.
    pub fn add(&mut self, file: &str, path: &Path) -> bool {
        let Some(dot) = file.find('.') else { return false };
        let mut name = &file[..dot];
        if self.numbered_variants {
            name = name.trim_end_matches(|c: char| c.is_ascii_digit());
            if name.is_empty() {
                return false;
            }
        }
        self.groups.entry(name.replace('/', ".")).or_default().push(self.entries.len());
        self.entries.push(Entry { file: file.into(), path: path.into() });
        true
    }

    /// A random variant of `name`. No random number is drawn for unknown names.
    pub fn pick(&mut self, name: &str) -> Option<&Entry> {
        let group = self.groups.get(name)?;
        let i = group[self.rng.next_i32_bound(group.len() as i32) as usize];
        Some(&self.entries[i])
    }

    /// A random entry of the whole pool.
    pub fn pick_any(&mut self) -> Option<&Entry> {
        if self.entries.is_empty() {
            return None;
        }
        let i = self.rng.next_i32_bound(self.entries.len() as i32) as usize;
        Some(&self.entries[i])
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
