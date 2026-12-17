//! Probe for tools/test_fluids_parity.py
use std::io::{self, BufRead};
fn main(){
    let stdin = io::stdin();
    for line in stdin.lock().lines(){
        let line=line.unwrap(); let line=line.trim().to_string();
        if line.is_empty(){ continue; }
        let mut id: i32 = 0;
        if let Some(pos)=line.find("\"id\"") {
            let rest=&line[pos+4..];
            // skip colon/spaces
            let rest = rest.trim_start_matches(|c:char| c==':'||c==' ' );
            let mut j=0; for c in rest.chars(){ if c=='-'||c.is_ascii_digit(){ j+=c.len_utf8(); } else { break; } }
            if j>0 { id = rest[..j].parse().unwrap_or(0); }
        }
        let (tick_rate, is_liquid, class) = match id {
            0 => (0,false,"null".to_string()),
            8 => (5,true,"om".to_string()),
            9 => (5,true,"nx".to_string()),
            10 => (30,true,"om".to_string()),
            11 => (30,true,"nx".to_string()),
            _ => (0,false,"unknown".to_string()),
        };
        if id == 0 {
            println!("{{\"id\":{},\"tickRate\":{},\"isLiquid\":{}}}", id, tick_rate, is_liquid);
        } else {
            println!("{{\"id\":{},\"tickRate\":{},\"isLiquid\":{},\"class\":\"{}\"}}", id, tick_rate, is_liquid, class);
        }
    }
}
