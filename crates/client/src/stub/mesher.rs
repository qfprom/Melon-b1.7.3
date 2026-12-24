use melon_core::world::Chunk;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub pos: [f32;3],
    pub uv: [f32;2],
    pub color: [f32;3],
}

pub fn is_opaque(id: u8) -> bool {
    matches!(id, 1|2|3|4|5|7|12|13|14|15|16|17|18|19|20|24|35|41|42|43|44|45|46|47|48|49|52|54|56|57|58|60|61|62|73|74|78|79|80|81|82|86|87|88|89|91)
}

pub fn should_render_face(id: u8, neighbor: u8) -> bool {
    if is_opaque(neighbor) { return false; }
    if matches!(id, 8|9) && matches!(neighbor, 8|9) { return false; }
    if matches!(id, 10|11) && matches!(neighbor, 10|11) { return false; }
    if id == 20 && neighbor == 20 { return false; }
    if id == 79 && neighbor == 79 { return false; }
    true
}

pub fn light_brightness(sky: u8, block: u8) -> f32 {
    let l = sky.max(block).min(15) as f32 / 15.0;
    0.12 + 0.88 * l
}

fn tile(id: u8, face: usize) -> (f32,f32) {
    // (col,row) in 16x16 terrain atlas; face: 0=+X 1=-X 2=+Y(top) 3=-Y(bottom) 4=+Z 5=-Z
    let (c,r) = match id {
        1 => (1.0,0.0), // stone
        2 => match face { 2 => (0.0,0.0), 3 => (2.0,0.0), _ => (3.0,0.0) }, // grass
        3 => (2.0,0.0), // dirt
        4 => (0.0,1.0), // cobble
        5 => (4.0,0.0), // planks
        7 => (1.0,1.0), // bedrock
        8|9 => (15.0,13.0), // water
        10|11 => (15.0,15.0), // lava
        12 => (2.0,1.0), // sand
        13 => (3.0,1.0), // gravel
        14 => (0.0,2.0), // gold ore
        15 => (1.0,2.0), // iron ore
        16 => (2.0,2.0), // coal ore
        17 => match face { 2|3 => (5.0,1.0), _ => (4.0,1.0) }, // log
        18 => (4.0,3.0), // leaves
        20 => (1.0,3.0), // glass
        24 => match face { 2 => (0.0,11.0), 3 => (0.0,13.0), _ => (0.0,12.0) }, // sandstone (approx)
        37 => (13.0,0.0), // yellow flower
        38 => (12.0,0.0), // rose
        49 => (5.0,2.0), // obsidian
        50 => (0.0,5.0), // torch
        54 => (9.0,1.0), // chest (approx)
        56 => (2.0,3.0), // diamond ore
        60 => match face { 2 => (7.0,5.0), _ => (2.0,0.0) }, // farmland
        78 => (2.0,4.0), // snow
        79 => (3.0,4.0), // ice
        _ => (0.0,0.0),
    };
    (c/16.0, r/16.0)
}

fn push_face(out:&mut Vec<Vertex>, x:f32,y:f32,z:f32, normal:usize, id:u8) {
    let (a,b,c,d) = match normal {
        0 => ([x+1.,y,z],[x+1.,y+1.,z],[x+1.,y+1.,z+1.],[x+1.,y,z+1.]),
        1 => ([x,y,z+1.],[x,y+1.,z+1.],[x,y+1.,z],[x,y,z]),
        2 => ([x,y+1.,z],[x,y+1.,z+1.],[x+1.,y+1.,z+1.],[x+1.,y+1.,z]),
        3 => ([x,y,z+1.],[x,y,z],[x+1.,y,z],[x+1.,y,z+1.]),
        4 => ([x+1.,y,z+1.],[x+1.,y+1.,z+1.],[x,y+1.,z+1.],[x,y,z+1.]),
        _ => ([x,y,z],[x,y+1.,z],[x+1.,y+1.,z],[x+1.,y,z]),
    };
    let shade = match normal { 2=>1.0, 3=>0.5, 0|1=>0.8, _=>0.7 };
    let col=[shade,shade,shade];
    let (u0,v0)=tile(id,normal);
    let (u1,v1)=(u0+1.0/16.0, v0+1.0/16.0);
    let uv=[[u0,v1],[u0,v0],[u1,v0],[u1,v1]];
    let verts = [a,b,c,d];
    for idx in [0,1,2,0,2,3] { out.push(Vertex{pos:verts[idx], uv:uv[idx], color:col}); }
}

pub fn mesh_chunk(chunk: &Chunk, get_neighbor: impl Fn(i32,i32,i32)->u8) -> Vec<Vertex> {
    let mut out = Vec::new();
    let bx = chunk.x * 16;
    let bz = chunk.z * 16;
    for y in 0..128i32 {
        for z in 0..16i32 { for x in 0..16i32 {
            let id = chunk.get_block_id(x as usize, y as usize, z as usize).unwrap_or(0);
            if id == 0 { continue; }
            let wx=bx+x; let wz=bz+z;
            if should_render_face(id, get_neighbor(wx+1,y,wz)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 0, id); }
            if should_render_face(id, get_neighbor(wx-1,y,wz)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 1, id); }
            if y==127 || should_render_face(id, get_neighbor(wx,y+1,wz)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 2, id); }
            if y==0 || should_render_face(id, get_neighbor(wx,y-1,wz)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 3, id); }
            if should_render_face(id, get_neighbor(wx,y,wz+1)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 4, id); }
            if should_render_face(id, get_neighbor(wx,y,wz-1)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 5, id); }
        }}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use melon_core::world::{Chunk, World};
    #[test]
    fn single_block_emits_six_faces() {
        let mut c = Chunk::new(0,0);
        c.set_block_id(0,0,0,1).unwrap();
        let w = World::new();
        let verts = mesh_chunk(&c, |x,y,z| w.get_block(x,y,z).unwrap_or(0));
        assert_eq!(verts.len(), 6*6);
    }
    #[test]
    fn two_adjacent_blocks_cull_shared_face() {
        let mut c = Chunk::new(0,0);
        c.set_block_id(0,0,0,1).unwrap();
        c.set_block_id(1,0,0,1).unwrap();
        let mut w = World::new();
        w.put_chunk(c.clone());
        let verts = mesh_chunk(&c, |x,y,z| w.get_block(x,y,z).unwrap_or(0));
        assert_eq!(verts.len(), 10*6);
    }
    #[test]
    fn water_to_water_faces_are_culled() {
        assert!(!should_render_face(8, 9));
        assert!(!should_render_face(9, 8));
        assert!(!should_render_face(10, 11));
        assert!(!should_render_face(20, 20));
        assert!(!should_render_face(79, 79));
        assert!(should_render_face(9, 0));
    }
    #[test]
    fn light_brightness_scales_from_dark_to_full() {
        assert!((light_brightness(0, 0) - 0.12).abs() < 1e-5);
        assert!((light_brightness(15, 0) - 1.0).abs() < 1e-5);
        assert!((light_brightness(0, 15) - 1.0).abs() < 1e-5);
    }
}
