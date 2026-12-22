//! BoomBoom's rules: what happens on the board, and nothing else.
//!
//! The library knows nothing about graphics, sound, files or the clock. The same seed and the same
//! inputs always give the same game, on every machine, which is what replays, network play and
//! swapping the graphics mid-game all rely on. To keep it that way: whole numbers only in the game
//! state, no hash maps, no randomness except [`Rng`], and time moves only in steps of [`TICK_MS`].
//!
//! `y` points up: tile (0, 0) is the bottom left corner.
#![forbid(unsafe_code)]

mod item;
mod path;
mod player;
mod rng;
mod smooth;
mod world;

pub use item::{Item, ItemKind};
pub use player::{Player, PlayerInput};
pub use rng::Rng;
pub use smooth::{Offset, TILE};
pub use world::{FADE_MS, 
    Angel, AngelPhase, Bomb, Config, Event, Explosion, ExplosionKind, MAX_PLAYERS, Quake, Rocket, Shape, Sound, Square,
    Tally, Deeds, Tile, World, most_players, spawns,
};

/// Length of one step of the game. Every timing in the original divides evenly by this.
pub const TICK_MS: i64 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
    /// Steps between two tiles, without diagonals.
    pub fn distance(self, other: Pos) -> i32 {
        (self.x - other.x).abs() + (self.y - other.y).abs()
    }
}

impl std::ops::Add<Dir> for Pos {
    type Output = Pos;
    fn add(self, d: Dir) -> Pos {
        let (x, y) = d.delta();
        Pos::new(self.x + x, self.y + y)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    /// The order in which held directions are tried.
    pub const ALL: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

    pub const fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, 1),
            Dir::Down => (0, -1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }
    pub const fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }
    pub const fn is_vertical(self) -> bool {
        matches!(self, Dir::Up | Dir::Down)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Level {
    Forest,
    Desert,
    Wasteland,
    Temple,
    Retro,
    Snow,
    BoomBoom,
}

impl Level {
    pub const ALL: [Level; 7] =
        [Level::Forest, Level::Desert, Level::Wasteland, Level::Temple, Level::Retro, Level::Snow, Level::BoomBoom];

    pub const fn name(self) -> &'static str {
        match self {
            Level::Forest => "Forest",
            Level::Desert => "Ancient Desert",
            Level::Wasteland => "Wasteland",
            Level::Temple => "Temple",
            Level::Retro => "Retro",
            Level::Snow => "Snow",
            Level::BoomBoom => "BoomBoom",
        }
    }
}

/// Milliseconds per tile: 10% less for every speed-up.
pub fn step_delay(speed_ups: u32) -> i64 {
    exact_step_delay(speed_ups) as i64
}

/// Only multiplies, which gives identical results on every processor.
pub(crate) fn exact_step_delay(speed_ups: u32) -> f64 {
    (0..speed_ups).fold(200.0, |delay, _| delay * 0.9)
}
