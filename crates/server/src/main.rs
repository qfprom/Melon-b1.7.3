use melon_core::packets::Packet;
use melon_core::world::Chunk;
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
            "--help" | "-h" => {
                println!("Usage: melon-server [--properties <path>] [--ticks <n>] [--protocol-smoke]");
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

    let mut clock = TickClock::new(TICKS_PER_SECOND);
    let max_ticks_per_advance = 10;
    let mut ran: u64 = 0;
    log_info!("server", "Headless tick loop starting ({} tps).", TICKS_PER_SECOND);

    loop {
        let now = Instant::now();
        let ticks = clock.advance(now, max_ticks_per_advance);
        for _ in 0..ticks {
            // M1 bootstrap: no world simulation yet.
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
