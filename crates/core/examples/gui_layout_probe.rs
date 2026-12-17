//! Probe for tools/test_gui_layout_parity.py
use std::io::{self, BufRead};
fn main(){
    let stdin = io::stdin();
    for line in stdin.lock().lines(){
        let line=line.unwrap(); let line=line.trim().to_string();
        if line.is_empty(){ continue; }
        let p: Vec<i32> = line.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if p.len()<2 { continue; }
        let (w,h)=(p[0],p[1]);
        let x = w/2 - 100;
        let y0 = h/4 + 48;
        println!("{{\"screen\":\"main_menu\",\"w\":{},\"h\":{},\"buttons\":[{{\"id\":1,\"x\":{},\"y\":{},\"bw\":200,\"bh\":20}},{{\"id\":2,\"x\":{},\"y\":{},\"bw\":200,\"bh\":20}},{{\"id\":3,\"x\":{},\"y\":{},\"bw\":200,\"bh\":20}},{{\"id\":0,\"x\":{},\"y\":{},\"bw\":98,\"bh\":20}},{{\"id\":4,\"x\":{},\"y\":{},\"bw\":98,\"bh\":20}}]}}",
            w,h, x,y0, x,y0+24, x,y0+48, x,y0+72, w/2+2,y0+72);
    }
}
