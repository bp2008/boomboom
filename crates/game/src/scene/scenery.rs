//! What is around the board, how things move by themselves, and the weather.

use super::{
    Chance,
    fx::{Bolt, Fx},
    stage::{Noise, Stage},
    theme::{Coat, Drift, Model, Motion, NEON, Scenery},
};
use crate::{conditions::Weather, settings::{Quality, Settings}};
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::Level;
use std::f32::consts::{PI, TAU};

/// Boards with more tiles than this keep still, and go without grass.
pub const LARGE: usize = 1200;

/// Moves by itself.
#[derive(Component)]
pub struct Moves {
    motion: Motion,
    home: Transform,
    phase: f32,
}

/// Puts a model somewhere, with its lights if `shines`. Its first part is the one that comes back.
pub fn put(commands: &mut Commands, root: Entity, model: &Model, place: Transform, moves: bool, shines: bool) -> Entity {
    let phase = place.translation.x * 0.71 + place.translation.z * 1.13;
    let mut first = None;
    for part in &model.parts {
        let at = if first.is_none() { place * part.at } else { part.at };
        let mut entity = commands.spawn((at, Visibility::Inherited, Mesh3d(part.mesh.clone()), ChildOf(first.unwrap_or(root))));
        match &part.skin {
            Coat::Solid(material) => entity.insert(MeshMaterial3d(material.clone())),
            Coat::Sheer(material) => entity.insert((MeshMaterial3d(material.clone()), NotShadowCaster)),
            Coat::Wet(water) => entity.insert(MeshMaterial3d(water.clone())),
        };
        if let Some(motion) = part.motion.filter(|_| moves) {
            entity.insert(Moves { motion, home: at, phase });
        }
        first.get_or_insert(entity.id());
    }
    let first = first.expect("models have parts");
    for light in model.lights.iter().filter(|_| shines) {
        let color = Color::linear_rgb(light.colour.x, light.colour.y, light.colour.z);
        let at = Transform::from_translation(light.at - model.parts[0].at.translation);
        commands.spawn((PointLight { color, intensity: light.strength, range: light.reach, ..default() }, at, ChildOf(first)));
    }
    first
}

pub fn animate(stage: Res<Stage>, mut parts: Query<(&Moves, &mut Transform)>) {
    let (t, ride) = (stage.clock, stage.ride);
    // Two beats a second.
    let beat = (-5.0 * (t * 2.0).fract()).exp();
    let wind = stage.mood.wind;
    let hurry = if wind > 1.5 { 1.7 } else { 1.0 };
    for (m, mut place) in &mut parts {
        let (home, phase) = (&m.home, m.phase);
        match m.motion {
            Motion::Sway(amount) => {
                // Gusts wander over the board the way the wind blows, which is to the right.
                let along = home.translation.x * 0.55 + home.translation.z * 0.12;
                let gust = 0.5 + 0.32 * (t * 1.1 * hurry - along).sin() + 0.18 * (t * 0.47 * hurry - along * 0.6 + 1.0).sin();
                // Everything stays bent for as long as they last, and springs back and forth a little.
                let spring = (t * 5.6 + phase).sin() * (0.10 + 0.16 * gust);
                let bent = amount * wind * (0.10 + 1.15 * gust * gust + spring);
                let aside = amount * wind * 0.10 * (t * 3.7 + phase * 2.0).sin();
                place.rotation = Quat::from_rotation_z(-bent) * Quat::from_rotation_x(aside) * home.rotation;
            }
            Motion::Spin(speed) => {
                place.rotation = Quat::from_rotation_z(0.12) * Quat::from_rotation_y(t * speed * TAU + phase * 3.0);
            }
            Motion::Pump => place.translation.y = home.translation.y + 0.035 * beat,
            Motion::Level(k) => {
                let k = k as f32;
                let level = 0.25 + 0.5 * beat * (0.5 + 0.5 * (k * 2.3 + (t * 2.0).floor() * 1.9).sin()) + 0.18 * (t * 5.0 + phase * 2.0 + k).sin().abs();
                place.scale.y = home.scale.y * level;
            }
            Motion::Coin => {
                let step = (t * 8.0).floor();
                place.rotation = Quat::from_rotation_y((step + phase.floor()) * PI / 4.0);
                place.translation.y = home.translation.y + 0.30 + 0.0625 * (step * 0.5 % 2.0).floor();
            }
            Motion::Pass { speed, reach, radius } => {
                let along = home.translation.x.abs() + reach;
                let x = (home.translation.x + along + t * speed + phase * 5.0).rem_euclid(along * 2.0) - along;
                place.translation.x = x;
                if radius > 0.0 {
                    // It hops, too.
                    place.translation.y = radius + 0.28 * (t * 3.1 + phase).sin().abs();
                    place.rotation = Quat::from_rotation_z(-x / radius * 0.8) * Quat::from_rotation_x(phase);
                }
            }
            Motion::Flutter => {
                let at = |t: f32| {
                    let t = t * 0.55 + phase;
                    Vec3::new(1.9 * t.sin() + 0.7 * (t * 2.3).cos(), 0.85 + 0.25 * (t * 5.1).sin(), 1.1 * (t * 1.3).cos() + 0.4 * (t * 3.1).sin())
                };
                let going = at(t + 0.05) - at(t);
                place.translation = home.translation + at(t);
                // The first wing carries the other one.
                place.rotation = Quat::from_rotation_y((-going.x).atan2(-going.z)) * Quat::from_rotation_z(0.9 * flap(t, phase));
            }
            Motion::Scroll { speed, period } => place.translation.x = home.translation.x - (ride * speed).rem_euclid(period),
            Motion::Roll(speed) => place.rotation = home.rotation * Quat::from_rotation_z(-ride * speed * TAU),
            Motion::Crank { speed, radius } => {
                let (sin, cos) = (-ride * speed * TAU).sin_cos();
                place.translation = home.translation + Vec3::new(cos, sin, 0.0) * radius;
            }
            Motion::Bob(amount) => {
                place.translation.y = home.translation.y + amount * 0.6 * (t * 1.1 + phase).sin();
                place.rotation = home.rotation * Quat::from_rotation_x(amount * 0.10 * (t * 0.83 + phase).sin()) * Quat::from_rotation_z(amount * 0.05 * (t * 0.61 + phase).cos());
            }
            Motion::Circle { radius, speed } => {
                // It leans into the curve, and looks where it is going.
                let a = t * speed * TAU + phase;
                let way = speed.signum();
                place.translation = home.translation + Vec3::new(a.cos() * radius * 1.5, 0.35 * (a * 2.0).sin(), a.sin() * radius);
                let (dx, dz) = (-a.sin() * 1.5 * way, a.cos() * way);
                place.rotation = Quat::from_rotation_y(dx.atan2(dz)) * Quat::from_rotation_z(-0.35 * way);
            }
            Motion::Beat(side) => {
                // A few beats, and then it glides.
                let glides = (0.5 + 0.9 * (t * 0.9 + phase).sin()).clamp(0.0, 1.0);
                place.rotation = Quat::from_rotation_z(side * (0.10 + 0.50 * (1.0 - glides) * (t * 6.5 + phase).sin()));
            }
            Motion::Flap(side) => place.rotation = Quat::from_rotation_z(2.0 * side * 0.9 * flap(t, phase)),
        }
    }
}

fn flap(t: f32, phase: f32) -> f32 {
    0.45 + 0.55 * (t * 17.0 + phase).sin()
}

/// What flies through the air, and lights that move by themselves.
pub fn weather(mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, settings: Res<Settings>, mut storm: Local<Storm>) {
    let stage = &mut *stage;
    let fx = &mut *fx;
    (fx.sky, fx.daylight) = (stage.mood.air.smoke, stage.mood.daylight);
    let (dt, t, half) = (stage.dt, stage.clock, stage.half() + Vec2::new(2.0, 1.5));
    let size = (half.x * half.y * 4.0).min(700.0);
    // How many of something come in this frame, given how many a second come to a tile.
    let amount = if settings.quality == Quality::High { size } else { size * 0.4 };
    let rate = amount * dt;
    let some = |chance: &mut Chance, per_tile: f32| {
        let n = per_tile * rate;
        n as usize + usize::from(chance.unit() < n.fract())
    };
    let over = |c: &mut Chance, y: f32| Vec3::new(c.range(-half.x, half.x), y, c.range(-half.y, half.y));
    let embers = |fx: &mut Fx| {
        for _ in 0..some(&mut fx.chance, 0.22) {
            let c = &mut fx.chance;
            let (size, life, up) = (c.range(0.008, 0.020), c.range(1.2, 2.6), c.range(5.5, 7.5));
            let at = over(c, -0.1);
            // They fall like all sparks, only later.
            let vel = Vec3::new(c.range(-0.5, 0.9), up, c.range(-0.4, 0.4));
            fx.spark(at, vel, life, size, Vec3::new(22.0, 6.5, 1.1));
        }
    };
    let blizzard = |fx: &mut Fx, wind: f32| {
        for _ in 0..some(&mut fx.chance, 26.0) {
            let c = &mut fx.chance;
            let (size, fall) = (c.range(0.012, 0.038), c.range(1.0, 2.0));
            let vel = Vec3::new(wind * c.range(0.75, 1.15), -fall, c.range(-0.5, 0.7));
            let high = c.range(0.6, 2.4);
            let life = high / fall;
            // Spread out along the way they blow.
            let at = over(c, high) - Vec3::X * vel.x * life * 0.5;
            fx.flake(at, vel, size, life, Vec3::new(0.85, 0.92, 1.05), false);
        }
        // Clouds of it race over the ground.
        for _ in 0..some(&mut fx.chance, 0.32) {
            let c = &mut fx.chance;
            let (size, life, opacity) = (c.range(0.8, 1.9), c.range(1.4, 2.4), c.range(0.16, 0.36));
            let vel = Vec3::new(wind * c.range(0.6, 0.9), 0.0, c.range(-0.3, 0.4));
            let at = over(c, 0.0) + Vec3::Y * c.range(0.15, 0.7) - Vec3::X * vel.x * life * 0.5;
            fx.mist(at, vel, size, life, 0.0, opacity);
        }
    };
    let snow = |fx: &mut Fx, per_tile: f32, wind: f32| {
        for _ in 0..some(&mut fx.chance, per_tile) {
            let c = &mut fx.chance;
            let (at, size) = (over(c, 2.4), c.range(0.014, 0.034));
            let vel = Vec3::new(wind + 0.2 * (t * 0.4).sin() + c.range(-0.12, 0.12), c.range(-0.75, -0.5), c.range(-0.1, 0.1));
            fx.flake(at - Vec3::X * (wind - 0.25) * 1.5, vel, size, 2.4 / -vel.y, Vec3::new(0.85, 0.92, 1.05), false);
        }
    };
    let leaves = |fx: &mut Fx, per_tile: f32, wind: f32| {
        for _ in 0..some(&mut fx.chance, per_tile) {
            let c = &mut fx.chance;
            let (at, size) = (over(c, 2.6) - Vec3::X * wind, c.range(0.05, 0.08));
            let colour = if c.unit() < 0.5 { Vec3::new(0.42, 0.50, 0.07) } else { Vec3::new(0.70, 0.38, 0.05) };
            let vel = Vec3::new(c.range(0.2, 0.7) + wind, -0.55 - wind * 0.1, c.range(-0.2, 0.3));
            fx.flake(at, vel, size, 2.6 / -vel.y, colour, true);
        }
    };
    let spores = |fx: &mut Fx, per_tile: f32, wind: f32| {
        for _ in 0..some(&mut fx.chance, per_tile) {
            let c = &mut fx.chance;
            let (at, size, life) = (over(c, 0.0) + Vec3::Y * c.range(0.2, 1.5), c.range(0.010, 0.022), c.range(2.5, 5.0));
            let vel = Vec3::new(wind + c.range(-0.15, 0.2), c.range(-0.06, 0.16), c.range(-0.15, 0.15));
            let colour = if c.unit() < 0.7 { Vec3::new(0.30, 1.35, 1.05) } else { Vec3::new(1.10, 0.55, 1.45) };
            fx.flake(at - Vec3::X * wind * life * 0.5, vel, size, life, colour, false);
        }
    };
    let bubbles = |fx: &mut Fx| {
        for _ in 0..some(&mut fx.chance, 0.030) {
            let at = over(&mut fx.chance, 0.05);
            for k in 0..3 {
                let c = &mut fx.chance;
                let (size, up, off) = (c.range(0.014, 0.040), c.range(0.7, 1.2), c.direction() * 0.08);
                fx.bubble(at + off + Vec3::Y * 0.10 * k as f32, Vec3::Y * up, size, 2.6 / up);
            }
        }
        for _ in 0..some(&mut fx.chance, 0.12) {
            let c = &mut fx.chance;
            let (at, size, life) = (over(c, 0.0) + Vec3::Y * c.range(0.2, 1.8), c.range(0.006, 0.013), c.range(3.0, 6.0));
            let vel = Vec3::new(c.range(-0.05, 0.14), c.range(-0.08, 0.02), c.range(-0.07, 0.07));
            fx.flake(at, vel, size, life, Vec3::new(0.75, 1.0, 0.95), false);
        }
    };
    let smoke = stage.mood.air.smoke;
    let grains = if smoke.max_element() > 0.0 { smoke * 1.9 / stage.mood.daylight.max(0.05) } else { Vec3::new(0.7, 0.6, 0.5) };
    let sand = match (stage.mood.weather, stage.mood.drift) {
        (Weather::Wind, Drift::Sand) => Vec3::new(1.75, 1.30, 0.78),
        (Weather::Wind, Drift::Dust) => Vec3::new(1.45, 1.05, 0.80),
        _ => Vec3::ONE,
    };
    let dust = |fx: &mut Fx, share: f32| {
        let thick = 0.17 * share.max(1.0).sqrt();
        for _ in 0..some(&mut fx.chance, 0.035 * share) {
            let c = &mut fx.chance;
            let (at, vel) = (over(c, 0.08) - Vec3::X * 1.5, Vec3::new(c.range(1.5, 3.0), 0.05, c.range(-0.2, 0.2)));
            let (size, life) = (c.range(0.25, 0.5), c.range(1.0, 1.8));
            fx.dust(at, vel, size, life, thick, sand);
        }
        for _ in 0..some(&mut fx.chance, 0.14 * share) {
            let c = &mut fx.chance;
            let (at, life) = (over(c, 0.0) + Vec3::Y * c.range(0.05, 0.9), c.range(0.5, 1.2));
            let vel = Vec3::new(c.range(2.0, 4.5), c.range(-0.1, 0.2), c.range(-0.3, 0.3));
            fx.flake(at, vel, 0.012, life, grains, false);
        }
    };
    let gust = 0.35 + 0.65 * (t * 0.45).sin().max(0.0);
    let (weather, drift) = (stage.mood.weather, stage.mood.drift);
    fx.bolts.clear();
    match weather {
        Weather::Clear => {}
        Weather::Usual => match drift {
            Drift::Nothing | Drift::Party => {}
            Drift::Leaves => {
                leaves(fx, 0.012, 0.0);
                // Pollen in the sun.
                for _ in 0..if stage.mood.is_dark { 0 } else { some(&mut fx.chance, 0.05) } {
                    let c = &mut fx.chance;
                    let (at, size, life) = (over(c, 0.0) + Vec3::Y * c.range(0.6, 1.5), c.range(0.010, 0.018), c.range(2.0, 4.0));
                    let vel = Vec3::new(c.range(0.05, 0.25), c.range(-0.05, 0.08), c.range(-0.1, 0.1));
                    fx.flake(at, vel, size, life, Vec3::new(1.3, 1.2, 0.7), false);
                }
            }
            Drift::Sand | Drift::Dust => dust(fx, gust),
            Drift::Snow => snow(fx, 0.42, 0.25),
            Drift::Spores => spores(fx, 0.16, 0.0),
            Drift::Embers => embers(fx),
            Drift::Bubbles => bubbles(fx),
        },
        Weather::Snow => snow(fx, 1.0, 0.35),
        Weather::Blizzard => blizzard(fx, 5.2 + 1.8 * (t * 0.7).sin() * (t * 0.31).cos()),
        Weather::Rain | Weather::Storm => {
            let is_storm = weather == Weather::Storm;
            let (many, wind) = if is_storm { (6.5, 2.6) } else { (4.0, 0.7) };
            for _ in 0..some(&mut fx.chance, many) {
                let c = &mut fx.chance;
                let vel = Vec3::new(wind + c.range(-0.2, 0.2), c.range(-11.0, -8.5), c.range(-0.2, 0.4));
                let at = {
                    // At different heights, or they would come in waves.
                    let high = c.range(2.6, 3.8);
                    over(c, high)
                };
                fx.drop(at - Vec3::X * wind * 0.3, vel);
            }
            if is_storm {
                storm.strike(stage, fx, half);
            }
        }
        Weather::Fog => {
            let bank = |fx: &mut Fx, is_new: bool| {
                let c = &mut fx.chance;
                let at = over(c, 0.0) + Vec3::Y * c.range(0.15, 0.6);
                let vel = Vec3::new(c.range(0.10, 0.32), 0.0, c.range(-0.06, 0.06));
                let (size, life, opacity) = (c.range(1.1, 2.2), c.range(8.0, 13.0), c.range(0.12, 0.29));
                let age = if is_new { 0.0 } else { c.range(0.0, life * 0.9) };
                fx.mist(at, vel, size, life, age, opacity);
            };
            const DENSE: f32 = 0.55;
            // It has been there all along.
            if stage.age() == 0.0 {
                (0..(amount * DENSE) as usize).for_each(|_| bank(fx, false));
            }
            (0..some(&mut fx.chance, DENSE / 10.0)).for_each(|_| bank(fx, true));
        }
        Weather::Wind => {
            let gust = 0.5 + 0.5 * (t * 0.8).sin() * (t * 0.31).cos();
            match drift {
                Drift::Snow => {
                    snow(fx, 0.9, 3.2 + 1.6 * gust);
                    dust(fx, 1.2 * gust);
                }
                Drift::Sand | Drift::Dust => {
                    dust(fx, 1.6 + 3.4 * gust);
                    leaves(fx, 0.05, 3.0 + 2.0 * gust);
                }
                Drift::Spores => {
                    dust(fx, 1.0 + 1.6 * gust);
                    spores(fx, 0.5, 2.6 + 1.6 * gust);
                }
                _ => {
                    leaves(fx, if drift == Drift::Leaves { 0.14 } else { 0.05 }, 2.4 + 1.8 * gust);
                }
            }
        }
    }

    // Thicker than any fog that comes by itself, and it comes fast.
    if stage.murk > 0.02 {
        for _ in 0..some(&mut fx.chance, 0.30 * stage.murk) {
            let c = &mut fx.chance;
            let at = over(c, 0.0) + Vec3::Y * c.range(0.15, 0.7);
            let vel = Vec3::new(c.range(0.15, 0.5), 0.0, c.range(-0.12, 0.12));
            let (size, life, opacity) = (c.range(1.2, 2.3), c.range(3.0, 5.0), c.range(0.20, 0.38) * (1.0 - 0.45 * stage.mood.daylight));
            fx.mist(at, vel, size, life, 0.0, opacity);
        }
    }

    // --- Lights ---
    let is_dark = stage.mood.is_dark;
    if Level::ALL[stage.level] == Level::Woods && is_dark {
        watch(stage, fx);
    }
    if drift == Drift::Party {
        for k in 0..6 {
            let k = k as f32;
            let a = t * (0.35 + 0.05 * k) + k * 1.9;
            let at = Vec3::new(half.x * 0.85 * a.sin(), 1.5, half.y * 0.8 * (a * 1.37 + k).cos());
            let colour = NEON[k as usize % 4];
            stage.shine(at, colour, 26_000.0 * stage.mood.lamps);
            if is_dark {
                // Now that it can be told where light comes from, there has to be something.
                fx.glints.push((at, 0.16, colour * 9.0));
            }
        }
    }
}

/// Somebody out there looks at the players, now from here and now from there.
fn watch(stage: &Stage, fx: &mut Fx) {
    const LASTS: f32 = 7.0;
    let half = stage.half();
    for k in 0..4 {
        let t = stage.clock / LASTS + k as f32 * 0.27;
        let mut c = Chance::new(t as u32 * 4 + k);
        let age = t.fract() * LASTS;
        let (from, to) = (c.range(0.3, 1.5), c.range(3.0, 6.5));
        // Eyes open and close again, and blink in between.
        let blinks = ((age - c.range(1.8, 2.8)).abs() / 0.10).min(1.0);
        let open = ((age - from) * 5.0).min((to - age) * 5.0).clamp(0.0, 1.0) * blinks;
        let at = if c.unit() < 0.4 {
            Vec3::new(c.range(-half.x, half.x), 0.4, -half.y - c.range(0.8, 1.7))
        } else {
            Vec3::new((half.x + c.range(0.8, 2.6)) * if c.unit() < 0.5 { -1.0 } else { 1.0 }, 0.4, c.range(-half.y, half.y))
        };
        let (size, colour) = (c.range(0.020, 0.030), [Vec3::new(1.0, 0.72, 0.14), Vec3::new(0.55, 1.0, 0.25)][(c.unit() * 2.0) as usize]);
        if open > 0.05 {
            for side in [-1.0, 1.0] {
                fx.glints.push((at + Vec3::X * side * size * 2.1, size * (0.5 + 0.5 * open), colour * 0.75 * open));
            }
        }
    }
}

/// Lightning, now close and now far away.
#[derive(Default)]
pub struct Storm {
    /// When the next one strikes.
    next: f32,
    /// When the next one is far away, where only its light in the clouds is seen.
    next_far: f32,
    flashes: Vec<Flash>,
    paths: Vec<Vec<Vec3>>,
    /// Somewhere behind the clouds, when, and how bright.
    glimmer: Vec<Flash>,
}

/// One of the flashes of a stroke of lightning.
#[derive(Clone, Copy, Debug)]
struct Flash {
    at: f32,
    /// How bright it is, 1 for the brightest there are.
    force: f32,
    /// In how many seconds it dies down to a third.
    lasts: f32,
    is_heard: bool,
}

impl Flash {
    fn light(&self, now: f32) -> f32 {
        let age = now - self.at;
        if age < 0.0 {
            return 0.0;
        }
        // The long ones tremble a little while they last.
        let tremble = 1.0 - 0.22 * (age * 47.0 + self.at * 9.0).sin().max(0.0) * (age / 0.08).min(1.0);
        self.force * (-age / self.lasts).exp() * tremble
    }
}

/// So far apart that there are never more than three in a second. More of them are dangerous to some people.
const FLASHES_APART: f32 = 0.34;

/// One flash or up to six, each as long and as bright as it likes. Most have two or three.
fn flashes(c: &mut Chance, now: f32) -> Vec<Flash> {
    let count = [1, 1, 2, 2, 2, 3, 3, 4, 5, 6][(c.unit() * 10.0) as usize];
    // Any one of them can be the strongest.
    let main = (c.unit() * count as f32) as usize;
    let mut at = now;
    (0..count)
        .map(|k| {
            let force = if k == main { c.range(0.85, 1.15) } else { c.range(0.30, 0.80) };
            // Some are over at once, and some stay for a while.
            let lasts = if c.unit() < 0.3 { c.range(0.16, 0.34) } else { c.range(0.05, 0.12) };
            let flash = Flash { at, force, lasts, is_heard: false };
            at += FLASHES_APART + c.unit().powi(2) * 0.55;
            flash
        })
        .collect()
}

impl Storm {
    fn strike(&mut self, stage: &mut Stage, fx: &mut Fx, half: Vec2) {
        let now = stage.clock;
        let is_new = stage.age() == 0.0;
        if is_new {
            // Nothing is left of the last storm.
            *self = Storm { next: now + fx.chance.range(1.0, 3.0), next_far: now + fx.chance.range(0.5, 4.0), ..default() };
        }
        let c = &mut fx.chance;
        if now >= self.next {
            self.flashes = flashes(c, now);
            let last = self.flashes.last().map_or(now, |f| f.at);
            self.next = last + c.range(2.5, 8.0);
            // Beside the board, where most of it can be seen, or behind it, but never on it.
            let foot = if c.unit() < 0.25 {
                Vec3::new(c.range(-half.x, half.x), 0.0, -half.y + c.range(0.9, 1.3))
            } else {
                Vec3::new((half.x + c.range(-1.3, -0.6)) * if c.unit() < 0.5 { -1.0 } else { 1.0 }, 0.0, c.range(-half.y * 0.6, half.y * 0.7))
            };
            let cloud = foot + Vec3::new(c.range(-2.0, 2.0), 9.0, c.range(-1.0, 0.0));
            self.paths = vec![jagged(c, cloud, foot, 16)];
            self.branch(c);
        }
        if now >= self.next_far {
            self.next_far = now + c.range(3.0, 9.0);
            let mut flash = Flash { at: now, force: c.range(0.05, 0.14), lasts: c.range(0.12, 0.40), is_heard: false };
            self.glimmer = vec![flash];
            if c.unit() < 0.4 {
                flash.at += FLASHES_APART + c.range(0.0, 0.4);
                self.glimmer.push(flash);
            }
        }

        for i in 0..self.flashes.len() {
            let is_last = i + 1 == self.flashes.len();
            let flash = &mut self.flashes[i];
            if now >= flash.at && !flash.is_heard {
                flash.is_heard = true;
                stage.noises.push(Noise::Crack { force: flash.force });
                if is_last {
                    // The more there was to see, the longer it rolls.
                    let force: f32 = self.flashes.iter().map(|f| f.force).sum();
                    stage.noises.push(Noise::Thunder { force: (force / 2.0).clamp(0.45, 1.0) });
                }
                if i > 0 {
                    // The way down stays the same, but not what branches off it.
                    self.paths.truncate(1);
                    self.branch(&mut fx.chance);
                }
            }
        }
        for flash in self.glimmer.iter_mut().filter(|f| now >= f.at && !f.is_heard) {
            flash.is_heard = true;
            if flash.at == now {
                stage.noises.push(Noise::Distant { force: flash.force / 0.14 });
            }
        }

        let colour = Vec3::new(0.60, 0.74, 1.0);
        let light: f32 = self.flashes.iter().map(|f| f.light(now)).fold(0.0, f32::max);
        let far: f32 = self.glimmer.iter().map(|f| f.light(now)).fold(0.0, f32::max);
        if light.max(far) > 0.01 {
            // The clouds light up as well, so that no place stays dark.
            stage.shine_little(Vec3::Y * 16.0, colour, 1_600_000.0 * light.max(far), 80.0);
        }
        if light > 0.02 {
            let foot = *self.paths[0].last().expect("a path");
            stage.shine_first(foot + Vec3::Y * 3.2, colour, 1_500_000.0 * light, 45.0);
            let bolts = self.paths.iter().enumerate();
            fx.bolts.extend(bolts.map(|(i, path)| Bolt { path: path.clone(), light: light * if i == 0 { 1.0 } else { 0.35 } }));
        }
    }

    /// What goes off to the sides of the first path.
    fn branch(&mut self, c: &mut Chance) {
        for _ in 0..2 + (c.unit() * 3.0) as usize {
            let from = self.paths[0][3 + (c.unit() * 9.0) as usize];
            let to = from + Vec3::new(c.range(-1.6, 1.6), c.range(-2.2, -0.9), c.range(-0.5, 0.5));
            self.paths.push(jagged(c, from, to.max(Vec3::new(f32::MIN, 0.2, f32::MIN)), 6));
        }
    }
}

fn jagged(c: &mut Chance, from: Vec3, to: Vec3, pieces: usize) -> Vec<Vec3> {
    let wide = from.distance(to) / pieces as f32 * 0.7;
    let at = |k: usize| from.lerp(to, k as f32 / pieces as f32);
    (0..=pieces).map(|k| if k == 0 || k == pieces { at(k) } else { at(k) + c.direction() * wide * Vec3::new(1.0, 0.3, 0.6) }).collect()
}

/// Everything around the board, but the ground itself.
pub fn surround(commands: &mut Commands, stage: &mut Stage, root: Entity, s: &Scenery, seed: u32, quality: Quality) {
    let half = stage.half();
    let mut c = Chance::new(seed);
    let c = &mut c;

    // --- The edge ---
    let edge = half + s.gap;
    for (along, out, turn) in [(half.x, edge.y, 0.0), (half.y, edge.x, PI / 2.0)] {
        let count = (along * 2.0).round() as i32;
        for k in 0..count {
            for side in [0.0, PI] {
                let model = &s.border[(k as usize + usize::from(side > 0.0) * 2) % s.border.len()];
                let x = k as f32 + 0.5 - count as f32 / 2.0;
                let turn = Quat::from_rotation_y(turn + side);
                // Pieces are one long, and the edge is a little longer than the board.
                let stretch = out_stretch(along, s.gap);
                let place = Transform::from_translation(turn * Vec3::new(x * stretch, 0.0, out)).with_rotation(turn);
                put(commands, root, model, place.with_scale(Vec3::new(stretch, 1.0, 1.0)), true, true);
            }
        }
    }

    // --- On the board. Not under snow. ---
    if quality == Quality::High && (half.x * half.y * 4.0) as usize <= LARGE && !s.carpet[0].is_empty() && !stage.mood.weather.is_snowy() {
        let (w, h) = ((half.x * 2.0) as i32, (half.y * 2.0) as i32);
        for x in 0..w {
            for y in 0..h {
                let at = Vec3::new(x as f32 - half.x + 0.5, 0.0, y as f32 - half.y + 0.5);
                let light = (at.x.round() as i32 + at.z.round() as i32).rem_euclid(2) as usize;
                let kinds = &s.carpet[light];
                let turn = Quat::from_rotation_y((c.unit() * 4.0).floor() * PI / 2.0);
                let model = &kinds[(c.unit() * kinds.len() as f32) as usize];
                let grass = put(commands, root, model, Transform::from_translation(at).with_rotation(turn), false, false);
                commands.entity(grass).insert(NotShadowCaster);
                // Tiles are counted from the lower left.
                stage.carpet.insert((x * h + h - 1 - y) as usize, grass);
            }
        }
    }

    // --- Lamps ---
    if let Some(lamp) = &s.lamp {
        let spots = |half: f32| {
            let count = (half * 2.0 / 5.5).round().clamp(1.0, 10.0) as i32;
            (0..count).map(move |k| ((k as f32 + 0.5) / count as f32 - 0.5) * half * 2.0)
        };
        let mut places: Vec<Vec3> = spots(half.x).map(|x| Vec3::new(x, 0.0, -edge.y - 0.50)).collect();
        places.extend(spots(half.y).flat_map(|z| [-1.0, 1.0].map(|side| Vec3::new(side * (edge.x + 0.55), 0.0, z))));
        for at in &places {
            put(commands, root, &lamp.model, Transform::from_translation(*at), true, true);
        }
        stage.torches = places.into_iter().map(|at| at + Vec3::Y * lamp.at).collect();
    }

    // --- Along the back ---
    if !s.back.is_empty() {
        let count = (half.x * 2.0 / 0.4) as i32;
        for k in 0..=count {
            let x = (k as f32 / count as f32 - 0.5) * half.x * 2.0;
            let place = Transform::from_xyz(x, 0.0, -edge.y - 0.35).with_scale(Vec3::new(1.0, 1.1, 1.0));
            put(commands, root, &s.back[k as usize % s.back.len()], place, true, true);
        }
    }

    // --- Passing by ---
    for (k, model) in s.passing.iter().enumerate() {
        let is_flying = model.parts[0].motion == Some(Motion::Flutter);
        // Butterflies sleep at night, and hide from bad weather.
        if is_flying && (stage.mood.is_dark || !matches!(stage.mood.weather, Weather::Usual | Weather::Clear)) {
            continue;
        }
        let place = if is_flying {
            Vec3::new(c.range(-half.x, half.x) * 0.8, 0.0, c.range(-half.y, half.y) * 0.8)
        } else {
            // Behind, in front, and behind again further away. Clouds hang high, so they must be further off.
            let is_high = matches!(model.parts[0].motion, Some(Motion::Pass { radius: 0.0, .. }));
            let far = 0.9 + 0.9 * k as f32;
            let z = if k == 1 { edge.y + far + if is_high { 2.6 } else { 0.0 } } else { -edge.y - far };
            Vec3::new(half.x, if is_high { 2.1 } else { 0.0 }, z)
        };
        put(commands, root, model, Transform::from_translation(place), true, true);
    }

    // --- Further out ---
    let total: f32 = s.props.iter().map(|p| p.share).sum();
    if total > 0.0 {
        let reach = half + 5.0 + half.max_element() * 0.6;
        let step = ((reach.x * reach.y * 4.0) / 2200.0).sqrt().max(0.95);
        let (nx, nz) = ((reach.x / step) as i32, (reach.y / step) as i32);
        for i in -nx..=nx {
            for k in -nz..=nz {
                let at = Vec2::new(i as f32 + c.range(-0.32, 0.32), k as f32 + c.range(-0.32, 0.32)) * step;
                let (mut pick, wanted, turn, size) = (c.unit() * total, c.unit() < s.fullness, c.range(0.0, TAU), c.range(0.85, 1.15));
                let Some(prop) = s.props.iter().find(|p| {
                    pick -= p.share;
                    pick <= 0.0
                }) else {
                    continue;
                };
                let beyond = at.abs() - edge;
                // From up here, high things in front of the board would hide some of it.
                let room = prop.wide + 0.12;
                let clear = beyond.x > room + prop.high * 0.22 || -at.y - edge.y > room || at.y - edge.y > room + prop.high * 0.72;
                let place = Vec3::new(at.x, 0.0, at.y);
                let in_the_way = stage.torches.iter().any(|t| (*t - place).xz().length() < 0.35 + prop.wide * 0.8);
                if !wanted || !clear || in_the_way {
                    continue;
                }
                // Things with a face should show it.
                let turn = if prop.high < 1.6 && prop.wide > 0.39 && prop.wide < 0.5 { (turn - PI) * 0.25 } else { turn };
                let place = Transform::from_translation(place - Vec3::Y * if s.drop < 1.0 { s.drop } else { 0.0 });
                put(commands, root, &prop.model, place.with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size)), true, true);
            }
        }
    }
}

fn out_stretch(half: f32, gap: f32) -> f32 {
    (half + gap) / half
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_strokes_of_lightning_are_alike() {
        let mut c = Chance::new(3);
        let all: Vec<Vec<Flash>> = (0..400).map(|_| flashes(&mut c, 5.0)).collect();
        for count in 1..=6 {
            assert!(all.iter().filter(|f| f.len() == count).count() > 10, "{count}");
        }
        assert!(all.iter().all(|f| f[0].at == 5.0));
        // At most three in any second.
        for pair in all.iter().flat_map(|f| f.windows(2)) {
            assert!(pair[1].at - pair[0].at >= FLASHES_APART && pair[1].at - pair[0].at < 1.0);
        }
        let lengths: Vec<f32> = all.iter().flatten().map(|f| f.lasts).collect();
        assert!(lengths.iter().any(|l| *l < 0.07) && lengths.iter().any(|l| *l > 0.3));
    }
}
