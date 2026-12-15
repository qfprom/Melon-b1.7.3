
use melon_core::nbt::{self, NbtTag};
use melon_core::region::RegionFile;
use melon_core::world::Chunk;

fn fnv1a64(bytes: &[u8]) -> i64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    h as i64
}

#[test]
#[ignore]
fn compare_generated_chunk0_to_real_beta_world() {
    let base = r"C:\Users\liqui\AppData\Roaming\PrismLauncher\instances\b1.7.3\minecraft\saves\New World";
    // read level.dat seed
    let level_bytes = std::fs::read(format!(r"{base}\level.dat")).unwrap();
    let level = nbt::read_gzip(&level_bytes).unwrap();
    let root = level.tag.as_compound().expect("root compound");
    let data = root.get("Data").and_then(|t| t.as_compound()).expect("Data compound");
    let seed = match data.get("RandomSeed").unwrap() { NbtTag::Long(v)=>*v, _=>panic!("seed") };
    eprintln!("seed={seed}");

    // read real chunk (0,0)
    let region_path = format!(r"{base}\region\r.0.0.mcr");
    let region = RegionFile::load(std::path::Path::new(&region_path)).unwrap();
    let real_tag = region.read_chunk_nbt(0,0).unwrap().expect("chunk 0,0 present");
    let real = Chunk::from_nbt(&real_tag).unwrap();

    // stage-by-stage generation for diagnosis
    use melon_core::worldgen::{BetaTerrainGenerator, BiomeSource, biome_from_climate};
    use melon_core::caves::MapGenCaves;
    use melon_core::java_random::JavaRandom;
    let biome_source = BiomeSource::new(seed);
    let (temps, hums, top, fill) = biome_source.sample_chunk(0,0);
    let mut terrain = BetaTerrainGenerator::new(seed);
    let mut blocks = terrain.generate_shape(0,0,&temps,&hums);
    terrain.generate_surface(0,0,&mut blocks,&top,&fill);
    let shape_nonair = blocks.iter().filter(|&&b| b!=0).count();
    let shape_stone = blocks.iter().filter(|&&b| b==1).count();

    let mut caves_blocks = blocks.clone();
    let mut caves = MapGenCaves::new();
    caves.generate(seed,0,0,&mut caves_blocks);
    let caves_nonair = caves_blocks.iter().filter(|&&b| b!=0).count();
    let caves_stone = caves_blocks.iter().filter(|&&b| b==1).count();

    let mut pop_blocks = caves_blocks.clone();
    let mut metas = vec![0u8; pop_blocks.len()];
    let mut rand = JavaRandom::new(seed);
    let r1 = (rand.next_long() / 2) * 2 + 1;
    let r2 = (rand.next_long() / 2) * 2 + 1;
    rand.set_seed(((0i64).wrapping_mul(r1)).wrapping_add((0i64).wrapping_mul(r2)) ^ seed);
    let center = 8*16+8;
    let biome = biome_from_climate(temps[center] as f32, hums[center] as f32);
    melon_core::populate::populate_chunk(&mut pop_blocks, &mut metas, &mut rand, 0, 0, biome);
    let pop_nonair = pop_blocks.iter().filter(|&&b| b!=0).count();
    let pop_stone = pop_blocks.iter().filter(|&&b| b==1).count();
    let pop_lava = pop_blocks.iter().filter(|&&b| b==10 || b==11).count();
    let pop_water = pop_blocks.iter().filter(|&&b| b==8 || b==9).count();

    eprintln!("stage shape:  nonair={shape_nonair} stone={shape_stone}");
    eprintln!("stage caves:  nonair={caves_nonair} stone={caves_stone}");
    eprintln!("stage pop:    nonair={pop_nonair} stone={pop_stone} lava={pop_lava} water={pop_water}");

    let mut gen = Chunk::new(0,0);
    gen.blocks = pop_blocks;

    let real_hash = fnv1a64(&real.blocks);
    let gen_hash = fnv1a64(&gen.blocks);
    eprintln!("real_hash={real_hash} gen_hash={gen_hash}");
    let mut same = 0usize;
    for i in 0..real.blocks.len() { if real.blocks[i]==gen.blocks[i] { same+=1; } }
    eprintln!("matching_blocks={same}/{}", real.blocks.len());

    // basic distribution evidence
    let mut real_nonair = 0usize; let mut gen_nonair = 0usize;
    for i in 0..real.blocks.len() { if real.blocks[i]!=0 { real_nonair+=1; } if gen.blocks[i]!=0 { gen_nonair+=1; } }
    eprintln!("real_nonair={real_nonair} gen_nonair={gen_nonair}");

    // block id distribution (top differences)
    let mut rc = [0u32;256];
    let mut gc = [0u32;256];
    for &b in &real.blocks { rc[b as usize]+=1; }
    for &b in &gen.blocks { gc[b as usize]+=1; }
    let mut diffs: Vec<(u8,i32,u32,u32)> = Vec::new();
    for i in 0..256 { let d = gc[i] as i32 - rc[i] as i32; if d!=0 { diffs.push((i as u8,d,rc[i],gc[i])); } }
    diffs.sort_by_key(|x| -x.1.abs());
    for (id,d,r,gc2) in diffs.into_iter().take(20) { eprintln!("id={id} diff={d} real={r} gen={gc2}"); }

    // Evidence harness, not parity assertion.
    assert_eq!(real.x, 0);
    assert_eq!(gen.x, 0);
}
