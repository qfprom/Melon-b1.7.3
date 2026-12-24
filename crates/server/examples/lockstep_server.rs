//! The dedicated server for tools/test_server_session_parity.py, one tick per request, so that a busy machine changes nothing.
//!
//! `lockstep_server DIR TICKS`: prints the game port and the control port. Every byte on the control connection runs one
//! tick and is answered with one byte. Ends with the connection, on a stop command, or after TICKS.

use melon_server::Server;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, dir, ticks] = &args[..] else { panic!("usage: lockstep_server DIR TICKS") };
    let mut server = Server::start(&PathBuf::from(dir))?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    println!("{} {}", server.address()?.port(), listener.local_addr()?.port());
    let (mut control, _) = listener.accept()?;
    control.set_nodelay(true)?;
    // Not a read with a time limit: on Windows such a socket is of no use after the limit has passed once.
    control.set_nonblocking(true)?;
    let mut left: u32 = ticks.parse().expect("a number of ticks");
    let mut byte = [0];
    while left > 0 && !server.is_stopping() {
        server.pump();
        match control.read(&mut byte) {
            Ok(0) => {
                eprintln!("the client has closed the control connection");
                break;
            }
            Ok(_) => {
                left -= 1;
                server.pump();
                server.tick();
                if server.is_stopping() {
                    break;
                }
                control.write_all(&byte)?;
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_micros(200)),
            Err(e) => {
                eprintln!("control connection: {e}");
                break;
            }
        }
    }
    eprintln!("{left} ticks were left");
    let stopped = server.is_stopping();
    server.shut_down();
    std::process::exit(if stopped { 0 } else { 3 });
}
