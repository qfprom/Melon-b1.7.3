//! Probe for tools/test_recipes_parity.py. `list` prints the recipe table; without arguments it crafts the
//! grids from stdin ("w h cell...", a cell being "id:damage" or "-").
use melon_core::crafting::{craft, recipes, Pattern};
use melon_core::item::ItemStack;

fn show(s: ItemStack) -> String { format!("[{},{},{}]", s.id, s.count, s.damage) }

fn main() {
    if std::env::args().nth(1).as_deref() == Some("list") {
        for r in recipes() {
            let cell = |c: &Option<(i16, i16)>| c.map_or("null".into(), |(id, damage)| format!("[{id},1,{damage}]"));
            let (kind, shape, cells) = match &r.pattern {
                Pattern::Shaped { width, cells } => ("shaped", format!("\"w\":{width},\"h\":{},", cells.len() / width), cells.iter().map(cell).collect()),
                Pattern::Shapeless(parts) => ("shapeless", String::new(), parts.iter().map(|&p| cell(&Some(p))).collect::<Vec<_>>()),
            };
            println!("{{\"kind\":\"{kind}\",\"out\":{},{shape}\"in\":[{}]}}", show(r.output), cells.join(","));
        }
        return;
    }
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let mut parts = line.split_whitespace();
        let Some(width) = parts.next().and_then(|w| w.parse().ok()) else { continue };
        let cells: Vec<_> = parts.skip(1).map(|c| c.split_once(':').map(|(id, d)| ItemStack::new(id.parse().unwrap(), 1, d.parse().unwrap()))).collect();
        println!("{}", craft(&cells, width).map_or("[]".into(), show));
    }
}
