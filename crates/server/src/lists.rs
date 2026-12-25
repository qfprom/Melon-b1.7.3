//! Name and address lists with one entry per line: ops, bans and the white list.

use melon_core::disk::replace_file;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::PathBuf;

pub struct NameList {
    path: PathBuf,
    names: BTreeSet<String>,
}

fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

impl NameList {
    pub fn load(path: PathBuf) -> io::Result<Self> {
        let mut out = Self { path, names: BTreeSet::new() };
        out.reload()?;
        Ok(out)
    }

    pub fn reload(&mut self) -> io::Result<()> {
        let text = match fs::read_to_string(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            other => other?,
        };
        self.names = text.lines().map(key).filter(|n| !n.is_empty()).collect();
        Ok(())
    }

    fn save(&self) -> io::Result<()> {
        replace_file(&self.path, self.names.iter().map(|n| format!("{n}\n")).collect::<String>().as_bytes())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains(&key(name))
    }

    pub fn add(&mut self, name: &str) -> io::Result<()> {
        self.names.insert(key(name));
        self.save()
    }

    pub fn remove(&mut self, name: &str) -> io::Result<()> {
        self.names.remove(&key(name));
        self.save()
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }
}
