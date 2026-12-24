//! Ideas that are still being tried out. Every one can be switched on by itself, and without any of them
//! the game is exactly what it was before.

/// New ones go at the end, as files and other computers know them by their number.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Experiment {
    Holes,
    Stopwatch,
    Glutton,
    Facehugger,
    TurtleShell,
    BombShells,
    Mommet,
    Firefighters,
    Extinguisher,
    Ghost,
}

impl Experiment {
    pub const ALL: [Experiment; 10] = {
        use Experiment::*;
        [Holes, Stopwatch, Glutton, Facehugger, TurtleShell, BombShells, Mommet, Firefighters, Extinguisher, Ghost]
    };

    pub const fn name(self) -> &'static str {
        match self {
            Experiment::Holes => "Holes",
            Experiment::Stopwatch => "Stopwatch",
            Experiment::Glutton => "Glutton",
            Experiment::Facehugger => "Alien Facehugger",
            Experiment::TurtleShell => "Turtle Shell",
            Experiment::BombShells => "Armored Bombs",
            Experiment::Mommet => "Mommet",
            Experiment::Firefighters => "Firefighters",
            Experiment::Extinguisher => "Fire Extinguisher",
            Experiment::Ghost => "Ghost",
        }
    }
    /// For files.
    pub const fn key(self) -> &'static str {
        match self {
            Experiment::Holes => "holes",
            Experiment::Stopwatch => "stopwatch",
            Experiment::Glutton => "glutton",
            Experiment::Facehugger => "facehugger",
            Experiment::TurtleShell => "turtleshell",
            Experiment::BombShells => "bombshells",
            Experiment::Mommet => "mommet",
            Experiment::Firefighters => "firefighters",
            Experiment::Extinguisher => "extinguisher",
            Experiment::Ghost => "ghost",
        }
    }
}

/// Those that are switched on. None of them, unless somebody says so.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Experiments(u16);

impl Experiments {
    pub const NONE: Experiments = Experiments(0);
    pub const ALL: Experiments = Experiments((1 << Experiment::ALL.len()) - 1);

    pub const fn has(self, one: Experiment) -> bool {
        self.0 & (1 << one as u16) != 0
    }
    pub const fn with(self, one: Experiment) -> Self {
        Experiments(self.0 | 1 << one as u16)
    }
    pub fn toggle(&mut self, one: Experiment) {
        self.0 ^= 1 << one as u16;
    }
    pub fn count(self) -> usize {
        self.0.count_ones() as usize
    }
    pub const fn bits(self) -> u16 {
        self.0
    }
    /// Those that this version does not know are left out.
    pub const fn from_bits(bits: u16) -> Self {
        Experiments(bits & Self::ALL.0)
    }
}
