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

pub fn block_color(id: u8) -> [f32;3] {
    match id {
        2 => [0.35,0.56,0.23],
        3 => [0.48,0.35,0.23],
        8|9 => [0.18,0.37,0.75],
        10|11 => [0.83,0.35,0.10],
        12 => [0.85,0.82,0.60],
        17 => [0.42,0.29,0.17],
        18 => [0.25,0.56,0.25],
        79 => [0.67,0.82,1.0],
        _ => [0.5,0.5,0.5],
    }
}

fn push_face(out:&mut Vec<Vertex>, x:f32,y:f32,z:f32, normal:usize, color:[f32;3]) {
    // normal: 0=+X,1=-X,2=+Y,3=-Y,4=+Z,5=-Z
    let (a,b,c,d) = match normal {
        0 => ([x+1.,y,z],[x+1.,y+1.,z],[x+1.,y+1.,z+1.],[x+1.,y,z+1.]),
        1 => ([x,y,z+1.],[x,y+1.,z+1.],[x,y+1.,z],[x,y,z]),
        2 => ([x,y+1.,z],[x,y+1.,z+1.],[x+1.,y+1.,z+1.],[x+1.,y+1.,z]),
        3 => ([x,y,z+1.],[x,y,z],[x+1.,y,z],[x+1.,y,z+1.]),
        4 => ([x+1.,y,z+1.],[x+1.,y+1.,z+1.],[x,y+1.,z+1.],[x,y,z+1.]),
        _ => ([x,y,z],[x,y+1.,z],[x+1.,y+1.,z],[x+1.,y,z]),
    };
    let shade = match normal { 2=>1.0, 3=>0.5, 0|1=>0.8, _=>0.7 };
    let col=[color[0]*shade,color[1]*shade,color[2]*shade];
    let uv=[[0.,0.],[0.,1.],[1.,1.],[1.,0.]];
    let verts = [a,b,c,d];
    // two triangles a,b,c and a,c,d
    for idx in [0,1,2,0,2,3] {
        out.push(Vertex{pos:verts[idx], uv:uv[idx], color:col});
    }
}

pub fn mesh_chunk(chunk: &Chunk, get_neighbor: impl Fn(i32,i32,i32)->u8) -> Vec<Vertex> {
    let mut out = Vec::new();
    let bx = chunk.x * 16;
    let bz = chunk.z * 16;
    for y in 0..128i32 {
        for z in 0..16i32 { for x in 0..16i32 {
            let id = chunk.get_block_id(x as usize, y as usize, z as usize).unwrap_or(0);
            if id == 0 { continue; }
            let color = block_color(id);
            let wx=bx+x; let wz=bz+z;
            if !is_opaque(get_neighbor(wx+1,y,wz)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 0, color); }
            if !is_opaque(get_neighbor(wx-1,y,wz)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 1, color); }
            if y==127 || !is_opaque(get_neighbor(wx,y+1,wz)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 2, color); }
            if y==0 || !is_opaque(get_neighbor(wx,y-1,wz)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 3, color); }
            if !is_opaque(get_neighbor(wx,y,wz+1)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 4, color); }
            if !is_opaque(get_neighbor(wx,y,wz-1)) { push_face(&mut out, wx as f32, y as f32, wz as f32, 5, color); }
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
        assert_eq!(verts.len(), 6*6); // 6 faces * 2 tris * 3 verts
    }

    #[test]
    fn two_adjacent_blocks_cull_shared_face() {
        let mut c = Chunk::new(0,0);
        c.set_block_id(0,0,0,1).unwrap();
        c.set_block_id(1,0,0,1).unwrap();
        let mut w = World::new();
        w.put_chunk(c.clone());
        let verts = mesh_chunk(&c, |x,y,z| w.get_block(x,y,z).unwrap_or(0));
        // 2 blocks * 6 faces - 2 shared = 10 faces
        assert_eq!(verts.len(), 10*6);
    }
}
