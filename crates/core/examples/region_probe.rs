//! Probe for tools/test_region_parity.py. Builds random map chunk packets the way the server does and applies them
//! the way the client does. Prints the packet and a hash per chunk array. Arguments: seed and number of packets.

use melon_core::java_random::JavaRandom;
use melon_core::net::adapter::ClientWorld;
use melon_core::net::region::{compress, ChunkArrays, Region};
use melon_core::packets::Packet;
use melon_core::world::World;

fn hash(data: &[u8]) -> i32 {
    data.iter().fold(1, |h: i32, v| h.wrapping_mul(31).wrapping_add(*v as i8 as i32))
}

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<i64>().expect("number"));
    let (seed, count) = (args.next().unwrap_or(1), args.next().unwrap_or(50));
    let mut rnd = JavaRandom::new(seed);
    let mut noise = |n: usize| (0..n).map(|_| rnd.next_i32_bound(256) as u8).collect::<Vec<u8>>();
    let arrays = [noise(32768), noise(16384), noise(16384), noise(16384)];
    for i in 0..count {
        let region = if i % 5 == 0 {
            Region::chunk(rnd.next_i32_bound(5) - 2, rnd.next_i32_bound(5) - 2)
        } else {
            // The server always sends even heights.
            let y = rnd.next_i32_bound(64) * 2;
            Region {
                x: rnd.next_i32_bound(50) - 32,
                y,
                z: rnd.next_i32_bound(50) - 32,
                size_x: 1 + rnd.next_i32_bound(30),
                size_y: 2 + rnd.next_i32_bound((128 - y) / 2) * 2,
                size_z: 1 + rnd.next_i32_bound(30),
            }
        };
        let [blocks, meta, block_light, sky_light] = &arrays;
        let raw = region.collect(|_, _| Some(ChunkArrays { blocks, meta, block_light, sky_light }));
        let packet = Packet::MapChunk {
            x: region.x,
            y: region.y as i16,
            z: region.z,
            x_size_minus1: (region.size_x - 1) as u8,
            y_size_minus1: (region.size_y - 1) as u8,
            z_size_minus1: (region.size_z - 1) as u8,
            compressed_data: compress(&raw),
        };
        let mut world = World::new();
        let around = || (-2..3).flat_map(|x| (-2..3).map(move |z| (x, z)));
        around().for_each(|(x, z)| world.prepare_chunk(x, z, true));
        world.apply_region(&region, &raw);
        let hashes: Vec<String> = around()
            .flat_map(|(x, z)| {
                let c = &world.chunks[&(x, z)];
                [&c.blocks[..], c.data.as_raw(), c.block_light.as_raw(), c.sky_light.as_raw()].map(|a| hash(a).to_string())
            })
            .collect();
        let hex: String = packet.to_bytes().expect("packet").iter().map(|b| format!("{b:02x}")).collect();
        println!("{{\"hex\":\"{hex}\",\"hashes\":[{}]}}", hashes.join(","));
    }
}
