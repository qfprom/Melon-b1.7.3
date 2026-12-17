//! Probe for tools/test_lighting_parity.py
use std::io::{self, BufRead};
use melon_core::lighting;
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
        let em = lighting::block_emission(id as u8) as i32;
        let op = lighting::opacity(id as u8) as i32;
        println!("{{\"id\":{},\"emission\":{},\"opacity\":{}}}", id, em, op);
    }
}
