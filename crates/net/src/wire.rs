//! The messages, and how they look as bytes. Whatever arrives may come from anybody, so reading
//! checks everything and never trusts a length.

use crate::{Inputs, Ping, PlayerName, password::Proof, relay::Name, to_micros, version};
use boomboom_rules::{Bots, Config, Dir, Experiments, Level, Loot, MAX_PLAYERS, PlayerInput, Rates, most_players};

/// Part of [`version`]. Goes up when messages change, or rules in a way that its rounds do not notice.
pub const PROTOCOL: u64 = 15;
/// Several copies of the game at one computer may have been in the same game before.
const MOST_TOKENS: usize = 8;
const MAGIC: [u8; 4] = *b"BOOM";
/// Small enough to get everywhere in one piece.
pub const LONGEST: usize = 1200;
/// The most steps in one message, after which nothing can be left to read.
const MOST_STEPS: usize = 4000;

/// Who has a seat, instead of a guest's number.
pub const NOBODY: u8 = 0;
pub const THE_HOST: u8 = 1;

/// What somebody plays with, as far as others care.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Device {
    #[default]
    Unknown,
    Keyboard,
    Gamepad,
    /// Nobody. The host's computer plays.
    Bot,
}

/// Between rounds one person chooses what comes next, and everybody else watches them do it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pick {
    /// The slot of that person, or [`Pick::HOST`].
    pub slot: u8,
    /// The number of what they are at. Only the game knows what it means.
    pub choice: u8,
    /// How far they have got with making it final, from 0 to 255.
    pub hold: u8,
}

impl Pick {
    /// Somebody at the host's computer who does not play.
    pub const HOST: u8 = 254;
    const NOBODY: u8 = 255;
}

/// One of the player slots, which are also the colours.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Seat {
    /// [`NOBODY`], [`THE_HOST`] or the number of a guest.
    pub owner: u8,
    /// Which of the players at that computer.
    pub index: u8,
    pub device: Device,
    /// To the host and back.
    pub ping: Ping,
    /// Nothing has been heard from there for a while. The place is kept in case they come back.
    pub is_lost: bool,
}

/// Somebody at a guest's computer would like to have another slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Want {
    /// Goes up with every wish, so that each counts once. Zero if there has been none.
    pub number: u8,
    pub person: u8,
    pub slot: u8,
}

/// By slot or by person.
pub type Names = [PlayerName; MAX_PLAYERS];

/// What a number of steps in a row were played with.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Steps {
    /// The number of the first one. A round starts with step 1.
    pub first: u32,
    pub list: Vec<Inputs>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct FromGuest {
    pub token: u64,
    pub number: u32,
    /// The guest's clock in microseconds, which the host sends back.
    pub time: u32,
    pub ping: Ping,
    /// Who plays at this computer, a bit for each person. They keep their number for as long as they are there.
    pub people: u8,
    pub want: Want,
    /// Which of them have a gamepad, a bit each. The others have a keyboard.
    pub gamepads: u8,
    /// How they call themselves. Only now and then, as it hardly ever changes.
    pub names: Option<Names>,
    /// Wants the round after this one to begin, with this choice.
    pub next_after: u32,
    pub next_choice: u8,
    /// Is choosing, or would like to.
    pub pick: Option<Pick>,
    pub round: u32,
    /// The last step that the guest knows everybody's inputs of.
    pub have: u32,
    /// By person, not by player.
    pub steps: Steps,
}

#[derive(Clone, PartialEq, Debug)]
pub struct FromHost {
    pub token: u64,
    pub number: u32,
    pub echo: u32,
    /// How long the host kept that, in microseconds.
    pub kept: u32,
    /// The guest's own number.
    pub you: u8,
    pub seats: [Seat; MAX_PLAYERS],
    /// Of those who have them, now and then.
    pub names: Option<Names>,
    pub wins: [u32; MAX_PLAYERS],
    pub ties: u32,
    /// Who chooses the next round.
    pub pick: Option<Pick>,
    /// The only thing they can choose, if there is no more than that.
    pub only_choice: Option<u8>,
    /// The password, for those who know the one that they got in with. See [`crate::password::seal`]. Empty if there
    /// is none. Comes together with the names.
    pub password: Vec<u8>,
    pub round: Option<RoundNews>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct RoundNews {
    pub number: u32,
    pub config: Config,
    pub seed: u64,
    /// What it looks like. Only the game knows what it means.
    pub looks: [u8; 2],
    /// Which seats take part, a bit each.
    pub slots: u8,
    /// The player of each person at the guest's computer.
    pub yours: [Option<u8>; MAX_PLAYERS],
    pub paused: bool,
    /// The last step that is decided.
    pub now: u32,
    /// The one that the host shows, and how much of the next one has passed, in parts of 256.
    pub shown: u32,
    pub part: u8,
    /// How many steps before they were needed the guest's inputs came lately, at the least. Negative if they were too
    /// late, and `None` if there were none.
    pub margin: Option<i16>,
    /// The last step the guest's inputs have arrived for.
    pub got: u32,
    /// The state of the round after one of the steps.
    pub compare: (u32, u64),
    /// How many of the steps after `now` are known already, for each player. They come after the others in `steps`.
    pub early: [u8; MAX_PLAYERS],
    pub steps: Steps,
}

/// The answer to somebody looking for games.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Found {
    /// Another number for every game, so that one that answers from several addresses is known to be the same.
    pub host: u64,
    pub name: Name,
    pub same_version: bool,
    pub players: u8,
    pub has_room: bool,
    pub playing: bool,
    /// Takes a password.
    pub is_locked: bool,
    /// How long the host kept the question, in seconds.
    pub kept: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub enum ToHost {
    Ask { nonce: u64 },
    /// With a proof once the host has asked for one, see [`crate::password`]. `was` are tokens from before, for somebody
    /// who comes back.
    Hello { nonce: u64, version: u64, people: u8, was: Vec<u64>, proof: Option<Proof> },
    Update(FromGuest),
    /// `is_final` unless the program just ends, and may be started again soon.
    Bye { token: u64, is_final: bool },
}

#[derive(Clone, PartialEq, Debug)]
pub enum ToGuest {
    Found { nonce: u64, version: u64, found: Found },
    /// `host` is that of [`Found`], to know the game again wherever it is found.
    Welcome { nonce: u64, token: u64, host: u64, name: Name },
    /// It takes a password, and there was none or a wrong one.
    Locked { nonce: u64, salt: u64, is_wrong: bool },
    /// Because of another version, or because there is no more room.
    Refused { nonce: u64, version: bool },
    Update(Box<FromHost>),
    /// What the people of another guest pressed, passed on before the host itself has looked at it. By person, with the player
    /// of each.
    Presses { token: u64, round: u32, players: [Option<u8>; MAX_PLAYERS], steps: Steps },
    Bye { token: u64, why: Bye },
}

/// Why a guest is not in the game any more.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bye {
    HostLeft,
    Removed,
    /// Has been away for too long.
    TooLate,
}

/// The message that looks for games.
pub fn ask(nonce: u64) -> Vec<u8> {
    ToHost::Ask { nonce }.write()
}

/// Reads an answer to [`ask`].
pub fn found(bytes: &[u8], asked: u64) -> Option<Found> {
    match ToGuest::read(bytes)? {
        ToGuest::Found { nonce, version: theirs, found } if nonce == asked => Some(Found { same_version: theirs == version(), ..found }),
        _ => None,
    }
}

// --- Bytes -----------------------------------------------------------------------------------------

pub(crate) struct Writer(pub Vec<u8>);

macro_rules! numbers {
    ($($kind:ident)+) => {
        impl Writer { $(pub fn $kind(&mut self, v: $kind) { self.0.extend(v.to_le_bytes()); })+ }
        impl Reader<'_> { $(pub fn $kind(&mut self) -> Option<$kind> { Some($kind::from_le_bytes(self.take()?)) })+ }
    };
}
numbers!(u8 u16 i16 u32 u64);

pub(crate) struct Reader<'a>(pub &'a [u8]);

impl Reader<'_> {
    pub fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (now, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*now)
    }
    fn bool(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

fn pack(input: &PlayerInput) -> [u8; 4] {
    let bit = |on: bool, place: u32| (on as u8) << place;
    let dir = |d: Option<Dir>| d.map_or(0, |d| d as u8 + 1);
    let held = (0..4).fold(0, |bits, i| bits | bit(input.held[i], i as u32));
    let buttons = held | bit(input.bomb, 4) | bit(input.use_item, 5) | bit(input.use_held, 6) | bit(input.quits, 7);
    [buttons, dir(input.tapped) | dir(input.face) << 4, input.stick_x as u8, input.stick_y as u8]
}

fn unpack(bytes: [u8; 4]) -> Option<PlayerInput> {
    let [buttons, dirs, x, y] = bytes;
    let bit = |place: u32| buttons >> place & 1 == 1;
    let dir = |n: u8| match n {
        0 => Some(None),
        1..=4 => Some(Some(Dir::ALL[n as usize - 1])),
        _ => None,
    };
    let stick = |b: u8| Some(b as i8).filter(|v| (-100..=100).contains(v));
    Some(PlayerInput {
        tapped: dir(dirs & 15)?,
        held: std::array::from_fn(|i| bit(i as u32)),
        stick_x: stick(x)?,
        stick_y: stick(y)?,
        face: dir(dirs >> 4)?,
        bomb: bit(4),
        use_item: bit(5),
        use_held: bit(6),
        quits: bit(7),
    })
}

impl Writer {
    fn pick(&mut self, pick: Option<Pick>) {
        let pick = pick.unwrap_or(Pick { slot: Pick::NOBODY, ..Default::default() });
        self.0.extend([pick.slot, pick.choice, pick.hold]);
    }
    /// Only those that are not as usual.
    fn rates(&mut self, rates: &Rates) {
        self.u8(rates.changes().count() as u8);
        for (what, rate) in rates.changes() {
            self.u8(what.index() as u8);
            self.u16(rate);
        }
    }
    fn names(&mut self, names: &Option<Names>) {
        self.u8(names.is_some() as u8);
        for name in names.iter().flatten() {
            let text = name.to_string();
            self.u8(text.len() as u8);
            self.0.extend(text.as_bytes());
        }
    }
}

impl Reader<'_> {
    fn pick(&mut self) -> Option<Option<Pick>> {
        let [slot, choice, hold] = self.take()?;
        match slot {
            Pick::NOBODY => Some(None),
            Pick::HOST => Some(Some(Pick { slot, choice, hold })),
            _ => ((slot as usize) < MAX_PLAYERS).then_some(Some(Pick { slot, choice, hold })),
        }
    }
    fn rates(&mut self) -> Option<Rates> {
        let mut rates = Rates::default();
        for _ in 0..self.u8()? {
            let what = *Loot::ALL.get(self.u8()? as usize)?;
            rates.set(what, self.u16()?);
        }
        Some(rates)
    }
    /// Refuses names that nobody could have given themselves.
    fn names(&mut self) -> Option<Option<Names>> {
        if !self.bool()? {
            return Some(None);
        }
        let mut names = Names::default();
        for name in &mut names {
            let length = self.u8()? as usize;
            let (text, rest) = self.0.split_at_checked(length)?;
            self.0 = rest;
            let text = std::str::from_utf8(text).ok()?;
            *name = PlayerName::new(text);
            if name.to_string() != text {
                return None;
            }
        }
        Some(Some(names))
    }
    fn want(&mut self) -> Option<Want> {
        let [number, person, slot] = self.take()?;
        ((person as usize) < MAX_PLAYERS && (slot as usize) < MAX_PLAYERS).then_some(Want { number, person, slot })
    }
}

fn device(number: u8) -> Option<Device> {
    [Device::Unknown, Device::Keyboard, Device::Gamepad, Device::Bot].get(number as usize).copied()
}

impl Writer {
    fn new(kind: u8) -> Self {
        let mut w = Writer(MAGIC.to_vec());
        w.u8(kind);
        w
    }

    /// As many steps as fit. Each is one byte that says whose inputs changed, followed by those. If
    /// nobody's did, there comes the number of further steps like that instead.
    fn steps(&mut self, first: u32, list: impl IntoIterator<Item = Inputs>) {
        self.u32(first);
        let count_at = self.0.len();
        self.u16(0);
        let (mut count, mut before, mut quiet) = (0u16, [[0; 4]; MAX_PLAYERS], None::<usize>);
        for inputs in list.into_iter().take(MOST_STEPS) {
            if self.0.len() + 1 + 4 * MAX_PLAYERS > LONGEST {
                break;
            }
            let now = inputs.each_ref().map(pack);
            let changed = (0..MAX_PLAYERS).fold(0u8, |bits, i| bits | ((now[i] != before[i]) as u8) << i);
            match quiet {
                Some(at) if changed == 0 && self.0[at] < u8::MAX => self.0[at] += 1,
                _ => {
                    self.u8(changed);
                    quiet = (changed == 0).then_some(self.0.len());
                    if changed == 0 {
                        self.u8(0);
                    }
                    for i in (0..MAX_PLAYERS).filter(|i| changed >> i & 1 == 1) {
                        self.0.extend(now[i]);
                    }
                }
            }
            before = now;
            count += 1;
        }
        self.0[count_at..count_at + 2].copy_from_slice(&count.to_le_bytes());
    }
}

impl Reader<'_> {
    fn steps(&mut self) -> Option<Steps> {
        let first = self.u32()?;
        let count = self.u16()? as usize;
        if count > MOST_STEPS || first.checked_add(count as u32).is_none() {
            return None;
        }
        let mut list = Vec::with_capacity(count);
        let mut now = Inputs::default();
        while list.len() < count {
            let changed = self.u8()?;
            let mut times = 1;
            if changed == 0 {
                times += self.u8()? as usize;
            }
            for i in (0..MAX_PLAYERS).filter(|i| changed >> i & 1 == 1) {
                now[i] = unpack(self.take()?)?;
            }
            if list.len() + times > count {
                return None;
            }
            list.extend(std::iter::repeat_n(now, times));
        }
        Some(Steps { first, list })
    }
}

impl ToHost {
    pub fn write(&self) -> Vec<u8> {
        match self {
            ToHost::Ask { nonce } => {
                let mut w = Writer::new(0);
                w.u64(*nonce);
                w.0
            }
            ToHost::Hello { nonce, version, people, was, proof } => {
                let mut w = Writer::new(1);
                w.u64(*nonce);
                w.u64(*version);
                w.u8(*people);
                w.u8(was.len().min(MOST_TOKENS) as u8);
                was.iter().take(MOST_TOKENS).for_each(|t| w.u64(*t));
                w.0.extend(proof.iter().flatten());
                w.0
            }
            ToHost::Update(m) => {
                let mut w = Writer::new(2);
                w.u64(m.token);
                w.u32(m.number);
                w.u32(m.time);
                w.u16(m.ping);
                w.u8(m.people);
                w.0.extend([m.want.number, m.want.person, m.want.slot]);
                w.u8(m.gamepads);
                w.names(&m.names);
                w.u32(m.next_after);
                w.u8(m.next_choice);
                w.pick(m.pick);
                w.u32(m.round);
                w.u32(m.have);
                w.steps(m.steps.first, m.steps.list.iter().copied());
                w.0
            }
            ToHost::Bye { token, is_final } => {
                let mut w = Writer::new(3);
                w.u64(*token);
                w.u8(*is_final as u8);
                w.0
            }
        }
    }

    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut r = Reader(bytes.strip_prefix(&MAGIC)?);
        let message = match r.u8()? {
            0 => ToHost::Ask { nonce: r.u64()? },
            1 => {
                let (nonce, version, people) = (r.u64()?, r.u64()?, r.u8()?);
                let count = r.u8()? as usize;
                if count > MOST_TOKENS {
                    return None;
                }
                let was = (0..count).map(|_| r.u64()).collect::<Option<_>>()?;
                ToHost::Hello { nonce, version, people, was, proof: if r.0.is_empty() { None } else { Some(r.take()?) } }
            }
            2 => ToHost::Update(FromGuest {
                token: r.u64()?,
                number: r.u32()?,
                time: r.u32()?,
                ping: r.u16()?,
                people: r.u8()?,
                want: r.want()?,
                gamepads: r.u8()?,
                names: r.names()?,
                next_after: r.u32()?,
                next_choice: r.u8()?,
                pick: r.pick()?,
                round: r.u32()?,
                have: r.u32()?,
                steps: r.steps()?,
            }),
            3 => ToHost::Bye { token: r.u64()?, is_final: r.bool()? },
            _ => return None,
        };
        r.0.is_empty().then_some(message)
    }
}

impl ToGuest {
    pub fn write(&self) -> Vec<u8> {
        match self {
            ToGuest::Found { nonce, version, found } => {
                let mut w = Writer::new(16);
                w.u64(*nonce);
                w.u64(*version);
                w.u8(found.players);
                w.u8(found.playing as u8);
                w.u64(found.host);
                w.0.extend(found.name);
                w.u8(found.has_room as u8 | (found.is_locked as u8) << 1);
                w.u32(to_micros(found.kept));
                w.0
            }
            ToGuest::Welcome { nonce, token, host, name } => {
                let mut w = Writer::new(17);
                w.u64(*nonce);
                w.u64(*token);
                w.u64(*host);
                w.0.extend(name);
                w.0
            }
            ToGuest::Locked { nonce, salt, is_wrong } => {
                let mut w = Writer::new(21);
                w.u64(*nonce);
                w.u64(*salt);
                w.u8(*is_wrong as u8);
                w.0
            }
            ToGuest::Refused { nonce, version } => {
                let mut w = Writer::new(18);
                w.u64(*nonce);
                w.u8(*version as u8);
                w.0
            }
            ToGuest::Update(m) => {
                let steps = m.round.as_ref().map(|r| (r.steps.first, &r.steps.list[..]));
                m.write_with(steps.unwrap_or_default().0, steps.unwrap_or_default().1.iter().copied())
            }
            ToGuest::Presses { token, round, players, steps } => {
                let mut w = Writer::new(22);
                w.u64(*token);
                w.u32(*round);
                w.0.extend(players.map(|p| p.unwrap_or(u8::MAX)));
                w.steps(steps.first, steps.list.iter().copied());
                w.0
            }
            ToGuest::Bye { token, why } => {
                let mut w = Writer::new(20);
                w.u64(*token);
                w.u8(*why as u8);
                w.0
            }
        }
    }

    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut r = Reader(bytes.strip_prefix(&MAGIC)?);
        let message = match r.u8()? {
            // Whatever other versions may add at its end, they should at least show up as such.
            16 => {
                let (nonce, version) = (r.u64()?, r.u64()?);
                let mut found = Found { players: r.u8()?.min(MAX_PLAYERS as u8), playing: r.bool()?, ..Found::default() };
                if !r.0.is_empty() {
                    (found.host, found.name) = (r.u64()?, r.take()?);
                    let bits = r.u8()?;
                    (found.has_room, found.is_locked) = (bits & 1 == 1, bits >> 1 & 1 == 1);
                    found.kept = r.u32()? as f64 / 1e6;
                }
                return Some(ToGuest::Found { nonce, version, found });
            }
            17 => ToGuest::Welcome { nonce: r.u64()?, token: r.u64()?, host: r.u64()?, name: r.take()? },
            18 => ToGuest::Refused { nonce: r.u64()?, version: r.bool()? },
            19 => ToGuest::Update(Box::new(FromHost::read(&mut r)?)),
            20 => ToGuest::Bye { token: r.u64()?, why: *[Bye::HostLeft, Bye::Removed, Bye::TooLate].get(r.u8()? as usize)? },
            21 => ToGuest::Locked { nonce: r.u64()?, salt: r.u64()?, is_wrong: r.bool()? },
            22 => {
                let (token, round) = (r.u64()?, r.u32()?);
                let players: [u8; MAX_PLAYERS] = r.take()?;
                ToGuest::Presses { token, round, players: players.map(|p| Some(p).filter(|p| *p != u8::MAX)), steps: r.steps()? }
            }
            _ => return None,
        };
        r.0.is_empty().then_some(message)
    }
}

impl FromHost {
    /// With steps from elsewhere, so that the host need not copy them first.
    pub fn write_with(&self, first: u32, steps: impl IntoIterator<Item = Inputs>) -> Vec<u8> {
        let mut w = Writer::new(19);
        w.u64(self.token);
        w.u32(self.number);
        w.u32(self.echo);
        w.u32(self.kept);
        w.u8(self.you);
        for seat in &self.seats {
            w.u8(seat.owner);
            w.u8(seat.index);
            w.u8(seat.device as u8 | (seat.is_lost as u8) << 7);
            w.u16(seat.ping);
        }
        w.names(&self.names);
        for wins in self.wins {
            w.u32(wins);
        }
        w.u32(self.ties);
        w.pick(self.pick);
        w.u8(self.only_choice.unwrap_or(u8::MAX));
        w.u8(self.password.len() as u8);
        w.0.extend(&self.password);
        w.u8(self.round.is_some() as u8);
        if let Some(r) = &self.round {
            w.u32(r.number);
            w.u8(r.config.level as u8);
            w.u8(r.config.players as u8);
            w.u8(r.config.width as u8);
            w.u8(r.config.height as u8);
            w.u8(r.config.veteran as u8);
            w.u8(r.config.smooth as u8);
            w.u16(r.config.experiments.bits());
            w.rates(&r.config.rates);
            w.u32(r.config.bots.bits());
            w.u64(r.seed);
            w.0.extend(r.looks);
            w.u8(r.slots);
            for player in r.yours {
                w.u8(player.unwrap_or(u8::MAX));
            }
            w.u8(r.paused as u8);
            w.u32(r.now);
            w.u32(r.shown);
            w.u8(r.part);
            w.i16(r.margin.unwrap_or(i16::MIN));
            w.u32(r.got);
            w.u32(r.compare.0);
            w.u64(r.compare.1);
            w.0.extend(r.early);
            w.steps(first, steps);
        }
        w.0
    }

    fn read(r: &mut Reader) -> Option<Self> {
        let mut m = FromHost {
            token: r.u64()?,
            number: r.u32()?,
            echo: r.u32()?,
            kept: r.u32()?,
            you: r.u8()?,
            seats: Default::default(),
            names: None,
            wins: Default::default(),
            ties: 0,
            pick: None,
            only_choice: None,
            password: vec![],
            round: None,
        };
        for seat in &mut m.seats {
            let (owner, index, bits) = (r.u8()?, r.u8()?, r.u8()?);
            *seat = Seat { owner, index, device: device(bits & 127)?, ping: r.u16()?, is_lost: bits >> 7 == 1 };
        }
        m.names = r.names()?;
        for wins in &mut m.wins {
            *wins = r.u32()?;
        }
        m.ties = r.u32()?;
        m.pick = r.pick()?;
        m.only_choice = Some(r.u8()?).filter(|c| *c != u8::MAX);
        let length = r.u8()? as usize;
        let (password, rest) = r.0.split_at_checked(length)?;
        (m.password, r.0) = (password.to_vec(), rest);
        if r.bool()? {
            let number = r.u32()?;
            let config = Config {
                level: *Level::ALL.get(r.u8()? as usize)?,
                players: r.u8()? as usize,
                width: r.u8()? as i32,
                height: r.u8()? as i32,
                veteran: r.bool()?,
                smooth: r.bool()?,
                experiments: Experiments::from_bits(r.u16()?),
                rates: r.rates()?,
                bots: Bots::from_bits(r.u32()?),
            };
            let side = |n: i32| (3..=99).contains(&n) && n % 2 == 1;
            let fits = side(config.width) && side(config.height) && (2..=most_players(config.width, config.height)).contains(&config.players);
            let (seed, looks, slots) = (r.u64()?, r.take()?, r.u8()?);
            if !fits || slots.count_ones() as usize != config.players {
                return None;
            }
            let mut yours = [None; MAX_PLAYERS];
            for player in &mut yours {
                *player = match r.u8()? {
                    u8::MAX => None,
                    i if (i as usize) < config.players => Some(i),
                    _ => return None,
                };
            }
            m.round = Some(RoundNews {
                number,
                config,
                seed,
                looks,
                slots,
                yours,
                paused: r.bool()?,
                now: r.u32()?,
                shown: r.u32()?,
                part: r.u8()?,
                margin: Some(r.i16()?).filter(|m| *m != i16::MIN),
                got: r.u32()?,
                compare: (r.u32()?, r.u64()?),
                early: r.take()?,
                steps: r.steps()?,
            });
        }
        Some(m)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use boomboom_rules::Rng;

    fn any_input(rng: &mut Rng) -> PlayerInput {
        let mut dir = || Some(rng.below(5) as usize).filter(|n| *n < 4).map(|n| Dir::ALL[n]);
        let (tapped, face) = (dir(), dir());
        PlayerInput {
            tapped,
            face,
            held: std::array::from_fn(|_| rng.below(2) == 0),
            stick_x: rng.below(201) as i8,
            stick_y: 0,
            bomb: rng.below(2) == 0,
            use_item: rng.below(2) == 0,
            use_held: rng.below(2) == 0,
            quits: rng.below(2) == 0,
        }
    }

    /// Mostly the same for a while, as real ones are.
    fn any_steps(rng: &mut Rng, count: usize) -> Steps {
        let mut now = Inputs::default();
        let mut list = vec![];
        for _ in 0..count {
            if rng.below(20) == 0 {
                let mut input = any_input(rng);
                input.stick_x = input.stick_x.clamp(-100, 100);
                now[rng.below(8) as usize] = input;
            }
            list.push(now);
        }
        Steps { first: rng.below(100_000), list }
    }

    fn examples(rng: &mut Rng) -> (Vec<ToHost>, Vec<ToGuest>) {
        let token = (rng.next_u32() as u64) << 32 | rng.next_u32() as u64;
        let from_guest = FromGuest {
            token, number: 5, time: 77, ping: 31, people: 0b11, want: Want { number: 4, person: 7, slot: 0 }, gamepads: 0b10, names: Some(["Zoë", "Дмитро", "", "Nguyễn", "", "", "", "ỹỹỹỹỹỹỹỹỹỹỹỹ"].map(PlayerName::new)), next_after: 1, next_choice: 4,
            pick: Some(Pick { slot: 3, choice: 7, hold: 200 }), round: 2, have: 900, steps: any_steps(rng, 40),
        };
        let mut rates = Rates::default();
        [Loot::ALL[0], Loot::ALL[7], Loot::Egg].into_iter().for_each(|l| rates.set(l, 1234));
        let round = RoundNews {
            number: 4,
            config: Config { level: Level::Snow, players: 3, width: 21, height: 11, veteran: true, smooth: true, experiments: Experiments::from_bits(0b10_0100_0001), rates, bots: Bots::default().with(1, boomboom_rules::Skill::Hard) },
            seed: token,
            looks: [3, 200],
            slots: 0b1000_0101,
            yours: [Some(1), None, Some(2), None, None, None, None, None],
            paused: false,
            now: 1234,
            shown: 1240,
            part: 77,
            margin: Some(-7),
            got: 1240,
            compare: (1200, token),
            early: [1, 2, 3, 4, 5, 6, 7, 255],
            steps: any_steps(rng, 150),
        };
        let from_host = |round: Option<RoundNews>| {
            let seats = std::array::from_fn(|i| Seat { owner: i as u8, index: 1, device: Device::Gamepad, ping: 300, is_lost: i == 2 });
            FromHost { token, number: 9, echo: 5, kept: 6, you: 2, seats, names: round.is_none().then(|| ["ỹỹỹỹỹỹỹỹỹỹỹỹ"; 8].map(PlayerName::new)), wins: [1, 2, 3, 4, 5, 6, 7, 1 << 20], ties: 3, pick: None, only_choice: round.is_some().then_some(6), password: vec![7; 9], round }
        };
        (
            vec![ToHost::Ask { nonce: token }, ToHost::Hello { nonce: token, version: 5, people: 255, was: vec![], proof: None }, ToHost::Hello { nonce: token, version: 5, people: 1, was: vec![token, 7], proof: Some([7; 32]) }, ToHost::Update(from_guest), ToHost::Bye { token, is_final: false }],
            vec![
                ToGuest::Found { nonce: token, version: 6, found: Found { host: 9, name: [4, 5], players: 3, has_room: true, playing: true, is_locked: true, kept: 0.25, same_version: false } },
                ToGuest::Welcome { nonce: 1, token, host: 9, name: [4, 5] },
                ToGuest::Locked { nonce: 1, salt: token, is_wrong: true },
                ToGuest::Refused { nonce: 1, version: true },
                ToGuest::Update(Box::new(from_host(None))),
                ToGuest::Update(Box::new(from_host(Some(round)))),
                ToGuest::Presses { token, round: 3, players: [Some(0), None, Some(7), None, None, None, None, None], steps: any_steps(rng, 40) },
                ToGuest::Bye { token, why: Bye::TooLate },
            ],
        )
    }

    #[test]
    fn messages_survive_the_journey() {
        let mut rng = Rng::new(1);
        for _ in 0..200 {
            let (to_host, to_guest) = examples(&mut rng);
            for m in to_host {
                assert_eq!(ToHost::read(&m.write()), Some(m));
            }
            for m in to_guest {
                assert_eq!(ToGuest::read(&m.write()), Some(m));
            }
        }
    }

    #[test]
    fn names_from_others_are_checked() {
        let read = |text: &[u8]| {
            let mut bytes = vec![1, text.len() as u8];
            bytes.extend(text);
            bytes.extend([0; 7]);
            Reader(&bytes).names()
        };
        assert_eq!(read("Zoë".as_bytes()).unwrap().unwrap()[0].to_string(), "Zoë");
        for bad in ["\u{202e}abc", "a\nb", " a", "a  b", "abcdefghijklm", "\0"] {
            assert_eq!(read(bad.as_bytes()), None, "{bad:?}");
        }
        assert_eq!(read(&[0xff, 0xfe]), None);
        assert_eq!(Reader(&[1, 200, b'a']).names(), None, "longer than it is");
        assert_eq!(Reader(&[0]).names(), Some(None));
    }

    #[test]
    fn what_does_not_fit_is_left_for_later() {
        let mut rng = Rng::new(2);
        let list: Vec<Inputs> = (0..500).map(|_| std::array::from_fn(|_| PlayerInput { stick_x: 0, ..any_input(&mut rng) })).collect();
        let mut w = Writer::new(0);
        w.steps(7, list.iter().copied());
        assert!(w.0.len() <= LONGEST && w.0.len() > LONGEST - 80, "{}", w.0.len());
        let read = Reader(&w.0[5..]).steps().unwrap();
        assert!((30..60).contains(&read.list.len()), "{}", read.list.len());
        assert_eq!(read.list, list[..read.list.len()]);
        // Standing still takes next to nothing.
        let mut w = Writer::new(0);
        w.steps(7, [Inputs::default(); 2000]);
        assert!(w.0.len() < 40, "{}", w.0.len());
        assert_eq!(Reader(&w.0[5..]).steps().unwrap().list.len(), 2000);
    }

    #[test]
    fn nonsense_does_no_harm() {
        let mut rng = Rng::new(3);
        for _ in 0..300 {
            let (to_host, to_guest) = examples(&mut rng);
            let all = to_host.iter().map(ToHost::write).chain(to_guest.iter().map(ToGuest::write));
            for mut bytes in all {
                for _ in 0..1 + rng.below(4) {
                    let at = 4 + rng.below(bytes.len() as u32 - 4) as usize;
                    bytes[at] = rng.next_u32() as u8;
                }
                bytes.truncate(rng.below(bytes.len() as u32 * 2) as usize);
                _ = (ToHost::read(&bytes), ToGuest::read(&bytes));
            }
        }
        assert_eq!((ToHost::read(b""), ToHost::read(b"BOOM"), ToGuest::read(b"BOOM\x13")), (None, None, None));
    }
}
