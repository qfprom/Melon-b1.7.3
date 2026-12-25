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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::environment::Dimension;
    use crate::render::snapshot::Cell;
    use crate::render::source::Climate;

    const POS: [i32; 3] = [21, 64, -7];
    const PISTON: i32 = 33;
    const HEAD: i32 = 34;
    const UP: i32 = 1;

    /// Air under a dark sky, lit by blocks to the given level on the west side of x = 21.
    struct Lit(u8);

    impl WorldSource for Lit {
        fn cell(&self, x: i32, _: i32, _: i32) -> Cell {
            Cell { block: if x < POS[0] { self.0 } else { 0 }, ..Cell::default() }
        }
        fn chunk_loaded(&self, _: i32, _: i32) -> bool {
            true
        }
        fn climate(&self, _: i32, _: i32) -> Climate {
            Climate::default()
        }
        fn dimension(&self) -> Dimension {
            Dimension::Overworld
        }
        fn time(&self) -> i64 {
            0
        }
        fn rain(&self, _: f32) -> f32 {
            0.0
        }
        fn thunder(&self, _: f32) -> f32 {
            0.0
        }
        fn sky_flash(&self) -> i32 {
            0
        }
        fn sky_dimming(&self) -> u8 {
            0
        }
        fn spawn(&self) -> [i32; 3] {
            [0; 3]
        }
        fn collision_boxes(&self, _: [f64; 6]) -> Vec<[f64; 6]> {
            Vec::new()
        }
        fn selection_box(&self, _: i32, _: i32, _: i32) -> [f64; 6] {
            [0.0; 6]
        }
        fn block_bounds(&self, _: i32, _: i32, _: i32) -> [f64; 6] {
            [0.0; 6]
        }
        fn ray_hit(&self, _: [f64; 3], _: [f64; 3]) -> Option<[f64; 3]> {
            None
        }
    }

    fn mesh(light: u8, id: i32, meta: i32, shape: MovingShape) -> Vec<Vertex> {
        let white = crate::render::jar::Image { width: 1, height: 1, rgba: vec![255; 4] };
        let maps = ColorMaps::new(&white, &white);
        let options = Options { fancy: true, smooth: false, anaglyph: false };
        WorldBlocks { world: &Lit(light), maps: &maps, options }.mesh(POS, id, meta, shape)
    }

    /// Lowest and highest corner.
    fn extent(mesh: &[Vertex]) -> [[f32; 3]; 2] {
        [f32::min as fn(f32, f32) -> f32, f32::max].map(|pick| {
            std::array::from_fn(|axis| mesh.iter().map(|v| v.pos[axis]).reduce(pick).unwrap())
        })
    }

    #[test]
    fn moving_blocks_are_placed_from_their_own_corner() {
        let head = |long_arm| mesh(0, HEAD, UP, MovingShape::Head { long_arm, sticky: false });
        assert_eq!(extent(&mesh(0, 1, 0, MovingShape::Block)), [[0.0; 3], [1.0; 3]]);
        assert_eq!(extent(&head(true)), [[0.0, -0.25, 0.0], [1.0; 3]]);
        assert_eq!(extent(&head(false)), [[0.0, 0.25, 0.0], [1.0; 3]]);
        assert_eq!(extent(&mesh(0, PISTON, UP, MovingShape::OpenBase)), [[0.0; 3], [1.0, 0.75, 1.0]]);
    }

    #[test]
    fn a_sticky_head_shows_slime() {
        let uvs = |sticky| mesh(0, HEAD, UP, MovingShape::Head { long_arm: true, sticky }).iter().map(|v| v.uv).collect::<Vec<_>>();
        assert_ne!(uvs(true), uvs(false));
    }

    #[test]
    fn light_comes_from_the_cells_around() {
        let sides = |light| {
            let mesh = mesh(light, 1, 0, MovingShape::Block);
            // Faces are two triangles each; a face lies on a side when all its corners do.
            [0.0, 1.0].map(|x| mesh.chunks_exact(6).find(|f| f.iter().all(|v| v.pos[0] == x)).unwrap()[0].color[0])
        };
        let ([west_dark, east_dark], [west, east]) = (sides(0), sides(15));
        assert!(west > west_dark, "{west} {west_dark}");
        assert_eq!(east, east_dark);
    }
}
