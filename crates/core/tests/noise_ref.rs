use melon_core::noise::{PerlinNoise, OctaveNoise};
use melon_core::java_random::JavaRandom;

fn approx(a: f64, b: f64) {
    let d = (a-b).abs();
    assert!(d < 1e-10, "expected {b}, got {a}, diff {d}");
}

#[test]
fn perlin_matches_beta_reference() {
    let mut r = JavaRandom::new(12345);
    let p = PerlinNoise::new(&mut r);
    approx(p.noise3(1.0, 2.0, 3.0), 0.08926212213486169);
    approx(p.noise3(-10.5, 0.0, 10.5), -0.32631134024733743);
    approx(p.noise3(100.25, 64.0, -200.75), 0.10535255860843468);
}

#[test]
fn octave_noise2_matches_beta_reference() {
    let mut r = JavaRandom::new(12345);
    let o = OctaveNoise::new(&mut r, 4);
    approx(o.noise2(10.0, 20.0), -1.7673914000709412);
    approx(o.noise2(-5.5, 3.25), -2.0992025780658365);
}

#[test]
fn octave_fill3d_matches_beta_reference() {
    let mut r = JavaRandom::new(12345);
    let o = OctaveNoise::new(&mut r, 4);
    let mut out = [0.0f64; 8];
    o.fill_3d(&mut out, 0.0,0.0,0.0, 2,2,2, 1.0,1.0,1.0);
    let expected = [2.6249606018521616,3.6699898776657944,0.4285180270718258,1.4374215980986271,3.324573995639488,4.309282221974013,1.2804056807228972,2.5325354381988987];
    for (i,(a,b)) in out.iter().zip(expected.iter()).enumerate() { assert!((a-b).abs()<1e-10, "idx {i} got {a} expected {b}"); }
}

#[test]
fn octave_fill2d_matches_beta_reference() {
    let mut r = JavaRandom::new(12345);
    let o = OctaveNoise::new(&mut r, 4);
    let mut out = [0.0f64; 16];
    o.fill_2d(&mut out, 0,0, 4,4, 1.0,1.0, 1.0);
    let expected = [1.3402632959054268,-0.49416346763762986,0.5307679633405331,0.2592113683586118,1.3082546268708808,-0.5662026182697821,-0.4966431856523117,-0.6908342909624489];
    for (i,(a,b)) in out.iter().take(8).zip(expected.iter()).enumerate() { assert!((a-b).abs()<1e-10, "idx {i} got {a} expected {b}"); }
}

#[test]
fn perlin_fill3d_matches_beta_reference() {
    let mut r = JavaRandom::new(99);
    let p = PerlinNoise::new(&mut r);
    let mut out = [0.0f64; 8];
    p.fill_3d(&mut out, 0.0,0.0,0.0, 2,2,2, 1.0,1.0,1.0, 0.5);
    let expected = [0.5391911701151042,-0.19957964087779057,0.23739197543367618,-0.3113332458964192,0.15432712086821887,-0.29130078006406784,-0.09083386632456064,-0.44593489057919844];
    for (i,(a,b)) in out.iter().zip(expected.iter()).enumerate() { assert!((a-b).abs()<1e-10, "idx {i} got {a} expected {b}"); }
}
