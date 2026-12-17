//! Probe for tools/test_block_table_parity.py: Melon's block table in the oracle's JSON line format.
use melon_core::blocks::def;
use melon_core::lighting::{block_emission, opacity};

fn main() {
    let ids: Vec<u8> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    for id in ids {
        let d = def(id);
        println!("{{\"id\":{},\"hardness\":{:?},\"opacity\":{},\"light\":{}}}", id, d.hardness, opacity(id), block_emission(id));
    }
}
