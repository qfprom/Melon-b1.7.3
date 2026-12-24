//! Probe for tools/test_worldgen_parity.py. Same input and output as tools/oracle/src/WorldgenOracle.java,
//! plus `game SEED CX CZ`: the chunk that the client and server get.

use melon_core::gen_level::{GenLevel, GenTile};
use melon_core::java_random::JavaRandom;
use melon_core::noise::PerlinNoise;
use melon_core::worldgen::OverworldGenerator;
use std::io::BufRead;

fn b64(data: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for group in data.chunks(3) {
        let bits = group.iter().fold(0u32, |a, &b| a << 8 | b as u32) << (8 * (3 - group.len()));
        for i in 0..4 {
            out.push(if i <= group.len() { DIGITS[(bits >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn doubles(v: &[f64]) -> String {
    b64(&v.iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<_>>())
}

fn stages(seed: i64, cx: i32, cz: i32) {
    let g = OverworldGenerator::new(seed);
    let climate = g.biomes.climate(cx * 16, cz * 16, 16, 16);
    let snow = g.biomes.get_temperatures(cx * 16 + 8, cz * 16 + 8, 16, 16);
    let biomes: Vec<_> = climate.biomes.iter().map(|b| b.name()).collect();
    let mut blocks = g.generate_shape(cx, cz, &climate);
    let shape = b64(&blocks);
    g.generate_surface(cx, cz, &mut blocks, &climate);
    let surface = b64(&blocks);
    g.carve_caves(cx, cz, &mut blocks);
    assert_eq!(blocks, g.generate_chunk(cx, cz));
    println!(
        "{{\"temps\":\"{}\",\"hums\":\"{}\",\"biomes\":\"{}\",\"snow_temps\":\"{}\",\"shape\":\"{shape}\",\"surface\":\"{surface}\",\"caves\":\"{}\"}}",
        doubles(&climate.temps),
        doubles(&climate.hums),
        biomes.join(","),
        doubles(&snow),
        b64(&blocks)
    );
}

fn world(seed: i64, drain: bool, order: &[(i32, i32)]) {
    let mut level = GenLevel::new(seed);
    for &(cx, cz) in order {
        level.load_chunk(cx, cz);
        if drain {
            level.drain_light();
        }
    }
    assert_eq!(level.missing_accesses.get(), 0, "generation touched an unloaded chunk");
    for &(cx, cz) in order {
        let c = &level.chunks[&(cx, cz)];
        let mut tiles: Vec<String> = level
            .tiles
            .iter()
            .filter(|((x, _, z), _)| (x >> 4, z >> 4) == (cx, cz))
            .map(|((x, y, z), t)| {
                let body = match t {
                    GenTile::Spawner(mob) => format!("spawner {mob}"),
                    GenTile::Chest(slots) => {
                        slots.iter().fold("chest".to_string(), |s, (slot, (id, n, damage))| format!("{s} {slot}:{id}x{n}/{damage}"))
                    }
                };
                format!("\"{x},{y},{z} {body}\"")
            })
            .collect();
        tiles.sort();
        println!(
            "{{\"cx\":{cx},\"cz\":{cz},\"loaded\":{},\"populated\":{},\"blocks\":\"{}\",\"meta\":\"{}\",\"heightmap\":\"{}\",\"sky\":\"{}\",\"light\":\"{}\",\"tiles\":[{}]}}",
            level.chunks.len(),
            c.populated,
            b64(&c.blocks),
            b64(&c.meta),
            b64(&c.heights),
            b64(&c.sky),
            b64(&c.light),
            tiles.join(",")
        );
    }
}

fn noise(seed: i64, a: &[f64]) {
    let (xs, ys, zs) = (a[3] as i32, a[4] as i32, a[5] as i32);
    let mut out = vec![0.0; (xs * ys * zs) as usize];
    PerlinNoise::new(&mut JavaRandom::new(seed)).fill_3d(&mut out, a[0], a[1], a[2], xs, ys, zs, a[6], a[7], a[8], a[9]);
    println!("{{\"values\":\"{}\"}}", doubles(&out));
}

fn random(seed: i64, bound: i32, count: usize) {
    let mut r = JavaRandom::new(seed);
    let longs: Vec<_> = (0..count).map(|_| r.next_long().to_string()).collect();
    let ints: Vec<_> = (0..count).map(|_| r.next_i32_bound(bound).to_string()).collect();
    println!("{{\"longs\":\"{}\",\"ints\":\"{}\"}}", longs.join(" "), ints.join(" "));
}

fn game(seed: i64, cx: i32, cz: i32) {
    let c = melon_core::game::Game::generate_chunk_static(seed, cx, cz);
    println!(
        "{{\"blocks\":\"{}\",\"meta\":\"{}\",\"heightmap\":\"{}\",\"sky\":\"{}\",\"light\":\"{}\"}}",
        b64(&c.blocks),
        b64(c.data.as_raw()),
        b64(&c.height_map),
        b64(c.sky_light.as_raw()),
        b64(c.block_light.as_raw())
    );
}

fn run() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let p: Vec<&str> = line.split_whitespace().collect();
        let int = |s: &str| s.parse::<i32>().unwrap();
        match p.first().copied() {
            None => {}
            Some("stages") => stages(p[1].parse().unwrap(), int(p[2]), int(p[3])),
            Some("world") => {
                let order: Vec<_> = p[3..].iter().map(|c| c.split_once(',').unwrap()).map(|(x, z)| (int(x), int(z))).collect();
                world(p[1].parse().unwrap(), p[2] == "1", &order);
            }
            Some("noise") => noise(p[1].parse().unwrap(), &p[2..].iter().map(|v| v.parse().unwrap()).collect::<Vec<_>>()),
            Some("random") => random(p[1].parse().unwrap(), int(p[2]), p[3].parse().unwrap()),
            Some("game") => game(p[1].parse().unwrap(), int(p[2]), int(p[3])),
            Some(other) => panic!("unknown case kind {other}"),
        }
    }
}

fn main() {
    // Springs flow out through nested block ticks, which can go deep.
    std::thread::Builder::new().stack_size(64 << 20).spawn(run).unwrap().join().unwrap();
}
