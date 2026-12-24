//! Map items: `data/map_N.dat` and the id counter in `data/idcounts.dat`.

use crate::disk::replace_file;
use crate::nbt::{self, Compound, NamedTag, NbtTag};
use crate::Result;
use std::fs;
use std::path::{Path, PathBuf};

/// Maps are 128 pixels wide and high.
pub const MAP_SIZE: usize = 128;

#[derive(Debug, Clone, PartialEq)]
pub struct MapRecord {
    pub dimension: i8,
    pub x_center: i32,
    pub z_center: i32,
    /// 0..=4: one pixel covers `1 << scale` blocks.
    pub scale: i8,
    /// `MAP_SIZE * MAP_SIZE` colour bytes, row by row.
    pub colors: Vec<u8>,
}

impl Default for MapRecord {
    fn default() -> Self { Self { dimension: 0, x_center: 0, z_center: 0, scale: 0, colors: vec![0; MAP_SIZE * MAP_SIZE] } }
}

impl MapRecord {
    pub fn from_nbt(c: &Compound) -> Result<Self> {
        let (width, height) = (c.short("width")? as i32, c.short("height")? as i32);
        let size = MAP_SIZE as i32;
        let stored = c.bytes("colors")?;
        let mut colors = vec![0; MAP_SIZE * MAP_SIZE];
        // A map of another size is centred, and cropped where it does not fit.
        let (left, top) = ((size - width) / 2, (size - height) / 2);
        for row in 0..height {
            for column in 0..width {
                let (x, y) = (column + left, row + top);
                if !(0..size).contains(&x) || !(0..size).contains(&y) { continue; }
                if let Some(&color) = stored.get((column + row * width) as usize) { colors[(x + y * size) as usize] = color; }
            }
        }
        Ok(Self {
            dimension: c.byte("dimension")?,
            x_center: c.int("xCenter")?,
            z_center: c.int("zCenter")?,
            scale: c.byte("scale")?.clamp(0, 4),
            colors,
        })
    }

    pub fn to_nbt(&self) -> Compound {
        let mut c = Compound::new();
        c.put("dimension", self.dimension);
        c.put("xCenter", self.x_center);
        c.put("zCenter", self.z_center);
        c.put("scale", self.scale);
        c.put("width", MAP_SIZE as i16);
        c.put("height", MAP_SIZE as i16);
        c.put("colors", self.colors.clone());
        c
    }
}

/// The `data` folder of a world.
pub struct MapStorage {
    world_dir: PathBuf,
    next_ids: Vec<(String, i16)>,
}

impl MapStorage {
    pub fn open(world_dir: &Path) -> Self {
        let mut next_ids = Vec::new();
        // Unlike all other files this one is not compressed.
        match fs::read(file(world_dir, "idcounts")).map_err(Into::into).and_then(nbt::from_bytes) {
            Ok(root) => {
                for (name, tag) in root.iter() {
                    if let NbtTag::Short(id) = tag { next_ids.push((name.clone(), *id)); }
                }
            }
            // The game starts at 0 again, and new maps take the place of old ones. Count on from those instead.
            Err(_) => next_ids.extend(last_map_file(world_dir).map(|id| ("map".to_string(), id))),
        }
        Self { world_dir: world_dir.to_path_buf(), next_ids }
    }

    /// The next free number for `kind` ("map"), from 0. Saved at once.
    pub fn next_id(&mut self, kind: &str) -> Result<i16> {
        let id = match self.next_ids.iter_mut().find(|(name, _)| name == kind) {
            Some((_, last)) => {
                *last = last.wrapping_add(1);
                *last
            }
            None => {
                self.next_ids.push((kind.to_string(), 0));
                0
            }
        };
        let mut root = Compound::new();
        for (name, last) in &self.next_ids { root.put(name, *last); }
        fs::create_dir_all(self.world_dir.join("data"))?;
        replace_file(&file(&self.world_dir, "idcounts"), &nbt::to_bytes(&root)?)?;
        Ok(id)
    }

    /// The number given out last for `kind`, or -1.
    pub fn last_id(&self, kind: &str) -> i16 { self.next_ids.iter().find(|(name, _)| name == kind).map_or(-1, |(_, last)| *last) }

    pub fn load_map(&self, id: i16) -> Result<Option<MapRecord>> {
        let path = file(&self.world_dir, &format!("map_{id}"));
        if !path.exists() { return Ok(None); }
        let root = nbt::read_gzip(&fs::read(path)?)?.into_compound()?;
        MapRecord::from_nbt(root.compound("data")?.unwrap_or(&Compound::new())).map(Some)
    }

    pub fn save_map(&self, id: i16, map: &MapRecord) -> Result<()> {
        let mut root = Compound::new();
        root.put("data", map.to_nbt());
        fs::create_dir_all(self.world_dir.join("data"))?;
        replace_file(&file(&self.world_dir, &format!("map_{id}")), &nbt::write_gzip(&NamedTag::root(root))?)?;
        Ok(())
    }
}

/// Highest number among the map files.
fn last_map_file(world_dir: &Path) -> Option<i16> {
    let files = fs::read_dir(world_dir.join("data")).ok()?.flatten();
    files.filter_map(|f| f.file_name().to_str()?.strip_prefix("map_")?.strip_suffix(".dat")?.parse().ok()).max()
}

fn file(world_dir: &Path, name: &str) -> PathBuf { super::level::data_file(world_dir, name) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_counter_does_not_hand_out_numbers_again() {
        let dir = std::env::temp_dir().join(format!("melon-maps-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut maps = MapStorage::open(&dir);
        for id in 0..12 {
            assert_eq!(maps.next_id("map").unwrap(), id);
            maps.save_map(id, &MapRecord::default()).unwrap();
        }
        assert_eq!(MapStorage::open(&dir).last_id("map"), 11);
        fs::write(file(&dir, "idcounts"), [10, 0]).unwrap();
        assert_eq!(MapStorage::open(&dir).next_id("map").unwrap(), 12);
        fs::remove_dir_all(dir).unwrap();
    }
}
