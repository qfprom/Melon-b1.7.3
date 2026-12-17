//! Probe for tools/test_mining_parity.py
// Input: "blockId toolId onGround inWater" per line
// Output: JSON lines matching MiningOracle format.
use std::io::{self, BufRead};
use melon_core::blocks::def;
use melon_core::tools::{tool_speed, can_harvest};

fn main() {
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let line = line.trim();
        if line.is_empty() { continue; }
        let p: Vec<i32> = line.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let block = p[0] as u8;
        let tool = p[1] as u16;
        let on_ground = p[2] != 0;
        let in_water = p[3] != 0;
        let d = def(block);
        let hardness = d.hardness;
        let mut strength = tool_speed(tool, block);
        if in_water { strength /= 5.0; }
        if !on_ground { strength /= 5.0; }
        let can_harvest_block = can_harvest(tool, block);
        let ticks = if hardness < 0.0 {
            -1
        } else if hardness == 0.0 {
            0
        } else {
            let damage = (strength / hardness) / if can_harvest_block { 30.0 } else { 100.0 };
            if damage <= 0.0 { -1 } else { (1.0f32 / damage).ceil() as i32 }
        };
        println!("{{\"block\":{},\"tool\":{},\"onGround\":{},\"inWater\":{},\"ticks\":{},\"strength\":{},\"hardness\":{},\"canHarvest\":{}}}",
            block, tool, if on_ground {1} else {0}, if in_water {1} else {0}, ticks, strength, hardness, can_harvest_block);
    }
}
