//! The dinosaurs of the lost valley: raptors and spitters, and the tyrant that first comes after everybody and then
//! walks on the board itself. Its legs are bent so that its feet stay where it has put them.

use super::{
    creatures::{Limb, Parts},
    foes::Doing,
    fx::{EMBER, Fx},
    kit::{Kit, Metal, turn_to},
    models::{STILL, polar, v},
    shape::{Paint, Shape, lit, on_ball},
    stage::{Stage, solid, turn_between},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{Beast, Chase, Dir, Mood, NpcKind, TILE, World as Rules};
use std::f32::consts::{PI, TAU};

// --- Skin ----------------------------------------------------------------------------------------

/// What the skin of one of them looks like.
#[derive(Clone, Copy)]
pub struct Skin {
    pub back: Paint,
    pub belly: Paint,
    /// How many stripes there are to a tile, and how dark they are.
    pub stripes: f32,
    pub dark: f32,
}
const RAPTOR: Skin = Skin { back: Paint::Raptor, belly: Paint::Gullet, stripes: 9.0, dark: 0.62 };
const SPITTER: Skin = Skin { back: Paint::Spitter, belly: Paint::Gullet, stripes: 7.0, dark: 0.45 };
const TYRANT: Skin = Skin { back: Paint::Tyrant, belly: Paint::Gullet, stripes: 2.3, dark: 0.55 };

impl Skin {
    /// Light below, striped above, with scales in rows: so many around it, and so many along it.
    pub fn at(self, (u, t): (f32, f32), p: Vec3, n: Vec3, (across, along): (f32, f32)) -> (Paint, f32) {
        let row = (t * along).floor();
        let (x, y) = ((u * across + 0.5 * (row % 2.0)).fract() - 0.5, (t * along).fract() - 0.5);
        let scale = (1.0 - 2.6 * (x * x + y * y)).clamp(0.0, 1.0);
        if n.y < -0.38 {
            return (self.belly, (lit(0.45, 1.0, n) * (0.80 + 0.20 * scale)).clamp(0.0, 1.0));
        }
        let wave = ((p.z * self.stripes + 0.35 * (p.y * self.stripes * 1.3).sin()) * TAU / 2.0).sin();
        let striped = if wave > 0.35 && n.y > -0.12 { 1.0 - self.dark } else { 1.0 };
        (self.back, (lit(0.16, 1.0, n) * (0.62 + 0.38 * scale) * striped).clamp(0.0, 1.0))
    }
}

/// A path through all of these, without corners.
pub fn flow(path: &[(Vec3, f32)], steps: usize) -> Vec<(Vec3, f32)> {
    let at = |k: isize| path[k.clamp(0, path.len() as isize - 1) as usize];
    let mut all = vec![];
    for k in 0..path.len() as isize - 1 {
        let [a, b, c, d] = [at(k - 1), at(k), at(k + 1), at(k + 2)];
        for step in 0..steps {
            let t = step as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            let weights = [-0.5 * t3 + t2 - 0.5 * t, 1.5 * t3 - 2.5 * t2 + 1.0, -1.5 * t3 + 2.0 * t2 + 0.5 * t, 0.5 * t3 - 0.5 * t2];
            let spot = a.0 * weights[0] + b.0 * weights[1] + c.0 * weights[2] + d.0 * weights[3];
            let wide = a.1 * weights[0] + b.1 * weights[1] + c.1 * weights[2] + d.1 * weights[3];
            all.push((spot, wide.max(0.0)));
        }
    }
    all.extend(path.last());
    all
}
fn even(_: f32, _: f32) -> f32 {
    1.0
}
fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
fn claw(s: &mut Shape, from: Vec3, along: Vec3, bend: Vec3, r: f32) {
    let path = [(from, r), (from + along * 0.45, r * 0.8), (from + along * 0.8 + bend * 0.5, r * 0.45), (from + along + bend, 0.0)];
    s.tube(&path, 7, even, |_, _, _, n| (Paint::Horn, lit(0.0, 0.75, n)));
}

// --- The small ones ------------------------------------------------------------------------------

/// Hips at the origin, and a chest in front of them.
fn trunk(skin: Skin, thick: f32) -> Shape {
    let mut s = Shape::default();
    let path = [(v(0.0, 0.01, -0.17), 0.0), (v(0.0, 0.01, -0.16), 0.085), (v(0.0, 0.0, -0.05), 0.135), (v(0.0, 0.0, 0.08), 0.145), (v(0.0, 0.05, 0.19), 0.120), (v(0.0, 0.14, 0.27), 0.088), (v(0.0, 0.25, 0.31), 0.078), (v(0.0, 0.30, 0.32), 0.0)];
    let path: Vec<(Vec3, f32)> = path.into_iter().map(|(p, r)| (p, r * thick)).collect();
    s.tube(&flow(&path, 5), 26, |a, _| 1.0 + 0.05 * (a * 2.0).cos(), |u, t, p, n| skin.at((u, t), p, n, (18.0, 26.0)));
    s
}
fn tail(skin: Skin, long: f32) -> Shape {
    let mut s = Shape::default();
    let path = [(v(0.0, 0.0, 0.06), 0.095), (v(0.0, 0.01, -long * 0.25), 0.072), (v(0.0, 0.04, -long * 0.55), 0.044), (v(0.0, 0.10, -long * 0.85), 0.020), (v(0.0, 0.14, -long), 0.0)];
    s.tube(&flow(&path, 7), 16, even, |u, t, p, n| skin.at((u, t), p, n, (12.0, 30.0)));
    s
}
/// Short, with three claws, and feathers if there is a paint for them.
fn arm(skin: Skin, side: f32, feathers: Option<Paint>) -> Shape {
    let mut s = Shape::default();
    let (elbow, wrist) = (v(side * 0.05, -0.12, -0.04), v(side * 0.03, -0.15, 0.10));
    s.tube(&flow(&[(v(0.0, 0.02, 0.0), 0.0), (v(0.0, 0.0, 0.0), 0.048), (elbow, 0.034), (wrist, 0.026), (wrist + v(0.0, 0.0, 0.03), 0.0)], 4), 9, even, |u, t, p, n| skin.at((u, t), p, n, (8.0, 10.0)));
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 0.022;
        claw(&mut s, wrist + v(x, 0.0, 0.015), v(x * 0.6, -0.01, 0.075), v(0.0, -0.045, 0.0), 0.014);
    }
    if let Some(paint) = feathers {
        for k in 0..9 {
            let t = k as f32 / 8.0;
            let from = elbow.lerp(wrist, t);
            s.leaf(from, v(side * 0.09, -0.03 - 0.03 * t, -0.15 - 0.05 * t), 0.050, v(side, 0.4, 0.0), if k % 2 == 0 { paint } else { Paint::Coal }, (0.3, 1.0));
        }
    }
    s
}
/// From the hip at the origin down to the toes, `high` below it.
fn leg(skin: Skin, side: f32, high: f32) -> Shape {
    let mut s = Shape::default();
    let (knee, ankle, toes) = (v(side * 0.02, -high * 0.42, 0.09), v(side * 0.02, -high * 0.70, -0.09), v(side * 0.02, -high + 0.035, 0.03));
    let hide = |u: f32, t: f32, p: Vec3, n: Vec3| skin.at((u, t), p, n, (12.0, 20.0));
    s.tube(&flow(&[(v(0.0, 0.09, 0.0), 0.0), (v(0.0, 0.05, 0.0), 0.075), (v(0.0, -0.06, 0.02), 0.098), (knee, 0.058), (knee.lerp(ankle, 0.35), 0.056), (ankle, 0.030), (toes, 0.028), (toes + v(0.0, -0.01, 0.03), 0.0)], 5), 14, even, hide);
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 0.045;
        let tip = toes + v(x * 1.3, -0.020, 0.13);
        s.tube(&[(toes, 0.024), (toes + v(x * 0.7, 0.008, 0.06), 0.024), (tip, 0.016), (tip + v(0.0, 0.0, 0.008), 0.0)], 7, even, |_, _, _, n| (skin.back, lit(0.1, 0.8, n)));
        claw(&mut s, tip, v(x * 0.2, 0.012, 0.05), v(0.0, -0.022, 0.0), 0.013);
    }
    // The one that everybody is afraid of.
    claw(&mut s, toes + v(-side * 0.042, 0.02, 0.03), v(-side * 0.01, 0.085, 0.035), v(0.0, 0.0, 0.055), 0.019);
    s
}
/// A narrow head with its neck at the origin: `long` in front of that, and `high`. Without its lower jaw.
fn skull(skin: Skin, long: f32, wide: f32, high: f32) -> Shape {
    let mut s = Shape::default();
    s.sheet(34, 22, |u, t| {
        let d = on_ball(u, t);
        let snout = d.z.max(0.0);
        let y = if d.y < 0.0 { d.y * 0.45 } else { d.y * (1.0 - 0.45 * snout) };
        v(d.x * wide * (1.0 - 0.50 * snout.powf(0.8)), y * high + high * 0.62, if d.z > 0.0 { d.z * long } else { d.z * long * 0.42 })
    }, |u, t, p, n| skin.at((u, t), p * 1.4, n, (18.0, 14.0)));
    // The jaw hangs a little.
    let mut jaw = Shape::default();
    jaw.sheet(20, 12, |u, t| {
        let d = on_ball(u, t);
        v(d.x * wide * 0.80 * (1.0 - 0.45 * d.z.max(0.0)), d.y * high * if d.y > 0.0 { 0.10 } else { 0.28 }, long * 0.42 + d.z * long * 0.46)
    }, |_, _, _, n| if n.y > 0.4 { (Paint::Maw, lit(0.3, 1.0, n)) } else { (skin.belly, lit(0.2, 1.0, n)) });
    s.add(&jaw, at(0.0, high * 0.20, 0.0).with_rotation(Quat::from_rotation_x(0.24)));
    for side in [-1.0, 1.0] {
        for k in 0..6 {
            let z = long * (0.38 + 0.10 * k as f32);
            let x = side * wide * (0.80 - 0.075 * k as f32);
            s.spike(v(x, high * 0.38, z), v(x * 0.96, high * 0.16, z + 0.006), 0.0135, Paint::Fang, (0.5, 1.0));
        }
        // A brow, an eye with a slit, and a nostril.
        let eye = v(side * wide * 0.80, high * 0.98, long * 0.20);
        s.ball(eye, v(0.034, 0.036, 0.040), STILL, 8, Paint::Amber, (0.75, 1.0));
        s.ball(eye + v(side * 0.017, 0.006, 0.010), v(0.022, 0.030, 0.011), STILL, 6, Paint::Hollow, (0.0, 0.1));
        s.tube(&[(eye + v(-side * 0.004, 0.030, -0.050), 0.010), (eye + v(side * 0.006, 0.044, 0.0), 0.020), (eye + v(-side * 0.014, 0.022, 0.055), 0.0)], 7, even, |_, _, _, n| (skin.back, lit(0.0, 0.55, n)));
        s.ball(v(side * wide * 0.36, high * 0.80, long * 0.90), v(0.010, 0.010, 0.016), STILL, 5, Paint::Hollow, (0.0, 0.2));
    }
    s
}

/// Quick, striped, and with a crest of feathers.
pub fn raptor() -> Parts {
    let mut body = trunk(RAPTOR, 1.0);
    for k in 0..14 {
        let t = k as f32 / 13.0;
        let from = v(0.0, 0.135 + 0.16 * t * t, -0.10 + 0.34 * t);
        for side in [-0.35, 0.35] {
            body.leaf(from, v(side * 0.08, 0.075, -0.075), 0.045, v(side, 1.0, 0.0), if k % 3 == 0 { Paint::Coal } else { Paint::Crimson }, (0.2, 1.0));
        }
    }
    let mut head = skull(RAPTOR, 0.31, 0.115, 0.125);
    for k in 0..13 {
        let a = (k as f32 / 12.0 - 0.5) * 2.0;
        head.leaf(v(a * 0.045, 0.165, -0.03), v(a * 0.13, 0.17 - 0.06 * a.abs(), -0.12), 0.052, v(a, 0.3, 1.0), if k % 2 == 0 { Paint::Crimson } else { Paint::Yellow }, (0.3, 1.0));
    }
    let mut back = tail(RAPTOR, 0.66);
    for k in 0..12 {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let z = -0.42 - 0.02 * k as f32;
        back.leaf(v(0.0, 0.075 - 0.3 * (z + 0.42), z), v(side * 0.10, 0.03, -0.10), 0.055, Vec3::Y, if k % 3 == 0 { Paint::Coal } else { Paint::Crimson }, (0.3, 1.0));
    }
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.50, -0.04)), (head, Limb::Head, at(0.0, 0.70, 0.25)), (back, Limb::Tail, at(0.0, 0.52, -0.18))];
    for side in [-1.0, 1.0] {
        parts.push((arm(RAPTOR, side, Some(Paint::Crimson)), Limb::Arm(side), at(side * 0.100, 0.54, 0.13)));
        parts.push((leg(RAPTOR, side, 0.48), Limb::Leg(side), at(side * 0.105, 0.48, -0.05)));
    }
    parts
}
/// What it spits is worse than its bite. The frill around its neck opens before that.
pub fn spitter() -> Parts {
    let mut head = skull(SPITTER, 0.27, 0.120, 0.130);
    for side in [-1.0, 1.0] {
        // Two thin combs.
        let comb = [v(side * 0.045, 0.13, -0.05), v(side * 0.065, 0.27, -0.06), v(side * 0.060, 0.28, 0.05), v(side * 0.040, 0.16, 0.16)];
        head.flat(&comb, Paint::Frill, 0.95);
        let other: Vec<Vec3> = comb.iter().rev().copied().collect();
        head.flat(&other, Paint::Frill, 0.65);
    }
    let mut parts = vec![
        (trunk(SPITTER, 1.14), Limb::Body, at(0.0, 0.50, -0.04)),
        (head, Limb::Head, at(0.0, 0.72, 0.25)),
        (frill(), Limb::Frill, at(0.0, 0.76, 0.22)),
        (tail(SPITTER, 0.58), Limb::Tail, at(0.0, 0.52, -0.18)),
    ];
    for side in [-1.0, 1.0] {
        parts.push((arm(SPITTER, side, None), Limb::Arm(side), at(side * 0.115, 0.54, 0.14)));
        parts.push((leg(SPITTER, side, 0.48), Limb::Leg(side), at(side * 0.115, 0.48, -0.05)));
    }
    parts
}
/// Wide open, around the origin, and seen from the front.
fn frill() -> Shape {
    let mut s = Shape::default();
    for is_back in [false, true] {
        s.sheet(48, 5, |u, t| {
            let a = if is_back { 1.0 - u } else { u } * TAU;
            let a = if u >= 1.0 || u <= 0.0 { 0.0 } else { a };
            // It has ribs, and hangs a little between them.
            let rib = (a * 6.0).cos().abs();
            let r = 0.07 + (0.30 + 0.035 * rib) * t;
            v(a.sin() * r, a.cos() * r * 0.95, -0.03 - 0.10 * t + 0.015 * rib * t - if is_back { 0.006 } else { 0.0 })
        }, |u, t, _, _| {
            let rib = (u * TAU * 6.0).cos().abs();
            if t > 0.80 { (Paint::Coal, 0.4) } else { (Paint::Frill, if is_back { 0.25 } else { 0.35 + 0.55 * t + 0.15 * rib * rib }) }
        });
    }
    s
}

/// How far a part of one of them is from its home. `hop` is how far it is through a leap, or 0.
pub fn pose(kind: NpcKind, limb: Limb, home: Transform, d: &Doing) -> Transform {
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    let Doing { swing, moving, t, hurt, strike, aims, recoil, hop, .. } = *d;
    let still = 1.0 - moving;
    let snap = (strike * PI).sin();
    // Down on its legs before it leaps, and stretched out in the air.
    let crouch = if kind == NpcKind::Raptor { aims } else { 0.0 };
    let air = (hop * PI).sin();
    let rears = if kind == NpcKind::Spitter { aims } else { 0.0 };
    let bend = 0.06 + 0.10 * moving + 0.28 * snap + 0.20 * crouch - 0.55 * air - 0.35 * rears + 0.30 * recoil - 0.3 * hurt;
    let turn = match limb {
        Limb::Body => x(bend) * y(swing * 0.10) * z(swing * 0.05),
        Limb::Head => x(0.10 + 0.05 * (t * 2.1).sin() + 0.35 * snap - 0.25 * crouch - 0.30 * air - 0.25 * rears + 0.35 * recoil - 0.4 * hurt) * y(0.45 * ((t * 0.9).sin() + 0.4 * (t * 3.7).sin()) * still * (1.0 - aims)),
        Limb::Frill => x(-0.15 * rears + 0.2 * recoil),
        Limb::Tail => x(0.14 * (t * 1.7).sin() + 0.30 * crouch + 0.25 * air) * y(0.30 * (t * 2.9).sin() - swing * 0.25),
        Limb::Arm(s) => x(-0.25 - 1.25 * air - 0.9 * snap + 0.08 * (t * 3.0 + s).sin()) * z(s * (0.10 + 0.5 * air)),
        Limb::Leg(s) => x(swing * s * 0.85 * (1.0 - air) - 1.05 * air),
    };
    let mut to = home.with_rotation(turn);
    to.translation.y -= 0.12 * crouch * f32::from(u8::from(!matches!(limb, Limb::Leg(_))));
    if matches!(limb, Limb::Head | Limb::Arm(_) | Limb::Frill) {
        to.translation += v(0.0, -0.20 * bend, 0.20 * bend.min(0.0) + 0.06 * bend.max(0.0));
    }
    if limb == Limb::Frill {
        // Folded back against the neck, and trembling while it is open.
        let open = rears.max(recoil).max(0.6 * hurt);
        to.scale = v(0.28 + 0.92 * open, 0.28 + 0.92 * open, 1.0 + 0.8 * (1.0 - open)) * (1.0 + 0.05 * open * (t * 41.0).sin());
    }
    if let Limb::Leg(_) = limb {
        to.scale.y = 1.0 - 0.22 * crouch;
        to.translation.y -= 0.10 * crouch;
    }
    to
}

// --- The tyrant ----------------------------------------------------------------------------------

/// Where its hips are, and what hangs on them, as long as nothing is moved.
const HIPS: Vec3 = Vec3::new(0.0, 1.95, -0.55);
const NAPE: Vec3 = Vec3::new(0.0, 0.52, 1.72);
const RUMP: Vec3 = Vec3::new(0.0, 0.05, -0.42);
const SHOULDER: Vec3 = Vec3::new(0.42, -0.20, 1.24);
const HIP_WIDTH: f32 = 0.47;
const THIGH: f32 = 0.98;
const SHIN: f32 = 0.90;
/// How high its ankle is while it stands.
const ANKLE: f32 = 0.52;
/// The tail in so many pieces of this length.
const VERTEBRAE: usize = 6;
const BONE: f32 = 0.56;

fn tail_width(t: f32) -> f32 {
    0.47 * (1.0 - t).powf(0.9) + 0.02
}

fn chest() -> Shape {
    let mut s = Shape::default();
    let path = [
        (v(0.0, 0.06, -0.62), 0.0), (v(0.0, 0.05, -0.58), 0.40), (v(0.0, 0.02, -0.15), 0.60), (v(0.0, -0.06, 0.40), 0.74), (v(0.0, -0.04, 0.90), 0.71),
        (v(0.0, 0.13, 1.30), 0.56), (v(0.0, 0.34, 1.58), 0.46), (v(0.0, 0.52, 1.78), 0.42), (v(0.0, 0.62, 1.90), 0.0),
    ];
    s.tube(&flow(&path, 12), 72, |a, t| 1.0 + 0.05 * (a * 2.0).cos() + 0.010 * (a * 23.0 + t * 60.0).sin(), |u, t, p, n| TYRANT.at((u, t), p, n, (44.0, 60.0)));
    // Plates along its back, in two rows.
    for k in 0..22 {
        let t = k as f32 / 21.0;
        let z = -0.50 + 2.15 * t;
        let y = 0.62 + 0.10 * (t * PI).sin() + 0.36 * (t - 0.55).max(0.0);
        for side in [-1.0, 1.0] {
            s.crystal(v(side * 0.07, y - 0.08, z), v(side * 0.12, y + 0.13, z - 0.10), 0.065, Paint::Tyrant, (0.0, 0.5));
        }
    }
    s
}
/// From its nape at the origin to its nose. The lower jaw is another part.
fn head() -> Shape {
    let mut s = Shape::default();
    s.sheet(100, 64, |u, t| {
        let d = on_ball(u, t);
        let snout = d.z.max(0.0);
        // Wide behind its eyes, and deep in front of them.
        let wide = 0.44 * (1.0 - 0.42 * snout.powf(0.7)) * (1.0 + 0.08 * (1.0 - ((d.z - 0.05) / 0.25).powi(2)).max(0.0));
        let y = if d.y < 0.0 { d.y * 0.22 } else { d.y * (0.60 - 0.20 * snout) };
        v(d.x.signum() * d.x.abs().powf(0.75) * wide, y + 0.06, if d.z > 0.0 { d.z * 1.42 } else { d.z * 0.52 })
    }, |u, t, p, n| TYRANT.at((u, t), p * v(1.0, 1.0, 1.6), n, (40.0, 30.0)));
    for side in [-1.0, 1.0] {
        // Ridges over its eyes, that go on to the nose.
        s.tube(&flow(&[(v(side * 0.24, 0.52, -0.16), 0.03), (v(side * 0.33, 0.55, 0.12), 0.13), (v(side * 0.29, 0.50, 0.40), 0.10), (v(side * 0.18, 0.44, 0.85), 0.055), (v(side * 0.12, 0.38, 1.20), 0.0)], 7), 12, |a, t| 1.0 + 0.10 * (t * 70.0 + a * 3.0).sin(), |_, _, _, n| (Paint::Tyrant, lit(0.05, 0.75, n)));
        s.ball(v(side * 0.365, 0.38, 0.26), v(0.09, 0.10, 0.13), STILL, 10, Paint::Hollow, (0.1, 0.5));
        s.ball(v(side * 0.12, 0.33, 1.34), v(0.05, 0.045, 0.07), STILL, 8, Paint::Hollow, (0.0, 0.4));
        // An old scar over one of its cheeks.
        if side > 0.0 {
            for k in 0..3 {
                let from = v(0.44, 0.30 - 0.07 * k as f32, -0.02 + 0.05 * k as f32);
                s.tube(&[(from, 0.0), (from + v(0.015, -0.05, 0.14), 0.020), (from + v(-0.03, -0.10, 0.30), 0.0)], 6, even, |_, _, _, n| (Paint::Flesh, lit(0.3, 0.8, n)));
            }
        }
        for k in 0..13 {
            let z = 0.16 + 0.098 * k as f32;
            let x = side * 0.40 * (1.0 - 0.42 * (z / 1.42).powf(1.1));
            let long = [0.17, 0.25, 0.20][k % 3] * if k > 10 { 0.75 } else { 1.0 };
            s.spike(v(x, -0.03, z), v(x * 0.97, -0.04 - long, z - 0.03), 0.040, Paint::Fang, (0.30, 1.0));
        }
    }
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 0.09;
        s.spike(v(x, -0.02, 1.38), v(x, -0.17, 1.37), 0.030, Paint::Fang, (0.30, 1.0));
    }
    s.ball(v(0.0, -0.03, 0.55), v(0.30, 0.05, 0.72), STILL, 10, Paint::Maw, (0.2, 0.9));
    s
}
/// Hinged at the origin.
fn jaw() -> Shape {
    let mut s = Shape::default();
    s.sheet(64, 30, |u, t| {
        let d = on_ball(u, t);
        v(d.x.signum() * d.x.abs().powf(0.8) * 0.37 * (1.0 - 0.42 * d.z.max(0.0)), d.y * if d.y > 0.0 { 0.06 } else { 0.24 } - 0.08, 0.56 + d.z * 0.78)
    }, |u, t, p, n| if p.y > -0.06 { (Paint::Maw, lit(0.2, 0.9, n)) } else { TYRANT.at((u, t), p, n, (26.0, 16.0)) });
    s.tube(&flow(&[(v(0.0, -0.02, 0.05), 0.0), (v(0.0, 0.01, 0.20), 0.13), (v(0.0, 0.05, 0.65), 0.12), (v(0.0, 0.04, 1.00), 0.07), (v(0.0, 0.08, 1.12), 0.0)], 5), 12, |a, _| 1.0 - 0.45 * a.sin().abs(), |_, _, _, n| (Paint::Berry, lit(0.2, 1.0, n)));
    for side in [-1.0, 1.0] {
        for k in 0..11 {
            let z = 0.22 + 0.100 * k as f32;
            let x = side * 0.335 * (1.0 - 0.42 * ((z - 0.1) / 1.25).powf(1.2));
            s.spike(v(x, -0.05, z), v(x * 0.98, 0.08 + [0.02, 0.07, 0.04][k % 3], z - 0.02), 0.034, Paint::Fang, (0.35, 1.0));
        }
    }
    s
}
fn eyes() -> [Shape; 2] {
    let mut all = [Shape::default(), Shape::default()];
    for side in [-1.0, 1.0] {
        let eye = v(side * 0.395, 0.415, 0.27);
        all[0].ball(eye, v(0.072, 0.078, 0.092), STILL, 10, Paint::Mould, (1.0, 1.0));
        all[1].ball(eye + v(side * 0.030, 0.010, 0.010), v(0.052, 0.070, 0.022), STILL, 8, Paint::Hollow, (0.0, 0.1));
    }
    all
}
/// One piece of its tail, which goes along −z from the origin.
fn vertebra(k: usize) -> Shape {
    let mut s = Shape::default();
    let width = |t: f32| tail_width(((k as f32 + t) / VERTEBRAE as f32).min(1.0));
    let is_last = k + 1 == VERTEBRAE;
    let mut path = vec![(v(0.0, 0.0, 0.16), 0.0), (v(0.0, 0.0, 0.12), width(0.0) * 0.85)];
    path.extend((0..=8).map(|j| j as f32 / 8.0).map(|t| (v(0.0, 0.0, -BONE * t), width(t))));
    path.push((v(0.0, 0.0, -BONE - if is_last { 0.25 } else { 0.10 }), 0.0));
    s.tube(&path, 40, even, |u, t, p, n| TYRANT.at((u, t), p - Vec3::Z * (k as f32 * BONE), n, (30.0 - 3.0 * k as f32, 11.0)));
    for j in 0..5 {
        let t = (j as f32 + 0.5) / 5.0;
        let r = width(t);
        s.crystal(v(0.0, r * 0.80, -BONE * t), v(0.0, r + 0.04 + 0.18 * r, -BONE * t - 0.06), 0.03 + 0.07 * r, Paint::Tyrant, (0.0, 0.5));
    }
    s
}
fn small_arm(side: f32) -> Shape {
    let mut s = Shape::default();
    let (elbow, wrist) = (v(side * 0.08, -0.26, -0.05), v(side * 0.02, -0.38, 0.20));
    s.tube(&flow(&[(v(0.0, 0.08, 0.0), 0.0), (v(0.0, 0.0, 0.0), 0.15), (elbow, 0.090), (wrist, 0.060), (wrist + v(0.0, -0.02, 0.06), 0.0)], 5), 16, even, |u, t, p, n| TYRANT.at((u, t), p, n, (14.0, 14.0)));
    for x in [-0.045, 0.045] {
        claw(&mut s, wrist + v(x, 0.0, 0.03), v(x * 0.4, -0.04, 0.13), v(0.0, -0.09, 0.0), 0.034);
    }
    s
}
/// Down from the hip at the origin.
fn thigh() -> Shape {
    let mut s = Shape::default();
    let path = [(v(0.0, 0.42, -0.02), 0.0), (v(0.0, 0.36, -0.02), 0.26), (v(0.0, 0.05, 0.0), 0.44), (v(0.0, -0.35, 0.04), 0.40), (v(0.0, -0.75, 0.03), 0.27), (v(0.0, -THIGH, 0.0), 0.215), (v(0.0, -THIGH - 0.17, 0.0), 0.0)];
    s.tube(&flow(&path, 8), 44, |a, _| 1.0 + 0.10 * (a * 2.0 + PI).cos(), |u, t, p, n| TYRANT.at((u, t), v(p.x, p.y, p.z + p.y * 0.6), n, (30.0, 32.0)));
    s
}
fn shin() -> Shape {
    let mut s = Shape::default();
    let path = [(v(0.0, 0.18, 0.0), 0.0), (v(0.0, 0.10, 0.0), 0.18), (v(0.0, -0.18, -0.05), 0.24), (v(0.0, -0.55, -0.02), 0.155), (v(0.0, -SHIN, 0.0), 0.125), (v(0.0, -SHIN - 0.10, 0.0), 0.0)];
    s.tube(&flow(&path, 7), 32, even, |u, t, p, n| TYRANT.at((u, t), v(p.x, p.y, p.z + p.y * 0.6), n, (22.0, 26.0)));
    s
}
/// From the ankle at the origin to three toes on the ground.
fn foot() -> Shape {
    let mut s = Shape::default();
    let ball = v(0.0, -ANKLE + 0.13, 0.24);
    let hide = |u: f32, t: f32, p: Vec3, n: Vec3| TYRANT.at((u, t), p, n, (16.0, 14.0));
    s.tube(&flow(&[(v(0.0, 0.12, -0.03), 0.0), (v(0.0, 0.05, -0.02), 0.13), (v(0.0, -0.18, 0.08), 0.130), (ball, 0.155), (ball + v(0.0, -0.02, 0.12), 0.0)], 6), 24, even, hide);
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 0.30;
        let (knuckle, tip) = (ball + v(x * 0.6, 0.0, 0.17), ball + v(x * 1.15, -0.055, 0.40 - 0.05 * x.abs()));
        s.tube(&flow(&[(ball + v(x * 0.15, 0.0, -0.03), 0.10), (knuckle, 0.115), (tip, 0.075), (tip + v(0.0, 0.0, 0.05), 0.0)], 5), 16, even, hide);
        claw(&mut s, tip + v(0.0, 0.015, 0.0), v(x * 0.20, 0.02, 0.20), v(0.0, -0.10, 0.0), 0.058);
    }
    claw(&mut s, ball + v(0.10, 0.10, -0.10), v(0.02, -0.04, -0.12), v(0.0, -0.08, 0.0), 0.045);
    s
}

pub struct Looks {
    chest: Handle<Mesh>,
    head: Handle<Mesh>,
    jaw: Handle<Mesh>,
    eyes: [Handle<Mesh>; 2],
    tail: [Handle<Mesh>; VERTEBRAE],
    arms: [Handle<Mesh>; 2],
    thigh: Handle<Mesh>,
    shin: Handle<Mesh>,
    foot: Handle<Mesh>,
    amber: Metal,
}
impl Looks {
    pub fn new(mesh: &mut impl FnMut(Shape) -> Handle<Mesh>, glow: &mut impl FnMut([f32; 3], f32, f32) -> Metal) -> Self {
        Looks {
            chest: mesh(chest()),
            head: mesh(head()),
            jaw: mesh(jaw()),
            eyes: eyes().map(&mut *mesh),
            tail: std::array::from_fn(|k| mesh(vertebra(k))),
            arms: [-1.0, 1.0].map(|side| mesh(small_arm(side))),
            thigh: mesh(thigh()),
            shin: mesh(shin()),
            foot: mesh(foot()),
            amber: glow([1.0, 0.55, 0.04], 0.5, 260.0),
        }
    }
}

#[derive(Component, Clone, Copy)]
pub enum Part {
    Chest,
    Head,
    Jaw,
    Tail(usize),
    Arm(f32),
    Thigh(f32),
    Shin(f32),
    Foot(f32),
}

/// What it does, from one frame to the next.
#[derive(Default)]
pub struct Tyrant {
    spot: Option<Vec2>,
    yaw: f32,
    /// How far it is through a step, how wide its steps are, and which of its feet were in the air.
    walk: f32,
    stride: f32,
    was_up: [bool; 2],
    bow: f32,
    nod: f32,
    look: f32,
    jaw: f32,
    /// How low it stands, and how far it has fallen over.
    low: f32,
    falls: f32,
    has_fallen: bool,
}
/// Where all of that is going.
struct Aim {
    spot: Vec2,
    facing: Dir,
    size: f32,
    bow: f32,
    nod: f32,
    /// Somebody on the board that it looks at.
    prey: Option<Vec2>,
    jaw: f32,
    low: f32,
    falls: f32,
    /// How quickly it does what it is about to do.
    speed: f32,
    /// Scratches the ground with one foot.
    scratches: bool,
    dt: f32,
    t: f32,
}

/// The knee and the ankle of a leg between its hip and where the ankle should be: how far both bones are turned.
fn bend(hip: Vec2, ankle: Vec2) -> (f32, f32) {
    // Both as (up, ahead).
    let away = ankle - hip;
    let far = away.length().clamp(0.2, THIGH + SHIN - 0.01);
    let whole = (-away.y).atan2(-away.x);
    let at_hip = ((THIGH * THIGH + far * far - SHIN * SHIN) / (2.0 * THIGH * far)).clamp(-1.0, 1.0).acos();
    let first = whole - at_hip;
    let knee = hip - vec2(first.cos(), first.sin()) * THIGH;
    let rest = ankle - knee;
    (first, (-rest.y).atan2(-rest.x))
}

fn spawn(commands: &mut Commands, kit: &Kit, root: Entity) -> Tyrant {
    let (looks, paint) = (&kit.ideas.perils.tyrant, &kit.ideas.painted);
    let mut put = |part: Part, mesh: &Handle<Mesh>| commands.spawn((part, solid(mesh, paint, Transform::from_scale(Vec3::ZERO)), ChildOf(root))).id();
    put(Part::Chest, &looks.chest);
    (0..VERTEBRAE).for_each(|k| _ = put(Part::Tail(k), &looks.tail[k]));
    for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
        put(Part::Arm(side), &looks.arms[k]);
        put(Part::Thigh(side), &looks.thigh);
        put(Part::Shin(side), &looks.shin);
        put(Part::Foot(side), &looks.foot);
    }
    let head = put(Part::Head, &looks.head);
    commands.entity(head).with_children(|h| {
        h.spawn((Part::Jaw, solid(&looks.jaw, paint, Transform::default())));
        h.spawn((solid(&looks.eyes[0], &looks.amber, Transform::default()), NotShadowCaster));
        h.spawn((solid(&looks.eyes[1], paint, Transform::default()), NotShadowCaster));
    });
    Tyrant::default()
}

/// How much larger it is while it is after everybody than when it walks on the board.
const HUGE: f32 = 2.05;
const LARGE: f32 = 1.06;
/// How far its teeth are from its middle when its head is down, at its usual size.
const REACH: f32 = 2.35;

/// 1 at `middle`, and less and less for `wide` to both sides.
fn swell(t: f32, middle: f32, wide: f32) -> f32 {
    (1.0 - ((t - middle) / wide).powi(2)).max(0.0)
}

/// It fills the canyon from side to side, and its head goes to whoever is closest.
fn chases(rules: &Rules, chase: &Chase, stage: &Stage) -> Aim {
    let is_held = rules.are_foes_held();
    let now = rules.now;
    let front = Vec2::new(chase.reach(), (rules.height - 1) as f32 / 2.0);
    let people = rules.players.iter().filter(|p| p.is_alive()).map(|p| Vec2::new(p.pos.x as f32, p.pos.y as f32));
    let prey = people.min_by(|a, b| a.distance(front).total_cmp(&b.distance(front)));
    let held = chase.is_held(now);
    let snap = swell((now - chase.bit_at) as f32 / 1000.0, 0.12, 0.30);
    // It roars when something holds it up, and now and then anyway.
    let roar = if held { 1.0 } else { swell((stage.clock * 0.13).fract() * 7.7, 1.0, 1.0) };
    let row = prey.map_or(front.y, |p| p.y.clamp(front.y - 1.6, front.y + 1.6));
    Aim {
        spot: Vec2::new(front.x - REACH * HUGE + 1.2 * snap - if held { 0.5 } else { 0.0 }, row),
        facing: Dir::Right,
        size: HUGE,
        bow: if held { -0.22 } else { 0.24 + 0.12 * snap },
        nod: if held { -0.30 } else { 0.18 - 0.30 * roar + 0.35 * snap },
        prey,
        jaw: (0.10 + 0.75 * roar).max(0.9 * swell((now - chase.bit_at) as f32 / 1000.0, 0.02, 0.14)),
        low: 0.12,
        falls: 0.0,
        speed: 5.0,
        scratches: false,
        dt: if is_held { 0.0 } else { stage.dt },
        t: if is_held { stage.foes_clock } else { stage.clock },
    }
}

fn walks(rules: &Rules, beast: &Beast, stage: &Stage) -> Aim {
    let is_held = rules.are_foes_held();
    let now = rules.now;
    let (since, left) = ((now - beast.since) as f32 / 1000.0, (beast.until - now) as f32 / 1000.0);
    let offset = Vec2::new(beast.offset.x as f32, beast.offset.y as f32) / TILE as f32;
    let spot = Vec2::new(beast.pos.x as f32, beast.pos.y as f32) + offset;
    let people = rules.players.iter().filter(|p| p.is_alive()).map(|p| Vec2::new(p.pos.x as f32, p.pos.y as f32));
    let prey = people.min_by(|a, b| a.distance(spot).total_cmp(&b.distance(spot)));
    let t = if is_held { stage.foes_clock } else { stage.clock };
    let pain = (1.0 - (now - beast.hurt_at) as f32 / 500.0).clamp(0.0, 1.0);
    let mut aim = Aim { spot, facing: beast.facing, size: LARGE, bow: 0.02, nod: 0.12 + 0.05 * (t * 1.3).sin(), prey, jaw: 0.08 + 0.05 * (t * 1.9).sin(), low: 0.05, falls: 0.0, speed: 7.0, scratches: false, dt: if is_held { 0.0 } else { stage.dt }, t };
    match beast.mood {
        Mood::Wakes => {
            // Gets up, and roars at everybody.
            let roar = swell(since, 1.75, 0.95);
            (aim.low, aim.bow, aim.nod, aim.jaw) = (0.75 * (1.0 - since / 1.0).clamp(0.0, 1.0), 0.25 - 0.50 * roar, 0.30 - 0.65 * roar, 0.06 + 0.85 * roar);
        }
        Mood::Walks => {}
        Mood::Bites => {
            // Up and back, and down on them.
            let warns = boomboom_rules::StrikeKind::Bite.warns() as f32 / 1000.0;
            let back = (since / (warns * 0.75)).clamp(0.0, 1.0);
            if since < warns * 0.86 {
                (aim.bow, aim.nod, aim.jaw) = (-0.34 * back, -0.30 * back, 0.75 * back);
            } else {
                (aim.bow, aim.nod, aim.low, aim.speed) = (0.52, 0.42, 0.38, 26.0);
                aim.jaw = if left > 0.33 { 0.75 } else { 0.0 };
            }
        }
        Mood::Aims => (aim.bow, aim.nod, aim.low, aim.jaw, aim.scratches) = (0.32, 0.02, 0.32, 0.22 + 0.10 * (t * 15.0).sin(), true),
        Mood::Charges => (aim.bow, aim.nod, aim.low, aim.jaw, aim.speed) = (0.40, 0.05, 0.26, 0.42, 12.0),
        Mood::Dazed => {
            // Its head goes around, much lower than it should be.
            let is_done = left < 0.5;
            (aim.bow, aim.nod, aim.low, aim.jaw) = if is_done { (0.0, 0.0, 0.1, 0.3) } else { (0.44 + 0.05 * (t * 2.6).cos(), 0.40 + 0.10 * (t * 2.6).sin(), 0.55, 0.35) };
            aim.prey = None;
        }
    }
    if pain > 0.0 && beast.mood != Mood::Dazed {
        (aim.nod, aim.jaw) = (aim.nod - 0.35 * pain, aim.jaw.max(0.7 * pain));
    }
    if let Some(won) = rules.coop.as_ref().and_then(|c| c.outcome).filter(|o| o.is_won) {
        let s = (now - won.at) as f32 / 1000.0;
        let roar = swell(s, 0.7, 0.8);
        (aim.bow, aim.nod, aim.jaw, aim.prey) = (-0.40 * roar, -0.55 * roar, 0.25 + 0.7 * roar, None);
        (aim.falls, aim.low) = (((s - 1.4) / 0.75).clamp(0.0, 1.0).powi(2), 0.1);
    }
    aim
}

#[allow(clippy::too_many_arguments)]
pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    kit: Res<Kit>,
    mut known: Local<(Option<Entity>, Option<Tyrant>)>,
    mut parts: Query<(&Part, &mut Transform)>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    if known.0 != Some(root) {
        *known = (Some(root), None);
    }
    let Some(coop) = &rules.coop else { return };
    let aim = match (&coop.chase, &coop.beast) {
        (Some(chase), _) => chases(rules, chase, &stage),
        (_, Some(beast)) => walks(rules, beast, &stage),
        _ => return,
    };
    let tyrant = known.1.get_or_insert_with(|| spawn(&mut commands, &kit, root));
    move_on(tyrant, &aim, &mut stage, &mut fx);
    show(tyrant, &aim, &stage, &mut parts);
    around(tyrant, &aim, rules, &mut stage, &mut fx);
}

fn move_on(b: &mut Tyrant, aim: &Aim, stage: &mut Stage, fx: &mut Fx) {
    let dt = aim.dt;
    let before = b.spot.unwrap_or(aim.spot);
    if b.spot.is_none() {
        b.yaw = turn_to(aim.facing);
    }
    // After a swerve it does not slide.
    let glide = if aim.size > 1.5 { 1.0 - (-dt * 4.0).exp() } else { 1.0 };
    let spot = if b.spot.is_none() { aim.spot } else { before.lerp(aim.spot, glide) };
    b.spot = Some(spot);
    let went = before.distance(spot).min(1.0);
    let speed = if dt > 0.0 { went / dt } else { 0.0 };
    let ease = |from: &mut f32, to: f32, speed: f32| *from += (to - *from) * (1.0 - (-dt * speed).exp());
    let stride = (speed / aim.size * 0.75).clamp(0.0, 1.0);
    ease(&mut b.stride, stride.max(if stride > 0.03 { 0.55 } else { 0.0 }), 6.0);
    b.walk += went * PI / (1.55 * aim.size * b.stride.max(0.45));
    b.yaw += turn_between(b.yaw, turn_to(aim.facing)) * (1.0 - (-dt * 7.0).exp());
    ease(&mut b.bow, aim.bow, aim.speed);
    ease(&mut b.nod, aim.nod, aim.speed);
    ease(&mut b.jaw, aim.jaw, 16.0);
    ease(&mut b.low, aim.low, aim.speed);
    let look = aim.prey.map_or(0.25 * (aim.t * 2.6).sin(), |prey| {
        let way = prey - spot;
        turn_between(b.yaw, way.x.atan2(-way.y)).clamp(-0.65, 0.65)
    });
    ease(&mut b.look, look, 3.5);
    b.falls = aim.falls;
    // A foot comes down.
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let is_up = step(b, side).1 > 0.04;
        if b.was_up[k] && !is_up && b.stride > 0.2 {
            let at = stage.place(spot) + Quat::from_rotation_y(b.yaw) * v(side * HIP_WIDTH, 0.05, 0.35) * aim.size;
            for _ in 0..(8.0 * aim.size) as usize {
                let away = fx.chance.direction() * v(1.0, 0.12, 1.0);
                fx.dust(at + away * 0.25 * aim.size, away * 1.5 * aim.size + Vec3::Y * 0.2, 0.16 * aim.size, 0.9, 0.45, EARTH);
            }
            stage.thump(0.30 * aim.size);
        }
        b.was_up[k] = is_up;
    }
    if aim.falls >= 1.0 && !b.has_fallen {
        b.has_fallen = true;
        stage.thump(1.0);
        for _ in 0..90 {
            let away = fx.chance.direction() * v(1.0, 0.15, 1.0);
            fx.dust(stage.place(spot) + away * v(1.6, 0.4, 1.6), away * 3.6 + Vec3::Y * 0.5, 0.42, 1.8, 0.5, EARTH);
        }
    }
}

const EARTH: Vec3 = Vec3::new(0.70, 0.56, 0.42);

/// Where a foot is on its way, from -1 behind to 1 ahead, and how high.
fn step(b: &Tyrant, side: f32) -> (f32, f32) {
    let phase = b.walk + if side > 0.0 { PI } else { 0.0 };
    (-phase.cos() * b.stride, phase.sin().max(0.0) * b.stride)
}

fn show(b: &Tyrant, aim: &Aim, stage: &Stage, parts: &mut Query<(&Part, &mut Transform)>) {
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    let t = aim.t;
    let spot = b.spot.unwrap_or(aim.spot);
    let sway = b.walk.sin() * b.stride;
    // It falls onto its side, away from the viewer.
    let ground = Transform::from_translation(stage.place(spot) + Vec3::Y * 0.30 * b.falls * aim.size).with_rotation(y(b.yaw) * z(1.42 * b.falls)).with_scale(Vec3::splat(aim.size));
    let bob = 0.07 * (b.walk * 2.0).cos() * b.stride + 0.015 * (t * 1.5).sin();
    let hips = Transform::from_translation(HIPS + Vec3::Y * (bob - 0.85 * b.low) + Vec3::X * 0.06 * sway).with_rotation(z(-0.05 * sway) * x(b.bow));
    let chest = hips * Transform::from_scale(Vec3::splat(1.0 + 0.012 * (t * 1.5).sin()));
    let nape = chest * Transform::from_translation(NAPE).with_rotation(y(b.look) * x(b.nod - b.bow * 0.35) * z(0.05 * sway));
    // Each piece of the tail turns a little further than the one before.
    let mut bones = [Transform::IDENTITY; VERTEBRAE];
    let mut end = chest * Transform::from_translation(RUMP);
    for (k, bone) in bones.iter_mut().enumerate() {
        let wave = 0.10 * (t * 1.6 - k as f32 * 0.55).sin() + 0.13 * (b.walk - k as f32 * 0.6).sin() * b.stride;
        let level = if k == 0 { -b.bow * 0.7 } else { 0.0 };
        end = end * Transform::from_rotation(y(wave - b.look * 0.10) * x(level + 0.04 - 0.05 * (k as f32 - 2.0) + 0.03 * (t * 1.1 - k as f32 * 0.5).sin() + 0.10 * b.falls));
        *bone = end;
        end = end * Transform::from_xyz(0.0, 0.0, -BONE);
    }
    let leg = |side: f32| {
        let (ahead, up) = step(b, side);
        let scratch = if aim.scratches && side > 0.0 { (t * 9.0).sin() } else { 0.0 };
        let hip = hips.translation + v(side * HIP_WIDTH, -0.05, 0.0);
        let foot = v(side * (HIP_WIDTH + 0.05), ANKLE + 0.50 * up + 0.16 * scratch.max(0.0), HIPS.z - 0.05 + 0.10 * side * (1.0 - b.stride) + 0.80 * ahead + 0.30 * scratch);
        let (first, second) = bend(vec2(hip.y, hip.z), vec2(foot.y, foot.z));
        let upper = Transform::from_translation(hip).with_rotation(x(first));
        let lower = Transform::from_translation(upper * v(0.0, -THIGH, 0.0)).with_rotation(x(second));
        let end = Transform::from_translation(lower * v(0.0, -SHIN, 0.0)).with_rotation(x(0.95 * up + 0.4 * scratch.max(0.0)));
        [upper, lower, end]
    };
    let legs = [leg(-1.0), leg(1.0)];
    let of = |side: f32| usize::from(side > 0.0);
    for (part, mut place) in parts {
        *place = match *part {
            Part::Chest => ground * chest,
            Part::Head => ground * nape,
            Part::Jaw => Transform::from_xyz(0.0, -0.02, -0.04).with_rotation(x(b.jaw)),
            Part::Tail(k) => ground * bones[k],
            Part::Arm(side) => ground * chest * Transform::from_translation(SHOULDER * v(side, 1.0, 1.0)).with_rotation(x(-0.25 - 0.5 * b.jaw + 0.10 * (t * 2.3 + side).sin())),
            Part::Thigh(side) => ground * legs[of(side)][0],
            Part::Shin(side) => ground * legs[of(side)][1],
            Part::Foot(side) => ground * legs[of(side)][2],
        };
    }
}

/// Light on it, its breath, and what it kicks up.
fn around(b: &mut Tyrant, aim: &Aim, rules: &Rules, stage: &mut Stage, fx: &mut Fx) {
    let dt = aim.dt;
    let base = stage.place(b.spot.unwrap_or(aim.spot));
    let turn = Quat::from_rotation_y(b.yaw);
    let mouth = base + turn * v(0.0, 2.35 - 1.2 * b.bow, 2.35) * aim.size;
    stage.shine_little(base + v(0.6, 4.6, 3.4) * aim.size, Vec3::new(1.0, 0.88, 0.72), 9_000.0 * aim.size * aim.size, 5.5 * aim.size);
    if b.jaw > 0.45 && b.falls <= 0.0 && dt > 0.0 {
        // What a roar throws out.
        if fx.chance.unit() < dt * 30.0 {
            let off = fx.chance.direction() * 0.6;
            fx.puff(mouth, turn * Vec3::Z * 3.0 * aim.size + off, 0.10 * aim.size, 0.7, 0.22);
        }
        stage.thump(0.16 * aim.size);
    }
    let Some(coop) = &rules.coop else { return };
    if coop.chase.is_some() && dt > 0.0 && aim.bow > 0.0 {
        // All that was in its way.
        let front = aim.spot.x + REACH * aim.size;
        for _ in 0..usize::from(fx.chance.unit() < dt * 50.0) * 2 {
            let row = fx.chance.range(-0.5, rules.height as f32 - 0.5);
            let at = stage.place(Vec2::new(front - fx.chance.range(0.2, 2.5), row));
            let off = fx.chance.direction() * v(0.7, 0.3, 0.7);
            fx.dust(at + Vec3::Y * 0.1, v(0.7, 0.8, 0.0) + off, 0.34, 1.5, 0.40, EARTH);
        }
    }
    let Some(beast) = &coop.beast else { return };
    match beast.mood {
        Mood::Charges if dt > 0.0 => {
            for _ in 0..3 {
                let off = fx.chance.direction() * v(1.2, 0.1, 1.2);
                fx.dust(base + off + Vec3::Y * 0.1, off * 0.8 - turn * Vec3::Z * 1.5 + Vec3::Y * 0.6, 0.26, 1.1, 0.42, EARTH);
            }
            stage.thump(0.45);
        }
        Mood::Aims if fx.chance.unit() < dt * 26.0 => {
            let off = fx.chance.direction() * 0.3;
            fx.dust(base + turn * v(0.5, 0.1, -0.3), turn * v(0.0, 1.2, -2.6) + off, 0.18, 0.8, 0.5, EARTH);
            fx.puff(mouth, turn * v(0.0, -0.4, 1.8) + off, 0.12, 0.6, 0.4);
        }
        Mood::Dazed if beast.until - rules.now > 500 => {
            // Stars go around its head.
            for k in 0..5 {
                let a = aim.t * 4.2 + k as f32 * TAU / 5.0;
                let at = mouth - turn * Vec3::Z * 0.7 + polar(a, 0.95, 1.0 + 0.10 * (a * 2.0).sin());
                fx.spark(at, Vec3::ZERO, 0.12, 0.055, Vec3::new(24.0, 17.0, 3.0));
            }
        }
        _ => {}
    }
    if rules.now - beast.hurt_at < 40 && dt > 0.0 {
        let count = if beast.mood == Mood::Dazed { 14 } else { 7 };
        fx.burst(mouth.lerp(base + Vec3::Y * 1.6, 0.6), count, 5.0, EMBER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_have_all_their_parts() {
        for (name, parts, count) in [("raptor", raptor(), 7), ("spitter", spitter(), 8)] {
            parts.iter().for_each(|(shape, limb, _)| shape.check_faces(&format!("{name}, {limb:?}"), 20_000));
            assert_eq!(parts.len(), count, "{name}");
        }
        let [ball, slit] = eyes();
        for (name, shape) in [("chest", chest()), ("head", head()), ("jaw", jaw()), ("eyes", ball), ("pupils", slit), ("arm", small_arm(1.0)), ("thigh", thigh()), ("shin", shin()), ("foot", foot())] {
            shape.check_faces(name, 40_000);
        }
        (0..VERTEBRAE).for_each(|k| vertebra(k).check("vertebra"));
    }

    #[test]
    fn its_legs_reach_the_ground() {
        for ahead in [-0.8, -0.3, 0.0, 0.4, 0.8] {
            let (hip, ankle) = (vec2(1.8, 0.0), vec2(ANKLE, ahead));
            let (first, second) = bend(hip, ankle);
            let knee = hip - vec2(first.cos(), first.sin()) * THIGH;
            let end = knee - vec2(second.cos(), second.sin()) * SHIN;
            assert!(end.distance(ankle) < 0.02, "{ahead}: {end}");
            // It bends to the front.
            assert!(knee.y > hip.y.lerp(ankle.y, 0.5), "{ahead}: {knee}");
        }
    }
}
