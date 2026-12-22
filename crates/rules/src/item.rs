use crate::{Level, Rng};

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
}

impl ItemKind {
    pub const ALL: [ItemKind; 26] = {
        use ItemKind::*;
        [
            None, Detonator, Flamethrower, Heatseeker, Hammer, ShortFuse, RandomFuse, Bomb, Power, Foot, HealthMedicine,
            DoubleHealthMedicine, Rollerskates, LineBomb, Disease, AngelOfDeath, Laser, Pizza, HolyChalice, Teleporter,
            AutoHammer, Popsicle, TwinPop, Earthquake, SwapPortal, Banana,
        ]
    };

    /// Uses the item comes with, or -1 if it does not run out.
    pub const fn starting_charges(self) -> i32 {
        match self {
            ItemKind::Flamethrower => 5,
            ItemKind::Laser => 7,
            ItemKind::Heatseeker => 4,
            ItemKind::DoubleHealthMedicine | ItemKind::Teleporter | ItemKind::Banana => 1,
            _ => -1,
        }
    }

    /// Lottery tickets: the more an item has, the more often it turns up.
    fn tickets(self, level: Level) -> u32 {
        match self {
            ItemKind::Bomb => 850,
            ItemKind::Power => 600,
            ItemKind::Rollerskates => 250,
            ItemKind::Foot => 225,
            ItemKind::Pizza => 150,
            ItemKind::Flamethrower | ItemKind::Heatseeker | ItemKind::Banana | ItemKind::Popsicle => 125,
            ItemKind::RandomFuse | ItemKind::ShortFuse | ItemKind::HealthMedicine | ItemKind::Disease => 100,
            ItemKind::Detonator
            | ItemKind::Hammer
            | ItemKind::DoubleHealthMedicine
            | ItemKind::Teleporter
            | ItemKind::HolyChalice
            | ItemKind::LineBomb
            | ItemKind::SwapPortal
            | ItemKind::TwinPop => 75,
            ItemKind::AutoHammer => 30,
            ItemKind::Laser => 15,
            ItemKind::Earthquake => 10,
            ItemKind::AngelOfDeath if level == Level::Desert => 60,
            ItemKind::AngelOfDeath => 10,
            // 90% as many blanks as prizes, so a little under half of all blocks are empty.
            ItemKind::None => Self::ALL[1..].iter().map(|k| k.tickets(level)).sum::<u32>() * 9 / 10,
        }
    }

    pub(crate) fn random(level: Level, rng: &mut Rng) -> ItemKind {
        let total = Self::ALL.iter().map(|k| k.tickets(level)).sum();
        let mut ticket = rng.below(total);
        for kind in Self::ALL {
            let share = kind.tickets(level);
            if ticket < share {
                return kind;
            }
            ticket -= share;
        }
        unreachable!("ticket is below the total")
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
}
