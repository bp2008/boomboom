//! BoomBoom's rules: what happens on the board, and nothing else.
//!
//! The library knows nothing about graphics, sound, files or the clock. The same seed and the same
//! inputs always give the same game, on every machine, which is what replays, network play and
//! swapping the graphics mid-game all rely on. To keep it that way: whole numbers only in the game
//! state, no hash maps, no randomness except [`Rng`], and time moves only in steps of [`TICK_MS`].
//!
//! `y` points up: tile (0, 0) is the bottom left corner.
#![forbid(unsafe_code)]

mod arena;
#[cfg(test)]
mod arena_tests;
mod beast;
mod brain;
mod captain;
mod carnival;
mod chase;
mod coop;
mod dragon;
#[cfg(test)]
mod bot_tests;
#[cfg(test)]
mod coop_tests;
#[cfg(test)]
mod level_tests;
mod experiment;
mod floor;
mod guess;
mod harbor;
mod item;
mod jack;
mod maps;
#[cfg(test)]
mod guess_tests;
#[cfg(test)]
mod news_tests;
mod npc;
mod overseer;
mod feast;
mod path;
mod player;
mod rates;
mod relics;
mod rng;
mod robots;
mod shots;
mod smooth;
mod stopwatch;
mod temple;
mod things;
mod threats;
mod toys;
mod tricks;
mod ward;
mod wolf;
mod world;

pub use arena::Hazards;
pub use beast::{Beast, Mood};
pub use brain::{Bots, Brain, Skill};
pub use captain::{Captain, SWINGS_MS};
pub use carnival::{
    COVERS_MS, CREAM_MS, Duck, DuckKind, FALLEN_MS, Gallery, HOPS_MS, Hat, Lane, Party, SEATS_MS, SPELL_LASTS_MS, SQUEAKS_MS, Seat, Show, Sitter, Spell, Trick,
};
pub use chase::Chase;
pub use coop::{Area, Coop, ENTER_MS, LEAVE_MS, LOADS_MS, Outcome};
pub use dragon::{CLAW_RESTS_MS, Dragon};
pub use experiment::{Experiment, Experiments};
pub use floor::{FALL_MS, Floor};
pub(crate) use guess::Guess;
pub use harbor::{
    BURNS_MS, CHARGED_MS, ENGINE, FAR, Flight, GUST_MS, Gust, HIGH, HOOK_BACK_MS, HOOK_OUT_MS, HOOK_REACH, Hook, MENDS_MS, RISES_MS, ROD_REACH, Roc, SITS_MS,
    SWOOPS_FOR_MS, Soars,
};
pub use item::{Item, ItemKind};
pub use jack::{Act, DUCKS_MS, Jack};
pub use npc::{BROOD_MS, CROUCHES_MS, FALLS_MS, HUG_MS, LEAPS_FOR_MS, LIES_AS_BONES_MS, Npc, NpcKind, WINDS_MS};
pub use overseer::{GLOWS_MS, Overseer, TURN, Task, ray};
pub use robots::{BELT_MS, GATE_MS, GATE_WARNS_MS, Lift, Line, SLUG_LASTS_MS, Slug};
pub use feast::{Feast, Morsel};
pub use maps::{Goal, Threat};
pub use player::{Player, PlayerInput, Undead};
pub use rates::{Loot, MOST_TICKETS, Rates};
pub use relics::{CHAMBERS, SLAM_MS, STORM_LASTS_MS, Storm};
pub use rng::Rng;
pub use shots::{Shot, ShotKind};
pub use smooth::{Offset, TILE};
pub use stopwatch::Stopwatch;
pub use temple::{Angler, CURRENT_MS, FULL_AIR, Hunt, JELLY_GLOWS_MS, LOW_AIR, Light, SHINES_MS, SWIMS_MS, Turtle, WAKES_MS, WAVE_MS, WAVE_REACH, Waits, Wave, mirrored};
pub use toys::{CARS, Loco, Puzzle, Typing};
pub use things::{Thing, ThingKind};
pub use threats::{STRIKE_LASTS_MS, Strike, StrikeKind, Terrain};
pub use tricks::Spray;
pub use ward::Ward;
pub use wolf::{Attack, Claws, DASH_TILES, Dash, EYES, Werewolf, WolfPhase};
pub use world::{
    Angel, AngelPhase, Bomb, Config, Event, Explosion, ExplosionKind, FADE_MS, MAX_PLAYERS, MAX_STRENGTH, Quake, Rocket, Shape, Sound, Square,
    Standing, Tally, Deeds, Tile, World, most_players, spawns,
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

impl Pos {
    /// So many tiles that way.
    pub(crate) const fn step(self, dir: Dir, count: i32) -> Pos {
        let (x, y) = dir.delta();
        Pos::new(self.x + x * count, self.y + y * count)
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
    /// A quarter turn to the right.
    pub(crate) const fn clockwise(self) -> Dir {
        match self {
            Dir::Up => Dir::Right,
            Dir::Right => Dir::Down,
            Dir::Down => Dir::Left,
            Dir::Left => Dir::Up,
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
    Woods,
    Graveyard,
    Planet,
    /// Everybody together against the aliens. See coop.rs.
    PlanetCoop,
    /// From the beach to the captain's ship.
    PirateCoop,
    /// Through the castle and what is below it.
    DragonCoop,
    /// From the last car to the engine.
    TrainCoop,
    /// Where there are still dinosaurs.
    ValleyCoop,
    /// In the room of a child, where everybody is tiny.
    ToyCoop,
    /// Among machines that build machines.
    FactoryCoop,
    /// Down in the sea.
    TempleCoop,
    /// High above the clouds.
    SkyCoop,
    CarnivalCoop,
    /// These are the same places, but there everybody is against everybody, on a board of any size. See arena.rs.
    Cove,
    Keep,
    Express,
    Valley,
    Toys,
    Works,
    Sunken,
    Harbor,
    Carnival,
}

impl Level {
    pub const ALL: [Level; 29] = {
        use Level::*;
        [Forest, Desert, Wasteland, Temple, Retro, Snow, BoomBoom, Woods, Graveyard, Planet, PlanetCoop, PirateCoop, DragonCoop, TrainCoop, ValleyCoop, ToyCoop, FactoryCoop, TempleCoop, SkyCoop, CarnivalCoop, Cove, Keep, Express, Valley, Toys, Works, Sunken, Harbor, Carnival]
    };

    /// The players are not each other's enemies here, but have others. Such levels have a size and shape of their own.
    pub const fn is_coop(self) -> bool {
        self.stages() > 0
    }
    /// Under water, where nobody can breathe for long. See temple.rs.
    pub const fn is_deep_down(self) -> bool {
        matches!(self, Level::TempleCoop | Level::Sunken)
    }
    /// Where the wind is so strong that it takes people along. See harbor.rs.
    pub const fn is_high_up(self) -> bool {
        matches!(self, Level::SkyCoop | Level::Harbor)
    }
    /// How large the board is at first, if that is not for the players to choose.
    pub const fn size(self) -> Option<(i32, i32)> {
        if self.is_coop() { Some(self.maps()[0].size) } else { None }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Level::Forest => "Forest",
            Level::Desert => "Ancient Desert",
            Level::Wasteland => "Wasteland",
            Level::Temple => "Temple",
            Level::Retro => "Retro",
            Level::Snow => "Snow",
            Level::BoomBoom => "BoomBoom",
            Level::Woods => "Spooky Woods",
            Level::Graveyard => "Graveyard",
            Level::Planet => "Alien Planet",
            Level::PlanetCoop => "Alien Planet Coop",
            Level::PirateCoop => "Skull Cove Coop",
            Level::DragonCoop => "Dragon's Keep Coop",
            Level::TrainCoop => "Midnight Express Coop",
            Level::ValleyCoop => "Lost Valley Coop",
            Level::ToyCoop => "Toy Room Coop",
            Level::FactoryCoop => "Robot Works Coop",
            Level::TempleCoop => "Sunken Temple Coop",
            Level::SkyCoop => "Sky Harbor Coop",
            Level::CarnivalCoop => "Crooked Carnival Coop",
            Level::Cove => "Skull Cove",
            Level::Keep => "Dragon's Keep",
            Level::Express => "Midnight Express",
            Level::Valley => "Lost Valley",
            Level::Toys => "Toy Room",
            Level::Works => "Robot Works",
            Level::Sunken => "Sunken Temple",
            Level::Harbor => "Sky Harbor",
            Level::Carnival => "Crooked Carnival",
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
