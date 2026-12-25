//! Singleplayer: pick, create, rename and delete worlds.

use super::super::canvas::Canvas;
use super::super::lang::{float_text, java_trim, short_date};
use super::super::widgets::{Button, Rows, ScrollList, TextField};
use super::super::{Action, Buttons, Cx, Nav, Screen, View};
use super::Confirm;
use melon_core::save::{folder_for_name, free_folder};

struct WorldRows {
    selected: i32,
    play: Option<i32>,
}

fn title_of(cx: &Cx, index: i32) -> String {
    match &cx.view.worlds[index as usize].name {
        n if n.is_empty() => format!("{} {}", cx.text("selectWorld.world"), index + 1),
        n => n.clone(),
    }
}

impl Rows for WorldRows {
    fn count(&self, cx: &Cx) -> i32 {
        cx.view.worlds.len() as i32
    }
    fn select(&mut self, _cx: &mut Cx, index: i32, double: bool) {
        self.selected = index;
        if double {
            self.play = Some(index);
        }
    }
    fn selected(&self, _cx: &Cx, index: i32) -> bool {
        self.selected == index
    }
    fn row(&mut self, cx: &mut Cx, c: &mut Canvas, index: i32, x: i32, y: i32) {
        let w = &cx.view.worlds[index as usize];
        let size = float_text((w.size / 1024 * 100 / 1024) as f32 / 100.0);
        let detail = format!("{} ({}, {size} MB)", w.folder, short_date(cx.view.local(w.last_played)));
        let note = if w.convert { cx.text("selectWorld.conversion") + " " } else { String::new() };
        let font = &cx.res.font;
        font.draw_shadow(c, &title_of(cx, index), x + 2, y + 1, 0xffffff);
        font.draw_shadow(c, &detail, x + 2, y + 12, 0x808080);
        font.draw_shadow(c, &note, x + 2, y + 22, 0x808080);
    }
}

#[derive(Default)]
pub struct SelectWorld {
    buttons: Buttons,
    list: Option<(ScrollList, WorldRows)>,
    /// A world is already starting.
    started: bool,
    /// Folder that the question on top is about.
    deleting: Option<String>,
}

impl SelectWorld {
    /// The list closes before the world exists, so the title opens for a moment and then goes too.
    fn play(&mut self, cx: &mut Cx, index: i32) {
        cx.nav(Nav::Close);
        if !self.started {
            self.started = true;
            let folder = cx.view.worlds[index as usize].folder.clone();
            cx.act(Action::PlayWorld { folder, title: title_of(cx, index), seed: 0 });
            cx.nav(Nav::Close);
        }
    }
    fn selected(&self) -> i32 {
        self.list.as_ref().map_or(-1, |l| l.1.selected)
    }
}

impl Screen for SelectWorld {
    fn name(&self) -> &'static str {
        "worlds"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }

    fn init(&mut self, cx: &mut Cx) {
        // Most recently played first, then by folder.
        cx.view.worlds.sort_by(|a, b| b.last_played.cmp(&a.last_played).then_with(|| a.folder.cmp(&b.folder)));
        self.list = Some((ScrollList::new(cx.w, cx.h, cx.h - 64, 36, 0), WorldRows { selected: -1, play: None }));
        let (l, r, y) = (cx.w / 2 - 154, cx.w / 2 + 4, cx.h);
        let mut list = vec![
            Button::sized(1, l, y - 52, 150, &cx.text("selectWorld.select")),
            Button::sized(6, l, y - 28, 70, &cx.text("selectWorld.rename")),
            Button::sized(2, l + 80, y - 28, 70, &cx.text("selectWorld.delete")),
            Button::sized(3, r, y - 52, 150, &cx.text("selectWorld.create")),
            Button::sized(0, r, y - 28, 150, &cx.text("gui.cancel")),
        ];
        list[..3].iter_mut().for_each(|b| b.enabled = false);
        self.buttons.set(list);
    }

    fn click(&mut self, cx: &mut Cx, id: i32) {
        let index = self.selected();
        match id {
            0 => cx.nav(Nav::Back),
            1 => self.play(cx, index),
            2 => {
                self.deleting = Some(cx.view.worlds[index as usize].folder.clone());
                let warning = format!("'{}' {}", title_of(cx, index), cx.text("selectWorld.deleteWarning"));
                let labels = [cx.text("selectWorld.deleteButton"), cx.text("gui.cancel")];
                cx.open(Confirm::new([cx.text("selectWorld.deleteQuestion"), warning], labels, index));
            }
            3 => cx.open(CreateWorld::default()),
            _ => cx.open(RenameWorld::new(&cx.view.worlds[index as usize].folder)),
        }
    }

    fn answered(&mut self, cx: &mut Cx, yes: bool, _index: i32) {
        if let Some(folder) = self.deleting.take().filter(|_| yes) {
            cx.view.worlds.retain(|w| w.folder != folder);
            cx.act(Action::DeleteWorld { folder });
        }
    }

    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        let Some((list, rows)) = &mut self.list else { return };
        list.draw(cx, c, rows, mx, my);
        if rows.selected >= 0 {
            self.buttons.list[..3].iter_mut().for_each(|b| b.enabled = true);
        }
        if let Some(index) = rows.play.take() {
            self.play(cx, index);
        }
        cx.res.font.draw_centered(c, &cx.text("selectWorld.title"), cx.w / 2, 20, 0xffffff);
        self.buttons.draw(cx, c, mx, my);
    }
}

/// `String.hashCode`, which turns a word into a seed.
fn java_hash(s: &str) -> i32 {
    s.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
}

#[derive(Default)]
pub struct CreateWorld {
    buttons: Buttons,
    /// Name, then seed.
    fields: Option<[TextField; 2]>,
    folder: String,
    started: bool,
}

impl CreateWorld {
    fn update_folder(&mut self, cx: &Cx) {
        let Some([name, _]) = &self.fields else { return };
        self.folder = new_folder(cx.view, &name.text);
    }
}

/// Folder for a new world. The disk is asked, because it may take `world` or `World.` for `World`.
fn new_folder(view: &View, name: &str) -> String {
    match &view.saves {
        Some(saves) => folder_for_name(saves, name),
        None => free_folder(name, |folder| view.worlds.iter().any(|w| w.folder == folder)),
    }
}

impl Screen for CreateWorld {
    fn name(&self) -> &'static str {
        "create"
    }
    fn key_repeat(&self) -> bool {
        true
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn tick(&mut self, _cx: &mut Cx) {
        self.fields.iter_mut().flatten().for_each(TextField::tick);
    }

    fn init(&mut self, cx: &mut Cx) {
        let (x, y) = (cx.w / 2 - 100, cx.h / 4);
        self.buttons.set([Button::new(0, x, y + 108, &cx.text("selectWorld.create")), Button::new(1, x, y + 132, &cx.text("gui.cancel"))]);
        self.fields = Some([TextField::new(x, 60, &cx.text("selectWorld.newWorld"), 32, true), TextField::new(x, 116, "", 0, false)]);
        self.update_folder(cx);
    }

    fn click(&mut self, cx: &mut Cx, id: i32) {
        if id == 1 {
            return cx.nav(Nav::Back);
        }
        let Some([name, seed]) = &self.fields else { return };
        // As in the world list: the title shows for a moment.
        cx.nav(Nav::Close);
        if std::mem::replace(&mut self.started, true) {
            return;
        }
        let typed = match seed.text.parse::<i64>() {
            Ok(n) => n,
            Err(_) => java_hash(&seed.text) as i64,
        };
        // An empty or zero seed means a random one; a word that hashes to zero stays zero.
        let random = seed.text.is_empty() || seed.text.parse() == Ok(0i64);
        let seed = if random { cx.random.next_long() } else { typed };
        cx.act(Action::PlayWorld { folder: self.folder.clone(), title: name.text.clone(), seed });
        cx.nav(Nav::Close);
    }

    fn key(&mut self, cx: &mut Cx, ch: char, code: i32) {
        let Some([name, seed]) = &mut self.fields else { return };
        let field = if name.focused { &mut *name } else { &mut *seed };
        let was_focused = field.focused;
        field.key(cx, ch, code);
        if ch == '\t' && was_focused {
            let to_seed = name.focused;
            name.focus(!to_seed);
            seed.focus(to_seed);
        }
        let ready = !name.text.is_empty();
        if ch == '\r' && self.buttons.list[0].enabled {
            self.click(cx, 0);
        }
        self.buttons.list[0].enabled = ready;
        self.update_folder(cx);
    }

    fn mouse_down(&mut self, cx: &mut Cx, mx: i32, my: i32, button: i32) {
        self.press_buttons(cx, mx, my, button);
        self.fields.iter_mut().flatten().for_each(|f| f.mouse_down(mx, my));
    }

    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        let font = &cx.res.font;
        let x = cx.w / 2 - 100;
        font.draw_centered(c, &cx.text("selectWorld.create"), cx.w / 2, cx.h / 4 - 40, 0xffffff);
        font.draw_shadow(c, &cx.text("selectWorld.enterName"), x, 47, 0xa0a0a0);
        font.draw_shadow(c, &format!("{} {}", cx.text("selectWorld.resultFolder"), self.folder), x, 85, 0xa0a0a0);
        font.draw_shadow(c, &cx.text("selectWorld.enterSeed"), x, 104, 0xa0a0a0);
        font.draw_shadow(c, &cx.text("selectWorld.seedInfo"), x, 140, 0xa0a0a0);
        self.fields.iter().flatten().for_each(|f| f.draw(cx, c));
        self.buttons.draw(cx, c, mx, my);
    }
}

pub struct RenameWorld {
    buttons: Buttons,
    folder: String,
    field: Option<TextField>,
}

impl RenameWorld {
    pub fn new(folder: &str) -> Self {
        Self { buttons: Buttons::default(), folder: folder.into(), field: None }
    }
}

impl Screen for RenameWorld {
    fn name(&self) -> &'static str {
        "rename"
    }
    fn key_repeat(&self) -> bool {
        true
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn tick(&mut self, _cx: &mut Cx) {
        self.field.iter_mut().for_each(TextField::tick);
    }

    fn init(&mut self, cx: &mut Cx) {
        let (x, y) = (cx.w / 2 - 100, cx.h / 4);
        self.buttons.set([Button::new(0, x, y + 108, &cx.text("selectWorld.renameButton")), Button::new(1, x, y + 132, &cx.text("gui.cancel"))]);
        let name = cx.view.worlds.iter().find(|w| w.folder == self.folder).map_or("", |w| w.name.as_str());
        self.field = Some(TextField::new(x, 60, name, 32, true));
    }

    fn click(&mut self, cx: &mut Cx, id: i32) {
        if id == 0 {
            let title = self.field.as_ref().map_or("", |f| java_trim(&f.text)).to_string();
            if let Some(w) = cx.view.worlds.iter_mut().find(|w| w.folder == self.folder) {
                w.name = title.clone();
            }
            cx.act(Action::RenameWorld { folder: self.folder.clone(), title });
        }
        cx.nav(Nav::Back);
    }

    fn key(&mut self, cx: &mut Cx, ch: char, code: i32) {
        let Some(f) = &mut self.field else { return };
        f.key(cx, ch, code);
        self.buttons.list[0].enabled = !java_trim(&f.text).is_empty();
        if ch == '\r' && self.buttons.list[0].enabled {
            self.click(cx, 0);
        }
    }

    fn mouse_down(&mut self, cx: &mut Cx, mx: i32, my: i32, button: i32) {
        self.press_buttons(cx, mx, my, button);
        self.field.iter_mut().for_each(|f| f.mouse_down(mx, my));
    }

    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        let font = &cx.res.font;
        font.draw_centered(c, &cx.text("selectWorld.renameTitle"), cx.w / 2, cx.h / 4 - 40, 0xffffff);
        font.draw_shadow(c, &cx.text("selectWorld.enterName"), cx.w / 2 - 100, 47, 0xa0a0a0);
        self.field.iter().for_each(|f| f.draw(cx, c));
        self.buttons.draw(cx, c, mx, my);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::model::World;
    use melon_core::save::{open_world, LevelRecord};

    /// On Windows these names lead into the same folder. Taking one of them would open the old world and rename it.
    #[test]
    fn a_new_world_never_lands_in_an_old_one() {
        let saves = std::env::temp_dir().join(format!("melon-new-world-{}", std::process::id()));
        let (storage, mut level, _) = open_world(&saves, "World", "World", 1).unwrap();
        storage.save_level(&mut level, None).unwrap();
        let listed = World { folder: "World".into(), name: "World".into(), last_played: 0, size: 0, convert: false };
        let view = View { saves: Some(saves.clone()), worlds: vec![listed], ..View::default() };
        for name in ["World", "world", "World.", "WORLD..", " World ", "World .", "World. ."] {
            let folder = new_folder(&view, name);
            assert!(LevelRecord::read(&saves.join(&folder)).is_none(), "{name:?} opens {folder:?}");
        }
        // A space can only end up last where a forbidden character is not: those turn into `_`, which stays.
        assert_eq!(new_folder(&view, "World ?"), "World _");
        assert_eq!(new_folder(&view, "Other"), "Other");
        std::fs::remove_dir_all(&saves).unwrap();
    }
}
