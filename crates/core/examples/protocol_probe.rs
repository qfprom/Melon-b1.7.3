//! Probe for tools/test_protocol_parity.py
use std::io::{self, BufRead};
use melon_core::packets::Packet;
use melon_core::binio::ByteBuf;

fn get_s(json:&str, key:&str)->String{
    let pat = format!("\"{}\":\"", key);
    if let Some(i)=json.find(&pat){ let rest=&json[i+pat.len()..]; if let Some(j)=rest.find('"'){ return rest[..j].to_string(); } }
    String::new()
}
fn get_l(json:&str, key:&str)->i64{
    let pat = format!("\"{}\":", key);
    if let Some(i)=json.find(&pat){
        let rest=&json[i+pat.len()..];
        let mut j=0; for c in rest.chars(){ if c=='-' || c.is_ascii_digit(){ j+=c.len_utf8(); } else { break; } }
        return rest[..j].parse().unwrap_or(0);
    }
    0
}
fn hex(b:&[u8])->String{ b.iter().map(|x| format!("{:02x}",x)).collect() }

fn main(){
    let stdin = io::stdin();
    for line in stdin.lock().lines(){
        let line=line.unwrap(); let line=line.trim(); if line.is_empty(){continue;}
        let t = get_s(line,"type");
        let pkt = match t.as_str() {
            "keepalive" => Packet::KeepAlive,
            "handshake" => Packet::Handshake{ username_or_hash: get_s(line,"username") },
            "chat" => Packet::Chat{ message: get_s(line,"message") },
            "time" => Packet::TimeUpdate{ time: get_l(line,"time") },
            "spawn" => Packet::SpawnPosition{ x:get_l(line,"x") as i32, y:get_l(line,"y") as i32, z:get_l(line,"z") as i32 },
            "health" => Packet::UpdateHealth{ health:get_l(line,"health") as i16 },
            "respawn" => Packet::Respawn{ dimension:get_l(line,"dimension") as i8 },
            "disconnect" => Packet::Disconnect{ reason:get_s(line,"reason") },
            _ => { println!("{{\"type\":\"{}\",\"error\":\"unsupported\"}}", t); continue; }
        };
        let mut buf = ByteBuf::new();
        pkt.write(&mut buf).unwrap();
        println!("{{\"type\":\"{}\",\"hex\":\"{}\"}}", t, hex(buf.as_slice()));
    }
}
