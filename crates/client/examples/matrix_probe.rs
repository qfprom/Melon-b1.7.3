//! Our matrix functions on inputs from the graphics driver, for tools/test_gl_transform_parity.py. Reads its lines
//! without the answers and prints the answers; floats are hexadecimal bits.

use melon_client::render::mat::{apply, mul, perspective, Mat, Mat4};
use std::io::BufRead;

fn matrix(v: &[f32]) -> Mat4 {
    std::array::from_fn(|c| std::array::from_fn(|r| v[c * 4 + r]))
}

fn main() {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let mut words = line.split(' ');
        let kind = words.next().unwrap_or_default();
        let v: Vec<f32> = words.map(|w| f32::from_bits(u32::from_str_radix(w, 16).expect("hexadecimal"))).collect();
        let before = || Mat(matrix(&v[4..]));
        let out: Vec<f32> = match kind {
            "perspective" => perspective(v[0], v[1], 0.05, v[2]).concat(),
            "translate" => before().translate(v[0], v[1], v[2]).0.concat(),
            "scale" => before().scale(v[0], v[1], v[2]).0.concat(),
            "rotate" => before().rotate(v[0], v[1], v[2], v[3]).0.concat(),
            "point" => apply(&mul(&matrix(&v[3..]), &matrix(&v[19..])), [v[0], v[1], v[2], 1.0]).to_vec(),
            other => panic!("unknown line {other}"),
        };
        println!("{}", out.iter().map(|f| format!("{:x}", f.to_bits())).collect::<Vec<_>>().join(" "));
    }
}
