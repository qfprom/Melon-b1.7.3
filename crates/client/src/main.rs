use melon_core::packets::Packet;
use melon_core::world::{Chunk, World};
use std::env;
use std::fs::File;
use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;

fn main() {
    if let Err(e) = run() {
        eprintln!("client error: {e}");
        std::process::exit(1);
    }
}

fn run() -> melon_core::Result<()> {
    let args: Vec<String> = env::args().collect();
    let addr = args.get(1).cloned().unwrap_or_else(|| "127.0.0.1:25565".to_string());
    let out_ppm = args.get(2).cloned().unwrap_or_else(|| "melon_frame.ppm".to_string());
    eprintln!("Connecting to {addr}...");
    let mut stream = TcpStream::connect(&addr)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    Packet::Handshake { username_or_hash: "Player".into() }.write_to(&mut stream)?;
    let hs = Packet::read_from(&mut stream)?;
    eprintln!("recv {:?}", hs);
    Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 }.write_to(&mut stream)?;

    let mut world = World::new();
    let mut player_x = 0.0f64;
    let mut player_y = 64.0f64;
    let mut player_z = 0.0f64;
    let mut chunks_loaded = 0usize;

    loop {
        let pkt = match Packet::read_from(&mut stream) {
            Ok(p) => p,
            Err(e) => { eprintln!("read end: {e}"); break; }
        };
        match pkt {
            Packet::Login { .. } => { eprintln!("logged in"); }
            Packet::PreChunk { .. } => {}
            Packet::MapChunk { x, y, z, x_size_minus1, y_size_minus1, z_size_minus1, compressed_data } => {
                let raw = melon_core::world::inflate_zlib(&compressed_data, 16*128*16*5/2)?;
                let x_size = x_size_minus1 as usize + 1;
                let y_size = y_size_minus1 as usize + 1;
                let z_size = z_size_minus1 as usize + 1;
                let total = x_size * y_size * z_size;
                if raw.len() < total * 5 / 2 {
                    eprintln!("mapchunk too small: {} < {}", raw.len(), total*5/2);
                    continue;
                }
                if x_size == 16 && y_size == 128 && z_size == 16 && (x % 16 == 0) && (y == 0) && (z % 16 == 0) {
                    let cx = x / 16;
                    let cz = z / 16;
                    let mut chunk = Chunk::new(cx, cz);
                    chunk.blocks.copy_from_slice(&raw[0..32768]);
                    chunk.data = melon_core::world::NibbleArray::from_raw(raw[32768..32768+16384].to_vec());
                    chunk.block_light = melon_core::world::NibbleArray::from_raw(raw[32768+16384..32768+32768].to_vec());
                    chunk.sky_light = melon_core::world::NibbleArray::from_raw(raw[32768+32768..32768+49152].to_vec());
                    world.chunks.insert((cx,cz), chunk);
                    chunks_loaded += 1;
                    eprintln!("loaded chunk {},{} (total {})", cx,cz,chunks_loaded);
                } else {
                    eprintln!("skipping partial mapchunk {} {} {} size {}x{}x{}", x,y,z,x_size,y_size,z_size);
                }
            }
            Packet::SpawnPosition { x,y,z } => { eprintln!("spawn {} {} {}", x,y,z); }
            Packet::PlayerPositionLook { x,y,stance:_,z,yaw:_,pitch:_,on_ground:_ } => {
                player_x=x; player_y=y; player_z=z;
                eprintln!("pos {} {} {}", x,y,z);
                let _ = Packet::PlayerPositionLook { x, y, stance: y+1.62, z, yaw:0.0, pitch:0.0, on_ground:false }.write_to(&mut stream);
                render_topdown_ppm(&world, &out_ppm, player_x, player_z)?;
                eprintln!("Wrote {}", out_ppm);
                let _ = Packet::Chat { message: "hello from melon-client".into() }.write_to(&mut stream);
                let _ = Packet::Disconnect { reason: "client done".into() }.write_to(&mut stream);
                break;
            }
            Packet::KeepAlive => { let _ = Packet::KeepAlive.write_to(&mut stream); }
            Packet::Chat { message } => eprintln!("chat: {}", message),
            Packet::Disconnect { reason } => { eprintln!("disconnected: {}", reason); break; }
            other => { eprintln!("recv {:?}", other); }
        }
    }

    eprintln!("chunks_loaded={} player=({:.1},{:.1},{:.1})", chunks_loaded, player_x, player_y, player_z);
    Ok(())
}
fn color_for_block(id: u8) -> (u8,u8,u8) {
    match id {
        0 => (135, 206, 235),
        1 => (128,128,128),
        2 => (86, 125, 70),
        3 => (134, 96, 67),
        4 => (100,100,100),
        8 | 9 => (40, 80, 200),
        10 | 11 => (220, 90, 20),
        12 => (219, 211, 160),
        13 => (130, 130, 130),
        16 => (90,90,90),
        17 => (102, 81, 51),
        18 => (60, 120, 50),
        79 => (210, 230, 255),
        78 => (240, 250, 255),
        _ => (160, 120, 160),
    }
}

fn top_block_at(world: &World, wx: i32, wz: i32) -> u8 {
    for y in (0..=127i32).rev() {
        if let Some(id) = world.get_block(wx, y, wz) {
            if id != 0 { return id; }
        }
    }
    0
}

fn render_topdown_ppm(world: &World, path: &str, player_x: f64, player_z: f64) -> melon_core::Result<()> {
    let size: i32 = 128;
    let half = size/2;
    let mut buf = vec![0u8; (size*size*3) as usize];
    let px = player_x.floor() as i32;
    let pz = player_z.floor() as i32;
    for iz in 0..size {
        for ix in 0..size {
            let wx = px + (ix - half);
            let wz = pz + (iz - half);
            let id = top_block_at(world, wx, wz);
            let mut c = color_for_block(id);
            if wx == px && wz == pz { c = (255, 0, 0); }
            let idx = ((iz*size+ix)*3) as usize;
            buf[idx]=c.0; buf[idx+1]=c.1; buf[idx+2]=c.2;
        }
    }
    let mut f = File::create(path)?;
    write!(f, "P6\n{} {}\n255\n", size, size)?;
    f.write_all(&buf)?;
    Ok(())
}