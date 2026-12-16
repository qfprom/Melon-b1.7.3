use melon_core::worldgen::BetaTerrainGenerator;

fn approx(a: f64, b: f64) {
    let d = (a-b).abs();
    assert!(d < 1e-4, "expected {b}, got {a}, diff {d}");
}

/// Reference extracted from real Beta 1.7.3 jar (yf.a(double[],int,int,int,int,int,int))
/// via reflection harness with FakeWorld/FakeXv (const temp=0.5, humidity=0.5), seed=12345.
/// Args: x=0, y=0, z=0, xSize=5, ySize=17, zSize=5
#[test]
fn yf_density_field_reference_seed_12345() {
    let mut gen = BetaTerrainGenerator::new(12345);
    let temps = [0.5f64; 256];
    let hums = [0.5f64; 256];
    let arr = gen.generate_density(0, 0, 0, 5, 17, 5, &temps, &hums);
    assert_eq!(arr.len(), 425);
    approx(arr[0], 750.1473871350039);
    approx(arr[1], 670.0258832726362);
    approx(arr[2], 587.7650300690195);
    approx(arr[3], 511.61802204689775);
    approx(arr[4], 430.2858272198345);
    approx(arr[5], 349.8203514327134);
    approx(arr[6], 267.09063181740237);
    approx(arr[7], 188.0965188454893);
    approx(arr[8], 103.78779025244135);
    approx(arr[9], 39.49547501024518);
    approx(arr[100], -37.90625266658205);
    approx(arr[200], -55.45421031391483);
    approx(arr[424], -10.0);
    // Java hash: bits = bits*31 + Double.doubleToLongBits(v)
    let mut bits: i64 = 0;
    for v in &arr {
        let b = v.to_bits() as i64;
        bits = bits.wrapping_mul(31).wrapping_add(b);
    }
    eprintln!("density_hash={bits} (reference -4933882312571535651)");
    assert_eq!(bits, -4933882312571535651i64);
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
    eprintln!("ghash={bg} (ref -7792593118839386146)");
    eprintln!("hhash={bh} (ref 8436647658641740043)");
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
    eprintln!("dhash={bd} (ref -8023349421385281606)");
    eprintln!("ehash={be} (ref 7724283432939723444)");
    eprintln!("fhash={bf2} (ref -790354567015802431)");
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
    eprintln!("ahash={h} (ref -8479398478458545802)");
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
    eprintln!("thash={h} (ref 303456976401926490)");
    assert_eq!(h, 303456976401926490i64);
}

#[test]
fn biome_source_sample_chunk_returns_real_temps_and_biome_blocks() {
    let bs = melon_core::worldgen::BiomeSource::new(12345);
    let (temps, hums, top, fill) = bs.sample_chunk(0, 0);
    // temps are real xv-mapped values (not constant placeholder)
    assert!(temps.iter().any(|&v| (v - 0.5).abs() > 0.01));
    assert!(hums.iter().all(|&v| v >= 0.0 && v <= 1.0));
    // biome-selected top/filler should be grass/dirt or sand/sand
    assert!(top.iter().all(|&v| v == 2 || v == 12));
    assert!(fill.iter().all(|&v| v == 3 || v == 12));
}

#[test]
fn dungeon_generator_runs_deterministically() {
    // Simplified er, not parity.
    let mut a = vec![1u8; 16*128*16];
    let mut b = vec![1u8; 16*128*16];
    let mut ma = vec![0u8; 16*128*16];
    let mut mb = vec![0u8; 16*128*16];
    let mut r1 = melon_core::java_random::JavaRandom::new(1);
    let mut r2 = melon_core::java_random::JavaRandom::new(1);
    let ok1 = melon_core::populate::generate_dungeon(&mut a, &mut ma, &mut r1, 8, 32, 8);
    let ok2 = melon_core::populate::generate_dungeon(&mut b, &mut mb, &mut r2, 8, 32, 8);
    assert_eq!(ok1, ok2);
    assert_eq!(a,b);
}

#[test]
fn reeds_generator_places_sugar_cane_near_water() {
    // ir/WorldGenReed mapped (chunk-bounded). Needs adjacent water at y-1.
    let mut blocks = vec![0u8; 16*128*16];
    let mut metas = vec![0u8; 16*128*16];
    // y=3 ground, y=4 air; water at y=3 next to air spots so by=4 can place.
    for x in 0..16 { for z in 0..16 {
        blocks[((z*16+x)*128+3) as usize]=3;
        blocks[((z*16+x)*128+2) as usize]=3;
    }}
    for z in 1..15 { blocks[((z*16+8)*128+3) as usize]=9; } // water line at y=3
    let mut r1 = melon_core::java_random::JavaRandom::new(2);
    let mut r2 = melon_core::java_random::JavaRandom::new(2);
    let mut b2 = blocks.clone();
    let mut m2 = metas.clone();
    melon_core::populate::generate_reeds(&mut blocks, &mut metas, &mut r1, 8, 4, 8);
    melon_core::populate::generate_reeds(&mut b2, &mut m2, &mut r2, 8, 4, 8);
    assert_eq!(blocks,b2);
    assert_eq!(metas,m2);
    let canes = blocks.iter().filter(|&&v| v==83).count();
    assert!(canes > 0, "expected reeds placed");
}

#[test]
fn tree_generator_places_logs_and_leaves_deterministically() {
    // yh normal tree, simplified chunk-bounded. NOT real-jar parity validated.
    let mut a = vec![0u8; 16*128*16];
    let mut b = vec![0u8; 16*128*16];
    let mut ma = vec![0u8; 16*128*16];
    let mut mb = vec![0u8; 16*128*16];
    for x in 0..16 { for z in 0..16 { for y in 0..=4 { let i=((z*16+x)*128+y) as usize; a[i]=if y==4{2}else if y==0{7}else{3}; b[i]=a[i]; } } }
    let mut r1 = melon_core::java_random::JavaRandom::new(123);
    let mut r2 = melon_core::java_random::JavaRandom::new(123);
    let ok1 = melon_core::populate::generate_tree(&mut a, &mut ma, &mut r1, 8, 5, 8);
    let ok2 = melon_core::populate::generate_tree(&mut b, &mut mb, &mut r2, 8, 5, 8);
    assert_eq!(ok1, ok2);
    assert_eq!(a,b);
    assert_eq!(ma,mb);
    let logs = a.iter().filter(|&&v| v==17).count();
    let leaves = a.iter().filter(|&&v| v==18).count();
    assert!(logs > 0 && leaves > 0);
}

#[test]
fn tall_grass_writes_meta() {
    let mut blocks = vec![0u8; 16*128*16];
    let mut metas = vec![0u8; 16*128*16];
    // ground
    for x in 0..16 { for z in 0..16 { let i=((z*16+x)*128+4) as usize; blocks[i]=2; } }
    let mut rand = melon_core::java_random::JavaRandom::new(42);
    melon_core::populate::generate_tall_grass(&mut blocks, &mut metas, &mut rand, 31, 2, 8, 5, 8);
    let mut found = 0;
    for i in 0..blocks.len() { if blocks[i]==31 { assert_eq!(metas[i],2); found+=1; } }
    assert!(found > 0, "expected some tall grass placed");
}

#[test]
fn populate_chunk_is_deterministic() {
    let mut a = vec![1u8; 16*128*16];
    let mut b = vec![1u8; 16*128*16];
    let mut ma = vec![0u8; 16*128*16];
    let mut mb = vec![0u8; 16*128*16];
    let mut r1 = melon_core::java_random::JavaRandom::new(12345);
    let mut r2 = melon_core::java_random::JavaRandom::new(12345);
    let temps=[0.5f64;256];
    melon_core::populate::populate_chunk(&mut a, &mut ma, &mut r1, 0, 0, melon_core::worldgen::BetaBiome::Plains, 0.0, &temps);
    melon_core::populate::populate_chunk(&mut b, &mut mb, &mut r2, 0, 0, melon_core::worldgen::BetaBiome::Plains, 0.0, &temps);
    assert_eq!(a,b);
    assert_eq!(ma,mb);
}

#[test]
fn ore_population_runs_deterministically() {
    // counts/ranges mapped from yf; minable shape simplified (NOT parity)
    let mut a = vec![1u8; 16*128*16];
    let mut b = vec![1u8; 16*128*16];
    let mut ma = vec![0u8; 16*128*16];
    let mut mb = vec![0u8; 16*128*16];
    let mut r1 = melon_core::java_random::JavaRandom::new(12345);
    let mut r2 = melon_core::java_random::JavaRandom::new(12345);
    melon_core::populate::populate_ores(&mut a, &mut ma, &mut r1, 0, 0);
    melon_core::populate::populate_ores(&mut b, &mut mb, &mut r2, 0, 0);
    assert_eq!(a,b);
    assert_eq!(ma,mb);
    let ores = a.iter().filter(|&&v| matches!(v,3|13|16|15|14|73|56|21)).count();
    eprintln!("ore_blocks={ores}");
    assert!(ores > 0);
}

#[test]
fn basic_lighting_sets_sky_and_torch_light() {
    let mut c = melon_core::world::Chunk::new(0,0);
    c.generate_flat().unwrap();
    c.set_block_id(5,5,5,50).unwrap(); // torch
    c.recalc_basic_lighting().unwrap();
    assert_eq!(c.get_sky_light(0,10,0).unwrap(), 15);
    assert!(c.get_block_light(5,5,5).unwrap() >= 14);
    assert!(c.get_block_light(5,6,5).unwrap() >= 13);
}

#[test]
fn cave_carver_runs_deterministically() {
    // Not parity-validated; structure mapped from fv/sq main method, inner carve simplified.
    let mut a = vec![1u8; 16*128*16];
    let mut b = vec![1u8; 16*128*16];
    let mut c1 = melon_core::caves::MapGenCaves::new();
    let mut c2 = melon_core::caves::MapGenCaves::new();
    c1.generate(12345, 0, 0, &mut a);
    c2.generate(12345, 0, 0, &mut b);
    assert_eq!(a, b);
    // with this simplified carve some blocks may be removed depending on seed/position
    let carved = a.iter().filter(|&&v| v == 0).count();
    eprintln!("carved_air={carved}");
}

#[test]
fn kd_biome_lookup_bytecode_cases() {
    use melon_core::worldgen::{biome_from_climate, BetaBiome};
    // Jar-grounded expectations from Beta 1.7.3 kd.a(temp,hum) table.
    assert_eq!(biome_from_climate(0.05, 0.5), BetaBiome::Tundra);
    assert_eq!(biome_from_climate(0.5, 0.1), BetaBiome::Tundra);
    assert_eq!(biome_from_climate(0.96, 0.1), BetaBiome::Desert);
    assert_eq!(biome_from_climate(0.6, 0.9), BetaBiome::Shrubland);
    assert_eq!(biome_from_climate(0.4, 0.9), BetaBiome::Tundra);
    assert_eq!(biome_from_climate(0.8, 0.4), BetaBiome::Shrubland);
    assert_eq!(biome_from_climate(0.8, 0.6), BetaBiome::Forest);
    assert_eq!(biome_from_climate(0.98, 0.4), BetaBiome::Forest);
    assert_eq!(biome_from_climate(0.98, 0.6), BetaBiome::Forest);
    assert_eq!(biome_from_climate(0.98, 0.95), BetaBiome::Forest);
}

#[test]
fn shape_jar_parity_seed_3365863294776449022_chunk0() {
    // Jar-grounded via reflection harness (YfShapeReal with fd/xa/xv shim): seed=3365863294776449022 cx=0 cz=0
    // Java shape:  hash8=876313e792d6877f nonair=18375 stone=18375 water=0
    // Java surface (with b()-equivalent Random seed reset): hash8=108dad68e823f1dd stone=17010 grass=256 dirt=342 sand=0 gravel=0
    let seed=3365863294776449022i64;
    let bs = melon_core::worldgen::BiomeSource::new(seed);
    let (temps, hums, top, fill) = bs.sample_chunk(0,0);
    let mut g = melon_core::worldgen::BetaTerrainGenerator::new(seed);
    let shape = g.generate_shape(0,0,&temps,&hums);
    let nonair = shape.iter().filter(|&&b| b!=0).count();
    let stone = shape.iter().filter(|&&b| b==1).count();
    let water = shape.iter().filter(|&&b| b==9).count();
    assert_eq!(nonair, 18375);
    assert_eq!(stone, 18375);
    assert_eq!(water, 0);
    let mut surf = shape.clone();
    g.generate_surface(0,0,&mut surf, &top, &fill);
    let stone2 = surf.iter().filter(|&&b| b==1).count();
    let grass = surf.iter().filter(|&&b| b==2).count();
    let dirt = surf.iter().filter(|&&b| b==3).count();
    let sand = surf.iter().filter(|&&b| b==12).count();
    let gravel = surf.iter().filter(|&&b| b==13).count();
    assert_eq!(stone2, 17010);
    assert_eq!(grass, 256);
    assert_eq!(dirt, 342);
    assert_eq!(sand, 0);
    assert_eq!(gravel, 0);
}

#[test]
#[test]
#[test]
#[test]
#[test]
#[test]
#[test]
#[test]
fn shape_jar_parity_seed_3365863294776449022_chunk10_10() {
    // Jar-grounded via YfShapeDump reflection harness (seed=3365863294776449022, cx=10, cz=10)
    // Java shape: hash8=beb96071e70c58af stone=16615
    let seed=3365863294776449022i64;
    let bs = melon_core::worldgen::BiomeSource::new(seed);
    let (temps, hums, _top, _fill) = bs.sample_chunk(10,10);
    let mut g = melon_core::worldgen::BetaTerrainGenerator::new(seed);
    let shape = g.generate_shape(10,10,&temps,&hums);
    let stone = shape.iter().filter(|&&b| b==1).count();
    assert_eq!(stone, 16615);
    // FNV-1a 64 over jar-exact shape bytes
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in &shape { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    assert_eq!(h, 0x7056eeff6925e161);
}

#[test]
fn density_jar_parity_seed_3365863294776449022_chunk0() {
    // Jar-grounded via reflection harness (YfDensReal with fd/xa/xv shim): seed=3365863294776449022 cx=0 cz=0
    // density args (cx*4,0,cz*4,5,17,5), temps/hums filled by xv.a(kd[],...) for 16x16 at cx*16,cz*16.
    // Java output: len=425 hash8=3f7cd59ac14cb935 v0=783.6813830963931 v1=666.9809376941707 vlast=-10.0
    let seed=3365863294776449022i64;
    let bs = melon_core::worldgen::BiomeSource::new(seed);
    let (temps, hums, _top, _fill) = bs.sample_chunk(0,0);
    let mut g = melon_core::worldgen::BetaTerrainGenerator::new(seed);
    let out = g.generate_density(0,0,0,5,17,5,&temps,&hums);
    assert_eq!(out.len(), 425);
    assert!((out[0] - 783.6813830963931).abs() < 1e-9);
    assert!((out[1] - 666.9809376941707).abs() < 1e-9);
    assert!((out[out.len()-1] - (-10.0)).abs() < 1e-9);
}
fn kd_biome_matches_jar_for_known_seed_points() {
    // Jar-grounded via xv+kd reflection (see session harness): seed 3365863294776449022.
    use melon_core::worldgen::{biome_from_climate, BiomeSource, BetaBiome};
    let seed = 3365863294776449022i64;
    let bs = BiomeSource::new(seed);
    // chunk (15,15), base 240,240 sample point base+16 => 256,256
    let t = bs.get_temperatures(256,256,1,1)[0];
    let h = bs.get_humidities(256,256,1,1)[0];
    // Values match jar xv+kd reflection for this seed/point (chunk 15,15 biome sample point).
    assert!((t - 0.2519763471640527).abs() < 1e-4);
    assert!((h - 0.17084242979777792).abs() < 1e-4);
    assert_eq!(biome_from_climate(t as f32, h as f32), BetaBiome::Tundra);
    // chunk (0,0), base+16 => 16,16
    let t0 = bs.get_temperatures(16,16,1,1)[0];
    let h0 = bs.get_humidities(16,16,1,1)[0];
    let b0 = biome_from_climate(t0 as f32, h0 as f32);
    assert_eq!(b0, BetaBiome::Shrubland); // jar-table result for this point
}

#[test]
fn yf_surface_pass_produces_grass_dirt_bedrock() {
    let mut gen = melon_core::worldgen::BetaTerrainGenerator::new(12345);
    let temps = [0.5f64; 256];
    let hums = [0.5f64; 256];
    let mut blocks = gen.generate_shape(0, 0, &temps, &hums);
    let top = [2u8; 256];
    let fill = [3u8; 256];
    gen.generate_surface(0, 0, &mut blocks, &top, &fill);
    let bedrock = blocks.iter().filter(|&&v| v == 7).count();
    let grass = blocks.iter().filter(|&&v| v == 2).count();
    let dirt = blocks.iter().filter(|&&v| v == 3).count();
    let stone = blocks.iter().filter(|&&v| v == 1).count();
    eprintln!("bedrock={bedrock} grass={grass} dirt={dirt} stone={stone}");
    assert!(bedrock > 0);
    assert!(grass > 0);
    assert!(dirt > 0);
    assert!(stone > 0);
}

#[test]
fn yf_shape_generation_is_deterministic() {
    let mut gen = melon_core::worldgen::BetaTerrainGenerator::new(12345);
    let temps = [0.5f64; 256];
    let hums = [0.5f64; 256];
    let a = gen.generate_shape(0, 0, &temps, &hums);
    let mut gen2 = melon_core::worldgen::BetaTerrainGenerator::new(12345);
    let b = gen2.generate_shape(0, 0, &temps, &hums);
    assert_eq!(a, b);
    assert_eq!(a.len(), 16*128*16);
    let stone = a.iter().filter(|&&v| v == 1).count();
    let air = a.iter().filter(|&&v| v == 0).count();
    assert!(stone > 0);
    assert!(air > 0);
    eprintln!("stone={stone} air={air}");
}
