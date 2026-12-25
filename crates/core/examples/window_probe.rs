//! Probe for tools/test_window_parity.py. Input: one command per line.
//!   open KIND ROWS          a fresh window
//!   put SLOT ID COUNT DAMAGE
//!   click SLOT BUTTON SHIFT prints the returned stack, the cursor, the thrown stacks and all slots

use melon_core::net::window::{Slot, Window, WindowKind};
use melon_core::net::wire::WireItem;
use std::io::BufRead;

fn show(s: &Slot) -> String {
    s.map_or("\"-\"".into(), |i| format!("\"{} {} {}\"", i.id, i.count, i.damage))
}

fn all(s: impl Iterator<Item = Slot>) -> String {
    format!("[{}]", s.map(|s| show(&s)).collect::<Vec<_>>().join(","))
}

fn main() {
    let mut w = Window::new(WindowKind::Player);
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("line");
        let mut words = line.split_whitespace();
        let command = words.next().unwrap_or_default();
        let n: Vec<i32> = words.map(|w| w.parse().expect("number")).collect();
        match command {
            "open" => {
                w = Window::new(match n[0] {
                    0 => WindowKind::Player,
                    1 => WindowKind::Workbench,
                    2 => WindowKind::Chest(n[1] as u8),
                    3 => WindowKind::Furnace,
                    _ => WindowKind::Dispenser,
                })
            }
            "put" => {
                w.slots[n[0] as usize] = Some(WireItem::new(n[1] as i16, n[2] as i8, n[3] as i16));
                w.update_result();
            }
            _ => {
                let back = w.click(n[0] as i16, n[1] as i8, n[2] != 0, || 0);
                println!(
                    "{{\"back\":{},\"cursor\":{},\"dropped\":{},\"slots\":{}}}",
                    show(&back),
                    show(&w.cursor),
                    all(w.dropped.iter().map(|i| Some(*i))),
                    all(w.slots.iter().copied())
                );
            }
        }
    }
}
