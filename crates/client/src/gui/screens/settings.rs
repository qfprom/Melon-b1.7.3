//! Options, video settings, controls and texture packs.

use super::super::canvas::{Canvas, WHITE};
use super::super::options::{Opt, BINDINGS};
use super::super::widgets::{Button, Rows, ScrollList};
use super::super::{Action, Buttons, Cx, Nav, Screen};

/// Two columns of option widgets from a sixth of the height down.
fn option_grid(cx: &Cx, options: &[Opt]) -> Vec<Button> {
    let at = |i: usize| (cx.w / 2 - 155 + i as i32 % 2 * 160, cx.h / 6 + 24 * (i as i32 / 2));
    options.iter().enumerate().map(|(i, &o)| Button::option(cx, o, at(i).0, at(i).1)).collect()
}

/// Steps the option behind a pressed button and updates its label.
fn cycle(cx: &mut Cx, buttons: &mut Buttons, id: i32, options: &[Opt]) {
    let Some(&opt) = options.iter().find(|o| **o as i32 == id && !o.is_slider()) else { return };
    cx.cycle(opt);
    let label = cx.view.options.label(&cx.res.lang, opt);
    buttons.list.iter_mut().filter(|b| b.id == id).for_each(|b| b.label = label.clone());
}

const DONE: i32 = 200;

fn done(cx: &Cx) -> Button {
    Button::new(DONE, cx.w / 2 - 100, cx.h / 6 + 168, &cx.text("gui.done"))
}

#[derive(Default)]
pub struct OptionsMenu {
    buttons: Buttons,
}

const GENERAL: [Opt; 5] = [Opt::Music, Opt::Sound, Opt::InvertMouse, Opt::Sensitivity, Opt::Difficulty];

impl Screen for OptionsMenu {
    fn name(&self) -> &'static str {
        "options"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        let (x, y) = (cx.w / 2 - 100, cx.h / 6);
        let mut list = option_grid(cx, &GENERAL);
        #[cfg(feature = "extras")]
        list.push(crate::extras::fov_slider(cx.w / 2 + 5, y + 48));
        list.push(Button::new(101, x, y + 108, &cx.text("options.video")));
        list.push(Button::new(100, x, y + 132, &cx.text("options.controls")));
        list.push(done(cx));
        self.buttons.set(list);
    }
    fn click(&mut self, cx: &mut Cx, id: i32) {
        if id < 100 {
            return cycle(cx, &mut self.buttons, id, &GENERAL);
        }
        cx.act(Action::SaveOptions);
        match id {
            101 => cx.open(VideoSettings::default()),
            100 => cx.open(Controls::default()),
            _ => cx.nav(Nav::Back),
        }
    }
    #[cfg(feature = "extras")]
    fn on_close(&mut self, _cx: &mut Cx) {
        crate::extras::save();
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        cx.res.font.draw_centered(c, &cx.text("options.title"), cx.w / 2, 20, 0xffffff);
        self.buttons.draw(cx, c, mx, my);
    }
}

#[derive(Default)]
pub struct VideoSettings {
    buttons: Buttons,
}

const VIDEO: [Opt; 8] = [
    Opt::Graphics,
    Opt::RenderDistance,
    Opt::SmoothLighting,
    Opt::FramerateLimit,
    Opt::Anaglyph,
    Opt::ViewBobbing,
    Opt::GuiScale,
    Opt::AdvancedOpenGl,
];

impl Screen for VideoSettings {
    fn name(&self) -> &'static str {
        "video"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        let mut list = option_grid(cx, &VIDEO);
        list.push(done(cx));
        self.buttons.set(list);
    }
    fn click(&mut self, cx: &mut Cx, id: i32) {
        if id == DONE {
            cx.act(Action::SaveOptions);
            return cx.nav(Nav::Back);
        }
        cycle(cx, &mut self.buttons, id, &VIDEO);
        // The GUI scale takes effect at once.
        cx.rescale();
        self.init(cx);
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        cx.res.font.draw_centered(c, &cx.text("options.videoTitle"), cx.w / 2, 20, 0xffffff);
        self.buttons.draw(cx, c, mx, my);
    }
}

#[derive(Default)]
pub struct Controls {
    buttons: Buttons,
    /// Binding waiting for a key.
    waiting: Option<usize>,
}

fn binding_pos(cx: &Cx, i: usize) -> (i32, i32) {
    (cx.w / 2 - 155 + i as i32 % 2 * 160, cx.h / 6 + 24 * (i as i32 / 2))
}

impl Screen for Controls {
    fn name(&self) -> &'static str {
        "controls"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        let mut list: Vec<Button> = (0..BINDINGS.len())
            .map(|i| Button::sized(i as i32, binding_pos(cx, i).0, binding_pos(cx, i).1, 70, cx.view.options.key_label(i)))
            .collect();
        list.push(done(cx));
        self.buttons.set(list);
    }
    fn click(&mut self, cx: &mut Cx, id: i32) {
        for i in 0..BINDINGS.len() {
            self.buttons.list[i].label = cx.view.options.key_label(i).into();
        }
        if id == DONE {
            return cx.nav(Nav::Back);
        }
        self.waiting = Some(id as usize);
        let b = &mut self.buttons.list[id as usize];
        b.label = format!("> {} <", b.label);
    }
    fn key(&mut self, cx: &mut Cx, _ch: char, code: i32) {
        if let Some(i) = self.waiting.take() {
            cx.view.options.keys[i] = code;
            cx.act(Action::SaveOptions);
            self.buttons.list[i].label = cx.view.options.key_label(i).into();
        } else if code == 1 {
            cx.nav(Nav::Close);
        }
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        cx.res.font.draw_centered(c, &cx.text("controls.title"), cx.w / 2, 20, 0xffffff);
        for (i, (key, _)) in BINDINGS.iter().enumerate() {
            let (x, y) = binding_pos(cx, i);
            cx.res.font.draw_shadow(c, &cx.text(key), x + 76, y + 7, 0xffff_ffff);
        }
        self.buttons.draw(cx, c, mx, my);
    }
}

struct PackRows;

impl Rows for PackRows {
    fn count(&self, cx: &Cx) -> i32 {
        cx.view.packs.len() as i32
    }
    fn select(&mut self, cx: &mut Cx, index: i32, _double: bool) {
        cx.view.pack = index as usize;
        cx.act(Action::SelectPack(index as usize));
        cx.act(Action::ReloadTextures);
    }
    fn selected(&self, cx: &Cx, index: i32) -> bool {
        cx.view.pack == index as usize
    }
    fn row(&mut self, cx: &mut Cx, c: &mut Canvas, index: i32, x: i32, y: i32) {
        let pack = &cx.view.packs[index as usize];
        c.color = WHITE;
        let p = |dx: i32, dy: i32| ([(x + dx * 32) as f32, (y + dy * 32) as f32, 0.0], [dx as f32, dy as f32]);
        c.quad(&pack.icon, [p(0, 1), p(1, 1), p(1, 0), p(0, 0)], WHITE);
        let font = &cx.res.font;
        font.draw_shadow(c, &pack.name, x + 34, y + 1, 0xffffff);
        font.draw_shadow(c, &pack.lines[0], x + 34, y + 12, 0x808080);
        font.draw_shadow(c, &pack.lines[1], x + 34, y + 22, 0x808080);
    }
}

#[derive(Default)]
pub struct TexturePacks {
    buttons: Buttons,
    list: Option<ScrollList>,
    /// Ticks until the folder is read again.
    refresh: i32,
}

impl Screen for TexturePacks {
    fn name(&self) -> &'static str {
        "packs"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        let y = cx.h - 48;
        self.buttons.set([
            Button::sized(5, cx.w / 2 - 154, y, 150, &cx.text("texturePack.openFolder")),
            Button::sized(6, cx.w / 2 + 4, y, 150, &cx.text("gui.done")),
        ]);
        cx.act(Action::RefreshPacks);
        self.list = Some(ScrollList::new(cx.w, cx.h, cx.h - 51, 36, 0));
    }
    fn click(&mut self, cx: &mut Cx, id: i32) {
        if id == 5 {
            cx.act(Action::OpenPackFolder);
        } else {
            cx.act(Action::ReloadTextures);
            cx.nav(Nav::Back);
        }
    }
    fn tick(&mut self, _cx: &mut Cx) {
        self.refresh -= 1;
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        if let Some(list) = &mut self.list {
            list.draw(cx, c, &mut PackRows, mx, my);
        }
        if self.refresh <= 0 {
            cx.act(Action::RefreshPacks);
            self.refresh += 20;
        }
        let font = &cx.res.font;
        font.draw_centered(c, &cx.text("texturePack.title"), cx.w / 2, 16, 0xffffff);
        font.draw_centered(c, &cx.text("texturePack.folderInfo"), cx.w / 2 - 77, cx.h - 26, 0x808080);
        self.buttons.draw(cx, c, mx, my);
    }
}
