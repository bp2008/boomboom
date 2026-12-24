use crate::Experiment;

/// In the order of the original's list, which decides how the item lottery is numbered.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum ItemKind {
    #[default]
    None,
    Detonator,
    Flamethrower,
    Heatseeker,
    Hammer,
    ShortFuse,
    RandomFuse,
    Bomb,
    Power,
    Foot,
    HealthMedicine,
    DoubleHealthMedicine,
    Rollerskates,
    LineBomb,
    Disease,
    AngelOfDeath,
    Laser,
    Pizza,
    HolyChalice,
    Teleporter,
    AutoHammer,
    Popsicle,
    TwinPop,
    Earthquake,
    SwapPortal,
    Banana,
    /// What the werewolf leaves behind. Does not come out of blocks, and nothing destroys it.
    WerewolfHead,
    // Those of the experiments. See experiment.rs.
    Stopwatch,
    /// Whoever finds it becomes the glutton of a feast, and all others imps.
    Glutton,
    /// Keeps off everything that comes from behind.
    TurtleShell,
    /// Puts a shell around bombs.
    BombShell,
    Mommet,
    Firefighters,
    Extinguisher,
    Ghost,
    /// Bombs that go through the floor.
    BunkerBuster,
    /// Brings somebody back who has died, where players are on the same side. See coop.rs.
    Resurrection,
    // Those that only one level has. See relics.rs.
    /// Shoots cannonballs.
    HandCannon,
    /// Lightning strikes everybody close by.
    StormHammer,
    Revolver,
    /// Comes back after every throw.
    Boomerang,
    /// Puts enemies into bubbles.
    BubbleBlaster,
    /// Hidden on one stage, where all of them have to be found. See toys.rs.
    PuzzlePiece,
    /// Shoots through everything in a row.
    RailGun,
    /// Has to be carried somewhere. See robots.rs.
    PowerCell,
    /// Sends out a wave.
    Trident,
    /// A hook on a rope, which pulls enemies over or its owner away.
    Grapnel,
    /// Turns enemies into rabbits. See carnival.rs.
    MagicWand,
}

impl ItemKind {
    pub const ALL: [ItemKind; 48] = {
        use ItemKind::*;
        [
            None, Detonator, Flamethrower, Heatseeker, Hammer, ShortFuse, RandomFuse, Bomb, Power, Foot, HealthMedicine,
            DoubleHealthMedicine, Rollerskates, LineBomb, Disease, AngelOfDeath, Laser, Pizza, HolyChalice, Teleporter,
            AutoHammer, Popsicle, TwinPop, Earthquake, SwapPortal, Banana, WerewolfHead,
            Stopwatch, Glutton, TurtleShell, BombShell, Mommet, Firefighters, Extinguisher, Ghost, BunkerBuster,
            Resurrection, HandCannon, StormHammer, Revolver, Boomerang, BubbleBlaster, PuzzlePiece,
            RailGun, PowerCell, Trident, Grapnel, MagicWand,
        ]
    };

    /// Uses the item comes with, or -1 if it does not run out.
    pub const fn starting_charges(self) -> i32 {
        match self {
            ItemKind::Flamethrower => 5,
            ItemKind::Laser => 7,
            ItemKind::Heatseeker => 4,
            ItemKind::DoubleHealthMedicine | ItemKind::Teleporter | ItemKind::Banana => 1,
            ItemKind::Stopwatch | ItemKind::Mommet | ItemKind::Firefighters | ItemKind::Ghost => 1,
            ItemKind::BunkerBuster => 3,
            ItemKind::Extinguisher => 4,
            _ => -1,
        }
    }

    /// Takes the place of whatever somebody has in their hands.
    pub const fn is_held(self) -> bool {
        use ItemKind::*;
        !matches!(
            self,
            None | HealthMedicine | Pizza | Bomb | Power | Foot | Rollerskates | Disease | AngelOfDeath | Resurrection | SwapPortal | Earthquake | WerewolfHead | Glutton | PuzzlePiece | PowerCell
        )
    }

    /// Whether it turns up on this level at all. Where everybody is on the same side, nothing does that is only good
    /// against other players, or bad for all of them.
    pub const fn is_for(self, level: crate::Level) -> bool {
        use ItemKind::*;
        let is_against_others = matches!(
            self,
            AngelOfDeath | HolyChalice | SwapPortal | Earthquake | WerewolfHead | Glutton | Mommet | Firefighters | Extinguisher | Ghost | BunkerBuster
        );
        // It is never drawn, but takes the place of what is.
        !matches!(self, Resurrection) && !self.is_precious() && !(level.is_coop() && is_against_others)
    }

    /// What has to be switched on for it to turn up.
    pub const fn experiment(self) -> Option<Experiment> {
        Some(match self {
            ItemKind::Stopwatch => Experiment::Stopwatch,
            ItemKind::Glutton => Experiment::Glutton,
            ItemKind::TurtleShell => Experiment::TurtleShell,
            ItemKind::BombShell => Experiment::BombShells,
            ItemKind::Mommet => Experiment::Mommet,
            ItemKind::Firefighters => Experiment::Firefighters,
            ItemKind::Extinguisher => Experiment::Extinguisher,
            ItemKind::Ghost => Experiment::Ghost,
            ItemKind::BunkerBuster => Experiment::Holes,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Item {
    pub kind: ItemKind,
    /// Uses left, or -1 if the item does not run out.
    pub charges: i32,
    /// When it appeared. Old pizza is risky.
    pub since: i64,
}

impl Item {
    pub fn new(kind: ItemKind, now: i64) -> Self {
        Item { kind, charges: kind.starting_charges(), since: now }
    }

    /// Whether it is still good for something. An empty can stays in the hand, but does nothing.
    pub fn is_useful(self) -> bool {
        self.kind != ItemKind::None && self.charges != 0
    }
}
