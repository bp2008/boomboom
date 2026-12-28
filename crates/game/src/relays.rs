//! Finds servers by name, and measures how far away the relay servers are that somebody can choose from.

use crate::wire::{STAYS_HERE, Wire, now};
use boomboom_net::{
    relay::{RELAY_PORT, knock, knocked},
    secret,
};
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs},
    sync::{Arc, OnceLock},
};

const ASK_EVERY: f64 = 1.5;
/// After this without an answer a server counts as not there.
const PATIENCE: f64 = 4.0;
/// Names that nobody knows may be known later, once the network is there.
const LOOK_AGAIN_AFTER: f64 = 5.0;

/// The address of something by its name. Asking for that takes a while, so another thread does it.
pub struct Lookup {
    answer: Arc<OnceLock<Option<SocketAddr>>>,
    since: f64,
}

impl Lookup {
    pub fn start(find: impl FnOnce() -> Option<SocketAddr> + Send + 'static) -> Self {
        let answer = Arc::new(OnceLock::new());
        let place = answer.clone();
        let is_running = std::thread::Builder::new().name("lookup".into()).spawn(move || place.set(find())).is_ok();
        if !is_running {
            _ = answer.set(None);
        }
        Lookup { answer, since: now() }
    }
    /// Of a relay server.
    pub fn relay(server: &str) -> Self {
        let server = server.to_string();
        Self::start(move || find(&server))
    }
    /// `None` as long as there is no answer.
    pub fn answer(&self) -> Option<Option<SocketAddr>> {
        self.answer.get().copied()
    }
    pub fn is_old(&self, now: f64) -> bool {
        self.answer() == Some(None) && now - self.since > LOOK_AGAIN_AFTER
    }
}

/// Tests never ask anybody outside.
fn may_ask(host: &str) -> bool {
    !STAYS_HERE || host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// The address of a relay server by its name, which may have a port. This waits for the answer.
fn find(server: &str) -> Option<SocketAddr> {
    let (host, port) = split(server)?;
    if !may_ask(host) {
        return None;
    }
    (host, port).to_socket_addrs().ok()?.find(|a| a.is_ipv4() && !a.ip().is_unspecified())
}

/// Without a port it is the usual one.
fn split(server: &str) -> Option<(&str, u16)> {
    let (host, port) = match server.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().ok().filter(|p| *p != 0)?),
        None => (server, RELAY_PORT),
    };
    (!host.is_empty() && host.split('.').all(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))).then_some((host, port))
}

/// Whether this could be the address of a server.
pub fn is_server(text: &str) -> bool {
    split(text).is_some()
}

/// The same for any computer. Older kinds of addresses first, as those work everywhere.
pub fn find_computer(host: &str, port: u16) -> Option<SocketAddr> {
    if !may_ask(host) {
        return None;
    }
    let all: Vec<SocketAddr> = if host.contains(':') { format!("[{host}]:{port}").to_socket_addrs().ok()?.collect() } else { (host, port).to_socket_addrs().ok()?.collect() };
    all.iter().find(|a| a.is_ipv4()).or(all.first()).copied()
}

/// How a server is doing.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Health {
    /// Seconds there and back.
    pub ping: Option<f64>,
    pub trouble: Option<&'static str>,
}

struct Spot {
    server: String,
    lookup: Lookup,
    since: f64,
    nonce: u64,
    asked: f64,
    heard: f64,
    ping: Option<f64>,
    is_suitable: bool,
}

/// Asks all of them again and again.
#[derive(Default)]
pub struct Pinger {
    wire: Option<Wire>,
    spots: Vec<Spot>,
}

impl Pinger {
    pub fn look<'a>(&mut self, servers: impl Iterator<Item = &'a str> + Clone) {
        let time = now();
        self.spots.retain(|s| servers.clone().any(|server| server == s.server));
        for server in servers {
            if self.spots.iter().all(|s| s.server != server) {
                self.spots.push(Spot { server: server.into(), lookup: Lookup::relay(server), since: time, nonce: 0, asked: f64::MIN, heard: f64::MIN, ping: None, is_suitable: true });
            }
        }
        if self.wire.is_none() {
            self.wire = Wire::toward(Ipv4Addr::UNSPECIFIED.into()).ok();
        }
        let Some(wire) = &mut self.wire else { return };
        for letter in wire.receive() {
            let Some((nonce, is_suitable)) = knocked(&letter.bytes) else { continue };
            if let Some(spot) = self.spots.iter_mut().find(|s| s.nonce == nonce && s.lookup.answer() == Some(Some(letter.from))) {
                let took = (letter.at - spot.asked).max(0.0);
                spot.ping = Some(spot.ping.map_or(took, |before| before + (took - before) * 0.3));
                (spot.heard, spot.is_suitable, spot.nonce) = (letter.at, is_suitable, secret());
            }
        }
        for spot in &mut self.spots {
            if spot.lookup.is_old(time) {
                (spot.lookup, spot.since) = (Lookup::relay(&spot.server), time);
            }
            if let Some(Some(address)) = spot.lookup.answer().filter(|_| time - spot.asked > ASK_EVERY) {
                if spot.asked == f64::MIN {
                    spot.since = time; // its patience begins now
                }
                (spot.nonce, spot.asked) = (secret(), now());
                wire.send(address, &knock(spot.nonce));
            }
        }
    }

    pub fn health(&self, server: &str) -> Health {
        let Some(spot) = self.spots.iter().find(|s| s.server == server) else { return Health::default() };
        let is_silent = now() - spot.heard.max(spot.since) > PATIENCE;
        let trouble = match spot.lookup.answer() {
            Some(None) => Some("Not found"),
            Some(_) if is_silent => Some("No answer"),
            Some(_) if !spot.is_suitable => Some("Other version"),
            _ => None,
        };
        Health { ping: spot.ping.filter(|_| !is_silent), trouble }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_can_have_a_port() {
        let show = |text: &str| find(text).map(|a| a.to_string());
        assert_eq!(show("127.0.0.1").as_deref(), Some("127.0.0.1:26270"));
        assert_eq!(show("127.0.0.1:7").as_deref(), Some("127.0.0.1:7"));
        assert_eq!(show("localhost:7").as_deref(), Some("127.0.0.1:7"));
        for bad in ["", "10.0.0.1", "0.0.0.0", "127.0.0.1:0", "127.0.0.1:x", ":7"] {
            assert_eq!(show(bad), None, "{bad}");
        }
        assert!(is_server("play.example.com") && is_server("play.example.com:80") && !is_server("http://example.com") && !is_server("a b") && !is_server("a..b"));
    }

    #[test]
    fn servers_are_measured_all_the_time() {
        let settings = boomboom_relay::Settings { address: Ipv4Addr::LOCALHOST, port: 0, ..Default::default() };
        let server = boomboom_relay::Server::bind(&settings).unwrap();
        let (address, stop) = (server.address().unwrap().to_string(), server.stop_flag());
        let running = std::thread::spawn(|| server.run().unwrap());
        let mut pinger = Pinger::default();
        let start = now();
        let all = [address.as_str(), "nobody.example"];
        while now() - start < 1.0 && (pinger.health(&address).ping.is_none() || pinger.health(all[1]).trouble.is_none()) {
            pinger.look(all.into_iter());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let health = pinger.health(&address);
        assert!(health.trouble.is_none() && health.ping.is_some_and(|p| p < 0.05), "{health:?}");
        assert_eq!(pinger.health(all[1]), Health { ping: None, trouble: Some("Not found") });
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        running.join().unwrap();
    }
}
