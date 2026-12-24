mod assets;
mod gpu;
mod mesher;
#[allow(dead_code)]
mod render; // SWARM-STUB: app agent wires this in

mod legacy_game; // SWARM-STUB: see that file
use legacy_game::{Game, Input};
use melon_core::world::Chunk;
use std::collections::HashSet;
use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, ElementState, Event, MouseButton, WindowEvent};
use winit::event_loop::EventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::WindowBuilder;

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
        let gen = Game::new(seed);
        while let Ok((cx,cz)) = rx_req.recv() {
            let chunk = gen.generate_chunk(cx, cz);
            if tx_out.send(chunk).is_err() { break; }
        }
    });
    (tx_req, rx_out)
}

fn run_net_smoke(addr: &str) -> melon_core::Result<()> {
    use std::net::TcpStream;
    use melon_core::packets::Packet; // SWARM-STUB: melon_core::net::client replaces this hand-written session
    let mut s = TcpStream::connect(addr)?;
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    Packet::Handshake { username_or_hash: "Player".into() }.write_to(&mut s)?;
    let _ = Packet::read_from(&mut s)?; // handshake
    Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 }.write_to(&mut s)?;
    let mut chunks = 0i32;
    let mut got_pos = false;
    let mut block_changes = 0i32;
    for _ in 0..200 {
        let p = Packet::read_from(&mut s)?;
        match p {
            Packet::MapChunk { .. } => { chunks += 1; }
            Packet::PlayerPositionLook { x,y,z, yaw, pitch, on_ground, .. } => {
                got_pos = true;
                Packet::PlayerPositionLook { x, y, stance: y+1.62, z, yaw, pitch, on_ground }.write_to(&mut s)?;
            }
            Packet::KeepAlive {} => { Packet::KeepAlive {}.write_to(&mut s)?; }
            Packet::BlockChange { .. } => { block_changes += 1; }
            Packet::Disconnect { reason } => { println!("NET_SMOKE disconnect={}", reason); break; }
            _ => {}
        }
        if got_pos && chunks >= 1 { break; }
    }
    // test dig/place
    Packet::PlayerDigging { status: 2, x: 8, y: 64, z: 8, face: 1 }.write_to(&mut s)?;
    Packet::PlayerBlockPlacement { x: 8, y: 63, z: 8, direction: 1, item: Some(melon_core::net::wire::WireItem::new(3, 1, 0)) }.write_to(&mut s)?;
    for _ in 0..200 {
        match Packet::read_from(&mut s) {
            Ok(Packet::BlockChange { .. }) => { block_changes += 1; if block_changes >= 2 { break; } }
            Ok(Packet::KeepAlive {}) => { let _ = Packet::KeepAlive {}.write_to(&mut s); }
            Ok(Packet::Disconnect { .. }) => break,
            Ok(_) => {}
            Err(_) => {}
        }
        if block_changes >= 2 { break; }
    }
    Packet::Disconnect { reason: "net smoke done".into() }.write_to(&mut s).ok();
    println!("NET_SMOKE chunks={} got_pos={} block_changes={}", chunks, got_pos, block_changes);
    Ok(())
}

fn run() -> melon_core::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--smoke") {
        let n: u64 = args.get(pos+1).and_then(|s| s.parse().ok()).unwrap_or(200);
        return run_smoke(n);
    }
    if let Some(pos) = args.iter().position(|a| a == "--net-smoke") {
        let addr = args.get(pos+1).cloned().unwrap_or_else(|| "127.0.0.1:25565".into());
        return run_net_smoke(&addr);
    }
    if let Some(pos) = args.iter().position(|a| a == "--connect") {
        let addr = args.get(pos+1).cloned().unwrap_or_else(|| "127.0.0.1:25565".into());
        return run_windowed_net(&addr);
    }
    run_windowed()
}

struct Keys { w:bool,a:bool,s:bool,d:bool,space:bool,shift:bool }
impl Keys { fn new()->Self{Self{w:false,a:false,s:false,d:false,space:false,shift:false}} }

#[derive(Clone,Copy,PartialEq)]
enum Mode { Menu, Playing, Paused }


fn run_windowed_net(addr: &str) -> melon_core::Result<()> {
    use std::net::TcpStream;
    use melon_core::packets::Packet; // SWARM-STUB: melon_core::net::client replaces this hand-written session
    let mut stream = TcpStream::connect(addr)?;
    stream.set_read_timeout(Some(Duration::from_millis(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    Packet::Handshake { username_or_hash: "Player".into() }.write_to(&mut stream)?;
    let _ = Packet::read_from(&mut stream)?; // handshake
    Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 }.write_to(&mut stream)?;

    let (tx, rx) = mpsc::channel::<Packet>();
    let mut read_stream = stream.try_clone()?;
    read_stream.set_read_timeout(Some(Duration::from_millis(50)))?;
    thread::spawn(move || {
        loop {
            match Packet::read_from(&mut read_stream) {
                Ok(p) => { if tx.send(p).is_err() { break; } }
                Err(e) => {
                    let msg = format!("{}", e);
                    if msg.contains("TimedOut") || msg.contains("WouldBlock") || msg.contains("timed out") { continue; }
                    break;
                }
            }
        }
    });

    let event_loop = EventLoop::new().map_err(|e| melon_core::MelonError::Message(format!("event loop: {e}")))?;
    let window = std::sync::Arc::new(WindowBuilder::new().with_title("Melon b1.7.3 (MP)").with_inner_size(PhysicalSize::new(1280u32,720u32)).build(&event_loop).map_err(|e| melon_core::MelonError::Message(format!("window: {e}")))?);
    let mut gpu = pollster::block_on(gpu::GpuState::new(window.clone()));
    let mut game = Game::new(1);
    let mut keys = Keys::new();
    let mut last_tick = Instant::now();
    let tick_dt = Duration::from_millis(50);
    let mut mode = Mode::Playing;
    let mut mouse_captured = true;
    window.set_cursor_visible(false);
    let _ = window.set_cursor_grab(winit::window::CursorGrabMode::Confined).or_else(|_| window.set_cursor_grab(winit::window::CursorGrabMode::Locked));
    let mut last_net = Instant::now();

    event_loop.run(move |event, elwt| {
        match event {
            Event::DeviceEvent { event: DeviceEvent::MouseMotion { delta }, .. } => {
                if mode == Mode::Playing {
                    let sens = 0.15f32;
                    game.player.yaw += delta.0 as f32 * sens;
                    game.player.pitch += delta.1 as f32 * sens;
                    if game.player.pitch > 89.0 { game.player.pitch = 89.0; }
                    if game.player.pitch < -89.0 { game.player.pitch = -89.0; }
                }
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => { let _ = Packet::Disconnect { reason: "bye".into() }.write_to(&mut stream); elwt.exit(); }
                WindowEvent::Resized(size) => gpu.resize(size.width, size.height),
                WindowEvent::KeyboardInput { event, .. } => {
                    let pressed = event.state == ElementState::Pressed;
                    if let PhysicalKey::Code(code) = event.physical_key {
                        match code {
                            KeyCode::Escape => { let _ = Packet::Disconnect { reason: "bye".into() }.write_to(&mut stream); elwt.exit(); }
                            KeyCode::KeyW => keys.w = pressed,
                            KeyCode::KeyA => keys.a = pressed,
                            KeyCode::KeyS => keys.s = pressed,
                            KeyCode::KeyD => keys.d = pressed,
                            KeyCode::Space => keys.space = pressed,
                            KeyCode::ShiftLeft => keys.shift = pressed,
                            _ => {}
                        }
                    }
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    if state == ElementState::Pressed {
                        let (hit, prev) = raycast(&game.world, game.player.x, game.player.y, game.player.z, game.player.yaw, game.player.pitch, 5.0);
                        match button {
                            MouseButton::Left => { if let Some((hx,hy,hz)) = hit { let _ = Packet::PlayerDigging { status: 2, x: hx, y: hy as u8, z: hz, face: 1 }.write_to(&mut stream); let _ = game.break_block(hx,hy,hz); gpu.meshes.remove(&(hx.div_euclid(16), hz.div_euclid(16))); } }
                            MouseButton::Right => { if let Some((px,py,pz)) = prev { let _ = Packet::PlayerBlockPlacement { x: px, y: py as u8, z: pz, direction: 1, item: Some(melon_core::net::wire::WireItem::new(3, 1, 0)) }.write_to(&mut stream); let _ = game.place_block(px,py,pz,3); gpu.meshes.remove(&(px.div_euclid(16), pz.div_euclid(16))); } }
                            _ => {}
                        }
                    }
                }
                WindowEvent::RedrawRequested => {
                    // apply network packets
                    loop { match rx.try_recv() {
                        Ok(Packet::MapChunk { x,y,z, x_size_minus1,y_size_minus1,z_size_minus1, compressed_data }) => {
                            // decode into chunk
                            if let Ok(data) = melon_core::world::inflate_zlib(&compressed_data, 16*128*16*5/2) {
                                // naive: only full chunk for now
                                if x_size_minus1==15 && y_size_minus1==127 && z_size_minus1==15 {
                                    let mut chunk = Chunk::new(x>>4, z>>4);
                                    let n = 16*128*16;
                                    if data.len() >= n*5/2 {
                                        chunk.blocks.copy_from_slice(&data[0..n]);
                                        // skip meta/light for now
                                        let _ = chunk.recalc_heightmap();
                                        game.world.put_chunk(chunk);
                                    }
                                }
                            }
                        }
                        Ok(Packet::PlayerPositionLook { x,y,z,yaw,pitch,.. }) => {
                            game.player.x=x; game.player.y=y; game.player.z=z; game.player.yaw=yaw; game.player.pitch=pitch;
                        }
                        Ok(Packet::BlockChange { x,y,z, block_type, block_metadata }) => {
                            let _ = game.world.set_block(x, y as i32, z, block_type as u8, block_metadata as u8);
                            gpu.meshes.remove(&(x.div_euclid(16), z.div_euclid(16)));
                        }
                        Ok(Packet::TimeUpdate { time }) => { game.world_time = time; }
                        Ok(Packet::KeepAlive {}) => { let _ = Packet::KeepAlive {}.write_to(&mut stream); }
                        Ok(Packet::Disconnect { .. }) => { elwt.exit(); }
                        Ok(_) => {}
                        Err(_) => break,
                    }}
                    if last_tick.elapsed() >= tick_dt {
                        let mut input = Input::default();
                        input.yaw = game.player.yaw; input.pitch = game.player.pitch;
                        input.forward = keys.w; input.back = keys.s; input.left = keys.a; input.right = keys.d; input.jump = keys.space; input.sneak = keys.shift;
                        game.step_player(input);
                        last_tick = Instant::now();
                    }
                    if last_net.elapsed() >= Duration::from_millis(50) {
                        let _ = Packet::PlayerPositionLook { x: game.player.x, y: game.player.y, stance: game.player.y + 1.62, z: game.player.z, yaw: game.player.yaw, pitch: game.player.pitch, on_ground: game.player.on_ground }.write_to(&mut stream);
                        last_net = Instant::now();
                    }
                    let pcx = (game.player.x.floor() as i32).div_euclid(16);
                    let pcz = (game.player.z.floor() as i32).div_euclid(16);
                    for dz in -4..=4 { for dx in -4..=4 { gpu.ensure_chunk_mesh(&game, pcx+dx, pcz+dz); } }
                    window.set_title(&format!("Melon b1.7.3 MP | {:.1} {:.1} {:.1}", game.player.x, game.player.y, game.player.z));
                    gpu.update_camera(&game);
                    match gpu.render() { Ok(_) => {}, Err(wgpu::SurfaceError::Lost)=>{let s=window.inner_size(); gpu.resize(s.width,s.height);}, Err(wgpu::SurfaceError::OutOfMemory)=>elwt.exit(), Err(_)=>{} }
                }
                _ => {}
            },
            Event::AboutToWait => window.request_redraw(),
            _ => {}
        }
    }).map_err(|e| melon_core::MelonError::Message(format!("event loop: {e}")))?;
    Ok(())
}
fn run_windowed() -> melon_core::Result<()> {
    let event_loop = EventLoop::new().map_err(|e| melon_core::MelonError::Message(format!("event loop: {e}")))?;
    let window = std::sync::Arc::new(WindowBuilder::new().with_title("Melon b1.7.3").with_inner_size(PhysicalSize::new(1280u32,720u32)).build(&event_loop).map_err(|e| melon_core::MelonError::Message(format!("window: {e}")))?);
    let mut gpu = pollster::block_on(gpu::GpuState::new(window.clone()));
    let seed: i64 = 1;
    let world_dir = std::path::PathBuf::from("world");
    let mut game = if world_dir.join("level.dat").exists() {
        Game::load_from(&world_dir).unwrap_or_else(|_| Game::new(seed))
    } else {
        Game::new(seed)
    };
    let (tx_req, rx_chunks) = spawn_chunk_worker(seed);
    let mut requested: HashSet<(i32,i32)> = HashSet::new();
    for (&k, _) in &game.world.chunks { requested.insert(k); }
    let mut keys = Keys::new();
    let mut last_tick = Instant::now();
    let tick_dt = Duration::from_millis(50);
    let mut mode = Mode::Menu;
    let mut mouse_captured = false;
    let mut left_held = false;
    let mut cursor = (0.0f32, 0.0f32);
    let mut menu_hover: Option<usize> = None;
    window.set_cursor_visible(true);

    event_loop.run(move |event, elwt| {
        match event {
            Event::DeviceEvent { event: DeviceEvent::MouseMotion { delta }, .. } => {
                if mode == Mode::Playing {
                    let sens = 0.15f32;
                    game.player.yaw += delta.0 as f32 * sens;
                    game.player.pitch += delta.1 as f32 * sens;
                    if game.player.pitch > 89.0 { game.player.pitch = 89.0; }
                    if game.player.pitch < -89.0 { game.player.pitch = -89.0; }
                }
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => { let _ = game.save_to(&world_dir); elwt.exit(); }
                WindowEvent::Resized(size) => gpu.resize(size.width, size.height),
                WindowEvent::KeyboardInput { event, .. } => {
                    let pressed = event.state == ElementState::Pressed;
                    if let PhysicalKey::Code(code) = event.physical_key {
                        match code {
                            KeyCode::Escape => {
                                if mode == Mode::Playing {
                                    mode = Mode::Paused; mouse_captured=false; window.set_cursor_visible(true); let _ = window.set_cursor_grab(winit::window::CursorGrabMode::None);
                                } else if mode == Mode::Paused {
                                    mode = Mode::Playing; mouse_captured=true; window.set_cursor_visible(false); let _ = window.set_cursor_grab(winit::window::CursorGrabMode::Confined).or_else(|_| window.set_cursor_grab(winit::window::CursorGrabMode::Locked));
                                } else { let _ = game.save_to(&world_dir); elwt.exit(); }
                            }
                            KeyCode::Enter => {
                                if mode == Mode::Menu { mode = Mode::Playing; mouse_captured=true; window.set_cursor_visible(false); let _ = window.set_cursor_grab(winit::window::CursorGrabMode::Confined).or_else(|_| window.set_cursor_grab(winit::window::CursorGrabMode::Locked)); }
                            }
                            KeyCode::KeyW => keys.w = pressed,
                            KeyCode::KeyA => keys.a = pressed,
                            KeyCode::KeyS => keys.s = pressed,
                            KeyCode::KeyD => keys.d = pressed,
                            KeyCode::Space => keys.space = pressed,
                            KeyCode::ShiftLeft => keys.shift = pressed,
                            KeyCode::Digit1 => if pressed { game.inventory.selected = 0; },
                            KeyCode::Digit2 => if pressed { game.inventory.selected = 1; },
                            KeyCode::Digit3 => if pressed { game.inventory.selected = 2; },
                            KeyCode::Digit4 => if pressed { game.inventory.selected = 3; },
                            KeyCode::Digit5 => if pressed { game.inventory.selected = 4; },
                            KeyCode::Digit6 => if pressed { game.inventory.selected = 5; },
                            KeyCode::Digit7 => if pressed { game.inventory.selected = 6; },
                            KeyCode::Digit8 => if pressed { game.inventory.selected = 7; },
                            KeyCode::Digit9 => if pressed { game.inventory.selected = 8; },
                            _ => {}
                        }
                    }
                }
                WindowEvent::CursorMoved { position, .. } => {
                    cursor = (position.x as f32, position.y as f32);
                    let sz = window.inner_size();
                    if mode == Mode::Menu {
                        menu_hover = gpu::menu_button_at(sz.width as f32, sz.height as f32, cursor.0, cursor.1);
                    } else if mode == Mode::Paused {
                        menu_hover = gpu::pause_button_at(sz.width as f32, sz.height as f32, cursor.0, cursor.1);
                    }
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    if button == MouseButton::Left {
                        left_held = state == ElementState::Pressed;
                        if !left_held { game.cancel_breaking(); }
                    }
                    if state == ElementState::Pressed {
                        if mode == Mode::Menu && button == MouseButton::Left {
                            let sz = window.inner_size();
                            match gpu::menu_button_at(sz.width as f32, sz.height as f32, cursor.0, cursor.1) {
                                Some(0) => {
                                    mode = Mode::Playing; mouse_captured=true; window.set_cursor_visible(false);
                                    let _ = window.set_cursor_grab(winit::window::CursorGrabMode::Confined).or_else(|_| window.set_cursor_grab(winit::window::CursorGrabMode::Locked));
                                }
                                Some(4) => { std::process::exit(0); }
                                _ => {}
                            }
                        } else if mode == Mode::Paused && button == MouseButton::Left {
                            let sz = window.inner_size();
                            match gpu::pause_button_at(sz.width as f32, sz.height as f32, cursor.0, cursor.1) {
                                Some(0) => {
                                    mode = Mode::Playing; mouse_captured=true; window.set_cursor_visible(false);
                                    let _ = window.set_cursor_grab(winit::window::CursorGrabMode::Confined).or_else(|_| window.set_cursor_grab(winit::window::CursorGrabMode::Locked));
                                }
                                Some(1) => {
                                    let _ = game.save_to(&world_dir);
                                    mode = Mode::Menu; mouse_captured=false; window.set_cursor_visible(true);
                                    let _ = window.set_cursor_grab(winit::window::CursorGrabMode::None);
                                }
                                _ => {}
                            }
                        } else if mode == Mode::Playing && mouse_captured {
                            let (hit, prev) = raycast(&game.world, game.player.x, game.player.y, game.player.z, game.player.yaw, game.player.pitch, 5.0);
                            match button {
                                MouseButton::Left => {
                                    if let Some((hx,hy,hz)) = hit {
                                        game.start_breaking(hx,hy,hz);
                                    } else {
                                        let _ = game.attack_nearby_mob();
                                    }
                                }
                                MouseButton::Right => {
                                    if let Some((hx,hy,hz)) = hit {
                                        if game.interact_block(hx,hy,hz) {
                                            // interacted (furnace/crafting table)
                                        } else {
                                            let sel = game.inventory.selected_stack();
                                            let is_block = sel.map(|s| s.id > 0 && s.id < 256).unwrap_or(false);
                                            if is_block {
                                                if let Some((px,py,pz)) = prev {
                                                    let place_id = sel.unwrap().id as u8;
                                                    if game.place_block(px,py,pz, place_id) {
                                                        if let Some(slot) = game.inventory.slots.get_mut(game.inventory.selected) {
                                                            if let Some(st) = slot { if st.count > 1 { st.count -= 1; } else { *slot = None; } }
                                                        }
                                                        gpu.meshes.remove(&(px.div_euclid(16), pz.div_euclid(16)));
                                                    }
                                                }
                                            } else {
                                                let _ = game.use_selected();
                                            }
                                        }
                                    } else {
                                        let _ = game.use_selected();
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                WindowEvent::RedrawRequested => {
                    if mode == Mode::Menu {
                        match gpu.render_menu(menu_hover) {
                            Ok(_) => {}
                            Err(wgpu::SurfaceError::Lost) => { let s = window.inner_size(); gpu.resize(s.width, s.height); }
                            Err(wgpu::SurfaceError::OutOfMemory) => elwt.exit(),
                            Err(_) => {}
                        }
                    } else if mode == Mode::Paused {
                        match gpu.render_pause_menu(menu_hover) {
                            Ok(_) => {}
                            Err(wgpu::SurfaceError::Lost) => { let s = window.inner_size(); gpu.resize(s.width, s.height); }
                            Err(wgpu::SurfaceError::OutOfMemory) => elwt.exit(),
                            Err(_) => {}
                        }
                    } else {
                        // integrate chunks
                        loop { match rx_chunks.try_recv() { Ok(chunk)=>{ requested.insert((chunk.x,chunk.z)); game.world.put_chunk(chunk); }, Err(TryRecvError::Empty)=>break, Err(TryRecvError::Disconnected)=>break } }
                        for (cx,cz) in game.wanted_chunks(6) { if requested.insert((cx,cz)) { let _ = tx_req.send((cx,cz)); } }
                        // tick
                        if last_tick.elapsed() >= tick_dt {
                            let mut input = Input::default();
                            input.yaw = game.player.yaw; input.pitch = game.player.pitch;
                            input.forward = keys.w; input.back = keys.s; input.left = keys.a; input.right = keys.d; input.jump = keys.space; input.sneak = keys.shift;
                            game.step_player(input);
                            if left_held && mode == Mode::Playing && mouse_captured {
                                let (hit, _) = raycast(&game.world, game.player.x, game.player.y, game.player.z, game.player.yaw, game.player.pitch, 5.0);
                                if let Some((hx,hy,hz)) = hit {
                                    game.start_breaking(hx,hy,hz);
                                    if let Some((bx,by,bz,_)) = game.tick_breaking() {
                                        gpu.meshes.remove(&(bx.div_euclid(16), bz.div_euclid(16)));
                                    }
                                } else {
                                    game.cancel_breaking();
                                }
                            }
                            last_tick = Instant::now();
                        }
                        // mesh around player
                        let pcx = (game.player.x.floor() as i32).div_euclid(16);
                        let pcz = (game.player.z.floor() as i32).div_euclid(16);
                        for dz in -4..=4 { for dx in -4..=4 { gpu.ensure_chunk_mesh(&game, pcx+dx, pcz+dz); } }
                        let sel_name = game.inventory.selected_stack().map(|s| format!("id{} x{}", s.id, s.count)).unwrap_or_else(|| "empty".into());
                        window.set_title(&format!("Melon b1.7.3 | HP {} | Sel {} [{}] | {:.1} {:.1} {:.1}", game.player.health, game.inventory.selected+1, sel_name, game.player.x, game.player.y, game.player.z));
                        gpu.update_camera(&game);
                        match gpu.render() {
                            Ok(_) => {}
                            Err(wgpu::SurfaceError::Lost) => { let s = window.inner_size(); gpu.resize(s.width, s.height); }
                            Err(wgpu::SurfaceError::OutOfMemory) => elwt.exit(),
                            Err(_) => {}
                        }
                    }
                }
                _ => {}
            },
            Event::DeviceEvent { event: DeviceEvent::MouseMotion { delta }, .. } => {
                if mouse_captured {
                    game.player.yaw += delta.0 as f32 * 0.15;
                    game.player.pitch = (game.player.pitch + delta.1 as f32 * 0.15).clamp(-89.0, 89.0);
                }
            }
            Event::AboutToWait => { window.request_redraw(); }
            _ => {}
        }
    }).map_err(|e| melon_core::MelonError::Message(format!("event loop: {e}")))?;
    Ok(())
}

fn raycast(world: &melon_core::world::World, ox:f64,oy:f64,oz:f64,yaw:f32,pitch:f32,max_dist:f64) -> (Option<(i32,i32,i32)>, Option<(i32,i32,i32)>) {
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
