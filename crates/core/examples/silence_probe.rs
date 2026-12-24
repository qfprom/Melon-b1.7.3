//! Probe for tools/test_net_silence_parity.py: one connection per argument, whose other end sends a keep-alive at each
//! of these seconds (`-` for never) and then says nothing. Prints when and why each connection ended.
//! `burstN` sends N packets at once and prints how many each tick takes.

use melon_core::net::connection::{CloseReason, Connection, READ_TIMED_OUT};
use melon_core::packets::Side;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(50);
const GIVE_UP: Duration = Duration::from_secs(90);

fn follow(times: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut server = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let mut client = Connection::new(listener.accept().unwrap().0, Side::Client).unwrap();
    if let Some(n) = times.strip_prefix("burst") {
        for _ in 0..n.parse().unwrap() {
            server.write_all(&[4, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
        }
        std::thread::sleep(Duration::from_secs(1));
        client.pump();
        return format!("{{\"ticks\":{:?}}}", [(); 5].map(|_| client.tick().len()));
    }
    let start = Instant::now();
    let mut times = times.split(',').filter_map(|t| t.parse().ok()).map(Duration::from_secs).peekable();
    while start.elapsed() < GIVE_UP {
        while times.next_if(|t| *t <= start.elapsed()).is_some() {
            server.write_all(&[0]).unwrap();
        }
        client.pump();
        client.tick();
        if client.is_over() {
            let why = match client.closed().unwrap() {
                CloseReason::Error(e) if e == READ_TIMED_OUT => format!("Internal exception: java.net.SocketTimeoutException: {e}"),
                other => other.to_string(),
            };
            return format!("{{\"seconds\":{},\"why\":\"{why}\"}}", start.elapsed().as_millis() as f64 / 1000.0);
        }
        std::thread::sleep(TICK);
    }
    format!("{{\"seconds\":null,\"why\":\"still open\"}}")
}

fn main() {
    let runs: Vec<_> = std::env::args().skip(1).map(|times| std::thread::spawn(move || follow(&times))).collect();
    for run in runs {
        println!("{}", run.join().unwrap());
    }
}
