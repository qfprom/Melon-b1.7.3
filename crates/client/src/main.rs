use melon_core::{version_info, TICKS_PER_SECOND};

fn main() {
    let info = version_info();
    println!("{} client (bootstrap)", info.name);
    println!("Target: {}", info.target);
    println!("Tick rate: {} tps (shared constant)", TICKS_PER_SECOND);
    println!("No rendering/window/gameplay implemented yet. This binary is an M1 foundation placeholder.");
}
