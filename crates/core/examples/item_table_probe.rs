//! Probe for tools/test_item_table_parity.py: the same JSON per item as `ItemTableOracle.java`.
use melon_core::item::{can_harvest, def, dig_speed, icon, name_key, placed_meta, ItemKind};

fn join<T: std::fmt::Display>(items: impl Iterator<Item = T>) -> String { items.map(|i| i.to_string()).collect::<Vec<_>>().join(",") }

fn main() {
    // IDs the block registry of the jar has.
    let blocks: Vec<u8> = (1..=96).collect();
    for id in 1..32000i16 {
        let Some(d) = def(id) else { continue };
        let quote = |s: String| if d.key.is_some() { format!("\"{s}\"") } else { "null".into() };
        let prefix = if d.is_block() { "tile" } else { "item" };
        let mut out = format!("{{\"id\":{id},\"key\":\"{}\"", d.key.map_or("null".into(), |k| format!("{prefix}.{k}")));
        out += &format!(",\"maxStack\":{},\"maxDamage\":{},\"subtypes\":{},\"repairable\":{}", d.max_stack, d.max_damage, d.subtypes, d.max_damage > 0 && !d.subtypes);
        out += &format!(",\"full3d\":{},\"flipped\":{},\"container\":{},\"damageVsEntity\":{}", d.full3d, d.flipped, d.container.unwrap_or(0), d.attack_damage());
        out += &format!(",\"keys\":[{}]", join((0..16).map(|v| quote(name_key(id, v)))));
        out += &format!(",\"icons\":[{}],\"metas\":[{}]", join((0..16).map(|v| icon(id, v))), join((0..16).map(|v| placed_meta(id, v))));
        match d.kind {
            ItemKind::Food { heal, wolf } => out += &format!(",\"heal\":{heal},\"wolf\":{wolf}"),
            ItemKind::Soup(heal) => out += &format!(",\"heal\":{heal},\"wolf\":false"),
            ItemKind::Armor { slot, points, texture } => out += &format!(",\"armor\":[{slot},{points},{texture}]"),
            ItemKind::Record(name) => out += &format!(",\"record\":\"{name}\""),
            _ => {}
        }
        let fast = blocks.iter().filter(|&&b| dig_speed(id, b) != 1.0).map(|&b| format!("[{b},{}]", dig_speed(id, b).to_bits()));
        out += &format!(",\"fast\":[{}],\"harvest\":[{}]}}", join(fast), join(blocks.iter().filter(|&&b| can_harvest(id, b))));
        println!("{out}");
    }
}
