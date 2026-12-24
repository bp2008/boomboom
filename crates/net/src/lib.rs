//! Several computers playing one round.
//!
//! One computer is the host, and its round is the real one. It never waits for anybody: it takes
//! what everybody pressed for each step of the game, plays it, and tells the others. Guests play the
//! same steps with the same rules, so they get the same round.
//!
//! What a guest shows runs a little ahead of the host, just enough that their presses arrive in time.
//! So their own player reacts at once. Meanwhile the others are assumed to keep doing what they were
//! doing, and when that turns out wrong the last steps are played again from where it went wrong.
//!
//! Every message holds everything that matters and that the other side has not confirmed, so it does
//! not matter which ones get lost. See docs/network-play.md.
//!
//! This library has neither sockets nor a clock: whoever uses it passes on messages and the time, in
//! seconds. That way the tests can have the worst connections without waiting for them.
#![forbid(unsafe_code)]

mod guest;
mod host;
mod name;
pub mod relay;
mod wire;

pub use guest::{Game, Guest};
pub use host::Host;
pub use name::{LONGEST_NAME, PlayerName, is_allowed};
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

/// Without a word for this many seconds the other side counts as gone.
pub const PATIENCE: f64 = 8.0;
/// Seconds between messages, at least, during a round and otherwise.
const PLAYING_EVERY: f64 = 0.0095;
const WAITING_EVERY: f64 = 0.1;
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
    /// The host does not want us.
    Removed,
    /// The rounds were not the same any more, which must never happen.
    Differs,
}

/// Presses that happen once, as opposed to what is being held.
fn without_presses(input: PlayerInput) -> PlayerInput {
    PlayerInput { tapped: None, bomb: false, use_item: false, ..input }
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
        for ((level, experiments), smooth) in rounds.into_iter().flat_map(|r| [(r, false), (r, true)]) {
            let mut world = World::new(Config { level, players: 4, width: 9, height: 7, veteran: false, smooth, experiments, rates: Default::default(), bots: Default::default() }, 5);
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
