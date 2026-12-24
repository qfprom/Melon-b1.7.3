//! `server.properties`.

use melon_core::disk::replace_file;
use std::fs;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

/// Keys with their defaults, in file order. The server only runs in offline mode and only on this machine.
const DEFAULTS: [(&str, &str); 15] = [
    ("level-name", "world"),
    ("level-seed", ""),
    ("server-ip", "127.0.0.1"),
    ("server-port", "25565"),
    ("online-mode", "false"),
    ("max-players", "20"),
    ("view-distance", "10"),
    ("white-list", "false"),
    ("pvp", "true"),
    ("allow-flight", "false"),
    ("allow-nether", "true"),
    ("spawn-animals", "true"),
    ("spawn-monsters", "true"),
    ("spawn-protection", "16"),
    ("save-interval", "900"),
];

pub struct Properties {
    path: PathBuf,
    /// Every pair of the file, unknown keys included.
    pairs: Vec<(String, String)>,
}

impl Properties {
    /// Read the file and add missing keys to it.
    pub fn load(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            other => other?,
        };
        let mut out = Self { path: path.to_path_buf(), pairs: parse(&text) };
        let known = out.pairs.len();
        for (key, value) in DEFAULTS {
            if out.get(key).is_none() {
                out.pairs.push((key.into(), value.into()));
            }
        }
        if out.pairs.len() != known {
            out.save()?;
        }
        Ok(out)
    }

    pub fn save(&self) -> io::Result<()> {
        let body: String = self.pairs.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        replace_file(&self.path, format!("#Minecraft server properties\n{body}").as_bytes())
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn text(&self, key: &str) -> &str {
        self.get(key).unwrap_or_default()
    }

    pub fn flag(&self, key: &str) -> bool {
        self.text(key).eq_ignore_ascii_case("true")
    }

    /// A number, or the default when the file holds nonsense.
    pub fn number(&self, key: &str) -> i64 {
        let default = || DEFAULTS.iter().find(|(k, _)| *k == key).and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
        self.text(key).trim().parse().unwrap_or_else(|_| default())
    }

    pub fn set(&mut self, key: &str, value: &str) {
        match self.pairs.iter_mut().find(|(k, _)| k == key) {
            Some(pair) => pair.1 = value.into(),
            None => self.pairs.push((key.into(), value.into())),
        }
    }

    /// Address to listen on. Names are not verified, so only this machine may connect.
    pub fn address(&self) -> io::Result<SocketAddr> {
        let refuse = |text: String| Err(io::Error::new(io::ErrorKind::InvalidInput, text));
        if self.flag("online-mode") {
            return refuse("online-mode=true needs Mojang authentication, which this server does not have. Set online-mode=false.".into());
        }
        let ip = match self.text("server-ip").trim() {
            "" | "localhost" => IpAddr::V4(Ipv4Addr::LOCALHOST),
            text => match text.parse::<IpAddr>() {
                Ok(ip) if ip.is_loopback() => ip,
                _ => return refuse(format!("server-ip={text} is not a loopback address. This server does not verify names and stays local.")),
            },
        };
        match u16::try_from(self.number("server-port")) {
            Ok(port) => Ok(SocketAddr::new(ip, port)),
            Err(_) => refuse("server-port is out of range".into()),
        }
    }

    /// A number seed as it is, other text by its Java hash code, nothing for an empty value.
    pub fn seed(&self) -> Option<i64> {
        let text = self.text("level-seed").trim();
        if text.is_empty() {
            return None;
        }
        Some(text.parse().unwrap_or_else(|_| {
            text.encode_utf16().fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(u as i32)) as i64
        }))
    }
}

fn parse(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim_start)
        .filter(|l| !l.starts_with(['#', '!']))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim_start().to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(text: &str) -> Properties {
        Properties { path: PathBuf::new(), pairs: parse(text) }
    }

    #[test]
    fn values_and_seeds() {
        let p = with("# note\nlevel-seed=hello\nmax-players=x\npvp=TRUE\nown=1\n");
        assert_eq!(p.seed(), Some(99162322));
        assert_eq!(p.number("max-players"), 20);
        assert!(p.flag("pvp"));
        assert_eq!(p.text("own"), "1");
        assert_eq!(with("level-seed=-5").seed(), Some(-5));
        assert_eq!(with("level-seed=").seed(), None);
    }

    #[test]
    fn stays_local_and_offline() {
        assert!(with("server-ip=").address().unwrap().ip().is_loopback());
        assert!(with("server-ip=0.0.0.0").address().is_err());
        assert!(with("online-mode=true").address().is_err());
    }
}
