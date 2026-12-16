mod assets;
mod gpu;
mod mesher;

use melon_core::game::{Game, Input};
use melon_core::world::{Chunk, World};
use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};
use std::collections::HashSet;
use std::env;
use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

fn main() {
    if let Err(e) = run() {
        eprintln!("client error: {e}");
        std::process::exit(1);
    }
}

fn run_smoke(n: u64) -> melon_core::Result<()> {
    let mut game = Game::new(1);
    let mut input = Input::default();
    for i in 0..n {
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

fn spawn_chunk_worker(seed: i64) -> (mpsc::Sender<(i32,i32)>, mpsc::Receiver<Chunk>) {
    let (tx_req, rx_req) = mpsc::channel::<(i32,i32)>();
    let (tx_out, rx_out) = mpsc::channel::<Chunk>();
    thread::spawn(move || {
        // Each generated chunk uses a Game-like generator (same as Game::generate_chunk) but standalone.
        let gen = Game::new(seed); // for helper methods; world unused
        while let Ok((cx,cz)) = rx_req.recv() {
            let chunk = gen.generate_chunk(cx, cz);
            if tx_out.send(chunk).is_err() { break; }
        }
    });
    (tx_req, rx_out)
}

fn run() -> melon_core::Result<()> {
    let args: Vec<String> = env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--smoke") {
        let n: u64 = args.get(pos+1).and_then(|s| s.parse().ok()).unwrap_or(200);
        return run_smoke(n);
    }
    run_windowed()
}

fn run_windowed() -> melon_core::Result<()> {
    let width = 640usize;
    let height = 360usize;
    let mut window = Window::new("Melon b1.7.3 (in-process)", width, height, WindowOptions { resize: false, ..WindowOptions::default() })
        .map_err(|e| melon_core::MelonError::Message(format!("window: {e}")))?;
    window.limit_update_rate(Some(std::time::Duration::from_millis(16)));

    let seed: i64 = 1;
    let mut game = Game::new(seed);
    let (tx_req, rx_chunks) = spawn_chunk_worker(seed);
    let mut requested: HashSet<(i32,i32)> = HashSet::new();
    // mark initial chunks as requested
    for (&k, _) in &game.world.chunks { requested.insert(k); }

    let mut buffer = vec![0u32; width*height];
    let mut last_mouse: Option<(f32,f32)> = None;
    let mut last_tick = Instant::now();
    let tick_dt = Duration::from_millis(50); // 20 TPS

    while window.is_open() && !window.is_key_down(Key::Escape) {
        // integrate generated chunks from worker
        loop {
            match rx_chunks.try_recv() {
                Ok(chunk) => { requested.insert((chunk.x, chunk.z)); game.world.put_chunk(chunk); }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        // request missing chunks around player (off-main-thread generation)
        for (cx,cz) in game.wanted_chunks(4) {
            if requested.insert((cx,cz)) {
                let _ = tx_req.send((cx,cz));
            }
        }

        // input
        let mut input = Input::default();
        if let Some((mx,my)) = window.get_mouse_pos(MouseMode::Clamp) {
            if let Some((lx,ly)) = last_mouse {
                let dx = mx - lx;
                let dy = my - ly;
                if dx.abs() > 0.01 || dy.abs() > 0.01 {
                    game.player.yaw += dx * 0.15;
                    game.player.pitch = (game.player.pitch + dy * 0.15).clamp(-89.0, 89.0);
                }
            }
            last_mouse = Some((mx,my));
        }
        input.yaw = game.player.yaw;
        input.pitch = game.player.pitch;
        input.forward = window.is_key_down(Key::W);
        input.back = window.is_key_down(Key::S);
        input.left = window.is_key_down(Key::A);
        input.right = window.is_key_down(Key::D);
        input.jump = window.is_key_down(Key::Space);
        input.sneak = window.is_key_down(Key::LeftShift);

        // fixed-ish tick
        if last_tick.elapsed() >= tick_dt {
            game.step_player(input);
            last_tick = Instant::now();
        } else {
            // still update look immediately for responsiveness
            game.player.yaw = input.yaw;
            game.player.pitch = input.pitch;
        }

        // block interaction (local in-process)
        if window.get_mouse_down(MouseButton::Left) || window.get_mouse_down(MouseButton::Right) {
            let (hit, prev) = raycast(&game.world, game.player.x, game.player.y, game.player.z, game.player.yaw, game.player.pitch, 5.0);
            if window.get_mouse_down(MouseButton::Left) {
                if let Some((hx,hy,hz)) = hit { if hy >= 0 && hy < 128 { game.world.set_block(hx,hy,hz,0,0); } }
            }
            if window.get_mouse_down(MouseButton::Right) {
                if let Some((px,py,pz)) = prev { if py >= 0 && py < 128 { game.world.set_block(px,py,pz,3,0); } }
            }
        }

        render_3d(&mut buffer, width, height, &game);
        window.update_with_buffer(&buffer, width, height).map_err(|e| melon_core::MelonError::Message(format!("window: {e}")))?;
    }
    Ok(())
}

fn raycast(world: &World, ox:f64,oy:f64,oz:f64,yaw:f32,pitch:f32,max_dist:f64) -> (Option<(i32,i32,i32)>, Option<(i32,i32,i32)>) {
    let yaw_r = (yaw as f64).to_radians();
    let pitch_r = (pitch as f64).to_radians();
    let dir_x = yaw_r.sin() * pitch_r.cos();
    let dir_y = -pitch_r.sin();
    let dir_z = -yaw_r.cos() * pitch_r.cos();
    let mut x = ox.floor() as i32; let mut y = oy.floor() as i32; let mut z = oz.floor() as i32;
    let step_x = if dir_x>0.0 {1} else {-1};
    let step_y = if dir_y>0.0 {1} else {-1};
    let step_z = if dir_z>0.0 {1} else {-1};
    let t_delta_x = if dir_x==0.0 {1e30} else {(1.0/dir_x).abs()};
    let t_delta_y = if dir_y==0.0 {1e30} else {(1.0/dir_y).abs()};
    let t_delta_z = if dir_z==0.0 {1e30} else {(1.0/dir_z).abs()};
    let mut t_max_x = if dir_x==0.0 {1e30} else { ((if dir_x>0.0 { (x+1) as f64 } else { x as f64 }) - ox) / dir_x };
    let mut t_max_y = if dir_y==0.0 {1e30} else { ((if dir_y>0.0 { (y+1) as f64 } else { y as f64 }) - oy) / dir_y };
    let mut t_max_z = if dir_z==0.0 {1e30} else { ((if dir_z>0.0 { (z+1) as f64 } else { z as f64 }) - oz) / dir_z };
    let mut prev = (x,y,z);
    let mut t = 0.0;
    for _ in 0..512 {
        if let Some(id) = world.get_block(x,y,z) { if id != 0 { return (Some((x,y,z)), Some(prev)); } }
        prev = (x,y,z);
        if t_max_x < t_max_y {
            if t_max_x < t_max_z { x += step_x; t = t_max_x; t_max_x += t_delta_x; }
            else { z += step_z; t = t_max_z; t_max_z += t_delta_z; }
        } else {
            if t_max_y < t_max_z { y += step_y; t = t_max_y; t_max_y += t_delta_y; }
            else { z += step_z; t = t_max_z; t_max_z += t_delta_z; }
        }
        if t > max_dist { break; }
    }
    (None, None)
}

fn block_color(id: u8) -> u32 {
    match id {
        1 => 0x7f7f7f, 2 => 0x5a8f3a, 3 => 0x7a5a3a, 4 => 0x6f6f6f, 5 => 0xb58a52, 7 => 0x444444,
        8|9 => 0x2d5fbf, 10|11 => 0xd45a1a, 12 => 0xd8d09a, 13 => 0x8a7a6a, 14 => 0x8f8c7a,
        15 => 0x8a7f74, 16 => 0x6f6f6f, 17 => 0x6a4a2a, 18 => 0x3f8f3f, 20 => 0x9ad0e8,
        24 => 0xc2b26a, 35 => 0xdedede, 37 => 0xffff55, 38 => 0xff5555, 49 => 0x2a1a3a,
        50 => 0xffcc66, 54 => 0x8a5a2a, 56 => 0x77dbe8, 60 => 0x6a4a2a, 78 => 0xf0f0ff, 79 => 0xaad0ff,
        _ => 0x888888,
    }
}

fn render_3d(buf: &mut [u32], bw: usize, bh: usize, g: &Game) {
    for y in 0..bh { let c = if y < bh/2 { 0x87aaffu32 } else { 0x6a5a4au32 }; for x in 0..bw { buf[y*bw+x]=c; } }
    let ox=g.player.x; let oy=g.player.y; let oz=g.player.z;
    let yaw_r=(g.player.yaw as f64).to_radians();
    let pitch_r=(g.player.pitch as f64).to_radians();
    let cos_p=pitch_r.cos(); let sin_p=pitch_r.sin();
    let sin_y=yaw_r.sin(); let cos_y=yaw_r.cos();
    let fov = 70.0f64.to_radians();
    let aspect = bw as f64 / bh as f64;
    let half_h = (fov/2.0).tan();
    let half_w = half_h * aspect;
    for py in 0..bh {
        for px in 0..bw {
            let nx = ((px as f64 + 0.5) / bw as f64 * 2.0 - 1.0) * half_w;
            let ny = (1.0 - (py as f64 + 0.5) / bh as f64 * 2.0) * half_h;
            let cx = nx; let cy = ny; let cz = -1.0;
            let ry1 = cy * cos_p - cz * sin_p;
            let rz1 = cy * sin_p + cz * cos_p;
            let rx1 = cx;
            let dx = rx1 * cos_y + rz1 * sin_y;
            let dy = ry1;
            let dz = -rx1 * sin_y + rz1 * cos_y;
            let mut bx = ox.floor() as i32; let mut by = oy.floor() as i32; let mut bz = oz.floor() as i32;
            let step_x = if dx>0.0 {1} else {-1};
            let step_y = if dy>0.0 {1} else {-1};
            let step_z = if dz>0.0 {1} else {-1};
            let tdx = if dx==0.0 {1e30} else {(1.0/dx).abs()};
            let tdy = if dy==0.0 {1e30} else {(1.0/dy).abs()};
            let tdz = if dz==0.0 {1e30} else {(1.0/dz).abs()};
            let mut tmx = if dx==0.0 {1e30} else { ((if dx>0.0 {(bx+1) as f64} else {bx as f64}) - ox) / dx };
            let mut tmy = if dy==0.0 {1e30} else { ((if dy>0.0 {(by+1) as f64} else {by as f64}) - oy) / dy };
            let mut tmz = if dz==0.0 {1e30} else { ((if dz>0.0 {(bz+1) as f64} else {bz as f64}) - oz) / dz };
            let mut face = 0;
            let mut hit = false;
            let mut dist = 0.0;
            for _ in 0..96 {
                if let Some(id)=g.world.get_block(bx,by,bz) {
                    if id != 0 && id != 8 && id != 9 {
                        let c = block_color(id);
                        let shade = match face { 0=>0.85, 1=>0.75, 2=>0.65, _=>0.9 };
                        let fog = (1.0f64 - (dist/60.0f64)).clamp(0.15f64,1.0f64) * shade;
                        let r=(( (c>>16)&255) as f64 * fog) as u32;
                        let gg=(((c>>8)&255) as f64 * fog) as u32;
                        let bb=((c&255) as f64 * fog) as u32;
                        buf[py*bw+px]=(r<<16)|(gg<<8)|bb;
                        hit=true; break;
                    }
                }
                if tmx < tmy {
                    if tmx < tmz { bx+=step_x; dist=tmx; tmx+=tdx; face=0; } else { bz+=step_z; dist=tmz; tmz+=tdz; face=2; }
                } else {
                    if tmy < tmz { by+=step_y; dist=tmy; tmy+=tdy; face=1; } else { bz+=step_z; dist=tmz; tmz+=tdz; face=2; }
                }
                if dist > 60.0 { break; }
            }
            let _ = hit;
        }
    }
    let cxm = bw as i32/2; let cym = bh as i32/2;
    for d in -6i32..=6 { if d.abs()<2 { continue; } let x=cxm+d; let y=cym; if x>=0&&y>=0&&(x as usize)<bw&&(y as usize)<bh { buf[y as usize*bw+x as usize]=0xFFFFFF; } let x=cxm; let y=cym+d; if x>=0&&y>=0&&(x as usize)<bw&&(y as usize)<bh { buf[y as usize*bw+x as usize]=0xFFFFFF; } }
}
