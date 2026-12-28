//! Games on this network. A host listens on every address that it has, and answers from the one that it was
//! asked at. Whoever looks for games asks through every adapter, so the same game is often found in several
//! ways, for example also through a private network. Then this measures all of them and takes the best.

use crate::{
    adapters::{Adapter, Address, Watch},
    wire::{Letter, Watcher, Wire, now},
};
use boomboom_net::{Found, PORT, PORTS, Shortcut, ask, found, secret};
use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket},
    sync::{Arc, Mutex, Weak},
};

/// For neighbours, as version 6 of the protocol has no way to ask everybody. "boom" as numbers.
const GROUP: Ipv6Addr = Ipv6Addr::new(0xff12, 0, 0, 0, 0, 0, 0x626f, 0x6f6d);

/// Seconds between questions, at first and later. A game that no longer answers disappears after a while.
const HURRY: f64 = 0.2;
const ASK_EVERY: f64 = 1.0;
const FORGET_AFTER: f64 = 3.5;
/// The latest measurements that count.
const SAMPLES: usize = 9;
const MOST_GAMES: usize = 200;
const MOST_ROUTES: usize = 40;

// --- Hosting -------------------------------------------------------------------------------------

/// Passes on what guests press while the game is still busy with its picture.
#[derive(Default)]
struct Passage {
    shortcut: Shortcut,
    /// Where each of them came in. A door that is closed must not stay open because of this.
    ways: HashMap<SocketAddr, Weak<UdpSocket>>,
}

fn watcher(passage: &Arc<Mutex<Passage>>) -> Watcher {
    let passage = passage.clone();
    Arc::new(move |from, bytes| {
        let mut passage = passage.lock().unwrap_or_else(|e| e.into_inner());
        for (to, bytes) in passage.shortcut.pass(from, bytes) {
            if let Some(socket) = passage.ways.get(&to).and_then(Weak::upgrade) {
                // If it gets lost, the host says the same in a moment.
                _ = socket.send_to(&bytes, to);
            }
        }
    })
}

struct Door {
    address: Address,
    wire: Wire,
    /// Hears questions to everybody. On Windows the other one does that too.
    ear: Option<Wire>,
}

/// Where guests from this network come in.
pub struct Reception {
    pub port: u16,
    doors: Vec<Door>,
    /// Where everybody came in last.
    came: HashMap<SocketAddr, IpAddr>,
    passage: Arc<Mutex<Passage>>,
    watch: Watch,
    /// The keys of adapters that are not used.
    off: Vec<String>,
}

/// Those that count, and always this computer itself.
fn addresses(adapters: &[Adapter], off: &[String]) -> Vec<Address> {
    let here = Address { ip: Ipv4Addr::LOCALHOST.into(), prefix: 8, scope: 0 };
    let used = adapters.iter().filter(|a| !off.contains(&a.key)).flat_map(|a| a.addresses.iter().copied());
    std::iter::once(here).chain(used.filter(|a| !a.ip.is_loopback())).collect()
}

fn open_door(address: Address, port: u16, passage: &Arc<Mutex<Passage>>) -> std::io::Result<Door> {
    let wire = Wire::open_watched(address.with_port(port), Some(watcher(passage)))?;
    let everybody: Option<SocketAddr> = match address.ip {
        IpAddr::V4(_) => address.broadcast().map(|all| (all, port).into()),
        IpAddr::V6(_) => address.is_link_local().then(|| SocketAddrV6::new(GROUP, port, 0, address.scope).into()),
    };
    // Only Windows passes on what was meant for everybody to those with an address of their own. If two
    // adapters are in the same network, one ear is enough, and there can be no other.
    let ear = if cfg!(windows) { None } else { everybody.and_then(|all| Wire::open(all).ok()) };
    if address.ip.is_ipv6() && address.is_link_local() {
        _ = ear.as_ref().unwrap_or(&wire).socket().join_multicast_v6(&GROUP, address.scope);
    }
    Ok(Door { address, wire, ear })
}

impl Reception {
    pub fn open(off: &[String]) -> Option<Self> {
        let watch = Watch::new(now());
        let wanted = addresses(&watch.all, off);
        let passage = Arc::default();
        for port in PORT..PORT + PORTS {
            // If somebody else has the port anywhere, the next one is better than half of them.
            let doors: Vec<_> = wanted.iter().map(|a| open_door(*a, port, &passage)).collect();
            let is_taken = |d: &std::io::Result<Door>| d.as_ref().is_err_and(|e| matches!(e.kind(), std::io::ErrorKind::AddrInUse | std::io::ErrorKind::PermissionDenied));
            if doors.iter().any(is_taken) || doors.iter().all(Result::is_err) {
                continue;
            }
            return Some(Reception { port, doors: doors.into_iter().flatten().collect(), came: HashMap::new(), passage, watch, off: off.to_vec() });
        }
        None
    }

    /// Adapters come and go, and so do doors. The others stay open.
    pub fn look(&mut self, now: f64, off: &[String]) {
        if !self.watch.look(now) && self.off == off {
            return;
        }
        self.off = off.to_vec();
        let wanted = addresses(&self.watch.all, off);
        self.doors.retain(|d| wanted.contains(&d.address));
        for address in wanted {
            if self.doors.iter().all(|d| d.address != address) {
                self.doors.extend(open_door(address, self.port, &self.passage));
            }
        }
    }

    pub fn adapters(&self) -> &[Adapter] {
        &self.watch.all
    }

    /// Together with the door where each came in.
    pub fn receive(&mut self) -> Vec<(IpAddr, Letter)> {
        let mut all = vec![];
        for door in &mut self.doors {
            let heard = door.ear.iter_mut().flat_map(Wire::receive);
            all.extend(door.wire.receive().into_iter().chain(heard).map(|l| (door.address.ip, l)));
        }
        all
    }
    /// From now on they get answers from this door. Somebody who looks for games asks at all of them, so this
    /// goes before every message.
    pub fn let_in(&mut self, door: IpAddr, from: SocketAddr) {
        if self.came.len() > 5000 {
            self.came.clear(); // Friends say something again soon.
        }
        self.came.insert(from, door);
    }

    /// From now on guests hear of each other's presses at once, and not only with the next picture of the host.
    pub fn pass_on(&mut self, shortcut: Shortcut) {
        let ways = |to: SocketAddr| Some((to, Arc::downgrade(self.doors[self.door_to(to)?].wire.socket())));
        let ways = shortcut.addresses().filter_map(ways).collect();
        let mut passage = self.passage.lock().unwrap_or_else(|e| e.into_inner());
        passage.shortcut.renew(shortcut);
        passage.ways = ways;
    }

    fn door_to(&self, to: SocketAddr) -> Option<usize> {
        let door = self.came.get(&to).and_then(|ip| self.doors.iter().position(|d| d.address.ip == *ip));
        door.or_else(|| self.doors.iter().position(|d| d.address.ip.is_ipv4() == to.is_ipv4() && d.address.ip.is_loopback() == to.ip().is_loopback()))
    }

    pub fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        if let Some(door) = self.door_to(to) {
            self.doors[door].wire.send(to, bytes);
        }
    }
}

// --- Looking for games ---------------------------------------------------------------------------

/// Looks through one address of this computer.
struct Eye {
    address: Address,
    /// How much its adapter matters, the most important ones first.
    rank: usize,
    adapter: String,
    has_gateway: bool,
    wire: Wire,
    /// The question to everybody.
    nonce: u64,
}

/// One way to a game.
struct Route {
    own: IpAddr,
    to: SocketAddr,
    /// Seconds there and back, the latest ones.
    samples: VecDeque<f64>,
    seen: f64,
    /// The last question to this address alone, and when that was.
    nonce: u64,
    asked: f64,
}

impl Route {
    /// There and back, without the ones that took unusually long.
    fn ping(&self) -> Option<f64> {
        let mut sorted: Vec<f64> = self.samples.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        sorted.get(sorted.len() / 2).copied()
    }
    /// A steady connection is better than one that is only fast now and then.
    fn cost(&self) -> Option<f64> {
        let ping = self.ping()?;
        let unrest = self.samples.iter().map(|s| (s - ping).abs()).sum::<f64>() / self.samples.len() as f64;
        Some(ping + 2.0 * unrest)
    }
}

struct Spotted {
    host: u64,
    found: Found,
    routes: Vec<Route>,
    /// What somebody chose instead of the best one.
    choice: Option<(IpAddr, SocketAddr)>,
}

/// A game on this network, for the menus.
#[derive(Clone, PartialEq, Debug)]
pub struct Game {
    /// The same for as long as it is there.
    pub host: u64,
    pub found: Found,
    /// All ways to it, the best one first.
    pub routes: Vec<Way>,
    /// Which of them to take.
    pub chosen: usize,
    pub is_chosen_by_hand: bool,
}

/// How to get to a game.
#[derive(Clone, PartialEq, Debug)]
pub struct Way {
    pub own: IpAddr,
    pub to: SocketAddr,
    /// The adapter of this computer that it goes through.
    pub adapter: String,
    pub has_gateway: bool,
    /// Seconds there and back.
    pub ping: Option<f64>,
}

impl Game {
    pub fn way(&self) -> &Way {
        &self.routes[self.chosen]
    }
}

pub struct Seeker {
    eyes: Vec<Eye>,
    watch: Watch,
    began: f64,
    last: f64,
    games: Vec<Spotted>,
}

/// Which way is the best: what is about as fast as the fastest counts as equal, and then the adapter that
/// matters most wins, and the kind of address that people know.
fn best(routes: &[(usize, SocketAddr, Option<f64>)]) -> Vec<usize> {
    let fastest = routes.iter().filter_map(|r| r.2).fold(f64::INFINITY, f64::min);
    let key = |i: usize| {
        let (rank, to, cost) = routes[i];
        let is_slow = cost.is_none_or(|c| c > fastest * 1.25 + 0.001);
        let is_local = matches!(to.ip(), IpAddr::V6(ip) if ip.is_unicast_link_local());
        (is_slow, if is_slow { cost.unwrap_or(f64::INFINITY) } else { 0.0 }, to.ip().is_loopback(), rank, to.is_ipv6(), is_local, to)
    };
    let mut order: Vec<usize> = (0..routes.len()).collect();
    order.sort_by(|a, b| key(*a).partial_cmp(&key(*b)).expect("no number is missing"));
    order
}

impl Seeker {
    pub fn new() -> Self {
        let now = now();
        let mut seeker = Seeker { eyes: vec![], watch: Watch::new(now), began: now, last: f64::MIN, games: vec![] };
        seeker.open_eyes();
        seeker
    }

    fn open_eyes(&mut self) {
        let mut wanted: Vec<(usize, &Adapter, Address)> = vec![];
        for (rank, adapter) in self.watch.all.iter().enumerate() {
            let is_good = |a: &&Address| a.ip.is_ipv4() || a.is_link_local();
            wanted.extend(adapter.addresses.iter().filter(is_good).map(|a| (rank, adapter, *a)));
        }
        let here = Adapter { key: String::new(), name: "This Computer".into(), has_gateway: false, addresses: vec![] };
        if wanted.iter().all(|w| !w.2.ip.is_loopback()) {
            wanted.push((usize::MAX, &here, Address { ip: Ipv4Addr::LOCALHOST.into(), prefix: 8, scope: 0 }));
        }
        self.eyes.retain(|e| wanted.iter().any(|w| w.2 == e.address));
        for (rank, adapter, address) in wanted {
            if let Some(eye) = self.eyes.iter_mut().find(|e| e.address == address) {
                (eye.rank, eye.adapter, eye.has_gateway) = (rank, adapter.name.clone(), adapter.has_gateway);
            } else if let Ok(wire) = Wire::open(address.with_port(0)) {
                _ = wire.socket().set_broadcast(true);
                self.eyes.push(Eye { address, rank, adapter: adapter.name.clone(), has_gateway: adapter.has_gateway, wire, nonce: secret() });
            }
        }
        for game in &mut self.games {
            game.routes.retain(|r| self.eyes.iter().any(|e| e.address.ip == r.own));
        }
    }

    pub fn look(&mut self) {
        let start = now();
        if self.watch.look(start) {
            self.open_eyes();
        }
        self.listen();
        let every = if start - self.began < 1.5 { 0.4 } else { ASK_EVERY };
        if start - self.last > every {
            self.last = start;
            for eye in &mut self.eyes {
                eye.call();
            }
        }
        for route in self.games.iter_mut().flat_map(|g| &mut g.routes) {
            let every = if route.samples.len() < 5 { HURRY } else { ASK_EVERY };
            if let Some(eye) = self.eyes.iter_mut().find(|e| e.address.ip == route.own).filter(|_| start - route.asked > every) {
                (route.nonce, route.asked) = (secret(), now());
                eye.wire.send(route.to, &ask(route.nonce));
            }
        }
        self.games.retain_mut(|g| {
            g.routes.retain(|r| start - r.seen < FORGET_AFTER);
            !g.routes.is_empty()
        });
    }

    fn listen(&mut self) {
        for eye in &mut self.eyes {
            for letter in eye.wire.receive() {
                let own = eye.address.ip;
                let known = self.games.iter_mut().find_map(|g| {
                    let route = g.routes.iter_mut().find(|r| (r.own, r.to) == (own, letter.from))?;
                    let found = found(&letter.bytes, route.nonce)?;
                    Some((g.host, route, found))
                });
                if let Some((host, route, new)) = known {
                    if id(&new, letter.from) == host {
                        route.seen = letter.at;
                        route.samples.push_back((letter.at - route.asked - new.kept).max(0.0));
                        if route.samples.len() > SAMPLES {
                            route.samples.pop_front();
                        }
                        // Not a second time, if the answer comes twice.
                        route.nonce = secret();
                        if let Some(game) = self.games.iter_mut().find(|g| g.host == host) {
                            game.found = new;
                        }
                    }
                    continue;
                }
                let Some(new) = found(&letter.bytes, eye.nonce) else { continue };
                let host = id(&new, letter.from);
                // It may have been restarted, or there is another game now.
                for game in self.games.iter_mut().filter(|g| g.host != host) {
                    game.routes.retain(|r| (r.own, r.to) != (own, letter.from));
                }
                let game = match self.games.iter().position(|g| g.host == host) {
                    Some(i) => &mut self.games[i],
                    None if self.games.len() < MOST_GAMES => self.games.push_mut(Spotted { host, found: new, routes: vec![], choice: None }),
                    None => continue,
                };
                game.found = new;
                match game.routes.iter().position(|r| (r.own, r.to) == (own, letter.from)) {
                    // How long this took says little, as some networks hold back what is for everybody.
                    Some(i) => game.routes[i].seen = letter.at,
                    None if game.routes.len() < MOST_ROUTES => {
                        game.routes.push(Route { own, to: letter.from, samples: VecDeque::new(), seen: letter.at, nonce: secret(), asked: f64::MIN });
                    }
                    None => {}
                }
            }
        }
        self.games.retain(|g| !g.routes.is_empty());
    }

    /// Those that were there first stay first, so that nothing moves away under the mouse.
    pub fn games(&self) -> Vec<Game> {
        let show = |g: &Spotted| {
            let eye = |r: &Route| self.eyes.iter().find(|e| e.address.ip == r.own);
            let routes: Vec<_> = g.routes.iter().map(|r| (eye(r).map_or(usize::MAX, |e| e.rank), r.to, r.cost())).collect();
            let ways: Vec<Way> = best(&routes).into_iter().map(|i| {
                let r = &g.routes[i];
                Way { own: r.own, to: r.to, adapter: eye(r).map_or(String::new(), |e| e.adapter.clone()), has_gateway: eye(r).is_some_and(|e| e.has_gateway), ping: r.ping() }
            }).collect();
            let by_hand = g.choice.and_then(|c| ways.iter().position(|w| (w.own, w.to) == c));
            Game { host: g.host, found: g.found, routes: ways, chosen: by_hand.unwrap_or(0), is_chosen_by_hand: by_hand.is_some() }
        };
        self.games.iter().map(show).collect()
    }

    /// With `None` the best one counts again.
    pub fn choose(&mut self, host: u64, choice: Option<(IpAddr, SocketAddr)>) {
        self.games.iter_mut().filter(|g| g.host == host).for_each(|g| g.choice = choice);
    }
}

/// Older versions have no number.
fn id(found: &Found, from: SocketAddr) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    if found.host != 0 {
        return found.host;
    }
    let mut hasher = DefaultHasher::new();
    from.hash(&mut hasher);
    hasher.finish()
}

impl Eye {
    /// Asks everybody that can be reached from here.
    fn call(&mut self) {
        self.nonce = secret();
        let question = ask(self.nonce);
        for port in PORT..PORT + PORTS {
            match self.address.ip {
                IpAddr::V4(ip) if ip.is_loopback() => self.wire.send((ip, port).into(), &question),
                IpAddr::V4(_) => {
                    if let Some(all) = self.address.broadcast() {
                        self.wire.send((all, port).into(), &question);
                    }
                    self.wire.send((Ipv4Addr::BROADCAST, port).into(), &question);
                }
                IpAddr::V6(_) => self.wire.send(SocketAddrV6::new(GROUP, port, 0, self.address.scope).into(), &question),
            }
        }
    }
}

/// Without the usual port.
pub fn show_address(address: SocketAddr) -> String {
    if address.port() == PORT { address.ip().to_string() } else { address.to_string() }
}

/// An address as people type it: numbers of both kinds or a name, with or without a port.
pub fn parse_address(text: &str) -> Option<(String, u16)> {
    let text = text.trim();
    if let Ok(ip) = text.parse::<IpAddr>() {
        return (!ip.is_unspecified()).then(|| (ip.to_string(), PORT));
    }
    let is_v6 = |t: &str| t.split_once('%').map_or(t, |p| p.0).parse::<Ipv6Addr>().is_ok_and(|ip| !ip.is_unspecified());
    if is_v6(text) {
        return Some((text.into(), PORT));
    }
    let (host, port) = match text.rsplit_once(':') {
        Some((host, port)) if !text.ends_with(']') => (host, port.parse().ok().filter(|p| *p != 0)?),
        _ => (text, PORT),
    };
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return is_v6(inner).then(|| (inner.into(), port));
    }
    let is_word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    let is_numbers = host.chars().all(|c| c.is_ascii_digit() || c == '.');
    let is_fine = if is_numbers { host.parse::<Ipv4Addr>().is_ok_and(|ip| !ip.is_unspecified()) } else { host.trim_end_matches('.').split('.').all(is_word) };
    is_fine.then(|| (host.into(), port))
}

#[cfg(test)]
mod tests {
    use super::*;
    use boomboom_net::Host;

    /// This computer has an address for everybody in it as well, but only Linux passes on what it gets.
    #[test]
    #[cfg(target_os = "linux")]
    fn questions_to_everybody_are_heard() {
        let own = Address { ip: Ipv4Addr::LOCALHOST.into(), prefix: 8, scope: 0 };
        for _ in 0..3 {
            // The same port again, as nothing may stay open.
            let port = PORT + PORTS + 7;
            let mut door = open_door(own, port, &Arc::default()).unwrap();
            let mut guest = Wire::open((own.ip, 0).into()).unwrap();
            guest.socket().set_broadcast(true).unwrap();
            guest.send((own.broadcast().unwrap(), port).into(), b"anybody?");
            guest.send((own.ip, port).into(), b"you?");
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert_eq!(door.ear.as_mut().unwrap().receive().iter().map(|l| &l.bytes[..]).collect::<Vec<_>>(), [b"anybody?"]);
            assert_eq!(door.wire.receive().iter().map(|l| &l.bytes[..]).collect::<Vec<_>>(), [b"you?"]);
        }
    }

    #[test]
    fn addresses_can_be_typed_in_many_ways() {
        let show = |text| parse_address(text).map(|(host, port)| format!("{host} {port}"));
        for (text, result) in [
            ("192.168.1.5", "192.168.1.5 26260"),
            (" 192.168.1.5:7 ", "192.168.1.5 7"),
            ("fe80::1", "fe80::1 26260"),
            ("fe80::1%12", "fe80::1%12 26260"),
            ("[2001:db8::5]:7", "2001:db8::5 7"),
            ("[2001:db8::5]", "2001:db8::5 26260"),
            ("Living-Room", "Living-Room 26260"),
            ("play.example.com:7", "play.example.com 7"),
        ] {
            assert_eq!(show(text).as_deref(), Some(result), "{text}");
        }
        for bad in ["", " ", "192.168.1", "1.2.3.400", "0.0.0.0", "::", "1.2.3.4:0", "1.2.3.4:99999", "home:", "a b", "a..b", "[1.2.3.4]:5", "http://x"] {
            assert_eq!(show(bad), None, "{bad}");
        }
        assert_eq!(show_address("192.168.1.5:26260".parse().unwrap()), "192.168.1.5");
        assert_eq!(show_address("192.168.1.5:7".parse().unwrap()), "192.168.1.5:7");
    }

    #[test]
    fn the_best_way_is_steady_and_goes_through_the_main_adapter() {
        let to = |text: &str| -> SocketAddr { text.parse().unwrap() };
        let (lan, vpn, v6, here) = (to("10.30.0.183:26260"), to("100.115.97.246:26260"), to("[fe80::2%7]:26260"), to("127.0.0.1:26260"));
        let first = |routes: &[(usize, SocketAddr, Option<f64>)]| routes[best(routes)[0]].1;
        // About the same: the adapter with the gateway, and the usual kind of address.
        assert_eq!(first(&[(3, vpn, Some(0.0004)), (0, v6, Some(0.0005)), (0, lan, Some(0.0009)), (usize::MAX, here, Some(0.0001))]), lan);
        // Not if it is much slower, for example by radio while there is a cable as well.
        assert_eq!(first(&[(3, vpn, Some(0.002)), (0, lan, Some(0.030))]), vpn);
        assert_eq!(first(&[(3, vpn, Some(0.030)), (0, lan, Some(0.032))]), lan);
        // What has not been measured yet comes last.
        assert_eq!(first(&[(0, lan, None), (3, vpn, Some(0.030))]), vpn);
        assert_eq!(first(&[(3, vpn, None), (0, lan, None)]), lan);

        let route = |samples: &[f64]| Route { own: lan.ip(), to: lan, samples: samples.iter().copied().collect(), seen: 0.0, nonce: 0, asked: 0.0 };
        let (steady, shaky) = (route(&[0.010; 9]), route(&[0.008, 0.009, 0.008, 0.050, 0.009, 0.070, 0.008, 0.009, 0.060]));
        assert!(shaky.ping() < steady.ping() && steady.cost() < shaky.cost());
        assert!(route(&[]).ping().is_none() && route(&[]).cost().is_none());
    }

    /// The game does nothing here, as if its picture took very long.
    #[test]
    fn presses_are_passed_on_while_the_host_is_busy() {
        use boomboom_net::{Guest, Inputs};
        use boomboom_rules::{Config, Level};
        let _ports = crate::online::PORTS_IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let mut reception = Reception::open(&[]).unwrap();
        let to = SocketAddr::from((Ipv4Addr::LOCALHOST, reception.port));
        let mut host = Host::default();
        let mut guests = [0; 2].map(|_| (Wire::toward(to.ip()).unwrap(), Guest::new(to, 1, None, now())));
        let send = |(wire, guest): &mut (Wire, Guest), held: bool| {
            let mut own = Inputs::default();
            own[0].held[3] = held;
            guest.play(now(), &own);
            guest.tell(now());
            guest.take_messages().iter().for_each(|bytes| wire.send(to, bytes));
        };
        let pause = || std::thread::sleep(std::time::Duration::from_millis(5));
        for i in 0..300 {
            for (door, letter) in reception.receive() {
                reception.let_in(door, letter.from);
                host.receive(letter.from, &letter.bytes, letter.at);
            }
            if i == 60 {
                host.arrange(&[false; boomboom_rules::MAX_PLAYERS]);
                assert_eq!(host.players(), 2);
                let config = Config { level: Level::Temple, players: 2, width: 21, height: 11, veteran: false, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() };
                host.start(config, 1, [0, 0]);
            }
            host.play(now(), 0.005, &Inputs::default(), |_, _| {});
            host.tell(now(), false, &[0; boomboom_rules::MAX_PLAYERS], 0);
            host.take_messages(now()).iter().for_each(|(to, bytes)| reception.send(*to, bytes));
            reception.pass_on(host.shortcut());
            for guest in &mut guests {
                guest.0.receive().iter().for_each(|l| guest.1.receive(l.from, &l.bytes, l.at));
                send(guest, false);
            }
            pause();
        }
        guests[1].0.receive().iter().for_each(|l| guests[1].1.receive(l.from, &l.bytes, l.at));
        assert!(guests.iter().all(|g| g.1.game().is_some_and(|g| g.world().now > 0)));
        // From here on the host does not get to do anything.
        let start = now();
        let heard = loop {
            send(&mut guests[0], true);
            pause();
            if let Some(letter) = guests[1].0.receive().first() {
                break letter.at - start;
            }
            assert!(now() - start < 2.0, "nothing arrives");
        };
        println!("after {:.1} ms", heard * 1000.0);
    }

    /// Only within this computer, as tests must not leave it.
    #[test]
    fn games_are_found_and_measured() {
        let _ports = crate::online::PORTS_IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let mut receptions = [Reception::open(&[]).unwrap(), Reception::open(&[]).unwrap()];
        assert_ne!(receptions[0].port, receptions[1].port);
        let mut hosts = [Host::default(), Host::default()];
        hosts[1].set_name([1, 2]);
        hosts[1].set_password(Some("tiger482".into()));
        let mut seeker = Seeker::new();
        let start = now();
        while now() - start < 1.6 {
            seeker.look();
            for (reception, host) in receptions.iter_mut().zip(&mut hosts) {
                // Slow pictures, which must not count.
                for (door, letter) in reception.receive() {
                    reception.let_in(door, letter.from);
                    host.receive(letter.from, &letter.bytes, letter.at);
                    host.take_messages(now()).iter().for_each(|(to, bytes)| reception.send(*to, bytes));
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        let games = seeker.games();
        assert_eq!(games.len(), 2);
        let locked = games.iter().find(|g| g.found.is_locked).unwrap();
        assert_eq!((locked.found.name, locked.found.same_version, locked.way().to.port()), ([1, 2], true, receptions[1].port));
        for game in &games {
            let ping = game.way().ping.unwrap() * 1000.0;
            println!("{ping} ms");
            assert!(ping < 5.0, "{ping} ms within this computer");
        }
    }
}
