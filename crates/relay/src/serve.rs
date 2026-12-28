//! The socket and the clock.

use crate::{Relay, Settings};
use boomboom_net::{
    relay::{FromRelay, Stats, ToRelay},
    secret,
};
use std::{
    io::{Error, ErrorKind},
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// A little more than the longest allowed message, to notice longer ones.
const BUFFER: usize = 1500;

pub struct Server {
    socket: UdpSocket,
    relay: Relay,
    stop: Arc<AtomicBool>,
}

impl Server {
    pub fn bind(settings: &Settings) -> std::io::Result<Self> {
        let socket = UdpSocket::bind((settings.address, settings.port)).map_err(|e| match e.kind() {
            ErrorKind::AddrInUse => Error::new(e.kind(), format!("UDP port {} is in use, perhaps by another relay", settings.port)),
            _ => e,
        })?;
        socket.set_read_timeout(Some(Duration::from_millis(200)))?;
        Ok(Server { socket, relay: Relay::new(settings.clone()), stop: Arc::default() })
    }

    pub fn address(&self) -> std::io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// Set this to end [`Server::run`].
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    /// Only comes back when it is told to stop, or when the socket is broken.
    pub fn run(mut self) -> std::io::Result<()> {
        let own = self.address()?.ip();
        let start = Instant::now();
        let mut buffer = [0; BUFFER];
        let mut failures = 0;
        while !self.stop.load(Ordering::Relaxed) {
            let received = self.socket.recv_from(&mut buffer);
            let now = start.elapsed().as_secs_f64();
            match received {
                Ok((length, from)) => {
                    failures = 0;
                    let is_own = from.ip().is_loopback() || from.ip() == own;
                    self.relay.receive(from, &buffer[..length], is_own, now);
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                // Windows reports here that an earlier message found nobody, or that one was too long.
                Err(e) => {
                    failures += 1;
                    if failures > 100_000 {
                        return Err(e);
                    }
                }
            }
            self.relay.sweep(now);
            for (to, bytes) in self.relay.take_messages() {
                // Whatever gets lost is said again anyway.
                _ = self.socket.send_to(&bytes, to);
            }
        }
        Ok(())
    }
}

/// Asks the relay on this computer what it is doing.
pub fn ask_stats(settings: &Settings) -> Option<Stats> {
    let address = if settings.address.is_unspecified() { Ipv4Addr::LOCALHOST } else { settings.address };
    let socket = UdpSocket::bind((address, 0)).ok()?;
    socket.set_read_timeout(Some(Duration::from_millis(500))).ok()?;
    let asked = secret();
    socket.send_to(&ToRelay::Stats { nonce: asked }.write(), (address, settings.port)).ok()?;
    let mut buffer = [0; BUFFER];
    let (length, _) = socket.recv_from(&mut buffer).ok()?;
    match FromRelay::read(&buffer[..length])? {
        FromRelay::Stats { nonce, stats } if nonce == asked => Some(stats),
        _ => None,
    }
}

fn plural(n: u64, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// Pairs of a title and what to say about it.
pub fn describe(s: &Stats) -> Vec<(&'static str, String)> {
    let (days, hours, minutes) = (s.uptime / 86400, s.uptime / 3600 % 24, s.uptime / 60 % 60);
    let [a, b, c] = s.release;
    let size = match s.bytes as f64 {
        n if n < 1e6 => format!("{:.0} KB", n / 1e3),
        n if n < 1e9 => format!("{:.1} MB", n / 1e6),
        n => format!("{:.1} GB", n / 1e9),
    };
    vec![
        ("Version", format!("{a}.{b}.{c}")),
        ("Running for", if days > 0 { format!("{}, {hours} h", plural(days, "day")) } else { format!("{hours} h {minutes} min") }),
        ("Games now", format!("{}, {} with a password, {} playing", s.games, s.locked, s.playing)),
        ("In them", format!("{} on {}", plural(s.players as u64, "player"), plural((s.games + s.guests) as u64, "computer"))),
        ("Games since start", s.hosted.to_string()),
        ("Traffic since start", format!("{size} in {}", plural(s.messages, "message"))),
        ("Messages refused", s.dropped.to_string()),
    ]
}
