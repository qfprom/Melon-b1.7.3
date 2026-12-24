//! Our side of the client shell harnesses. Takes the same scripts as tools/oracle/app/ShellOracle.java
//! and prints the same JSON lines.

#[path = "support/recorder.rs"]
mod recorder;

use melon_client::audio::{blocks, decode, mixer, Seeds, SoundManager};
use melon_client::input::{key_name, MouseLook, MoveKeys, ViewAngles};
use melon_client::options::{Effect, Options, OptionsFile, Setting};
use melon_client::plug::{PlayerView, ScaledSize};
use melon_client::timer::{Now, Timer};
use melon_core::java_random::JavaRandom;
use std::cell::RefCell;
use recorder::{bits, Log, Recorder};
use std::path::PathBuf;
use std::rc::Rc;
use std::str::FromStr;

fn main() {
    let part = std::env::args().nth(1).expect("which part to run");
    let script = std::io::read_to_string(std::io::stdin()).expect("script on stdin");
    let lines = script.lines().map(|l| l.split(' ').collect::<Vec<_>>());
    match part.as_str() {
        "options" => options(lines),
        "timer" => timer(lines),
        "mouse" => mouse(lines),
        "scale" => scale(lines),
        "keys" => keys(lines),
        "sounds" => sounds(lines),
        "mus" => mus(lines),
        "gain" => gain(lines),
        "decode" => decode_files(&script),
        "blocks" => block_sounds(),
        "key_names" => key_names(),
        _ => panic!("unknown part {part}"),
    }
}

fn num<T: FromStr>(text: &str) -> T {
    text.parse().unwrap_or_else(|_| panic!("bad number {text}"))
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).expect("hex")).collect()
}

/// Settings by their constant in the jar's enum.
fn setting(name: &str) -> Setting {
    match name {
        "a" => Setting::Music,
        "b" => Setting::Sound,
        "c" => Setting::InvertMouse,
        "d" => Setting::Sensitivity,
        "e" => Setting::RenderDistance,
        "f" => Setting::ViewBobbing,
        "g" => Setting::Anaglyph,
        "h" => Setting::AdvancedOpengl,
        "i" => Setting::FramerateLimit,
        "j" => Setting::Difficulty,
        "k" => Setting::Graphics,
        "l" => Setting::AmbientOcclusion,
        _ => Setting::GuiScale,
    }
}

fn options<'a>(lines: impl Iterator<Item = Vec<&'a str>>) {
    let dir = std::env::temp_dir().join(format!("melon-options-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp folder");
    let path = dir.join("options.txt");
    let store = OptionsFile::new(&dir);
    let mut options = Options::default();
    let mut effects = Vec::new();
    for w in lines {
        let effect = match w[0] {
            "file" => {
                std::fs::write(&path, unhex(w.get(1).unwrap_or(&""))).expect("write");
                options = store.load();
                Effect::None
            }
            "cycle" => options.cycle(setting(w[1]), num(w[2])),
            "slide" => options.set_slider(setting(w[1]), num(w[2])),
            _ => {
                store.save(&options);
                let file = std::fs::read(&path).expect("read");
                println!("{{\"file\":\"{}\",\"effects\":\"{}\"}}", hex(&file), effects.join(" "));
                effects.clear();
                Effect::None
            }
        };
        match effect {
            Effect::None => {}
            Effect::Sound => effects.push("volume"),
            Effect::ReloadChunks => effects.push("chunks"),
            Effect::ReloadTextures => effects.push("textures"),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn timer<'a>(lines: impl Iterator<Item = Vec<&'a str>>) {
    let mut timer = Timer::new(20.0, Now { wall_ms: 0, mono_ns: 0 });
    for w in lines {
        let now = Now { wall_ms: num(w[1]), mono_ns: num(w[2]) };
        if w[0] == "start" {
            timer = Timer::new(20.0, now);
        } else {
            timer.advance(now);
            println!("{{\"ticks\":{},\"partial\":{}}}", timer.ticks, bits(timer.partial));
        }
    }
}

fn mouse<'a>(lines: impl Iterator<Item = Vec<&'a str>>) {
    let mut options = Options::default();
    let mut smooth = false;
    let mut look = MouseLook::default();
    let mut view = ViewAngles::default();
    for w in lines {
        if w[0] == "start" {
            options.sensitivity = num(w[1]);
            options.invert_mouse = w[2] == "1";
            smooth = w[3] == "1";
            (look, view) = Default::default();
        } else {
            let (yaw, pitch) = look.rotation(num(w[1]), num(w[2]), &options, smooth);
            view.turn(yaw, pitch);
            let out = [view.yaw, view.pitch, view.prev_yaw, view.prev_pitch].map(bits);
            println!("{{\"view\":{out:?}}}");
        }
    }
}

fn scale<'a>(lines: impl Iterator<Item = Vec<&'a str>>) {
    for w in lines {
        let s = ScaledSize::new(num(w[2]), num(w[0]), num(w[1]));
        let exact = [s.exact.0, s.exact.1].map(|v| v.to_bits() as i64);
        println!("{{\"scale\":[{},{},{},{},{}]}}", s.width, s.height, s.factor, exact[0], exact[1]);
    }
}

fn keys<'a>(lines: impl Iterator<Item = Vec<&'a str>>) {
    let mut options = Options::default();
    let mut movement = MoveKeys::default();
    for w in lines {
        match w[0] {
            "bind" => options.keys[num::<usize>(w[1])] = num(w[2]),
            "reset" => movement.reset(),
            _ => {
                movement.key_event(num(w[1]), w[2] == "1", &options);
                let m = movement.sample();
                println!("{{\"move\":[{},{},{},{}]}}", bits(m.strafe), bits(m.forward), m.jump, m.sneak);
            }
        }
    }
}

fn sounds<'a>(lines: impl Iterator<Item = Vec<&'a str>>) {
    let log = Rc::new(RefCell::new(Log::default()));
    let seeds = Seeds { manager: 0, sounds: 0, records: 0, music: 0 };
    let mut options = Options::default();
    let mut manager = SoundManager::new(Box::new(Recorder(log.clone())), seeds, &options);
    let mut world = JavaRandom::new(0);
    let mut player = PlayerView::default();
    for w in lines {
        let f = |i: usize| num::<f32>(w[i]);
        let d = |i: usize| [num::<f64>(w[i]), num(w[i + 1]), num(w[i + 2])];
        match w[0] {
            "start" => {
                let seeds = Seeds { manager: num(w[1]), sounds: num(w[2]), records: num(w[3]), music: num(w[4]) };
                log.borrow_mut().playing.clear();
                options = Options::default();
                manager = SoundManager::new(Box::new(Recorder(log.clone())), seeds, &options);
                world = JavaRandom::new(num(w[1]));
                player = PlayerView::default();
            }
            "file" => manager.add_resource(w[1], &PathBuf::from(format!("/r/{}", w[1]))),
            "volumes" => {
                (options.music, options.sound) = (f(1), f(2));
                manager.options_changed(&options);
            }
            "music" => (0..num(w[1])).for_each(|_| manager.tick_music()),
            "finish" => drop(log.borrow_mut().playing.remove(w[1])),
            "player" => {
                (player.prev_pos, player.pos) = (d(1), d(4));
                (player.angles.prev_yaw, player.angles.yaw) = (f(7), f(8));
            }
            "listen" => manager.update_listener(Some(&player), f(1)),
            "at" => manager.play_at(w[1], [f(2), f(3), f(4)], f(5), f(6)),
            "world" => manager.play_in_world(w[1], d(2), f(5), f(6), player.pos),
            "interface" => manager.play_interface(w[1], f(2), f(3)),
            "record" => manager.play_record(Some(w[1]).filter(|n| *n != "-"), [f(2), f(3), f(4)], f(5)),
            "effect" if w[1] == "2000" => {
                for (pos, motion) in blocks::dispenser_smoke(num(w[2]), num(w[3]), num(w[4]), num(w[5]), &mut world) {
                    let [x, y, z, a, b, c] = [pos[0], pos[1], pos[2], motion[0], motion[1], motion[2]].map(|v| v.to_bits() as i64);
                    log.borrow_mut().lines.push(format!("smoke {x} {y} {z} {a} {b} {c}"));
                }
            }
            _ => {
                let at = [num(w[2]), num(w[3]), num(w[4])];
                manager.play_effect(num(w[1]), at, num(w[5]), &mut world, 0.0, player.pos);
            }
        }
        let lines = std::mem::take(&mut log.borrow_mut().lines);
        println!("{{\"log\":{lines:?}}}");
    }
}

fn mus<'a>(lines: impl Iterator<Item = Vec<&'a str>>) {
    for w in lines {
        let mut data = unhex(w[1]);
        decode::unscramble(&mut data, w[0]);
        println!("{{\"data\":\"{}\"}}", hex(&data));
    }
}

/// `SOUND_FILE<TAB>RAW_FILE`: decodes the sound and measures how far it is from the raw samples.
fn decode_files(script: &str) {
    for line in script.lines() {
        let (sound, raw) = line.split_once('\t').expect("two paths");
        let ours = match decode::load(sound.as_ref()) {
            Ok(s) => s,
            Err(e) => {
                println!("{{\"error\":{:?}}}", e.to_string());
                continue;
            }
        };
        let raw = std::fs::read(raw).expect("raw samples");
        let theirs: Vec<i16> = raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let worst = ours.data.iter().zip(&theirs).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap_or(0);
        println!(
            "{{\"rate\":{},\"channels\":{},\"samples\":{},\"expected\":{},\"worst\":{worst}}}",
            ours.rate, ours.channels, ours.data.len(), theirs.len()
        );
    }
}

fn gain<'a>(lines: impl Iterator<Item = Vec<&'a str>>) {
    for w in lines {
        let gain = mixer::distance_gain([num(w[0]), 0.0, 0.0], [0.0; 3], Some(num(w[1])));
        println!("{{\"gain\":{},\"pitch\":{}}}", bits(gain), bits(mixer::clamp_pitch(num(w[2]))));
    }
}

fn block_sounds() {
    for id in 1..=96u8 {
        let s = blocks::block_sound(id);
        println!("{{\"id\":{id},\"break\":\"{}\",\"step\":\"{}\",\"volume\":{},\"pitch\":{}}}", s.break_name, s.step_name, bits(s.volume), bits(s.pitch));
    }
}

fn key_names() {
    for code in 0..256 {
        if let Some(name) = key_name(code) {
            println!("{{\"code\":{code},\"name\":\"{name}\"}}");
        }
    }
}
