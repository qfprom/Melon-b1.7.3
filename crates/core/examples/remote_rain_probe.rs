//! Probe for tools/test_remote_rain_parity.py: lines `seed dimension x z`, answered with whether rain falls there in the
//! world of a client on a server.

use melon_core::net::adapter::ClientWorld;
use melon_core::world::World;

fn main() {
    let mut known: Option<(i64, World)> = None;
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let n: Vec<i64> = line.split_whitespace().map(|v| v.parse().unwrap()).collect();
        let (seed, x, z) = (n[0], n[2] as i32, n[3] as i32);
        if known.as_ref().is_none_or(|(s, _)| *s != seed) {
            let mut world = World::new();
            world.remote = true;
            world.learn_seed(seed);
            (world.weather.rain_strength, world.weather.prev_rain_strength) = (1.0, 1.0);
            known = Some((seed, world));
        }
        let (_, world) = known.as_mut().unwrap();
        world.set_dimension(n[1] as i32);
        world.prepare_chunk(x >> 4, z >> 4, true);
        println!("[{}]", world.is_rained_on(x, 70, z));
    }
}
