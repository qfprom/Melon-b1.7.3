//! Probe for tools/test_redstone_parity.py
use std::io::{self, BufRead};
fn class_for(id:i32)->&'static str {
    match id {
        55 => "sm", // wire
        69 => "xr", // lever
        70 => "bv", // stone pressure plate
        71 => "le", // iron door
        72 => "bv", // wood pressure plate
        75 => "db", // redstone torch off
        76 => "db", // redstone torch on
        77 => "oi", // stone button
        93 => "wo", // repeater off
        94 => "wo", // repeater on
        _ => "unknown",
    }
}
fn main(){
    let stdin = io::stdin();
    for line in stdin.lock().lines(){
        let line=line.unwrap(); let line=line.trim().to_string();
        if line.is_empty(){ continue; }
        let mut id: i32 = 0;
        if let Some(pos)=line.find("\"id\"") {
            let rest=&line[pos+4..];
            let rest = rest.trim_start_matches(|c:char| c==':'||c==' ' );
            let mut j=0; for c in rest.chars(){ if c=='-'||c.is_ascii_digit(){ j+=c.len_utf8(); } else { break; } }
            if j>0 { id = rest[..j].parse().unwrap_or(0); }
        }
        let cn = class_for(id);
        println!("{{\"id\":{},\"class\":\"{}\"}}", id, cn);
    }
}
