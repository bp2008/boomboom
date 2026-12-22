//! Recordings of rounds.
//!
//! The same settings, seed and inputs always give the same round, so that is all a recording holds,
//! together with what one may want to search for. Usually that is a few kilobytes. To see the round
//! again, it is played again: see [`Playback`].
//!
//! docs/replays.md describes the format. In short, a file is a list of parts that each have a
//! checksum. First come the facts known from the start ([`Meta`]), then what everybody pressed, in
//! pieces of about ten seconds, and last how it ended ([`Summary`]). So a program can look through
//! many recordings by reading only the start and the end of each, and after a crash everything but
//! the last seconds is still there.
#![forbid(unsafe_code)]

mod coder;
mod fields;
mod record;
mod stream;

pub use record::{EXTENSION, Finishing, Recorder, recover};
pub use stream::Inputs;

use boomboom_rules::{Config, ItemKind, World};
use coder::Decoder;
use fields::read_parts;
use std::{
    fmt,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};
use stream::{Change, Stream, expected};

/// What moves a player.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Mind {
    #[default]
    Human,
    /// And which one.
    Computer(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Device {
    #[default]
    Unknown,
    Keyboard,
    Gamepad,
    /// Computers need none.
    None,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Player {
    /// Which of the eight characters. Counted from 0.
    pub slot: u8,
    /// Empty if nobody gave one.
    pub name: String,
    pub mind: Mind,
    pub device: Device,
    /// At another computer than the one that made the recording.
    pub is_remote: bool,
}

/// The part of the computer that made the recording.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Role {
    #[default]
    Local,
    Host,
    Guest,
}

/// What is known when a round starts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Meta {
    /// The version of the game, for people.
    pub game: String,
    /// The version of the rules. With any other a round may go differently.
    pub rules: u64,
    /// Seconds since 1970, UTC.
    pub started: u64,
    /// How far the clock on the wall was ahead of that, in minutes.
    pub utc_offset: i32,
    pub config: Config,
    /// The same at every computer that took part in the round, so it also tells which recordings belong together.
    pub seed: u64,
    /// Nobody chose this level.
    pub is_random_level: bool,
    pub role: Role,
    /// Anything that changes the game and is not in [`Config`], as name and value.
    pub extras: Vec<(String, String)>,
    pub players: Vec<Player>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum End {
    /// By the rules.
    Decided,
    /// Somebody ended it before that.
    #[default]
    Stopped,
    /// The recording stops because the game did.
    Crashed,
    /// The connection was lost.
    Lost,
}

/// How many of each item, without those there were none of.
pub type Items = Vec<(ItemKind, u16)>;

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Result {
    /// In steps from the start. `None` for those who live.
    pub died_at: Option<u32>,
    pub bombs: u16,
    pub picked: Items,
    pub used: Items,
}

/// What is known when a round is over.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Summary {
    pub steps: u32,
    pub end: End,
    /// Counted from 0, not a slot. Without a winner a decided round is a tie.
    pub winner: Option<u8>,
    /// Of the round after the last step.
    pub checksum: u64,
    /// What came out of blocks.
    pub appeared: Items,
    pub players: Vec<Result>,
}

impl Summary {
    pub fn of(world: &World, end: End) -> Self {
        let items = |counts: &[u16]| ItemKind::ALL.into_iter().zip(counts.iter().copied()).filter(|(k, n)| *k != ItemKind::None && *n > 0).collect();
        Summary {
            steps: steps_of(world),
            end,
            winner: if end == End::Decided { world.winner().map(|w| w as u8) } else { None },
            checksum: world.checksum(),
            appeared: items(&world.tally.appeared),
            players: world
                .tally
                .players
                .iter()
                .map(|p| Result {
                    died_at: p.died_at.map(|t| (t / boomboom_rules::TICK_MS) as u32),
                    bombs: p.bombs,
                    picked: items(&p.picked),
                    used: items(&p.used),
                })
                .collect(),
        }
    }
    pub fn is_tie(&self) -> bool {
        self.end == End::Decided && self.winner.is_none()
    }
}

/// How many steps have been played.
pub fn steps_of(world: &World) -> u32 {
    (world.now / boomboom_rules::TICK_MS) as u32
}

#[derive(Debug)]
pub enum Trouble {
    Io(io::Error),
    NotAReplay,
    /// From a later version of the game.
    TooNew,
    Damaged,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Trouble::Io(e) => write!(f, "{e}"),
            Trouble::NotAReplay => write!(f, "this is not a recording of BoomBoom"),
            Trouble::TooNew => write!(f, "this is from a later version of BoomBoom"),
            Trouble::Damaged => write!(f, "the file is damaged"),
        }
    }
}
impl std::error::Error for Trouble {}
impl From<io::Error> for Trouble {
    fn from(e: io::Error) -> Self {
        Trouble::Io(e)
    }
}

/// What to show in a list. Without a summary, the recording was never finished.
#[derive(Clone, PartialEq, Debug)]
pub struct Info {
    pub meta: Meta,
    pub summary: Option<Summary>,
}

impl Info {
    /// Reads only the start and the end of a file.
    pub fn read(path: &Path) -> std::result::Result<Self, Trouble> {
        const PIECE: u64 = 4096;
        let mut file = File::open(path)?;
        let mut start = vec![];
        (&mut file).take(PIECE).read_to_end(&mut start)?;
        let length = file.metadata()?.len();
        let mut end = vec![];
        if length > PIECE {
            file.seek(SeekFrom::Start(length - PIECE))?;
            file.read_to_end(&mut end)?;
        }
        match Self::from_ends(&start, &end) {
            // Longer than expected, with many names for example.
            Err(Trouble::Damaged) => Ok(Replay::parse(&std::fs::read(path)?)?.info),
            other => other,
        }
    }

    fn from_ends(start: &[u8], end: &[u8]) -> std::result::Result<Self, Trouble> {
        let meta = read_parts(start)?.next().and_then(|p| (p.kind == fields::META).then(|| fields::meta(p.bytes)).flatten()).ok_or(Trouble::Damaged)?;
        let end = if end.is_empty() { start } else { end };
        let summary = fields::last_part(end).and_then(|p| (p.kind == fields::SUMMARY).then(|| fields::summary(p.bytes)).flatten());
        Ok(Info { meta, summary })
    }
}

/// A whole recording.
#[derive(Clone, PartialEq, Debug)]
pub struct Replay {
    pub info: Info,
    /// How many steps there are inputs for.
    pub steps: u32,
    /// With the step each belongs to, counted from 0.
    changes: Vec<(u32, Change)>,
    /// Checksums of the round after so many steps.
    marks: Vec<(u32, u64)>,
    /// How much of the file could be read.
    good: usize,
}

impl Replay {
    pub fn read(path: &Path) -> std::result::Result<Self, Trouble> {
        Self::parse(&std::fs::read(path)?)
    }

    /// Takes what it can get: a file that stops early gives the round up to there.
    pub fn parse(bytes: &[u8]) -> std::result::Result<Self, Trouble> {
        let mut parts = read_parts(bytes)?;
        let first = parts.next().filter(|p| p.kind == fields::META).ok_or(Trouble::Damaged)?;
        let meta = fields::meta(first.bytes).ok_or(Trouble::Damaged)?;
        let mut stream = Stream::new(meta.config.players);
        let mut replay = Replay { info: Info { meta, summary: None }, steps: 0, changes: vec![], marks: vec![], good: first.end };
        for part in parts {
            match part.kind {
                fields::STEPS => {
                    let Some((count, mark, coded)) = fields::steps(part.bytes) else { break };
                    let first = replay.steps;
                    let Some(steps) = first.checked_add(count) else { break };
                    stream.code(&mut Decoder::new(coded), count, &[], |at, change| replay.changes.push((first + at, change)));
                    replay.steps = steps;
                    replay.marks.push((steps, mark));
                }
                fields::SUMMARY => replay.info.summary = fields::summary(part.bytes),
                // From a later version that adds something.
                _ => {}
            }
            replay.good = part.end;
        }
        Ok(replay)
    }

    pub fn play(&self) -> Playback<'_> {
        Playback { replay: self, world: World::new(self.info.meta.config, self.info.meta.seed), inputs: Inputs::default(), next: 0 }
    }

    /// Plays all of it, and compares with what the round was like when it was recorded. Gives the first
    /// step at which it was found to differ.
    pub fn check(&self) -> std::result::Result<World, u32> {
        let mut playback = self.play();
        let mut marks = self.marks.iter();
        let mut mark = marks.next();
        while playback.step() {
            let steps = steps_of(&playback.world);
            if let Some((at, sum)) = mark.filter(|m| m.0 == steps) {
                if *sum != fields::NO_MARK && playback.world.checksum() != *sum {
                    return Err(*at);
                }
                mark = marks.next();
            }
        }
        match &self.info.summary {
            Some(s) if s.players.len() == playback.world.players.len() && *s != Summary::of(&playback.world, s.end) => Err(self.steps),
            _ => Ok(playback.world),
        }
    }
}

/// Plays a recorded round again.
pub struct Playback<'a> {
    replay: &'a Replay,
    pub world: World,
    /// What the last step was played with. For computers that want to learn from people.
    pub inputs: Inputs,
    next: usize,
}

impl Playback<'_> {
    /// One more step. False at the end.
    pub fn step(&mut self) -> bool {
        let now = steps_of(&self.world);
        if now >= self.replay.steps {
            return false;
        }
        self.inputs = expected(&self.inputs);
        while let Some((_, change)) = self.replay.changes.get(self.next).filter(|c| c.0 == now) {
            match change {
                Change::Inputs(inputs) => self.inputs = *inputs,
                Change::Smooth(smooth) => self.world.set_smooth(*smooth),
            }
            self.next += 1;
        }
        self.world.step(&self.inputs);
        true
    }
}
