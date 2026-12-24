//! Statistics: general numbers, blocks and items.

use super::super::canvas::{Canvas, WHITE};
use super::super::data::{self, item_stat};
use super::super::icon::draw_icon;
use super::super::lang::{double_text, grouped, java_trim};
use super::super::tables::{BLOCK_STATS, BROKEN, CRAFTED, GENERAL_STATS, ITEM_STATS, MINED, USED};
use super::super::widgets::{tooltip, Button, Rows, ScrollList};
use super::super::{Buttons, Cx, Nav, Screen};
use std::cmp::Ordering;

const MINED_BASE: i32 = 0x100_0000;
const CRAFTED_BASE: i32 = 0x101_0000;
const USED_BASE: i32 = 0x102_0000;
const BROKEN_BASE: i32 = 0x103_0000;

fn general_key(id: i32) -> &'static str {
    match id {
        1000 => "stat.startGame",
        1001 => "stat.createWorld",
        1002 => "stat.loadWorld",
        1003 => "stat.joinMultiplayer",
        1004 => "stat.leaveGame",
        1100 => "stat.playOneMinute",
        2000 => "stat.walkOneCm",
        2001 => "stat.swimOneCm",
        2002 => "stat.fallOneCm",
        2003 => "stat.climbOneCm",
        2004 => "stat.flyOneCm",
        2005 => "stat.diveOneCm",
        2006 => "stat.minecartOneCm",
        2007 => "stat.boatOneCm",
        2008 => "stat.pigOneCm",
        2010 => "stat.jump",
        2011 => "stat.drop",
        2020 => "stat.damageDealt",
        2021 => "stat.damageTaken",
        2022 => "stat.deaths",
        2023 => "stat.mobKills",
        2024 => "stat.playerKills",
        _ => "stat.fishCaught",
    }
}

/// The largest unit of which there is more than half, with two decimals.
fn in_units(value: f64, units: &[(f64, &str)]) -> Option<String> {
    let (size, unit) = units.iter().find(|(size, _)| value / size > 0.5)?;
    Some(format!("{:.2} {unit}", value / size))
}

fn general_value(id: i32, n: i32) -> String {
    match id {
        1100 => {
            let units = [(31_536_000.0, "y"), (86_400.0, "d"), (3600.0, "h"), (60.0, "m")];
            let seconds = n as f64 / 20.0;
            in_units(seconds, &units).unwrap_or_else(|| format!("{} s", double_text(seconds)))
        }
        2000..=2008 => in_units(n as f64, &[(100_000.0, "km"), (100.0, "m")]).unwrap_or_else(|| format!("{n} cm")),
        _ => grouped(n),
    }
}

/// Alternating row colours.
fn row_color(index: i32) -> u32 {
    if index % 2 == 0 {
        0xffffff
    } else {
        0x909090
    }
}

struct GeneralRows;

impl Rows for GeneralRows {
    fn count(&self, _cx: &Cx) -> i32 {
        GENERAL_STATS.len() as i32
    }
    fn row(&mut self, cx: &mut Cx, c: &mut Canvas, index: i32, x: i32, y: i32) {
        let id = GENERAL_STATS[index as usize];
        let value = general_value(id, cx.view.stat(Some(id)));
        let font = &cx.res.font;
        font.draw_shadow(c, &cx.text(general_key(id)), x + 2, y + 1, row_color(index));
        font.draw_shadow(c, &value, x + 215 - font.width(&value), y + 1, row_color(index));
    }
}

/// Items or blocks with three numbers each, sortable by column.
struct ItemRows {
    blocks: bool,
    ids: Vec<i32>,
    /// Header held down.
    pressed: Option<usize>,
    /// Sorted column and direction.
    sort: Option<(usize, i32)>,
}

impl ItemRows {
    fn new(cx: &Cx, blocks: bool) -> Self {
        let mut rows = Self { blocks, ids: Vec::new(), pressed: None, sort: None };
        let all = if blocks { BLOCK_STATS } else { ITEM_STATS };
        rows.ids = all.iter().copied().filter(|&id| (0..3).any(|k| cx.view.stat(rows.stat(k, id)) > 0)).collect();
        rows
    }

    fn stat(&self, column: usize, id: i32) -> Option<i32> {
        match (self.blocks, column) {
            (true, 2) => item_stat(MINED, MINED_BASE, id),
            (true, 0) | (false, 1) => item_stat(CRAFTED, CRAFTED_BASE, id),
            (true, _) | (false, 2) => item_stat(USED, USED_BASE, id),
            (false, _) => item_stat(BROKEN, BROKEN_BASE, id),
        }
    }

    fn sort_by(&mut self, cx: &Cx, column: usize) {
        self.sort = match self.sort {
            Some((c, -1)) if c == column => Some((c, 1)),
            Some((c, _)) if c == column => None,
            _ => Some((column, -1)),
        };
        let mut ids = std::mem::take(&mut self.ids);
        ids.sort_by(|&a, &b| {
            let Some((column, direction)) = self.sort else { return a.cmp(&b) };
            let (x, y) = (self.stat(column, a), self.stat(column, b));
            let by_value = match (x, y) {
                (None, None) => Ordering::Equal,
                (None, _) => Ordering::Greater,
                (_, None) => Ordering::Less,
                _ if direction < 0 => cx.view.stat(y).cmp(&cx.view.stat(x)),
                _ => cx.view.stat(x).cmp(&cx.view.stat(y)),
            };
            by_value.then(a.cmp(&b))
        });
        self.ids = ids;
    }

    fn header_key(&self, column: usize) -> &'static str {
        match (self.blocks, column) {
            (true, 0) | (false, 1) => "stat.crafted",
            (true, 1) | (false, 2) => "stat.used",
            (true, _) => "stat.mined",
            (false, _) => "stat.depleted",
        }
    }
}

/// An 18x18 piece of the slot sheet.
fn slot_piece(c: &mut Canvas, x: i32, y: i32, u: i32, v: i32) {
    c.color = WHITE;
    c.tex_scaled("/gui/slot.png", x, y, u, v, 18, 18, 0.0, 1.0 / 128.0);
}

impl Rows for ItemRows {
    fn count(&self, _cx: &Cx) -> i32 {
        self.ids.len() as i32
    }

    fn row(&mut self, cx: &mut Cx, c: &mut Canvas, index: i32, x: i32, y: i32) {
        let id = self.ids[index as usize];
        slot_piece(c, x + 41, y + 1, 0, 0);
        c.lights_on(180.0, 1.0, 0.0, 0.0);
        draw_icon(c, id, 0, x + 42, y + 2);
        c.set_lit(false);
        for column in 0..3 {
            let text = match self.stat(column, id) {
                Some(s) => grouped(cx.view.stat(Some(s))),
                None => "-".into(),
            };
            let right = x + 115 + column as i32 * 50;
            cx.res.font.draw_shadow(c, &text, right - cx.res.font.width(&text), y + 5, row_color(index));
        }
    }

    fn header(&mut self, cx: &mut Cx, c: &mut Canvas, x: i32, y: i32) {
        if !cx.mouse_down {
            self.pressed = None;
        }
        let left = |column: usize| x + 97 + column as i32 * 50;
        for column in 0..3 {
            slot_piece(c, left(column), y + 1, 0, if self.pressed == Some(column) { 0 } else { 18 });
        }
        if let Some((column, direction)) = self.sort {
            slot_piece(c, left(column) - 18, y + 1, if direction == 1 { 36 } else { 18 }, 0);
        }
        let icons = if self.blocks { [18, 36, 54] } else { [72, 18, 36] };
        for (column, u) in icons.into_iter().enumerate() {
            let sunk = (self.pressed == Some(column)) as i32;
            slot_piece(c, left(column) + sunk, y + 1 + sunk, u, 18);
        }
    }

    fn header_click(&mut self, cx: &mut Cx, x: i32, _y: i32) {
        self.pressed = (0..3).find(|k| (79 + k * 50..115 + k * 50).contains(&x)).map(|k| k as usize);
        if let Some(column) = self.pressed {
            self.sort_by(cx, column);
            cx.click_sound();
        }
    }

    fn overlay(&mut self, cx: &mut Cx, c: &mut Canvas, list: &ScrollList, mx: i32, my: i32) {
        if my < list.top || my > list.bottom {
            return;
        }
        let x = mx - (cx.w / 2 - 108);
        let text = match list.row_at(self.ids.len() as i32, mx, my) {
            Some(row) if (40..=60).contains(&x) => cx.res.lang.name(data::item(self.ids[row as usize]).map_or("", |i| i.base)).to_string(),
            Some(_) => return,
            None => match (0..3).find(|k| (97 + k * 50..=115 + k * 50).contains(&x)) {
                Some(k) => cx.text(self.header_key(k as usize)),
                None => return,
            },
        };
        tooltip(cx, c, java_trim(&text), mx + 12, my - 12);
    }
}

#[derive(Default)]
pub struct Statistics {
    buttons: Buttons,
    general: Option<ScrollList>,
    /// Blocks, then items.
    tables: Option<[(ScrollList, ItemRows); 2]>,
    /// 0 general, 1 blocks, 2 items.
    page: usize,
}

impl Screen for Statistics {
    fn name(&self) -> &'static str {
        "stats"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        let y = cx.h;
        self.page = 0;
        self.general = Some(ScrollList::new(cx.w, y, y - 64, 10, 0));
        let table = |blocks| (ScrollList::new(cx.w, y, y - 64, 20, 20), ItemRows::new(cx, blocks));
        let tables = [table(true), table(false)];
        let page = |id: i32, x: i32, key: &str| Button::sized(id, cx.w / 2 + x, y - 52, 100, &cx.text(key));
        let mut list = [
            Button::sized(0, cx.w / 2 + 4, y - 28, 150, &cx.text("gui.done")),
            page(1, -154, "stat.generalButton"),
            page(2, -46, "stat.blocksButton"),
            page(3, 62, "stat.itemsButton"),
        ];
        list[2].enabled = !tables[0].1.ids.is_empty();
        list[3].enabled = !tables[1].1.ids.is_empty();
        self.tables = Some(tables);
        self.buttons.set(list);
    }
    fn click(&mut self, cx: &mut Cx, id: i32) {
        match id {
            0 => cx.nav(Nav::Back),
            page => self.page = page as usize - 1,
        }
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        match (self.page, &mut self.general, &mut self.tables) {
            (0, Some(list), _) => list.draw(cx, c, &mut GeneralRows, mx, my),
            (page, _, Some(tables)) => {
                let (list, rows) = &mut tables[page - 1];
                list.draw(cx, c, rows, mx, my);
            }
            _ => {}
        }
        cx.res.font.draw_centered(c, &cx.text("gui.stats"), cx.w / 2, 20, 0xffffff);
        self.buttons.draw(cx, c, mx, my);
    }
}
