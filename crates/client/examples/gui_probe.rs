//! Replays GUI cases and compares every quad, texture coordinate, colour and action with the oracle's recording.
//! `gui_probe check <cases> <oracle.bin>` or `gui_probe png <cases> <out dir>`. See tools/test_gui_parity.py.

use melon_client::play::records::Records;
use melon_client::play::remote::RemoteLoader;
use melon_client::plug::{Joining, LoadStep, Loader};
use melon_client::{gui, render};
use melon_core::crafting::craft;
use melon_core::item::ItemStack;
use gui::screens::*;
use gui::*;
use render::{Blend, Renderer};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::rc::Rc;
use std::time::{Duration, Instant};

type Params = HashMap<String, String>;

fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        match b[i] {
            b'%' => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b' ' => "+".into(),
            b'.' | b'-' | b'*' | b'_' => (b as char).to_string(),
            b if b.is_ascii_alphanumeric() => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect::<String>()
        // Java writes half a surrogate pair as a question mark.
        .replace("%EF%BF%BD", "%3F")
}

fn num<T: std::str::FromStr>(p: &Params, k: &str, default: T) -> T {
    p.get(k).and_then(|v| v.parse().ok()).unwrap_or(default)
}
fn flag(p: &Params, k: &str, default: bool) -> bool {
    num(p, k, default as i32) == 1
}
fn text(p: &Params, k: &str) -> String {
    p.get(k).map_or(String::new(), |v| decode(v))
}
fn list<'a>(p: &'a Params, k: &str, sep: char) -> Vec<&'a str> {
    p.get(k).map_or(Vec::new(), |v| v.split(sep).filter(|s| !s.is_empty()).collect())
}

fn stacks(p: &Params, k: &str, size: usize) -> Vec<Option<Stack>> {
    let mut out = vec![None; size];
    for e in list(p, k, '+') {
        let n: Vec<i32> = e.split('_').map(|v| v.parse().unwrap()).collect();
        out[n[0] as usize] = Some(Stack { id: n[1], count: n[2], damage: n[3], pop: n.get(4).copied().unwrap_or(0) });
    }
    out
}

/// Stands where a real parent screen would be.
#[derive(Default)]
struct Parent {
    buttons: Buttons,
}

impl Screen for Parent {
    fn name(&self) -> &'static str {
        "parent"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn draw(&mut self, _: &mut Cx, _: &mut Canvas, _: i32, _: i32, _: f32) {}
    fn answered(&mut self, cx: &mut Cx, yes: bool, index: i32) {
        cx.act(Action::Chat(format!("\u{1}confirmed:{}:{index}", yes as i32)));
    }
}

fn view(p: &Params, kind: &str) -> View {
    let mut o = Options {
        music: num(p, "music", 1.0),
        sound: num(p, "sound", 1.0),
        sensitivity: num(p, "sens", 0.5),
        invert_mouse: flag(p, "invert", false),
        render_distance: num(p, "dist", 0),
        view_bobbing: flag(p, "bob", true),
        anaglyph: flag(p, "ana", false),
        advanced_opengl: flag(p, "agl", false),
        framerate_limit: num(p, "fps", 1),
        fancy_graphics: flag(p, "fancy", true),
        smooth_lighting: flag(p, "ao", true),
        difficulty: num(p, "diff", 2),
        gui_scale: num(p, "gs", 0),
        last_server: text(p, "server"),
        ..Options::default()
    };
    for (i, k) in list(p, "keys", '_').iter().enumerate() {
        o.keys[i] = k.parse().unwrap();
    }
    let inv = stacks(p, "inv", 36);
    let worn = stacks(p, "worn", 4);
    let mut slots = match kind {
        "inventory" | "workbench" => {
            let width = if kind == "inventory" { 2 } else { 3 };
            let grid = stacks(p, "grid", width * width);
            let cells: Vec<_> = grid.iter().map(|s| s.map(|s| ItemStack::new(s.id as i16, s.count as i8, s.damage as i16))).collect();
            let result = craft(&cells, width).map(|s| Stack::new(s.id.into(), s.count.into(), s.damage.into()));
            let mut s = vec![result];
            s.extend(grid);
            if kind == "inventory" {
                s.extend(worn.iter().rev());
            }
            s
        }
        "chest" => stacks(p, "box", num(p, "rows", 3) * 9),
        "furnace" => stacks(p, "box", 3),
        _ => stacks(p, "box", 9),
    };
    slots.extend_from_slice(&inv[9..]);
    slots.extend_from_slice(&inv[..9]);
    let cursor = p.get("cursor").map(|c| {
        let n: Vec<i32> = c.split('_').map(|v| v.parse().unwrap()).collect();
        Stack::new(n[0], n[1], n[2])
    });
    let fields = |s: &str| s.split('~').map(decode).collect::<Vec<_>>();
    let default = Pack { name: "Default".into(), lines: ["The default look of Minecraft".into(), String::new()], icon: "#".into() };
    let packs = list(p, "packs", '!').into_iter().map(fields).map(|f| Pack { name: f[0].clone(), lines: [f[1].clone(), f[2].clone()], icon: format!("pack:{}", f[0]) });
    View {
        sign: None,
        options: o,
        in_world: flag(p, "world", true),
        remote: flag(p, "remote", false),
        logged_in: !flag(p, "nosession", false),
        applet: flag(p, "applet", false),
        unlicensed: num(p, "demo", 0) > 0,
        third_person: flag(p, "third", false),
        show_debug: flag(p, "f3", false),
        hide_gui: false,
        player: Player {
            health: num(p, "hp", 20),
            last_health: num(p, "php", 20),
            hurt_time: num(p, "hurt", 0),
            air: num(p, "air", 300),
            armor: num(p, "armor", 0),
            in_water: flag(p, "water", false),
            survival: !flag(p, "creative", false),
            score: num(p, "score", 0),
            sleep_timer: num(p, "sleep", 0),
            hotbar: std::array::from_fn(|i| inv[i]),
            selected: num(p, "sel", 0),
            wears_pumpkin: worn[3].is_some_and(|s| s.id == 86),
            brightness: num(p, "bright", 1.0),
            portal: num(p, "portal", 0.0),
            last_portal: num(p, "pportal", 0.0),
            pos: ["x", "y", "z"].map(|k| num(p, k, 0.0)),
            yaw: num(p, "yaw", 0.0),
        },
        window: Window { slots, cursor, burn: num(p, "burn", 0), burn_max: num(p, "burnmax", 0), cook: num(p, "cook", 0) },
        saves: None,
        worlds: list(p, "worlds", '!')
            .into_iter()
            .map(|w| {
                let f: Vec<&str> = w.split('~').collect();
                let name = if f[1] == "*" { String::new() } else { decode(f[1]) };
                // The last field is the name in the level data, when that differs from what the list shows.
                let level_name = f.get(5).map_or_else(|| name.clone(), |n| decode(n));
                World { folder: decode(f[0]), name, level_name, last_played: f[2].parse().unwrap(), size: f[3].parse().unwrap(), convert: f[4] == "1" }
            })
            .collect(),
        packs: std::iter::once(default).chain(packs).collect(),
        pack: num(p, "pack", 0),
        stats: list(p, "stats", '+').iter().map(|s| s.split_once('_').unwrap()).map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).collect(),
        saving: flag(p, "saving", false),
        connection: p.get("status").map(|s| decode(s)),
        debug: Debug {
            fps: text(p, "fps_text"),
            lines: ["dbg1", "dbg2", "dbg4", "dbg3"].map(|k| text(p, k)),
            max_memory: num(p, "mmax", 1 << 30),
            total_memory: num(p, "mtotal", 1 << 29),
            free_memory: num(p, "mfree", 1 << 28),
        },
        utc_offset: None,
        region: "en_US".into(),
        clipboard: text(p, "clip"),
    }
}

fn open(g: &mut Gui, p: &Params, kind: &str) {
    if kind == "title" {
        return g.open_title();
    }
    if kind == "hud" && flag(p, "chatopen", false) {
        return g.open(Chat::default());
    }
    if matches!(kind, "hud" | "toast" | "loading") {
        return;
    }
    g.open(Parent::default());
    let container = |k| Container::new(k, &p.get("title").map_or("Chest".into(), |t| decode(t)));
    match kind {
        "worlds" => g.push(SelectWorld::default()),
        "create" => g.push(CreateWorld::default()),
        "rename" => g.push(RenameWorld::new(&text(p, "folder"))),
        "confirm" => g.push(Confirm::new([text(p, "l1"), text(p, "l2")], [text(p, "b1"), text(p, "b2")], num(p, "n", 0))),
        "multiplayer" => g.push(Multiplayer::default()),
        "connecting" | "join" => g.push(Connecting::default()),
        "downloading" => g.push(DownloadingTerrain::default()),
        "disconnected" => {
            let arg = p.get("arg").map(|a| decode(a));
            g.push(Disconnected::new(&text(p, "k1"), &text(p, "k2"), arg.as_deref().as_slice()))
        }
        "options" => g.push(OptionsMenu::default()),
        "video" => g.push(VideoSettings::default()),
        "controls" => g.push(Controls::default()),
        "packs" => g.push(TexturePacks::default()),
        "pause" => g.push(Pause::default()),
        "chat" => g.push(Chat::default()),
        "sleep" => g.push(Sleep::default()),
        "death" => g.push(Death::default()),
        "sign" => g.push(EditSign::new(["s0", "s1", "s2", "s3"].map(|k| text(p, k)), flag(p, "wall", false), num(p, "signmeta", 0))),
        "achievements" => g.push(Achievements::default()),
        "stats" => g.push(Statistics::default()),
        "inventory" => g.push(container(Kind::Inventory)),
        "workbench" => g.push(container(Kind::Workbench)),
        "chest" => g.push(container(Kind::Chest(num(p, "rows", 3)))),
        "furnace" => g.push(container(Kind::Furnace)),
        "dispenser" => g.push(container(Kind::Dispenser)),
        "conflict" => g.push(Conflict::default()),
        "memory" => g.push(OutOfMemory::default()),
        "error" => g.push(ErrorText::new(&text(p, "l1"), &text(p, "l2"))),
        _ => panic!("unknown screen {kind}"),
    }
}

fn token(a: &Action, kind: &str, g: &Gui) -> Option<String> {
    Some(match a {
        Action::NetTick | Action::KeepAlive | Action::CancelConnect if kind == "join" => return None,
        Action::Opened(n) => format!("open:{n}"),
        Action::Closed => "close".into(),
        Action::Sound(s) => format!("sound:{s}"),
        Action::VolumeChanged => "volume".into(),
        Action::RebuildChunks => "rebuild".into(),
        Action::PlayWorld { folder, title, seed } => {
            format!("play:{}:{}:{seed}", encode(folder), encode(title))
        }
        Action::DeleteWorld { folder } => format!("delete:{}", encode(folder)),
        Action::RenameWorld { folder, title } => format!("rename:{}:{}", encode(folder), encode(title)),
        Action::SelectPack(i) => format!("pack:{}", encode(&g.view.packs[*i].name)),
        Action::OpenPackFolder => "openfolder".into(),
        Action::Connect { host, port } => format!("leave connect:{}:{port}", encode(host)),
        Action::NetTick if kind == "downloading" || g.view.connection.is_some() => "net.tick".into(),
        Action::KeepAlive => "packet:lz".into(),
        Action::CancelConnect if g.view.connection.is_some() => "net.close".into(),
        Action::Disconnect => "leaveserver".into(),
        Action::LeaveWorld => "leave".into(),
        Action::Respawn => "respawn".into(),
        Action::Chat(s) => match s.strip_prefix('\u{1}') {
            Some(raw) => raw.into(),
            None => format!("chat:{}", encode(s)),
        },
        Action::LeaveBed => "packet:ts".into(),
        Action::ClickSlot { slot, button, shift } => format!("slot:{slot}:{button}:{}", *shift as i32),
        Action::LeaveContainer => "closecontainer".into(),
        Action::CloseWindow => "closewindow".into(),
        Action::SignDone(_) => "signdone".into(),
        Action::SendSign(_) => "packet:ui".into(),
        Action::Quit => "quit".into(),
        Action::SignTyped(_) | Action::SaveOptions | Action::ReloadTextures | Action::RefreshPacks | Action::OpenedInventory => return None,
        Action::NetTick | Action::CancelConnect => return None,
    })
}

#[derive(Debug, Clone)]
enum Item {
    Quad { texture: String, blend: u8, flags: u8, v: Vec<f32> },
    Mark { v: Vec<f32> },
}

fn items(layer: &Layer) -> Vec<Item> {
    let mut out = Vec::new();
    let mut views = layer.entities.iter().peekable();
    let mark = |e: &EntityView| {
        let mut v: Vec<f32> = e.matrix.iter().flatten().copied().collect();
        // Full brightness at the origin, whole tick, seen from behind the camera's south.
        v.extend([e.body_yaw, e.yaw, e.pitch, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 180.0]);
        v.extend(e.lights.iter().flatten());
        // White, lit by both lights in the vertex colour, normals rescaled, depth, alpha test and culling on.
        v.extend([1.0; 12]);
        Item::Mark { v }
    };
    for (i, d) in layer.draws.iter().enumerate() {
        while views.peek().is_some_and(|e| e.at <= i) {
            out.push(mark(views.next().unwrap()));
        }
        let blend = match d.batch.blend {
            Blend::None => 0,
            Blend::Alpha => 1,
            Blend::Additive => 2,
            Blend::AddColor => 3,
            Blend::Multiply => 4,
            Blend::Invert => 5,
            Blend::Darken => 6,
        };
        let flags = d.batch.depth_test as u8 | (d.batch.depth_write as u8) << 1 | (d.alpha_test as u8) << 2 | (d.cull as u8) << 3;
        for q in d.batch.verts.chunks(6) {
            let v = [q[0], q[1], q[2], q[5]].iter().flat_map(|v| v.pos.into_iter().chain(v.uv).chain(v.color)).collect();
            out.push(Item::Quad { texture: d.batch.texture.clone(), blend, flags, v });
        }
    }
    out.extend(views.map(mark));
    out
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn i32(&mut self) -> i32 {
        i32::from_be_bytes(self.take(4).try_into().unwrap())
    }
    fn f32(&mut self) -> f32 {
        f32::from_bits(self.i32() as u32)
    }
    fn utf(&mut self) -> String {
        let n = u16::from_be_bytes(self.take(2).try_into().unwrap()) as usize;
        String::from_utf8_lossy(self.take(n)).into_owned()
    }
    fn item(&mut self) -> Item {
        if self.u8() == 1 {
            let mut v: Vec<f32> = (0..16).map(|_| self.f32()).collect();
            let n = self.u8();
            v.extend((0..n).map(|_| self.f32()));
            return Item::Mark { v };
        }
        let texture = self.utf();
        let (blend, flags) = (self.u8(), self.u8());
        Item::Quad { texture, blend, flags, v: (0..36).map(|_| self.f32()).collect() }
    }
}

/// Describes the first difference, or nothing.
fn difference(ours: &Item, beta: &Item) -> Option<String> {
    let near = |a: &[f32], b: &[f32], limit: &dyn Fn(usize) -> f32| a.len() == b.len() && a.iter().zip(b).enumerate().all(|(i, (x, y))| (x - y).abs() <= limit(i));
    match (ours, beta) {
        (Item::Mark { v: a }, Item::Mark { v: b }) => (!near(a, b, &|_| 2e-3)).then(|| "entity".into()),
        (Item::Quad { texture: ta, blend: ba, flags: fa, v: a }, Item::Quad { texture: tb, blend: bb, flags: fb, v: b }) => {
            let limit = |i: usize| match i % 9 {
                // Beta moves the matrix once per letter, so a long line far from the left gathers half a float step
                // each time. This allows about 25 whole steps, or 0.004 pixels at x = 1300.
                0..=2 => (b[i].abs() * 3e-6).max(2e-3),
                3 | 4 => 1e-5,
                _ => 1.02 / 255.0,
            };
            if ta != tb && !(ta == "#" && tb.starts_with('#')) {
                Some("texture".into())
            } else if ba != bb {
                Some("blend".into())
            } else if fa != fb {
                Some("flags".into())
            } else if !near(a, b, &limit) {
                let i = (0..36).find(|&i| (a[i] - b[i]).abs() > limit(i)).unwrap_or(0);
                Some(["position", "position", "position", "uv", "uv", "colour", "colour", "colour", "colour"][i % 9].into())
            } else {
                None
            }
        }
        _ => Some("kind".into()),
    }
}

fn options_text(o: &Options) -> String {
    let f = gui::lang::float_text;
    let b = |v: bool| v as i32;
    let mut s = format!(
        " opt:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
        f(o.music),
        f(o.sound),
        f(o.sensitivity),
        b(o.invert_mouse),
        o.render_distance,
        b(o.view_bobbing),
        b(o.anaglyph),
        b(o.advanced_opengl),
        o.framerate_limit,
        b(o.fancy_graphics),
        b(o.smooth_lighting),
        o.difficulty,
        o.gui_scale
    );
    o.keys.iter().for_each(|k| s += &format!(":{k}"));
    s
}

/// Both sides draw their random numbers from here.
const ORACLE_SEED: i64 = 42;

enum Output<'a> {
    Check(Reader<'a>),
    Png(&'a str),
}

struct Run<'a> {
    id: String,
    kind: String,
    out: Output<'a>,
    problems: Vec<String>,
    quads: usize,
    frames: usize,
}

impl Run<'_> {
    fn frame(&mut self, r: &mut Renderer, g: &Gui, layer: &Layer, size: [f32; 2]) {
        self.frames += 1;
        match &mut self.out {
            Output::Png(dir) => {
                r.begin_frame([0.45, 0.6, 0.85, 1.0]);
                r.begin_gui();
                let (p, v) = g.scaled().camera();
                r.set_camera(&p, &v);
                layer.render(r, false, |_, _| {});
                r.end_frame();
                r.save_png(format!("{dir}/{}-{}-{}.png", self.kind, self.id, self.frames)).unwrap();
            }
            Output::Check(beta) => {
                assert_eq!(beta.u8(), b'D', "case {}: oracle has no frame here", self.id);
                let ortho = [beta.f32(), beta.f32()];
                let n = beta.i32();
                let theirs: Vec<Item> = (0..n).map(|_| beta.item()).collect();
                let ours = items(layer);
                self.quads += theirs.len();
                if n > 0 && (0..2).any(|i| (ortho[i] - size[i]).abs() > 1e-3) {
                    self.problems.push(format!("frame {}: view {size:?}, Beta {ortho:?}", self.frames));
                }
                let mut shown = 0;
                for (i, (a, b)) in ours.iter().zip(&theirs).enumerate() {
                    if let Some(what) = difference(a, b) {
                        self.problems.push(if shown < 2 { format!("frame {} item {i} {what}\n   ours {a:?}\n   beta {b:?}", self.frames) } else { String::new() });
                        shown += 1;
                    }
                }
                if ours.len() != theirs.len() {
                    let i = ours.len().min(theirs.len());
                    self.problems.push(format!("frame {}: {} items, Beta {}; next ours {:?} beta {:?}", self.frames, ours.len(), theirs.len(), ours.get(i), theirs.get(i)));
                }
            }
        }
    }
}

/// The server side of a case about joining, and the client's real loader on the other end.
struct Join {
    server: Option<TcpStream>,
    loader: Option<RemoteLoader>,
}

/// Wall clock the loader gets to notice something on a loopback socket.
const SETTLE: Duration = Duration::from_millis(200);

impl Join {
    fn dial(&mut self, p: &Params, g: &mut Gui) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let records = Rc::new(RefCell::new(Records::in_memory()));
        let host = decode(p.get("host").map_or("localhost", |h| h));
        match p.get("net").map_or("ok", |n| n) {
            "ok" => {
                self.loader = Some(RemoteLoader::start("127.0.0.1", port, "Player", records));
                self.server = Some(listener.accept().unwrap().0);
            }
            "refused" => {
                drop(listener);
                self.loader = Some(RemoteLoader::start("127.0.0.1", port, "Player", records));
            }
            "unknown" => self.loader = Some(RemoteLoader::start(&host, port, "Player", records)),
            // No local address fails this way, so only the screen is under test, with the text the loader would give.
            "timeout" => g.open(Disconnected::because("connect.failed", "Connection timed out: connect")),
            other => panic!("cannot arrange {other}"),
        }
    }

    /// Lets the loader run for some game ticks and shows what it says, as the client does.
    fn follow(&mut self, g: &mut Gui, ticks: u32) {
        let mut end = Instant::now() + SETTLE + Duration::from_millis(50) * ticks;
        let give_up = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            let Some(loader) = &mut self.loader else { return };
            match loader.poll() {
                LoadStep::Working(progress) => match progress.joining {
                    // The dialling thread always gets to its end.
                    Some(Joining::Connecting) if Instant::now() < give_up => end = Instant::now() + SETTLE,
                    Some(Joining::LoggingIn(message)) => g.view.connection = Some(message),
                    Some(Joining::Downloading) if g.screen().is_some_and(|s| s.name() == "connecting") => g.open(DownloadingTerrain::default()),
                    _ => {}
                },
                LoadStep::Failed { title, reason } => {
                    self.loader = None;
                    g.open(Disconnected::because(&title, &reason));
                }
                LoadStep::Ready(_) => {
                    self.loader = None;
                    g.view.in_world = true;
                    g.close();
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn run(line: &str, r: &mut Renderer, res: &mut Option<Resources>, oracle: Output) -> (String, Vec<String>, usize) {
    let part: Vec<&str> = line.split('|').collect();
    let p: Params = part[2].split(',').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
    let kind = part[1];
    let mut run = Run { id: part[0].into(), kind: kind.into(), out: oracle, problems: Vec::new(), quads: 0, frames: 0 };
    let v = view(&p, kind);
    let mut res_now = res.take().unwrap();
    std::rc::Rc::make_mut(&mut res_now.font).set_anaglyph(v.options.anaglyph);
    res_now.splashes = vec![text(&p, "splash")];
    let (pw, ph) = (num(&p, "pw", 854), num(&p, "ph", 480));
    if matches!(run.out, Output::Png(_)) {
        r.resize(pw as u32, ph as u32);
    }
    let mut g = Gui::new(res_now, v, pw, ph, num(&p, "t", 0));
    // Never the clipboard of the computer this runs on.
    g.clipboard = None;
    open(&mut g, &p, kind);
    let mut log = Vec::new();
    g.take_actions();
    let alone = matches!(kind, "hud" | "toast" | "loading");
    let mut join = Join { server: None, loader: None };
    let mut repeat = false;
    let mut grabbed = false;
    let note_repeat = |g: &Gui, repeat: &mut bool, log: &mut Vec<String>| {
        if !alone && g.key_repeat() != *repeat {
            *repeat = !*repeat;
            log.push(format!("repeat:{}", *repeat as i32));
        }
    };
    for ev in part[3].split(';').filter(|e| !e.is_empty()) {
        note_repeat(&g, &mut repeat, &mut log);
        let a: Vec<&str> = ev.split(':').collect();
        g.reseed(ORACLE_SEED);
        let n = |i: usize| a[i].parse::<i32>().unwrap();
        if g.screen().is_none() && !alone && "DMRKXVG".contains(a[0]) {
            continue;
        }
        match a[0] {
            "D" => {
                if let Some(t) = a.get(4) {
                    g.set_time(t.parse().unwrap());
                }
                let partial: f32 = a[3].parse().unwrap();
                let s = g.scaled();
                let visible = [s.visible[0] as f32, s.visible[1] as f32];
                match kind {
                    "hud" => {
                        let l = g.hud_layer(partial);
                        run.frame(r, &g, &l, visible);
                    }
                    "toast" => {
                        let l = g.toast_layer().unwrap_or_default();
                        run.frame(r, &g, &l, [s.w as f32, s.h as f32]);
                    }
                    _ => {
                        let l = g.screen_layer(n(1), n(2), partial).unwrap();
                        run.frame(r, &g, &l, visible);
                    }
                }
            }
            "L" => {
                let s = g.scaled();
                let l = g.loading_layer(&decode(a[1]), &decode(a[2]), n(3));
                run.frame(r, &g, &l, [s.visible[0] as f32, s.visible[1] as f32]);
            }
            "M" => g.press(n(1), n(2), n(3)),
            "R" => g.release(n(1), n(2), n(3)),
            "B" => g.set_mouse_down(0, a[1] == "1"),
            "S" => g.set_shift(a[1] == "1"),
            "V" if a[4] == "1" => g.mouse_down(n(1), n(2), n(3)),
            "V" => g.mouse_up(n(1), n(2), n(3)),
            "W" => {
                if g.screen().is_some_and(|s| s.name() == "connecting") {
                    join.dial(&p, &mut g);
                    join.follow(&mut g, 0);
                }
            }
            "P" => {
                let bytes: Vec<u8> = (0..a[1].len() / 2).map(|i| u8::from_str_radix(&a[1][i * 2..i * 2 + 2], 16).unwrap()).collect();
                join.server.as_mut().unwrap().write_all(&bytes).unwrap();
            }
            "E" => join.server.as_mut().unwrap().shutdown(Shutdown::Write).unwrap(),
            "K" | "G" => g.key(char::from_u32(n(1) as u32).unwrap(), n(2)),
            "T" => {
                (0..n(1)).for_each(|_| g.tick());
                join.follow(&mut g, n(1) as u32);
            }
            "C" => {
                let t = decode(a.get(1).copied().unwrap_or(""));
                g.hud.add_chat(&g.res, &t);
            }
            "J" => g.hud.show_record(&decode(a[1])),
            "A" | "N" => {
                let t: i64 = a[2].parse().unwrap();
                g.set_time(t);
                if a[0] == "A" {
                    g.toast.show(n(1) as usize, t);
                } else {
                    g.toast.show_hint(n(1) as usize, t);
                }
            }
            "X" => g.close(),
            "Q" => g.view.sign = Some(std::array::from_fn(|i| decode(a[i + 1]))),
            _ => panic!("{ev}"),
        }
        loop {
            let actions = g.take_actions();
            if actions.is_empty() {
                break;
            }
            for act in actions {
                match act {
                    Action::Opened(_) => grabbed = false,
                    // The session passes the text on to the sign.
                    Action::SignTyped(lines) if g.view.sign.is_some() => {
                        g.view.sign = Some(lines);
                        continue;
                    }
                    // The death screen is open again already.
                    Action::Closed if g.view.in_world && g.view.player.health <= 0 => continue,
                    // Taking the mouse closes whatever is open, as `App::capture_mouse` does.
                    Action::Closed if g.screen().is_some() => {
                        if !std::mem::replace(&mut grabbed, true) {
                            g.close();
                        }
                        continue;
                    }
                    Action::CancelConnect => join.loader = None,
                    _ => {}
                }
                log.extend(token(&act, kind, &g));
            }
        }
    }
    note_repeat(&g, &mut repeat, &mut log);
    if let Output::Check(beta) = &mut run.out {
        assert_eq!(beta.u8(), b'E', "case {}: oracle has more frames", run.id);
        let theirs = beta.utf();
        let mut ours: String = log.iter().map(|t| format!("{t} ")).collect();
        if let (Some(s), false) = (g.screen(), alone) {
            ours += &format!("@{}", s.name());
        }
        ours += &options_text(&g.view.options);
        if ours != theirs {
            run.problems.push(format!("actions\n   ours {ours}\n   beta {theirs}"));
        }
    }
    *res = Some(g.res);
    (run.kind, run.problems, run.quads)
}

fn main() {
    // The oracle draws leaves in item form as with fancy graphics. The flag itself starts as fast.
    melon_core::block::set_fancy_leaves(true);
    let args: Vec<String> = std::env::args().collect();
    let [_, mode, cases, other] = &args[..] else { panic!("usage: gui_probe check|png <cases> <oracle.bin|dir>") };
    let mut r = Renderer::new_offscreen(854, 480);
    let mut res = Some(Resources::load(&r).expect("no Beta 1.7.3 jar"));
    let cases = std::fs::read_to_string(cases).unwrap();
    let data = if mode == "check" { std::fs::read(other).unwrap() } else { Vec::new() };
    let mut beta = Reader(&data);
    let mut totals: BTreeMap<String, [usize; 4]> = BTreeMap::new();
    let mut shown = 0;
    for line in cases.lines().filter(|l| !l.is_empty()) {
        let oracle = if mode == "check" {
            let n = beta.i32() as usize;
            Output::Check(Reader(beta.take(n)))
        } else {
            Output::Png(other)
        };
        let (kind, problems, quads) = run(line, &mut r, &mut res, oracle);
        let t = totals.entry(kind).or_default();
        t[0] += 1;
        t[1] += quads;
        t[2] += !problems.is_empty() as usize;
        t[3] += problems.len();
        if !problems.is_empty() && shown < 8 {
            shown += 1;
            println!("MISMATCH {line}");
            problems.iter().filter(|p| !p.is_empty()).take(4).for_each(|p| println!("  {p}"));
        }
    }
    if mode == "check" {
        for (k, [cases, quads, bad, diffs]) in &totals {
            println!("{k:<14}{cases:>6} cases {quads:>9} quads {bad:>5} failed {diffs:>7} differences");
        }
        let bad: usize = totals.values().map(|t| t[2]).sum();
        let all: usize = totals.values().map(|t| t[0]).sum();
        println!("{bad} of {all} cases failed");
        std::process::exit((bad > 0) as i32);
    }
}
