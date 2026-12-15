use melon_core::{version_info, TICKS_PER_SECOND};

fn main() {
    let info = version_info();
    println!("{} dedicated server (bootstrap)", info.name);
    println!("Target: {}", info.target);
    println!("Tick rate: {} tps", TICKS_PER_SECOND);
    println!("Server runtime is not implemented yet. Reference discovery and workspace bootstrap only.");
}
