//! `--control <port>`: drive the client from a script over a line protocol on 127.0.0.1.
//!
//! One command per line, one reply line per command. Replies start with `ok` or `error`, except
//! `state`, which returns one JSON object. Commands that take time reply when they are done.
//!
//! ```text
//! state                      describe the client as JSON
//! keys W+SPACE 20            hold keys for 20 ticks (default 1), then release them
//! type hello                 type text
//! turn 90 0                  turn right by 90 degrees; the second number is down
//! look 0 45                  set yaw and pitch
//! click 640 300 [left]       move the pointer to window pixels and click
//! click left [20]            click where the pointer is, or hold for 20 ticks
//! wait 20                    let 20 ticks pass
//! wait_world                 wait until loading ends
//! start <folder> [seed]      load or create a single player world
//! connect <host> [port]      join a server
//! screenshot <path>          save the next frame as PNG
//! command /give 1 64         send chat or a command
//! entities                   name and place of each entity in the world
//! chunks                     chunks in memory
//! dice                       the next number of each random source, for scripts in stepped time
//! panic                      fail, to test that the world is saved
//! quit
//! ```
//!
//! With `--stepped`, time moves only by these, and `wait` and the like are of no use:
//!
//! ```text
//! step 20 [1.0]              20 times one tick and one frame, drawn at this part of a tick
//! frames 2 [0.5]             two frames without a tick
//! settle 100                 load and mesh all land in sight, and adapt to the light
//! shot <path>                save the last frame as PNG
//! pointer 640 300            move the pointer; down 0, up 0: press and release a button
//! keydown W, keyup W         press and release a key
//! chat, record, toast, award, count, land, hover, open, particle, crumbs, stranger, ride, riding, leave: see `stepped_command`
//! ```

use crate::app::{App, Scripted};
use crate::gui::model::ACHIEVEMENT_BASE;
use crate::input::{key_by_name, KeyEvent};
use crate::plug::{Screen, StartRequest, WorldEvent};
use melon_core::entity::{unseeded, Entity, EntityKind};
use melon_core::world::World;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

const DEFAULT_PORT: u16 = 25565;
const LONGEST_LINE: u64 = 4096;

pub struct Request {
    line: String,
    reply: Sender<String>,
}

/// A command that finishes on a later tick.
struct Job {
    reply: Sender<String>,
    kind: JobKind,
}

enum JobKind {
    /// Not before a picture showed it, because lists look at the mouse only then.
    Release { keys: Vec<i32>, button: Option<i32>, at: i32, shown: bool },
    Wait { until: i32 },
    WaitWorld,
    /// Until all queued frames are drawn.
    Turns,
}

/// Runs commands on the game thread.
#[derive(Default)]
pub struct Driver {
    requests: Option<Receiver<Request>>,
    jobs: Vec<Job>,
    screenshots: Vec<Sender<String>>,
}

impl Driver {
    /// Listen on 127.0.0.1 only. Port 0 picks a free one. Returns the port in use.
    pub fn listen(&mut self, port: u16) -> io::Result<u16> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let port = listener.local_addr()?.port();
        let (tx, rx) = mpsc::channel();
        self.requests = Some(rx);
        thread::Builder::new().name("control".into()).spawn(move || {
            for stream in listener.incoming().flatten() {
                let tx = tx.clone();
                let _ = thread::Builder::new().name("control client".into()).spawn(move || serve(stream, tx));
            }
        })?;
        Ok(port)
    }

    pub(crate) fn run(&mut self, app: &mut App) {
        for job in std::mem::take(&mut self.jobs) {
            if let Some(job) = advance(job, app) {
                self.jobs.push(job);
            }
        }
        while let Some(request) = self.requests.as_ref().and_then(|r| r.try_recv().ok()) {
            self.execute(request, app);
        }
    }

    /// A picture was drawn.
    pub(crate) fn frame_done(&mut self) {
        for job in &mut self.jobs {
            if let JobKind::Release { shown, .. } = &mut job.kind {
                *shown = true;
            }
        }
    }

    pub(crate) fn screenshot_done(&mut self, result: Result<(), String>) {
        if self.screenshots.is_empty() {
            return;
        }
        let _ = self.screenshots.remove(0).send(match result {
            Ok(()) => "ok".into(),
            Err(e) => format!("error {e}"),
        });
    }

    fn execute(&mut self, request: Request, app: &mut App) {
        let Request { line, reply } = request;
        let (word, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let rest = rest.trim();
        if app.stepped.is_some() {
            if let Some(result) = stepped_command(word, rest, app) {
                return match result {
                    Ok(Some(job)) => self.finish_later(reply, Ok(job)),
                    Ok(None) => drop(reply.send("ok".into())),
                    Err(e) => drop(reply.send(format!("error {e}"))),
                };
            }
        }
        let answer = match word {
            "state" => Ok(app.state_json()),
            "entities" => app.session().ok_or_else(|| "no world".into()).map(|s| entity_list(s.world())),
            "dice" => app.session().ok_or_else(|| "no world".into()).map(|s| {
                format!("ok {} {} {}", unseeded::new_seed(), unseeded::math_random().to_bits(), s.world_mut().rand.next_long())
            }),
            "chunks" => app.session().ok_or_else(|| "no world".into()).map(|s| {
                let mut all: Vec<_> = s.world().chunks.keys().copied().collect();
                all.sort_unstable();
                format!("ok {}", all.iter().map(|(x, z)| format!("{x} {z};")).collect::<String>())
            }),
            "keys" => return self.finish_later(reply, press_keys(rest, app)),
            "click" => return self.finish_later(reply, press_button(rest, app)),
            "wait" => {
                let job = parse(rest, "ticks").map(|n: i32| JobKind::Wait { until: app.ticks_run().saturating_add(n) });
                return self.finish_later(reply, job);
            }
            "wait_world" => return self.finish_later(reply, Ok(JobKind::WaitWorld)),
            "screenshot" if !rest.is_empty() => {
                self.screenshots.push(reply);
                return app.request_screenshot(rest.into());
            }
            "type" => {
                for ch in rest.chars() {
                    app.input.push_key(KeyEvent { code: 0, down: true, ch }, true);
                }
                Ok("ok".into())
            }
            "turn" => two_numbers(rest).and_then(|(yaw, pitch)| turn(app, yaw, pitch)),
            "look" => two_numbers(rest).and_then(|(yaw, pitch)| {
                let now = app.session().ok_or("no world")?.player().angles;
                turn(app, yaw - now.yaw, pitch - now.pitch)
            }),
            "start" => start_local(rest, app),
            "connect" => connect(rest, app),
            "command" => match app.session() {
                Some(s) => {
                    s.chat(rest);
                    Ok("ok".into())
                }
                None => Err("no world".into()),
            },
            "panic" => panic!("asked for by a script"),
            "quit" => {
                app.quit();
                Ok("ok".into())
            }
            _ => Err(format!("unknown command {word}")),
        };
        let _ = reply.send(answer.unwrap_or_else(|e: String| format!("error {e}")));
    }

    fn finish_later(&mut self, reply: Sender<String>, job: Result<JobKind, String>) {
        match job {
            Ok(kind) => self.jobs.push(Job { reply, kind }),
            Err(e) => {
                let _ = reply.send(format!("error {e}"));
            }
        }
    }
}

/// Name and place of every entity in the world, and what it rides, in the order the game keeps them.
fn entity_list(world: &World) -> String {
    let name = |e: &Entity| e.kind.save_name().unwrap_or("null").to_string();
    let one = |e: &Entity| {
        let seat = e.vehicle.and_then(|v| world.entity(v)).map_or(String::new(), |v| format!(" on {}", name(v)));
        format!("{} {} {} {}{seat};", name(e), e.x, e.y, e.z)
    };
    format!("ok {}", world.entities.iter().map(one).collect::<String>())
}

// SWARM-STUB: glue of the picture scripts.
/// The number of "me", of "stranger", or of the nearest entity with this name in save files.
fn nearest(world: &World, name: &str) -> Result<i32, String> {
    let is_me = |e: &&Entity| matches!(&e.kind, EntityKind::Player(p) if p.local);
    let me = world.entities.iter().find(is_me).ok_or("no player")?;
    let far = |e: &Entity| (e.x - me.x).powi(2) + (e.y - me.y).powi(2) + (e.z - me.z).powi(2);
    let called = |e: &&Entity| !is_me(e) && name == if e.is_player() { "stranger" } else { e.kind.save_name().unwrap_or("") };
    let found = if name == "me" { Some(me) } else { world.entities.iter().filter(called).min_by(|a, b| far(a).total_cmp(&far(b))) };
    found.map(|e| e.id).ok_or_else(|| format!("nobody is called {name}"))
}

// SWARM-STUB: glue of the picture scripts (tools/visual_parity.py).
/// Commands of stepped time, or `None` for all others. The real client knows the same ones
/// (tools/oracle/capture/Capture.java).
fn stepped_command(word: &str, rest: &str, app: &mut App) -> Option<Result<Option<JobKind>, String>> {
    let words: Vec<&str> = rest.split_whitespace().collect();
    let word_at = |i: usize| words.get(i).copied().ok_or_else(|| format!("{word} needs more words"));
    let whole = |i: usize| word_at(i).and_then(|w| parse::<i32>(w, "number"));
    let real = |i: usize| word_at(i).and_then(|w| parse::<f64>(w, "number"));
    let mut run = || -> Result<Option<JobKind>, String> {
        match word {
            "step" | "frames" => {
                let partial = words.get(1).map(|w| parse(w, "part of a tick")).transpose()?;
                app.step(whole(0)?, (word == "step").into(), partial);
                return Ok(Some(JobKind::Turns));
            }
            "settle" => app.settle(whole(0)?),
            "shot" => app.save_picture(rest.as_ref())?,
            "pointer" => app.input.move_pointer(whole(0)?, whole(1)?),
            "down" => app.input.push_button(whole(0)?, true),
            "up" => app.input.push_button(whole(0)?, false),
            "keydown" | "keyup" => {
                let name = word_at(0)?;
                let code = key_by_name(name).ok_or_else(|| format!("unknown key {name:?}"))?;
                let down = word == "keydown";
                let ch = name.chars().next().filter(|_| down && name.len() == 1).map_or('\0', |c| c.to_ascii_lowercase());
                app.input.push_key(KeyEvent { code, down, ch }, false);
            }
            "leave" => app.show(Scripted::Title),
            "chat" => app.show(Scripted::Chat(rest.into())),
            "record" => app.show(Scripted::Record(rest.into())),
            "toast" => app.show(Scripted::Toast(whole(0)? as usize)),
            "award" => {
                for i in 0..words.len() {
                    let goal = ACHIEVEMENT_BASE + whole(i)?;
                    app.session().ok_or("no world")?.count(goal, 1);
                }
            }
            "count" => {
                let (stat, amount) = (whole(0)?, whole(1)?);
                app.session().ok_or("no world")?.count(stat, amount);
            }
            "land" => app.load_land(whole(0)?)?,
            // Dropped items start at a random angle, drawn in the order chunks load. That order is not Beta's,
            // so a script gives all of them the same angle.
            "hover" => {
                let angle = real(0)? as f32;
                for e in &mut app.session().ok_or("no world")?.world_mut().entities {
                    if let EntityKind::Item(item) = &mut e.kind {
                        item.hover_start = angle;
                    }
                }
            }
            "open" => {
                let screen = match word_at(0)? {
                    "none" => None,
                    "title" => Some(Screen::MainMenu),
                    "chat" => Some(Screen::Chat),
                    "pause" => Some(Screen::Pause),
                    "dead" => Some(Screen::GameOver),
                    "sleep" => Some(Screen::Sleeping),
                    "inventory" => Some(Screen::Inventory),
                    "disconnected" => Some(Screen::Disconnected { title: "disconnect.disconnected".into(), reason: words[1..].join(" ") }),
                    other => return Err(format!("unknown screen {other}")),
                };
                app.show(Scripted::Screen(screen));
            }
            "stranger" => app.add_stranger(word_at(0)?, [real(1)?, real(2)?, real(3)?], real(4)? as f32, whole(5)?)?,
            "ride" => {
                let world = app.session().ok_or("no world")?.world_mut();
                let (rider, vehicle) = (nearest(world, word_at(0)?)?, nearest(world, word_at(1)?)?);
                world.with_entity(rider, |e, w| e.mount(w, Some(vehicle)));
            }
            "riding" => {
                let world = app.session().ok_or("no world")?.world();
                let rider = nearest(world, word_at(0)?)?;
                if world.entity(rider).is_none_or(|e| e.vehicle.is_none()) {
                    return Err(format!("{} does not ride", words[0]));
                }
            }
            "particle" => {
                let (pos, motion) = ([real(2)?, real(3)?, real(4)?], [real(5)?, real(6)?, real(7)?]);
                for _ in 0..whole(1)? {
                    app.show(Scripted::Event(WorldEvent::Particle { name: word_at(0)?.into(), pos, motion }));
                }
            }
            "crumbs" => {
                let (x, y, z, data) = (whole(0)?, whole(1)?, whole(2)?, whole(3)? | whole(4)? << 8);
                app.show(Scripted::Event(WorldEvent::Effect { id: 2001, x, y, z, data }));
            }
            _ => return Err(String::new()),
        }
        Ok(None)
    };
    match run() {
        Err(e) if e.is_empty() => None,
        result => Some(result),
    }
}

/// Returns the job again when it is not finished.
fn advance(job: Job, app: &mut App) -> Option<Job> {
    let done = match &job.kind {
        JobKind::Release { at, shown, button, .. } => app.ticks_run() >= *at && (*shown || button.is_none()),
        JobKind::Wait { until } => app.ticks_run() >= *until,
        JobKind::WaitWorld => !app.is_loading(),
        JobKind::Turns => !app.has_turns(),
    };
    if !done {
        return Some(job);
    }
    let mut answer = "ok";
    match job.kind {
        JobKind::Release { keys, button, .. } => {
            for code in keys {
                app.input.push_key(KeyEvent { code, down: false, ch: '\0' }, false);
            }
            if let Some(button) = button {
                app.input.push_button(button, false);
            }
        }
        JobKind::WaitWorld if !app.in_world() => answer = "error no world was loaded",
        _ => {}
    }
    let _ = job.reply.send(answer.into());
    None
}

fn parse<T: std::str::FromStr>(text: &str, what: &str) -> Result<T, String> {
    text.parse().map_err(|_| format!("bad {what}: {text:?}"))
}

fn two_numbers(text: &str) -> Result<(f32, f32), String> {
    let (a, b) = text.split_once(' ').ok_or("two numbers are needed")?;
    Ok((parse(a, "number")?, parse(b.trim(), "number")?))
}

fn press_keys(text: &str, app: &mut App) -> Result<JobKind, String> {
    let (names, ticks) = text.split_once(' ').unwrap_or((text, "1"));
    let ticks: i32 = parse(ticks.trim(), "ticks")?;
    let mut keys = Vec::new();
    for name in names.split('+') {
        keys.push(key_by_name(name).ok_or_else(|| format!("unknown key {name:?}"))?);
    }
    for &code in &keys {
        // Letters and digits also type their character, so text fields react to them.
        let ch = crate::input::key_name(code).filter(|n| n.len() == 1).and_then(|n| n.chars().next());
        app.input.push_key(KeyEvent { code, down: true, ch: ch.map_or('\0', |c| c.to_ascii_lowercase()) }, false);
    }
    Ok(JobKind::Release { keys, button: None, at: app.ticks_run().saturating_add(ticks.max(1)), shown: false })
}

fn press_button(text: &str, app: &mut App) -> Result<JobKind, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let named = |word: &str| match word {
        "left" => Ok(0),
        "right" => Ok(1),
        "middle" => Ok(2),
        _ => Err(format!("bad button: {word:?}")),
    };
    let (button, ticks) = match words[..] {
        [x, y, ref rest @ ..] if x.parse::<i32>().is_ok() => {
            app.input.move_pointer(parse(x, "x")?, parse(y, "y")?);
            (named(rest.first().unwrap_or(&"left"))?, 1)
        }
        [button] => (named(button)?, 1),
        [button, ticks] => (named(button)?, parse(ticks, "ticks")?),
        _ => return Err("click x y [button], or click button [ticks]".into()),
    };
    app.input.push_button(button, true);
    Ok(JobKind::Release { keys: Vec::new(), button: Some(button), at: app.ticks_run().saturating_add(ticks.max(1)), shown: false })
}

fn turn(app: &mut App, yaw: f32, pitch: f32) -> Result<String, String> {
    // Sessions take mouse units: 0.15 degrees each, with positive pitch looking up.
    app.session().ok_or("no world")?.turn((yaw as f64 / 0.15) as f32, (-pitch as f64 / 0.15) as f32);
    Ok("ok".into())
}

fn start_local(text: &str, app: &mut App) -> Result<String, String> {
    let (folder, seed) = text.split_once(' ').unwrap_or((text, "0"));
    // The folder is created below the saves directory and must stay there.
    if folder.is_empty() || folder.contains(['/', '\\', ':']) || folder.starts_with('.') {
        return Err(format!("bad folder name {folder:?}"));
    }
    app.start(StartRequest::Local { folder: folder.into(), name: folder.into(), seed: parse(seed.trim(), "seed")? });
    Ok("ok".into())
}

fn connect(text: &str, app: &mut App) -> Result<String, String> {
    let (host, port) = text.split_once([' ', ':']).unwrap_or((text, ""));
    if host.is_empty() {
        return Err("a host is needed".into());
    }
    let port = if port.is_empty() { DEFAULT_PORT } else { parse(port.trim(), "port")? };
    app.start(StartRequest::Remote { host: host.into(), port });
    Ok("ok".into())
}

fn serve(stream: TcpStream, requests: Sender<Request>) {
    let Ok(mut out) = stream.try_clone() else { return };
    let mut reader = BufReader::new(stream);
    loop {
        let mut line = String::new();
        match io::Read::take(&mut reader, LONGEST_LINE).read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        // A web page can make a browser post to a local port. Never run anything from HTTP.
        if line.contains("HTTP/") {
            return;
        }
        if line.trim().is_empty() {
            continue;
        }
        let (tx, rx) = mpsc::channel();
        if requests.send(Request { line, reply: tx }).is_err() {
            return;
        }
        // The game thread drops the sender when it shuts down.
        let answer = rx.recv().unwrap_or_else(|_| "error the client has closed".into());
        if writeln!(out, "{answer}").is_err() {
            return;
        }
    }
}

pub fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
