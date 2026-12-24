//! Audio output. A worker thread loads files and feeds streams; the sound card pulls mixed samples.
//!
//! Without a sound card, or in silent mode, the worker consumes the samples at normal speed so that
//! "is this still playing" gives the same answers.

use super::decode::{self, Decoder, Sample};
use super::mixer::{clamp_pitch, Audio, MixSource, Mixer, StreamBuffer};
use super::{AudioBackend, Listener, Source};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

const STREAM_AHEAD_SECONDS: f32 = 1.0;
const WAKE_EVERY: Duration = Duration::from_millis(20);
const SILENT_RATE: u32 = 44100;

enum Command {
    Create { name: String, path: PathBuf, priority: bool, streaming: bool, pos: [f32; 3], range: Option<f32> },
    Pitch(String, f32),
    Volume(String, f32),
    Play(String),
    Stop(String),
    Listener(Listener),
}

/// Handle used by the game thread. Dropping it stops the worker.
pub struct Engine {
    mixer: Arc<Mutex<Mixer>>,
    commands: Route,
    silent: bool,
}

/// Where commands go.
enum Route {
    /// Not started yet: dropped.
    Nowhere,
    Worker(Sender<Command>),
    /// Carried out at once, for tests that mix with [`Engine::render`].
    Here(Box<Worker>),
}

fn lock(mixer: &Mutex<Mixer>) -> MutexGuard<'_, Mixer> {
    mixer.lock().unwrap_or_else(|e| e.into_inner())
}

impl Engine {
    /// `silent` never opens a sound card.
    pub fn new(silent: bool) -> Self {
        Engine { mixer: Arc::default(), commands: Route::Nowhere, silent }
    }

    /// An engine without a thread or a sound card. Nothing plays except through [`Engine::render`].
    pub fn offline() -> Self {
        let mixer = Arc::<Mutex<Mixer>>::default();
        let worker = Worker::new(mixer.clone(), true);
        Engine { mixer, commands: Route::Here(Box::new(worker)), silent: true }
    }

    /// Mix the next frames of an offline engine into `out` (interleaved stereo).
    pub fn render(&mut self, out: &mut [f32], rate: u32) {
        // OpenAL mixes at most this many frames at a time.
        for part in out.chunks_mut(2 * 2048) {
            if let Route::Here(worker) = &mut self.commands {
                worker.feed_streams();
            }
            lock(&self.mixer).render(part, rate);
        }
    }

    /// Names of everything that plays now, sorted.
    pub fn playing(&self) -> Vec<String> {
        lock(&self.mixer).playing()
    }

    /// The channels for effects, as JSON, for comparing with the jar.
    pub fn channels(&self) -> String {
        let mixer = lock(&self.mixer);
        let (owners, next) = mixer.channels();
        format!("\"next\":{next},\"channels\":{owners:?}")
    }

    fn send(&mut self, command: Command) {
        match &mut self.commands {
            Route::Nowhere => {}
            Route::Worker(tx) => drop(tx.send(command)),
            Route::Here(worker) => worker.apply(command),
        }
    }
}

impl AudioBackend for Engine {
    fn start(&mut self) {
        if matches!(self.commands, Route::Here(_)) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let mixer = self.mixer.clone();
        let silent = self.silent;
        let spawned = thread::Builder::new().name("audio".into()).spawn(move || Worker::new(mixer, silent).run(rx));
        match spawned {
            Ok(_) => self.commands = Route::Worker(tx),
            Err(e) => eprintln!("audio: {e}"),
        }
    }

    fn create(&mut self, s: &Source) {
        self.send(Command::Create {
            name: s.name.into(),
            path: s.entry.path.clone(),
            priority: s.priority,
            streaming: s.streaming,
            pos: s.pos,
            range: s.range,
        });
    }

    fn set_pitch(&mut self, name: &str, pitch: f32) {
        self.send(Command::Pitch(name.into(), pitch));
    }

    fn set_volume(&mut self, name: &str, volume: f32) {
        self.send(Command::Volume(name.into(), volume));
    }

    fn play(&mut self, name: &str) {
        self.send(Command::Play(name.into()));
    }

    fn stop(&mut self, name: &str) {
        self.send(Command::Stop(name.into()));
    }

    fn is_playing(&mut self, name: &str) -> bool {
        lock(&self.mixer).is_playing(name)
    }

    fn set_listener(&mut self, listener: Listener) {
        self.send(Command::Listener(listener));
    }
}

struct Worker {
    mixer: Arc<Mutex<Mixer>>,
    samples: HashMap<PathBuf, Option<Arc<Sample>>>,
    decoders: HashMap<String, Decoder>,
    /// Kept alive while sound plays; `None` when there is no sound card.
    output: Option<cpal::Stream>,
}

impl Worker {
    fn new(mixer: Arc<Mutex<Mixer>>, silent: bool) -> Self {
        let output = if silent {
            None
        } else {
            open_output(mixer.clone()).map_err(|e| eprintln!("audio: no output, playing silently: {e}")).ok()
        };
        Worker { mixer, samples: HashMap::new(), decoders: HashMap::new(), output }
    }

    fn run(mut self, commands: Receiver<Command>) {
        let mut last = Instant::now();
        let mut scratch = Vec::new();
        loop {
            match commands.recv_timeout(WAKE_EVERY) {
                Ok(command) => {
                    self.apply(command);
                    while let Ok(command) = commands.try_recv() {
                        self.apply(command);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.feed_streams();
            if self.output.is_none() {
                let frames = (last.elapsed().as_secs_f64() * SILENT_RATE as f64) as usize;
                last += Duration::from_secs_f64(frames as f64 / SILENT_RATE as f64);
                scratch.resize(frames.min(SILENT_RATE as usize) * 2, 0.0);
                lock(&self.mixer).render(&mut scratch, SILENT_RATE);
            }
        }
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::Create { name, path, priority, streaming, pos, range } => {
                let audio = if streaming { self.open_stream(&name, &path) } else { self.sample(&path).map(Audio::Sample) };
                if let Some(audio) = audio {
                    lock(&self.mixer).insert(name, MixSource::new(audio, priority, pos, range));
                }
            }
            Command::Pitch(name, pitch) => {
                if let Some(s) = lock(&self.mixer).get_mut(&name) {
                    s.pitch = clamp_pitch(pitch);
                }
            }
            Command::Volume(name, volume) => {
                if let Some(s) = lock(&self.mixer).get_mut(&name) {
                    s.volume = volume;
                }
            }
            Command::Play(name) => lock(&self.mixer).play(&name),
            Command::Stop(name) => lock(&self.mixer).stop(&name),
            Command::Listener(listener) => lock(&self.mixer).set_listener(listener),
        }
    }

    fn sample(&mut self, path: &PathBuf) -> Option<Arc<Sample>> {
        self.samples
            .entry(path.clone())
            .or_insert_with(|| {
                decode::load(path).map(Arc::new).map_err(|e| eprintln!("audio: {}: {e}", path.display())).ok()
            })
            .clone()
    }

    fn open_stream(&mut self, name: &str, path: &PathBuf) -> Option<Audio> {
        let mut decoder = Decoder::open(path).map_err(|e| eprintln!("audio: {}: {e}", path.display())).ok()?;
        let (channels, rate) = decoder.format();
        let mut buffer = StreamBuffer { channels, rate, ..Default::default() };
        fill(&mut decoder, &mut buffer);
        self.decoders.insert(name.into(), decoder);
        Some(Audio::Stream(buffer))
    }

    /// Decode ahead without holding the lock the sound card needs.
    fn feed_streams(&mut self) {
        let hungry = lock(&self.mixer).hungry_streams(STREAM_AHEAD_SECONDS);
        for name in hungry {
            let Some(decoder) = self.decoders.get_mut(&name) else { continue };
            let (channels, rate) = decoder.format();
            let mut more = StreamBuffer { channels, rate, ..Default::default() };
            fill(decoder, &mut more);
            if let Some(MixSource { audio: Audio::Stream(buffer), .. }) = lock(&self.mixer).get_mut(&name) {
                buffer.queue.append(&mut more.queue);
                buffer.ended = more.ended;
            }
        }
    }
}

fn fill(decoder: &mut Decoder, buffer: &mut StreamBuffer) {
    let wanted = (buffer.rate as f32 * STREAM_AHEAD_SECONDS) as usize * buffer.channels;
    while buffer.queue.len() < wanted {
        match decoder.next() {
            Some(piece) => buffer.queue.extend(piece),
            None => {
                buffer.ended = true;
                return;
            }
        }
    }
}

fn open_output(mixer: Arc<Mutex<Mixer>>) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    let device = cpal::default_host().default_output_device().ok_or("no output device")?;
    let config = device.default_output_config()?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, mixer),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, mixer),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, mixer),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, mixer),
        other => return Err(format!("unsupported sample format {other}").into()),
    }?;
    stream.play()?;
    Ok(stream)
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let channels = config.channels as usize;
    let rate = config.sample_rate.0;
    let mut stereo = Vec::new();
    let fill = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        stereo.resize(out.len() / channels * 2, 0.0);
        lock(&mixer).render(&mut stereo, rate);
        for (frame, mixed) in out.chunks_exact_mut(channels).zip(stereo.chunks_exact(2)) {
            for (i, sample) in frame.iter_mut().enumerate() {
                // Mono cards get the average; extra speakers stay silent.
                let v = match (channels, i) {
                    (1, _) => (mixed[0] + mixed[1]) * 0.5,
                    (_, 0 | 1) => mixed[i],
                    _ => 0.0,
                };
                *sample = T::from_sample(v);
            }
        }
    };
    device.build_output_stream(config, fill, |e| eprintln!("audio: {e}"), None)
}
