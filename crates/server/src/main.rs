use melon_core::{log_info, version_info, ServerConfig, TickClock, TICKS_PER_SECOND};
use std::env;
use std::path::PathBuf;
use std::thread;
use std::time::Instant;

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
            "--help" | "-h" => {
                println!("Usage: melon-server [--properties <path>] [--ticks <n>]");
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
