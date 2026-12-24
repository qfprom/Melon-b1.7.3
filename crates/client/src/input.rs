//! Keyboard and mouse state, LWJGL key codes, mouse look, and the movement keys.
//!
//! `options.txt` and the controls screen use LWJGL key codes, so the whole client speaks them.
//! Events are queued with their time and handled inside game ticks, as Beta does.

use crate::options::{Bind, Options};
use std::collections::VecDeque;
use winit::keyboard::KeyCode;

/// LWJGL codes the client refers to directly.
pub mod key {
    pub const ESCAPE: i32 = 1;
    pub const BACK: i32 = 14;
    pub const RETURN: i32 = 28;
    pub const DIGIT_1: i32 = 2;
    pub const S: i32 = 31;
    pub const LSHIFT: i32 = 42;
    pub const RSHIFT: i32 = 54;
    pub const F1: i32 = 59;
    pub const F2: i32 = 60;
    pub const F3: i32 = 61;
    pub const F5: i32 = 63;
    pub const F7: i32 = 65;
    pub const F8: i32 = 66;
    pub const F11: i32 = 87;
}

/// Size of the LWJGL key code space.
pub const KEY_COUNT: usize = 256;

/// (LWJGL code, LWJGL name, physical key). Names are what the controls screen shows.
const KEYS: &[(i32, &str, Option<KeyCode>)] = &[
    (0, "NONE", None),
    (1, "ESCAPE", Some(KeyCode::Escape)),
    (2, "1", Some(KeyCode::Digit1)),
    (3, "2", Some(KeyCode::Digit2)),
    (4, "3", Some(KeyCode::Digit3)),
    (5, "4", Some(KeyCode::Digit4)),
    (6, "5", Some(KeyCode::Digit5)),
    (7, "6", Some(KeyCode::Digit6)),
    (8, "7", Some(KeyCode::Digit7)),
    (9, "8", Some(KeyCode::Digit8)),
    (10, "9", Some(KeyCode::Digit9)),
    (11, "0", Some(KeyCode::Digit0)),
    (12, "MINUS", Some(KeyCode::Minus)),
    (13, "EQUALS", Some(KeyCode::Equal)),
    (14, "BACK", Some(KeyCode::Backspace)),
    (15, "TAB", Some(KeyCode::Tab)),
    (16, "Q", Some(KeyCode::KeyQ)),
    (17, "W", Some(KeyCode::KeyW)),
    (18, "E", Some(KeyCode::KeyE)),
    (19, "R", Some(KeyCode::KeyR)),
    (20, "T", Some(KeyCode::KeyT)),
    (21, "Y", Some(KeyCode::KeyY)),
    (22, "U", Some(KeyCode::KeyU)),
    (23, "I", Some(KeyCode::KeyI)),
    (24, "O", Some(KeyCode::KeyO)),
    (25, "P", Some(KeyCode::KeyP)),
    (26, "LBRACKET", Some(KeyCode::BracketLeft)),
    (27, "RBRACKET", Some(KeyCode::BracketRight)),
    (28, "RETURN", Some(KeyCode::Enter)),
    (29, "LCONTROL", Some(KeyCode::ControlLeft)),
    (30, "A", Some(KeyCode::KeyA)),
    (31, "S", Some(KeyCode::KeyS)),
    (32, "D", Some(KeyCode::KeyD)),
    (33, "F", Some(KeyCode::KeyF)),
    (34, "G", Some(KeyCode::KeyG)),
    (35, "H", Some(KeyCode::KeyH)),
    (36, "J", Some(KeyCode::KeyJ)),
    (37, "K", Some(KeyCode::KeyK)),
    (38, "L", Some(KeyCode::KeyL)),
    (39, "SEMICOLON", Some(KeyCode::Semicolon)),
    (40, "APOSTROPHE", Some(KeyCode::Quote)),
    (41, "GRAVE", Some(KeyCode::Backquote)),
    (42, "LSHIFT", Some(KeyCode::ShiftLeft)),
    (43, "BACKSLASH", Some(KeyCode::Backslash)),
    (44, "Z", Some(KeyCode::KeyZ)),
    (45, "X", Some(KeyCode::KeyX)),
    (46, "C", Some(KeyCode::KeyC)),
    (47, "V", Some(KeyCode::KeyV)),
    (48, "B", Some(KeyCode::KeyB)),
    (49, "N", Some(KeyCode::KeyN)),
    (50, "M", Some(KeyCode::KeyM)),
    (51, "COMMA", Some(KeyCode::Comma)),
    (52, "PERIOD", Some(KeyCode::Period)),
    (53, "SLASH", Some(KeyCode::Slash)),
    (54, "RSHIFT", Some(KeyCode::ShiftRight)),
    (55, "MULTIPLY", Some(KeyCode::NumpadMultiply)),
    (56, "LMENU", Some(KeyCode::AltLeft)),
    (57, "SPACE", Some(KeyCode::Space)),
    (58, "CAPITAL", Some(KeyCode::CapsLock)),
    (59, "F1", Some(KeyCode::F1)),
    (60, "F2", Some(KeyCode::F2)),
    (61, "F3", Some(KeyCode::F3)),
    (62, "F4", Some(KeyCode::F4)),
    (63, "F5", Some(KeyCode::F5)),
    (64, "F6", Some(KeyCode::F6)),
    (65, "F7", Some(KeyCode::F7)),
    (66, "F8", Some(KeyCode::F8)),
    (67, "F9", Some(KeyCode::F9)),
    (68, "F10", Some(KeyCode::F10)),
    (69, "NUMLOCK", Some(KeyCode::NumLock)),
    (70, "SCROLL", Some(KeyCode::ScrollLock)),
    (71, "NUMPAD7", Some(KeyCode::Numpad7)),
    (72, "NUMPAD8", Some(KeyCode::Numpad8)),
    (73, "NUMPAD9", Some(KeyCode::Numpad9)),
    (74, "SUBTRACT", Some(KeyCode::NumpadSubtract)),
    (75, "NUMPAD4", Some(KeyCode::Numpad4)),
    (76, "NUMPAD5", Some(KeyCode::Numpad5)),
    (77, "NUMPAD6", Some(KeyCode::Numpad6)),
    (78, "ADD", Some(KeyCode::NumpadAdd)),
    (79, "NUMPAD1", Some(KeyCode::Numpad1)),
    (80, "NUMPAD2", Some(KeyCode::Numpad2)),
    (81, "NUMPAD3", Some(KeyCode::Numpad3)),
    (82, "NUMPAD0", Some(KeyCode::Numpad0)),
    (83, "DECIMAL", Some(KeyCode::NumpadDecimal)),
    (87, "F11", Some(KeyCode::F11)),
    (88, "F12", Some(KeyCode::F12)),
    (100, "F13", Some(KeyCode::F13)),
    (101, "F14", Some(KeyCode::F14)),
    (102, "F15", Some(KeyCode::F15)),
    (103, "F16", Some(KeyCode::F16)),
    (104, "F17", Some(KeyCode::F17)),
    (105, "F18", Some(KeyCode::F18)),
    (112, "KANA", Some(KeyCode::KanaMode)),
    (113, "F19", Some(KeyCode::F19)),
    (121, "CONVERT", Some(KeyCode::Convert)),
    (123, "NOCONVERT", Some(KeyCode::NonConvert)),
    (125, "YEN", Some(KeyCode::IntlYen)),
    (141, "NUMPADEQUALS", Some(KeyCode::NumpadEqual)),
    (144, "CIRCUMFLEX", None),
    (145, "AT", None),
    (146, "COLON", None),
    (147, "UNDERLINE", None),
    (148, "KANJI", None),
    (149, "STOP", None),
    (150, "AX", None),
    (151, "UNLABELED", None),
    (156, "NUMPADENTER", Some(KeyCode::NumpadEnter)),
    (157, "RCONTROL", Some(KeyCode::ControlRight)),
    (167, "SECTION", None),
    (179, "NUMPADCOMMA", Some(KeyCode::NumpadComma)),
    (181, "DIVIDE", Some(KeyCode::NumpadDivide)),
    (183, "SYSRQ", Some(KeyCode::PrintScreen)),
    (184, "RMENU", Some(KeyCode::AltRight)),
    (196, "FUNCTION", Some(KeyCode::Fn)),
    (197, "PAUSE", Some(KeyCode::Pause)),
    (199, "HOME", Some(KeyCode::Home)),
    (200, "UP", Some(KeyCode::ArrowUp)),
    (201, "PRIOR", Some(KeyCode::PageUp)),
    (203, "LEFT", Some(KeyCode::ArrowLeft)),
    (205, "RIGHT", Some(KeyCode::ArrowRight)),
    (207, "END", Some(KeyCode::End)),
    (208, "DOWN", Some(KeyCode::ArrowDown)),
    (209, "NEXT", Some(KeyCode::PageDown)),
    (210, "INSERT", Some(KeyCode::Insert)),
    (211, "DELETE", Some(KeyCode::Delete)),
    (218, "CLEAR", None),
    (219, "LMETA", Some(KeyCode::SuperLeft)),
    (220, "RMETA", Some(KeyCode::SuperRight)),
    (221, "APPS", Some(KeyCode::ContextMenu)),
    (222, "POWER", Some(KeyCode::Power)),
    (223, "SLEEP", Some(KeyCode::Sleep)),
];

/// Display name of a key, or `None` for codes LWJGL has no name for.
pub fn key_name(code: i32) -> Option<&'static str> {
    KEYS.iter().find(|k| k.0 == code).map(|k| k.1)
}

/// Key code for a name such as `W`, `LSHIFT` or `F5` (any case).
pub fn key_by_name(name: &str) -> Option<i32> {
    KEYS.iter().skip(1).find(|k| k.1.eq_ignore_ascii_case(name)).map(|k| k.0)
}

/// Key code for a pressed key. LWJGL follows the keyboard layout on Windows, so a letter from the
/// layout wins over the physical position.
pub fn key_code(physical: Option<KeyCode>, layout_char: Option<char>) -> i32 {
    if let Some(c) = layout_char.filter(char::is_ascii_alphabetic) {
        if let Some(code) = key_by_name(c.encode_utf8(&mut [0; 4])) {
            return code;
        }
    }
    physical.and_then(|p| KEYS.iter().find(|k| k.2 == Some(p))).map_or(0, |k| k.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyEvent {
    pub code: i32,
    pub down: bool,
    /// Character typed, or `'\0'`.
    pub ch: char,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseEvent {
    /// 0 left, 1 right, 2 middle; -1 for a move or a wheel step.
    pub button: i32,
    pub down: bool,
    /// Window pixels from the top left corner.
    pub x: i32,
    pub y: i32,
    /// Wheel movement; positive is away from the user. One notch is 120.
    pub wheel: i32,
}

/// Input gathered between ticks.
#[derive(Debug)]
pub struct InputState {
    keys_down: [bool; KEY_COUNT],
    buttons_down: [bool; 8],
    key_events: VecDeque<KeyEvent>,
    mouse_events: VecDeque<MouseEvent>,
    /// Pointer position in window pixels from the top left corner.
    pub pointer: (i32, i32),
    motion: (f64, f64),
}

impl Default for InputState {
    fn default() -> Self {
        InputState {
            keys_down: [false; KEY_COUNT],
            buttons_down: [false; 8],
            key_events: VecDeque::new(),
            mouse_events: VecDeque::new(),
            pointer: (0, 0),
            motion: (0.0, 0.0),
        }
    }
}

impl InputState {
    pub fn is_key_down(&self, code: i32) -> bool {
        usize::try_from(code).ok().and_then(|c| self.keys_down.get(c)).copied().unwrap_or(false)
    }

    pub fn is_button_down(&self, button: usize) -> bool {
        self.buttons_down.get(button).copied().unwrap_or(false)
    }

    /// Record a key change. A second press without a release is a repeat, and is only queued when
    /// `allow_repeat` is set (text screens ask for it).
    pub fn push_key(&mut self, event: KeyEvent, allow_repeat: bool) {
        if let Some(state) = usize::try_from(event.code).ok().and_then(|c| self.keys_down.get_mut(c)) {
            let repeat = *state && event.down && event.code != 0;
            *state = event.down;
            if repeat && !allow_repeat {
                return;
            }
        }
        self.key_events.push_back(event);
    }

    pub fn push_button(&mut self, button: i32, down: bool) {
        if let Some(state) = usize::try_from(button).ok().and_then(|b| self.buttons_down.get_mut(b)) {
            *state = down;
        }
        let (x, y) = self.pointer;
        self.mouse_events.push_back(MouseEvent { button, down, x, y, wheel: 0 });
    }

    pub fn push_wheel(&mut self, amount: i32) {
        let (x, y) = self.pointer;
        self.mouse_events.push_back(MouseEvent { button: -1, down: false, x, y, wheel: amount });
    }

    pub fn move_pointer(&mut self, x: i32, y: i32) {
        if self.pointer != (x, y) {
            self.pointer = (x, y);
            self.mouse_events.push_back(MouseEvent { button: -1, down: false, x, y, wheel: 0 });
        }
    }

    /// Raw motion while the mouse is captured. Positive `dy` is up, as in LWJGL.
    pub fn add_motion(&mut self, dx: f64, dy: f64) {
        self.motion.0 += dx;
        self.motion.1 += dy;
    }

    /// Whole pixels moved since the last call. Fractions are kept for the next frame.
    pub fn take_motion(&mut self) -> (i32, i32) {
        let whole = (self.motion.0.trunc(), self.motion.1.trunc());
        self.motion.0 -= whole.0;
        self.motion.1 -= whole.1;
        (whole.0 as i32, whole.1 as i32)
    }

    pub fn clear_motion(&mut self) {
        self.motion = (0.0, 0.0);
    }

    pub fn next_key(&mut self) -> Option<KeyEvent> {
        self.key_events.pop_front()
    }

    pub fn next_mouse(&mut self) -> Option<MouseEvent> {
        self.mouse_events.pop_front()
    }

    /// The window lost focus: every held key and button is released.
    pub fn release_all(&mut self) {
        for code in 0..KEY_COUNT {
            if self.keys_down[code] {
                self.push_key(KeyEvent { code: code as i32, down: false, ch: '\0' }, false);
            }
        }
        for button in 0..self.buttons_down.len() {
            if self.buttons_down[button] {
                self.push_button(button as i32, false);
            }
        }
    }
}

/// Degrees of view rotation per pixel, before the game's fixed 0.15 factor.
pub fn sensitivity_scale(sensitivity: f32) -> f32 {
    let base = sensitivity * 0.6 + 0.2;
    base * base * base * 8.0
}

/// Low-pass filter for one mouse axis, used by the cinematic camera (F8).
#[derive(Debug, Clone, Default)]
pub struct Smoother {
    target: f32,
    position: f32,
    velocity: f32,
}

impl Smoother {
    pub fn push(&mut self, input: f32, rate: f32) -> f32 {
        self.target += input;
        let mut step = (self.target - self.position) * rate;
        self.velocity += (step - self.velocity) * 0.5;
        // Never move faster than the smoothed velocity in the direction of travel.
        if (step > 0.0 && step > self.velocity) || (step < 0.0 && step < self.velocity) {
            step = self.velocity;
        }
        self.position += step;
        step
    }
}

/// Turns raw mouse motion into view rotation.
#[derive(Debug, Clone, Default)]
pub struct MouseLook {
    yaw: Smoother,
    pitch: Smoother,
}

impl MouseLook {
    /// Amounts to pass to [`turn`], from pixels moved since the last frame (`dy` positive is up).
    pub fn rotation(&mut self, dx: i32, dy: i32, options: &Options, cinematic: bool) -> (f32, f32) {
        let scale = sensitivity_scale(options.sensitivity);
        let mut yaw = dx as f32 * scale;
        let mut pitch = dy as f32 * scale;
        if cinematic {
            yaw = self.yaw.push(yaw, 0.05 * scale);
            pitch = self.pitch.push(pitch, 0.05 * scale);
        }
        (yaw, if options.invert_mouse { pitch * -1.0 } else { pitch })
    }
}

/// View angles with their previous-tick values, which move together when the mouse turns the view.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewAngles {
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
}

impl ViewAngles {
    pub fn turn(&mut self, yaw: f32, pitch: f32) {
        let old = *self;
        self.yaw = (self.yaw as f64 + yaw as f64 * 0.15) as f32;
        self.pitch = ((self.pitch as f64 - pitch as f64 * 0.15) as f32).clamp(-90.0, 90.0);
        self.prev_yaw += self.yaw - old.yaw;
        self.prev_pitch += self.pitch - old.pitch;
    }
}

/// Movement keys as the player sees them for one tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveInput {
    /// Positive is left.
    pub strafe: f32,
    pub forward: f32,
    pub jump: bool,
    pub sneak: bool,
}

/// Held movement keys. Fed by key events, so a key pressed in a menu does not leak into the game.
#[derive(Debug, Clone, Default)]
pub struct MoveKeys {
    held: [bool; 6],
}

impl MoveKeys {
    const ORDER: [Bind; 6] = [Bind::Forward, Bind::Back, Bind::Left, Bind::Right, Bind::Jump, Bind::Sneak];

    pub fn key_event(&mut self, code: i32, down: bool, options: &Options) {
        // When one key is bound to several actions only the last of them reacts.
        if let Some(slot) = Self::ORDER.iter().rposition(|b| options.key(*b) == code) {
            self.held[slot] = down;
        }
    }

    pub fn reset(&mut self) {
        self.held = [false; 6];
    }

    pub fn sample(&self) -> MoveInput {
        let axis = |plus: bool, minus: bool| plus as i32 as f32 - minus as i32 as f32;
        let [forward, back, left, right, jump, sneak] = self.held;
        let mut input = MoveInput { strafe: axis(left, right), forward: axis(forward, back), jump, sneak };
        if sneak {
            input.strafe = (input.strafe as f64 * 0.3) as f32;
            input.forward = (input.forward as f64 * 0.3) as f32;
        }
        input
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_sensitivity_is_one() {
        assert!((sensitivity_scale(0.5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn key_table_is_consistent() {
        for (i, a) in KEYS.iter().enumerate() {
            for b in &KEYS[i + 1..] {
                assert!(a.0 < b.0 && a.1 != b.1 && (a.2.is_none() || a.2 != b.2), "{a:?} {b:?}");
            }
        }
        assert_eq!(key_code(Some(KeyCode::KeyW), Some('w')), 17);
        // AZERTY: the key at the W position types Z.
        assert_eq!(key_code(Some(KeyCode::KeyW), Some('z')), 44);
        assert_eq!(key_code(Some(KeyCode::Digit1), Some('&')), 2);
    }

    #[test]
    fn repeats_are_dropped_unless_asked_for() {
        let mut s = InputState::default();
        let e = KeyEvent { code: 17, down: true, ch: 'w' };
        s.push_key(e, false);
        s.push_key(e, false);
        s.push_key(e, true);
        assert_eq!(std::iter::from_fn(|| s.next_key()).count(), 2);
    }

    #[test]
    fn losing_focus_releases_keys() {
        let mut s = InputState::default();
        s.push_key(KeyEvent { code: 17, down: true, ch: 'w' }, false);
        s.push_button(0, true);
        s.release_all();
        assert!(!s.is_key_down(17) && !s.is_button_down(0));
        assert!(!std::iter::from_fn(|| s.next_key()).last().unwrap().down);
    }

    #[test]
    fn pitch_is_clamped() {
        let mut v = ViewAngles::default();
        v.turn(0.0, 10_000.0);
        assert_eq!((v.pitch, v.prev_pitch), (-90.0, -90.0));
    }
}
