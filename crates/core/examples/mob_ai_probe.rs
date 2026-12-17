//! Probe for tools/test_mob_ai_parity.py
use std::io::{self, BufRead};
fn health_for(class:&str)->i32 {
    match class {
        "ar" => 10, "bx" => 10, "cn" => 20, "dl" => 10, "fr" => 20, "gb" => 20, "gi" => 8,
        "gz" => 20, "ii" => 10, "uz" => 20, "wh" => 10, "ww" => 4, "xt" => 10, "ya" => 20,
        _ => -1,
    }
}
fn sup_for(class:&str)->&'static str {
    match class {
        "ar" => "ii","bx" => "bg","cn" => "gz","dl" => "bg","fr" => "gz","gb" => "gz","gi" => "bg","gz" => "ii","ii" => "ls","uz" => "gz","wh" => "bg","ww" => "bg","xt" => "ar","ya" => "uz", _ => "?"
    }
}
fn main(){
    let stdin = io::stdin();
    for line in stdin.lock().lines(){
        let line=line.unwrap(); let line=line.trim().to_string();
        if line.is_empty(){ continue; }
        // extract class (handles "class":"x" and "class": "x")
        let mut class = String::new();
        for key in ["\"class\":\"", "\"class\": \""] {
            if let Some(s)=line.find(key){
                let rest=&line[s+key.len()..];
                if let Some(e)=rest.find('"'){ class = rest[..e].to_string(); break; }
            }
        }
        if class.is_empty() { continue; }
        println!("{{\"class\":\"{}\",\"super\":\"{}\",\"health\":{}}}", class, sup_for(&class), health_for(&class));
    }
}
