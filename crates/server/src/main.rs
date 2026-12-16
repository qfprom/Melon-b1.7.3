use melon_core::caves::MapGenCaves;
use melon_core::packets::Packet;
use melon_core::world::{Chunk};
use melon_core::worldgen::{BetaTerrainGenerator, BiomeSource};
use melon_core::{log_info, version_info, ServerConfig, TickClock, TICKS_PER_SECOND};
use std::env;
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

fn main() {
    if let Err(e) = run() {
        eprintln!("server error: {e}");
        std::process::exit(1);
    }
}

fn run() -> melon_core::Result<()> {
    let args: Vec<String> = env::args().collect();
    let mut ticks_to_run: Option<u64> = None;
    let mut props_path = PathBuf::from("server.properties");
    let mut protocol_smoke = false;
    let mut listen_once = false;
    let mut serve = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--ticks" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| melon_core::MelonError::Config("--ticks requires a value".into()))?;
                ticks_to_run = Some(v.parse().map_err(|_| melon_core::MelonError::Config(format!("invalid --ticks value: {v}")))?);
            }
            "--properties" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| melon_core::MelonError::Config("--properties requires a value".into()))?;
                props_path = PathBuf::from(v);
            }
            "--protocol-smoke" => {
                protocol_smoke = true;
            }
            "--listen-once" => {
                listen_once = true;
            }
            "--serve" => {
                serve = true;
            }
            "--help" | "-h" => {
                println!("Usage: melon-server [--properties <path>] [--ticks <n>] [--protocol-smoke] [--listen-once] [--serve]");
                return Ok(());
            }
            other => {
                return Err(melon_core::MelonError::Config(format!("unknown argument: {other}")));
            }
        }
        i += 1;
    }

    let info = version_info();
    log_info!("server", "{} dedicated server bootstrap", info.name);
    log_info!("server", "Target: {}", info.target);
    let cfg = ServerConfig::load_or_create(&props_path)?;
    log_info!("server", "Loaded config: {}:{} level={} max_players={} online_mode={} view_distance={}",
        cfg.server_ip, cfg.server_port, cfg.level_name, cfg.max_players, cfg.online_mode, cfg.view_distance);
    if cfg.online_mode {
        log_info!("server", "online-mode=true requested, but Mojang auth is not implemented/verified; continuing offline-first bootstrap");
    }

    if protocol_smoke {
        return run_protocol_smoke(&cfg);
    }
    if listen_once {
        return run_listen_once(&cfg);
    }
    if serve {
        return run_serve(&cfg);
    }

    if ticks_to_run.is_some() {
        let mut clock = TickClock::new(TICKS_PER_SECOND);
        let max_ticks_per_advance = 10;
        let mut ran: u64 = 0;
        log_info!("server", "Headless tick loop starting ({} tps).", TICKS_PER_SECOND);
        loop {
            let now = Instant::now();
            let ticks = clock.advance(now, max_ticks_per_advance);
            for _ in 0..ticks {
                ran += 1;
                if let Some(limit) = ticks_to_run {
                    if ran >= limit {
                        log_info!("server", "Reached --ticks limit ({}). Stopping.", limit);
                        log_info!("server", "Stopped cleanly at tick={}.", clock.tick());
                        return Ok(());
                    }
                }
            }
            if ticks == 0 {
                thread::sleep(clock.tick_duration() / 4);
            }
        }
    }
    // Default: serve offline clients (single-client sequential) so the server is usable out of the box.
    run_serve(&cfg)
}

fn generate_real_chunk(seed: i64, cx: i32, cz: i32) -> melon_core::Result<Chunk> {
    let biome_source = BiomeSource::new(seed);
    let (temps, hums, top, fill) = biome_source.sample_chunk(cx, cz);
    let mut terrain = BetaTerrainGenerator::new(seed);
    let mut blocks = terrain.generate_shape(cx, cz, &temps, &hums);
    let mut caves = MapGenCaves::new();
    caves.generate(seed, cx, cz, &mut blocks);
    terrain.generate_surface(cx, cz, &mut blocks, &top, &fill);
    let mut chunk = Chunk::new(cx, cz);
    chunk.blocks = blocks;
    chunk.recalc_heightmap()?;
    // basic skylight pass (simple): not Beta-faithful yet.
    for x in 0..16usize { for z in 0..16usize {
        let mut sky: u8 = 15;
        for y in (0..128usize).rev() {
            let id = chunk.get_block_id(x, y, z)?;
            chunk.set_sky_light(x, y, z, sky)?;
            if id != 0 && id != 8 && id != 9 && id != 18 && id != 20 && id != 79 {
                sky = 0;
            } else if (id == 8 || id == 9) && sky > 0 { sky = sky.saturating_sub(1); }
        }
    }}
    Ok(chunk)
}

fn run_protocol_smoke(cfg: &ServerConfig) -> melon_core::Result<()> {
    let bind = format!("{}:0", if cfg.server_ip.is_empty() { "127.0.0.1" } else { &cfg.server_ip });
    let listener = TcpListener::bind(&bind)?;
    listener.set_nonblocking(false)?;
    let addr = listener.local_addr()?;
    log_info!("server", "Protocol smoke listening on {}", addr);
    println!("PROTOCOL_SMOKE_ADDR={}", addr);
    let (mut stream, peer) = listener.accept()?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    log_info!("server", "Accepted connection from {}", peer);

    let hs = Packet::read_from(&mut stream)?;
    log_info!("server", "recv {:?}", hs);
    Packet::Handshake { username_or_hash: "-".into() }.write_to(&mut stream)?;
    let login = Packet::read_from(&mut stream)?;
    log_info!("server", "recv {:?}", login);
    Packet::Login { protocol_version: 14, username: "".into(), map_seed: 0, dimension: 0 }.write_to(&mut stream)?;
    let mut chunk = Chunk::new(0,0);
    chunk.generate_flat()?;
    let map_chunk = chunk.to_map_chunk_packet()?;
    Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true }.write_to(&mut stream)?;
    map_chunk.write_to(&mut stream)?;
    Packet::SpawnPosition { x: 0, y: 64, z: 0 }.write_to(&mut stream)?;
    Packet::PlayerPositionLook { x: 0.0, y: 65.62, stance: 67.24, z: 0.0, yaw: 0.0, pitch: 0.0, on_ground: false }.write_to(&mut stream)?;
    Packet::KeepAlive.write_to(&mut stream)?;
    let ka = Packet::read_from(&mut stream)?;
    log_info!("server", "recv {:?}", ka);
    Packet::Disconnect { reason: "Loopback session complete".into() }.write_to(&mut stream)?;
    log_info!("server", "Protocol smoke session complete");
    Ok(())
}

fn run_listen_once(cfg: &ServerConfig) -> melon_core::Result<()> {
    let bind = format!("{}:{}", if cfg.server_ip.is_empty() { "127.0.0.1" } else { &cfg.server_ip }, cfg.server_port);
    let listener = TcpListener::bind(&bind)?;
    let addr = listener.local_addr()?;
    log_info!("server", "Listen-once server on {}", addr);
    println!("LISTEN_ONCE_ADDR={}", addr);
    let (mut stream, peer) = listener.accept()?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    log_info!("server", "Accepted connection from {}", peer);

    let hs = Packet::read_from(&mut stream)?;
    log_info!("server", "recv {:?}", hs);
    Packet::Handshake { username_or_hash: "-".into() }.write_to(&mut stream)?;
    let login = Packet::read_from(&mut stream)?;
    log_info!("server", "recv {:?}", login);
    let seed: i64 = 1;
    Packet::Login { protocol_version: 14, username: "".into(), map_seed: seed, dimension: 0 }.write_to(&mut stream)?;

    let radius = 1i32;
    for cz in -radius..=radius {
        for cx in -radius..=radius {
            let chunk = generate_real_chunk(seed, cx, cz)?;
            Packet::PreChunk { chunk_x: cx, chunk_z: cz, load: true }.write_to(&mut stream)?;
            let pkt = chunk.to_map_chunk_packet()?;
            pkt.write_to(&mut stream)?;
        }
    }
    Packet::SpawnPosition { x: 8, y: 80, z: 8 }.write_to(&mut stream)?;
    Packet::PlayerPositionLook { x: 8.0, y: 81.62, stance: 83.24, z: 8.0, yaw: 0.0, pitch: 0.0, on_ground: false }.write_to(&mut stream)?;

    log_info!("server", "Sent spawn chunks; entering basic session loop");
    let start = Instant::now();
    let mut last_keepalive = Instant::now();
    loop {
        if start.elapsed() > Duration::from_secs(30) { break; }
        if last_keepalive.elapsed() > Duration::from_secs(1) {
            let _ = Packet::KeepAlive.write_to(&mut stream);
            last_keepalive = Instant::now();
        }
        match Packet::read_from(&mut stream) {
            Ok(Packet::KeepAlive) => { let _ = Packet::KeepAlive.write_to(&mut stream); }
            Ok(Packet::PlayerOnGround { .. }) => {}
            Ok(Packet::PlayerPosition { .. }) => {}
            Ok(Packet::PlayerLook { .. }) => {}
            Ok(Packet::PlayerPositionLook { .. }) => {}
            Ok(Packet::Chat { message }) => { let _ = Packet::Chat { message: format!("<server> {}", message) }.write_to(&mut stream); }
            Ok(Packet::Disconnect { .. }) => { log_info!("server", "Client disconnected"); break; }
            Ok(other) => { log_info!("server", "recv {:?}", other); }
            Err(e) => {
                let msg = format!("{}", e);
                if msg.contains("TimedOut") || msg.contains("WouldBlock") || msg.contains("timed out") { continue; }
                log_info!("server", "Connection ended: {}", msg);
                break;
            }
        }
    }
    log_info!("server", "Listen-once session ended");
    Ok(())
}

fn run_serve(cfg: &ServerConfig) -> melon_core::Result<()> {
    let bind = format!("{}:{}", if cfg.server_ip.is_empty() { "127.0.0.1" } else { &cfg.server_ip }, cfg.server_port);
    let listener = TcpListener::bind(&bind)?;
    let addr = listener.local_addr()?;
    log_info!("server", "Serving (offline, single-client sequential) on {}", addr);
    println!("SERVE_ADDR={}", addr);
    loop {
        let (mut stream, peer) = match listener.accept() {
            Ok(v) => v,
            Err(e) => { log_info!("server", "accept error: {}", e); continue; }
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        log_info!("server", "Accepted connection from {}", peer);
        let res = (|| -> melon_core::Result<()> {
            let hs = Packet::read_from(&mut stream)?;
            log_info!("server", "recv {:?}", hs);
            Packet::Handshake { username_or_hash: "-".into() }.write_to(&mut stream)?;
            let login = Packet::read_from(&mut stream)?;
            log_info!("server", "recv {:?}", login);
            let seed: i64 = 1;
            Packet::Login { protocol_version: 14, username: "".into(), map_seed: seed, dimension: 0 }.write_to(&mut stream)?;
            let radius = 1i32;
            for cz in -radius..=radius {
                for cx in -radius..=radius {
                    let chunk = generate_real_chunk(seed, cx, cz)?;
                    Packet::PreChunk { chunk_x: cx, chunk_z: cz, load: true }.write_to(&mut stream)?;
                    let pkt = chunk.to_map_chunk_packet()?;
                    pkt.write_to(&mut stream)?;
                }
            }
            Packet::SpawnPosition { x: 8, y: 80, z: 8 }.write_to(&mut stream)?;
            Packet::PlayerPositionLook { x: 8.0, y: 81.62, stance: 83.24, z: 8.0, yaw: 0.0, pitch: 0.0, on_ground: false }.write_to(&mut stream)?;
            log_info!("server", "Sent spawn chunks; entering session loop");
            let mut last_keepalive = Instant::now();
            loop {
                if last_keepalive.elapsed() > Duration::from_secs(1) {
                    let _ = Packet::KeepAlive.write_to(&mut stream);
                    last_keepalive = Instant::now();
                }
                match Packet::read_from(&mut stream) {
                    Ok(Packet::KeepAlive) => { let _ = Packet::KeepAlive.write_to(&mut stream); }
                    Ok(Packet::PlayerOnGround { .. }) => {}
                    Ok(Packet::PlayerPosition { .. }) => {}
                    Ok(Packet::PlayerLook { .. }) => {}
                    Ok(Packet::PlayerPositionLook { .. }) => {}
                    Ok(Packet::Chat { message }) => { let _ = Packet::Chat { message: format!("<server> {}", message) }.write_to(&mut stream); }
                    Ok(Packet::Disconnect { .. }) => { log_info!("server", "Client disconnected"); break; }
                    Ok(other) => { log_info!("server", "recv {:?}", other); }
                    Err(e) => {
                        let msg = format!("{}", e);
                        if msg.contains("TimedOut") || msg.contains("WouldBlock") || msg.contains("timed out") { continue; }
                        log_info!("server", "Connection ended: {}", msg);
                        break;
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = res { log_info!("server", "session error: {}", e); }
        log_info!("server", "Session ended; waiting for next connection");
    }
}
