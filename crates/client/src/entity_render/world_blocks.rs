//! Blocks on their way through the world, meshed by the world renderer's mesher.

use super::tiles::{BlockMesher, MovingShape};
use crate::render::batch::Vertex;
use crate::render::block_mesh::{Mesher, Options};
use crate::render::snapshot::Snapshot;
use crate::render::source::WorldSource;
use crate::render::tint::ColorMaps;

pub struct WorldBlocks<'a> {
    pub world: &'a dyn WorldSource,
    pub maps: &'a ColorMaps,
    pub options: Options,
}

impl BlockMesher for WorldBlocks<'_> {
    fn mesh(&self, pos: [i32; 3], id: i32, meta: i32, shape: MovingShape) -> Vec<Vertex> {
        let (w, [x, y, z]) = (self.world, pos);
        let around = Snapshot::new(
            pos,
            [1; 3],
            w.sky_dimming(),
            w.dimension().brightness_table(),
            |x, y, z| w.cell(x, y, z),
            |x, z| self.maps.column(w, x, z),
        );
        let mut mesher = Mesher::new(&around, self.options, pos);
        let (id, meta) = (id as u8, meta as u8);
        match shape {
            MovingShape::Block => mesher.moving_block(id, meta, x, y, z),
            MovingShape::Head { long_arm, sticky } => {
                mesher.moving_piston(id, meta & 7 | u8::from(sticky) << 3, x, y, z, long_arm);
            }
            MovingShape::OpenBase => mesher.moving_piston(id, meta, x, y, z, true),
        }
        let corner = |v: &_| {
            let &crate::render::batch::PackedVertex { pos, uv, color } = v;
            Vertex { pos, uv, color: color.map(|c| f32::from(c) / 255.0) }
        };
        mesher.out.chunks_exact(4).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| corner(&q[i]))).collect()
    }
}
