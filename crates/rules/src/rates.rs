//! How often everything comes out of blocks. It is a lottery: the more tickets something has, the more often it
//! turns up. Players may change the numbers, and the usual ones are those of the original.

use crate::{Experiment, Experiments, ItemKind, Level, Rng};

/// Everything that can be in a block.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Loot {
    /// With [`ItemKind::None`] for nothing at all.
    Item(ItemKind),
    /// The egg of an alien. It is in place of whatever else would have been there.
    Egg,
}

const ITEMS: usize = ItemKind::ALL.len();
const COUNT: usize = ITEMS + 1;
/// No rate can be higher.
pub const MOST_TICKETS: u16 = 5_000;
/// The angel likes the desert.
const DESERT_ANGELS: u32 = 6;
/// And this is where the eggs come from.
const PLANET_EGGS: u32 = 6;

impl Loot {
    /// In the order of the numbers in files and messages.
    pub const ALL: [Loot; COUNT] = {
        let mut all = [Loot::Egg; COUNT];
        let mut i = 0;
        while i < ITEMS {
            all[i] = Loot::Item(ItemKind::ALL[i]);
            i += 1;
        }
        all
    };

    pub fn index(self) -> usize {
        match self {
            Loot::Item(kind) => kind as usize,
            Loot::Egg => ITEMS,
        }
    }

    /// Whether blocks can have it at all. The others are only ever given to somebody, or put somewhere.
    pub const fn has_rate(self) -> bool {
        !matches!(self, Loot::Item(kind) if matches!(kind, ItemKind::Resurrection) || kind.is_precious())
    }

    /// How files call it.
    pub fn key(self) -> String {
        match self {
            Loot::Item(kind) => format!("{kind:?}"),
            Loot::Egg => "Egg".into(),
        }
    }

    /// What has to be switched on for it to turn up.
    pub const fn experiment(self) -> Option<Experiment> {
        match self {
            Loot::Item(kind) => kind.experiment(),
            Loot::Egg => Some(Experiment::Facehugger),
        }
    }

    /// Tickets, unless somebody has changed them. For nothing at all it is how many blanks there are for every
    /// hundred prizes, so a little under half of all blocks are empty.
    pub const fn usual_rate(self) -> u16 {
        match self {
            Loot::Egg => 20,
            Loot::Item(kind) => match kind {
                ItemKind::None => 90,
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
                ItemKind::Earthquake | ItemKind::AngelOfDeath => 10,
                ItemKind::WerewolfHead | ItemKind::Resurrection => 0,
                ItemKind::HandCannon | ItemKind::StormHammer | ItemKind::Revolver | ItemKind::Boomerang | ItemKind::BubbleBlaster | ItemKind::RailGun | ItemKind::Trident | ItemKind::Grapnel | ItemKind::MagicWand => 0,
                ItemKind::PuzzlePiece | ItemKind::PowerCell => 0,
                ItemKind::TurtleShell | ItemKind::Extinguisher => 110,
                ItemKind::BunkerBuster => 100,
                ItemKind::BombShell | ItemKind::Mommet | ItemKind::Ghost => 80,
                ItemKind::Stopwatch | ItemKind::Firefighters => 60,
                ItemKind::Glutton => 15,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rates([u16; COUNT]);

impl Default for Rates {
    fn default() -> Self {
        Rates(Loot::ALL.map(Loot::usual_rate))
    }
}

impl Rates {
    pub fn of(&self, what: Loot) -> u16 {
        self.0[what.index()]
    }
    pub fn set(&mut self, what: Loot, rate: u16) {
        self.0[what.index()] = rate.min(MOST_TICKETS);
    }
    pub fn is_usual(&self, what: Loot) -> bool {
        self.of(what) == what.usual_rate()
    }
    /// All that are not as usual.
    pub fn changes(&self) -> impl Iterator<Item = (Loot, u16)> {
        Loot::ALL.into_iter().filter(|d| !self.is_usual(*d)).map(|d| (d, self.of(d)))
    }

    /// Lottery tickets of an item in this level, with these experiments.
    fn tickets(&self, kind: ItemKind, level: Level, on: Experiments) -> u32 {
        if kind == ItemKind::None {
            return self.prizes(level, on) * self.of(Loot::Item(kind)) as u32 / 100;
        }
        if !kind.is_for(level) || kind.experiment().is_some_and(|e| !on.has(e)) {
            return 0;
        }
        let rate = self.of(Loot::Item(kind)) as u32;
        if kind == ItemKind::AngelOfDeath && level == Level::Desert { rate * DESERT_ANGELS } else { rate }
    }
    fn prizes(&self, level: Level, on: Experiments) -> u32 {
        ItemKind::ALL[1..].iter().map(|k| self.tickets(*k, level, on)).sum()
    }
    /// The same for eggs. They are always there on their own planet.
    fn eggs(&self, level: Level, on: Experiments) -> u32 {
        let rate = self.of(Loot::Egg) as u32;
        match level {
            Level::Planet | Level::PlanetCoop => rate * PLANET_EGGS,
            _ if level.is_coop() => 0,
            _ if on.has(Experiment::Facehugger) => rate,
            _ => 0,
        }
    }
    fn total(&self, level: Level, on: Experiments) -> u32 {
        self.prizes(level, on) + self.tickets(ItemKind::None, level, on)
    }

    /// How many of all blocks have this in them, from 0 to 1.
    pub fn share(&self, what: Loot, level: Level, on: Experiments) -> f32 {
        let total = self.total(level, on) as f32;
        let eggs = self.eggs(level, on) as f32;
        match what {
            Loot::Egg => eggs / (total + eggs).max(1.0),
            // With no prizes at all, every block is empty.
            Loot::Item(ItemKind::None) if total == 0.0 => if eggs > 0.0 { 0.0 } else { 1.0 },
            Loot::Item(kind) => self.tickets(kind, level, on) as f32 / (total + eggs).max(1.0),
        }
    }

    pub(crate) fn draw(&self, level: Level, on: Experiments, rng: &mut Rng) -> ItemKind {
        let total = self.total(level, on);
        if total == 0 {
            return ItemKind::None;
        }
        let mut ticket = rng.below(total);
        for kind in ItemKind::ALL {
            let share = self.tickets(kind, level, on);
            if ticket < share {
                return kind;
            }
            ticket -= share;
        }
        unreachable!("ticket is below the total")
    }

    /// Whether there is nothing else to draw.
    pub(crate) fn is_only_angels(&self, level: Level, on: Experiments) -> bool {
        self.total(level, on) == self.tickets(ItemKind::AngelOfDeath, level, on)
    }

    /// Whether there is an egg in place of what else is in a block.
    pub(crate) fn has_egg(&self, level: Level, on: Experiments, rng: &mut Rng) -> bool {
        let eggs = self.eggs(level, on);
        eggs > 0 && rng.below(self.total(level, on) + eggs) < eggs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_places_agree() {
        for (i, what) in Loot::ALL.into_iter().enumerate() {
            assert_eq!(what.index(), i);
        }
        let mut rates = Rates::default();
        assert_eq!(rates.changes().count(), 0);
        rates.set(Loot::Egg, 60_000);
        rates.set(Loot::Item(ItemKind::Laser), 0);
        assert_eq!(rates.changes().collect::<Vec<_>>(), [(Loot::Item(ItemKind::Laser), 0), (Loot::Egg, MOST_TICKETS)]);
    }

    #[test]
    fn shares_are_what_is_drawn() {
        let mut rates = Rates::default();
        rates.set(Loot::Item(ItemKind::Laser), 3_000);
        rates.set(Loot::Item(ItemKind::Bomb), 0);
        rates.set(Loot::Item(ItemKind::None), 40);
        for (level, on) in [(Level::Temple, Experiments::NONE), (Level::Desert, Experiments::ALL), (Level::Planet, Experiments::NONE)] {
            let shares: Vec<f32> = Loot::ALL.iter().map(|d| rates.share(*d, level, on)).collect();
            assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-3, "{shares:?}");
            let mut rng = Rng::new(3);
            let mut seen = [0; COUNT];
            for _ in 0..200_000 {
                let item = rates.draw(level, on, &mut rng);
                let what = if rates.has_egg(level, on, &mut rng) { Loot::Egg } else { Loot::Item(item) };
                seen[what.index()] += 1;
            }
            for (what, (share, seen)) in Loot::ALL.iter().zip(shares.iter().zip(seen)) {
                assert!((share - seen as f32 / 200_000.0).abs() < 0.005, "{what:?} {share} {seen}");
            }
        }
    }

    #[test]
    fn eggs_need_the_experiment_or_their_planet() {
        let share = |level, on| Rates::default().share(Loot::Egg, level, on);
        assert_eq!(share(Level::Temple, Experiments::NONE), 0.0);
        let usual = share(Level::Temple, Experiments::NONE.with(Experiment::Facehugger));
        let angels = Rates::default().share(Loot::Item(ItemKind::AngelOfDeath), Level::Temple, Experiments::NONE);
        assert!((usual / angels - 2.0).abs() < 0.02, "{usual} {angels}");
        for on in [Experiments::NONE, Experiments::NONE.with(Experiment::Facehugger)] {
            assert!((share(Level::Planet, on) / usual - 6.0).abs() < 0.12);
            // Fewer other items turn up there, so it is a little more.
            assert!(share(Level::PlanetCoop, on) >= share(Level::Planet, on));
            assert_eq!(share(Level::PirateCoop, on), 0.0);
        }
    }

    #[test]
    fn a_lottery_without_prizes_is_empty() {
        let mut rates = Rates::default();
        Loot::ALL.into_iter().for_each(|d| rates.set(d, 0));
        assert_eq!(rates.draw(Level::Snow, Experiments::ALL, &mut Rng::new(1)), ItemKind::None);
        assert_eq!(rates.share(Loot::Item(ItemKind::None), Level::Snow, Experiments::NONE), 1.0);
        rates.set(Loot::Item(ItemKind::None), 90);
        assert_eq!(rates.draw(Level::Snow, Experiments::ALL, &mut Rng::new(1)), ItemKind::None);
        // An angel comes only once, even if there is nothing else.
        rates.set(Loot::Item(ItemKind::None), 0);
        rates.set(Loot::Item(ItemKind::AngelOfDeath), 10);
        let mut world = crate::World::new(crate::Config { rates, ..Default::default() }, 1);
        let items: Vec<ItemKind> = (0..3).map(|_| world.random_item().kind).collect();
        assert_eq!(items, [ItemKind::AngelOfDeath, ItemKind::None, ItemKind::None]);
    }
}
