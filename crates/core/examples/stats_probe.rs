//! Probe for tools/test_stats_parity.py: the tables of `StatsOracle.java`, then the answers to its stdin lines.
use melon_core::stats::{self, Format, ACHIEVEMENTS, GENERAL};

fn line(name: &str, values: Vec<String>) { println!("{{\"{name}\":[{}]}}", values.join(",")); }

fn table(name: &str, stat: impl Fn(i16) -> Option<i32>) {
    line(name, (1..32000).filter_map(|i| stat(i).map(|s| format!("[{i},{s}]"))).collect());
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
    for l in std::io::stdin().lines().map_while(Result::ok) {
        let p: Vec<&str> = l.split_whitespace().collect();
        match p[..] {
            ["key", id, _] => println!("{{\"key\":[{id},{}]}}", stats::exists(id.parse().unwrap())),
            ["fmt", id, value] => println!("{{\"fmt\":[{id},{value},\"{}\"]}}", Format::of(id.parse().unwrap()).show(value.parse().unwrap())),
            _ => {}
        }
    }
}
