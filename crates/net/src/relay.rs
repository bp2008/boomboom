//! Talking to a relay server, which lists games and passes messages on between computers that cannot
//! reach each other directly. The server itself is in crates/relay. See docs/relay.md.
//!
//! The server knows computers by their address. Before it does anything for one, it has to show that
//! it really is at that address by sending back a cookie. Otherwise the server could be made to send
//! lots of data to somebody who never asked for it.

use crate::{
    Ping, secret, to_micros, to_ping, version,
    wire::{Reader, Writer},
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// Goes up when these messages change. [`ToRelay::Knock`] and [`FromRelay::Cookie`] never do, so that
/// everybody can at least be told that they need another version.
pub const FORMAT: u16 = 1;
pub const RELAY_PORT: u16 = 26270;
const MAGIC: [u8; 4] = *b"BMBR";
/// The answer to a knock must never be longer than the knock.
const KNOCK_LENGTH: usize = 64;
/// What comes before the message that is passed on.
pub const LONGEST: usize = crate::wire::LONGEST + 7;
/// So many fit in one message.
pub const MOST_LISTED: usize = 60;

/// Seconds between asking for the list, telling the server that a host is still there, and asking
/// again when there is no answer.
const LOOK_EVERY: f64 = 2.0;
const STATUS_EVERY: f64 = 1.0;
const RETRY_EVERY: f64 = 0.5;
/// After this the server counts as not there.
const PATIENCE: f64 = 5.0;
/// After this we introduce ourselves again, in case the server was restarted.
const SILENCE: f64 = 3.0;

/// The version of the game for people to read.
pub type Release = [u8; 3];

pub fn release() -> Release {
    let mut parts = env!("CARGO_PKG_VERSION").split('.').map(|p| p.parse().unwrap_or(0));
    std::array::from_fn(|_| parts.next().unwrap_or(0))
}

/// Numbers of the words in a game's name. So nobody can write anything nasty into a public list.
pub type Name = [u8; 2];

#[rustfmt::skip]
const FIRST: [&str; 40] = [
    "Angry", "Brave", "Bouncy", "Burning", "Clumsy", "Cosmic", "Crazy", "Dizzy", "Explosive", "Fearless",
    "Frozen", "Funky", "Giant", "Golden", "Grumpy", "Happy", "Hungry", "Jolly", "Jumpy", "Lazy",
    "Loud", "Lucky", "Mighty", "Mystic", "Noisy", "Purple", "Quick", "Rolling", "Rusty", "Secret",
    "Shiny", "Silly", "Sleepy", "Slippery", "Sneaky", "Speedy", "Turbo", "Wild", "Wobbly", "Zany",
];
#[rustfmt::skip]
const SECOND: [&str; 40] = [
    "Angels", "Badgers", "Bananas", "Barrels", "Beards", "Bombs", "Cactus", "Camels", "Comets", "Crystals",
    "Dragons", "Fuses", "Hammers", "Hats", "Hedgehogs", "Lasers", "Llamas", "Missiles", "Monkeys", "Mummies",
    "Penguins", "Pirates", "Popsicles", "Portals", "Potatoes", "Pumpkins", "Pyramids", "Robots", "Rockets", "Skates",
    "Snowmen", "Sparks", "Squirrels", "Statues", "Temples", "Tigers", "Torches", "Turtles", "Walruses", "Wizards",
];

pub fn random_name() -> Name {
    let n = secret();
    [(n % FIRST.len() as u64) as u8, (n >> 32) as u8 % SECOND.len() as u8]
}

pub fn show_name(name: Name) -> String {
    // Newer versions may know more words.
    let word = |list: &[&str], i: u8| list[i as usize % list.len()].to_string();
    format!("{} {}", word(&FIRST, name[0]), word(&SECOND, name[1]))
}

/// What a host says about its game.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Status {
    pub players: u8,
    pub has_room: bool,
    pub is_playing: bool,
    /// Others get in only with its password, which the host checks and the server never sees.
    pub is_locked: bool,
    /// From the host to the server and back.
    pub ping: Ping,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Listed {
    /// Six digits, which tell the server which game somebody wants to join. People never see them.
    pub id: u32,
    pub name: Name,
    pub status: Status,
}

/// The games that somebody can join.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct List {
    /// The first ones, those with room and waiting for players before others.
    pub games: Vec<Listed>,
    pub total: u16,
    /// Games of other versions, and the newest version among them.
    pub others: u16,
    pub newest: Release,
}

/// What the server is doing, for whoever runs it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Stats {
    pub release: Release,
    pub uptime: u64,
    pub games: u32,
    /// Those with a password.
    pub locked: u32,
    pub playing: u32,
    pub guests: u32,
    pub players: u32,
    /// Since the start.
    pub hosted: u64,
    pub messages: u64,
    pub bytes: u64,
    /// Messages thrown away because somebody sent too many, or nonsense.
    pub dropped: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Denial {
    NoGame,
    /// The host has another version.
    Version,
    GameFull,
    ServerFull,
    /// Too many games from the same address.
    TooMany,
    /// The host does not want them.
    Removed,
    /// The host has gone.
    Closed,
}

impl Denial {
    const ALL: [Denial; 7] =
        [Denial::NoGame, Denial::Version, Denial::GameFull, Denial::ServerFull, Denial::TooMany, Denial::Removed, Denial::Closed];
}

#[derive(Clone, PartialEq, Debug)]
pub enum ToRelay<'a> {
    Knock { format: u16, nonce: u64 },
    List { cookie: u64, nonce: u64, version: u64 },
    /// With the same key and number again if the connection was lost.
    Open { cookie: u64, nonce: u64, key: u64, id: u32, version: u64, release: Release, name: Name, status: Status },
    Join { cookie: u64, nonce: u64, id: u32, version: u64 },
    Status { status: Status, time: u32 },
    ToHost(&'a [u8]),
    ToGuest { channel: u16, bytes: &'a [u8] },
    Leave,
    /// Throws a guest out for good.
    Remove { channel: u16 },
    /// Only answered on the server's own computer.
    Stats { nonce: u64 },
}

#[derive(Clone, PartialEq, Debug)]
pub enum FromRelay<'a> {
    Cookie { nonce: u64, format: u16, cookie: u64 },
    List { nonce: u64, list: List },
    Opened { nonce: u64, id: u32 },
    Joined { nonce: u64 },
    Denied { nonce: u64, why: Denial },
    /// Sends back the time of a status.
    Alive { time: u32 },
    FromHost(&'a [u8]),
    FromGuest { channel: u16, bytes: &'a [u8] },
    /// The end for a guest.
    Closed { why: Denial },
    /// The server has forgotten us, or never knew us.
    Unknown,
    Stats { nonce: u64, stats: Stats },
}

fn writer(kind: u8) -> Writer {
    let mut w = Writer(MAGIC.to_vec());
    w.u8(kind);
    w
}

impl Writer {
    fn status(&mut self, s: &Status) {
        self.u8(s.players);
        // Servers from before there were passwords only list games with the third bit, and leave out the fourth.
        // Then players hear from the host that it takes a password.
        self.u8(s.has_room as u8 | (s.is_playing as u8) << 1 | 1 << 2 | (s.is_locked as u8) << 3);
        self.u16(s.ping);
    }
}

impl<'a> Reader<'a> {
    fn status(&mut self) -> Option<Status> {
        let players = self.u8()?.min(boomboom_rules::MAX_PLAYERS as u8);
        let bits = self.u8()?;
        let bit = |i: u8| bits >> i & 1 == 1;
        Some(Status { players, has_room: bit(0), is_playing: bit(1), is_locked: bit(3), ping: self.u16()? })
    }
    fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.0)
    }
    fn denial(&mut self) -> Option<Denial> {
        Denial::ALL.get(self.u8()? as usize).copied()
    }
}

impl<'a> ToRelay<'a> {
    pub fn write(&self) -> Vec<u8> {
        let mut w;
        match self {
            ToRelay::Knock { format, nonce } => {
                w = writer(0);
                w.u16(*format);
                w.u64(*nonce);
                w.0.resize(KNOCK_LENGTH, 0);
            }
            ToRelay::List { cookie, nonce, version } => {
                w = writer(1);
                w.u64(*cookie);
                w.u64(*nonce);
                w.u64(*version);
            }
            ToRelay::Open { cookie, nonce, key, id, version, release, name, status } => {
                w = writer(2);
                w.u64(*cookie);
                w.u64(*nonce);
                w.u64(*key);
                w.u32(*id);
                w.u64(*version);
                w.0.extend(release);
                w.0.extend(name);
                w.status(status);
            }
            ToRelay::Join { cookie, nonce, id, version } => {
                w = writer(3);
                w.u64(*cookie);
                w.u64(*nonce);
                w.u32(*id);
                w.u64(*version);
            }
            ToRelay::Status { status, time } => {
                w = writer(4);
                w.status(status);
                w.u32(*time);
            }
            ToRelay::ToHost(bytes) => {
                w = writer(5);
                w.0.extend(*bytes);
            }
            ToRelay::ToGuest { channel, bytes } => {
                w = writer(6);
                w.u16(*channel);
                w.0.extend(*bytes);
            }
            ToRelay::Leave => w = writer(7),
            ToRelay::Remove { channel } => {
                w = writer(8);
                w.u16(*channel);
            }
            ToRelay::Stats { nonce } => {
                w = writer(9);
                w.u64(*nonce);
            }
        }
        w.0
    }

    pub fn read(bytes: &'a [u8]) -> Option<Self> {
        let mut r = Reader(bytes.strip_prefix(&MAGIC)?);
        let message = match r.u8()? {
            0 => {
                // Whatever may follow here one day is not our business.
                let knock = ToRelay::Knock { format: r.u16()?, nonce: r.u64()? };
                return (bytes.len() >= KNOCK_LENGTH).then_some(knock);
            }
            1 => ToRelay::List { cookie: r.u64()?, nonce: r.u64()?, version: r.u64()? },
            2 => ToRelay::Open {
                cookie: r.u64()?,
                nonce: r.u64()?,
                key: r.u64()?,
                id: r.u32()?,
                version: r.u64()?,
                release: r.take()?,
                name: r.take()?,
                status: r.status()?,
            },
            3 => ToRelay::Join { cookie: r.u64()?, nonce: r.u64()?, id: r.u32()?, version: r.u64()? },
            4 => ToRelay::Status { status: r.status()?, time: r.u32()? },
            5 => ToRelay::ToHost(r.rest()),
            6 => ToRelay::ToGuest { channel: r.u16()?, bytes: r.rest() },
            7 => ToRelay::Leave,
            8 => ToRelay::Remove { channel: r.u16()? },
            9 => ToRelay::Stats { nonce: r.u64()? },
            _ => return None,
        };
        r.0.is_empty().then_some(message)
    }
}

impl<'a> FromRelay<'a> {
    pub fn write(&self) -> Vec<u8> {
        let mut w;
        match self {
            FromRelay::Cookie { nonce, format, cookie } => {
                w = writer(16);
                w.u64(*nonce);
                w.u16(*format);
                w.u64(*cookie);
            }
            FromRelay::List { nonce, list } => {
                w = writer(17);
                w.u64(*nonce);
                w.u16(list.total);
                w.u16(list.others);
                w.0.extend(list.newest);
                w.u8(list.games.len().min(MOST_LISTED) as u8);
                for game in list.games.iter().take(MOST_LISTED) {
                    w.u32(game.id);
                    w.0.extend(game.name);
                    w.status(&game.status);
                }
            }
            FromRelay::Opened { nonce, id } => {
                w = writer(18);
                w.u64(*nonce);
                w.u32(*id);
            }
            FromRelay::Joined { nonce } => {
                w = writer(19);
                w.u64(*nonce);
            }
            FromRelay::Denied { nonce, why } => {
                w = writer(20);
                w.u64(*nonce);
                w.u8(*why as u8);
            }
            FromRelay::Alive { time } => {
                w = writer(21);
                w.u32(*time);
            }
            FromRelay::FromHost(bytes) => {
                w = writer(22);
                w.0.extend(*bytes);
            }
            FromRelay::FromGuest { channel, bytes } => {
                w = writer(23);
                w.u16(*channel);
                w.0.extend(*bytes);
            }
            FromRelay::Closed { why } => {
                w = writer(24);
                w.u8(*why as u8);
            }
            FromRelay::Unknown => w = writer(25),
            FromRelay::Stats { nonce, stats: s } => {
                w = writer(26);
                w.u64(*nonce);
                w.0.extend(s.release);
                w.u64(s.uptime);
                for n in [s.games, s.locked, s.playing, s.guests, s.players] {
                    w.u32(n);
                }
                for n in [s.hosted, s.messages, s.bytes, s.dropped] {
                    w.u64(n);
                }
            }
        }
        w.0
    }

    pub fn read(bytes: &'a [u8]) -> Option<Self> {
        let mut r = Reader(bytes.strip_prefix(&MAGIC)?);
        let message = match r.u8()? {
            16 => return Some(FromRelay::Cookie { nonce: r.u64()?, format: r.u16()?, cookie: r.u64()? }),
            17 => {
                let nonce = r.u64()?;
                let mut list = List { total: r.u16()?, others: r.u16()?, newest: r.take()?, games: vec![] };
                for _ in 0..r.u8()? {
                    list.games.push(Listed { id: r.u32()?, name: r.take()?, status: r.status()? });
                }
                FromRelay::List { nonce, list }
            }
            18 => FromRelay::Opened { nonce: r.u64()?, id: r.u32()? },
            19 => FromRelay::Joined { nonce: r.u64()? },
            20 => FromRelay::Denied { nonce: r.u64()?, why: r.denial()? },
            21 => FromRelay::Alive { time: r.u32()? },
            22 => FromRelay::FromHost(r.rest()),
            23 => FromRelay::FromGuest { channel: r.u16()?, bytes: r.rest() },
            24 => FromRelay::Closed { why: r.denial()? },
            25 => FromRelay::Unknown,
            26 => {
                let (nonce, release, uptime) = (r.u64()?, r.take()?, r.u64()?);
                let small = [r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?];
                let large = [r.u64()?, r.u64()?, r.u64()?, r.u64()?];
                let [games, locked, playing, guests, players] = small;
                let [hosted, messages, bytes, dropped] = large;
                FromRelay::Stats {
                    nonce,
                    stats: Stats { release, uptime, games, locked, playing, guests, players, hosted, messages, bytes, dropped },
                }
            }
            _ => return None,
        };
        r.0.is_empty().then_some(message)
    }
}

// --- The game's side -------------------------------------------------------------------------------

/// Stands for somebody behind the relay where otherwise there is an address. No computer can have
/// one that starts with a zero.
fn stand_in(channel: u16) -> SocketAddr {
    let [high, low] = channel.to_be_bytes();
    (Ipv4Addr::new(0, 0, high, low), 1).into()
}

/// The host, for its guests.
pub fn the_host() -> SocketAddr {
    stand_in(0)
}

/// Whether messages to this address have to go through the relay.
pub fn is_behind(address: SocketAddr) -> bool {
    matches!(address.ip(), IpAddr::V4(ip) if ip.octets()[0] == 0)
}

fn channel(address: SocketAddr) -> Option<u16> {
    let IpAddr::V4(ip) = address.ip() else { return None };
    is_behind(address).then(|| u16::from_be_bytes([ip.octets()[2], ip.octets()[3]]))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    NoAnswer,
    /// The server is too new for this game, or too old.
    ServerIsNewer,
    ServerIsOlder,
    Denied(Denial),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wish {
    Look,
    Host { key: u64, name: Name },
    Join { id: u32 },
}

/// Asks a server whether it is there, to see how far away it is.
pub fn knock(nonce: u64) -> Vec<u8> {
    ToRelay::Knock { format: FORMAT, nonce }.write()
}

/// The answer to [`knock`], with its number and whether the server suits this version of the game.
pub fn knocked(bytes: &[u8]) -> Option<(u64, bool)> {
    match FromRelay::read(bytes)? {
        FromRelay::Cookie { nonce, format, .. } => Some((nonce, format == FORMAT)),
        _ => None,
    }
}

/// The connection to a relay. Like the rest of this library it has neither a socket nor a clock.
pub struct Client {
    nonce: u64,
    cookie: Option<u64>,
    wish: Wish,
    /// The server has granted it.
    is_in: bool,
    was_in: bool,
    /// The number of the game that we host.
    id: u32,
    status: Status,
    said: Status,
    since: f64,
    last_heard: f64,
    last_sent: f64,
    knocked: f64,
    /// When we asked for the list, until it comes.
    looked: Option<f64>,
    ping: Option<f64>,
    list: Option<List>,
    trouble: Option<Trouble>,
    out: Vec<Vec<u8>>,
}

impl Client {
    /// Begins by looking for games.
    pub fn new(now: f64) -> Self {
        Client {
            nonce: secret(),
            cookie: None,
            wish: Wish::Look,
            is_in: false,
            was_in: false,
            id: 0,
            status: Status::default(),
            said: Status::default(),
            since: now,
            last_heard: now,
            last_sent: f64::MIN,
            knocked: now,
            looked: None,
            ping: None,
            list: None,
            trouble: None,
            out: vec![],
        }
    }

    fn wish(&mut self, wish: Wish, now: f64) {
        (self.wish, self.nonce) = (wish, secret());
        (self.is_in, self.was_in, self.id, self.trouble) = (false, false, 0, None);
        (self.since, self.last_heard, self.last_sent) = (now, now, f64::MIN);
    }

    /// Begins again with the same wish, as if no time had passed.
    pub fn restart(&mut self, now: f64) {
        self.cookie = None;
        self.wish(self.wish, now);
    }

    pub fn host(&mut self, name: Name, now: f64) {
        self.wish(Wish::Host { key: secret(), name }, now);
    }
    pub fn join(&mut self, id: u32, now: f64) {
        self.wish(Wish::Join { id }, now);
    }

    /// That of the game that we host, once the server knows it.
    pub fn id(&self) -> Option<u32> {
        (self.id != 0).then_some(self.id)
    }
    /// Whether the server does what we want at the moment.
    pub fn is_in(&self) -> bool {
        self.is_in
    }
    /// The games, once they are known.
    pub fn list(&self) -> Option<&List> {
        self.list.as_ref()
    }
    /// To the server and back.
    pub fn ping(&self) -> Ping {
        self.ping.map_or(0, to_ping)
    }
    /// Why it does not work. Somebody who only looks, or hosts already, keeps trying.
    pub fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    pub fn set_status(&mut self, status: Status) {
        self.status = Status { ping: self.ping(), ..status };
    }

    /// Throws somebody out, and keeps them out.
    pub fn remove(&mut self, guest: SocketAddr) {
        if let Some(channel) = channel(guest) {
            for _ in 0..3 {
                self.out.push(ToRelay::Remove { channel }.write());
            }
        }
    }

    pub fn leave(&mut self) {
        if self.wish != Wish::Look {
            for _ in 0..3 {
                self.out.push(ToRelay::Leave.write());
            }
        }
    }

    pub fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        if !self.is_in {
            return; // Everything is said again anyway.
        }
        match (self.wish, channel(to)) {
            (Wish::Host { .. }, Some(channel)) => self.out.push(ToRelay::ToGuest { channel, bytes }.write()),
            (Wish::Join { .. }, Some(0)) => self.out.push(ToRelay::ToHost(bytes).write()),
            _ => {}
        }
    }

    /// Takes a message from the server. If it is from somebody else in the game, it is returned.
    pub fn receive<'a>(&mut self, bytes: &'a [u8], now: f64) -> Option<(SocketAddr, &'a [u8])> {
        let message = FromRelay::read(bytes)?;
        if matches!(self.trouble, Some(Trouble::Denied(_))) {
            return None;
        }
        match message {
            FromRelay::Cookie { nonce, format, cookie } if nonce == self.nonce => {
                self.last_heard = now;
                if format != FORMAT {
                    self.trouble = Some(if format > FORMAT { Trouble::ServerIsNewer } else { Trouble::ServerIsOlder });
                    return None;
                }
                self.measure(now - self.knocked);
                (self.cookie, self.last_sent, self.trouble) = (Some(cookie), f64::MIN, None);
            }
            FromRelay::List { nonce, list } if nonce == self.nonce => {
                (self.last_heard, self.list, self.trouble) = (now, Some(list), None);
                if let Some(asked) = self.looked.take() {
                    self.measure(now - asked);
                }
            }
            FromRelay::Opened { nonce, id } if nonce == self.nonce => {
                (self.last_heard, self.id, self.trouble) = (now, id, None);
                (self.is_in, self.was_in, self.last_sent) = (true, true, f64::MIN);
            }
            FromRelay::Joined { nonce } if nonce == self.nonce => {
                (self.last_heard, self.is_in, self.was_in, self.trouble) = (now, true, true, None);
            }
            // After the server was restarted, the host may not be back yet.
            FromRelay::Denied { why: Denial::NoGame, .. } if self.was_in => {}
            FromRelay::Denied { nonce, why } if nonce == self.nonce => self.trouble = Some(Trouble::Denied(why)),
            FromRelay::Closed { why } if self.is_in && matches!(self.wish, Wish::Join { .. }) => {
                self.trouble = Some(Trouble::Denied(why));
            }
            FromRelay::Alive { time } => {
                self.last_heard = now;
                self.measure(to_micros(now).wrapping_sub(time) as f64 / 1e6);
            }
            FromRelay::Unknown if self.is_in || self.wish == Wish::Look || self.cookie.is_some() => self.start_over(),
            FromRelay::FromHost(bytes) if self.is_in => {
                self.last_heard = now;
                return Some((the_host(), bytes));
            }
            FromRelay::FromGuest { channel, bytes } if self.is_in && channel != 0 => {
                self.last_heard = now;
                return Some((stand_in(channel), bytes));
            }
            _ => {}
        }
        None
    }

    fn measure(&mut self, took: f64) {
        let took = took.clamp(0.0, PATIENCE);
        self.ping = Some(self.ping.map_or(took, |before| before + (took - before) * 0.2));
    }

    fn start_over(&mut self) {
        (self.is_in, self.cookie, self.last_sent) = (false, None, f64::MIN);
    }

    /// Sends what is due. To be called every frame.
    pub fn tell(&mut self, now: f64) {
        if matches!(self.trouble, Some(Trouble::Denied(_) | Trouble::ServerIsNewer | Trouble::ServerIsOlder)) {
            return;
        }
        if now - self.last_heard > PATIENCE {
            self.trouble = Some(Trouble::NoAnswer);
        }
        if self.is_in && now - self.last_heard > SILENCE {
            self.start_over();
        }
        let has_news = self.is_in && matches!(self.wish, Wish::Host { .. }) && Status { ping: 0, ..self.status } != Status { ping: 0, ..self.said };
        let every = match self.wish {
            _ if self.cookie.is_none() => RETRY_EVERY,
            Wish::Look if self.list.is_some() => LOOK_EVERY,
            Wish::Host { .. } if self.is_in => STATUS_EVERY,
            Wish::Join { .. } if self.is_in => return,
            _ => RETRY_EVERY,
        };
        if now - self.last_sent < every && !has_news {
            return;
        }
        // Without an answer the cookie may be too old.
        if !self.is_in && now - self.last_heard > SILENCE {
            self.cookie = None;
        }
        self.last_sent = now;
        // An answer that never came must not be mixed up with the next one.
        self.looked = (self.wish == Wish::Look && self.cookie.is_some()).then_some(now);
        let (nonce, version) = (self.nonce, version());
        let Some(cookie) = self.cookie else {
            self.knocked = now;
            self.out.push(ToRelay::Knock { format: FORMAT, nonce }.write());
            return;
        };
        self.out.push(
            match self.wish {
                Wish::Look => ToRelay::List { cookie, nonce, version },
                Wish::Join { id } => ToRelay::Join { cookie, nonce, id, version },
                Wish::Host { .. } if self.is_in => {
                    self.said = self.status;
                    ToRelay::Status { status: self.status, time: to_micros(now) }
                }
                Wish::Host { key, name } => {
                    self.said = self.status;
                    ToRelay::Open { cookie, nonce, key, id: self.id, version, release: release(), name, status: self.status }
                }
            }
            .write(),
        );
    }

    pub fn take_messages(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_journey() {
        let status = Status { players: 3, has_room: true, is_playing: false, is_locked: true, ping: 80 };
        for m in [
            ToRelay::Knock { format: 1, nonce: 2 },
            ToRelay::List { cookie: 1, nonce: 2, version: 3 },
            ToRelay::Open { cookie: 1, nonce: 2, key: 3, id: 4, version: 5, release: [2, 0, 1], name: [3, 4], status },
            ToRelay::Join { cookie: 1, nonce: 2, id: 3, version: 4 },
            ToRelay::Status { status, time: 9 },
            ToRelay::ToHost(b"hello"),
            ToRelay::ToGuest { channel: 7, bytes: b"hello" },
            ToRelay::Leave,
            ToRelay::Remove { channel: 7 },
            ToRelay::Stats { nonce: 7 },
        ] {
            let bytes = m.write();
            assert_eq!(ToRelay::read(&bytes), Some(m));
            assert_eq!(FromRelay::read(&bytes), None);
            (0..bytes.len()).for_each(|n| _ = ToRelay::read(&bytes[..n]));
        }
        let games = vec![Listed { id: 123_456, name: [1, 2], status }; MOST_LISTED];
        let stats = Stats { games: 1, locked: 2, playing: 3, guests: 4, players: 5, bytes: 6, ..Default::default() };
        for m in [
            FromRelay::Cookie { nonce: 1, format: 2, cookie: 3 },
            FromRelay::List { nonce: 1, list: List { games, total: 99, others: 3, newest: [2, 1, 0] } },
            FromRelay::Opened { nonce: 1, id: 2 },
            FromRelay::Joined { nonce: 1 },
            FromRelay::Denied { nonce: 1, why: Denial::Closed },
            FromRelay::Alive { time: 1 },
            FromRelay::FromHost(b"hello"),
            FromRelay::FromGuest { channel: 7, bytes: b"hello" },
            FromRelay::Closed { why: Denial::Removed },
            FromRelay::Unknown,
            FromRelay::Stats { nonce: 1, stats },
        ] {
            let bytes = m.write();
            assert!(bytes.len() <= LONGEST, "{} bytes", bytes.len());
            assert_eq!(FromRelay::read(&bytes), Some(m));
            assert_eq!(ToRelay::read(&bytes), None);
            (0..bytes.len()).for_each(|n| _ = FromRelay::read(&bytes[..n]));
        }
        assert!(Denial::ALL.iter().enumerate().all(|(i, d)| *d as usize == i));
    }

    /// Every version ever released relies on these.
    #[test]
    fn the_greeting_never_changes() {
        let knock = ToRelay::Knock { format: 0x0201, nonce: 3 }.write();
        assert_eq!((&knock[..15], knock.len()), (&b"BMBR\0\x01\x02\x03\0\0\0\0\0\0\0"[..], 64));
        let cookie = FromRelay::Cookie { nonce: 3, format: 0x0201, cookie: 4 }.write();
        assert_eq!(cookie, b"BMBR\x10\x03\0\0\0\0\0\0\0\x01\x02\x04\0\0\0\0\0\0\0");
        let longer = [&cookie[..], b"more"].concat();
        assert!(FromRelay::read(&longer).is_some());
    }

    /// The server that everybody uses may be older than the game.
    #[test]
    fn older_servers_list_all_games() {
        let bytes = ToRelay::Status { status: Status { is_locked: true, ..Default::default() }, time: 0 }.write();
        assert_eq!(bytes[6], 0b1100);
    }

    #[test]
    fn stand_ins_are_told_apart() {
        for n in [0, 1, 300, u16::MAX] {
            assert_eq!(channel(stand_in(n)), Some(n));
        }
        assert_eq!(channel("10.0.0.1:1".parse().unwrap()), None);
    }
}
