//! Probe for tools/test_worldgen_parity.py
use std::io::{self, BufRead};
use melon_core::world::Chunk;

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    // standard base64
    const S: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i] as u32;
        let b1 = if i+1 < data.len() { data[i+1] as u32 } else { 0 };
        let b2 = if i+2 < data.len() { data[i+2] as u32 } else { 0 };
        let tri = (b0<<16) | (b1<<8) | b2;
        out.push(S[((tri>>18)&63) as usize] as char);
        out.push(S[((tri>>12)&63) as usize] as char);
        out.push(if i+1 < data.len() { S[((tri>>6)&63) as usize] as char } else { '=' });
        out.push(if i+2 < data.len() { S[(tri&63) as usize] as char } else { '=' });
        i += 3;
    }
    out
}

fn main() {
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let line = line.trim();
        if line.is_empty() { continue; }
        let p: Vec<i64> = line.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let seed = p[0];
        let cx = p[1] as i32;
        let cz = p[2] as i32;
        let mut chunk = Chunk::new(cx, cz);
        chunk.generate_beta_shape(seed).unwrap();
        // collect meta
        let mut meta = vec![0u8; 16*16*128/2];
        for x in 0..16usize { for z in 0..16usize { for y in 0..128usize {
            let m = chunk.get_block_meta(x,y,z).unwrap_or(0);
            let idx = (y + z*128 + x*128*16);
            let byte = idx >> 1;
            if (idx & 1) == 0 { meta[byte] = (meta[byte] & 0xF0) | (m & 0x0F); }
            else { meta[byte] = (meta[byte] & 0x0F) | ((m & 0x0F) << 4); }
        }}}
        let mut hm = vec![0u8; 256];
        for x in 0..16usize { for z in 0..16usize {
            hm[z*16 + x] = chunk.get_height(x,z).unwrap_or(0);
        }}
        println!("{{\"seed\":{},\"cx\":{},\"cz\":{},\"blocks\":\"{}\",\"meta\":\"{}\",\"heightmap\":\"{}\"}}",
            seed, cx, cz, b64(&chunk.blocks), b64(&meta), b64(&hm));
    }
}
