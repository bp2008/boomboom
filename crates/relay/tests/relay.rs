//! The server together with real hosts and guests, over connections inside this program.

use boomboom_net::{
    Guest, Host, Inputs, Reason,
    relay::{Client, Denial, FORMAT, FromRelay, Status, ToRelay, Trouble, is_behind, the_host},
};
use boomboom_relay::{Relay, Settings};
use boomboom_rules::{Config, Level, Rng};
use std::net::SocketAddr;

const FRAME: f64 = 1.0 / 60.0;

fn at(n: u8) -> SocketAddr {
    SocketAddr::from(([10, 0, 0, n], 5000))
}

struct Line {
    delay: f64,
    lost: u32,
}

struct Net {
    relay: Option<Relay>,
    now: f64,
    rng: Rng,
    line: Line,
    under_way: Vec<(f64, SocketAddr, bool, Vec<u8>)>,
}

impl Net {
    fn new() -> Self {
        Self::with(Settings::default())
    }
    fn with(settings: Settings) -> Self {
        Net { relay: Some(Relay::new(settings)), now: 0.0, rng: Rng::new(4), line: Line { delay: 0.0, lost: 0 }, under_way: vec![] }
    }
    fn send(&mut self, address: SocketAddr, is_to_relay: bool, bytes: Vec<u8>) {
        if self.rng.below(100) >= self.line.lost {
            self.under_way.push((self.now + self.line.delay, address, is_to_relay, bytes));
        }
    }
    /// Passes a frame.
    fn frame(&mut self, all: &mut [&mut Computer]) {
        self.now += FRAME;
        for c in all.iter_mut() {
            c.frame(self.now);
            for bytes in c.client.take_messages() {
                self.send(c.address, true, bytes);
            }
        }
        loop {
            let now = self.now;
            let arrived: Vec<_> = self.under_way.extract_if(.., |m| m.0 <= now).collect();
            if arrived.is_empty() {
                break;
            }
            for (_, address, is_to_relay, bytes) in arrived {
                if is_to_relay {
                    let Some(relay) = &mut self.relay else { continue };
                    relay.receive(address, &bytes, false, now);
                    relay.sweep(now);
                    relay.check();
                    for (to, bytes) in relay.take_messages().collect::<Vec<_>>() {
                        self.send(to, false, bytes);
                    }
                } else if let Some(c) = all.iter_mut().find(|c| c.address == address) {
                    c.receive(&bytes, now);
                }
            }
        }
    }
    fn wait(&mut self, all: &mut [&mut Computer], what: &str, seconds: f64, until: impl Fn(&[&mut Computer]) -> bool) {
        let end = self.now + seconds;
        while !until(all) {
            assert!(self.now < end, "still no {what}: {:?}", all.iter().map(|c| c.client.trouble()).collect::<Vec<_>>());
            self.frame(all);
        }
    }
    fn pass(&mut self, all: &mut [&mut Computer], seconds: f64) {
        let end = self.now + seconds;
        while self.now < end {
            self.frame(all);
        }
    }
    fn ask(&mut self, from: SocketAddr, message: ToRelay) -> Vec<Vec<u8>> {
        let relay = self.relay.as_mut().unwrap();
        relay.receive(from, &message.write(), false, self.now);
        relay.check();
        relay.take_messages().filter(|m| m.0 == from).map(|m| m.1).collect()
    }
    fn cookie(&mut self, from: SocketAddr) -> u64 {
        match FromRelay::read(&self.ask(from, ToRelay::Knock { format: FORMAT, nonce: 1 })[0]) {
            Some(FromRelay::Cookie { cookie, .. }) => cookie,
            other => panic!("{other:?}"),
        }
    }
}

struct Computer {
    address: SocketAddr,
    client: Client,
    host: Option<Host>,
    guest: Option<Guest>,
    rng: Rng,
}

impl Computer {
    fn new(n: u8) -> Self {
        Computer { address: at(n), client: Client::new(0.0), host: None, guest: None, rng: Rng::new(n as u64) }
    }
    fn hosting(n: u8, now: f64) -> Self {
        let mut c = Self::new(n);
        c.client.host([1, 2], now);
        c.host = Some(Host::default());
        c
    }
    fn join(&mut self, id: u32, now: f64) {
        self.join_with(id, None, now);
    }
    fn join_with(&mut self, id: u32, password: Option<&str>, now: f64) {
        self.client.join(id, now);
        self.guest = Some(Guest::new(the_host(), 1, password.map(String::from), now));
    }
    fn id(&self) -> u32 {
        self.client.id().unwrap()
    }
    fn receive(&mut self, bytes: &[u8], now: f64) {
        let Some((from, bytes)) = self.client.receive(bytes, now) else { return };
        assert!(is_behind(from));
        if let Some(host) = &mut self.host {
            host.receive(from, bytes, now);
        }
        if let Some(guest) = &mut self.guest {
            guest.receive(from, bytes, now);
        }
    }
    fn inputs(&mut self) -> Inputs {
        let mut inputs = Inputs::default();
        for input in &mut inputs {
            input.held = std::array::from_fn(|_| self.rng.below(4) == 0);
            input.bomb = self.rng.below(60) == 0;
        }
        inputs
    }
    fn frame(&mut self, now: f64) {
        let inputs = self.inputs();
        if let Some(host) = &mut self.host {
            if host.game().is_some() {
                host.play(now, FRAME, &inputs, |_, _| {});
            } else {
                host.arrange(&std::array::from_fn(|i| i == 0));
            }
            host.tell(now, false, &[0; 8], 0);
            host.take_messages(now).iter().for_each(|(to, bytes)| self.client.send(*to, bytes));
            let status = Status { players: host.players() as u8, has_room: host.players() < 8, is_playing: host.game().is_some(), is_locked: host.is_locked(), ping: 0 };
            self.client.set_status(status);
        }
        if let Some(guest) = &mut self.guest {
            guest.play(now, &inputs);
            guest.tell(now);
            guest.take_messages().iter().for_each(|bytes| self.client.send(the_host(), bytes));
        }
        self.client.tell(now);
    }
    fn start(&mut self) {
        let host = self.host.as_mut().unwrap();
        let config = Config { level: Level::Temple, players: host.players(), width: 13, height: 9, veteran: false, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() };
        host.start(config, 9, [0, 0]);
    }
}

fn is_seated(c: &Computer) -> bool {
    c.guest.as_ref().is_some_and(|g| g.seats().iter().any(|s| s.owner == g.you() && g.is_in()))
}

#[test]
fn a_round_is_played_through_the_server_and_its_restart() {
    let mut net = Net::new();
    net.line = Line { delay: 0.03, lost: 5 };
    let (mut h, mut a, mut b) = (Computer::hosting(1, 0.0), Computer::new(2), Computer::new(3));
    net.wait(&mut [&mut h, &mut a, &mut b], "game in the list", 5.0, |c| c[1].client.list().is_some_and(|l| l.games.len() == 1));
    let id = h.id();
    let found = a.client.list().unwrap().games[0];
    assert_eq!((found.id, found.name, found.status.players), (id, [1, 2], 1));
    a.join(id, net.now);
    b.join(id, net.now);
    net.wait(&mut [&mut h, &mut a, &mut b], "guests", 5.0, |c| is_seated(c[1]) && is_seated(c[2]));
    h.start();
    net.pass(&mut [&mut h, &mut a, &mut b], 5.0);
    let certain = |c: &Computer| c.guest.as_ref().unwrap().game().unwrap().certain().now;
    assert!(certain(&a) > 4000 && certain(&b) > 4000);

    // The server is restarted, and knows nobody any more. The game has the same number afterwards.
    net.relay = None;
    net.pass(&mut [&mut h, &mut a, &mut b], 1.0);
    net.relay = Some(Relay::new(Settings::default()));
    let before = certain(&a);
    net.pass(&mut [&mut h, &mut a, &mut b], 6.0);
    assert!(certain(&a) > before + 4000 && certain(&b) > before + 4000, "{} {} after {before}", certain(&a), certain(&b));
    assert_eq!(h.id(), id);

    // Routers sometimes give a connection another address.
    a.address = at(20);
    h.address = at(21);
    let before = certain(&a);
    net.pass(&mut [&mut h, &mut a, &mut b], 5.0);
    assert!(certain(&a) > before + 3000 && certain(&b) > before + 3000, "{} {} after {before}", certain(&a), certain(&b));
    // It was the same round all the time.
    assert!([&a, &b].iter().all(|c| c.guest.as_ref().unwrap().is_over().is_none()));

    // The host leaves.
    h.client.leave();
    h.host = None;
    net.wait(&mut [&mut h, &mut a, &mut b], "end", 3.0, |c| c[1..].iter().all(|c| c.client.trouble() == Some(Trouble::Denied(Denial::Closed))));
    assert_eq!(net.relay.as_ref().unwrap().stats(0.0).games, 0);
}

#[test]
fn versions_do_not_mix() {
    let mut net = Net::new();
    let status = Status { players: 1, has_room: true, ..Default::default() };
    let open = |net: &mut Net, n: u8, version, release| {
        let cookie = net.cookie(at(n));
        let answer = net.ask(at(n), ToRelay::Open { cookie, nonce: 1, key: n as u64, id: 0, version, release, name: [0, 0], status });
        match FromRelay::read(&answer[0]) {
            Some(FromRelay::Opened { id, .. }) => id,
            other => panic!("{other:?}"),
        }
    };
    let (old, new) = (open(&mut net, 1, 77, [1, 9, 0]), open(&mut net, 2, 99, [2, 1, 0]));
    open(&mut net, 3, 98, [2, 0, 5]);
    let cookie = net.cookie(at(4));
    let Some(FromRelay::List { list, .. }) = FromRelay::read(&net.ask(at(4), ToRelay::List { cookie, nonce: 1, version: 77 })[0]).map(|m| match m {
        FromRelay::List { nonce, list } => FromRelay::List { nonce, list },
        other => panic!("{other:?}"),
    }) else {
        panic!("no list")
    };
    assert_eq!((list.games.iter().map(|g| g.id).collect::<Vec<_>>(), list.total, list.others, list.newest), (vec![old], 1, 2, [2, 1, 0]));
    // Not with its number either.
    let answer = net.ask(at(4), ToRelay::Join { cookie, nonce: 1, id: new, version: 77 });
    assert_eq!(FromRelay::read(&answer[0]), Some(FromRelay::Denied { nonce: 1, why: Denial::Version }));
    let answer = net.ask(at(4), ToRelay::Join { cookie, nonce: 1, id: old, version: 77 });
    assert_eq!(FromRelay::read(&answer[0]), Some(FromRelay::Joined { nonce: 1 }));

    // Games that talk differently to the server learn that, whatever else changed.
    let mut client = Client::new(0.0);
    client.tell(1.0);
    let Some(ToRelay::Knock { nonce, .. }) = ToRelay::read(&client.take_messages()[0]) else { panic!() };
    client.receive(&FromRelay::Cookie { nonce, format: FORMAT + 1, cookie: 1 }.write(), 1.0);
    assert_eq!(client.trouble(), Some(Trouble::ServerIsNewer));
    let answer = net.ask(at(9), ToRelay::Knock { format: 999, nonce: 5 });
    assert!(matches!(FromRelay::read(&answer[0]), Some(FromRelay::Cookie { nonce: 5, format: FORMAT, .. })));
}

#[test]
fn games_with_a_password_are_listed_as_such() {
    let mut net = Net::new();
    let (mut h, mut a, mut b) = (Computer::hosting(1, 0.0), Computer::new(2), Computer::new(3));
    h.host.as_mut().unwrap().set_password(Some("tiger482".into()));
    net.wait(&mut [&mut h, &mut a, &mut b], "game", 5.0, |c| c[1].client.list().is_some_and(|l| l.games.len() == 1));
    assert!(a.client.list().unwrap().games[0].status.is_locked);
    assert_eq!(net.relay.as_ref().unwrap().stats(0.0).locked, 1);
    // The server lets everybody ask, and the host decides.
    a.join(h.id(), net.now);
    net.wait(&mut [&mut h, &mut a, &mut b], "answer", 5.0, |c| c[1].guest.as_ref().unwrap().is_over() == Some(Reason::NeedsPassword));
    b.join_with(h.id(), Some("tiger482"), net.now);
    net.wait(&mut [&mut h, &mut a, &mut b], "guest", 5.0, |c| is_seated(c[2]));
}

#[test]
fn everybody_can_see_how_far_away_a_server_is() {
    let mut net = Net::new();
    let answer = net.ask(at(1), ToRelay::read(&boomboom_net::relay::knock(77)).unwrap());
    assert_eq!(boomboom_net::relay::knocked(&answer[0]), Some((77, true)));
    assert_eq!(boomboom_net::relay::knocked(&FromRelay::Cookie { nonce: 5, format: FORMAT + 1, cookie: 1 }.write()), Some((5, false)));

    // Somebody who only looks at the list knows it as well.
    net.line = Line { delay: 0.04, lost: 0 };
    let mut a = Computer::new(2);
    net.pass(&mut [&mut a], 6.0);
    let ping = a.client.ping() as f64 / 10.0;
    assert!((80.0..=115.0).contains(&ping), "{ping} ms");
}

#[test]
fn a_removed_guest_stays_out() {
    let mut net = Net::new();
    let (mut h, mut a) = (Computer::hosting(1, 0.0), Computer::new(2));
    net.wait(&mut [&mut h, &mut a], "game", 5.0, |c| c[0].client.id().is_some());
    a.join(h.id(), net.now);
    net.wait(&mut [&mut h, &mut a], "guest", 5.0, |c| is_seated(c[1]) && c[0].host.as_ref().unwrap().players() == 2);
    let host = h.host.as_mut().unwrap();
    let place = host.remove(host.seats()[1].owner).unwrap();
    h.client.remove(place);
    net.pass(&mut [&mut h, &mut a], 0.5);
    assert_eq!(a.client.trouble(), Some(Trouble::Denied(Denial::Removed)));
    a.client = Client::new(net.now);
    a.join(h.id(), net.now);
    net.pass(&mut [&mut h, &mut a], 1.0);
    assert_eq!((a.client.trouble(), h.host.as_ref().unwrap().players()), (Some(Trouble::Denied(Denial::Removed)), 1));

    // Without the relay, the guest hears it from the host itself.
    let (mut host, mut guest) = (Host::default(), Guest::new(at(1), 1, None, 0.0));
    for i in 1..20 {
        let now = i as f64 * 0.1;
        guest.tell(now);
        guest.take_messages().iter().for_each(|b| host.receive(at(2), b, now));
        host.arrange(&[false; 8]);
        if i == 15 {
            host.remove(host.seats()[0].owner);
        }
        host.tell(now, false, &[0; 8], 0);
        host.take_messages(now).iter().for_each(|(_, b)| guest.receive(at(1), b, now));
    }
    assert_eq!(guest.is_over(), Some(Reason::Removed));
}

#[test]
fn nobody_can_be_flooded_through_the_server() {
    let mut net = Net::new();
    // Somebody pretends to be at another address, so they never see the cookie.
    for message in [
        ToRelay::Knock { format: FORMAT, nonce: 1 },
        ToRelay::List { cookie: 5, nonce: 1, version: 1 },
        ToRelay::Open { cookie: 5, nonce: 1, key: 1, id: 0, version: 1, release: [0; 3], name: [0; 2], status: Status::default() },
        ToRelay::Join { cookie: 5, nonce: 1, id: 123_456, version: 1 },
        ToRelay::Status { status: Status::default(), time: 1 },
        ToRelay::ToHost(b""),
        ToRelay::ToGuest { channel: 1, bytes: b"" },
        ToRelay::Leave,
        ToRelay::Remove { channel: 1 },
        ToRelay::Stats { nonce: 1 },
    ] {
        let question = message.write().len();
        let answer: usize = net.ask(at(1), message.clone()).iter().map(Vec::len).sum();
        assert!(answer <= question, "{answer} bytes for {question}: {message:?}");
    }
    assert_eq!(net.relay.as_ref().unwrap().stats(0.0).games, 0);
    // A cookie is for one address, and for some minutes.
    let cookie = net.cookie(at(1));
    let list = |cookie| ToRelay::List { cookie, nonce: 1, version: 1 };
    assert_eq!(FromRelay::read(&net.ask(at(2), list(cookie))[0]), Some(FromRelay::Unknown));
    assert!(matches!(FromRelay::read(&net.ask(at(1), list(cookie))[0]), Some(FromRelay::List { .. })));
    net.now += 300.0;
    assert_eq!(FromRelay::read(&net.ask(at(1), list(cookie))[0]), Some(FromRelay::Unknown));
    // Nor does the server answer to other servers.
    let relay = net.relay.as_mut().unwrap();
    relay.receive(at(1), &FromRelay::Unknown.write(), false, net.now);
    assert_eq!(relay.take_messages().count(), 0);
}

#[test]
fn everything_has_its_limit() {
    let mut net = Net::with(Settings { most_games: 4, most_games_per_address: 2, ..Default::default() });
    let mut open = |n: u8, port: u16| {
        let from = SocketAddr::from(([10, 0, 0, n], port));
        let cookie = net.cookie(from);
        let open = ToRelay::Open { cookie, nonce: 1, key: port as u64, id: 0, version: 1, release: [0; 3], name: [0; 2], status: Status::default() };
        match FromRelay::read(&net.ask(from, open)[0]) {
            Some(FromRelay::Opened { id, .. }) => Ok(id),
            Some(FromRelay::Denied { why, .. }) => Err(why),
            other => panic!("{other:?}"),
        }
    };
    let first = open(1, 1).unwrap();
    assert_eq!(open(1, 1), Ok(first), "the same one again");
    assert!(open(1, 2).is_ok());
    assert_eq!(open(1, 3), Err(Denial::TooMany));
    assert!(open(2, 1).is_ok() && open(2, 2).is_ok());
    assert_eq!(open(3, 1), Err(Denial::ServerFull));

    // A guest that talks too much is not passed on any more, but others are.
    let guest = at(9);
    let cookie = net.cookie(guest);
    net.ask(guest, ToRelay::Join { cookie, nonce: 1, id: first, version: 1 });
    let relay = net.relay.as_mut().unwrap();
    for _ in 0..5000 {
        relay.receive(guest, &ToRelay::ToHost(b"hello").write(), false, net.now);
    }
    assert!((100..=200).contains(&relay.take_messages().count()));
    relay.receive(guest, &ToRelay::ToHost(b"hello").write(), false, net.now + 1.0);
    assert_eq!(relay.take_messages().count(), 1);
    // Too many questions are not answered.
    let answers = (0..500).filter(|_| {
        relay.receive(guest, &ToRelay::List { cookie, nonce: 1, version: 1 }.write(), false, net.now + 1.0);
        relay.take_messages().count() > 0
    });
    assert!(answers.count() <= 40);

    // Everybody has gone, and nothing is left.
    relay.sweep(100.0);
    relay.check();
    let stats = relay.stats(100.0);
    assert_eq!((stats.games, stats.guests, stats.hosted), (0, 0, 4));
}

/// Whatever arrives, the server must not fall over.
#[test]
fn nonsense_does_no_harm() {
    let mut net = Net::new();
    let mut rng = Rng::new(8);
    let status = Status { is_locked: true, ..Default::default() };
    let addresses: Vec<SocketAddr> = (1..12).map(at).collect();
    let cookies: Vec<u64> = addresses.iter().map(|a| net.cookie(*a)).collect();
    let relay = net.relay.as_mut().unwrap();
    let mut ids = vec![1];
    for i in 0..200_000 {
        let now = i as f64 * 0.002;
        let who = rng.below(addresses.len() as u32) as usize;
        let (cookie, id) = (if now < 120.0 { cookies[who] } else { 5 }, ids[rng.below(ids.len() as u32) as usize]);
        let channel = rng.below(6) as u16;
        let mut bytes = match rng.below(9) {
            0 => ToRelay::Open { cookie, nonce: 1, key: rng.below(3) as u64, id, version: 1, release: [0; 3], name: [255; 2], status },
            1 | 2 => ToRelay::Join { cookie, nonce: 1, id, version: rng.below(20).min(1) as u64 },
            3 => ToRelay::List { cookie, nonce: 1, version: 1 },
            4 => ToRelay::Leave,
            5 => ToRelay::Remove { channel },
            6 => ToRelay::ToGuest { channel, bytes: b"hello" },
            7 => ToRelay::Status { status, time: 1 },
            _ => ToRelay::ToHost(b"hello"),
        }
        .write();
        if rng.below(5) == 0 {
            let at = rng.below(bytes.len() as u32) as usize;
            bytes[at] = rng.below(256) as u8;
            bytes.truncate(1 + rng.below(100) as usize);
        }
        relay.receive(addresses[who], &bytes, false, now);
        relay.sweep(now);
        for (_, bytes) in relay.take_messages() {
            if let Some(FromRelay::Opened { id, .. }) = FromRelay::read(&bytes) {
                ids.push(id);
                if ids.len() > 6 {
                    ids.remove(0);
                }
            }
        }
        relay.check();
    }
    let stats = relay.stats(0.0);
    assert!(stats.hosted > 1000 && stats.dropped > 1000, "{stats:?}");
}
