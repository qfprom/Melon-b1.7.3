//! Meshes the small test worlds of `tools/test_block_render_parity.py` and prints the vertices as JSON.

#[path = "../src/render/mod.rs"]
#[allow(dead_code, unused_imports)]
mod render;

use render::block_mesh::{BlockView, Mesher, Options};
use render::snapshot::{brightness_table, color_map_index, Cell, ColumnColor, Snapshot};
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};

/// Stand-in colour maps and climate, the same ones the oracle installs.
fn color(x: i32, z: i32) -> ColumnColor {
    let temperature = f64::from((x * 7 + z * 13) & 15) / 15.0;
    let humidity = f64::from((x * 5 + z * 3) & 15) / 15.0;
    let i = color_map_index(temperature, humidity) as i32;
    let rgb = |factor: i32, add: i32| {
        let [_, r, g, b] = i.wrapping_mul(factor).wrapping_add(add).to_be_bytes();
        [r, g, b]
    };
    ColumnColor { grass: rgb(40503, 12345), foliage: rgb(30011, 54321) }
}

fn main() {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("input");
        let p: Vec<&str> = line.split(' ').collect();
        if p.len() < 10 {
            continue;
        }
        let n: Vec<i32> = p[..9].iter().map(|v| v.parse().expect("number")).collect();
        let (x, y, z) = (n[6], n[7], n[8]);
        let cells = p[9].as_bytes();
        let view = Snapshot::new(
            [x, y, z],
            [1, 1, 1],
            n[3] as u8,
            brightness_table(n[2] == 1),
            |cx, cy, cz| {
                let at = (((cy - y + 3) * 7 + cz - z + 3) * 7 + cx - x + 3) as usize * 5;
                let hex = std::str::from_utf8(&cells[at..at + 5]).expect("hex");
                let v = u32::from_str_radix(hex, 16).expect("hex");
                Cell { id: (v >> 12) as u8, meta: (v >> 8 & 15) as u8, sky: (v >> 4 & 15) as u8, block: (v & 15) as u8 }
            },
            color,
        );
        let mut mesher = Mesher::new(&view, Options { fancy: n[0] == 1, smooth: n[1] & 1 != 0, anaglyph: n[1] & 2 != 0 }, [x, y, z]);
        let (id, meta) = (render::block_info::Neighbours::id(&view, x, y, z), view.meta(x, y, z));
        match n[4] {
            0 => drop(mesher.block(x, y, z)),
            1 => drop(mesher.block_with_tile(x, y, z, n[5] as u8)),
            2 => mesher.moving_piston(id, meta, x, y, z, true),
            3 => mesher.moving_piston(id, meta, x, y, z, n[5] == 1),
            _ => mesher.moving_block(id, meta, x, y, z),
        }
        let mut s = String::from("[");
        for (i, v) in mesher.out.iter().enumerate() {
            let sep = if i > 0 { "," } else { "" };
            let c = u32::from_le_bytes(v.color);
            let _ = write!(s, "{sep}[{},{},{},{},{},{c}]", v.pos[0], v.pos[1], v.pos[2], v.uv[0], v.uv[1]);
        }
        s.push(']');
        writeln!(out, "{s}").expect("output");
    }
}
