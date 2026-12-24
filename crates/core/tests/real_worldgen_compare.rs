
use melon_core::nbt::{self, NbtTag};
use melon_core::region::RegionFile;
use melon_core::save::LoadedChunk;


fn gen_chunk_blocks(seed:i64, cx:i32, cz:i32) -> Vec<u8> {
    use melon_core::worldgen::{BetaTerrainGenerator, BiomeSource, biome_from_climate};
    use melon_core::caves::MapGenCaves;
    use melon_core::java_random::JavaRandom;
    use melon_core::world::{World, Chunk};
    // world-aware generation: terrain+caves for 3x3, then populate center chunk with cross-chunk features
    let mut world = World::new();
    for dx in -1..=1 { for dz in -1..=1 {
        let x = cx+dx; let z = cz+dz;
        let biome_source = BiomeSource::new(seed);
        let (temps, hums, top, fill) = biome_source.sample_chunk(x,z);
        let mut terrain = BetaTerrainGenerator::new(seed);
        let mut blocks = terrain.generate_shape(x,z,&temps,&hums);
        let mut caves = MapGenCaves::new();
        caves.generate(seed,x,z,&mut blocks);
        terrain.generate_surface(x,z,&mut blocks,&top,&fill);
        let mut chunk = Chunk::new(x,z);
        chunk.blocks = blocks;
        world.chunks.insert((x,z), chunk);
    }}
    // populate center chunk only (neighbors present for cross-chunk placement)
    let biome_source = BiomeSource::new(seed);
    let (temps, _hums, _top, _fill) = biome_source.sample_chunk(cx,cz);
    let mut terrain = BetaTerrainGenerator::new(seed);
    let mut rand = JavaRandom::new(seed);
    let r1 = (rand.next_long() / 2) * 2 + 1;
    let r2 = (rand.next_long() / 2) * 2 + 1;
    rand.set_seed(((cx as i64).wrapping_mul(r1)).wrapping_add((cz as i64).wrapping_mul(r2)) ^ seed);
    // yf populate biome: p.a().a(baseX+16, baseZ+16)
    let bt = biome_source.get_temperatures(cx * 16 + 16, cz * 16 + 16, 1, 1);
    let bh = biome_source.get_humidities(cx * 16 + 16, cz * 16 + 16, 1, 1);
    let biome = biome_from_climate(bt[0] as f32, bh[0] as f32);
    // yf snow pass temps sampled at (baseX+8, baseZ+8, 16,16)
    let snow_t = biome_source.get_temperatures(cx * 16 + 8, cz * 16 + 8, 16, 16);
    let mut snow_temps = [0.5f64; 256];
    snow_temps.copy_from_slice(&snow_t);
    // yf: c.a(base_x*0.5, base_z*0.5), base_x = cx*16
    melon_core::populate::populate_chunk_world(&mut world, cx, cz, &mut rand, biome, terrain.tree_density_noise((cx * 16) as f64 * 0.5, (cz * 16) as f64 * 0.5), &snow_temps);
    world.chunks[&(cx,cz)].blocks.clone()
}

#[test]
#[ignore]
fn compare_generated_chunks_to_real_beta_world() {
    let base = r"C:\Users\liqui\AppData\Roaming\PrismLauncher\instances\b1.7.3\minecraft\saves\New World";
    // read level.dat seed
    let level_bytes = std::fs::read(format!(r"{base}\level.dat")).unwrap();
    let level = nbt::read_gzip(&level_bytes).unwrap();
    let root = level.tag.as_compound().expect("root compound");
    let data = root.get("Data").and_then(|t| t.as_compound()).expect("Data compound");
    let seed = match data.get("RandomSeed").unwrap() { NbtTag::Long(v)=>*v, _=>panic!("seed") };
    eprintln!("seed={seed}");

    // sample chunks from r.0.0.mcr
    let region_path = format!(r"{base}\region\r.0.0.mcr");
    let region = RegionFile::load(std::path::Path::new(&region_path)).unwrap();
    // stage detail for chunk (0,0)
    if let Some(real_tag) = region.read_chunk_nbt(0,0).unwrap() {
        let real = LoadedChunk::from_nbt(real_tag.tag.as_compound().unwrap(), 0, 0).unwrap().unwrap().record;
        use melon_core::worldgen::{BetaTerrainGenerator, BiomeSource, biome_from_climate};
        use melon_core::caves::MapGenCaves;
        use melon_core::java_random::JavaRandom;
        let biome_source = BiomeSource::new(seed);
        let (temps, hums, top, fill) = biome_source.sample_chunk(0,0);
        let mut terrain = BetaTerrainGenerator::new(seed);
        let mut shape_blocks = terrain.generate_shape(0,0,&temps,&hums);
        let shape_nonair = shape_blocks.iter().filter(|&&b| b!=0).count();
        let shape_stone = shape_blocks.iter().filter(|&&b| b==1).count();
        let mut caves_blocks = shape_blocks.clone();
        let mut caves = MapGenCaves::new();
        caves.generate(seed,0,0,&mut caves_blocks);
        let caves_nonair = caves_blocks.iter().filter(|&&b| b!=0).count();
        let caves_stone = caves_blocks.iter().filter(|&&b| b==1).count();
        let mut blocks = caves_blocks.clone();
        terrain.generate_surface(0,0,&mut blocks,&top,&fill);
        let mut pop_blocks = blocks.clone();
        let mut metas = vec![0u8; pop_blocks.len()];
        let mut rand = JavaRandom::new(seed);
        let r1 = (rand.next_long() / 2) * 2 + 1;
        let r2 = (rand.next_long() / 2) * 2 + 1;
        rand.set_seed(((0i64).wrapping_mul(r1)).wrapping_add((0i64).wrapping_mul(r2)) ^ seed);
        let center = 8*16+8;
        let biome = biome_from_climate(temps[center] as f32, hums[center] as f32);
        melon_core::populate::populate_chunk(&mut pop_blocks, &mut metas, &mut rand, 0, 0, biome, terrain.tree_density_noise(0.0,0.0), &temps);
        let pop_nonair = pop_blocks.iter().filter(|&&b| b!=0).count();
        let pop_stone = pop_blocks.iter().filter(|&&b| b==1).count();
        eprintln!("chunk0 stage shape nonair={shape_nonair} stone={shape_stone} caves nonair={caves_nonair} stone={caves_stone} pop nonair={pop_nonair} stone={pop_stone} real_nonair={} real_stone={}", real.blocks.iter().filter(|&&b| b!=0).count(), real.blocks.iter().filter(|&&b| b==1).count());
    }

    let samples = [(0,0),(1,0),(0,1),(2,2),(5,5),(8,8),(15,15),(4,4),(10,10),(12,3)];
    let mut total_same=0usize; let mut total=0usize; let mut total_real_nonair=0usize; let mut total_gen_nonair=0usize;
    let mut found=0usize;
    for (x,z) in samples {
        let Some(real_tag) = region.read_chunk_nbt(x as i32, z as i32).unwrap() else { continue; };
        found+=1;
        let real = LoadedChunk::from_nbt(real_tag.tag.as_compound().unwrap(), x, z).unwrap().unwrap().record;
        let gen = gen_chunk_blocks(seed, real.x, real.z);
        let mut same=0usize; let mut real_nonair=0usize; let mut gen_nonair=0usize;
        let mut mismatch_by_pair: std::collections::BTreeMap<(u8,u8), usize> = std::collections::BTreeMap::new();
        for i in 0..real.blocks.len() {
            if real.blocks[i]==gen[i] { same+=1; }
            else { *mismatch_by_pair.entry((real.blocks[i], gen[i])).or_insert(0)+=1; }
            if real.blocks[i]!=0 { real_nonair+=1; }
            if gen[i]!=0 { gen_nonair+=1; }
        }
        let biome_source_dbg = melon_core::worldgen::BiomeSource::new(seed);
        let bt = biome_source_dbg.get_temperatures(real.x * 16 + 16, real.z * 16 + 16, 1, 1);
        let bh = biome_source_dbg.get_humidities(real.x * 16 + 16, real.z * 16 + 16, 1, 1);
        let biome_dbg = melon_core::worldgen::biome_from_climate(bt[0] as f32, bh[0] as f32);
        eprintln!("chunk ({},{}) match={}/{} real_nonair={} gen_nonair={} biome={:?} temp={:.3} hum={:.3}", real.x, real.z, same, real.blocks.len(), real_nonair, gen_nonair, biome_dbg, bt[0], bh[0]);
        if (real.x,real.z)==(0,0) || (real.x,real.z)==(15,15) {
            let mut pairs: Vec<_> = mismatch_by_pair.into_iter().collect();
            pairs.sort_by(|a,b| b.1.cmp(&a.1));
            for ((r,g),n) in pairs.into_iter().take(10) { eprintln!("  mismatch real={} gen={} count={}", r,g,n); }
        }
        total_same+=same; total+=real.blocks.len(); total_real_nonair+=real_nonair; total_gen_nonair+=gen_nonair;
    }
    eprintln!("TOTAL match={}/{} real_nonair={} gen_nonair={} found={}", total_same,total,total_real_nonair,total_gen_nonair,found);
    assert!(total>0);
}


#[test]
#[ignore]
fn compare_world_trees_cross_chunk() {
    use melon_core::worldgen::{BetaTerrainGenerator, BiomeSource, biome_from_climate};
    use melon_core::caves::MapGenCaves;
    use melon_core::java_random::JavaRandom;
    use melon_core::world::World;
    let base = r"C:\Users\liqui\AppData\Roaming\PrismLauncher\instances\b1.7.3\minecraft\saves\New World";
    let level_bytes = std::fs::read(format!(r"{base}\level.dat")).unwrap();
    let level = nbt::read_gzip(&level_bytes).unwrap();
    let root = level.tag.as_compound().expect("root compound");
    let data = root.get("Data").and_then(|t| t.as_compound()).expect("Data compound");
    let seed = match data.get("RandomSeed").unwrap() { NbtTag::Long(v)=>*v, _=>panic!("seed") };
    let region_path = format!(r"{base}\region\r.0.0.mcr");
    let region = RegionFile::load(std::path::Path::new(&region_path)).unwrap();
    let real_tag = region.read_chunk_nbt(0,0).unwrap().expect("chunk 0,0 present");
    let real = LoadedChunk::from_nbt(real_tag.tag.as_compound().unwrap(), 0, 0).unwrap().unwrap().record;

    let mut world = World::new();
    // terrain for 3x3
    for dx in -1..=1 { for dz in -1..=1 {
        let cx=dx; let cz=dz;
        let biome_source = BiomeSource::new(seed);
        let (temps, hums, top, fill) = biome_source.sample_chunk(cx,cz);
        let mut terrain = BetaTerrainGenerator::new(seed);
        let mut blocks = terrain.generate_shape(cx,cz,&temps,&hums);
        terrain.generate_surface(cx,cz,&mut blocks,&top,&fill);
        let mut caves = MapGenCaves::new();
        caves.generate(seed,cx,cz,&mut blocks);
        let mut chunk = melon_core::world::Chunk::new(cx,cz);
        chunk.blocks = blocks;
        world.chunks.insert((cx,cz), chunk);
        let _=(temps,hums,top,fill,terrain);
    }}
    // populate trees cross-chunk for 3x3 in order
    for dx in -1..=1 { for dz in -1..=1 {
        let cx=dx; let cz=dz;
        let biome_source = BiomeSource::new(seed);
        let (temps, _hums, _top, _fill) = biome_source.sample_chunk(cx,cz);
        let mut rand = JavaRandom::new(seed);
        let r1 = (rand.next_long() / 2) * 2 + 1;
        let r2 = (rand.next_long() / 2) * 2 + 1;
        rand.set_seed(((cx as i64).wrapping_mul(r1)).wrapping_add((cz as i64).wrapping_mul(r2)) ^ seed);
        // yf populate biome: p.a().a(baseX+16, baseZ+16)
        let bt = biome_source.get_temperatures(cx * 16 + 16, cz * 16 + 16, 1, 1);
        let bh = biome_source.get_humidities(cx * 16 + 16, cz * 16 + 16, 1, 1);
        let biome = biome_from_climate(bt[0] as f32, bh[0] as f32);
        let snow_t = biome_source.get_temperatures(cx * 16 + 8, cz * 16 + 8, 16, 16);
        let mut snow_temps = [0.5f64; 256];
        snow_temps.copy_from_slice(&snow_t);
        let terrain = BetaTerrainGenerator::new(seed);
        // yf: c.a(base_x*0.5, base_z*0.5), base_x = cx*16
        melon_core::populate::populate_chunk_world(&mut world, cx, cz, &mut rand, biome, terrain.tree_density_noise((cx * 16) as f64 * 0.5, (cz * 16) as f64 * 0.5), &snow_temps);
    }}
    let gen = &world.chunks[&(0,0)];
    let mut same=0usize; let mut real_nonair=0usize; let mut gen_nonair=0usize;
    let mut mismatch_by_pair: std::collections::BTreeMap<(u8,u8), usize> = std::collections::BTreeMap::new();
    for i in 0..real.blocks.len() {
        if real.blocks[i]==gen.blocks[i] { same+=1; }
        else { *mismatch_by_pair.entry((real.blocks[i], gen.blocks[i])).or_insert(0)+=1; }
        if real.blocks[i]!=0 { real_nonair+=1; }
        if gen.blocks[i]!=0 { gen_nonair+=1; }
    }
    eprintln!("crosschunk_trees_only match={}/{} real_nonair={} gen_nonair={}", same, real.blocks.len(), real_nonair, gen_nonair);
    let mut pairs: Vec<_> = mismatch_by_pair.into_iter().collect();
    pairs.sort_by(|a,b| b.1.cmp(&a.1));
    for ((r,g),n) in pairs.into_iter().take(15) { eprintln!("  mismatch real={} gen={} count={}", r,g,n); }
    assert_eq!(real.x,0);
}
