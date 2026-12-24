//! Probe for tools/test_smelting_parity.py: smelting result and fuel value of every item ID.
use melon_core::furnace::{fuel_ticks, smelt_result};

fn main() {
    for id in 1..32000i16 {
        if let Some(out) = smelt_result(id) { println!("{{\"kind\":\"smelt\",\"in\":{id},\"out\":[{},{},{}]}}", out.id, out.count, out.damage); }
        let ticks = fuel_ticks(id);
        if ticks != 0 { println!("{{\"kind\":\"fuel\",\"id\":{id},\"ticks\":{ticks}}}"); }
    }
}
