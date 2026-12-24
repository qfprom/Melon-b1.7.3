//! Values taken from the real Beta 1.7.3 jar. The full comparison is tools/test_worldgen_parity.py;
//! these tests catch regressions without Java.

use melon_core::game::finished_chunk;
use melon_core::worldgen::{Climate, OverworldGenerator};

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

fn count(blocks: &[u8], id: u8) -> usize {
    blocks.iter().filter(|&&b| b == id).count()
}

#[test]
fn density_with_constant_climate() {
    let g = OverworldGenerator::new(12345);
    let mut climate: Climate = g.biomes.climate(0, 0, 16, 16);
    climate.temps.fill(0.5);
    climate.hums.fill(0.5);
    let density = g.generate_density(0, 0, &climate);
    let hash = density.iter().fold(0i64, |h, v| h.wrapping_mul(31).wrapping_add(v.to_bits() as i64));
    assert_eq!((density.len(), hash), (425, -4933882312571535651));
}

#[test]
fn shape_and_surface() {
    let g = OverworldGenerator::new(1234567890123456789);
    let climate = g.biomes.climate(160, 160, 16, 16);
    let shape = g.generate_shape(10, 10, &climate);
    assert_eq!((count(&shape, 1), fnv(&shape)), (18568, 0x2e78123e238238d5));

    let climate = g.biomes.climate(0, 0, 16, 16);
    let mut blocks = g.generate_shape(0, 0, &climate);
    assert_eq!(count(&blocks, 1), 18232);
    g.generate_surface(0, 0, &mut blocks, &climate);
    assert_eq!([1, 2, 3, 12, 13].map(|id| count(&blocks, id)), [16684, 256, 525, 0, 0]);
}

/// Hashes of block IDs, metadata and height map, computed from the jar's own chunks.
#[test]
fn finished_chunks() {
    let hash = |seed, x, z| {
        let c = finished_chunk(seed, x, z);
        [fnv(&c.blocks), fnv(c.data.as_raw()), fnv(&c.height_map)]
    };
    assert_eq!(hash(404, 0, 0), [0x7c2f9983c21d0c5c, 0x481b0437ba835e4c, 0x2794e7a27f95b725]);
    assert_eq!(hash(1337, -7, -5), [0xfda6c1d429ecfa01, 0x9c1bda7f8c872325, 0x47144ac77070968f]);
}

#[test]
fn yf_density_2d_fills_match_reference() {
    use melon_core::java_random::JavaRandom;
    use melon_core::noise::OctaveNoise;
    let mut r = JavaRandom::new(12345);
    let _k = OctaveNoise::new(&mut r, 16);
    let _l = OctaveNoise::new(&mut r, 16);
    let _m = OctaveNoise::new(&mut r, 8);
    let _n = OctaveNoise::new(&mut r, 4);
    let _o = OctaveNoise::new(&mut r, 4);
    let a = OctaveNoise::new(&mut r, 10);
    let b = OctaveNoise::new(&mut r, 16);
    let _c = OctaveNoise::new(&mut r, 8);
    let mut g = vec![0.0f64; 25];
    let mut h = vec![0.0f64; 25];
    a.fill_2d(&mut g, 0,0,5,5, 1.121,1.121,0.5);
    b.fill_2d(&mut h, 0,0,5,5, 200.0,200.0,0.5);
    let gref = [-190.51088357307793,-190.27978846263315,-190.48886572911283,-191.10643372441763,-190.3601123690086,-186.25612508946847,-185.6178784804008,-186.38254924247948,-187.57071575104231,-187.262169910555];
    let href = [6866.580054172305,6631.5232598027715,6352.990427336995,6458.759766646554,6882.641450466957,6978.8960709165385,7047.737135233277,6970.207914877496,7018.299990193307,7040.956064691483];
    for i in 0..10 { let d=(g[i]-gref[i]).abs(); assert!(d<1e-4, "g{i} got {} expected {} diff {d}", g[i], gref[i]); }
    for i in 0..10 { let d=(h[i]-href[i]).abs(); assert!(d<1e-4, "h{i} got {} expected {} diff {d}", h[i], href[i]); }
    // hash check
    let mut bg:i64=0; let mut bh:i64=0;
    for i in 0..25 { bg = bg.wrapping_mul(31).wrapping_add(g[i].to_bits() as i64); bh = bh.wrapping_mul(31).wrapping_add(h[i].to_bits() as i64); }
    assert_eq!(bg, -7792593118839386146i64);
    assert_eq!(bh, 8436647658641740043i64);
}

#[test]
fn yf_density_3d_fills_match_reference() {
    use melon_core::java_random::JavaRandom;
    use melon_core::noise::OctaveNoise;
    let mut r = JavaRandom::new(12345);
    let k = OctaveNoise::new(&mut r, 16);
    let l = OctaveNoise::new(&mut r, 16);
    let m = OctaveNoise::new(&mut r, 8);
    let _n = OctaveNoise::new(&mut r, 4);
    let _o = OctaveNoise::new(&mut r, 4);
    let _a = OctaveNoise::new(&mut r, 10);
    let _b = OctaveNoise::new(&mut r, 16);
    let _c = OctaveNoise::new(&mut r, 8);
    let size = 5*17*5;
    let mut d = vec![0.0f64; size];
    let mut e = vec![0.0f64; size];
    let mut f = vec![0.0f64; size];
    let d8=684.412f64; let d10=684.412f64;
    m.fill_3d(&mut d, 0.0,0.0,0.0, 5,17,5, d8/80.0, d10/160.0, d8/80.0);
    k.fill_3d(&mut e, 0.0,0.0,0.0, 5,17,5, d8, d10, d8);
    l.fill_3d(&mut f, 0.0,0.0,0.0, 5,17,5, d8, d10, d8);
    let dref = [-10.145087638907153,-20.36944372414917,-34.86164961276514,-33.744487123472,-52.54656668061344,-59.9393904738214,-78.36382379391989,-66.53183643392678,-73.50393423901241,-71.59612319670727];
    let eref = [15691.061439879351,16504.798315887732,16223.188329176723,19071.867075391016,19265.730177475307,19903.35342800996,19381.683838511366,20772.64485043255,19442.522664332675,22256.463432401375];
    let fref = [-512.0600209561062,1888.222339744414,1160.1595364417308,2442.5791736609835,1829.0088647264256,5881.4999269756345,5230.245934691464,7731.925133329745,9929.595862966338,10222.0234700122];
    for i in 0..10 { let dd=(d[i]-dref[i]).abs(); assert!(dd<1e-4, "d{i} got {} exp {} diff {dd}", d[i], dref[i]); }
    for i in 0..10 { let dd=(e[i]-eref[i]).abs(); assert!(dd<1e-4, "e{i} got {} exp {} diff {dd}", e[i], eref[i]); }
    for i in 0..10 { let dd=(f[i]-fref[i]).abs(); assert!(dd<1e-4, "f{i} got {} exp {} diff {dd}", f[i], fref[i]); }
    let mut bd:i64=0; let mut be:i64=0; let mut bf2:i64=0;
    for i in 0..size { bd=bd.wrapping_mul(31).wrapping_add(d[i].to_bits() as i64); be=be.wrapping_mul(31).wrapping_add(e[i].to_bits() as i64); bf2=bf2.wrapping_mul(31).wrapping_add(f[i].to_bits() as i64); }
    assert_eq!(bd, -8023349421385281606i64);
    assert_eq!(be, 7724283432939723444i64);
    assert_eq!(bf2, -790354567015802431i64);
}

#[test]
fn ug_2d_fill_matches_real_jar() {
    use melon_core::java_random::JavaRandom;
    use melon_core::noise::OctaveSimplexNoise;
    let mut r = JavaRandom::new(12345i64.wrapping_mul(9871));
    let e = OctaveSimplexNoise::new(&mut r, 4);
    let mut a = vec![0.0f64; 25];
    e.fill_2d(&mut a, 0.0,0.0,5,5, 0.02500000037252903, 0.02500000037252903, 0.25);
    let refs = [0.8812710419662733,0.8749238963807826,0.8682507435254943,0.8615502118974232,0.8550981607408106,0.8457082428662746,0.8387417659078313,0.8314493071566955,0.8241505041619785,0.8171419089394358];
    for i in 0..10 { let d=(a[i]-refs[i]).abs(); assert!(d<1e-6, "a{i} got {} exp {} diff {d}", a[i], refs[i]); }
    let mut h:i64=0; for i in 0..25 { h=h.wrapping_mul(31).wrapping_add(a[i].to_bits() as i64); }
    assert_eq!(h, -8479398478458545802i64);
}

#[test]
fn xv_temperature_reference_seed_12345() {
    let bs = melon_core::worldgen::BiomeSource::new(12345);
    let t = bs.get_temperatures(0, 0, 16, 16);
    let refs = [0.9717552588792141,0.9720350774810816,0.9720390970660173,0.9714644441457867,0.970509168896168,0.9695298697003424,0.9688454657519258,0.9691534719882036,0.969667851212375,0.9691561791217215];
    for i in 0..10 { let d=(t[i]-refs[i]).abs(); assert!(d<1e-9, "t{i} got {} exp {} diff {d}", t[i], refs[i]); }
    assert!((t[255]-0.9422750960366048).abs() < 1e-9);
    let mut h:i64=0; for v in &t { h=h.wrapping_mul(31).wrapping_add(v.to_bits() as i64); }
    assert_eq!(h, 303456976401926490i64);
}

#[test]
fn basic_lighting_sets_sky_and_torch_light() {
    // Torches light up through the world's light queue, which needs the chunks around.
    let mut w = melon_core::world::World::new();
    for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
        let mut c = melon_core::world::Chunk::new(x, z);
        for x in 0..16 { for z in 0..16 { c.set_block_id(x, 4, z, 1).unwrap(); } }
        c.init_sky_light();
        w.put_chunk(c);
    }
    w.set_block_raw(5, 5, 5, 50, 0);
    w.finish_lighting();
    assert_eq!(w.sky_light(0, 10, 0), 15);
    assert_eq!(w.block_light(5, 5, 5), 14);
    assert_eq!(w.block_light(5, 6, 5), 13);
    assert_eq!(w.block_light(-2, 5, 5), 7);
}

#[test]
fn kd_biome_lookup_bytecode_cases() {
    use melon_core::worldgen::{biome_from_climate, BetaBiome};
    // Jar-grounded expectations from Beta 1.7.3 kd.a(float,float) (bytecode-verified via jar harness).
    assert_eq!(biome_from_climate(0.05, 0.5), BetaBiome::Tundra);      // k
    assert_eq!(biome_from_climate(0.5, 0.1), BetaBiome::Savanna);       // e
    assert_eq!(biome_from_climate(0.96, 0.1), BetaBiome::Desert);       // h
    assert_eq!(biome_from_climate(0.6, 0.9), BetaBiome::Swampland);     // b
    assert_eq!(biome_from_climate(0.4, 0.9), BetaBiome::Taiga);         // g
    assert_eq!(biome_from_climate(0.8, 0.4), BetaBiome::Shrubland);     // f
    assert_eq!(biome_from_climate(0.8, 0.6), BetaBiome::Forest);        // d
    assert_eq!(biome_from_climate(0.98, 0.4), BetaBiome::Plains);       // i
    assert_eq!(biome_from_climate(0.98, 0.6), BetaBiome::SeasonalForest); // c
    assert_eq!(biome_from_climate(0.98, 0.95), BetaBiome::Rainforest);  // a
}
