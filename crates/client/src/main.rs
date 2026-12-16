use melon_core::packets::Packet;
use melon_core::world::{Chunk, World};
use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};
use std::env;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct Shared {
    world: World,
    player_x: f64,
    player_y: f64,
    player_z: f64,
    yaw: f32,
    pitch: f32,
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

fn run_smoke(n: u64) -> melon_core::Result<()> {
    use melon_core::game::{Game, Input};
    let mut game = Game::new(1);
    let mut input = Input::default();
    for i in 0..n {
        // simple scripted input: walk forward and jump occasionally
        input.forward = true;
        input.jump = i % 40 == 0;
        input.yaw = 0.0;
        input.pitch = 0.0;
        game.tick(input);
    }
    let loaded = game.world.chunks.len();
    println!("SMOKE ticks={} x={:.3} y={:.3} z={:.3} chunks_loaded={}", game.ticks, game.player.x, game.player.y, game.player.z, loaded);
    Ok(())
}

fn run() -> melon_core::Result<()> {
    let args: Vec<String> = env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--smoke") {
        let n: u64 = args.get(pos+1).and_then(|s| s.parse().ok()).unwrap_or(200);
        return run_smoke(n);
    }
    let addr = args.get(1).cloned().unwrap_or_else(|| "127.0.0.1:25565".to_string());
    eprintln!("Connecting to {addr}...");
    let mut stream = TcpStream::connect(&addr)?;
    stream.set_read_timeout(Some(Duration::from_millis(50)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;

    Packet::Handshake { username_or_hash: "Player".into() }.write_to(&mut stream)?;
    let _ = Packet::read_from(&mut stream)?;
    Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 }.write_to(&mut stream)?;

    let shared = Arc::new(Mutex::new(Shared {
        world: World::new(), player_x: 8.0, player_y: 81.62, player_z: 8.0, yaw: 0.0, pitch: 0.0, chunks_loaded: 0, disconnected: false, chat: Vec::new(),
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
                Packet::PlayerPositionLook { x,y,stance:_,z,yaw,pitch, .. } => { g.player_x=x; g.player_y=y; g.player_z=z; g.yaw=yaw; g.pitch=pitch; }
                Packet::SpawnPosition { x,y,z } => { g.player_x = x as f64 + 0.5; g.player_y = y as f64 + 1.62; g.player_z = z as f64 + 0.5; }
                Packet::Chat { message } => g.chat.push(message),
                Packet::KeepAlive => {}
                Packet::Disconnect { reason } => { g.disconnected = true; g.chat.push(format!("disconnected: {reason}")); break; }
                _ => {}
            }
        }
    });

    let width = 640usize;
    let height = 360usize;
    let mut window = Window::new("Melon b1.7.3 (offline)", width, height, WindowOptions { resize: false, ..WindowOptions::default() })
        .map_err(|e| melon_core::MelonError::Message(format!("window: {e}")))?;
    window.limit_update_rate(Some(std::time::Duration::from_millis(16)));

    let mut buffer = vec![0u32; width*height];
    let mut last_send = Instant::now();
    let mut last_mouse: Option<(f32,f32)> = None;
    while window.is_open() && !window.is_key_down(Key::Escape) {
        let mut moved = false;
        // mouse look
        if let Some((mx,my)) = window.get_mouse_pos(MouseMode::Clamp) {
            if let Some((lx,ly)) = last_mouse {
                let dx = mx - lx;
                let dy = my - ly;
                if dx.abs() > 0.01 || dy.abs() > 0.01 {
                    let mut g = shared.lock().unwrap();
                    g.yaw += dx * 0.15;
                    g.pitch = (g.pitch + dy * 0.15).clamp(-89.0, 89.0);
                    moved = true;
                }
            }
            last_mouse = Some((mx,my));
        }
        {
            let mut g = shared.lock().unwrap();
            let speed = 0.20f64;
            let yaw_rad = (g.yaw as f64).to_radians();
            let (sy, cy) = yaw_rad.sin_cos();
            let (fx, fz) = (sy, -cy); // forward
            let (rx, rz) = (cy, sy);  // right
            let mut dx = 0.0; let mut dz = 0.0;
            if window.is_key_down(Key::W) { dx += fx*speed; dz += fz*speed; moved=true; }
            if window.is_key_down(Key::S) { dx -= fx*speed; dz -= fz*speed; moved=true; }
            if window.is_key_down(Key::A) { dx -= rx*speed; dz -= rz*speed; moved=true; }
            if window.is_key_down(Key::D) { dx += rx*speed; dz += rz*speed; moved=true; }
            // simple gravity/collision (not Beta-accurate)
            let mut vy = -0.08f64;
            if window.is_key_down(Key::Space) { vy = 0.20; moved=true; }
            if window.is_key_down(Key::LeftShift) { vy = -0.20; moved=true; }
            let nx = g.player_x + dx;
            let ny = g.player_y + vy;
            let nz = g.player_z + dz;
            if !is_solid_at(&g.world, nx, g.player_y, g.player_z) { g.player_x = nx; }
            if !is_solid_at(&g.world, g.player_x, ny, g.player_z) { g.player_y = ny; } else { /* hit ground/ceiling */ }
            if !is_solid_at(&g.world, g.player_x, g.player_y, nz) { g.player_z = nz; }
            // keep above ground roughly
            if g.player_y < 1.0 { g.player_y = 1.0; }
            render_first_person(&g, &mut buffer, width, height);
        }
        // block interaction (local-only for now)
        let mut did_interact = false;
        if window.get_mouse_down(MouseButton::Left) || window.get_mouse_down(MouseButton::Right) {
            let mut g = shared.lock().unwrap();
            let yaw = (g.yaw as f64).to_radians();
            let pitch = (g.pitch as f64).to_radians();
            let (sy, cy) = yaw.sin_cos();
            let (sp, cp) = pitch.sin_cos();
            let dir = (sy*cp, -sp, -cy*cp);
            if let Some((_, _, hx,hy,hz)) = dda_cast_hit(&g.world, g.player_x,g.player_y,g.player_z, dir.0,dir.1,dir.2, 6.0) {
                if window.get_mouse_down(MouseButton::Left) {
                    let _ = g.world.set_block(hx,hy,hz,0,0);
                    did_interact = true;
                } else {
                    // place above hit (simple)
                    let place_y = hy + 1;
                    if g.world.get_block(hx,place_y,hz).unwrap_or(1) == 0 {
                        let _ = g.world.set_block(hx,place_y,hz,3,0); // dirt for now
                        did_interact = true;
                    }
                }
            }
        }
        if (moved || did_interact) && last_send.elapsed() > Duration::from_millis(100) {
            let g = shared.lock().unwrap();
            let _ = Packet::PlayerPositionLook { x: g.player_x, y: g.player_y, stance: g.player_y + 1.62, z: g.player_z, yaw: g.yaw, pitch: g.pitch, on_ground: false }.write_to(&mut stream);
            last_send = Instant::now();
        }
        let _ = Packet::KeepAlive.write_to(&mut stream);
        window.update_with_buffer(&buffer, width, height).map_err(|e| melon_core::MelonError::Message(format!("window update: {e}")))?;
    }
    let _ = Packet::Disconnect { reason: "client quit".into() }.write_to(&mut stream);
    Ok(())
}

fn color_for_block(id: u8) -> (u32,u32,u32) {
    let (r,g,b) = match id {
        1 => (128u32,128u32,128u32), // stone
        2 => (86, 125, 70), // grass
        3 => (134, 96, 67), // dirt
        4 => (100,100,100), // cobble
        7 => (60,60,60), // bedrock
        8 | 9 => (40, 80, 200), // water
        10 | 11 => (220, 90, 20), // lava
        12 => (219, 211, 160), // sand
        13 => (130, 130, 130), // gravel
        15 => (120,120,120), // iron ore
        16 => (90,90,90), // coal ore
        17 => (102, 81, 51), // log
        18 => (60, 140, 60), // leaves
        37 => (240, 240, 60), // flower
        38 => (220, 60, 60), // rose
        39 => (140, 100, 60), // brown mush
        40 => (200, 60, 60), // red mush
        50 => (255, 220, 120), // torch
        56 => (120, 200, 220), // diamond
        73 | 74 => (160, 60, 60), // redstone ore
        78 => (240, 250, 255), // snow
        79 => (180, 210, 255), // ice
        82 => (150, 170, 190), // clay
        83 => (120, 160, 90), // reeds
        86 => (210, 120, 30), // pumpkin
        _ => (160, 120, 160),
    };
    ((r<<16)|(g<<8)|b, ((r*200/255)<<16)|((g*200/255)<<8)|(b*200/255), ((r*140/255)<<16)|((g*140/255)<<8)|(b*140/255))
}

fn is_solid_at(world: &World, x: f64, y: f64, z: f64) -> bool {
    // check feet and head positions (rough)
    for oy in [0.0f64, -1.0, -1.6] {
        let bx = x.floor() as i32;
        let by = (y + oy).floor() as i32;
        let bz = z.floor() as i32;
        let id = get_block(world, bx, by, bz);
        if is_solid_block(id) { return true; }
    }
    false
}

fn is_solid_block(id: u8) -> bool {
    !matches!(id, 0|6|8|9|10|11|37|38|39|40|50|51|59|78|83)
}

fn get_block(world: &World, x: i32, y: i32, z: i32) -> u8 {
    if y < 0 { return 1; }
    if y > 127 { return 0; }
    world.get_block(x,y,z).unwrap_or(0)
}

fn render_first_person(g: &Shared, buf: &mut [u32], width: usize, height: usize) {
    let sky = 0x87CEEBu32;
    let ground = 0x3a2a1au32;
    for y in 0..height {
        let c = if y < height/2 { sky } else { ground };
        for x in 0..width { buf[y*width+x] = c; }
    }
    let fov = 70.0f64;
    let aspect = width as f64 / height as f64;
    let yaw = (g.yaw as f64).to_radians();
    let pitch = (g.pitch as f64).to_radians();
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    // camera basis
    let forward = (sy*cp, -sp, -cy*cp);
    let right = (cy, 0.0, sy);
    let up = (right.1*forward.2 - right.2*forward.1, right.2*forward.0 - right.0*forward.2, right.0*forward.1 - right.1*forward.0);
    let half_h = (fov.to_radians()/2.0).tan();
    let half_w = half_h * aspect;

    let ox = g.player_x;
    let oy = g.player_y;
    let oz = g.player_z;

    for py in 0..height {
        let ndc_y = 1.0 - (2.0 * (py as f64 + 0.5) / height as f64);
        for px in 0..width {
            let ndc_x = (2.0 * (px as f64 + 0.5) / width as f64) - 1.0;
            let dx = forward.0 + right.0*ndc_x*half_w + up.0*ndc_y*half_h;
            let dy = forward.1 + right.1*ndc_x*half_w + up.1*ndc_y*half_h;
            let dz = forward.2 + right.2*ndc_x*half_w + up.2*ndc_y*half_h;
            if let Some((id, face)) = dda_cast(&g.world, ox,oy,oz, dx,dy,dz, 48.0) {
                let (base, dark, side) = color_for_block(id);
                let c = match face { 0|1 => dark, 2|3 => side, _ => base }; // y faces dark, z sides medium
                buf[py*width+px] = c;
            }
        }
    }
    // crosshair
    let cx = width/2; let cy = height/2;
    for i in 0..6 { if cx+i<width {buf[cy*width+cx+i]=0xFFFFFF;} if cx>=i {buf[cy*width+cx-i]=0xFFFFFF;} if cy+i<height {buf[(cy+i)*width+cx]=0xFFFFFF;} if cy>=i {buf[(cy-i)*width+cx]=0xFFFFFF;} }
}

fn dda_cast(world: &World, ox:f64,oy:f64,oz:f64, dx:f64,dy:f64,dz:f64, max_dist:f64) -> Option<(u8,u8)> {
    dda_cast_hit(world,ox,oy,oz,dx,dy,dz,max_dist).map(|(id,face,_,_,_)| (id,face))
}

fn dda_cast_hit(world: &World, ox:f64,oy:f64,oz:f64, dx:f64,dy:f64,dz:f64, max_dist:f64) -> Option<(u8,u8,i32,i32,i32)> {
    // Amanatides & Woo DDA
    let mut x = ox.floor() as i32;
    let mut y = oy.floor() as i32;
    let mut z = oz.floor() as i32;
    let step_x = if dx > 0.0 { 1 } else { -1 };
    let step_y = if dy > 0.0 { 1 } else { -1 };
    let step_z = if dz > 0.0 { 1 } else { -1 };
    let t_delta_x = if dx == 0.0 { 1e30 } else { (1.0/dx).abs() };
    let t_delta_y = if dy == 0.0 { 1e30 } else { (1.0/dy).abs() };
    let t_delta_z = if dz == 0.0 { 1e30 } else { (1.0/dz).abs() };
    let mut t_max_x = if dx == 0.0 { 1e30 } else { if dx > 0.0 { (x as f64 + 1.0 - ox) / dx } else { (ox - x as f64) / -dx } };
    let mut t_max_y = if dy == 0.0 { 1e30 } else { if dy > 0.0 { (y as f64 + 1.0 - oy) / dy } else { (oy - y as f64) / -dy } };
    let mut t_max_z = if dz == 0.0 { 1e30 } else { if dz > 0.0 { (z as f64 + 1.0 - oz) / dz } else { (oz - z as f64) / -dz } };
    let mut face = 0u8;
    let mut t = 0.0f64;
    for _ in 0..512 {
        let id = get_block(world,x,y,z);
        if id != 0 && id != 8 && id != 9 { // skip air/water for now (render solids)
            if t <= max_dist { return Some((id, face, x,y,z)); }
            return None;
        }
        if t_max_x < t_max_y {
            if t_max_x < t_max_z { x += step_x; t = t_max_x; t_max_x += t_delta_x; face = if step_x>0 {0} else {1}; }
            else { z += step_z; t = t_max_z; t_max_z += t_delta_z; face = if step_z>0 {4} else {5}; }
        } else {
            if t_max_y < t_max_z { y += step_y; t = t_max_y; t_max_y += t_delta_y; face = if step_y>0 {2} else {3}; }
            else { z += step_z; t = t_max_z; t_max_z += t_delta_z; face = if step_z>0 {4} else {5}; }
        }
        if t > max_dist { return None; }
    }
    None
}