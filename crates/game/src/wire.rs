//! Sockets that know when something arrived. The game only looks at its messages once per picture, and up to
//! then a message has waited for longer than most of them travel.

use std::{
    io::{Error, ErrorKind},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, SyncSender, TrySendError, sync_channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// Tests stay inside this computer. Otherwise they would wake up the firewall.
pub const STAYS_HERE: bool = cfg!(any(test, feature = "capture"));

/// Messages that wait at once, at the most. More are not from friends.
const MOST_WAITING: usize = 2000;

/// The clock of everything that has to do with other computers, in seconds.
pub fn now() -> f64 {
    since_start(Instant::now())
}
fn since_start(at: Instant) -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    at.saturating_duration_since(*START.get_or_init(Instant::now)).as_secs_f64()
}

pub struct Letter {
    pub from: SocketAddr,
    pub bytes: Vec<u8>,
    /// When it arrived. See [`now`].
    pub at: f64,
}

/// Sees every message as soon as it has arrived.
pub type Watcher = Arc<dyn Fn(SocketAddr, &[u8]) + Send + Sync>;

pub struct Wire {
    socket: Arc<UdpSocket>,
    /// Never locked, but without that it could not be part of what the systems share.
    inbox: Mutex<Receiver<Letter>>,
    is_closed: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
    #[cfg(feature = "capture")]
    slow: crate::capture::Slow,
}

fn read(socket: &UdpSocket, is_closed: &AtomicBool, outbox: &SyncSender<Letter>, watcher: Option<Watcher>) {
    let mut buffer = [0; 2048];
    loop {
        let result = socket.recv_from(&mut buffer);
        let at = now();
        if is_closed.load(Ordering::Acquire) {
            return;
        }
        match result {
            Ok((length, from)) => {
                let letter = Letter { from, bytes: buffer[..length].to_vec(), at };
                if let Err(TrySendError::Disconnected(_)) = outbox.try_send(letter) {
                    return;
                }
                if let Some(watcher) = &watcher {
                    watcher(from, &buffer[..length]);
                }
            }
            // Windows reports here that an earlier message did not find anybody.
            Err(e) if e.kind() == ErrorKind::ConnectionReset => {}
            // The network may come back, but there is no hurry.
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

impl Wire {
    /// With port 0 any that is free.
    pub fn open(address: SocketAddr) -> std::io::Result<Self> {
        Self::open_watched(address, None)
    }
    pub fn open_watched(address: SocketAddr, watcher: Option<Watcher>) -> std::io::Result<Self> {
        if STAYS_HERE && !address.ip().is_loopback() {
            return Err(Error::from(ErrorKind::AddrNotAvailable));
        }
        let socket = Arc::new(UdpSocket::bind(address)?);
        let (outbox, inbox) = sync_channel(MOST_WAITING);
        let is_closed = Arc::new(AtomicBool::new(false));
        let theirs = (socket.clone(), is_closed.clone());
        let reader = std::thread::Builder::new().name("network".into()).stack_size(128 * 1024).spawn(move || read(&theirs.0, &theirs.1, &outbox, watcher))?;
        Ok(Wire {
            socket,
            inbox: Mutex::new(inbox),
            is_closed,
            reader: Some(reader),
            #[cfg(feature = "capture")]
            slow: Default::default(),
        })
    }

    /// For talking to somebody at this address, by whatever way the system thinks best.
    pub fn toward(target: IpAddr) -> std::io::Result<Self> {
        let own: IpAddr = match target {
            IpAddr::V4(ip) if ip.is_loopback() || STAYS_HERE => Ipv4Addr::LOCALHOST.into(),
            IpAddr::V6(ip) if ip.is_loopback() || STAYS_HERE => Ipv6Addr::LOCALHOST.into(),
            IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
            IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
        };
        Self::open((own, 0).into())
    }

    pub fn socket(&self) -> &Arc<UdpSocket> {
        &self.socket
    }

    pub fn receive(&mut self) -> Vec<Letter> {
        #[cfg(feature = "capture")]
        self.send_late_ones();
        self.inbox.get_mut().unwrap_or_else(|e| e.into_inner()).try_iter().take(MOST_WAITING).collect()
    }

    pub fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        #[cfg(feature = "capture")]
        {
            self.slow.pass(to, bytes);
            self.send_late_ones();
        }
        // Whatever gets lost is said again anyway.
        #[cfg(not(feature = "capture"))]
        {
            _ = self.socket.send_to(bytes, to);
        }
    }

    #[cfg(feature = "capture")]
    fn send_late_ones(&mut self) {
        for (to, bytes) in self.slow.due() {
            _ = self.socket.send_to(&bytes, to);
        }
    }
}

impl Drop for Wire {
    /// The port has to be free again at once, so this wakes up whoever waits for messages.
    fn drop(&mut self) {
        self.is_closed.store(true, Ordering::Release);
        let Ok(mut own) = self.socket.local_addr() else { return };
        if own.ip().is_unspecified() {
            own.set_ip(if own.is_ipv4() { Ipv4Addr::LOCALHOST.into() } else { Ipv6Addr::LOCALHOST.into() });
        }
        _ = self.socket.send_to(&[], own);
        let Some(reader) = self.reader.take() else { return };
        for _ in 0..50 {
            if reader.is_finished() {
                _ = reader.join();
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        // The address has gone, and nothing can reach it any more. It ends by itself some time, or never.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_know_when_they_came() {
        let here = || Wire::open((Ipv4Addr::LOCALHOST, 0).into()).unwrap();
        let (mut a, mut b) = (here(), here());
        let to = b.socket().local_addr().unwrap();
        // On a busy computer the thread that listens may get its turn too late, but not every time.
        let mut tries = vec![];
        for _ in 0..20 {
            let sent = now();
            a.send(to, b"hello");
            // Nobody looks for a while.
            std::thread::sleep(Duration::from_millis(60));
            let mut letters = b.receive();
            while letters.is_empty() && now() - sent < 5.0 {
                std::thread::sleep(Duration::from_millis(10));
                letters = b.receive();
            }
            assert_eq!(letters.len(), 1);
            assert_eq!((&letters[0].bytes[..], letters[0].from), (&b"hello"[..], a.socket().local_addr().unwrap()));
            let took = letters[0].at - sent;
            assert!(took >= 0.0, "{took} s");
            if took < 0.03 {
                return;
            }
            tries.push(took);
        }
        panic!("they always came late: {tries:?} s");
    }

    #[test]
    fn ports_are_free_again_at_once() {
        let first = Wire::open((Ipv4Addr::LOCALHOST, 0).into()).unwrap();
        let address = first.socket().local_addr().unwrap();
        assert!(Wire::open(address).is_err());
        drop(first);
        for _ in 0..20 {
            drop(Wire::open(address).unwrap());
        }
    }
}
