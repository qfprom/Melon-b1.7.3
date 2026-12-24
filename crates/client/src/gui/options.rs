//! Option values as the settings screens show and change them.

use super::data::key_name;
use super::lang::Lang;

/// Every entry of the options and video screens. The discriminant is the button ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opt {
    Music = 0,
    Sound = 1,
    InvertMouse = 2,
    Sensitivity = 3,
    RenderDistance = 4,
    ViewBobbing = 5,
    Anaglyph = 6,
    AdvancedOpenGl = 7,
    FramerateLimit = 8,
    Difficulty = 9,
    Graphics = 10,
    SmoothLighting = 11,
    GuiScale = 12,
}

impl Opt {
    pub fn is_slider(self) -> bool {
        matches!(self, Opt::Music | Opt::Sound | Opt::Sensitivity)
    }
    fn key(self) -> &'static str {
        match self {
            Opt::Music => "options.music",
            Opt::Sound => "options.sound",
            Opt::InvertMouse => "options.invertMouse",
            Opt::Sensitivity => "options.sensitivity",
            Opt::RenderDistance => "options.renderDistance",
            Opt::ViewBobbing => "options.viewBobbing",
            Opt::Anaglyph => "options.anaglyph",
            Opt::AdvancedOpenGl => "options.advancedOpengl",
            Opt::FramerateLimit => "options.framerateLimit",
            Opt::Difficulty => "options.difficulty",
            Opt::Graphics => "options.graphics",
            Opt::SmoothLighting => "options.ao",
            Opt::GuiScale => "options.guiScale",
        }
    }
}

/// Key bindings in the order of the controls screen: language key, then the default LWJGL code.
pub const BINDINGS: [(&str, i32); 10] = [
    ("key.forward", 17),
    ("key.left", 30),
    ("key.back", 31),
    ("key.right", 32),
    ("key.jump", 57),
    ("key.sneak", 42),
    ("key.drop", 16),
    ("key.inventory", 18),
    ("key.chat", 20),
    ("key.fog", 33),
];
/// Index of the inventory key in [`BINDINGS`].
pub const BIND_INVENTORY: usize = 7;

#[derive(Clone, Debug, PartialEq)]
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
    /// 0 max, 1 balanced, 2 power saver.
    pub framerate_limit: i32,
    pub fancy_graphics: bool,
    pub smooth_lighting: bool,
    pub difficulty: i32,
    /// 0 auto, else the largest factor allowed.
    pub gui_scale: i32,
    /// Stored with `_` in place of `:`.
    pub last_server: String,
    /// LWJGL codes, in [`BINDINGS`] order.
    pub keys: [i32; 10],
}

impl Default for Options {
    fn default() -> Self {
        Self {
            music: 1.0,
            sound: 1.0,
            sensitivity: 0.5,
            invert_mouse: false,
            render_distance: 0,
            view_bobbing: true,
            anaglyph: false,
            advanced_opengl: false,
            framerate_limit: 1,
            fancy_graphics: true,
            smooth_lighting: true,
            difficulty: 2,
            gui_scale: 0,
            last_server: String::new(),
            keys: BINDINGS.map(|b| b.1),
        }
    }
}

impl Options {
    pub fn slider(&self, o: Opt) -> f32 {
        match o {
            Opt::Music => self.music,
            Opt::Sound => self.sound,
            Opt::Sensitivity => self.sensitivity,
            _ => 0.0,
        }
    }

    pub fn set_slider(&mut self, o: Opt, v: f32) {
        match o {
            Opt::Music => self.music = v,
            Opt::Sound => self.sound = v,
            Opt::Sensitivity => self.sensitivity = v,
            _ => {}
        }
    }

    /// Steps a button option to its next value.
    pub fn cycle(&mut self, o: Opt) {
        match o {
            Opt::InvertMouse => self.invert_mouse ^= true,
            Opt::RenderDistance => self.render_distance = (self.render_distance + 1) & 3,
            Opt::GuiScale => self.gui_scale = (self.gui_scale + 1) & 3,
            Opt::ViewBobbing => self.view_bobbing ^= true,
            Opt::AdvancedOpenGl => self.advanced_opengl ^= true,
            Opt::Anaglyph => self.anaglyph ^= true,
            Opt::FramerateLimit => self.framerate_limit = (self.framerate_limit + 1) % 3,
            Opt::Difficulty => self.difficulty = (self.difficulty + 1) & 3,
            Opt::Graphics => self.fancy_graphics ^= true,
            Opt::SmoothLighting => self.smooth_lighting ^= true,
            Opt::Music | Opt::Sound | Opt::Sensitivity => {}
        }
    }

    pub fn label(&self, lang: &Lang, o: Opt) -> String {
        let on = |b: bool| if b { "options.on" } else { "options.off" };
        let value = match o {
            Opt::Sensitivity if self.sensitivity == 0.0 => "options.sensitivity.min",
            Opt::Sensitivity if self.sensitivity == 1.0 => "options.sensitivity.max",
            Opt::Sensitivity => return format!("{}: {}%", lang.get(o.key()), (self.sensitivity * 200.0) as i32),
            Opt::Music | Opt::Sound if self.slider(o) == 0.0 => "options.off",
            Opt::Music | Opt::Sound => return format!("{}: {}%", lang.get(o.key()), (self.slider(o) * 100.0) as i32),
            Opt::InvertMouse => on(self.invert_mouse),
            Opt::ViewBobbing => on(self.view_bobbing),
            Opt::Anaglyph => on(self.anaglyph),
            Opt::AdvancedOpenGl => on(self.advanced_opengl),
            Opt::SmoothLighting => on(self.smooth_lighting),
            Opt::RenderDistance => {
                ["options.renderDistance.far", "options.renderDistance.normal", "options.renderDistance.short", "options.renderDistance.tiny"]
                    [self.render_distance as usize & 3]
            }
            Opt::Difficulty => {
                ["options.difficulty.peaceful", "options.difficulty.easy", "options.difficulty.normal", "options.difficulty.hard"]
                    [self.difficulty as usize & 3]
            }
            Opt::GuiScale => {
                ["options.guiScale.auto", "options.guiScale.small", "options.guiScale.normal", "options.guiScale.large"][self.gui_scale as usize & 3]
            }
            Opt::FramerateLimit => ["performance.max", "performance.balanced", "performance.powersaver"][self.framerate_limit as usize % 3],
            Opt::Graphics if self.fancy_graphics => "options.graphics.fancy",
            Opt::Graphics => "options.graphics.fast",
        };
        format!("{}: {}", lang.get(o.key()), lang.get(value))
    }

    pub fn key_label(&self, i: usize) -> &'static str {
        key_name(self.keys[i])
    }
}
