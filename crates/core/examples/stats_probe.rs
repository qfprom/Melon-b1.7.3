//! Probe for tools/test_stats_parity.py: the tables of `StatsOracle.java`, then the answers to its stdin lines.
use melon_core::save::{parse_guid_map, render_stats, StatsStorage};
use melon_core::stats::{self, Format, ACHIEVEMENTS, GENERAL};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

fn line(name: &str, values: Vec<String>) { println!("{{\"{name}\":[{}]}}", values.join(",")); }

fn table(name: &str, stat: impl Fn(i16) -> Option<i32>) {
    line(name, (1..32000).filter_map(|i| stat(i).map(|s| format!("[{i},{s}]"))).collect());
}

fn list(text: &str) -> Vec<(i32, i32)> {
    let pair = |e: &str| e.split_once(':').map(|(id, n)| (id.parse().unwrap(), n.parse().unwrap()));
    text.split(',').filter_map(pair).collect()
}

/// Files of a user as the game finds them, some counting, and what is saved in the end.
fn records(p: &[&str], guids: &HashMap<i32, String>) {
    let guid = |id: i32| stats::exists(id).then(|| guids.get(&id).cloned().unwrap_or("null".into()));
    let dir = Path::new(p[0]).join("melon");
    fs::create_dir_all(dir.join("stats")).unwrap();
    for (i, name) in ["_unsent.dat", ".dat"].into_iter().enumerate().filter(|(i, _)| p[1 + i] != "-") {
        let mut text = render_stats("TestUser", &list(p[1 + i]), guid);
        if p[4].contains(&i.to_string()) { text = text.replace("\"checksum\":\"", "\"checksum\":\"0"); }
        fs::write(dir.join(format!("stats/stats_testuser{name}")), text).unwrap();
    }
    let storage = StatsStorage::open(&dir, "TestUser").unwrap();
    let mut known = storage.load_all(guid);
    for (id, n) in list(p[3]) { known.add(id, n); }
    let unsent: Vec<_> = known.unsent.iter().map(|(&id, &n)| (id, n)).collect();
    storage.save(&unsent, guid).unwrap();
    let ask: BTreeSet<String> = p[1..4].iter().flat_map(|l| list(l)).map(|(id, _)| id).chain(ACHIEVEMENTS.map(|a| a.id)).map(|id| id.to_string()).collect();
    let mut out: Vec<String> = Vec::new();
    for id in ask.iter().map(|s| s.parse().unwrap()) {
        let state = stats::achievement(id).map_or(String::new(), |a| format!(" {} {}", known.has(id), known.can_unlock(a)));
        out.push(format!("\"{id} {}{state}\"", known.get(id)));
    }
    let saved: BTreeSet<String> = storage.load(guid).unwrap().iter().map(|(id, n)| format!("{id}={n}")).collect();
    out.push(format!("\"{}\"", saved.into_iter().collect::<Vec<_>>().join(" ")));
    line("records", out);
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("keys") {
        // Translation key of every statistic with a fixed name, for the oracle to check.
        for g in GENERAL { println!("[\"key {} stat.{}\"]", g.id, g.name); }
        for a in ACHIEVEMENTS { println!("[\"key {} achievement.{}\"]", a.id, a.name); }
        return;
    }
    line("general", GENERAL.iter().map(|g| g.id.to_string()).collect());
    line("items", stats::item_rows().iter().filter_map(|&i| stats::used(i)).map(|s| s.to_string()).collect());
    line("blocks", stats::block_rows().iter().filter_map(|&i| stats::mined(i as u8)).map(|s| s.to_string()).collect());
    table("mined", |i| if i < 256 { stats::mined(i as u8) } else { None });
    table("crafted", stats::crafted);
    table("used", stats::used);
    table("broken", stats::broken);
    let (columns, rows) = (ACHIEVEMENTS.map(|a| a.column), ACHIEVEMENTS.map(|a| a.row));
    let bounds = [columns.iter().min(), rows.iter().min(), columns.iter().max(), rows.iter().max()];
    line("bounds", bounds.iter().map(|b| b.unwrap().to_string()).collect());
    for a in ACHIEVEMENTS {
        let first = a.parent.is_none();
        line("achievement", vec![format!("{},{},{},{},{},{},{first}", a.id, a.column, a.row, a.icon, a.parent.unwrap_or(-1), a.special)]);
    }
    let guids = parse_guid_map(&std::env::args().nth(1).map(|f| fs::read_to_string(f).unwrap()).unwrap_or_default());
    for l in std::io::stdin().lines().map_while(Result::ok) {
        let p: Vec<&str> = l.split_whitespace().collect();
        match p[..] {
            ["key", id, _] => println!("{{\"key\":[{id},{}]}}", stats::exists(id.parse().unwrap())),
            ["fmt", id, value] => println!("{{\"fmt\":[{id},{value},\"{}\"]}}", Format::of(id.parse().unwrap()).show(value.parse().unwrap())),
            ["records", ref p @ ..] => records(p, &guids),
            _ => {}
        }
    }
}
