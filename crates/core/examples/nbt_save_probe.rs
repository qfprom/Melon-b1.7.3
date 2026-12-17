//! Probe for tools/test_nbt_save_parity.py
use std::io::{self, BufRead};
use melon_core::binio::ByteBuf;
use melon_core::nbt;

fn hex_to_bytes(s:&str)->Vec<u8>{
    let s=s.trim();
    (0..s.len()).step_by(2).filter_map(|i| u8::from_str_radix(&s[i..i+2],16).ok()).collect()
}
fn bytes_to_hex(b:&[u8])->String{ b.iter().map(|x| format!("{:02x}",x)).collect() }

fn extract_hex(line:&str)->Option<String>{
    for key in ["\"hex\":\"", "\"hex\": \""] {
        if let Some(start)=line.find(key){
            let start=start+key.len();
            let end=line[start..].find('"')?+start;
            return Some(line[start..end].to_string());
        }
    }
    None
}

fn main(){
    let stdin = io::stdin();
    for line in stdin.lock().lines(){
        let line=line.unwrap(); let line=line.trim().to_string();
        if line.is_empty() { continue; }
        let Some(hex)=extract_hex(&line) else { continue; };
        let bytes = hex_to_bytes(&hex);
        let mut buf = ByteBuf::from_vec(bytes.clone());
        let named = match nbt::read_named(&mut buf) { Ok(n)=>n, Err(e)=>{ eprintln!("nbt read err: {e}"); continue; } };
        let mut out = ByteBuf::new();
        nbt::write_named(&mut out, &named).unwrap();
        println!("{{\"hex\":\"{}\"}}", bytes_to_hex(out.as_slice()));
    }
}
