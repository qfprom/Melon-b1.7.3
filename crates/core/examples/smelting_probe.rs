//! Probe for tools/test_smelting_parity.py
use melon_core::furnace::smelt_result;
fn main() {
    let ids: Vec<u16> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    for id in ids {
        if let Some((out, dmg)) = smelt_result(id) {
            println!("{{\"in\":{},\"out\":{{\"id\":{},\"count\":1,\"damage\":{}}}}}", id, out, dmg);
        } else {
            println!("{{\"in\":{},\"out\":null}}", id);
        }
    }
}
