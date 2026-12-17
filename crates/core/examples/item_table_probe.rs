//! Probe for tools/test_item_table_parity.py
use melon_core::items::ItemStack;
fn main() {
    let ids: Vec<u16> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    for id in ids {
        let s = ItemStack::new(id, 1, 0);
        println!("{{\"id\":{},\"maxStack\":{},\"maxDamage\":{}}}", id, s.max_stack(), s.max_damage());
    }
}
