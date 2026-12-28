//! The time of day and the weather of a round, and what "Random" may pick. They only change how the 3D
//! look looks, never how a round goes, so the rules know nothing about them.

use crate::{canvas::Rgba, round::Dice};
use boomboom_rules::Level;

/// Something to choose from, with a name for people and one for files.
macro_rules! choices {
    ($(#[$doc:meta])* $kind:ident $count:literal $($(#[$note:meta])* $item:ident $key:literal $name:literal)*) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
        pub enum $kind { #[default] $($(#[$note])* $item),* }
        impl $kind {
            /// New ones go at the end, as other computers know them by their number.
            pub const ALL: [$kind; $count] = [$($kind::$item),*];
            pub fn name(self) -> &'static str {
                [$($name),*][self as usize]
            }
            pub fn key(self) -> &'static str {
                [$($key),*][self as usize]
            }
        }
    };
}

choices! {
    /// The time of day.
    Hour 6
    /// Every level has one of its own.
    Usual "usual" "Level's Own"
    Morning "morning" "Morning"
    Day "day" "Day"
    Evening "evening" "Evening"
    Night "night" "Night"
    /// Without any light but that of torches, lamps and fire.
    Midnight "midnight" "Midnight"
}

choices! {
    Weather 8
    /// Every level has some of its own.
    Usual "usual" "Level's Own"
    Clear "clear" "Clear"
    Rain "rain" "Rain"
    Storm "storm" "Thunderstorm"
    Snow "snow" "Snowfall"
    Fog "fog" "Fog"
    Wind "wind" "Wind"
    /// Snow and storm at once.
    Blizzard "blizzard" "Blizzard"
}

impl Weather {
    /// Snow falls, and stays.
    pub fn is_snowy(self) -> bool {
        matches!(self, Weather::Snow | Weather::Blizzard)
    }
}

impl Hour {
    /// Laid over the pictures of the levels, for an idea of what to expect.
    pub fn tint(self) -> Rgba {
        match self {
            Hour::Usual | Hour::Day => [0.0; 4],
            Hour::Morning => [0.55, 0.32, 0.20, 0.22],
            Hour::Evening => [0.30, 0.10, 0.06, 0.38],
            Hour::Night => [0.01, 0.02, 0.09, 0.58],
            Hour::Midnight => [0.0, 0.0, 0.0, 0.74],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Conditions {
    pub hour: Hour,
    pub weather: Weather,
}

impl Conditions {
    /// What a level's own time and weather are, where it is one of the others. The usual ones are
    /// left as they are at levels with a light like no other.
    pub fn on(self, level: Level) -> Self {
        let Conditions { hour, weather } = self;
        match level {
            Level::Woods => Conditions {
                hour: if hour == Hour::Usual { Hour::Midnight } else { hour },
                weather: if weather == Weather::Usual { Weather::Fog } else { weather },
            },
            Level::Graveyard => Conditions {
                hour: if hour == Hour::Usual { Hour::Night } else { hour },
                weather: if weather == Weather::Usual { Weather::Fog } else { weather },
            },
            _ => self,
        }
    }

    /// For other computers, which have the same version of the game.
    pub fn bytes(self) -> [u8; 2] {
        [self.hour as u8, self.weather as u8]
    }
    /// Whatever makes no sense is as usual.
    pub fn from_bytes([hour, weather]: [u8; 2]) -> Self {
        Conditions {
            hour: Hour::ALL.get(hour as usize).copied().unwrap_or_default(),
            weather: Weather::ALL.get(weather as usize).copied().unwrap_or_default(),
        }
    }
}

/// What "Random" picks from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Level,
    Hour,
    Weather,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Level, Kind::Hour, Kind::Weather];

    pub fn title(self) -> &'static str {
        ["Levels", "Times of Day", "Weather"][self as usize]
    }
    pub fn count(self) -> usize {
        [Level::ALL.len(), Hour::ALL.len(), Weather::ALL.len()][self as usize]
    }
    pub fn name(self, i: usize) -> &'static str {
        match self {
            Kind::Level => Level::ALL[i].name(),
            Kind::Hour => Hour::ALL[i].name(),
            Kind::Weather => Weather::ALL[i].name(),
        }
    }
    /// Whether "Random" may pick it unless somebody says otherwise. Co-op levels are a game of their own.
    fn is_usual(self, i: usize) -> bool {
        self != Kind::Level || !Level::ALL[i].is_coop()
    }
    fn key(self, i: usize) -> String {
        match self {
            Kind::Level => format!("level:{:?}", Level::ALL[i]).to_lowercase(),
            Kind::Hour => format!("time:{}", Hour::ALL[i].key()),
            Kind::Weather => format!("weather:{}", Weather::ALL[i].key()),
        }
    }
}

/// Which of all of them "Random" may pick. There is always at least one of each kind.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pool([Vec<bool>; 3]);

impl Default for Pool {
    fn default() -> Self {
        Pool(Kind::ALL.map(|k| (0..k.count()).map(|i| k.is_usual(i)).collect()))
    }
}

impl Pool {
    pub fn has(&self, kind: Kind, i: usize) -> bool {
        self.0[kind as usize][i]
    }
    /// Nothing else is left of this kind, so it has to stay.
    pub fn is_last(&self, kind: Kind, i: usize) -> bool {
        self.has(kind, i) && self.0[kind as usize].iter().filter(|on| **on).count() == 1
    }
    pub fn toggle(&mut self, kind: Kind, i: usize) {
        if !self.is_last(kind, i) {
            self.0[kind as usize][i] ^= true;
        }
    }

    /// One of them, and not the same twice in a row if there is another.
    pub fn pick(&self, kind: Kind, last: Option<usize>, dice: &mut Dice) -> usize {
        let all: Vec<usize> = (0..kind.count()).filter(|i| self.has(kind, *i)).collect();
        let others: Vec<usize> = all.iter().copied().filter(|i| Some(*i) != last).collect();
        let from = if others.is_empty() { all } else { others };
        from[dice.below(from.len())]
    }

    /// Only those of these levels that are in it. If there are none, all of these.
    pub fn of_levels(&self, is_one: impl Fn(Level) -> bool) -> Self {
        let mut pool = self.clone();
        let levels = &mut pool.0[Kind::Level as usize];
        levels.iter_mut().zip(Level::ALL).for_each(|(on, level)| *on &= is_one(level));
        if !levels.contains(&true) {
            *levels = Level::ALL.map(is_one).into();
        }
        pool
    }

    /// What is not as usual, so that anything new is so at first: what is left out, and with a plus what is in.
    pub fn text(&self) -> String {
        let out = |k: Kind| (0..k.count()).filter(move |i| self.has(k, *i) != k.is_usual(*i)).map(move |i| format!("{}{}", if k.is_usual(i) { "" } else { "+" }, k.key(i)));
        Kind::ALL.into_iter().flat_map(out).collect::<Vec<_>>().join(" ")
    }
    pub fn parse(text: &str) -> Self {
        let mut pool = Pool::default();
        // First what is in, as something always has to be.
        let words = || text.split_whitespace();
        for word in words().filter(|w| w.starts_with('+')).chain(words().filter(|w| !w.starts_with('+'))) {
            let (is_in, word) = word.strip_prefix('+').map_or((false, word), |w| (true, w));
            for kind in Kind::ALL {
                if let Some(i) = (0..kind.count()).find(|i| kind.key(*i) == word && pool.has(kind, *i) != is_in) {
                    pool.toggle(kind, i);
                }
            }
        }
        pool
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use boomboom_rules::Rng;

    #[test]
    fn random_keeps_to_what_is_allowed() {
        let mut dice = Dice(Rng::new(5));
        for kind in Kind::ALL {
            let mut pool = Pool::default();
            // Without the co-op levels.
            let usual: Vec<usize> = (0..kind.count()).filter(|i| kind.is_usual(*i)).collect();
            let [.., before_last, last] = usual[..] else { panic!("too few") };
            let mut seen = vec![0; kind.count()];
            let mut before = None;
            for _ in 0..500 {
                let i = pool.pick(kind, before, &mut dice);
                assert_ne!(before.replace(i), Some(i));
                seen[i] += 1;
            }
            assert!((0..seen.len()).all(|i| if usual.contains(&i) { seen[i] > 9 } else { seen[i] == 0 }), "{seen:?}");
            // All but the last two go.
            usual.iter().filter(|i| **i < before_last).for_each(|i| pool.toggle(kind, *i));
            for _ in 0..50 {
                assert!([before_last, last].contains(&pool.pick(kind, None, &mut dice)));
            }
            // Of these one has to stay, and is picked every time.
            pool.toggle(kind, before_last);
            assert!(pool.is_last(kind, last));
            pool.toggle(kind, last);
            assert_eq!((pool.has(kind, last), pool.pick(kind, Some(last), &mut dice)), (true, last));
            assert_eq!(Pool::parse(&pool.text()), pool);
            pool.toggle(kind, 0);
            assert!(pool.has(kind, 0) && !pool.is_last(kind, last));
        }
    }

    #[test]
    fn coop_levels_are_only_picked_when_wanted() {
        let coop = Level::PlanetCoop as usize;
        let of_coop: Vec<usize> = (0..Level::ALL.len()).filter(|i| Level::ALL[*i].is_coop()).collect();
        assert_eq!(of_coop[0], coop);
        let mut pool = Pool::default();
        assert!(!pool.has(Kind::Level, coop) && pool.text().is_empty());
        assert_eq!((0..Level::ALL.len()).filter(|i| pool.of_levels(Level::is_coop).has(Kind::Level, *i)).collect::<Vec<_>>(), of_coop);
        pool.toggle(Kind::Level, coop);
        assert_eq!(pool.text(), "+level:planetcoop");
        assert_eq!(Pool::parse(&pool.text()), pool);
        assert!(!pool.of_levels(|l| !l.is_coop()).has(Kind::Level, coop));
        // Nothing else is left.
        (0..Level::ALL.len()).filter(|i| !of_coop.contains(i)).for_each(|i| pool.toggle(Kind::Level, i));
        assert!(pool.is_last(Kind::Level, coop));
        assert_eq!(Pool::parse(&pool.text()), pool);
        assert_eq!(pool.of_levels(|l| !l.is_coop()), Pool::default());
    }

    #[test]
    fn nonsense_leaves_something_to_pick() {
        assert_eq!(Pool::parse("time:teatime level: hello time:midnight time:midnight").text(), "time:midnight");
        let everything = Kind::ALL.map(|k| (0..k.count()).map(|i| k.key(i)).collect::<Vec<_>>().join(" ")).join(" ");
        let pool = Pool::parse(&everything);
        assert!(Kind::ALL.into_iter().all(|k| (0..k.count()).filter(|i| pool.has(k, *i)).count() == 1));
    }

    #[test]
    fn others_get_the_same() {
        for hour in Hour::ALL {
            for weather in Weather::ALL {
                let c = Conditions { hour, weather };
                assert_eq!(Conditions::from_bytes(c.bytes()), c);
            }
        }
        assert_eq!(Conditions::from_bytes([200, 8]), Conditions::default());
    }
}
