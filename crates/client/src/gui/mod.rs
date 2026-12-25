//! The Beta 1.7.3 interface: title and world screens, options, containers, HUD and toasts.
//!
//! The host fills [`Gui::view`], feeds input, calls [`Gui::draw`] each frame and carries out the
//! [`Action`]s it gets back. Nothing here touches the game itself.

pub mod canvas;
pub mod clipboard;
pub mod data;
pub mod dates;
pub mod font;
pub mod graph;
pub mod hud;
pub mod icon;
pub mod lang;
pub mod model;
pub mod options;
pub mod screens;
mod tables;
pub mod toast;
pub mod widgets;

pub use canvas::{Canvas, EntityView, Layer};
pub use lang::Lang;
pub use model::{Action, Debug, Pack, Player, Stack, View, Window, World};
pub use options::{Opt, Options};

use crate::render::mat::{ortho, Mat, Mat4};
use crate::render::Renderer;
use font::Font;
use hud::Hud;
use melon_core::java_random::JavaRandom;
use std::cell::{Ref, RefCell};
use std::rc::Rc;
use toast::Toast;
use widgets::Button;

/// Size of the interface in its own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scaled {
    pub factor: i32,
    /// Layout size, rounded up.
    pub w: i32,
    pub h: i32,
    /// Visible size.
    pub visible: [f64; 2],
}

impl Scaled {
    /// `setting` is the GUI scale option: 0 picks the largest that keeps 320x240 visible.
    pub fn new(setting: i32, width: i32, height: i32) -> Self {
        let limit = if setting == 0 { 1000 } else { setting };
        let mut factor = 1;
        while factor < limit && width / (factor + 1) >= 320 && height / (factor + 1) >= 240 {
            factor += 1;
        }
        let visible = [width as f64 / factor as f64, height as f64 / factor as f64];
        Self { factor, w: visible[0].ceil() as i32, h: visible[1].ceil() as i32, visible }
    }

    /// Projection and view for GUI layers.
    pub fn camera(&self) -> (Mat4, Mat4) {
        gui_camera(self.visible[0] as f32, self.visible[1] as f32)
    }
}

/// Projection and view for a layer of this size.
pub fn gui_camera(w: f32, h: f32) -> (Mat4, Mat4) {
    (ortho(0.0, w, h, 0.0, 1000.0, 3000.0), Mat::identity().translate(0.0, 0.0, -2000.0).0)
}

/// Text, font and translations read from the user's jar.
pub struct Resources {
    /// Shared with the entity drawing, for name tags, signs and maps.
    pub font: Rc<Font>,
    pub lang: Lang,
    pub splashes: Vec<String>,
}

impl Resources {
    /// `None` when the jar has no font image.
    pub fn load(renderer: &Renderer) -> Option<Self> {
        let text = |path: &str| String::from_utf8_lossy(&renderer.resource(path).unwrap_or_default()).into_owned();
        let files = ["lang/en_US.lang", "lang/stats_US.lang"].map(|p| renderer.resource(p).unwrap_or_default());
        Some(Self {
            font: Rc::new(Font::new(&renderer.image("font/default.png")?, lang::allowed_chars(&text("font.txt")))),
            lang: Lang::parse(files.iter().map(Vec::as_slice)),
            splashes: lang::splashes(&text("title/splashes.txt")),
        })
    }
}

/// Screen changes a screen can ask for.
pub enum Nav {
    /// Open on top of this screen.
    Open(Box<dyn Screen>),
    /// Return to the screen below.
    Back,
    /// Return to the screen below with the answer of a yes/no question.
    Answer(bool, i32),
    /// Title screen, dropping everything else.
    Title,
    /// No screen.
    Close,
    /// No screen, and take the mouse even when the player is dead and the death screen comes instead.
    Resume,
}

enum Step {
    Act(Action),
    Nav(Nav),
}

/// What a screen can see and do while it handles an event.
pub struct Cx<'a> {
    pub res: &'a Resources,
    pub view: &'a mut View,
    pub w: i32,
    pub h: i32,
    pub window: (i32, i32),
    /// Wall clock in milliseconds since 1970, UTC.
    pub now: i64,
    pub mouse_down: bool,
    pub shift: bool,
    pub random: &'a mut JavaRandom,
    steps: Vec<Step>,
}

impl Cx<'_> {
    pub fn text(&self, key: &str) -> String {
        self.res.lang.get(key).into()
    }
    pub fn act(&mut self, a: Action) {
        self.steps.push(Step::Act(a));
    }
    pub fn nav(&mut self, n: Nav) {
        self.steps.push(Step::Nav(n));
    }
    pub fn open(&mut self, s: impl Screen + 'static) {
        self.nav(Nav::Open(Box::new(s)));
    }
    pub fn click_sound(&mut self) {
        self.act(Action::Sound("random.click"));
    }

    /// Dark gradient over the world, or dirt when there is none.
    pub fn background(&self, c: &mut Canvas) {
        if self.view.in_world {
            c.gradient(0, 0, self.w, self.h, 0xc010_1010, 0xd010_1010);
        } else {
            c.dirt(self.w, self.h, 0);
        }
    }

    pub fn set_slider(&mut self, o: Opt, value: f32) {
        self.view.options.set_slider(o, value);
        if matches!(o, Opt::Music | Opt::Sound) {
            self.act(Action::VolumeChanged);
        }
    }

    pub fn cycle(&mut self, o: Opt) {
        self.view.options.cycle(o);
        match o {
            Opt::Graphics | Opt::SmoothLighting | Opt::AdvancedOpenGl => self.act(Action::RebuildChunks),
            Opt::Anaglyph => self.act(Action::ReloadTextures),
            _ => {}
        }
        self.act(Action::SaveOptions);
    }

    /// Lays the screen out again after the GUI scale may have changed.
    fn rescale(&mut self) {
        let s = Scaled::new(self.view.options.gui_scale, self.window.0, self.window.1);
        (self.w, self.h) = (s.w, s.h);
    }
}

/// The buttons every screen has.
#[derive(Default)]
pub struct Buttons {
    pub list: Vec<Button>,
    held: Option<usize>,
}

impl Buttons {
    pub fn set(&mut self, list: impl IntoIterator<Item = Button>) {
        self.list = list.into_iter().collect();
    }
    pub fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32) {
        for b in &mut self.list {
            b.draw(cx, c, mx, my);
        }
    }
}

/// One full-screen interface. Coordinates are GUI pixels.
pub trait Screen {
    fn name(&self) -> &'static str;
    fn buttons(&mut self) -> &mut Buttons;
    /// Lays out widgets. Runs when the screen opens, returns to the front, or the window changes size.
    fn init(&mut self, _cx: &mut Cx) {}
    /// Draws everything, buttons included.
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, partial: f32);
    /// A button was pressed.
    fn click(&mut self, _cx: &mut Cx, _id: i32) {}
    fn mouse_down(&mut self, cx: &mut Cx, mx: i32, my: i32, button: i32) {
        self.press_buttons(cx, mx, my, button);
    }
    fn mouse_up(&mut self, _mx: i32, _my: i32, button: i32) {
        if button == 0 {
            let b = self.buttons();
            if let Some(held) = b.held.take().and_then(|i| b.list.get_mut(i)) {
                held.release();
            }
        }
    }
    /// `code` is an LWJGL key code. Escape closes by default.
    fn key(&mut self, cx: &mut Cx, _ch: char, code: i32) {
        if code == 1 {
            cx.nav(Nav::Resume);
        }
    }
    fn tick(&mut self, _cx: &mut Cx) {}
    fn on_close(&mut self, _cx: &mut Cx) {}
    /// Answer from a [`screens::Confirm`] opened by this screen.
    fn answered(&mut self, _cx: &mut Cx, _yes: bool, _index: i32) {}
    /// Whether singleplayer time stops.
    fn pauses_game(&self) -> bool {
        true
    }
    /// Whether a held key keeps typing.
    fn key_repeat(&self) -> bool {
        false
    }
    /// Whether the HUD shows the full chat history.
    fn shows_chat(&self) -> bool {
        false
    }

    /// Presses every button under the mouse. A click may rebuild the list; the walk then goes on in the new one.
    fn press_buttons(&mut self, cx: &mut Cx, mx: i32, my: i32, button: i32) {
        if button != 0 {
            return;
        }
        let mut i = 0;
        while let Some(b) = self.buttons().list.get_mut(i) {
            if b.hit(cx, mx, my) {
                let id = b.id;
                self.buttons().held = Some(i);
                cx.click_sound();
                self.click(cx, id);
            }
            i += 1;
        }
    }
}

/// The layers of one frame, back to front. Depth starts fresh for each.
#[derive(Default)]
pub struct Frame {
    pub hud: Option<Layer>,
    pub screen: Option<Layer>,
    pub toast: Option<Layer>,
}

/// Shared, so that a screen can finish reading its input after it was closed.
type Shared = Rc<RefCell<Box<dyn Screen>>>;

pub struct Gui {
    pub res: Resources,
    pub view: View,
    pub hud: Hud,
    pub toast: Toast,
    /// Where pasted text comes from. `None` pastes what the view holds.
    pub clipboard: Option<fn() -> Option<String>>,
    window: (i32, i32),
    scaled: Scaled,
    /// Bottom to top; the last one is showing.
    screens: Vec<Shared>,
    /// The screens as they were when the reading of input began, see [`Gui::read_input`].
    readers: Option<Vec<Shared>>,
    now: i64,
    mouse: (i32, i32),
    mouse_down: bool,
    shift: bool,
    random: JavaRandom,
    actions: Vec<Action>,
}

impl Gui {
    pub fn new(res: Resources, view: View, width: i32, height: i32, now: i64) -> Self {
        Self {
            scaled: Scaled::new(view.options.gui_scale, width, height),
            res,
            view,
            hud: Hud::default(),
            toast: Toast::default(),
            clipboard: Some(clipboard::read),
            window: (width, height),
            screens: Vec::new(),
            readers: None,
            now,
            mouse: (0, 0),
            mouse_down: false,
            shift: false,
            random: JavaRandom::new(now ^ 0x5DEE_CE66),
            actions: Vec::new(),
        }
    }

    pub fn scaled(&self) -> Scaled {
        self.scaled
    }
    pub fn screen(&self) -> Option<Ref<'_, Box<dyn Screen>>> {
        self.screens.last().map(|s| s.borrow())
    }
    pub fn pauses_game(&self) -> bool {
        self.screen().is_some_and(|s| s.pauses_game())
    }
    /// Whether the host should pass on repeats of a held key.
    pub fn key_repeat(&self) -> bool {
        self.screen().is_some_and(|s| s.key_repeat())
    }
    /// Restarts the random numbers behind world seeds and splashes.
    pub fn reseed(&mut self, seed: i64) {
        self.random = JavaRandom::new(seed);
    }
    /// Actions since the last call.
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    // Navigation.
    /// Shows one screen in place of all others.
    pub fn open(&mut self, screen: impl Screen + 'static) {
        self.leave();
        self.replace(Box::new(screen));
    }
    /// Shows a screen on top of the current one, which returns when it is done.
    pub fn push(&mut self, screen: impl Screen + 'static) {
        self.navigate(Nav::Open(Box::new(screen)));
    }
    pub fn open_title(&mut self) {
        self.navigate(Nav::Title);
    }
    /// Closes the screen. Without a world the title opens instead, with a dead player the death screen.
    pub fn close(&mut self) {
        self.navigate(Nav::Close);
    }

    /// In Beta one screen reads all the input of a tick, even after some of it has closed the screen or opened another
    /// over it. Between these two calls input goes to the screen that is open now.
    pub fn read_input(&mut self, begins: bool) {
        self.readers = begins.then(|| self.screens.clone());
    }

    fn with_top(&mut self, screens: &[Shared], f: impl FnOnce(&mut dyn Screen, &mut Cx)) -> Vec<Step> {
        let Some(top) = screens.last() else { return Vec::new() };
        let mut cx = Cx {
            res: &self.res,
            view: &mut self.view,
            w: self.scaled.w,
            h: self.scaled.h,
            window: self.window,
            now: self.now,
            mouse_down: self.mouse_down,
            shift: self.shift,
            random: &mut self.random,
            steps: Vec::new(),
        };
        f(top.borrow_mut().as_mut(), &mut cx);
        cx.steps
    }

    fn dispatch(&mut self, f: impl FnOnce(&mut dyn Screen, &mut Cx)) {
        self.dispatch_to(self.screens.clone(), f);
    }

    fn dispatch_input(&mut self, f: impl FnOnce(&mut dyn Screen, &mut Cx)) {
        self.dispatch_to(self.readers.as_ref().unwrap_or(&self.screens).clone(), f);
    }

    fn dispatch_to(&mut self, screens: Vec<Shared>, f: impl FnOnce(&mut dyn Screen, &mut Cx)) {
        let steps = self.with_top(&screens, f);
        self.run(steps, &screens);
        self.scaled = Scaled::new(self.view.options.gui_scale, self.window.0, self.window.1);
    }

    /// `from` ends with the screen that asks for the steps. The way leads on from there, whatever is showing by now.
    fn run(&mut self, steps: Vec<Step>, from: &[Shared]) {
        for step in steps {
            match step {
                Step::Act(a) => {
                    match a {
                        Action::LeaveWorld => self.view.in_world = false,
                        Action::PlayWorld { .. } => self.view.in_world = true,
                        _ => {}
                    }
                    self.actions.push(a);
                }
                Step::Nav(n) => {
                    self.leave();
                    self.screens = from.to_vec();
                    self.go(n);
                }
            }
        }
    }

    fn leave(&mut self) {
        self.dispatch(|s, cx| s.on_close(cx));
    }

    fn replace(&mut self, screen: Box<dyn Screen>) {
        self.screens.clear();
        self.enter(Rc::new(RefCell::new(screen)));
    }

    fn enter(&mut self, screen: Shared) {
        let name = screen.borrow().name();
        if name == "title" {
            self.hud.clear_chat();
        }
        self.screens.push(screen);
        self.actions.push(Action::Opened(name));
        self.dispatch(|s, cx| s.init(cx));
    }

    fn navigate(&mut self, nav: Nav) {
        self.scaled = Scaled::new(self.view.options.gui_scale, self.window.0, self.window.1);
        self.leave();
        self.go(nav);
    }

    /// The screen that was showing has been told that it closes.
    fn go(&mut self, nav: Nav) {
        self.scaled = Scaled::new(self.view.options.gui_scale, self.window.0, self.window.1);
        match nav {
            Nav::Open(s) => self.enter(Rc::new(RefCell::new(s))),
            Nav::Back | Nav::Answer(..) if self.screens.len() < 2 => self.go(Nav::Close),
            Nav::Back => {
                self.screens.pop();
                let below = self.screens.pop().unwrap();
                self.enter(below);
            }
            Nav::Answer(yes, index) => {
                self.screens.pop();
                self.dispatch(|s, cx| s.answered(cx, yes, index));
                let below = self.screens.pop().unwrap();
                self.enter(below);
            }
            Nav::Title => {
                let n = self.res.splashes.len().max(1);
                let splash = self.res.splashes.get(self.random.next_i32_bound(n as i32) as usize).cloned();
                self.replace(Box::new(screens::Title::new(&splash.unwrap_or_else(|| "missingno".into()))));
            }
            Nav::Resume => {
                self.go(Nav::Close);
                if self.view.in_world && self.view.player.health <= 0 {
                    self.actions.push(Action::Closed);
                }
            }
            Nav::Close if !self.view.in_world => self.go(Nav::Title),
            Nav::Close if self.view.player.health <= 0 => self.replace(Box::new(screens::Death::default())),
            Nav::Close => {
                self.screens.clear();
                self.actions.push(Action::Closed);
            }
        }
    }

    // Input. Mouse positions are window pixels from the top left.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.window = (width, height);
        self.scaled = Scaled::new(self.view.options.gui_scale, width, height);
        self.dispatch(|s, cx| s.init(cx));
    }

    /// Window pixels to GUI pixels, rounded the way Beta does with its bottom-up mouse.
    pub fn to_gui(&self, x: i32, y: i32) -> (i32, i32) {
        let (w, h) = (self.window.0.max(1), self.window.1.max(1));
        (x * self.scaled.w / w, self.scaled.h - (h - 1 - y) * self.scaled.h / h - 1)
    }

    pub fn mouse_move(&mut self, x: i32, y: i32) {
        self.mouse = self.to_gui(x, y);
    }
    pub fn mouse_down(&mut self, x: i32, y: i32, button: i32) {
        let (mx, my) = self.to_gui(x, y);
        self.set_mouse_down(button, true);
        self.press(mx, my, button);
    }
    pub fn mouse_up(&mut self, x: i32, y: i32, button: i32) {
        let (mx, my) = self.to_gui(x, y);
        self.set_mouse_down(button, false);
        self.release(mx, my, button);
    }
    /// Tracks the left button without sending a click.
    pub fn set_mouse_down(&mut self, button: i32, down: bool) {
        if button == 0 {
            self.mouse_down = down;
        }
    }
    /// Click in GUI pixels.
    pub fn press(&mut self, mx: i32, my: i32, button: i32) {
        self.dispatch_input(|s, cx| s.mouse_down(cx, mx, my, button));
    }
    pub fn release(&mut self, mx: i32, my: i32, button: i32) {
        self.dispatch_input(|s, _| s.mouse_up(mx, my, button));
    }
    /// Key press or repeat: the character it types (0 for none) and its LWJGL code.
    pub fn key(&mut self, ch: char, code: i32) {
        if let (widgets::PASTE, Some(read)) = (ch, self.clipboard) {
            self.view.clipboard = read().unwrap_or_default();
        }
        self.dispatch_input(|s, cx| s.key(cx, ch, code));
    }
    pub fn set_shift(&mut self, down: bool) {
        self.shift = down;
    }

    /// One game tick (1/20 s), also while the game is paused.
    pub fn tick(&mut self) {
        self.hud.tick();
        self.tick_screen();
    }

    /// The part of a tick that only the open screen gets.
    pub fn tick_screen(&mut self) {
        self.dispatch(|s, cx| s.tick(cx));
    }

    // Output.
    pub fn set_time(&mut self, now: i64) {
        self.now = now;
    }

    pub fn hud_layer(&mut self, partial: f32) -> Layer {
        let chat = self.screen().is_some_and(|s| s.shows_chat());
        self.hud.draw(&self.res, &self.view, self.scaled, chat, partial)
    }

    pub fn screen_layer(&mut self, mx: i32, my: i32, partial: f32) -> Option<Layer> {
        self.screen()?;
        let mut c = Canvas::new();
        self.dispatch(|s, cx| s.draw(cx, &mut c, mx, my, partial));
        Some(c.layer)
    }

    pub fn toast_layer(&mut self) -> Option<Layer> {
        self.toast.draw(&self.res, &self.view, self.scaled.w, self.now)
    }

    /// Builds all layers. `now` is the wall clock in milliseconds.
    pub fn frame(&mut self, now: i64, partial: f32) -> Frame {
        self.now = now;
        let hud = (self.view.in_world && (!self.view.hide_gui || self.screen().is_some())).then(|| self.hud_layer(partial));
        let screen = self.screen_layer(self.mouse.0, self.mouse.1, partial);
        Frame { hud, screen, toast: self.toast_layer() }
    }

    /// Draws the interface over the current frame. `entity` draws the player model in the inventory.
    pub fn draw(&mut self, r: &mut Renderer, now: i64, partial: f32, mut entity: impl FnMut(&mut Renderer, &EntityView)) {
        let scaled = self.scaled;
        let f = self.frame(now, partial);
        r.begin_gui();
        let whole = gui_camera(scaled.w as f32, scaled.h as f32);
        for (layer, (projection, view)) in [(f.hud, scaled.camera()), (f.screen, scaled.camera()), (f.toast, whole)] {
            if let Some(layer) = layer {
                r.clear_depth();
                r.set_camera(&projection, &view);
                layer.render(r, false, &mut entity);
            }
        }
    }

    /// Full-window progress screen shown while a world loads or saves. `progress` is 0..100, negative for no bar.
    pub fn loading_layer(&self, title: &str, text: &str, progress: i32) -> Layer {
        screens::loading(&self.res.font, self.scaled, title, text, progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::jar::Image;
    use screens::{EditSign, Pause};

    const ENTER: i32 = 28;

    fn gui() -> Gui {
        let image = Image { width: 128, height: 128, rgba: vec![255; 128 * 128 * 4] };
        let res = Resources { font: Rc::new(Font::new(&image, (' '..='~').collect())), lang: Lang::default(), splashes: Vec::new() };
        let player = Player { health: 20, ..Player::default() };
        let mut gui = Gui::new(res, View { in_world: true, player, ..View::default() }, 640, 480, 0);
        gui.clipboard = None;
        gui
    }

    /// Clicks where a button of the open screen is, this many times.
    fn press(gui: &mut Gui, id: i32, times: i32) {
        let place = gui.screens.last().unwrap().borrow_mut().buttons().list.iter().find(|b| b.id == id).map(|b| (b.x + 1, b.y + 1));
        let (x, y) = place.expect("the button");
        (0..times).for_each(|_| gui.press(x, y, 0));
    }

    fn typed(gui: &mut Gui) -> Vec<String> {
        gui.take_actions().into_iter().filter_map(|a| if let Action::SignTyped(l) = a { Some(l.concat()) } else { None }).collect()
    }

    #[test]
    fn a_closed_screen_reads_the_rest_of_the_input() {
        let mut gui = gui();
        gui.open(EditSign::new(Default::default(), false, 0));
        gui.read_input(true);
        press(&mut gui, 0, 1);
        assert!(gui.screen().is_none());
        gui.key('a', 30);
        gui.key('\0', ENTER);
        gui.key('b', 48);
        gui.read_input(false);
        assert_eq!(typed(&mut gui), ["a", "a", "ab"]);
        gui.key('c', 46);
        assert!(typed(&mut gui).is_empty() && gui.screen().is_none());
    }

    #[test]
    fn a_second_click_in_the_same_tick_does_not_reach_the_next_screen() {
        const OPTIONS: i32 = 0;
        const DONE: i32 = 200;
        let names = |gui: &Gui| gui.screens.iter().map(|s| s.borrow().name()).collect::<Vec<_>>();
        let mut gui = gui();
        gui.open(Pause::default());
        gui.read_input(true);
        press(&mut gui, OPTIONS, 2);
        gui.read_input(false);
        assert_eq!(names(&gui), ["pause", "options"]);
        gui.read_input(true);
        press(&mut gui, DONE, 3);
        gui.read_input(false);
        assert_eq!(names(&gui), ["pause"]);
    }
}
