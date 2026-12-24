//! Game settings and `options.txt`, in Beta 1.7.3's exact file format.

use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

/// The ten rebindable actions, in the order the file and the controls screen list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Bind {
    Forward,
    Left,
    Back,
    Right,
    Jump,
    Sneak,
    Drop,
    Inventory,
    Chat,
    Fog,
}

impl Bind {
    pub const ALL: [Bind; 10] = [
        Bind::Forward, Bind::Left, Bind::Back, Bind::Right, Bind::Jump,
        Bind::Sneak, Bind::Drop, Bind::Inventory, Bind::Chat, Bind::Fog,
    ];

    /// Name used in `options.txt` and as the translation key.
    pub fn key(self) -> &'static str {
        match self {
            Bind::Forward => "key.forward",
            Bind::Left => "key.left",
            Bind::Back => "key.back",
            Bind::Right => "key.right",
            Bind::Jump => "key.jump",
            Bind::Sneak => "key.sneak",
            Bind::Drop => "key.drop",
            Bind::Inventory => "key.inventory",
            Bind::Chat => "key.chat",
            Bind::Fog => "key.fog",
        }
    }

    /// Default LWJGL key code.
    pub fn default_code(self) -> i32 {
        match self {
            Bind::Forward => 17,
            Bind::Left => 30,
            Bind::Back => 31,
            Bind::Right => 32,
            Bind::Jump => 57,
            Bind::Sneak => 42,
            Bind::Drop => 16,
            Bind::Inventory => 18,
            Bind::Chat => 20,
            Bind::Fog => 33,
        }
    }
}

/// Settings shown on the options screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Setting {
    Music,
    Sound,
    InvertMouse,
    Sensitivity,
    RenderDistance,
    ViewBobbing,
    Anaglyph,
    AdvancedOpengl,
    FramerateLimit,
    Difficulty,
    Graphics,
    AmbientOcclusion,
    GuiScale,
}

/// What the rest of the client must do after a setting changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    /// Volume changed: update the sound system.
    Sound,
    /// All chunk meshes must be rebuilt.
    ReloadChunks,
    /// Textures must be uploaded again (3D glasses mode).
    ReloadTextures,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub music: f32,
    pub sound: f32,
    pub sensitivity: f32,
    pub invert_mouse: bool,
    /// 0 far, 1 normal, 2 short, 3 tiny.
    pub render_distance: i32,
    pub view_bobbing: bool,
    pub anaglyph: bool,
    pub advanced_opengl: bool,
    /// 0 max FPS, 1 balanced, 2 power saver.
    pub fps_limit: i32,
    pub fancy_graphics: bool,
    pub ambient_occlusion: bool,
    /// 0 peaceful, 1 easy, 2 normal, 3 hard.
    pub difficulty: i32,
    /// 0 auto, 1 small, 2 normal, 3 large.
    pub gui_scale: i32,
    pub texture_pack: String,
    pub last_server: String,
    /// LWJGL key codes, indexed by [`Bind`].
    pub keys: [i32; 10],
}

impl Default for Options {
    fn default() -> Self {
        Options {
            music: 1.0,
            sound: 1.0,
            sensitivity: 0.5,
            invert_mouse: false,
            render_distance: 0,
            view_bobbing: true,
            anaglyph: false,
            advanced_opengl: false,
            fps_limit: 1,
            fancy_graphics: true,
            ambient_occlusion: true,
            difficulty: 2,
            gui_scale: 0,
            texture_pack: "Default".into(),
            last_server: String::new(),
            keys: Bind::ALL.map(Bind::default_code),
        }
    }
}

impl Options {
    pub fn key(&self, bind: Bind) -> i32 {
        self.keys[bind as usize]
    }

    /// Apply the lines of an options file. Bad lines are reported and skipped, like Beta does.
    pub fn apply(&mut self, text: &str) {
        for line in java_lines(text) {
            if self.apply_line(line).is_none() {
                eprintln!("Skipping bad option:{line}");
            }
        }
    }

    fn apply_line(&mut self, line: &str) -> Option<()> {
        let parts = java_split(line);
        let name = *parts.first()?;
        let value = || parts.get(1).copied();
        let flag = || value().map(|v| v == "true");
        match name {
            "music" => self.music = option_float(value()?)?,
            "sound" => self.sound = option_float(value()?)?,
            "mouseSensitivity" => self.sensitivity = option_float(value()?)?,
            "invertYMouse" => self.invert_mouse = flag()?,
            "viewDistance" => self.render_distance = java_int(value()?)?,
            "guiScale" => self.gui_scale = java_int(value()?)?,
            "bobView" => self.view_bobbing = flag()?,
            "anaglyph3d" => self.anaglyph = flag()?,
            "advancedOpengl" => self.advanced_opengl = flag()?,
            "fpsLimit" => self.fps_limit = java_int(value()?)?,
            "difficulty" => self.difficulty = java_int(value()?)?,
            "fancyGraphics" => self.fancy_graphics = flag()?,
            "ao" => self.ambient_occlusion = flag()?,
            "skin" => self.texture_pack = value()?.to_string(),
            // An empty server address is written without a value, and is not an error.
            "lastServer" => {
                if let Some(v) = value() {
                    self.last_server = v.to_string();
                }
            }
            _ => {
                if let Some(key) = name.strip_prefix("key_") {
                    if let Some(bind) = Bind::ALL.iter().find(|b| b.key() == key) {
                        self.keys[*bind as usize] = java_int(value()?)?;
                    }
                }
            }
        }
        Some(())
    }

    /// The exact contents of `options.txt`, using `eol` as the line ending.
    pub fn to_text(&self, eol: &str) -> String {
        let mut s = String::new();
        let mut line = |k: &str, v: &dyn std::fmt::Display| {
            let _ = write!(s, "{k}:{v}{eol}");
        };
        line("music", &java_float(self.music));
        line("sound", &java_float(self.sound));
        line("invertYMouse", &self.invert_mouse);
        line("mouseSensitivity", &java_float(self.sensitivity));
        line("viewDistance", &self.render_distance);
        line("guiScale", &self.gui_scale);
        line("bobView", &self.view_bobbing);
        line("anaglyph3d", &self.anaglyph);
        line("advancedOpengl", &self.advanced_opengl);
        line("fpsLimit", &self.fps_limit);
        line("difficulty", &self.difficulty);
        line("fancyGraphics", &self.fancy_graphics);
        line("ao", &self.ambient_occlusion);
        line("skin", &self.texture_pack);
        line("lastServer", &self.last_server);
        for bind in Bind::ALL {
            line(&format!("key_{}", bind.key()), &self.key(bind));
        }
        s
    }

    /// Value of a slider setting.
    pub fn slider(&self, setting: Setting) -> f32 {
        match setting {
            Setting::Music => self.music,
            Setting::Sound => self.sound,
            Setting::Sensitivity => self.sensitivity,
            _ => 0.0,
        }
    }

    /// Move a slider. Beta does not save here; the options screen saves when it closes.
    pub fn set_slider(&mut self, setting: Setting, value: f32) -> Effect {
        match setting {
            Setting::Music => {
                self.music = value;
                Effect::Sound
            }
            Setting::Sound => {
                self.sound = value;
                Effect::Sound
            }
            Setting::Sensitivity => {
                self.sensitivity = value;
                Effect::None
            }
            _ => Effect::None,
        }
    }

    /// Step a button setting by `delta`. The caller saves the file afterwards, as Beta does.
    pub fn cycle(&mut self, setting: Setting, delta: i32) -> Effect {
        let four = |v: i32| v.wrapping_add(delta) & 3;
        match setting {
            Setting::InvertMouse => self.invert_mouse = !self.invert_mouse,
            Setting::RenderDistance => self.render_distance = four(self.render_distance),
            Setting::GuiScale => self.gui_scale = four(self.gui_scale),
            Setting::ViewBobbing => self.view_bobbing = !self.view_bobbing,
            Setting::FramerateLimit => self.fps_limit = self.fps_limit.wrapping_add(delta).wrapping_add(3) % 3,
            Setting::Difficulty => self.difficulty = four(self.difficulty),
            Setting::AdvancedOpengl => {
                self.advanced_opengl = !self.advanced_opengl;
                return Effect::ReloadChunks;
            }
            Setting::Anaglyph => {
                self.anaglyph = !self.anaglyph;
                return Effect::ReloadTextures;
            }
            Setting::Graphics => {
                self.fancy_graphics = !self.fancy_graphics;
                return Effect::ReloadChunks;
            }
            Setting::AmbientOcclusion => {
                self.ambient_occlusion = !self.ambient_occlusion;
                return Effect::ReloadChunks;
            }
            Setting::Music | Setting::Sound | Setting::Sensitivity => {}
        }
        Effect::None
    }
}

/// Options bound to a file on disk.
#[derive(Debug)]
pub struct OptionsFile {
    pub path: PathBuf,
}

impl OptionsFile {
    pub fn new(dir: &Path) -> Self {
        #[cfg(feature = "extras")]
        crate::extras::load(dir);
        OptionsFile { path: dir.join("options.txt") }
    }

    pub fn load(&self) -> Options {
        let mut options = Options::default();
        match std::fs::read(&self.path) {
            Ok(bytes) => options.apply(&String::from_utf8_lossy(&bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("Failed to load options: {e}"),
        }
        options
    }

    pub fn save(&self, options: &Options) {
        let eol = if cfg!(windows) { "\r\n" } else { "\n" };
        if let Err(e) = melon_core::disk::replace_file(&self.path, options.to_text(eol).as_bytes()) {
            eprintln!("Failed to save options: {e}");
        }
    }
}

/// Lines ended by `\n`, `\r` or `\r\n`, as Java readers split them.
fn java_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        match rest.find(['\r', '\n']) {
            Some(end) => {
                lines.push(&rest[..end]);
                let eol = if rest[end..].starts_with("\r\n") { 2 } else { 1 };
                rest = &rest[end + eol..];
            }
            None => {
                lines.push(rest);
                break;
            }
        }
    }
    lines
}

/// `line.split(":")` in Java: empty pieces at the end are dropped, except for an empty line.
fn java_split(line: &str) -> Vec<&str> {
    if line.is_empty() {
        return vec![""];
    }
    let mut parts: Vec<&str> = line.split(':').collect();
    while parts.last() == Some(&"") {
        parts.pop();
    }
    parts
}

/// Sliders are floats, but very old files stored them as on/off flags.
fn option_float(text: &str) -> Option<f32> {
    match text {
        "true" => Some(1.0),
        "false" => Some(0.0),
        _ => parse_java_float(text),
    }
}

fn java_int(text: &str) -> Option<i32> {
    text.parse().ok()
}

fn parse_java_float(text: &str) -> Option<f32> {
    let t = text.trim_matches(|c: char| c <= ' ');
    let (negative, body) = match t.as_bytes().first()? {
        b'-' => (true, &t[1..]),
        b'+' => (false, &t[1..]),
        _ => (false, t),
    };
    let magnitude = match body {
        "NaN" => f32::NAN,
        "Infinity" => f32::INFINITY,
        _ => {
            if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
                let value = parse_hex_float(hex)?;
                return Some(if negative { -value } else { value });
            }
            let digits = body.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(body);
            // Rust also accepts words like "inf" and a second sign, which Java rejects.
            if !digits.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'))
                || !digits.starts_with(|c: char| c.is_ascii_digit() || c == '.')
            {
                return None;
            }
            digits.parse::<f32>().ok()?
        }
    };
    Some(if negative { -magnitude } else { magnitude })
}

/// The part after `0x` in Java's hexadecimal floats: digits and a required power of two, `1.8p3`.
fn parse_hex_float(text: &str) -> Option<f32> {
    let (digits, power) = text.split_once(['p', 'P'])?;
    let power: i32 = power.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(power).parse().ok()?;
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if whole.len() + fraction.len() == 0 {
        return None;
    }
    let mut value = 0.0f64;
    for c in whole.chars().chain(fraction.chars()) {
        value = value * 16.0 + c.to_digit(16)? as f64;
    }
    Some((value * 2f64.powi(power.saturating_sub(4 * fraction.len() as i32))) as f32)
}

/// Format a float the way Java prints it: `0.5`, `1.0`, `1.0E-4`.
pub fn java_float(v: f32) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    // Shortest digits that read back to the same value, but at least two of them.
    let mut sci = format!("{v:e}");
    if !sci.contains('.') {
        sci = format!("{v:.1e}");
    }
    let (mantissa, exponent) = sci.split_once('e').expect("exponent form");
    let exponent: i32 = exponent.parse().expect("exponent");
    if (-3..7).contains(&exponent) {
        let plain = format!("{v}");
        if plain.contains('.') { plain } else { plain + ".0" }
    } else {
        format!("{mantissa}E{exponent}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut o = Options { music: 0.25, last_server: "example.org_25565".into(), ..Default::default() };
        o.keys[Bind::Jump as usize] = 28;
        let mut back = Options::default();
        back.apply(&o.to_text("\r\n"));
        assert_eq!(o, back);
    }

    #[test]
    fn bad_lines_keep_the_old_value() {
        let mut o = Options::default();
        o.apply("music:abc\nviewDistance\nskin:\nlastServer:\n:\nsound:true\n");
        assert_eq!(o, Options::default());
    }

    #[test]
    fn floats_print_like_java() {
        for (v, s) in [(0.5, "0.5"), (1.0, "1.0"), (0.0001, "1.0E-4"), (0.001, "0.001"), (1.0e7, "1.0E7"), (0.33333334, "0.33333334")] {
            assert_eq!(java_float(v), s);
        }
    }
}
