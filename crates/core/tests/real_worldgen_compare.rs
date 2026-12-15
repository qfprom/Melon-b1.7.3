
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

    let mut gen = Chunk::new(0,0);
    gen.generate_beta_shape(seed).unwrap();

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

    // Evidence harness, not parity assertion.
    assert_eq!(real.x, 0);
    assert_eq!(gen.x, 0);
}
