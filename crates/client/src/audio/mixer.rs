//! Software mixer with the channel rules of Beta's sound library.
//!
//! There are 28 channels for effects and 4 for streams. A new sound takes a free channel, or else
//! one that plays a sound without priority, or else is not heard. Volume falls off linearly with
//! distance. Panning, resampling and scaling follow the OpenAL library Beta ships with.

use super::decode::Sample;
use super::Listener;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

pub const EFFECT_CHANNELS: usize = 28;
pub const STREAM_CHANNELS: usize = 4;

/// OpenAL steps through a sample in fixed point with this many parts per frame.
const FRACTION_BITS: u32 = 14;
const FRACTION_ONE: u32 = 1 << FRACTION_BITS;

/// Samples of a stream that are decoded but not yet played.
#[derive(Debug, Default)]
pub struct StreamBuffer {
    pub channels: usize,
    pub rate: u32,
    pub queue: VecDeque<i16>,
    pub ended: bool,
}

#[derive(Debug)]
pub enum Audio {
    Sample(Arc<Sample>),
    Stream(StreamBuffer),
}

#[derive(Debug)]
pub struct MixSource {
    pub priority: bool,
    pub streaming: bool,
    pub pos: [f32; 3],
    pub range: Option<f32>,
    pub volume: f32,
    pub pitch: f32,
    pub audio: Audio,
    /// Read position in frames, relative to the start of the sample or of the stream queue, and the
    /// part of a frame beyond it in units of 1 / FRACTION_ONE.
    cursor: usize,
    fraction: u32,
    playing: bool,
    /// Left and right level this source would reach in the next frame.
    level: [f32; 2],
}

impl MixSource {
    pub fn new(audio: Audio, priority: bool, pos: [f32; 3], range: Option<f32>) -> Self {
        let streaming = matches!(audio, Audio::Stream(_));
        MixSource { priority, streaming, pos, range, volume: 1.0, pitch: 1.0, audio, cursor: 0, fraction: 0, playing: false, level: [0.0; 2] }
    }

    /// Volume factor from distance alone.
    pub fn distance_gain(&self, ears: [f32; 3]) -> f32 {
        distance_gain(self.pos, ears, self.range)
    }
}

/// 1 at the source, 0 at `range` and beyond.
pub fn distance_gain(pos: [f32; 3], ears: [f32; 3], range: Option<f32>) -> f32 {
    let Some(range) = range else { return 1.0 };
    let squared: f64 = (0..3).map(|i| (pos[i] - ears[i]) as f64).map(|d| d * d).sum();
    let distance = squared.sqrt() as f32;
    let gain = if distance <= 0.0 {
        1.0
    } else if distance >= range {
        0.0
    } else {
        1.0 - distance / range
    };
    gain.clamp(0.0, 1.0)
}

/// Pitch is limited to one octave either way.
pub fn clamp_pitch(pitch: f32) -> f32 {
    if pitch < 0.5 {
        0.5
    } else if pitch > 2.0 {
        2.0
    } else {
        pitch
    }
}

/// Names of the sources that own each channel, and where the search for a free one starts.
#[derive(Debug, Clone)]
pub struct Channels {
    owners: Vec<Option<String>>,
    next: usize,
}

/// State of a channel's current owner, as far as taking the channel away is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Idle,
    Playing,
    PlayingPriority,
}

impl Channels {
    pub fn new(count: usize) -> Self {
        Channels { owners: vec![None; count], next: 0 }
    }

    /// Choose a channel for `name` and record it as the owner.
    pub fn claim(&mut self, name: &str, state: impl Fn(&str) -> Owner) -> Option<usize> {
        if let Some(i) = self.owners.iter().position(|o| o.as_deref() == Some(name)) {
            return Some(i);
        }
        let count = self.owners.len();
        let order = (0..count).map(|i| (self.next + i) % count);
        let owner = |i: usize| self.owners[i].as_deref().map_or(Owner::Idle, &state);
        let free = order.clone().find(|i| owner(*i) == Owner::Idle);
        let chosen = free.or_else(|| order.clone().find(|i| owner(*i) != Owner::PlayingPriority))?;
        self.next = (chosen + 1) % count;
        self.owners[chosen] = Some(name.to_string());
        Some(chosen)
    }

    pub fn owner(&self, channel: usize) -> Option<&str> {
        self.owners[channel].as_deref()
    }
}

pub struct Mixer {
    sources: HashMap<String, MixSource>,
    effects: Channels,
    streams: Channels,
    listener: Listener,
    /// Added to the output and fading, against the click of a start, a stop or a change of volume.
    smoothing: [f32; 2],
}

/// Share of `smoothing` lost per frame.
const FADE: f32 = 1.0 / 256.0;
/// Smoothing below this is dropped.
const FADED: f32 = 1.0 / 32768.0;

impl Default for Mixer {
    fn default() -> Self {
        Mixer {
            sources: HashMap::new(),
            effects: Channels::new(EFFECT_CHANNELS),
            streams: Channels::new(STREAM_CHANNELS),
            listener: Listener { pos: [0.0; 3], look: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0] },
            smoothing: [0.0; 2],
        }
    }
}

impl Mixer {
    pub fn insert(&mut self, name: String, source: MixSource) {
        if let Some(old) = self.sources.insert(name, source) {
            self.smooth(old.level);
        }
    }

    fn smooth(&mut self, jump: [f32; 2]) {
        self.smoothing = [0, 1].map(|c| self.smoothing[c] + jump[c]);
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut MixSource> {
        self.sources.get_mut(name)
    }

    pub fn set_listener(&mut self, listener: Listener) {
        self.listener = listener;
    }

    pub fn is_playing(&self, name: &str) -> bool {
        self.sources.get(name).is_some_and(|s| s.playing)
    }

    pub fn playing(&self) -> Vec<String> {
        let mut names: Vec<String> = self.sources.iter().filter(|(_, s)| s.playing).map(|(name, _)| name.clone()).collect();
        names.sort();
        names
    }

    /// Who has each channel for effects, and where the search for the next one starts.
    pub fn channels(&self) -> (Vec<&str>, usize) {
        (self.effects.owners.iter().map(|o| o.as_deref().unwrap_or("")).collect(), self.effects.next)
    }

    pub fn play(&mut self, name: &str) {
        let Some(source) = self.sources.get(name) else { return };
        if source.playing {
            return;
        }
        let channels = if source.streaming { &mut self.streams } else { &mut self.effects };
        let previous = channels.owners.clone();
        let sources = &self.sources;
        let state = |owner: &str| match sources.get(owner) {
            Some(s) if s.playing && s.priority => Owner::PlayingPriority,
            Some(s) if s.playing => Owner::Playing,
            _ => Owner::Idle,
        };
        let Some(channel) = channels.claim(name, state) else { return };
        if let Some(old) = previous[channel].as_deref().filter(|old| *old != name) {
            if let Some(s) = self.sources.get_mut(old) {
                s.playing = false;
            }
        }
        let source = self.sources.get_mut(name).expect("checked above");
        source.playing = true;
        (source.cursor, source.fraction) = (0, 0);
    }

    pub fn stop(&mut self, name: &str) {
        if let Some(s) = self.sources.get_mut(name) {
            s.playing = false;
        }
    }

    /// Streams that need more decoded samples, with the number of frames still queued.
    pub fn hungry_streams(&self, below_seconds: f32) -> Vec<String> {
        self.sources
            .iter()
            .filter(|(_, s)| match &s.audio {
                Audio::Stream(b) => {
                    let frames = b.queue.len() / b.channels.max(1);
                    s.playing && !b.ended && (frames as f32) < b.rate as f32 * below_seconds
                }
                Audio::Sample(_) => false,
            })
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Mix the next frames into `out` (interleaved stereo).
    pub fn render(&mut self, out: &mut [f32], rate: u32) {
        out.fill(0.0);
        for source in self.sources.values_mut() {
            let before = std::mem::take(&mut source.level);
            let first = if source.playing {
                let gain = source.distance_gain(self.listener.pos) * source.volume;
                source.mix(out, rate, gain, pan_gains(source.pos, &self.listener))
            } else {
                [0.0; 2]
            };
            for c in 0..2 {
                self.smoothing[c] += before[c] - first[c];
            }
        }
        for c in 0..2 {
            // OpenAL forgot about negative values here, so only jumps down are smoothed.
            if self.smoothing[c] < FADED {
                self.smoothing[c] = 0.0;
                continue;
            }
            for frame in out.chunks_exact_mut(2) {
                frame[c] += self.smoothing[c];
                self.smoothing[c] -= self.smoothing[c] * FADE;
            }
        }
        for v in out {
            *v = v.clamp(-1.0, 1.0);
        }
    }
}

impl MixSource {
    /// Adds the next frames to `out`. Returns the first one and keeps the one after the last in `level`.
    fn mix(&mut self, out: &mut [f32], rate: u32, gain: f32, pan: (f32, f32)) -> [f32; 2] {
        let (channels, source_rate) = match &self.audio {
            Audio::Sample(s) => (s.channels, s.rate),
            Audio::Stream(b) => (b.channels, b.rate),
        };
        if channels == 0 {
            self.playing = false;
            return [0.0; 2];
        }
        let step = ((self.pitch * source_rate as f32 / rate as f32 * FRACTION_ONE as f32) as u32).max(1);
        let read = |frame: usize, channel: usize| -> Option<f32> {
            let i = frame * channels + channel;
            match &self.audio {
                Audio::Sample(s) => s.data.get(i),
                Audio::Stream(b) => b.queue.get(i),
            }
            .map(|v| *v as f32 * (1.0 / 32767.0))
        };
        let (mut at, mut fraction) = (self.cursor, self.fraction);
        let mut finished = false;
        let level = |at: usize, fraction: u32| -> Option<[f32; 2]> {
            let blend = fraction as f32 * (1.0 / FRACTION_ONE as f32);
            let sample = |c: usize| -> Option<f32> {
                let a = read(at, c)?;
                let b = read(at + 1, c).unwrap_or(0.0);
                Some(a + (b - a) * blend)
            };
            let first = sample(0)?;
            Some(match channels {
                1 => [first * (pan.0 * gain), first * (pan.1 * gain)],
                _ => [first * gain, sample(1).unwrap_or(0.0) * gain],
            })
        };
        let start = level(at, fraction).unwrap_or_default();
        for frame in out.chunks_exact_mut(2) {
            let Some(now) = level(at, fraction) else {
                finished = true;
                break;
            };
            frame[0] += now[0];
            frame[1] += now[1];
            fraction += step;
            at += (fraction >> FRACTION_BITS) as usize;
            fraction &= FRACTION_ONE - 1;
        }
        let next = level(at, fraction).unwrap_or_default();
        (self.cursor, self.fraction) = (at, fraction);
        match &mut self.audio {
            Audio::Sample(_) => {
                if finished {
                    self.playing = false;
                }
            }
            Audio::Stream(b) => {
                // Drop what was played. An empty queue before the end is only a late decoder.
                let used = self.cursor.min(b.queue.len() / channels);
                b.queue.drain(..used * channels);
                self.cursor -= used;
                if finished {
                    (self.cursor, self.fraction) = (0, 0);
                    if b.ended {
                        self.playing = false;
                    }
                }
            }
        }
        self.level = next;
        start
    }
}

/// Left and right gain for a mono sound.
///
/// OpenAL puts the two speakers straight to the left and right. The horizontal angle between them sets how
/// the power is shared, in front as well as behind. The more a sound comes from above or below, the less that
/// counts; both speakers play at least an equal share of the rest.
fn pan_gains(pos: [f32; 3], ears: &Listener) -> (f32, f32) {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let d = [0, 1, 2].map(|i| pos[i] - ears.pos[i]);
    let (f, u) = (ears.look, ears.up);
    let right = [f[1] * u[2] - f[2] * u[1], f[2] * u[0] - f[0] * u[2], f[0] * u[1] - f[1] * u[0]];
    let length = dot(d, d).sqrt();
    let (mut left_gain, mut right_gain, mut level) = (0.0, 0.0, 0.0);
    if length > f32::EPSILON {
        let (side, ahead) = (dot(d, right) / length, dot(d, f) / length);
        level = (side * side + ahead * ahead).sqrt();
        // 0 at the left speaker, 1 at the right one.
        let quarter = std::f32::consts::FRAC_PI_2;
        let angle = side.atan2(ahead);
        let share = if angle.abs() <= quarter { (angle + quarter) / (2.0 * quarter) } else { (3.0 * quarter - angle.abs()) / (2.0 * quarter) };
        let share = if angle < -quarter { 1.0 - share } else { share };
        (left_gain, right_gain) = ((1.0 - share).max(0.0).sqrt() * level, share.max(0.0).sqrt() * level);
    }
    let rest = 0.5f32.sqrt() * (1.0 - level);
    (left_gain.max(rest), right_gain.max(rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frames: usize) -> Audio {
        Audio::Sample(Arc::new(Sample { channels: 1, rate: 1000, data: vec![16384; frames] }))
    }

    #[test]
    fn plays_to_the_end_and_stops() {
        let mut m = Mixer::default();
        m.insert("a".into(), MixSource::new(tone(10), false, [0.0; 3], Some(16.0)));
        m.play("a");
        let mut out = [0.0; 16];
        m.render(&mut out, 1000);
        assert!(m.is_playing("a"));
        assert!((out[0] - 0.5 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4, "{}", out[0]);
        m.render(&mut out, 1000);
        assert!(!m.is_playing("a"));
    }

    #[test]
    fn sounds_to_the_right_are_louder_on_the_right() {
        let ears = Listener { pos: [0.0; 3], look: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0] };
        let (l, r) = pan_gains([5.0, 0.0, 0.0], &ears);
        assert!(l < 0.01 && r > 0.99);
    }

    #[test]
    fn quiet_sounds_give_way_and_priority_sounds_do_not() {
        let mut c = Channels::new(2);
        assert_eq!(c.claim("a", |_| Owner::PlayingPriority), Some(0));
        assert_eq!(c.claim("b", |_| Owner::PlayingPriority), Some(1));
        assert_eq!(c.claim("c", |_| Owner::PlayingPriority), None);
        let state = |n: &str| if n == "a" { Owner::PlayingPriority } else { Owner::Playing };
        assert_eq!(c.claim("c", state), Some(1));
    }

    #[test]
    fn a_starved_stream_keeps_playing() {
        let mut m = Mixer::default();
        let buffer = StreamBuffer { channels: 2, rate: 1000, queue: vec![100; 8].into(), ended: false };
        m.insert("s".into(), MixSource::new(Audio::Stream(buffer), true, [0.0; 3], None));
        m.play("s");
        m.render(&mut [0.0; 64], 1000);
        assert!(m.is_playing("s"));
        if let Audio::Stream(b) = &mut m.get_mut("s").unwrap().audio {
            b.ended = true;
        }
        m.render(&mut [0.0; 64], 1000);
        assert!(!m.is_playing("s"));
    }
}
