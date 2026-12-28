//! Facts as bytes. Every fact has a number and a length, so that later versions can add more and
//! earlier ones can skip what they do not know.

use crate::{Device, End, Items, Meta, Mind, Player, Result, Role, Summary, Trouble};
use boomboom_rules::{Bots, Config, Experiments, ItemKind, Level, Loot, MAX_PLAYERS, most_players};

pub const MAGIC: &[u8; 7] = b"BMBPLAY";
/// Goes up when earlier versions of the game can no longer make sense of the file.
///
/// 2: players can leave in the middle of a round.
pub const FORMAT: u8 = 2;

/// The number of the alien egg among the item rates. It used to come right after the last item, wherever that was.
const EGG: u8 = 255;

/// What an item rate is about. Items that no block ever has cannot have a rate of their own, so if one has their number
/// anyway, that was the egg in the days before there was such an item.
fn loot_of(number: u8) -> Option<Loot> {
    match Loot::ALL.get(number as usize) {
        _ if number == EGG => Some(Loot::Egg),
        Some(what) if !what.has_rate() => Some(Loot::Egg),
        what => what.copied(),
    }
}

/// In place of a checksum that nobody had the time for.
pub const NO_MARK: u64 = 0;

pub const META: u8 = 1;
pub const STEPS: u8 = 2;
pub const SUMMARY: u8 = 3;

pub struct Part<'a> {
    pub kind: u8,
    pub bytes: &'a [u8],
    /// Where in the file it ends.
    pub end: usize,
}

/// Kind and length before, checksum and whole length after.
const AROUND: usize = 5 + 8;

/// The usual CRC-32.
fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |sum, byte| (0..8).fold(sum ^ u32::from(*byte), |s, _| s >> 1 ^ (0xedb8_8320 & (s & 1).wrapping_neg())))
}

pub fn write_part(out: &mut Vec<u8>, kind: u8, bytes: &[u8]) {
    let start = out.len();
    out.push(kind);
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    let sum = crc(&out[start..]);
    out.extend_from_slice(&sum.to_le_bytes());
    // Again at the end, to be able to start from there.
    out.extend_from_slice(&((bytes.len() + AROUND) as u32).to_le_bytes());
}

fn read_part(bytes: &[u8]) -> Option<(Part<'_>, usize)> {
    let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let length = number(1)? as usize;
    let end = length.checked_add(5)?;
    let inside = bytes.get(5..end)?;
    let whole = end.checked_add(8)?;
    (number(end)? == crc(&bytes[..end]) && number(end + 4)? as usize == whole).then_some((Part { kind: bytes[0], bytes: inside, end: whole }, whole))
}

/// All parts up to the first damaged one.
pub fn read_parts(file: &[u8]) -> std::result::Result<impl Iterator<Item = Part<'_>>, Trouble> {
    let head = MAGIC.len() + 1;
    if !file.starts_with(MAGIC) || file.len() < head {
        return Err(Trouble::NotAReplay);
    }
    if file[MAGIC.len()] > FORMAT {
        return Err(Trouble::TooNew);
    }
    let mut at = head;
    Ok(std::iter::from_fn(move || {
        let (part, length) = read_part(&file[at..])?;
        at += length;
        Some(Part { end: at, ..part })
    }))
}

/// Given the end of a file.
pub fn last_part(bytes: &[u8]) -> Option<Part<'_>> {
    let length = u32::from_le_bytes(*bytes.last_chunk()?) as usize;
    read_part(&bytes[bytes.len().checked_sub(length)?..]).map(|p| p.0)
}

// --- Numbers and facts ------------------------------------------------------------------------------

/// Seven bits per byte.
fn put_number(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn take_number(bytes: &mut &[u8]) -> Option<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let (byte, rest) = bytes.split_first()?;
        *bytes = rest;
        n |= u64::from(byte & 0x7f) << shift;
        if *byte < 0x80 {
            return Some(n);
        }
    }
    None
}

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn bytes(&mut self, fact: u8, bytes: &[u8]) {
        self.0.push(fact);
        put_number(&mut self.0, bytes.len() as u64);
        self.0.extend_from_slice(bytes);
    }
    /// Zeros are left out, as is everything else that is usual.
    fn number(&mut self, fact: u8, n: u64) {
        if n != 0 {
            let mut bytes = vec![];
            put_number(&mut bytes, n);
            self.bytes(fact, &bytes);
        }
    }
    fn text(&mut self, fact: u8, text: &str) {
        if !text.is_empty() {
            self.bytes(fact, text.as_bytes());
        }
    }
    fn items(&mut self, fact: u8, items: &Items) {
        if !items.is_empty() {
            let mut bytes = vec![];
            for (kind, count) in items {
                bytes.push(*kind as u8);
                put_number(&mut bytes, u64::from(*count));
            }
            self.bytes(fact, &bytes);
        }
    }
}

fn facts(mut bytes: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let mut list = vec![];
    while let Some((fact, rest)) = bytes.split_first() {
        bytes = rest;
        let length = usize::try_from(take_number(&mut bytes)?).ok()?;
        let (value, rest) = bytes.split_at_checked(length)?;
        list.push((*fact, value));
        bytes = rest;
    }
    Some(list)
}

fn number(mut bytes: &[u8]) -> Option<u64> {
    take_number(&mut bytes)
}
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
fn items(mut bytes: &[u8]) -> Option<Items> {
    let mut list = vec![];
    while let Some((kind, rest)) = bytes.split_first() {
        bytes = rest;
        let count = take_number(&mut bytes)?.min(u16::MAX.into()) as u16;
        // Those from a later version are nothing to us.
        if let Some(kind) = ItemKind::ALL.get(*kind as usize) {
            list.push((*kind, count));
        }
    }
    Some(list)
}

// --- What the parts hold ------------------------------------------------------------------------------

pub fn write_meta(m: &Meta) -> Vec<u8> {
    let mut w = Writer::default();
    w.text(1, &m.game);
    w.bytes(2, &m.rules.to_le_bytes());
    w.number(3, m.started);
    // So that small negative numbers are small as well.
    w.number(4, (m.utc_offset << 1 ^ m.utc_offset >> 31) as u32 as u64);
    w.number(5, m.config.level as u64);
    w.number(6, m.config.width as u64);
    w.number(7, m.config.height as u64);
    w.number(8, m.config.veteran as u64);
    w.number(9, m.config.smooth as u64);
    w.bytes(10, &m.seed.to_le_bytes());
    w.number(11, m.is_random_level as u64);
    w.number(12, m.role as u64);
    for (name, value) in &m.extras {
        let mut extra = Writer::default();
        extra.text(1, name);
        extra.text(2, value);
        w.bytes(13, &extra.0);
    }
    for p in &m.players {
        let mut player = Writer::default();
        player.number(1, p.slot.into());
        player.text(2, &p.name);
        if let Mind::Computer(name) = &p.mind {
            player.bytes(3, name.as_bytes());
        }
        player.number(4, p.device as u64);
        player.number(5, p.is_remote as u64);
        w.bytes(14, &player.0);
    }
    w.number(15, m.config.experiments.bits().into());
    let mut rates = vec![];
    for (what, rate) in m.config.rates.changes() {
        rates.push(if what == Loot::Egg { EGG } else { what.index() as u8 });
        put_number(&mut rates, rate.into());
    }
    w.bytes(16, &rates);
    w.number(17, m.config.bots.bits().into());
    w.0
}

pub fn meta(bytes: &[u8]) -> Option<Meta> {
    let mut m = Meta {
        game: String::new(),
        rules: 0,
        started: 0,
        utc_offset: 0,
        config: Config { level: Level::ALL[0], players: 0, width: 0, height: 0, veteran: false, smooth: false, experiments: Experiments::NONE, rates: Default::default(), bots: Default::default() },
        seed: 0,
        is_random_level: false,
        role: Role::Local,
        extras: vec![],
        players: vec![],
    };
    for (fact, value) in facts(bytes)? {
        let side = || number(value).filter(|n| (3..=99).contains(n) && n % 2 == 1).map(|n| n as i32);
        match fact {
            1 => m.game = text(value),
            2 => m.rules = u64::from_le_bytes(value.try_into().ok()?),
            3 => m.started = number(value)?,
            4 => {
                let n = number(value)? as u32;
                m.utc_offset = (n >> 1) as i32 ^ -((n & 1) as i32);
            }
            5 => m.config.level = *Level::ALL.get(number(value)? as usize)?,
            6 => m.config.width = side()?,
            7 => m.config.height = side()?,
            8 => m.config.veteran = number(value)? != 0,
            9 => m.config.smooth = number(value)? != 0,
            10 => m.seed = u64::from_le_bytes(value.try_into().ok()?),
            11 => m.is_random_level = number(value)? != 0,
            12 => m.role = *[Role::Local, Role::Host, Role::Guest].get(number(value)? as usize)?,
            13 => {
                let extra = facts(value)?;
                let part = |n: u8| extra.iter().find(|f| f.0 == n).map(|f| text(f.1)).unwrap_or_default();
                m.extras.push((part(1), part(2)));
            }
            14 => {
                let mut p = Player::default();
                for (fact, value) in facts(value)? {
                    match fact {
                        1 => p.slot = number(value)?.min(u8::MAX.into()) as u8,
                        2 => p.name = text(value),
                        3 => p.mind = Mind::Computer(text(value)),
                        4 => p.device = *[Device::Unknown, Device::Keyboard, Device::Gamepad, Device::None].get(number(value)? as usize).unwrap_or(&Device::Unknown),
                        5 => p.is_remote = number(value)? != 0,
                        _ => {}
                    }
                }
                m.players.push(p);
            }
            15 => m.config.experiments = Experiments::from_bits(number(value)? as u16),
            16 => {
                let mut left = value;
                while let Some((what, rest)) = left.split_first() {
                    left = rest;
                    let rate = take_number(&mut left)?.min(u16::MAX.into()) as u16;
                    m.config.rates.set(loot_of(*what)?, rate);
                }
            }
            17 => m.config.bots = Bots::from_bits(u32::try_from(number(value)?).ok()?),
            _ => {}
        }
    }
    m.config.players = m.players.len();
    // Otherwise there is no such round.
    let has_board = m.config.width >= 3 && m.config.height >= 3;
    let has_room = has_board && (2..=most_players(m.config.width, m.config.height).min(MAX_PLAYERS)).contains(&m.config.players);
    has_room.then_some(m)
}

pub fn write_steps(count: u32, mark: u64, coded: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    put_number(&mut out, count.into());
    out.extend_from_slice(&mark.to_le_bytes());
    out.extend_from_slice(coded);
    out
}

pub fn steps(mut bytes: &[u8]) -> Option<(u32, u64, &[u8])> {
    let count = u32::try_from(take_number(&mut bytes)?).ok()?;
    let (mark, coded) = bytes.split_first_chunk()?;
    // No part is anywhere near a day long.
    (count < 20_000_000).then_some((count, u64::from_le_bytes(*mark), coded))
}

pub fn write_summary(s: &Summary) -> Vec<u8> {
    let mut w = Writer::default();
    w.number(1, s.steps.into());
    w.number(2, s.end as u64);
    w.number(3, s.winner.map_or(0, |i| u64::from(i) + 1));
    w.bytes(4, &s.checksum.to_le_bytes());
    w.items(5, &s.appeared);
    w.number(7, s.is_won.map_or(0, |won| u64::from(won) + 1));
    for p in &s.players {
        let mut player = Writer::default();
        player.number(1, p.died_at.map_or(0, |t| u64::from(t) + 1));
        player.number(2, p.bombs.into());
        player.items(3, &p.picked);
        player.items(4, &p.used);
        w.bytes(6, &player.0);
    }
    w.0
}

pub fn summary(bytes: &[u8]) -> Option<Summary> {
    let mut s = Summary { end: End::Decided, ..Default::default() };
    for (fact, value) in facts(bytes)? {
        match fact {
            1 => s.steps = u32::try_from(number(value)?).ok()?,
            2 => s.end = *[End::Decided, End::Stopped, End::Crashed, End::Lost].get(number(value)? as usize)?,
            3 => s.winner = Some(u8::try_from(number(value)?.checked_sub(1)?).ok()?),
            4 => s.checksum = u64::from_le_bytes(value.try_into().ok()?),
            5 => s.appeared = items(value)?,
            6 => {
                let mut p = Result::default();
                for (fact, value) in facts(value)? {
                    match fact {
                        1 => p.died_at = Some(u32::try_from(number(value)?.checked_sub(1)?).ok()?),
                        2 => p.bombs = number(value)?.min(u16::MAX.into()) as u16,
                        3 => p.picked = items(value)?,
                        4 => p.used = items(value)?,
                        _ => {}
                    }
                }
                s.players.push(p);
            }
            7 => s.is_won = Some(number(value)? > 1),
            _ => {}
        }
    }
    Some(s)
}
