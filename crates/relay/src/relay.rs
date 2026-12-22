//! What the server does with each message. It has neither a socket nor a clock, for the tests.

use crate::Settings;
use boomboom_net::relay::{Denial, FORMAT, FromRelay, LONGEST, List, Listed, MOST_LISTED, Name, Release, Stats, Status, ToRelay, release};
use std::{
    collections::HashMap,
    hash::{BuildHasher, RandomState},
    net::{IpAddr, SocketAddr},
};

/// Seconds without a word until a host or guest counts as gone.
const HOST_PATIENCE: f64 = 15.0;
const GUEST_PATIENCE: f64 = 10.0;
/// How often to look for those.
const SWEEP_EVERY: f64 = 1.0;
/// A cookie works for at least this long, and at most twice that.
const COOKIE_LIFE: f64 = 120.0;
/// A host takes seven. The others are told by the host itself that there is no more room.
const MOST_GUESTS: usize = 12;
/// Messages per second from each guest, and to each guest from the host. The game sends about 100.
const RATE: f32 = 180.0;
/// Lists, new games and joins per second from one address.
const REQUEST_RATE: f32 = 20.0;
/// Wrong numbers per second from one address, so that nobody finds private games by trying.
const MISS_RATE: f32 = 0.1;
const MISS_BURST: f32 = 10.0;
/// More addresses than this at once are not from players.
const MOST_VISITORS: usize = 50_000;

/// Fills up again with time.
struct Allowance {
    left: f32,
    at: f64,
}

impl Allowance {
    fn full(burst: f32, now: f64) -> Self {
        Allowance { left: burst, at: now }
    }
    fn refill(&mut self, now: f64, rate: f32, burst: f32) -> f32 {
        self.left = (self.left + (now - self.at) as f32 * rate).min(burst);
        self.at = now;
        self.left
    }
    fn take(&mut self, now: f64, rate: f32, burst: f32) -> bool {
        let is_enough = self.refill(now, rate, burst) >= 1.0;
        self.left -= is_enough as u8 as f32;
        is_enough
    }
}

/// Somebody who asks for things, by address without the port.
struct Visitor {
    requests: Allowance,
    misses: Allowance,
}

struct Guest {
    channel: u16,
    address: SocketAddr,
    last_heard: f64,
    allowance: Allowance,
}

struct Game {
    host: SocketAddr,
    key: u64,
    version: u64,
    release: Release,
    name: Name,
    status: Status,
    opened: f64,
    last_heard: f64,
    allowance: Allowance,
    guests: Vec<Guest>,
    channels: u16,
    removed: Vec<IpAddr>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Host(u32),
    Guest(u32),
}

pub struct Relay {
    settings: Settings,
    games: HashMap<u32, Game>,
    places: HashMap<SocketAddr, Place>,
    visitors: HashMap<IpAddr, Visitor>,
    /// Makes cookies. Nobody outside can know it.
    secret: RandomState,
    swept: f64,
    numbers: u64,
    stats: Stats,
    /// To be sent.
    out: Vec<(SocketAddr, Vec<u8>)>,
}

impl Relay {
    pub fn new(settings: Settings) -> Self {
        Relay {
            settings,
            games: HashMap::new(),
            places: HashMap::new(),
            visitors: HashMap::new(),
            secret: RandomState::new(),
            swept: 0.0,
            numbers: 0,
            stats: Stats::default(),
            out: vec![],
        }
    }

    fn cookie(&self, address: SocketAddr, now: f64, before: u64) -> u64 {
        self.secret.hash_one((address, ((now / COOKIE_LIFE) as u64).wrapping_sub(before), "cookie"))
    }

    fn is_known(&self, address: SocketAddr, cookie: u64, now: f64) -> bool {
        cookie == self.cookie(address, now, 0) || cookie == self.cookie(address, now, 1)
    }

    pub fn stats(&self, now: f64) -> Stats {
        let count = |wanted: fn(&Game) -> bool| self.games.values().filter(|g| wanted(g)).count() as u32;
        Stats {
            release: release(),
            uptime: now as u64,
            games: self.games.len() as u32,
            public: count(|g| g.status.is_public),
            playing: count(|g| g.status.is_playing),
            guests: self.games.values().map(|g| g.guests.len() as u32).sum(),
            players: self.games.values().map(|g| g.status.players as u32).sum(),
            ..self.stats
        }
    }

    fn send(&mut self, to: SocketAddr, message: FromRelay) {
        let bytes = message.write();
        self.stats.bytes += bytes.len() as u64;
        self.out.push((to, bytes));
    }

    pub fn take_messages(&mut self) -> std::vec::Drain<'_, (SocketAddr, Vec<u8>)> {
        self.out.drain(..)
    }

    /// `is_own` for messages from the server's own computer.
    pub fn receive(&mut self, from: SocketAddr, bytes: &[u8], is_own: bool, now: f64) {
        self.stats.messages += 1;
        self.stats.bytes += bytes.len() as u64;
        let message = if bytes.len() <= LONGEST { ToRelay::read(bytes) } else { None };
        let Some(message) = message else {
            self.stats.dropped += 1;
            return;
        };
        match message {
            // No longer than the question, so this does not help anybody to flood somebody else.
            ToRelay::Knock { nonce, .. } => self.send(from, FromRelay::Cookie { nonce, format: FORMAT, cookie: self.cookie(from, now, 0) }),
            ToRelay::List { cookie, nonce, version } => {
                if self.admit(from, cookie, now) {
                    let list = self.list(version);
                    self.send(from, FromRelay::List { nonce, list });
                }
            }
            ToRelay::Open { cookie, nonce, key, id, version, release, name, status } => {
                if self.admit(from, cookie, now) {
                    let game = Game {
                        host: from,
                        key,
                        version,
                        release,
                        name,
                        status,
                        opened: now,
                        last_heard: now,
                        allowance: Allowance::full(RATE, now),
                        guests: vec![],
                        channels: 0,
                        removed: vec![],
                    };
                    match self.open(id, game) {
                        Ok(id) => self.send(from, FromRelay::Opened { nonce, id }),
                        Err(why) => self.send(from, FromRelay::Denied { nonce, why }),
                    }
                }
            }
            ToRelay::Join { cookie, nonce, id, version } => {
                if self.admit(from, cookie, now) {
                    match self.join(from, id, version, now) {
                        Ok(()) => self.send(from, FromRelay::Joined { nonce }),
                        Err(why) => self.send(from, FromRelay::Denied { nonce, why }),
                    }
                }
            }
            ToRelay::Status { status, time } => {
                let Some(game) = self.hosted(from) else { return self.send(from, FromRelay::Unknown) };
                (game.status, game.last_heard) = (status, now);
                self.send(from, FromRelay::Alive { time });
            }
            ToRelay::ToHost(bytes) => {
                let Some(Place::Guest(id)) = self.places.get(&from) else { return self.send(from, FromRelay::Unknown) };
                let game = self.games.get_mut(id).expect("places are always in a game");
                let guest = game.guests.iter_mut().find(|g| g.address == from).expect("places are always in a game");
                guest.last_heard = now;
                if !guest.allowance.take(now, RATE, RATE) {
                    self.stats.dropped += 1;
                    return;
                }
                let (host, channel) = (game.host, guest.channel);
                self.send(host, FromRelay::FromGuest { channel, bytes });
            }
            ToRelay::ToGuest { channel, bytes } => {
                let Some(game) = self.hosted(from) else { return self.send(from, FromRelay::Unknown) };
                game.last_heard = now;
                // The guest may just have left.
                let Some(to) = game.guests.iter().find(|g| g.channel == channel).map(|g| g.address) else { return };
                let rate = RATE * game.guests.len() as f32;
                if game.allowance.take(now, rate, rate) {
                    self.send(to, FromRelay::FromHost(bytes));
                } else {
                    self.stats.dropped += 1;
                }
            }
            ToRelay::Leave => self.leave(from),
            ToRelay::Remove { channel } => {
                let Some(game) = self.hosted(from) else { return };
                let Some(guest) = game.guests.iter().find(|g| g.channel == channel).map(|g| g.address) else { return };
                if game.removed.len() < 100 {
                    game.removed.push(guest.ip());
                }
                self.leave(guest);
                self.send(guest, FromRelay::Closed { why: Denial::Removed });
            }
            ToRelay::Stats { nonce } => {
                if is_own {
                    let stats = self.stats(now);
                    self.send(from, FromRelay::Stats { nonce, stats });
                }
            }
        }
    }

    /// Whether to do something for somebody that needs effort or a long answer.
    fn admit(&mut self, from: SocketAddr, cookie: u64, now: f64) -> bool {
        if !self.is_known(from, cookie, now) {
            self.send(from, FromRelay::Unknown);
            return false;
        }
        // Only those with a cookie get here, so nobody can fill this up with made-up addresses.
        if self.visitors.len() >= MOST_VISITORS && !self.visitors.contains_key(&from.ip()) {
            self.stats.dropped += 1;
            return false;
        }
        let new = || Visitor { requests: Allowance::full(REQUEST_RATE * 2.0, now), misses: Allowance::full(MISS_BURST, now) };
        let is_fine = self.visitors.entry(from.ip()).or_insert_with(new).requests.take(now, REQUEST_RATE, REQUEST_RATE * 2.0);
        self.stats.dropped += !is_fine as u64;
        is_fine
    }

    fn hosted(&mut self, by: SocketAddr) -> Option<&mut Game> {
        let Some(Place::Host(id)) = self.places.get(&by) else { return None };
        self.games.get_mut(id)
    }

    fn list(&self, version: u64) -> List {
        let mut list = List::default();
        let mut games = vec![];
        for (id, game) in self.games.iter().filter(|(_, g)| g.status.is_public) {
            if game.version == version {
                games.push((!game.status.has_room, game.status.is_playing, -game.opened, *id));
            } else {
                list.others += 1;
                list.newest = list.newest.max(game.release);
            }
        }
        // Those that can be joined and are waiting come first, and new ones before old ones.
        games.sort_by(|a, b| a.partial_cmp(b).expect("times are numbers"));
        list.total = games.len() as u16;
        list.games = games
            .iter()
            .take(MOST_LISTED)
            .map(|(.., id)| {
                let game = &self.games[id];
                Listed { id: *id, name: game.name, status: game.status }
            })
            .collect();
        list
    }

    fn open(&mut self, wanted: u32, game: Game) -> Result<u32, Denial> {
        // The same host again, perhaps from another address or because our answer got lost.
        if self.games.get(&wanted).is_some_and(|g| g.key == game.key) {
            if self.places.get(&game.host) != Some(&Place::Host(wanted)) {
                self.leave(game.host);
            }
            let known = self.games.get_mut(&wanted).expect("only another game can have ended");
            let before = std::mem::replace(&mut known.host, game.host);
            (known.status, known.last_heard) = (game.status, game.last_heard);
            self.places.remove(&before);
            self.places.insert(game.host, Place::Host(wanted));
            return Ok(wanted);
        }
        if let Some(Place::Host(id)) = self.places.get(&game.host)
            && self.games[id].key == game.key
        {
            return Ok(*id);
        }
        self.leave(game.host);
        if self.games.len() >= self.settings.most_games {
            return Err(Denial::ServerFull);
        }
        if self.games.values().filter(|g| g.host.ip() == game.host.ip()).count() >= self.settings.most_games_per_address {
            return Err(Denial::TooMany);
        }
        // After a restart of the server, games get their old numbers back.
        let is_free = |id: &u32| (100_000..1_000_000).contains(id) && !self.games.contains_key(id);
        let id = if is_free(&wanted) {
            wanted
        } else {
            loop {
                self.numbers += 1;
                let id = 100_000 + (self.secret.hash_one((self.numbers, "number")) % 900_000) as u32;
                if is_free(&id) {
                    break id;
                }
            }
        };
        self.stats.hosted += 1;
        self.places.insert(game.host, Place::Host(id));
        self.games.insert(id, game);
        Ok(id)
    }

    fn join(&mut self, from: SocketAddr, id: u32, version: u64, now: f64) -> Result<(), Denial> {
        if self.places.get(&from) == Some(&Place::Guest(id)) {
            return Ok(());
        }
        self.leave(from);
        let misses = &mut self.visitors.get_mut(&from.ip()).expect("was just admitted").misses;
        let may_try = misses.refill(now, MISS_RATE, MISS_BURST) >= 1.0;
        let Some(game) = self.games.get_mut(&id).filter(|_| may_try) else {
            misses.take(now, MISS_RATE, MISS_BURST);
            return Err(Denial::NoGame);
        };
        if game.version != version {
            return Err(Denial::Version);
        }
        if game.removed.contains(&from.ip()) {
            return Err(Denial::Removed);
        }
        if game.guests.len() >= MOST_GUESTS {
            return Err(Denial::GameFull);
        }
        // Zero is the host. Old numbers are only used again after a very long time.
        loop {
            game.channels = game.channels.wrapping_add(1).max(1);
            if game.guests.iter().all(|g| g.channel != game.channels) {
                break;
            }
        }
        game.guests.push(Guest { channel: game.channels, address: from, last_heard: now, allowance: Allowance::full(RATE, now) });
        self.places.insert(from, Place::Guest(id));
        Ok(())
    }

    /// Takes somebody out of whatever they are in.
    fn leave(&mut self, address: SocketAddr) {
        match self.places.remove(&address) {
            Some(Place::Guest(id)) => {
                let game = self.games.get_mut(&id).expect("places are always in a game");
                game.guests.retain(|g| g.address != address);
            }
            Some(Place::Host(id)) => {
                let game = self.games.remove(&id).expect("places are always in a game");
                for guest in game.guests {
                    self.places.remove(&guest.address);
                    self.send(guest.address, FromRelay::Closed { why: Denial::Closed });
                }
            }
            None => {}
        }
    }

    /// To be called now and then.
    pub fn sweep(&mut self, now: f64) {
        if now - self.swept < SWEEP_EVERY {
            return;
        }
        self.swept = now;
        let mut gone = vec![];
        for game in self.games.values() {
            if now - game.last_heard > HOST_PATIENCE {
                gone.push(game.host);
            }
            gone.extend(game.guests.iter().filter(|g| now - g.last_heard > GUEST_PATIENCE).map(|g| g.address));
        }
        for address in gone {
            self.leave(address);
        }
        self.visitors.retain(|_, v| {
            v.requests.refill(now, REQUEST_RATE, REQUEST_RATE * 2.0) < REQUEST_RATE * 2.0 || v.misses.refill(now, MISS_RATE, MISS_BURST) < MISS_BURST
        });
    }

    /// Everything that is kept has to fit together. For tests.
    pub fn check(&self) {
        let guests: usize = self.games.values().map(|g| g.guests.len()).sum();
        assert_eq!(self.places.len(), self.games.len() + guests);
        for (id, game) in &self.games {
            assert!(self.places.get(&game.host) == Some(&Place::Host(*id)));
            assert!(game.guests.iter().all(|g| self.places.get(&g.address) == Some(&Place::Guest(*id))));
        }
    }
}
