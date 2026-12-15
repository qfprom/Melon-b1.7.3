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
fn biome_source_placeholder_returns_plains_defaults() {
    let bs = melon_core::worldgen::BiomeSource::new(12345);
    let (temps, hums, top, fill) = bs.sample_chunk(0, 0);
    assert!(temps.iter().all(|&v| (v - 0.5).abs() < 1e-9));
    assert!(hums.iter().all(|&v| (v - 0.5).abs() < 1e-9));
    assert!(top.iter().all(|&v| v == 2));
    assert!(fill.iter().all(|&v| v == 3));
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
