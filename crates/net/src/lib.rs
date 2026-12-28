//! Several computers playing one round.
//!
//! One computer is the host, and its round is the real one. It never waits for anybody: it takes
//! what everybody pressed for each step of the game, plays it, and tells the others. Guests play the
//! same steps with the same rules, so they get the same round.
//!
//! Everybody shows the same step at the same moment, the host as well, and their own player reacts at once.
//! What the others press arrives a little later than that. Until then they are assumed to keep walking the
//! way they do, and when that turns out wrong the last steps are played again from where it went wrong. A
//! step counts as decided once it is known what everybody pressed, or when somebody is much too late.
//!
//! Every message holds everything that matters and that the other side has not confirmed, so it does
//! not matter which ones get lost. See docs/network-play.md.
//!
//! This library has neither sockets nor a clock: whoever uses it passes on messages and the time, in
//! seconds. That way the tests can have the worst connections without waiting for them. The time of a
//! message is when it arrived, which may be a while before somebody looked at it.
#![forbid(unsafe_code)]

mod game;
mod guest;
mod host;
mod name;
mod password;
pub mod relay;
mod shortcut;
mod wire;

pub use game::Game;
pub use guest::Guest;
pub use host::Host;
pub use shortcut::Shortcut;
pub use name::{LONGEST_NAME, PlayerName, is_allowed};
pub use password::{LONGEST_PASSWORD, is_password, random_password};
pub use wire::{Device, Found, NOBODY, Names, Pick, Seat, THE_HOST, ask, found};

use boomboom_rules::{Config, Experiments, Level, MAX_PLAYERS, PlayerInput, Rng, World};
use std::{
    hash::{BuildHasher, Hasher},
    sync::OnceLock,
};

/// Hosts listen here. If something else does already, on one of the next few.
pub const PORT: u16 = 26260;
pub const PORTS: u16 = 4;

/// What everybody does during one step, by player.
pub type Inputs = [PlayerInput; MAX_PLAYERS];

/// Without a word for this many seconds the connection counts as interrupted. Everybody sees that, and it may come back.
pub const SILENCE: f64 = 1.5;
/// So long a place is kept for somebody whose connection is gone, in seconds: during a round, and otherwise. While the
/// host has paused the game, that time does not pass.
pub const KEPT: [f64; 2] = [30.0, 12.0];
/// Seconds between messages, at least, during a round and otherwise.
const PLAYING_EVERY: f64 = 0.0095;
/// The same between computers that are close to each other, where a few milliseconds make a difference.
const NEARBY_EVERY: f64 = 0.0035;
const NEARBY: Ping = 80;
/// A press goes out with the very picture that shows it, and does not wait for any of these. This is only as often as relays
/// let messages through.
const PRESSES_EVERY: f64 = 0.0056;
const WAITING_EVERY: f64 = 0.1;
/// Steps per second.
const STEPS: f64 = 1000.0 / boomboom_rules::TICK_MS as f64;
/// The computers compare their rounds every this many steps.
const COMPARE_EVERY: u32 = 200;

/// Why a guest is not in the game any more.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    /// The other computer has another version of the game.
    Version,
    Full,
    NoAnswer,
    Lost,
    HostLeft,
    /// We were away for so long that our place is gone.
    TooLate,
    /// The host does not want us.
    Removed,
    /// It takes a password, and we have none or a wrong one.
    NeedsPassword,
    WrongPassword,
    /// The rounds were not the same any more, which must never happen.
    Differs,
}

/// How long messages take there and back, in tenths of a millisecond. Zero for not known yet.
pub type Ping = u16;

fn to_ping(seconds: f64) -> Ping {
    (seconds * 10_000.0).round().clamp(1.0, u16::MAX as f64) as Ping
}

/// Clocks travel in microseconds, which go round once per hour.
fn to_micros(seconds: f64) -> u32 {
    (seconds * 1e6) as u64 as u32
}

/// Presses that happen once, as opposed to what is being held.
fn without_presses(input: PlayerInput) -> PlayerInput {
    PlayerInput { tapped: None, bomb: false, use_item: false, ..input }
}

/// `is_urgent` if somebody has just pressed something.
fn playing_every(ping: Ping, is_urgent: bool) -> f64 {
    match (1..NEARBY).contains(&ping) {
        true => NEARBY_EVERY,
        false if is_urgent => PRESSES_EVERY,
        false => PLAYING_EVERY,
    }
}

fn add_presses(to: &mut PlayerInput, from: &PlayerInput) {
    to.tapped = from.tapped.or(to.tapped);
    to.bomb |= from.bomb;
    to.use_item |= from.use_item;
}

/// Whether the message with this number says what everybody is called. During a round that does not
/// change, so it is enough if it arrives soon.
fn has_names(number: u32, is_playing: bool) -> bool {
    !is_playing || number % 16 == 0
}

/// Only computers with the same rules can play together. Rather than trusting a number that somebody
/// has to remember to change, this plays a little and looks at the result.
pub fn version() -> u64 {
    static VERSION: OnceLock<u64> = OnceLock::new();
    *VERSION.get_or_init(|| {
        let mut sum = wire::PROTOCOL;
        let (none, all) = (Experiments::NONE, Experiments::ALL);
        let rounds = [(Level::Temple, none), (Level::Woods, none), (Level::Graveyard, none), (Level::Planet, none), (Level::PlanetCoop, none), (Level::PirateCoop, none), (Level::DragonCoop, none), (Level::TrainCoop, none), (Level::ValleyCoop, none), (Level::ToyCoop, none), (Level::FactoryCoop, none), (Level::TempleCoop, none), (Level::SkyCoop, none), (Level::CarnivalCoop, none), (Level::Temple, all), (Level::Graveyard, all)];
        // Smaller ones would have little of what is special about these.
        let arenas = Level::ALL.into_iter().filter(|l| l.is_arena()).map(|l| (l, none));
        for ((level, experiments), smooth) in rounds.into_iter().chain(arenas).flat_map(|r| [(r, false), (r, true)]) {
            let (width, height) = if level.is_arena() { (15, 13) } else { (9, 7) };
            let mut world = World::new(Config { level, players: 4, width, height, veteran: false, smooth, experiments, rates: Default::default(), bots: Default::default() }, 5);
            world.close_eyes();
            for i in 0..63 {
                let kinds = boomboom_rules::ItemKind::ALL;
                world.place_item(boomboom_rules::Pos::new(i / 7, i % 7), kinds[i as usize % kinds.len()]);
            }
            let mut rng = Rng::new(6);
            let mut inputs = [PlayerInput::default(); 4];
            for step in 0..4000 {
                for input in &mut inputs {
                    *input = without_presses(*input);
                    if rng.below(40) == 0 {
                        input.held = std::array::from_fn(|_| rng.below(3) == 0);
                        input.bomb = rng.below(4) == 0;
                        input.use_item = rng.below(3) == 0;
                    }
                }
                world.step(&inputs);
                if step % 50 == 0 {
                    sum = sum.rotate_left(7) ^ world.checksum();
                }
            }
        }
        sum
    })
}

/// A number nobody can guess, from the random start of Rust's own hash maps.
pub fn secret() -> u64 {
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}
