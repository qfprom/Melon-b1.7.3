//! An audio backend that writes down its calls.

use melon_client::audio::{AudioBackend, Listener, Source};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

/// Raw bits, printed the way Java prints an int.
pub fn bits(v: f32) -> i32 {
    v.to_bits() as i32
}

#[derive(Default)]
pub struct Log {
    pub lines: Vec<String>,
    pub playing: HashSet<String>,
}

pub struct Recorder(pub Rc<RefCell<Log>>);

impl Recorder {
    pub fn add(&self, line: String) {
        self.0.borrow_mut().lines.push(line);
    }
}

impl AudioBackend for Recorder {
    fn start(&mut self) {}
    fn create(&mut self, s: &Source) {
        self.0.borrow_mut().playing.remove(s.name);
        let file = s.entry.path.file_name().unwrap_or_default().to_string_lossy();
        let [x, y, z] = s.pos.map(bits);
        let range = s.range.map_or(-1, bits);
        self.add(format!("create {} {} {} {} {file} {x} {y} {z} {range}", s.name, s.priority, s.streaming, s.entry.file));
    }
    fn set_pitch(&mut self, name: &str, pitch: f32) {
        self.add(format!("pitch {name} {}", bits(pitch)));
    }
    fn set_volume(&mut self, name: &str, volume: f32) {
        self.add(format!("volume {name} {}", bits(volume)));
    }
    fn play(&mut self, name: &str) {
        self.0.borrow_mut().playing.insert(name.into());
        self.add(format!("play {name}"));
    }
    fn stop(&mut self, name: &str) {
        self.0.borrow_mut().playing.remove(name);
        self.add(format!("stop {name}"));
    }
    fn is_playing(&mut self, name: &str) -> bool {
        self.0.borrow().playing.contains(name)
    }
    fn set_listener(&mut self, l: Listener) {
        let [x, y, z] = l.pos.map(bits);
        self.add(format!("ears {x} {y} {z}"));
        let ([a, b, c], [d, e, f]) = (l.look.map(bits), l.up.map(bits));
        self.add(format!("look {a} {b} {c} {d} {e} {f}"));
    }
}
