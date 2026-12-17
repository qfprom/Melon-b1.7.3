//! Probe for tools/test_recipes_parity.py
use std::io::{self, BufRead};
use melon_core::crafting::craft;
fn main() {
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let line = line.trim();
        if line.is_empty() { continue; }
        let parts: Vec<i32> = line.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let w = parts[0] as usize;
        let h = parts[1] as usize;
        let mut grid: Vec<Option<u16>> = Vec::with_capacity(w*h);
        let mut grid_json = String::from("[");
        for i in 0..(w*h) {
            let v = parts[2+i];
            if i>0 { grid_json.push(','); }
            if v < 0 { grid.push(None); grid_json.push_str("null"); }
            else { grid.push(Some(v as u16)); grid_json.push_str(&v.to_string()); }
        }
        grid_json.push(']');
        match craft(&grid, w, h) {
            None => println!("{{\"w\":{},\"h\":{},\"grid\":{},\"out\":null}}", w,h,grid_json),
            Some(out) => println!("{{\"w\":{},\"h\":{},\"grid\":{},\"out\":{{\"id\":{},\"count\":{},\"damage\":{}}}}}", w,h,grid_json,out.id,out.count,out.damage),
        }
    }
}
