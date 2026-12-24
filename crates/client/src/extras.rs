//! Our own additions that Beta 1.7.3 does not have, built only with the `extras` feature. See docs/EXTRAS.md.
//!
//! Everything about them lives here. Other files only hold short `cfg(feature = "extras")` hooks that call in.
//! Their settings are kept in `extras.txt`, so `options.txt` stays exactly Beta's.

use crate::gui::widgets::{Button, Slider};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::Mutex;

/// Button IDs of our own option widgets. The options screens treat IDs from 100 up as their own buttons, and Beta's
/// options end at 12.
const FOV_ID: i32 = 50;

/// Beta's own field of view in degrees, and the default.
const NORMAL: i32 = 70;
const NARROWEST: i32 = 30;
const WIDEST: i32 = 110;

/// Field of view of the world, in whole degrees.
static FOV: AtomicI32 = AtomicI32::new(NORMAL);
/// The name that a player without one got at the first start.
static NAME: Mutex<Option<String>> = Mutex::new(None);
/// Where the settings are kept, once the game folder is known.
static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

// ---- settings file ----

/// Read the settings of this game folder. Anything missing or damaged gets its default.
pub fn load(dir: &Path) {
    let path = dir.join("extras.txt");
    let text = match std::fs::read(&path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                eprintln!("Failed to load extras: {e}");
            }
            String::new()
        }
    };
    FOV.store(read_fov(&text), Relaxed);
    *NAME.lock().unwrap() = read_name(&text);
    *FILE.lock().unwrap() = Some(path);
}

pub fn save() {
    if let Some(path) = &*FILE.lock().unwrap() {
        let name = NAME.lock().unwrap().as_ref().map_or(String::new(), |n| format!("name:{n}
"));
        let text = format!("fov:{}
{name}", FOV.load(Relaxed));
        if let Err(e) = melon_core::disk::replace_file(path, text.as_bytes()) {
            eprintln!("Failed to save extras: {e}");
        }
    }
}

fn read_fov(text: &str) -> i32 {
    let value = text.lines().find_map(|l| l.trim().strip_prefix("fov:")).and_then(|v| v.trim().parse::<f32>().ok());
    value.filter(|v| v.is_finite()).map_or(NORMAL, |v| (v.round() as i32).clamp(NARROWEST, WIDEST))
}

fn read_name(text: &str) -> Option<String> {
    let name = text.lines().find_map(|l| l.trim().strip_prefix("name:"))?.trim();
    let is_plain = (1..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    is_plain.then(|| name.into())
}

/// The name for a player who gave none. Beta makes up a new one at every start; this keeps the first.
pub fn keep_name(made_up: String) -> String {
    let mut name = NAME.lock().unwrap();
    let is_new = name.is_none();
    let kept = name.get_or_insert(made_up).clone();
    drop(name);
    if is_new {
        save();
    }
    kept
}

// ---- option widgets ----

/// The field of view slider of the main options screen.
pub fn fov_slider(x: i32, y: i32) -> Button {
    let fov = FOV.load(Relaxed);
    let value = (fov - NARROWEST) as f32 / (WIDEST - NARROWEST) as f32;
    Button { slider: Some(Slider { opt: None, value, dragging: false }), ..Button::sized(FOV_ID, x, y, 150, &fov_label(fov)) }
}

/// One of our sliders was moved. Returns its new label.
pub fn slide(id: i32, value: f32) -> String {
    debug_assert_eq!(id, FOV_ID);
    let fov = NARROWEST + (value * (WIDEST - NARROWEST) as f32).round() as i32;
    FOV.store(fov, Relaxed);
    fov_label(fov)
}

fn fov_label(fov: i32) -> String {
    match fov {
        NORMAL => "FOV: Normal".into(),
        WIDEST => "FOV: Quake Pro".into(),
        _ => format!("FOV: {fov}"),
    }
}

// ---- field of view ----

/// The angle to draw the world with where Beta uses `beta` degrees. Beta's changes under water and on death keep
/// their proportion. The hand does not go through here and keeps Beta's angle.
pub fn world_fov(beta: f32) -> f32 {
    scaled(beta, FOV.load(Relaxed))
}

fn scaled(beta: f32, fov: i32) -> f32 {
    beta * (fov as f32 / NORMAL as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_files_mean_the_default_and_values_are_clamped() {
        for text in ["", "fov", "fov:", "fov:abc", "fov:NaN", "fov:inf", "\u{fffd}\0", "music:0.5\n"] {
            assert_eq!(read_fov(text), 70, "{text:?}");
        }
        for (text, fov) in [("fov:85", 85), ("other:1\r\nfov: 30 \r\n", 30), ("fov:29", 30), ("fov:-5", 30), ("fov:999999999999", 110)] {
            assert_eq!(read_fov(text), fov, "{text:?}");
        }
    }

    #[test]
    fn names_come_from_a_plain_line() {
        assert_eq!(read_name("fov:70\r\nname: Player42 \r\n").as_deref(), Some("Player42"));
        for text in ["", "fov:70\n", "name:", "name:two words", "name:abcdefghijklmnopq", "name:\u{fffd}"] {
            assert_eq!(read_name(text), None, "{text:?}");
        }
    }

    #[test]
    fn labels() {
        assert_eq!([30, 70, 85, 110].map(fov_label), ["FOV: 30", "FOV: Normal", "FOV: 85", "FOV: Quake Pro"]);
    }

    #[test]
    fn beta_angles_keep_their_proportion() {
        // Bit for bit Beta's at the default.
        for beta in [70.0, 60.0, 23.456_789] {
            assert_eq!(scaled(beta, 70), beta);
        }
        assert_eq!(scaled(70.0, 110), 110.0);
        assert!((scaled(60.0, 110) - 660.0 / 7.0).abs() < 1e-4);
    }

    /// The only test that touches the shared state.
    #[test]
    fn slider_and_file() {
        let dir = std::env::temp_dir().join(format!("melon-extras-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        load(&dir);
        assert_eq!((FOV.load(Relaxed), fov_slider(0, 0).slider.unwrap().value), (70, 0.5));
        // Every degree survives being shown on the slider and written to the file.
        for fov in NARROWEST..=WIDEST {
            FOV.store(fov, Relaxed);
            let b = fov_slider(0, 0);
            assert_eq!(slide(b.id, b.slider.unwrap().value), b.label);
            assert_eq!(FOV.load(Relaxed), fov);
            save();
            FOV.store(NORMAL, Relaxed);
            load(&dir);
            assert_eq!(FOV.load(Relaxed), fov);
        }
        assert_eq!([slide(FOV_ID, 0.0), slide(FOV_ID, 1.0)], ["FOV: 30", "FOV: Quake Pro"]);
        assert_eq!([keep_name("Player1".into()), keep_name("Player2".into())], ["Player1"; 2]);
        load(&dir);
        assert_eq!(keep_name("Player3".into()), "Player1");
        std::fs::remove_dir_all(&dir).unwrap();
        load(&dir);
        assert_eq!(FOV.load(Relaxed), 70);
    }
}
