//! Probe for tools/test_physics_parity.py (MathHelper subset)
use std::io::{self, BufRead};
use melon_core::math_helper;

fn main(){
    let stdin = io::stdin();
    for line in stdin.lock().lines(){
        let line=line.unwrap(); let line=line.trim().to_string();
        if line.is_empty(){ continue; }
        let p: Vec<String> = line.split_whitespace().map(|s|s.to_string()).collect();
        match p[0].as_str() {
            "sin" => { let v: f32=p[1].parse().unwrap(); println!("{{\"op\":\"sin\",\"in\":{},\"out\":{}}}", v, math_helper::sin(v)); }
            "cos" => { let v: f32=p[1].parse().unwrap(); println!("{{\"op\":\"cos\",\"in\":{},\"out\":{}}}", v, math_helper::cos(v)); }
            "sqrtf" => { let v: f32=p[1].parse().unwrap(); println!("{{\"op\":\"sqrtf\",\"in\":{},\"out\":{}}}", v, v.sqrt()); }
            "sqrtd" => { let v: f64=p[1].parse().unwrap(); let out = (v.sqrt() as f32); println!("{{\"op\":\"sqrtd\",\"in\":{},\"out\":{}}}", v, out); }
            "floorf" => { let v: f32=p[1].parse().unwrap(); let r = (v.floor() as i32); println!("{{\"op\":\"floorf\",\"in\":{},\"out\":{}}}", v, r); }
            "floord" => { let v: f64=p[1].parse().unwrap(); let r = (v.floor() as i32); println!("{{\"op\":\"floord\",\"in\":{},\"out\":{}}}", v, r); }
            "absf" => { let v: f32=p[1].parse().unwrap(); println!("{{\"op\":\"absf\",\"in\":{},\"out\":{}}}", v, v.abs()); }
            _ => {}
        }
    }
}
