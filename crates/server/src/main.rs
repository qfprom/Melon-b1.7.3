//! Command line of the dedicated server.
//!
//! `melon-server [--dir FOLDER] [--ticks N]`: runs in FOLDER (default: the current one) and reads commands from
//! standard input. With `--ticks` it stops by itself.

use melon_core::{log_error, log_info};
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::mpsc;

fn main() {
    let mut dir = PathBuf::from(".");
    let mut limit = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--dir", Some(value)) => dir = value.into(),
            ("--ticks", Some(value)) if value.parse::<u64>().is_ok() => limit = value.parse().ok(),
            _ => {
                eprintln!("usage: melon-server [--dir FOLDER] [--ticks N]");
                std::process::exit(2);
            }
        }
    }
    let mut server = match melon_server::Server::start(&dir) {
        Ok(server) => server,
        Err(e) => {
            log_error!("server", "Failed to start: {e}");
            std::process::exit(1);
        }
    };
    let (sender, console) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    server.listen_to(console);
    if let Ok(address) = server.address() {
        log_info!("server", "Listening on {address}. Names are not verified. Type \"help\" for commands.");
    }
    server.run(limit);
    log_info!("server", "Stopped");
}
