//! The train of the raiders, which comes up beside the Midnight Express: an engine and three cars of black iron, with
//! a gun on each of them that turns to where it is about to fire.

use super::{
    fx::{EMBER, Fx},
    kit::{Kit, Metal},
    models::{STILL, v},
    shape::{Paint, Shape, lit},
    stage::Stage,
};
use bevy::prelude::*;
use boomboom_rules::{Strike, StrikeKind, World as Rules};
use std::f32::consts::{PI, TAU};

/// How long a car is, from one gun to the next, and where the first one stands.
const CAR: f32 = 8.6;
const FIRST: f32 = 2.6;
const GUNS: usize = 4;
/// How far beyond the upper edge of the board the middle of their track is, and how low.
pub const TRACK: f32 = 3.3;
const LOW: f32 = -1.62;
/// Where the guns are, above the track.
const HIGH: f32 = 2.62;

fn even(_: f32, _: f32) -> f32 {
    1.0
}

/// A car of iron plates, with its middle at the origin.
fn armoured_car() -> Shape {
    let mut s = Shape::default();
    let half = CAR / 2.0 - 0.28;
    s.brick(v(0.0, 0.30, 0.0), v(half, 0.16, 0.95), 0.04, STILL, Paint::Iron, (0.0, 0.5));
    // Sides that lean in towards the top.
    for (y, high, deep) in [(0.92, 0.50, 1.22), (1.62, 0.26, 1.05)] {
        s.brick(v(0.0, y, 0.0), v(half, high, deep), 0.10, STILL, Paint::Iron, (0.10, 0.75));
    }
    s.brick(v(0.0, 1.93, 0.0), v(half + 0.06, 0.07, 1.14), 0.03, STILL, Paint::Iron, (0.15, 0.95));
    // A red band along it, and plates with rivets.
    s.brick(v(0.0, 1.30, 1.18), v(half, 0.07, 0.06), 0.02, STILL, Paint::Crimson, (0.25, 1.0));
    for k in 0..5 {
        let x = (k as f32 - 2.0) * half * 0.42;
        s.brick(v(x, 0.86, 1.23), v(half * 0.18, 0.32, 0.04), 0.02, STILL, Paint::Iron, (0.25, 1.0));
        s.brick(v(x, 0.95, 1.275), v(half * 0.10, 0.055, 0.02), 0.01, STILL, Paint::Hollow, (0.0, 0.2));
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            s.ball(v(x + a * half * 0.155, 0.86 + b * 0.25, 1.275), Vec3::splat(0.035), STILL, 6, Paint::Brass, (0.3, 1.0));
        }
    }
    // What holds the cars together, and wheels.
    for side in [-1.0, 1.0] {
        s.rod(v(side * half, 0.34, 0.0), v(side * (CAR / 2.0 + 0.05), 0.34, 0.0), (0.09, 0.09), 8, Paint::Iron, (0.0, 0.6));
        for x in [-0.70, -0.44, 0.44, 0.70] {
            s.tube(&[(v(x * half, 0.10, side * 1.02), 0.0), (v(x * half, 0.10, side * 1.02), 0.34), (v(x * half, 0.10, side * 1.14), 0.34), (v(x * half, 0.10, side * 1.14), 0.0)], 18, even, |_, _, _, n| (Paint::Iron, lit(0.1, 0.8, n)));
        }
    }
    s
}
/// Their engine, which pushes from the right end of the train: a boiler behind a plough, with a funnel.
fn locomotive() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.30, 0.0), v(4.0, 0.18, 0.95), 0.04, STILL, Paint::Iron, (0.0, 0.5));
    s.tube(&[(v(-3.0, 1.35, 0.0), 0.0), (v(-3.0, 1.35, 0.0), 0.95), (v(2.6, 1.35, 0.0), 0.95), (v(2.9, 1.35, 0.0), 0.72), (v(3.0, 1.35, 0.0), 0.0)], 28, even, |_, t, _, n| (if (t * 13.0).fract() < 0.12 { Paint::Crimson } else { Paint::Iron }, lit(0.10, 0.90, n)));
    s.tube(&[(v(1.9, 2.1, 0.0), 0.26), (v(1.9, 2.9, 0.0), 0.24), (v(1.9, 3.1, 0.0), 0.42), (v(1.9, 3.3, 0.0), 0.36), (v(1.9, 3.25, 0.0), 0.0)], 18, even, |_, _, _, n| (Paint::Iron, lit(0.1, 0.95, n)));
    // The skull on its front, and spikes that push everything aside.
    s.ball(v(3.05, 1.45, 0.0), v(0.30, 0.42, 0.38), STILL, 12, Paint::Bone, (0.4, 1.0));
    for side in [-1.0, 1.0] {
        s.ball(v(3.30, 1.52, side * 0.15), v(0.08, 0.11, 0.09), STILL, 8, Paint::Hollow, (0.0, 0.1));
        s.spike(v(3.05, 1.70, side * 0.30), v(3.35, 2.25, side * 0.75), 0.13, Paint::Horn, (0.2, 1.0));
    }
    for k in 0..5 {
        let z = (k as f32 - 2.0) * 0.42;
        s.spike(v(3.2, 0.42, z * 0.7), v(4.5 - z.abs() * 0.5, 0.18, z * 1.2), 0.16, Paint::Iron, (0.2, 1.0));
    }
    s.brick(v(-3.3, 1.45, 0.0), v(0.75, 1.10, 1.12), 0.08, STILL, Paint::Iron, (0.10, 0.80));
    s.brick(v(-3.3, 2.62, 0.0), v(0.95, 0.08, 1.28), 0.03, STILL, Paint::Crimson, (0.2, 1.0));
    for x in [-2.2, -0.7, 0.8, 2.3] {
        for side in [-1.0, 1.0] {
            s.tube(&[(v(x, 0.38, side * 1.02), 0.0), (v(x, 0.38, side * 1.02), 0.62), (v(x, 0.38, side * 1.16), 0.62), (v(x, 0.38, side * 1.16), 0.0)], 22, even, |_, _, _, n| (Paint::Crimson, lit(0.05, 0.75, n)));
        }
    }
    s
}
/// Turns on a car. Its barrels go to the front.
fn turret() -> Shape {
    let mut s = Shape::default();
    s.tube(&[(v(0.0, -0.70, 0.0), 0.92), (v(0.0, -0.30, 0.0), 0.86), (v(0.0, 0.10, 0.0), 0.72), (v(0.0, 0.42, 0.0), 0.44), (v(0.0, 0.52, 0.0), 0.0)], 26, even, |_, _, _, n| (Paint::Iron, lit(0.12, 0.95, n)));
    s.tube(&[(v(0.0, -0.50, 0.0), 0.90), (v(0.0, -0.42, 0.0), 0.93), (v(0.0, -0.34, 0.0), 0.89)], 26, even, |_, _, _, n| (Paint::Crimson, lit(0.2, 1.0, n)));
    s.brick(v(0.0, 0.05, 0.62), v(0.36, 0.30, 0.30), 0.06, STILL, Paint::Iron, (0.2, 1.0));
    // A flag, so that everybody knows who they are.
    s.rod(v(-0.45, 0.2, -0.45), v(-0.45, 1.75, -0.45), (0.03, 0.02), 6, Paint::Iron, (0.2, 0.9));
    s.brick(v(-0.90, 1.48, -0.45), v(0.44, 0.24, 0.015), 0.01, Quat::from_rotation_z(-0.08), Paint::Crimson, (0.3, 1.0));
    s.ball(v(-0.90, 1.50, -0.43), v(0.12, 0.13, 0.03), STILL, 8, Paint::Bone, (0.6, 1.0));
    s
}
/// Six barrels around an axle.
fn barrels() -> Shape {
    let mut s = Shape::default();
    for k in 0..6 {
        let a = TAU * k as f32 / 6.0;
        let at = v(a.cos() * 0.15, a.sin() * 0.15, 0.0);
        s.rod(at, at + Vec3::Z * 1.15, (0.062, 0.055), 8, Paint::Iron, (0.3, 1.0));
    }
    for z in [0.25, 1.0] {
        s.tube(&[(v(0.0, 0.0, z), 0.0), (v(0.0, 0.0, z), 0.25), (v(0.0, 0.0, z + 0.09), 0.25), (v(0.0, 0.0, z + 0.09), 0.0)], 16, even, |_, _, _, n| (Paint::Brass, lit(0.3, 1.0, n)));
    }
    s
}
/// Lies along y, with its fuse at the top.
fn dynamite() -> Shape {
    let mut s = Shape::default();
    for k in 0..3 {
        let a = TAU * k as f32 / 3.0;
        let at = v(a.cos() * 0.075, -0.17, a.sin() * 0.075);
        s.tube(&[(at, 0.0), (at, 0.07), (at + Vec3::Y * 0.34, 0.07), (at + Vec3::Y * 0.34, 0.0)], 12, even, |_, _, _, n| (Paint::Crimson, lit(0.3, 1.0, n)));
    }
    s.tube(&[(v(0.0, -0.04, 0.0), 0.155), (v(0.0, 0.04, 0.0), 0.155)], 14, even, |_, _, _, n| (Paint::Bone, lit(0.3, 1.0, n)));
    s.rod(v(0.0, 0.17, 0.0), v(0.05, 0.36, 0.0), (0.02, 0.015), 5, Paint::Bone, (0.5, 1.0));
    s
}

pub struct Looks {
    car: Handle<Mesh>,
    engine: Handle<Mesh>,
    turret: Handle<Mesh>,
    barrels: Handle<Mesh>,
    pub dynamite: Handle<Mesh>,
}
impl Looks {
    pub fn new(mesh: &mut impl FnMut(Shape) -> Handle<Mesh>) -> Self {
        Looks { car: mesh(armoured_car()), engine: mesh(locomotive()), turret: mesh(turret()), barrels: mesh(barrels()), dynamite: mesh(dynamite()) }
    }
}

/// What there is of them, and how it moves.
pub struct Gang {
    train: Vec<Entity>,
    guns: [[Entity; 2]; GUNS],
    aims: [f32; GUNS],
    spin: [f32; GUNS],
}

impl Gang {
    pub fn new(kit: &Kit, put: &mut impl FnMut(&Handle<Mesh>, &Metal, Transform) -> Entity) -> Self {
        let (looks, paint) = (&kit.ideas.perils.raiders, &kit.ideas.painted);
        let hidden = Transform::from_scale(Vec3::ZERO);
        let mut train: Vec<Entity> = (0..GUNS).map(|_| put(&looks.car, paint, hidden)).collect();
        train.push(put(&looks.engine, paint, hidden));
        Gang { train, guns: std::array::from_fn(|_| [put(&looks.turret, paint, hidden), put(&looks.barrels, paint, hidden)]), aims: [0.0; GUNS], spin: [0.0; GUNS] }
    }
}

/// Where the guns are just now. The train comes from behind when the stage begins, and never quite keeps its place.
fn muzzle(stage: &Stage, rules: &Rules, gun: usize) -> Vec3 {
    let since = rules.coop.as_ref().map_or(9.0, |c| (rules.now - c.since) as f32 / 1000.0);
    let behind = 46.0 * (1.0 - (since / 4.5).clamp(0.0, 1.0)).powi(2);
    let sway = 0.5 * (stage.clock * 0.31).sin();
    stage.place(Vec2::new(FIRST + CAR * gun as f32 - behind + sway, rules.height as f32 - 1.0 + TRACK)) + Vec3::Y * (LOW + HIGH + 0.02 * (stage.clock * 19.0 + gun as f32).sin())
}
fn nearest_gun(stage: &Stage, rules: &Rules, x: f32) -> usize {
    (0..GUNS).min_by(|a, b| (muzzle(stage, rules, *a).x - x).abs().total_cmp(&(muzzle(stage, rules, *b).x - x).abs())).unwrap_or(0)
}

pub fn follow(gang: &mut Gang, stage: &mut Stage, fx: &mut Fx, rules: &Rules, to: &mut impl FnMut(Entity, Transform)) {
    let dt = stage.dt;
    // What each of them is about to fire at.
    let mut aims: [Option<(Vec3, bool)>; GUNS] = [None; GUNS];
    for s in rules.strikes.iter().filter(|s| s.kind == StrikeKind::Volley && rules.now < s.ends() + 120) {
        let at = stage.place(Vec2::new((s.area.from.x + s.area.to.x) as f32 / 2.0, s.area.to.y as f32 - 2.0));
        let gun = nearest_gun(stage, rules, at.x);
        if aims[gun].is_none() {
            aims[gun] = Some((at, rules.now >= s.at - 60));
        }
    }
    for gun in 0..GUNS {
        let at = muzzle(stage, rules, gun);
        let car = at - Vec3::Y * HIGH;
        to(gang.train[gun], Transform::from_translation(car));
        let wanted = aims[gun].map_or(0.35 * (stage.clock * 0.6 + gun as f32 * 2.1).sin(), |(aim, _)| f32::atan2(aim.x - at.x, aim.z - at.z));
        gang.aims[gun] += (wanted - gang.aims[gun]) * (1.0 - (-dt * 9.0).exp());
        let speed = match aims[gun] { Some((_, true)) => 34.0, Some(_) => 16.0, None => 0.0 };
        gang.spin[gun] += dt * speed;
        let turn = Quat::from_rotation_y(gang.aims[gun]);
        let is_firing = aims[gun].is_some_and(|(_, fires)| fires);
        let kick = if is_firing { 0.05 * (stage.clock * 90.0).sin() } else { 0.0 };
        to(gang.guns[gun][0], Transform::from_translation(at).with_rotation(turn));
        to(gang.guns[gun][1], Transform::from_translation(at + turn * v(0.0, 0.05, 0.80 + kick)).with_rotation(turn * Quat::from_rotation_x(0.16) * Quat::from_rotation_z(gang.spin[gun])));
        if is_firing && dt > 0.0 {
            let end = at + turn * v(0.0, -0.10, 2.05);
            fx.explosion(end, 0.20, dt, false);
            fx.puff(end, turn * v(0.0, 0.6, 1.4), 0.16, 0.8, 0.35);
            // Cases that fall out at the side.
            fx.spark(at + turn * v(0.4, 0.1, 0.6), turn * v(2.0, 2.2, 0.0), 0.7, 0.03, Vec3::new(7.0, 4.6, 1.2));
            stage.shine(end + Vec3::Y * 0.4, Vec3::new(1.0, 0.72, 0.34), 60_000.0);
        }
    }
    let last = muzzle(stage, rules, GUNS - 1) - Vec3::Y * HIGH + Vec3::X * CAR;
    to(gang.train[GUNS], Transform::from_translation(last));
    for _ in 0..usize::from(fx.chance.unit() < dt * 22.0) {
        let off = fx.chance.direction() * 0.3;
        fx.dust(last + v(1.9, 3.4, 0.0), v(-7.0, 2.2, 0.0) + off, 0.42, 2.4, 0.55, Vec3::splat(0.35));
    }
    stage.shine_little(last + v(0.0, 3.2, 2.6), Vec3::new(1.0, 0.45, 0.30), 26_000.0, 6.0);
}

/// Bullets across the train, and where they hit. They are much faster than anybody can see, so it is only streaks.
pub fn show_volley(stage: &mut Stage, fx: &mut Fx, rules: &Rules, strike: &Strike) {
    if stage.dt <= 0.0 || rules.now < strike.at || rules.now > strike.ends() + 60 {
        return;
    }
    let tiles = rules.tiles_of(strike);
    for x in strike.area.from.x..=strike.area.to.x {
        // As far as it gets in that column, so that nothing flies through a wall.
        let Some(end) = tiles.iter().filter(|p| p.x == x).min_by_key(|p| p.y) else { continue };
        let last = stage.middle(*end) + Vec3::Y * 0.35;
        let from = muzzle(stage, rules, nearest_gun(stage, rules, last.x));
        for _ in 0..2 {
            let on = from.lerp(last, fx.chance.range(0.1, 0.9));
            fx.spark(on, (last - from).normalize_or(Vec3::Z) * 34.0, 0.10, 0.050, Vec3::new(30.0, 20.0, 7.0));
        }
        if fx.chance.unit() < 0.6 {
            let off = fx.chance.direction() * v(0.3, 0.1, 0.3);
            fx.puff(last + off - Vec3::Y * 0.2, Vec3::Y * 1.2, 0.12, 0.5, 0.45);
            let away = fx.chance.direction() * 2.5;
            fx.spark(last + off, away + Vec3::Y * 2.0, 0.35, 0.022, EMBER);
        }
    }
    stage.thump(0.2);
}

/// Thrown in a high arc from the closest car, if it is `left` seconds until it goes off.
pub fn throw(stage: &mut Stage, fx: &mut Fx, rules: &Rules, strike: &Strike, left: f32) -> Transform {
    const FLIES: f32 = 1.05;
    let end = stage.middle(strike.area.from) + Vec3::Y * 0.22;
    let from = muzzle(stage, rules, nearest_gun(stage, rules, end.x));
    // It lies there for a moment before it goes off.
    let t = (1.0 - (left - 0.30) / FLIES).clamp(0.0, 1.0);
    let at = from.lerp(end, t) + Vec3::Y * 4.2 * (t * PI).sin();
    let is_there = left > 0.0 && left < FLIES + 0.30;
    let turn = if t < 1.0 { Quat::from_rotation_z(t * 13.0) * Quat::from_rotation_x(t * 5.0) } else { Quat::from_rotation_z(PI / 2.0) };
    if is_there && stage.dt > 0.0 {
        let tip = at + turn * v(0.05, 0.40, 0.0);
        let away = fx.chance.direction() * 1.2;
        fx.spark(tip, away, 0.3, 0.022, EMBER);
        fx.puff(tip, Vec3::Y * 0.4, 0.05, 0.6, 0.35);
        stage.shine_little(tip, Vec3::new(1.0, 0.6, 0.25), 3_500.0, 2.2);
    }
    Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(if is_there { 1.5 } else { 0.0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for (name, shape) in [("car", armoured_car()), ("engine", locomotive()), ("turret", turret()), ("barrels", barrels()), ("dynamite", dynamite())] {
            shape.check(name);
        }
    }
}
