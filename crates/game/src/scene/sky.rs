//! Light and air at every time of day and in all weather. The sun and the sky only give as much as it
//! takes to see by, and the darker it gets, the more is left to torches, lamps and fire.

use super::{
    kit::MOON,
    make,
    theme::{Air, Drift, Theme},
};
use crate::{
    conditions::{Conditions, Hour, Weather},
    settings::Quality,
};
use bevy::prelude::*;
use boomboom_rules::{Level, World as Rules};

/// Everything about a round's light and air that does not depend on what happens in it.
#[derive(Clone, Default)]
pub struct Mood {
    pub air: Air,
    /// The daylight on whatever flies through the air. Those have no material that could be lit.
    pub daylight: f32,
    /// Strength of what shines a little by itself, such as items.
    pub glow: f32,
    /// The same for ice, which only passes light on.
    pub ice: f32,
    /// How bright the bar at the top is. It would dazzle in the dark.
    pub bar: f32,
    /// Strength of lamps and fires around the board.
    pub lamps: f32,
    /// Everybody carries one.
    pub torches: bool,
    /// How wet everything is, and how windy, compared to an ordinary day.
    pub wet: f32,
    pub wind: f32,
    pub weather: Weather,
    pub drift: Drift,
    pub is_dark: bool,
    /// Which of [`skies`] shines, or `None` for the level's own.
    pub sky: Option<usize>,
}

const fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

fn luma(c: Vec3) -> f32 {
    c.dot(rgb(0.2126, 0.7152, 0.0722))
}

/// This many lights with shadows are kept for fire and explosions.
const FOR_FIRE: usize = 2;

/// Of the hours that have a sky of their own.
const HOURS: [Hour; 4] = [Hour::Morning, Hour::Day, Hour::Evening, Hour::Night];

/// The sky of a time of day over any level.
fn sky_at(hour: Hour) -> Air {
    let air = Air {
        sun: Vec3::Y,
        sunlight: Vec3::ZERO,
        lux: 0.0,
        above: Vec3::ZERO,
        around: Vec3::ZERO,
        below: Vec3::ZERO,
        strength: 0.0,
        smoke: Vec3::ZERO,
        exposure: 1.0,
        saturation: 1.0,
        vignette: 0.45,
    };
    match hour {
        Hour::Morning => Air {
            sun: Vec3::new(8.0, 5.0, 2.0),
            sunlight: rgb(1.0, 0.76, 0.54),
            lux: 480.0,
            above: rgb(0.34, 0.48, 0.86),
            around: rgb(0.66, 0.56, 0.56),
            below: rgb(0.20, 0.17, 0.15),
            strength: 62.0,
            smoke: rgb(0.24, 0.23, 0.25),
            ..air
        },
        Hour::Usual | Hour::Day => Air {
            sun: Vec3::new(-4.0, 10.0, 3.5),
            sunlight: rgb(1.0, 0.96, 0.88),
            lux: 850.0,
            above: rgb(0.40, 0.60, 1.0),
            around: rgb(0.64, 0.72, 0.84),
            below: rgb(0.22, 0.22, 0.20),
            strength: 105.0,
            smoke: rgb(0.42, 0.43, 0.45),
            exposure: 0.92,
            ..air
        },
        Hour::Evening => Air {
            sun: Vec3::new(-9.0, 4.0, -2.5),
            sunlight: rgb(1.0, 0.52, 0.25),
            lux: 360.0,
            above: rgb(0.20, 0.22, 0.56),
            around: rgb(0.62, 0.32, 0.30),
            below: rgb(0.12, 0.09, 0.10),
            strength: 44.0,
            smoke: rgb(0.13, 0.095, 0.10),
            ..air
        },
        Hour::Night => Air {
            sun: MOON,
            sunlight: rgb(0.58, 0.72, 1.0),
            lux: 58.0,
            above: rgb(0.14, 0.20, 0.46),
            around: rgb(0.16, 0.17, 0.32),
            below: rgb(0.04, 0.045, 0.06),
            strength: 20.0,
            smoke: rgb(0.018, 0.022, 0.036),
            ..air
        },
        Hour::Midnight => air,
    }
}

/// The time of day that a level's own light comes closest to.
fn usual(level: Level) -> Hour {
    match level {
        Level::Forest | Level::Desert | Level::Retro | Level::PirateCoop | Level::ValleyCoop | Level::ToyCoop | Level::SkyCoop | Level::Toys | Level::Harbor => Hour::Day,
        Level::Wasteland | Level::Snow | Level::Planet | Level::PlanetCoop | Level::DragonCoop | Level::TrainCoop | Level::TempleCoop | Level::Cove | Level::Keep | Level::Valley | Level::Works | Level::Sunken => Hour::Evening,
        Level::Temple | Level::BoomBoom | Level::Graveyard | Level::FactoryCoop | Level::CarnivalCoop | Level::Express | Level::Carnival => Hour::Night,
        Level::Woods => Hour::Midnight,
    }
}

/// What shiny things reflect: a clear and then a clouded sky for each of [`HOURS`].
pub fn skies() -> Vec<Image> {
    let all = HOURS.iter().flat_map(|hour| {
        let air = sky_at(*hour);
        let clear = if *hour == Hour::Night {
            make::night_sky(MOON.normalize())
        } else {
            make::day_sky(air.above, air.around, air.below, air.sun.normalize(), air.sunlight)
        };
        let [above, around] = [air.above, air.around].map(|c| c.lerp(Vec3::splat(luma(c)), 0.7));
        [clear, make::day_sky(above, around, air.below, Vec3::Y, Vec3::ZERO)]
    });
    all.collect()
}

impl Mood {
    /// How many of the lights have shadows. Each needs six pictures of what is around it, which costs
    /// the processor about a millisecond.
    pub fn shadows(&self, quality: Quality, players: usize) -> usize {
        let torches = if self.torches { players } else { 0 };
        match quality {
            // Lamps would shine through everything in the dark.
            Quality::High if self.is_dark => (torches + FOR_FIRE).max(10),
            Quality::High => torches + FOR_FIRE,
            Quality::Low => torches.min(4),
        }
    }

    /// How many of those are for lamps. By day their shadows could not be seen.
    pub fn lamps_with_shadows(&self, shadows: usize, players: usize) -> usize {
        if self.is_dark { shadows.saturating_sub(players + FOR_FIRE) } else { 0 }
    }
}

/// That of the stage that a round is at.
pub fn mood_of(theme: &Theme, rules: &Rules, conditions: Conditions) -> Mood {
    if rules.feast.is_some() {
        // The same everywhere, and neither night nor rain makes it hard to see.
        return mood(&theme.air, theme.drift, super::banquet::PLACE, default());
    }
    let stage = rules.coop.as_ref().map_or(0, |c| c.stage);
    let own = |conditions| mood(&theme.air, theme.drift, rules.level, conditions);
    // Neither the sun nor the rain gets into these.
    if matches!(rules.level, Level::Keep | Level::Works | Level::Sunken) {
        return Mood { wind: if rules.level == Level::Keep { 0.2 } else { 1.0 }, ..own(default()) };
    }
    // Every other place has its own time of day, which belongs to it.
    match (rules.level, stage) {
        (_, 0) => return own(conditions),
        (Level::PirateCoop | Level::TrainCoop | Level::SkyCoop | Level::CarnivalCoop, _) => return own(default()),
        _ => {}
    }
    if rules.level == Level::DragonCoop {
        return Mood { wind: 0.2, ..own(default()) };
    }
    // Neither the sun nor the rain gets into a cave.
    Mood { daylight: 0.22, glow: 0.60, bar: 0.70, torches: true, is_dark: true, wind: 0.3, ..mood(&theme.air, theme.drift, rules.level, default()) }
}

pub fn mood(own: &Air, drift: Drift, level: Level, conditions: Conditions) -> Mood {
    let Conditions { hour, weather } = conditions.on(level);
    let mut air = own.clone();
    if hour != Hour::Usual {
        let sky = sky_at(hour);
        // The ground throws back its own colour.
        let below = own.below * (luma(sky.below) / luma(own.below).max(1e-3));
        // Pale ground would dazzle in the sun.
        let pale = match level {
            Level::Snow => 0.52,
            Level::Temple => 0.62,
            Level::Desert | Level::Retro => 0.78,
            _ => 0.90,
        };
        let dim = if matches!(hour, Hour::Day | Hour::Morning) { pale } else { 1.0 };
        air = Air { below, lux: sky.lux * dim, strength: sky.strength * dim, saturation: own.saturation, vignette: own.vignette.max(0.35), ..sky };
    }

    // --- Clouds ---
    // How much of the sun comes through, how much of the sky, and how grey it all gets.
    let (sun, sky, grey) = match weather {
        Weather::Usual | Weather::Clear => (1.0, 1.0, 0.0),
        Weather::Rain => (0.20, 0.72, 0.65),
        Weather::Storm => (0.05, 0.46, 0.60),
        Weather::Snow => (0.35, 0.90, 0.55),
        Weather::Fog => (0.16, 0.90, 0.75),
        Weather::Wind => (0.75, 0.95, 0.15),
        Weather::Blizzard => (0.08, 0.66, 0.70),
    };
    // The mist of the graveyard lies on the ground, with a bright moon above it.
    let is_moonlit = level == Level::Graveyard && hour == Hour::Night && matches!(weather, Weather::Fog | Weather::Usual | Weather::Clear);
    let (sun, sky, grey) = if is_moonlit { (3.1, 1.9, 0.0) } else { (sun, sky, grey) };
    let faded = |c: Vec3| c.lerp(Vec3::splat(luma(c)), grey);
    air.lux *= sun;
    air.strength *= sky;
    air.smoke = faded(air.smoke) * sky;
    [air.sunlight, air.above, air.around] = [air.sunlight, air.above, air.around].map(faded);

    let nearest = if hour == Hour::Usual { usual(level) } else { hour };
    let clouded = grey > 0.5;
    let sky = (hour != Hour::Usual || clouded)
        .then(|| HOURS.iter().position(|h| *h == nearest).map_or(0, |i| i * 2 + usize::from(clouded)));
    let is_dark = matches!(hour, Hour::Night | Hour::Midnight);
    let daylight = match hour {
        Hour::Usual | Hour::Day => 1.0,
        Hour::Morning => 0.60,
        Hour::Evening => 0.32,
        Hour::Night => 0.07,
        Hour::Midnight => 0.0,
    };
    Mood {
        air,
        daylight: match weather {
            Weather::Storm => daylight * 0.6,
            Weather::Blizzard => daylight * 0.75,
            _ => daylight,
        },
        glow: match hour {
            Hour::Night => 0.40,
            Hour::Midnight => 0.16,
            Hour::Evening => 0.7,
            _ => 1.0,
        },
        ice: if hour == Hour::Midnight { 0.0 } else { daylight.max(0.2) },
        bar: match hour {
            Hour::Midnight => 0.32,
            Hour::Night => 0.45,
            Hour::Evening => 0.80,
            _ => 1.0,
        },
        lamps: match hour {
            Hour::Midnight => 0.32,
            Hour::Night => 0.7,
            _ => 1.0,
        },
        torches: is_dark || hour == Hour::Evening,
        wet: match weather {
            Weather::Rain => 0.75,
            Weather::Storm => 1.0,
            _ => 0.0,
        },
        wind: match weather {
            Weather::Storm => 2.2,
            Weather::Wind => 2.8,
            Weather::Blizzard => 3.2,
            Weather::Fog => 0.4,
            _ => 1.0,
        },
        weather,
        drift,
        is_dark,
        sky,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_only_black_at_midnight() {
        for level in Level::ALL {
            let theme = super::super::theme::draft(level);
            for hour in Hour::ALL {
                for weather in Weather::ALL {
                    let mood = mood(&theme.air, theme.drift, level, Conditions { hour, weather });
                    let hour = Conditions { hour, weather }.on(level).hour;
                    let light = mood.air.lux * luma(mood.air.sunlight) + mood.air.strength + mood.daylight + luma(mood.air.smoke);
                    assert_eq!(light == 0.0, hour == Hour::Midnight, "{level:?} {hour:?} {weather:?}: {light}");
                    assert_eq!(mood.torches, matches!(hour, Hour::Evening | Hour::Night | Hour::Midnight));
                    assert!(mood.sky.is_none_or(|i| i < HOURS.len() * 2));
                }
            }
            if matches!(level, Level::Woods | Level::Graveyard) {
                continue; // which have a time of day of their own
            }
            // Nothing changes without being asked to.
            let same = mood(&theme.air, theme.drift, level, default());
            assert_eq!((same.air.lux, same.air.strength, same.sky, same.glow), (theme.air.lux, theme.air.strength, None, 1.0));
        }
    }
}
