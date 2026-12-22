//! What is around the board, how things move by themselves, and the weather.

use super::{
    Chance,
    fx::Fx,
    kit::Kit,
    stage::Stage,
    theme::{Coat, Model, Motion, NEON, Scenery, Weather},
};
use crate::settings::{Quality, Settings};
use bevy::{light::NotShadowCaster, prelude::*};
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

/// Puts a model somewhere. Its first part is the one that comes back.
pub fn put(commands: &mut Commands, root: Entity, model: &Model, place: Transform, moves: bool) -> Entity {
    let phase = place.translation.x * 0.71 + place.translation.z * 1.13;
    let mut first = None;
    for part in &model.parts {
        let at = if first.is_none() { place * part.at } else { part.at };
        let mut entity = commands.spawn((at, Visibility::Inherited, Mesh3d(part.mesh.clone()), ChildOf(first.unwrap_or(root))));
        match &part.skin {
            Coat::Solid(material) => entity.insert(MeshMaterial3d(material.clone())),
            Coat::Wet(water) => entity.insert(MeshMaterial3d(water.clone())),
        };
        if let Some(motion) = part.motion.filter(|_| moves) {
            entity.insert(Moves { motion, home: at, phase });
        }
        first.get_or_insert(entity.id());
    }
    first.expect("models have parts")
}

pub fn animate(stage: Res<Stage>, mut parts: Query<(&Moves, &mut Transform)>) {
    let t = stage.clock;
    // Two beats a second.
    let beat = (-5.0 * (t * 2.0).fract()).exp();
    for (m, mut place) in &mut parts {
        let (home, phase) = (&m.home, m.phase);
        match m.motion {
            Motion::Sway(amount) => {
                // Gusts wander over the board.
                let gust = 0.6 + 0.4 * (t * 0.7 - phase * 0.3).sin();
                let lean = |speed: f32, at: f32| (t * speed + phase + at).sin() * amount * gust;
                place.rotation = Quat::from_rotation_z(lean(2.1, 0.0)) * Quat::from_rotation_x(lean(1.7, 1.0)) * home.rotation;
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
            Motion::Flap(side) => place.rotation = Quat::from_rotation_z(2.0 * side * 0.9 * flap(t, phase)),
        }
    }
}

fn flap(t: f32, phase: f32) -> f32 {
    0.45 + 0.55 * (t * 17.0 + phase).sin()
}

pub fn weather(mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, kit: Res<Kit>, settings: Res<Settings>) {
    let theme = &kit.themes[stage.level];
    fx.sky = theme.air.smoke;
    let (dt, t, half) = (stage.dt, stage.clock, stage.half() + Vec2::new(2.0, 1.5));
    let size = (half.x * half.y * 4.0).min(700.0);
    // How many of something come in this frame, given how many a second come to a tile.
    let rate = if settings.quality == Quality::High { size * dt } else { size * dt * 0.4 };
    let fx = &mut *fx;
    let some = |chance: &mut Chance, per_tile: f32| {
        let n = per_tile * rate;
        n as usize + usize::from(chance.unit() < n.fract())
    };
    let over = |c: &mut Chance, y: f32| Vec3::new(c.range(-half.x, half.x), y, c.range(-half.y, half.y));
    match theme.weather {
        Weather::Fair => {}
        Weather::Leaves => {
            for _ in 0..some(&mut fx.chance, 0.012) {
                let c = &mut fx.chance;
                let (at, size) = (over(c, 2.6), c.range(0.05, 0.08));
                let colour = if c.unit() < 0.5 { Vec3::new(0.42, 0.50, 0.07) } else { Vec3::new(0.70, 0.38, 0.05) };
                let vel = Vec3::new(c.range(0.2, 0.7), -0.55, c.range(-0.2, 0.3));
                fx.flake(at, vel, size, 4.7, colour, true);
            }
            // Pollen in the sun.
            for _ in 0..some(&mut fx.chance, 0.05) {
                let c = &mut fx.chance;
                let (at, size, life) = (over(c, 0.0) + Vec3::Y * c.range(0.6, 1.5), c.range(0.010, 0.018), c.range(2.0, 4.0));
                let vel = Vec3::new(c.range(0.05, 0.25), c.range(-0.05, 0.08), c.range(-0.1, 0.1));
                fx.flake(at, vel, size, life, Vec3::new(1.3, 1.2, 0.7), false);
            }
        }
        Weather::Sand | Weather::Dust => {
            let gust = 0.35 + 0.65 * (t * 0.45).sin().max(0.0);
            for _ in 0..some(&mut fx.chance, 0.035 * gust) {
                let c = &mut fx.chance;
                let (at, vel) = (over(c, 0.08) - Vec3::X * 1.5, Vec3::new(c.range(1.5, 3.0), 0.05, c.range(-0.2, 0.2)));
                let (size, life) = (c.range(0.25, 0.5), c.range(1.0, 1.8));
                fx.puff(at, vel, size, life, 0.17);
            }
            for _ in 0..some(&mut fx.chance, 0.14 * gust) {
                let c = &mut fx.chance;
                let (at, life) = (over(c, 0.0) + Vec3::Y * c.range(0.05, 0.9), c.range(0.5, 1.2));
                let vel = Vec3::new(c.range(2.0, 4.5), c.range(-0.1, 0.2), c.range(-0.3, 0.3));
                fx.flake(at, vel, 0.012, life, theme.air.smoke * 1.9, false);
            }
        }
        Weather::Snow => {
            for _ in 0..some(&mut fx.chance, 0.42) {
                let c = &mut fx.chance;
                let (at, size) = (over(c, 2.4), c.range(0.014, 0.034));
                let vel = Vec3::new(0.25 + 0.2 * (t * 0.4).sin() + c.range(-0.12, 0.12), c.range(-0.75, -0.5), c.range(-0.1, 0.1));
                fx.flake(at, vel, size, 2.4 / -vel.y, Vec3::new(0.85, 0.92, 1.05), false);
            }
        }
        Weather::Party => {
            for k in 0..6 {
                let k = k as f32;
                let a = t * (0.35 + 0.05 * k) + k * 1.9;
                let at = Vec3::new(half.x * 0.85 * a.sin(), 1.5, half.y * 0.8 * (a * 1.37 + k).cos());
                stage.shine(at, NEON[k as usize % 4], 26_000.0);
            }
        }
    }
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
                put(commands, root, model, place.with_scale(Vec3::new(stretch, 1.0, 1.0)), true);
            }
        }
    }

    // --- On the board ---
    if quality == Quality::High && (half.x * half.y * 4.0) as usize <= LARGE && !s.carpet[0].is_empty() {
        let (w, h) = ((half.x * 2.0) as i32, (half.y * 2.0) as i32);
        for x in 0..w {
            for y in 0..h {
                let at = Vec3::new(x as f32 - half.x + 0.5, 0.0, y as f32 - half.y + 0.5);
                let light = (at.x.round() as i32 + at.z.round() as i32).rem_euclid(2) as usize;
                let kinds = &s.carpet[light];
                let turn = Quat::from_rotation_y((c.unit() * 4.0).floor() * PI / 2.0);
                let model = &kinds[(c.unit() * kinds.len() as f32) as usize];
                let grass = put(commands, root, model, Transform::from_translation(at).with_rotation(turn), false);
                commands.entity(grass).insert(NotShadowCaster);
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
            put(commands, root, &lamp.model, Transform::from_translation(*at), true);
        }
        stage.torches = places.into_iter().map(|at| at + Vec3::Y * lamp.at).collect();
    }

    // --- Along the back ---
    if !s.back.is_empty() {
        let count = (half.x * 2.0 / 0.4) as i32;
        for k in 0..=count {
            let x = (k as f32 / count as f32 - 0.5) * half.x * 2.0;
            let place = Transform::from_xyz(x, 0.0, -edge.y - 0.35).with_scale(Vec3::new(1.0, 1.1, 1.0));
            put(commands, root, &s.back[k as usize % s.back.len()], place, true);
        }
    }

    // --- Passing by ---
    for (k, model) in s.passing.iter().enumerate() {
        let is_flying = model.parts[0].motion == Some(Motion::Flutter);
        let place = if is_flying {
            Vec3::new(c.range(-half.x, half.x) * 0.8, 0.0, c.range(-half.y, half.y) * 0.8)
        } else {
            // Behind, in front, and behind again further away. Clouds hang high, so they must be further off.
            let is_high = matches!(model.parts[0].motion, Some(Motion::Pass { radius: 0.0, .. }));
            let far = 0.9 + 0.9 * k as f32;
            let z = if k == 1 { edge.y + far + if is_high { 2.6 } else { 0.0 } } else { -edge.y - far };
            Vec3::new(half.x, if is_high { 2.1 } else { 0.0 }, z)
        };
        put(commands, root, model, Transform::from_translation(place), true);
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
                put(commands, root, &prop.model, place.with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size)), true);
            }
        }
    }
}

fn out_stretch(half: f32, gap: f32) -> f32 {
    (half + gap) / half
}
