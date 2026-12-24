//! Our side of tools/test_client_mix_parity.py: the script of `MixOracle calls`, played by our sound
//! manager and mixer. `check RATE FRAMES RAW` mixes what plays and compares it with OpenAL's samples.

use melon_client::audio::engine::Engine;
use melon_client::audio::{AudioBackend, Listener, Seeds, SoundManager, Source};
use melon_client::options::Options;
use melon_client::plug::PlayerView;
use std::cell::RefCell;
use std::io::Read;
use std::path::Path;
use std::rc::Rc;

#[derive(Clone)]
struct Shared(Rc<RefCell<Engine>>);

impl AudioBackend for Shared {
    fn start(&mut self) {}
    fn create(&mut self, source: &Source) {
        self.0.borrow_mut().create(source);
    }
    fn set_pitch(&mut self, name: &str, pitch: f32) {
        self.0.borrow_mut().set_pitch(name, pitch);
    }
    fn set_volume(&mut self, name: &str, volume: f32) {
        self.0.borrow_mut().set_volume(name, volume);
    }
    fn play(&mut self, name: &str) {
        self.0.borrow_mut().play(name);
    }
    fn stop(&mut self, name: &str) {
        self.0.borrow_mut().stop(name);
    }
    fn is_playing(&mut self, name: &str) -> bool {
        self.0.borrow_mut().is_playing(name)
    }
    fn set_listener(&mut self, listener: Listener) {
        self.0.borrow_mut().set_listener(listener);
    }
}

fn main() {
    let mut script = String::new();
    std::io::stdin().read_to_string(&mut script).expect("script");
    let mut files: Vec<(char, String, String)> = Vec::new();
    let mut options = Options { music: 1.0, sound: 1.0, ..Options::default() };
    let mut engine = Shared(Rc::new(RefCell::new(Engine::offline())));
    let mut manager = SoundManager::new(Box::new(engine.clone()), seeds(), &options);
    let mut player = PlayerView::default();
    for line in script.lines() {
        let w: Vec<&str> = line.split('\t').collect();
        let f = |i: usize| w[i].parse::<f32>().expect("number");
        match w[0] {
            "sound" | "record" | "music" => files.push((w[0].chars().next().unwrap(), w[1].into(), w[2].into())),
            "volumes" => {
                (options.music, options.sound) = (f(1), f(2));
                manager.options_changed(&options);
            }
            "listen" => {
                let pos = [1, 2, 3].map(|i| w[i].parse::<f64>().expect("number"));
                (player.prev_pos, player.pos) = (pos, pos);
                (player.angles.prev_yaw, player.angles.yaw) = (f(4), f(4));
                manager.update_listener(Some(&player), 1.0);
            }
            "world" => manager.play_at(w[1], [f(2), f(3), f(4)], f(5), f(6)),
            "interface" => manager.play_interface(w[1], f(2), f(3)),
            "disc" => manager.play_record(Some(w[1]).filter(|n| *n != "-"), [f(2), f(3), f(4)], 1.0),
            "song" => (0..24000).for_each(|_| manager.tick_music()),
            "end" => engine.stop(w[1]),
            "playing" => {
                let engine = engine.0.borrow();
                println!("{{\"playing\":{:?},{}}}", engine.playing(), engine.channels());
            }
            // A new manager and mixer, so that nothing is left over.
            "stop" => {
                engine = Shared(Rc::new(RefCell::new(Engine::offline())));
                manager = SoundManager::new(Box::new(engine.clone()), seeds(), &options);
                for (kind, name, path) in &files {
                    let folder = match kind {
                        's' => "sound",
                        'r' => "streaming",
                        _ => "music",
                    };
                    manager.add_resource(&format!("{folder}/{name}"), Path::new(path));
                }
            }
            "check" => {
                let raw = std::fs::read(w[3]).expect("OpenAL's samples");
                // Our mixer limits the sum to what a sound card takes; OpenAL does that one step later.
                let theirs: Vec<f32> = raw.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap()).clamp(-1.0, 1.0)).collect();
                let mut ours = vec![0.0; w[2].parse::<usize>().expect("number") * 2];
                engine.0.borrow_mut().render(&mut ours, w[1].parse().expect("number"));
                let off = |i: usize| (ours[i] - theirs[i]).abs();
                let worst = (0..ours.len()).max_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap();
                let loudest = theirs.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                println!(
                    "{{\"same_length\":{},\"off\":{:e},\"at\":{worst},\"jar\":{},\"ours\":{},\"loudest\":{loudest}}}",
                    ours.len() == theirs.len(), off(worst), theirs[worst], ours[worst]
                );
            }
            other => panic!("unknown command {other}"),
        }
    }
}

fn seeds() -> Seeds {
    Seeds { manager: 0, sounds: 0, records: 0, music: 0 }
}
