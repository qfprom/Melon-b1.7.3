//! One TCP connection: packet queues, pacing, timeout and overflow, without threads.

use super::codec::StreamDecoder;
use crate::packets::{Packet, Side};
use std::collections::VecDeque;
use std::fmt;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// Ticks without any received packet before the game gives up.
pub const TIMEOUT_TICKS: u32 = 1200;
/// How long a connection stays after its last packet. The game waits two seconds.
pub const LINGER_TICKS: u32 = 40;
const LINGER: Duration = Duration::from_millis(50 * LINGER_TICKS as u64);
/// Reads per pump of a connection that nobody listens to any more.
const DRAIN_READS: usize = 16;
/// Estimated bytes in the send queue before the game gives up.
pub const OVERFLOW_BYTES: usize = 1 << 20;
/// The socket itself gives up after this long without a byte.
pub const READ_TIMEOUT: Duration = Duration::from_secs(30);
pub const READ_TIMED_OUT: &str = "Read timed out";
/// Packets handled per tick at most.
pub const PACKETS_PER_TICK: usize = 101;

/// Why a connection ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseReason {
    /// We closed it.
    Closed,
    EndOfStream,
    Timeout,
    Overflow,
    Error(String),
}

impl CloseReason {
    /// Language key that the game shows for this reason.
    pub fn key(&self) -> &'static str {
        match self {
            CloseReason::Closed => "disconnect.closed",
            CloseReason::EndOfStream => "disconnect.endOfStream",
            CloseReason::Timeout => "disconnect.timeout",
            CloseReason::Overflow => "disconnect.overflow",
            CloseReason::Error(_) => "disconnect.genericReason",
        }
    }
}

impl fmt::Display for CloseReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CloseReason::Error(e) => write!(f, "{}: {e}", self.key()),
            _ => f.write_str(self.key()),
        }
    }
}

pub struct Connection {
    stream: TcpStream,
    peer: SocketAddr,
    decoder: StreamDecoder,
    inbox: VecDeque<Packet>,
    /// Both queues carry the order of the `send` calls.
    urgent: VecDeque<(u64, Packet)>,
    bulk: VecDeque<(u64, Packet)>,
    next_order: u64,
    queued_bytes: usize,
    outgoing: Vec<u8>,
    sent: usize,
    silent_ticks: u32,
    last_read: Instant,
    finishing: bool,
    /// Everything is written and our half of the socket is closed.
    said_all: bool,
    closed: Option<CloseReason>,
}

impl Connection {
    /// `side` is our own end.
    pub fn new(stream: TcpStream, side: Side) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        Ok(Self {
            peer: stream.peer_addr()?,
            stream,
            decoder: StreamDecoder::new(side),
            inbox: VecDeque::new(),
            urgent: VecDeque::new(),
            bulk: VecDeque::new(),
            queued_bytes: 0,
            next_order: 0,
            outgoing: Vec::new(),
            sent: 0,
            silent_ticks: 0,
            last_read: Instant::now(),
            finishing: false,
            said_all: false,
            closed: None,
        })
    }

    pub fn peer(&self) -> SocketAddr {
        self.peer
    }

    pub fn closed(&self) -> Option<&CloseReason> {
        self.closed.as_ref()
    }

    /// Bulk packets that wait in the queue. The server stops sending chunks at 4.
    pub fn bulk_waiting(&self) -> usize {
        self.bulk.len()
    }

    pub fn send(&mut self, packet: Packet) {
        if self.finishing || self.closed.is_some() {
            return;
        }
        self.queued_bytes += packet.estimated_size() + 1;
        let queue = if packet.is_chunk_data() { &mut self.bulk } else { &mut self.urgent };
        queue.push_back((self.next_order, packet));
        self.next_order += 1;
    }

    /// Send a last packet and flush everything. Then only our half closes: a socket that goes away with unread data in
    /// it takes the last packet along. The connection counts as closed when the other end closes, so keep pumping it
    /// for [`LINGER_TICKS`] at most.
    pub fn finish(&mut self, last: Packet) {
        self.send(last);
        self.finishing = true;
        self.pump();
    }

    /// Leave a connection that has been told to [`Connection::finish`] to a thread of its own, which sees to it that
    /// the last packets arrive. It counts as closed here.
    pub fn linger(&mut self) {
        if self.closed.is_some() {
            return;
        }
        let Ok(stream) = self.stream.try_clone() else { return };
        self.closed = Some(CloseReason::Closed);
        let mut rest = Connection {
            stream,
            peer: self.peer,
            decoder: StreamDecoder::new(Side::Client),
            inbox: VecDeque::new(),
            urgent: std::mem::take(&mut self.urgent),
            bulk: std::mem::take(&mut self.bulk),
            next_order: self.next_order,
            queued_bytes: self.queued_bytes,
            outgoing: std::mem::take(&mut self.outgoing),
            sent: self.sent,
            silent_ticks: 0,
            last_read: self.last_read,
            finishing: true,
            said_all: self.said_all,
            closed: None,
        };
        std::thread::spawn(move || {
            let began = Instant::now();
            while rest.closed.is_none() && began.elapsed() < LINGER {
                rest.pump();
                std::thread::sleep(Duration::from_millis(5));
            }
        });
    }

    pub fn close(&mut self, reason: CloseReason) {
        if self.closed.is_none() {
            self.closed = Some(reason);
            let _ = self.stream.shutdown(std::net::Shutdown::Both);
        }
    }

    /// Move bytes both ways as far as the socket allows. Safe to call often.
    pub fn pump(&mut self) {
        if self.closed.is_some() {
            return;
        }
        if let Err(reason) = self.receive().and_then(|_| self.transmit()) {
            self.close(reason);
        }
    }

    fn receive(&mut self) -> Result<(), CloseReason> {
        let mut chunk = [0u8; 16384];
        let mut drained = 0;
        // Leave data in the socket while the inbox is far behind, so that a flood cannot fill the memory.
        while self.inbox.len() < PACKETS_PER_TICK * 10 {
            let ended = match self.stream.read(&mut chunk) {
                Ok(0) => true,
                // Nobody asks for what still comes in.
                Ok(_) if self.finishing => {
                    drained += 1;
                    if drained == DRAIN_READS {
                        return Ok(());
                    }
                    continue;
                }
                Ok(n) => {
                    self.last_read = Instant::now();
                    self.decoder.feed(&chunk[..n]);
                    false
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    let silent = self.last_read.elapsed() >= READ_TIMEOUT;
                    return if silent { Err(CloseReason::Error(READ_TIMED_OUT.into())) } else { Ok(()) };
                }
                Err(e) => return Err(CloseReason::Error(e.to_string())),
            };
            while let Some(packet) = self.decoder.next_packet().map_err(|e| CloseReason::Error(e.to_string()))? {
                self.inbox.push_back(packet);
            }
            if ended {
                return Err(if self.said_all { CloseReason::Closed } else { CloseReason::EndOfStream });
            }
        }
        Ok(())
    }

    fn transmit(&mut self) -> Result<(), CloseReason> {
        loop {
            if self.sent == self.outgoing.len() {
                self.outgoing.clear();
                self.sent = 0;
                if !self.fill()? {
                    if self.finishing && !self.said_all {
                        self.said_all = true;
                        let _ = self.stream.shutdown(std::net::Shutdown::Write);
                    }
                    return Ok(());
                }
            }
            match self.stream.write(&self.outgoing[self.sent..]) {
                Ok(0) => return Err(CloseReason::EndOfStream),
                Ok(n) => self.sent += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(e) => return Err(CloseReason::Error(e.to_string())),
            }
        }
    }

    /// Urgent packets overtake bulk data, one of each per round. Bulk data never overtakes an urgent packet: a chunk
    /// must not arrive before the packet that announces it.
    fn fill(&mut self) -> Result<bool, CloseReason> {
        while self.outgoing.len() < 32768 {
            let urgent = self.urgent.pop_front();
            let limit = self.urgent.front().map_or(u64::MAX, |(order, _)| *order);
            let bulk = if self.bulk.front().is_some_and(|(order, _)| *order < limit) { self.bulk.pop_front() } else { None };
            if urgent.is_none() && bulk.is_none() {
                break;
            }
            for (_, packet) in urgent.into_iter().chain(bulk) {
                self.queued_bytes -= packet.estimated_size() + 1;
                packet.encode(&mut self.outgoing).map_err(|e| CloseReason::Error(e.to_string()))?;
            }
        }
        Ok(!self.outgoing.is_empty())
    }

    /// Once per game tick, after `pump`: up to 101 received packets, plus the overflow and timeout checks.
    pub fn tick(&mut self) -> Vec<Packet> {
        if self.queued_bytes > OVERFLOW_BYTES {
            self.close(CloseReason::Overflow);
        }
        if self.inbox.is_empty() {
            self.silent_ticks += 1;
            if self.silent_ticks > TIMEOUT_TICKS {
                self.close(CloseReason::Timeout);
            }
        } else {
            self.silent_ticks = 0;
        }
        let n = self.inbox.len().min(PACKETS_PER_TICK);
        self.inbox.drain(..n).collect()
    }

    /// No more packets will come out of `tick`.
    pub fn is_over(&self) -> bool {
        self.closed.is_some() && self.inbox.is_empty()
    }
}
