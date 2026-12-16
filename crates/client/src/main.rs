use melon_core::packets::Packet;
use melon_core::world::{Chunk, World};
use minifb::{Key, Window, WindowOptions};
use std::env;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

struct Shared {
    world: World,
    player_x: f64,
    player_y: f64,
    player_z: f64,
    yaw: f32,
    chunks_loaded: usize,
    disconnected: bool,
    chat: Vec<String>,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("client error: {e}");
        std::process::exit(1);
    }
}

fn run() -> melon_core::Result<()> {
    let args: Vec<String> = env::args().collect();
    let addr = args.get(1).cloned().unwrap_or_else(|| "127.0.0.1:25565".to_string());
    eprintln!("Connecting to {addr}...");
    let mut stream = TcpStream::connect(&addr)?;
    stream.set_read_timeout(Some(Duration::from_millis(50)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;

    Packet::Handshake { username_or_hash: "Player".into() }.write_to(&mut stream)?;
    let _ = Packet::read_from(&mut stream)?;
    Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 }.write_to(&mut stream)?;

    let shared = Arc::new(Mutex::new(Shared {
        world: World::new(), player_x: 8.0, player_y: 81.62, player_z: 8.0, yaw: 0.0, chunks_loaded: 0, disconnected: false, chat: Vec::new(),
    }));

    let sh = shared.clone();
    let mut stream_reader = stream.try_clone()?;
    stream_reader.set_read_timeout(Some(Duration::from_millis(50)))?;
    thread::spawn(move || {
        loop {
            let pkt = match Packet::read_from(&mut stream_reader) {
                Ok(p) => p,
                Err(e) => {
                    let msg = format!("{}", e);
                    if msg.contains("TimedOut") || msg.contains("WouldBlock") || msg.contains("timed out") { continue; }
                    let mut g = sh.lock().unwrap(); g.disconnected = true; g.chat.push(format!("disconnected: {msg}"));
                    break;
                }
            };
            let mut g = sh.lock().unwrap();
            match pkt {
                Packet::MapChunk { x, y, z, x_size_minus1, y_size_minus1, z_size_minus1, compressed_data } => {
                    let x_size = x_size_minus1 as usize + 1;
                    let y_size = y_size_minus1 as usize + 1;
                    let z_size = z_size_minus1 as usize + 1;
                    if x_size == 16 && y_size == 128 && z_size == 16 && (x % 16 == 0) && (y == 0) && (z % 16 == 0) {
                        if let Ok(raw) = melon_core::world::inflate_zlib(&compressed_data, 16*128*16*5/2) {
                            let cx = x / 16; let cz = z / 16;
                            let mut chunk = Chunk::new(cx, cz);
                            chunk.blocks.copy_from_slice(&raw[0..32768]);
                            chunk.data = melon_core::world::NibbleArray::from_raw(raw[32768..32768+16384].to_vec());
                            chunk.block_light = melon_core::world::NibbleArray::from_raw(raw[32768+16384..32768+32768].to_vec());
                            chunk.sky_light = melon_core::world::NibbleArray::from_raw(raw[32768+32768..32768+49152].to_vec());
                            g.world.chunks.insert((cx,cz), chunk);
                            g.chunks_loaded += 1;
                        }
                    }
                }
                Packet::PlayerPositionLook { x,y,stance:_,z,yaw, .. } => { g.player_x=x; g.player_y=y; g.player_z=z; g.yaw=yaw; }
                Packet::SpawnPosition { x,y,z } => { g.player_x = x as f64 + 0.5; g.player_y = y as f64 + 1.62; g.player_z = z as f64 + 0.5; }
                Packet::Chat { message } => g.chat.push(message),
                Packet::KeepAlive => {}
                Packet::Disconnect { reason } => { g.disconnected = true; g.chat.push(format!("disconnected: {reason}")); break; }
                _ => {}
            }
        }
    });

    let width = 512usize;
    let height = 512usize;
    let mut window = Window::new("Melon b1.7.3 (offline)", width, height, WindowOptions::default())
        .map_err(|e| melon_core::MelonError::Message(format!("window: {e}")))?;
    window.limit_update_rate(Some(std::time::Duration::from_millis(16)));

    let mut buffer = vec![0u32; width*height];
    let mut last_send = std::time::Instant::now();
    while window.is_open() && !window.is_key_down(Key::Escape) {
        let mut moved = false;
        {
            let mut g = shared.lock().unwrap();
            let speed = 0.2;
            if window.is_key_down(Key::W) { g.player_z -= speed; moved = true; }
            if window.is_key_down(Key::S) { g.player_z += speed; moved = true; }
            if window.is_key_down(Key::A) { g.player_x -= speed; moved = true; }
            if window.is_key_down(Key::D) { g.player_x += speed; moved = true; }
            if window.is_key_down(Key::Space) { g.player_y += speed; moved = true; }
            if window.is_key_down(Key::LeftShift) { g.player_y -= speed; moved = true; }
            render_topdown(&g, &mut buffer, width, height);
        }
        if moved && last_send.elapsed() > Duration::from_millis(100) {
            let g = shared.lock().unwrap();
            let _ = Packet::PlayerPosition { x: g.player_x, y: g.player_y, stance: g.player_y + 1.62, z: g.player_z, on_ground: false }.write_to(&mut stream);
            last_send = std::time::Instant::now();
        }
        let _ = Packet::KeepAlive.write_to(&mut stream);
        window.update_with_buffer(&buffer, width, height).map_err(|e| melon_core::MelonError::Message(format!("window update: {e}")))?;
    }
    let _ = Packet::Disconnect { reason: "client quit".into() }.write_to(&mut stream);
    Ok(())
}

fn color_for_block(id: u8) -> u32 {
    let (r,g,b) = match id {
        0 => (135u32, 206u32, 235u32),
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
    };
    (r<<16) | (g<<8) | b
}

fn top_block_at(world: &World, wx: i32, wz: i32) -> u8 {
    for y in (0..=127i32).rev() {
        if let Some(id) = world.get_block(wx, y, wz) {
            if id != 0 { return id; }
        }
    }
    0
}

fn render_topdown(g: &Shared, buf: &mut [u32], width: usize, height: usize) {
    let size = width as i32;
    let half = size/2;
    let px = g.player_x.floor() as i32;
    let pz = g.player_z.floor() as i32;
    for iz in 0..size {
        for ix in 0..size {
            let wx = px + (ix - half);
            let wz = pz + (iz - half);
            let id = top_block_at(&g.world, wx, wz);
            let mut c = color_for_block(id);
            if wx == px && wz == pz { c = 0xFF0000; }
            buf[(iz*size+ix) as usize] = c;
        }
    }
    // simple HUD bar showing chunk count in top row
    let loaded = g.chunks_loaded.min(width);
    for i in 0..loaded { buf[i] = 0x00FF00; }
}