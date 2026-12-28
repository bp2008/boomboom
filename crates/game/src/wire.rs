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

#[cfg(windows)]
fn receive(socket: &UdpSocket, buffer: &mut [u8]) -> std::io::Result<(usize, SocketAddr)> {
    socket.recv_from(buffer)
}

/// The same as the standard library has, which panics when a socket for version 6 has been shut down.
#[cfg(unix)]
fn receive(socket: &UdpSocket, buffer: &mut [u8]) -> std::io::Result<(usize, SocketAddr)> {
    use std::{mem::size_of, os::fd::AsRawFd};
    // SAFETY: all of it may be zero, there is room for every kind of address, and the system says which it was.
    unsafe {
        let mut place: libc::sockaddr_storage = std::mem::zeroed();
        let mut size = size_of::<libc::sockaddr_storage>() as libc::socklen_t;
        let length = libc::recvfrom(socket.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len(), 0, (&raw mut place).cast(), &mut size);
        if length < 0 {
            return Err(Error::last_os_error());
        }
        let from = match i32::from(place.ss_family) {
            libc::AF_INET => {
                let from = *(&raw const place).cast::<libc::sockaddr_in>();
                (Ipv4Addr::from_bits(u32::from_be(from.sin_addr.s_addr)), u16::from_be(from.sin_port)).into()
            }
            libc::AF_INET6 => {
                let from = *(&raw const place).cast::<libc::sockaddr_in6>();
                std::net::SocketAddrV6::new(from.sin6_addr.s6_addr.into(), u16::from_be(from.sin6_port), from.sin6_flowinfo, from.sin6_scope_id).into()
            }
            _ => return Err(ErrorKind::NotConnected.into()),
        };
        Ok((length as usize, from))
    }
}

fn read(socket: &UdpSocket, is_closed: &AtomicBool, outbox: &SyncSender<Letter>, watcher: Option<Watcher>) {
    let mut buffer = [0; 2048];
    loop {
        let result = receive(socket, &mut buffer);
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
            Err(e) if matches!(e.kind(), ErrorKind::ConnectionReset | ErrorKind::Interrupted) => {}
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
        // Those that only hear what is meant for everybody would not hear that. This wakes them up on Linux.
        #[cfg(unix)]
        unsafe {
            libc::shutdown(std::os::fd::AsRawFd::as_raw_fd(&*self.socket), libc::SHUT_RDWR);
        }
        let Some(reader) = self.reader.take() else { return };
        for _ in 0..50 {
            if reader.is_finished() {
                let result = reader.join();
                assert!(!cfg!(test) || result.is_ok(), "it panicked");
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
    fn version_6_works_as_well() {
        // Not every computer has it.
        let Ok(mut a) = Wire::open((Ipv6Addr::LOCALHOST, 0).into()) else { return };
        let mut b = Wire::open((Ipv6Addr::LOCALHOST, 0).into()).unwrap();
        a.send(b.socket().local_addr().unwrap(), b"hello");
        let start = now();
        let mut letters = vec![];
        while letters.is_empty() && now() - start < 5.0 {
            std::thread::sleep(Duration::from_millis(5));
            letters = b.receive();
        }
        assert_eq!((letters.len(), letters[0].from), (1, a.socket().local_addr().unwrap()));
        let address = a.socket().local_addr().unwrap();
        // Dropping them also looks whether all went well.
        drop((a, b));
        drop(Wire::open(address).unwrap());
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
