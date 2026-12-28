//! What moves high up in the sky: signal fires, the airship that sees them, wind and lightning, engines, and the bird
//! that brings the storm. Then those who fly or climb about there, and what there is to take and to wear. For what
//! only stands there see [`super::skyport`].

use super::{
    Chance,
    creatures::{Limb, Parts},
    foes::Doing,
    fx::Fx,
    kit::{Kit, Metal, turn_to},
    models::{STILL, polar, v},
    saurs::flow,
    shape::{Paint, Shape, lit, on_ball},
    skyport,
    stage::{Stage, heading, solid},
    toys::{even, glossy, hoop, on, spun},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{BURNS_MS, Dir, NpcKind, Pos, Roc, Soars, StrikeKind, ThingKind, World as Rules};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// --- Models: what stands on the board ------------------------------------------------------------

/// An iron basket on three legs, full of wood.
fn brazier() -> Shape {
    let mut s = Shape::default();
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0 + PI / 2.0;
        s.tube(&flow(&[(polar(a, 0.34, 0.0), 0.030), (polar(a, 0.20, 0.30), 0.030), (polar(a, 0.30, 0.62), 0.024)], 4), 7, even, glossy(Paint::Brass));
    }
    spun(&mut s, on(0.0, 0.40, 0.0), &[(0.0, 0.0), (0.14, 0.0), (0.27, 0.12), (0.35, 0.30), (0.38, 0.30), (0.38, 0.35), (0.33, 0.35), (0.24, 0.16), (0.0, 0.10)], 24, Paint::Brass);
    hoop(&mut s, v(0.0, 0.74, 0.0), STILL, 0.365, 0.030, Paint::Crimson);
    let mut c = Chance::new(6501);
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0;
        s.rod(polar(a, 0.23, 0.60), polar(a + 2.6, 0.14, c.range(0.80, 0.96)), (0.040, 0.034), 7, if k % 2 == 0 { Paint::Bark } else { Paint::Timber }, (0.1, 1.0));
    }
    s
}
/// It stands on the deck and drives a propeller above it.
fn engine() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.06, 0.0), v(0.44, 0.06, 0.42), 0.03, STILL, Paint::Brass, (0.05, 0.9));
    s.brick(v(0.0, 0.32, -0.02), v(0.32, 0.22, 0.28), 0.06, STILL, Paint::Safety, (0.05, 1.0));
    for x in [-0.24, 0.0, 0.24] {
        s.rod(v(x, 0.48, -0.10), v(x * 1.25, 0.72, -0.22), (0.062, 0.050), 10, Paint::Copper, (0.1, 1.0));
        s.rod(v(x, 0.24, 0.24), v(x, 0.40, 0.24), (0.040, 0.040), 9, Paint::Brass, (0.1, 1.0));
    }
    s.rod(v(0.0, 0.40, 0.05), v(0.0, 0.92, 0.05), (0.055, 0.045), 12, Paint::Iron, (0.1, 1.0));
    s.rod(v(0.0, 0.90, -0.08), v(0.0, 0.90, 0.16), (0.085, 0.070), 14, Paint::Brass, (0.1, 1.0));
    spun(&mut s, Transform::from_xyz(-0.31, 0.34, 0.08).with_rotation(Quat::from_rotation_z(PI / 2.0)), &[(0.0, 0.0), (0.13, 0.0), (0.13, 0.04), (0.0, 0.04)], 18, Paint::Brass);
    s
}
/// A copper pole on a foot of glass, with a ball on top.
fn rod() -> Shape {
    let mut s = Shape::default();
    spun(&mut s, HERE, &[(0.0, 0.0), (0.40, 0.0), (0.40, 0.08), (0.26, 0.12), (0.0, 0.12)], 24, Paint::Brass);
    for k in 0..4 {
        spun(&mut s, on(0.0, 0.12 + 0.11 * k as f32, 0.0), &[(0.08, 0.0), (0.18 - 0.02 * k as f32, 0.03), (0.18 - 0.02 * k as f32, 0.055), (0.07, 0.09)], 20, Paint::Porcelain);
    }
    s.rod(v(0.0, 0.50, 0.0), v(0.0, 1.36, 0.0), (0.045, 0.030), 12, Paint::Copper, (0.1, 1.0));
    let coil: Vec<(Vec3, f32)> = (0..=60).map(|k| k as f32 / 60.0).map(|t| (polar(t * TAU * 5.0, 0.125 - 0.05 * t, 0.58 + 0.60 * t), 0.018)).collect();
    s.tube(&coil, 6, even, glossy(Paint::Copper));
    s
}
fn rod_light() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, 1.44, 0.0), Vec3::splat(0.19), STILL, 14, Paint::Mould, (1.0, 1.0));
    s
}
/// From the origin to one unit along z, bent here and there.
fn bolt(seed: u32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    let points: Vec<Vec3> = (0..=14).map(|k| k as f32 / 14.0).map(|t| {
        let wild = 0.10 * (t * (1.0 - t) * 4.0);
        v(c.range(-wild, wild), c.range(-wild, wild), t)
    }).collect();
    s.tube(&points.iter().map(|p| (*p, 0.013)).collect::<Vec<_>>(), 5, even, |_, _, _, _| (Paint::Mould, 1.0));
    for k in [4, 7, 10] {
        let way = c.direction() * v(0.10, 0.10, 0.03);
        s.tube(&[(points[k], 0.009), (points[k] + way * 0.5 + v(0.0, 0.0, 0.05), 0.007), (points[k] + way + v(0.0, 0.0, 0.12), 0.0)], 4, even, |_, _, _, _| (Paint::Mould, 1.0));
    }
    s
}
/// Air that one can see, one long along z, dark towards its ends.
fn streak() -> Shape {
    let mut s = Shape::default();
    s.sheet(4, 12, |u, t| v((u - 0.5) * 0.05, 0.02 * (t * 9.0).sin(), t), |u, t, _, _| (Paint::Coal, (PI * t).sin().max(0.0) * (PI * u).sin().max(0.0)));
    s
}

// --- Models: the bird ----------------------------------------------------------------------------

/// How feathers lie on it, dark above and pale below.
fn plumage(_: f32, t: f32, p: Vec3, n: Vec3) -> (Paint, f32) {
    let row = 0.80 + 0.20 * (p.z * 13.0 + (p.x * 9.0).sin()).sin();
    (if n.y < -0.35 { Paint::Canvas } else if (t * 21.0).fract() < 0.25 { Paint::Tin } else { Paint::Navy }, (lit(0.15, 1.0, n) * row).clamp(0.0, 1.0))
}
/// Its middle is the origin, and it looks along +z.
fn roc_body() -> Shape {
    let mut s = Shape::default();
    let spine = flow(&[(v(0.0, 0.05, -1.45), 0.05), (v(0.0, 0.05, -1.0), 0.34), (v(0.0, 0.0, -0.2), 0.62), (v(0.0, 0.05, 0.55), 0.56), (v(0.0, 0.25, 1.05), 0.34), (v(0.0, 0.38, 1.35), 0.28), (v(0.0, 0.38, 1.50), 0.0)], 6);
    s.tube(&spine, 26, |a, _| 1.0 + 0.03 * (a * 13.0).sin(), plumage);
    // A ruff of white feathers around its neck.
    for k in 0..22 {
        let a = k as f32 * TAU / 22.0;
        let out = v(a.cos() * 0.33, 0.24 + a.sin() * 0.33, 1.02);
        s.leaf(out, v(a.cos() * 0.20, a.sin() * 0.20, -0.36), 0.16, v(a.cos(), a.sin(), 0.3), Paint::Petal, (0.5, 0.2));
    }
    for side in [-1.0, 1.0] {
        // Legs with claws, drawn up.
        s.tube(&flow(&[(v(side * 0.28, -0.42, -0.15), 0.17), (v(side * 0.34, -0.66, 0.05), 0.10), (v(side * 0.34, -0.72, 0.32), 0.075)], 5), 12, even, glossy(Paint::Straw));
        for k in 0..4 {
            let a = (k as f32 - 1.0) * 0.45;
            let toe = v(side * 0.34, -0.72, 0.32);
            let way = if k == 3 { v(0.0, -0.10, -0.24) } else { v(a.sin() * 0.30, -0.12, a.cos() * 0.30) };
            s.tube(&flow(&[(toe, 0.060), (toe + way * 0.7, 0.045), (toe + way * 1.2 - Vec3::Y * 0.14, 0.0)], 4), 7, even, |_, t, _, n| (if t > 0.55 { Paint::Horn } else { Paint::Straw }, lit(0.1, 1.0, n)));
        }
    }
    s
}
/// Its neck is at the origin.
fn roc_head() -> Shape {
    let mut s = Shape::default();
    s.sheet(34, 22, |u, t| v(0.0, 0.10, 0.12) + on_ball(u, t) * v(0.34, 0.32, 0.42), |_, _, p, n| (if p.y < 0.0 { Paint::Petal } else { Paint::Navy }, lit(0.15, 1.0, n)));
    s.tube(&flow(&[(v(0.0, 0.10, 0.42), 0.20), (v(0.0, 0.12, 0.70), 0.15), (v(0.0, 0.04, 0.92), 0.085), (v(0.0, -0.14, 0.98), 0.0)], 6), 14, even, glossy(Paint::Gold));
    for side in [-1.0, 1.0] {
        s.tube(&flow(&[(v(side * 0.04, 0.26, 0.42), 0.055), (v(side * 0.20, 0.28, 0.34), 0.075), (v(side * 0.36, 0.24, 0.10), 0.03)], 4), 8, even, glossy(Paint::Slate));
        // Two long crests that go back.
        for k in 0..3 {
            let up = 0.30 - 0.07 * k as f32;
            s.tube(&flow(&[(v(side * 0.10, up, 0.05), 0.06), (v(side * (0.22 + 0.05 * k as f32), up + 0.22 - 0.08 * k as f32, -0.36), 0.05), (v(side * (0.32 + 0.08 * k as f32), up + 0.26 - 0.13 * k as f32, -0.85), 0.0)], 5), 8, even, |_, t, _, n| (if t > 0.6 { Paint::Gold } else { Paint::ToyBlue }, lit(0.2, 1.0, n)));
        }
    }
    s
}
fn roc_eyes() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.235, 0.17, 0.355), v(0.075, 0.060, 0.060), STILL, 9, Paint::Mould, (1.0, 1.0));
    }
    s
}
fn roc_beak() -> Shape {
    let mut s = Shape::default();
    s.tube(&flow(&[(v(0.0, 0.0, 0.0), 0.13), (v(0.0, -0.02, 0.24), 0.10), (v(0.0, 0.01, 0.42), 0.0)], 5), 12, even, glossy(Paint::Gold));
    s
}
/// One of them, from its shoulder to one side, with feathers as long as people.
fn roc_wing() -> Shape {
    let mut s = Shape::default();
    let arm = flow(&[(v(0.0, 0.0, 0.0), 0.20), (v(0.75, 0.10, 0.22), 0.17), (v(1.55, 0.06, 0.10), 0.11), (v(2.35, 0.0, -0.18), 0.03)], 6);
    s.tube(&arm, 13, even, plumage);
    let at = |t: f32| {
        let k = t * (arm.len() - 1) as f32;
        arm[k as usize].0.lerp(arm[(k as usize + 1).min(arm.len() - 1)].0, k.fract())
    };
    for (layer, (count, long, paint)) in [(20, 1.0, Paint::Navy), (17, 0.66, Paint::ToyBlue), (14, 0.38, Paint::Tin)].into_iter().enumerate() {
        for k in 0..count {
            let t = (k as f32 + 0.5) / count as f32;
            let a = -PI / 2.0 + 1.25 * t * t;
            let far = long * (0.95 + 0.50 * t);
            let from = at(t) + Vec3::Y * 0.030 * layer as f32;
            let along = v(a.cos() * far, -0.05 * t, a.sin() * far);
            let side = v(-along.z, 0.0, along.x).normalize_or(Vec3::X) * (0.085 + 0.030 * t);
            for (up, back) in [(0.012, false), (-0.012, true)] {
                s.sheet(4, 7, |u, w| {
                    let u = (if back { 1.0 - u } else { u }) * 2.0 - 1.0;
                    let wide = (PI * (0.16 + 0.82 * w)).sin().max(0.0).sqrt();
                    from + along * w + side * u * wide + Vec3::Y * (up - 0.05 * u * u * wide)
                }, move |_, w, _, n| (if w > 0.84 && layer == 0 { Paint::Gold } else { paint }, (0.45 + 0.55 * n.y.abs()) * (1.0 - 0.25 * (1.0 - w))));
            }
        }
    }
    s
}
fn roc_tail() -> Shape {
    let mut s = Shape::default();
    for k in 0..7 {
        let a = (k as f32 - 3.0) * 0.20;
        let turn = Quat::from_rotation_y(a) * Quat::from_rotation_x(-PI / 2.0 - 0.06);
        s.add(&skyport::feather(1.5 - 0.10 * (k as f32 - 3.0).abs()), Transform::from_xyz(0.05 * (k as f32 - 3.0), 0.02 * (k % 2) as f32, 0.0).with_rotation(turn));
    }
    s
}
/// Seen from above, for the ground: wings from left to right.
fn shade() -> Shape {
    let mut s = Shape::default();
    s.sheet(30, 10, |u, t| {
        let x = u * 2.0 - 1.0;
        let wide = 0.16 + 0.62 * (1.0 - x.abs()).max(0.0).powf(0.5) + if x.abs() < 0.10 { 0.55 } else { 0.0 };
        v(x * 2.6, 0.0, (0.5 - t) * wide * 1.3 + 0.35 * x.abs())
    }, |_, _, _, _| (Paint::Hollow, 0.0));
    s
}

// --- Those who are after the engines, and after people -------------------------------------------

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
/// All ears and teeth, with a wrench that is too large for it.
pub fn gremlin() -> Parts {
    let skin = |_: f32, _: f32, p: Vec3, n: Vec3| (if n.z > 0.55 && p.y < 0.16 { Paint::Belly } else { Paint::Brawn }, lit(0.08, 1.0, n));
    let mut body = Shape::default();
    body.tube(&flow(&[(v(0.0, 0.0, 0.0), 0.0), (v(0.0, 0.02, 0.0), 0.135), (v(0.0, 0.13, 0.02), 0.165), (v(0.0, 0.26, 0.0), 0.115), (v(0.0, 0.31, 0.0), 0.06)], 5), 20, even, skin);
    // A belt with what it has taken already.
    hoop(&mut body, v(0.0, 0.085, 0.01), STILL, 0.158, 0.024, Paint::Leather);
    body.brick(v(0.0, 0.085, 0.178), v(0.035, 0.030, 0.012), 0.008, STILL, Paint::Brass, (0.2, 1.0));
    for side in [-1.0, 1.0] {
        hoop(&mut body, v(side * 0.15, 0.06, 0.08), Quat::from_rotation_z(PI / 2.0 + 0.3 * side), 0.045, 0.014, Paint::Copper);
    }
    let mut head = Shape::default();
    head.sheet(34, 20, |u, t| {
        let p = on_ball(u, t);
        v(0.0, 0.14, 0.02) + p * v(0.225 * (1.0 + 0.12 * (-p.y).max(0.0)), 0.165, 0.180)
    }, |_, _, _, n| (Paint::Brawn, lit(0.08, 1.0, n)));
    for side in [-1.0, 1.0] {
        // Ears like the wings of a bat.
        for back in [false, true] {
            head.sheet(8, 8, |u, t| {
                let u = if back { 1.0 - u } else { u };
                let wide = 0.20 * (PI * (0.12 + 0.80 * t)).sin().max(0.0) * (1.0 - 0.55 * t);
                let place = v(0.17 + 0.32 * t, 0.17 + 0.17 * t * t + (u - 0.5) * wide, -0.02 - 0.05 * (PI * u).sin());
                v(side * place.x, place.y, place.z) + if back == (side > 0.0) { v(0.0, 0.0, 0.008) } else { Vec3::ZERO }
            }, move |u, _, _, n| (if (u - 0.5).abs() < 0.30 { Paint::Pink } else { Paint::Brawn }, lit(0.25, 1.0, n)));
        }
        head.ball(v(side * 0.090, 0.185, 0.150), v(0.070, 0.074, 0.055), STILL, 11, Paint::Yellow, (0.6, 1.0));
        head.ball(v(side * 0.082, 0.180, 0.198), v(0.020, 0.036, 0.016), STILL, 7, Paint::Hollow, (0.0, 0.8));
        head.brick(v(side * 0.090, 0.262, 0.165), v(0.070, 0.015, 0.026), 0.010, Quat::from_rotation_z(side * 0.35), Paint::Brawn, (0.0, 0.5));
    }
    head.ball(v(0.0, 0.135, 0.205), v(0.035, 0.030, 0.040), STILL, 8, Paint::Brawn, (0.1, 0.8));
    head.ball(v(0.0, 0.065, 0.150), v(0.135, 0.036, 0.055), STILL, 10, Paint::Maw, (0.0, 0.5));
    for k in 0..7 {
        let x = -0.10 + 0.033 * k as f32;
        let up = if k % 2 == 0 { 1.0 } else { -1.0 };
        head.spike(v(x, 0.065 - up * 0.034, 0.190 - x.abs() * 0.35), v(x, 0.065 + up * 0.026, 0.198 - x.abs() * 0.35), 0.014, Paint::Fang, (0.3, 1.0));
    }
    let limb = |long: f32, thick: f32, end: f32| {
        let mut s = Shape::default();
        s.tube(&flow(&[(Vec3::ZERO, thick), (v(0.0, -long * 0.5, 0.015), thick * 0.75), (v(0.0, -long, 0.0), thick * 0.7)], 4), 9, even, glossy(Paint::Brawn));
        s.ball(v(0.0, -long, end * 0.5), v(0.045, 0.036, 0.050 + end * 0.5), STILL, 8, Paint::Brawn, (0.0, 0.9));
        s
    };
    let mut armed = limb(0.24, 0.042, 0.0);
    armed.rod(v(0.0, -0.25, -0.05), v(0.0, -0.25, 0.34), (0.022, 0.026), 8, Paint::Iron, (0.1, 1.0));
    for side in [-1.0, 1.0] {
        armed.tube(&flow(&[(v(0.0, -0.25, 0.32), 0.034), (v(side * 0.075, -0.25, 0.38), 0.030), (v(side * 0.050, -0.25, 0.47), 0.022)], 4), 7, even, glossy(Paint::Chrome));
    }
    vec![
        (body, Limb::Body, at(0.0, 0.17, 0.0)),
        (head, Limb::Head, at(0.0, 0.44, 0.0)),
        (limb(0.24, 0.042, 0.0), Limb::Arm(-1.0), at(-0.145, 0.40, 0.0)),
        (armed, Limb::Arm(1.0), at(0.145, 0.40, 0.0)),
        (limb(0.17, 0.050, 0.05), Limb::Leg(-1.0), at(-0.075, 0.20, 0.0)),
        (limb(0.17, 0.050, 0.05), Limb::Leg(1.0), at(0.075, 0.20, 0.0)),
    ]
}
/// How high it is in the air.
const HOVERS: f32 = 0.78;
/// Bald, with a collar, and sure of itself.
pub fn buzzard() -> Parts {
    let feathers = |_: f32, t: f32, p: Vec3, n: Vec3| (if (t * 13.0).fract() < 0.22 { Paint::Bark } else { Paint::Walnut }, (lit(0.15, 1.0, n) * (0.85 + 0.15 * (p.z * 40.0).sin())).clamp(0.0, 1.0));
    let mut body = Shape::default();
    body.tube(&flow(&[(v(0.0, 0.02, -0.40), 0.02), (v(0.0, 0.02, -0.22), 0.12), (v(0.0, 0.0, 0.0), 0.185), (v(0.0, 0.03, 0.18), 0.13), (v(0.0, 0.06, 0.24), 0.05)], 6), 18, even, feathers);
    for k in 0..12 {
        let a = k as f32 * TAU / 12.0;
        body.ball(v(a.cos() * 0.115, 0.055 + a.sin() * 0.115, 0.20), v(0.045, 0.045, 0.055), STILL, 7, Paint::Petal, (0.3, 1.0));
    }
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.24;
        body.leaf(v(0.0, 0.02, -0.30), v(a.sin() * 0.34, 0.0, -a.cos() * 0.34), 0.10, Vec3::Y, Paint::Walnut, (0.7, 0.3));
    }
    for side in [-1.0, 1.0] {
        body.rod(v(side * 0.08, -0.13, 0.02), v(side * 0.09, -0.26, 0.05), (0.024, 0.018), 7, Paint::Straw, (0.1, 1.0));
        for k in 0..3 {
            let a = (k as f32 - 1.0) * 0.6;
            body.spike(v(side * 0.09, -0.26, 0.05), v(side * 0.09 + a.sin() * 0.09, -0.31, 0.05 + a.cos() * 0.09), 0.016, Paint::Horn, (0.1, 1.0));
        }
    }
    let mut head = Shape::default();
    head.tube(&flow(&[(v(0.0, -0.02, -0.02), 0.060), (v(0.0, 0.08, 0.06), 0.052), (v(0.0, 0.13, 0.13), 0.085), (v(0.0, 0.13, 0.20), 0.060), (v(0.0, 0.12, 0.23), 0.0)], 5), 14, even, glossy(Paint::Welt));
    head.tube(&flow(&[(v(0.0, 0.125, 0.19), 0.042), (v(0.0, 0.12, 0.29), 0.034), (v(0.0, 0.06, 0.34), 0.0)], 5), 10, even, |_, t, _, n| (if t > 0.6 { Paint::Horn } else { Paint::Yellow }, lit(0.1, 1.0, n)));
    for side in [-1.0, 1.0] {
        head.ball(v(side * 0.058, 0.162, 0.180), Vec3::splat(0.026), STILL, 8, Paint::Yellow, (0.6, 1.0));
        head.ball(v(side * 0.066, 0.162, 0.200), Vec3::splat(0.012), STILL, 6, Paint::Hollow, (0.0, 0.8));
        head.brick(v(side * 0.052, 0.192, 0.185), v(0.032, 0.008, 0.022), 0.005, Quat::from_rotation_z(side * 0.4), Paint::Crimson, (0.0, 0.7));
    }
    let wing = |side: f32| {
        let mut s = Shape::default();
        s.tube(&flow(&[(Vec3::ZERO, 0.050), (v(side * 0.26, 0.03, 0.06), 0.040), (v(side * 0.56, 0.0, 0.0), 0.012)], 4), 8, even, feathers);
        for k in 0..11 {
            let t = (k as f32 + 0.5) / 11.0;
            let a = -PI / 2.0 + 1.2 * t * t;
            let from = v(0.56 * t, 0.03 * (PI * t).sin(), 0.06 * (PI * t).sin());
            let long = 0.25 + 0.10 * t;
            let to = v(a.cos() * long, 0.0, a.sin() * long);
            s.leaf(v(side * from.x, from.y, from.z), v(side * to.x, to.y, to.z), 0.085, Vec3::Y, if k % 3 == 0 { Paint::Bark } else { Paint::Walnut }, (0.75, 0.25));
        }
        s
    };
    vec![
        (body, Limb::Body, at(0.0, HOVERS, 0.0)),
        (head, Limb::Head, at(0.0, HOVERS + 0.05, 0.20)),
        (wing(-1.0), Limb::Arm(-1.0), at(-0.13, HOVERS + 0.06, 0.04)),
        (wing(1.0), Limb::Arm(1.0), at(0.13, HOVERS + 0.06, 0.04)),
    ]
}
/// How their parts move.
pub fn pose_flier(kind: NpcKind, limb: Limb, home: Transform, d: &Doing) -> Transform {
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    let mut to = home;
    if kind == NpcKind::Buzzard {
        // It rises before it comes down, and folds its wings for that.
        let dives = (d.hop * PI).sin().max(0.0);
        let middle = v(0.0, HOVERS, 0.0);
        let turn = x(0.75 * dives - 0.45 * d.aims + 0.10 * d.moving) * z(0.5 * d.hurt * (d.t * 40.0).sin());
        let high = v(0.0, 0.05 * (d.t * 4.0).sin() + 0.28 * d.aims - 0.42 * dives, 0.0);
        to.translation = middle + high + turn * (home.translation - middle);
        let beat = (d.t * (8.0 + 8.0 * d.aims)).sin() * (1.0 - dives);
        to.rotation = turn * match limb {
            Limb::Arm(s) => z(s * (0.12 + 0.62 * beat)) * y(s * 0.9 * dives),
            Limb::Head => x(-0.6 * dives + 0.2 * d.aims) * y(0.25 * (d.t * 1.7).sin() * (1.0 - d.aims)),
            _ => STILL,
        };
        return to;
    }
    let step = d.t * 17.0;
    let blow = if d.strike > 0.55 { (1.0 - d.strike) / 0.45 } else { d.strike / 0.55 };
    to.rotation = match limb {
        Limb::Body => x(0.22 * d.moving + 0.20 * blow - 0.3 * d.hurt) * z(0.10 * d.moving * step.sin()),
        Limb::Head => x(0.10 * blow) * z(0.16 * (d.t * 2.6).sin()) * y(0.30 * (d.t * 1.1).sin() * (1.0 - d.moving)),
        Limb::Arm(s) if s > 0.0 => x(-0.35 - 2.1 * blow + 0.35 * d.moving * step.sin()),
        Limb::Arm(_) => x(-0.35 - 0.7 * d.moving * step.sin() - 1.1 * blow) * z(-0.25),
        Limb::Leg(s) => x(s * 0.85 * d.moving * step.sin()),
        _ => STILL,
    };
    to.translation.y += 0.035 * d.moving * step.sin().abs();
    to
}

// --- What there is to take, and to wear ----------------------------------------------------------

/// The relic of the harbor, along −y as all of them: a gun with a hook in it, and its rope on a drum.
fn grapnel() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.10, 0.05), v(0.0, -0.24, 0.05), (0.048, 0.042), 14, Paint::Brass, (0.1, 1.0));
    s.rod(v(0.0, -0.20, 0.05), v(0.0, -0.27, 0.05), (0.058, 0.062), 14, Paint::Copper, (0.1, 1.0));
    s.brick(v(0.0, 0.12, 0.0), v(0.028, 0.085, 0.050), 0.018, Quat::from_rotation_x(0.5), Paint::Walnut, (0.1, 1.0));
    let drum = Quat::from_rotation_z(PI / 2.0);
    for k in 0..5 {
        hoop(&mut s, v(-0.040 + 0.020 * k as f32, 0.0, 0.125), drum, 0.050, 0.014, Paint::Straw);
    }
    for x in [-0.058, 0.058] {
        spun(&mut s, Transform::from_xyz(x, 0.0, 0.125).with_rotation(drum), &[(0.0, -0.008), (0.072, -0.008), (0.072, 0.008), (0.0, 0.008)], 16, Paint::Brass);
    }
    s
}
pub fn grapnel_and_hook() -> Shape {
    let mut s = grapnel();
    s.add(&hook(), HERE);
    s
}
/// Its three claws.
fn hook() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, -0.24, 0.05), v(0.0, -0.40, 0.05), (0.018, 0.022), 8, Paint::Chrome, (0.1, 1.0));
    for k in 0..3 {
        let out = polar(k as f32 * TAU / 3.0 + PI / 2.0, 1.0, 0.0);
        let from = v(0.0, -0.40, 0.05);
        s.tube(&flow(&[(from, 0.020), (from + out * 0.070 - Vec3::Y * 0.020, 0.020), (from + out * 0.110 + Vec3::Y * 0.055, 0.014), (from + out * 0.080 + Vec3::Y * 0.110, 0.0)], 4), 7, even, glossy(Paint::Chrome));
    }
    s
}
/// Leather with flaps over the ears, on a head as in [`super::depths::diving_helmet`].
pub fn cap() -> Shape {
    let mut s = Shape::default();
    let (middle, r) = (v(0.0, 0.145, 0.0), 0.232);
    for back in [false, true] {
        s.sheet(40, 12, |u, t| {
            let around = if u >= 1.0 { 0.0 } else { u };
            let a = if back { 1.0 - around } else { around } * TAU + PI / 2.0;
            // Low over the ears and the neck, and high above the face.
            let front = a.sin().max(0.0);
            let low = -0.62 + 0.98 * front.powf(1.4);
            let up = low + (PI / 2.0 - low) * t;
            let wide = r + if back { -0.012 } else { 0.0 };
            middle + v(a.cos() * up.cos().max(0.0), up.sin(), a.sin() * up.cos().max(0.0)) * wide
        }, |u, t, _, n| (Paint::Cabinet, if t < 0.06 || (u * 4.0).fract() < 0.025 { 0.15 } else { lit(0.15, 1.0, n) }));
    }
    for side in [-1.0, 1.0] {
        s.ball(middle + v(side * 0.222, -0.03, -0.01), v(0.030, 0.070, 0.062), STILL, 10, Paint::Teddy, (0.2, 1.0));
        // Goggles, pushed up.
        let at = middle + v(side * 0.082, 0.150, 0.178);
        let turn = Transform::from_translation(at).with_rotation(Quat::from_rotation_x(0.75));
        spun(&mut s, turn, &[(0.052, -0.02), (0.072, 0.0), (0.072, 0.030), (0.056, 0.036), (0.052, 0.018), (0.0, 0.026)], 18, Paint::Brass);
        s.ball(at + v(0.0, 0.014, 0.012), v(0.050, 0.018, 0.050), Quat::from_rotation_x(0.75), 9, Paint::Tin, (0.5, 1.0));
    }
    s
}
/// The strap of the goggles, and a scarf that blows behind: in the colour of whoever wears it.
pub fn scarf() -> Shape {
    let mut s = Shape::default();
    let middle = v(0.0, 0.145, 0.0);
    let tint = |_: f32, _: f32, _: Vec3, n: Vec3| (Paint::Canvas, lit(0.3, 1.0, n));
    let strap: Vec<(Vec3, f32)> = (0..=28).map(|k| if k == 28 { 0.0 } else { k as f32 * TAU / 28.0 }).map(|a| (middle + v(a.cos() * 0.226, 0.085 + 0.065 * a.sin(), a.sin() * 0.226), 0.017)).collect();
    s.tube(&strap, 7, even, tint);
    let neck: Vec<(Vec3, f32)> = (0..=28).map(|k| if k == 28 { 0.0 } else { k as f32 * TAU / 28.0 }).map(|a| (middle + polar(a, 0.150, -0.185), 0.052)).collect();
    s.tube(&neck, 9, even, tint);
    for (side, long) in [(-1.0, 0.44), (1.0, 0.34)] {
        for back in [false, true] {
            s.sheet(4, 12, |u, t| {
                let u = if back { 1.0 - u } else { u };
                let wave = 0.045 * (t * 8.0 + side).sin() * t;
                middle + v(side * 0.055 + (u - 0.5) * 0.105 + wave, -0.17 + 0.05 * t + wave, -0.14 - long * t) + if back { v(0.0, -0.008, 0.0) } else { Vec3::ZERO }
            }, |_, _, _, n| (Paint::Canvas, 0.45 + 0.55 * n.y.abs()));
        }
    }
    s
}

// --- Showing them --------------------------------------------------------------------------------

pub struct Looks {
    brazier: Handle<Mesh>,
    engine: Handle<Mesh>,
    propeller: Handle<Mesh>,
    rod: [Handle<Mesh>; 2],
    bolts: [Handle<Mesh>; 3],
    streak: Handle<Mesh>,
    airship: Handle<Mesh>,
    /// Body, head, eyes, beak, one wing for each side, and tail.
    roc: [Handle<Mesh>; 7],
    shade: Handle<Mesh>,
    rope: Handle<Mesh>,
    hook: Handle<Mesh>,
    wind: Metal,
    lightning: Metal,
    empty: Metal,
    charged: Metal,
    calm: Metal,
    angry: Metal,
}
impl Looks {
    /// `wind` is a light that only adds to what is behind it.
    pub fn new(mesh: &mut impl FnMut(Shape) -> Handle<Mesh>, glow: &mut impl FnMut([f32; 3], f32, f32) -> Metal, wind: Metal) -> Self {
        let mut line = Shape::default();
        line.rod(Vec3::ZERO, Vec3::Z, (0.022, 0.022), 7, Paint::Straw, (0.3, 1.0));
        Looks {
            brazier: mesh(brazier()),
            engine: mesh(engine()),
            propeller: mesh(skyport::propeller(0.74)),
            rod: [mesh(rod()), mesh(rod_light())],
            bolts: [6601, 6602, 6603].map(|seed| mesh(bolt(seed))),
            streak: mesh(streak()),
            airship: mesh(skyport::airship()),
            roc: [roc_body(), roc_head(), roc_eyes(), roc_beak(), roc_wing().mirrored(), roc_wing(), roc_tail()].map(&mut *mesh),
            shade: mesh(shade()),
            rope: mesh(line),
            hook: mesh(hook()),
            wind,
            lightning: glow([0.72, 0.86, 1.0], 1.0, 9_000.0),
            empty: glow([0.30, 0.38, 0.55], 0.9, 40.0),
            charged: glow([0.45, 0.78, 1.0], 1.0, 1_500.0),
            calm: glow([1.0, 0.80, 0.20], 0.9, 600.0),
            angry: glow([1.0, 0.20, 0.08], 0.9, 1_100.0),
        }
    }
}

#[derive(Component)]
pub struct Aloft;

struct Bird {
    parts: [Entity; 7],
    shade: Entity,
    at: Vec3,
    yaw: f32,
    fold: f32,
    hurt: f32,
    seen: i64,
    mood: Soars,
}
struct Flash {
    entity: Entity,
    left: f32,
}

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    stage: Option<u8>,
    things: HashMap<Pos, [Entity; 2]>,
    /// How fast each propeller turns, and how far it has.
    spins: HashMap<Pos, (f32, f32)>,
    ship: Option<Entity>,
    streaks: Vec<(Entity, Vec3, f32)>,
    flashes: Vec<Flash>,
    struck: Vec<u32>,
    bird: Option<Bird>,
    hooks: HashMap<(i64, usize), [Entity; 2]>,
    next_flash: f32,
}

type Places<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut MeshMaterial3d<StandardMaterial>), With<Aloft>>;
const HERE: Transform = Transform::IDENTITY;
const NOWHERE: Transform = Transform::from_scale(Vec3::ZERO);

/// Everything that one of the parts of [`follow`] needs.
struct Show<'a, 'w, 's> {
    commands: Commands<'w, 's>,
    stage: &'a mut Stage,
    fx: &'a mut Fx,
    kit: &'a Kit,
    root: Entity,
    places: Places<'w, 's>,
}
impl Show<'_, '_, '_> {
    fn put(&mut self, mesh: impl Fn(&Looks) -> &Handle<Mesh>, place: Transform) -> Entity {
        let kit = self.kit;
        self.commands.spawn((Aloft, solid(mesh(&kit.ideas.perils.aloft), &kit.ideas.painted, place), ChildOf(self.root))).id()
    }
    fn put_light(&mut self, mesh: impl Fn(&Looks) -> &Handle<Mesh>, metal: impl Fn(&Looks) -> &Metal, place: Transform) -> Entity {
        let looks = &self.kit.ideas.perils.aloft;
        self.commands.spawn((Aloft, solid(mesh(looks), metal(looks), place), NotShadowCaster, ChildOf(self.root))).id()
    }
    fn set(&mut self, entity: Entity, to: Transform) {
        if let Ok((mut place, _)) = self.places.get_mut(entity) {
            *place = to;
        }
    }
    fn tint(&mut self, entity: Entity, metal: &Metal) {
        if let Ok((_, mut material)) = self.places.get_mut(entity) && material.0 != *metal {
            material.0 = metal.clone();
        }
    }
    fn chance(&mut self, per_second: f32) -> bool {
        self.fx.chance.unit() < self.stage.dt * per_second
    }
}
/// From one place to another, as thick as this.
fn along(from: Vec3, to: Vec3, thick: f32) -> Transform {
    let way = to - from;
    Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z))).with_scale(v(thick, thick, way.length()))
}
fn glides(from: f32, to: f32, dt: f32, pace: f32) -> f32 {
    from + (to - from) * (1.0 - (-dt * pace).exp())
}
fn turns(from: f32, to: f32, dt: f32, pace: f32) -> f32 {
    let far = (to - from + PI).rem_euclid(TAU) - PI;
    from + far * (1.0 - (-dt * pace).exp())
}

pub fn follow(commands: Commands, mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, round: Res<Round>, kit: Res<Kit>, mut known: Local<Known>, places: Places) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let (_, part) = rules.place();
    if known.root != Some(root) || known.stage != Some(part) {
        *known = Known { root: Some(root), stage: Some(part), next_flash: 2.0, ..default() };
    }
    let known = &mut *known;
    let mut show = Show { commands, stage: &mut stage, fx: &mut fx, kit: &kit, root, places };
    // The grapnel gets around.
    reel(&mut show, rules, known);
    if !rules.level.is_high_up() {
        return;
    }
    furnish(&mut show, rules, known);
    blow(&mut show, rules, known);
    strike(&mut show, rules, known);
    match part {
        0 if rules.coop.is_some() => arrive(&mut show, rules, known),
        1 => rage(&mut show, known),
        _ => {}
    }
    if let Some(roc) = rules.roc() {
        soar(&mut show, rules, roc, known);
    }
}

/// Fires, engines and rods.
fn furnish(show: &mut Show, rules: &Rules, known: &mut Known) {
    let is_held = rules.roc().is_some_and(|r| matches!(r.mood, Soars::Falls | Soars::Stunned));
    for t in &rules.things {
        let at = show.stage.middle(t.pos);
        // Larger than what is around them.
        let foot = Transform::from_translation(at).with_scale(Vec3::splat(match t.kind { ThingKind::Rod => 1.18, _ => 1.14 }));
        if !known.things.contains_key(&t.pos) {
            let both = match t.kind {
                ThingKind::Fire => [show.put(|l| &l.brazier, foot), show.put(|l| &l.brazier, NOWHERE)],
                ThingKind::Engine => [show.put(|l| &l.engine, foot), show.put(|l| &l.propeller, NOWHERE)],
                ThingKind::Rod => [show.put(|l| &l.rod[0], foot), show.put_light(|l| &l.rod[1], |l| &l.empty, foot)],
                _ => continue,
            };
            known.things.insert(t.pos, both);
        }
        let [_, moving] = known.things[&t.pos];
        let age = t.hit_at.map(|hit| (rules.now - hit) as f32 / 1000.0);
        match (t.kind, age) {
            (ThingKind::Fire, Some(age)) => {
                let is_seen = rules.coop.as_ref().is_some_and(|c| c.opened.is_some());
                let left = if is_seen { 9.0 } else { BURNS_MS as f32 / 1000.0 - age };
                // Low before it goes out.
                let high = smooth(age / 0.5) * (0.45 + 0.55 * smooth(left / 6.0));
                let lean = rules.gust().filter(|g| g.blows(rules.now)).map_or(Vec3::ZERO, |g| heading(g.dir) * if rules.is_sheltered(t.pos, g.dir) { 0.5 } else { 2.4 });
                for k in 0..3 {
                    let off = polar(k as f32 * 2.1 + show.stage.clock * 3.0, 0.13, 0.0);
                    show.fx.flame(at + off + Vec3::Y * 0.84, lean + Vec3::Y * 1.9 * high, 0.24 * high, show.stage.dt);
                }
                let flickers = 0.86 + 0.14 * (show.stage.clock * 13.0 + t.pos.x as f32).sin();
                show.stage.shine(at + Vec3::Y * 1.5, v(1.0, 0.52, 0.16), 62_000.0 * high * flickers);
                if age < 0.05 {
                    show.fx.burst(at + Vec3::Y * 0.9, 26, 4.2, v(30.0, 13.0, 3.0));
                }
                if show.chance(7.0) {
                    let off = show.fx.chance.direction() * 0.2;
                    show.fx.spark(at + off + Vec3::Y * 1.0, lean + off * 2.0 + Vec3::Y * 2.4, 0.9, 0.022, v(26.0, 11.0, 2.0));
                }
            }
            (ThingKind::Fire, None) => {
                if show.chance(1.6) {
                    show.fx.puff(at + Vec3::Y * 0.95, Vec3::Y * 0.5, 0.10, 1.6, 0.22);
                }
            }
            (ThingKind::Engine, stopped) => {
                let (speed, turned) = known.spins.entry(t.pos).or_insert((26.0, 0.0));
                *speed = glides(*speed, if stopped.is_some() { 4.0 * t.mended() } else { 26.0 }, show.stage.dt, 1.8);
                *turned = (*turned + *speed * show.stage.dt).rem_euclid(TAU);
                let (turned, shakes) = (*turned, 0.010 * (*speed / 26.0) * (show.stage.clock * 61.0).sin());
                let hub = at + v(shakes, 1.03, 0.24);
                show.set(moving, Transform::from_translation(hub).with_rotation(Quat::from_rotation_x(-0.45) * Quat::from_rotation_z(-turned)));
                if stopped.is_some() {
                    // One can see from afar that something is wrong.
                    if show.chance(16.0) {
                        let off = show.fx.chance.direction() * 0.16;
                        show.fx.dust(at + off + Vec3::Y * 0.62, off + Vec3::Y * 1.5, 0.20, 1.5, 0.55, v(0.16, 0.15, 0.17));
                    }
                    if show.chance(4.0) {
                        show.fx.burst(at + v(0.0, 0.5, 0.2), 7, 3.2, v(30.0, 18.0, 5.0));
                    }
                    let blinks = if (show.stage.clock * 2.5).fract() < 0.5 { 1.0 } else { 0.15 };
                    show.stage.shine_little(at + v(0.0, 1.1, 0.5), v(1.0, 0.16, 0.08), 9_000.0 * blinks, 2.4);
                    // Whoever repairs it leaves a ring of sparks behind that closes.
                    let done = t.mended();
                    if done > 0.0 && show.chance(60.0) {
                        let a = -done * TAU + PI / 2.0;
                        show.fx.spark(at + polar(a, 0.55, 0.15), Vec3::Y * 0.8, 0.5, 0.035, v(6.0, 26.0, 10.0));
                    }
                } else {
                    show.stage.shine_little(at + v(0.0, 0.9, 0.7), v(0.55, 1.0, 0.45), 3_200.0, 1.8);
                }
                if stopped.is_none() && show.chance(3.0) {
                    show.fx.puff(at + v(-0.25, 0.74, -0.22), v(-0.6, 0.9, -0.3), 0.09, 0.9, 0.20);
                }
            }
            (ThingKind::Rod, charged) => {
                let kit = show.kit;
                let looks = &kit.ideas.perils.aloft;
                let left = charged.map(|age| if is_held { 9.0 } else { boomboom_rules::CHARGED_MS as f32 / 1000.0 - age });
                let flickers = left.is_some_and(|l| l < 4.0 && (l * 5.0).fract() < 0.45);
                show.tint(moving, if left.is_some() && !flickers { &looks.charged } else { &looks.empty });
                if left.is_some() {
                    show.stage.shine(at + Vec3::Y * 1.7, v(0.45, 0.75, 1.0), if flickers { 12_000.0 } else { 46_000.0 });
                    if show.chance(9.0) {
                        let way = show.fx.chance.direction() * v(0.55, 0.45, 0.55);
                        let top = at + Vec3::Y * 1.70;
                        flash(show, known, top, top + way, 1.0, 0.07);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Lightning for a moment.
fn flash(show: &mut Show, known: &mut Known, from: Vec3, to: Vec3, thick: f32, lasts: f32) {
    let k = (show.fx.chance.unit() * 3.0) as usize % 3;
    let long = (to - from).length().max(0.01);
    let turn = Quat::from_rotation_z(show.fx.chance.range(0.0, TAU));
    let mut place = along(from, to, long.min(6.0 * thick));
    place.rotation *= turn;
    let entity = show.put_light(|l| &l.bolts[k], |l| &l.lightning, place);
    known.flashes.push(Flash { entity, left: lasts });
}

/// What the wind carries, and how it looks by itself.
fn blow(show: &mut Show, rules: &Rules, known: &mut Known) {
    let dt = show.stage.dt;
    let gust = rules.gust().copied();
    let half = show.stage.half();
    for i in (0..known.streaks.len()).rev() {
        let (entity, at, left) = known.streaks[i];
        let Some(g) = gust.filter(|_| left > dt) else {
            show.commands.entity(entity).despawn();
            known.streaks.swap_remove(i);
            continue;
        };
        let speed = if g.blows(rules.now) { 15.0 } else { 6.0 };
        let next = at + heading(g.dir) * speed * dt;
        known.streaks[i] = (entity, next, left - dt);
        let faint = (left * 3.0).min(1.0);
        show.set(entity, Transform::from_translation(next).with_rotation(Quat::from_rotation_y(turn_to(g.dir))).with_scale(v(faint, 1.0, 2.6 * speed / 15.0)));
    }
    let Some(g) = gust else { return };
    let blows = g.blows(rules.now);
    if known.streaks.len() < 46 && show.chance(if blows { 70.0 } else { 16.0 }) {
        let c = &mut show.fx.chance;
        let place = v(c.range(-half.x - 2.0, half.x + 1.0), c.range(0.25, 1.5), c.range(-half.y - 1.0, half.y + 1.0)) - heading(g.dir) * 2.0;
        let lasts = c.range(0.5, 1.0);
        let entity = show.put_light(|l| &l.streak, |l| &l.wind, NOWHERE);
        known.streaks.push((entity, place, lasts));
    }
    if blows && show.chance(34.0) {
        let c = &mut show.fx.chance;
        let place = v(c.range(-half.x, half.x), c.range(0.1, 0.9), c.range(-half.y, half.y));
        let up = c.range(-0.2, 0.6);
        show.fx.flake(place, heading(g.dir) * 8.0 + Vec3::Y * up, 0.030, 1.1, v(0.62, 0.58, 0.30), true);
    }
}

/// Lightning that was announced, and whatever is left of it.
fn strike(show: &mut Show, rules: &Rules, known: &mut Known) {
    let dt = show.stage.dt;
    for i in (0..known.flashes.len()).rev() {
        known.flashes[i].left -= dt;
        if known.flashes[i].left <= 0.0 {
            let gone = known.flashes.swap_remove(i);
            show.commands.entity(gone.entity).despawn();
        }
    }
    known.struck.retain(|id| rules.strikes.iter().any(|s| s.id == *id));
    for s in rules.strikes.iter().filter(|s| s.kind == StrikeKind::Bolt) {
        let aim = s.area.middle();
        let target = rules.rod_near(aim).map_or(show.stage.middle(aim), |rod| show.stage.middle(rod) + Vec3::Y * 1.70);
        let left = (s.at - rules.now) as f32 / 1000.0;
        if left > 0.0 {
            // The air crackles already.
            if show.chance(22.0) {
                let off = show.fx.chance.direction() * v(1.2, 0.0, 1.2);
                show.fx.spark(show.stage.middle(aim) + off, Vec3::Y * 2.2, 0.45, 0.022, v(10.0, 18.0, 30.0));
            }
        } else if !known.struck.contains(&s.id) {
            known.struck.push(s.id);
            let sky = target + v(1.5, 13.0, -5.0);
            flash(show, known, sky, target, 1.0, 0.16);
            flash(show, known, sky, target, 0.5, 0.26);
            show.stage.thump(0.8);
            show.stage.shine_first(target + Vec3::Y * 1.2, v(0.75, 0.88, 1.0), 300_000.0, 11.0);
            show.fx.burst(target + Vec3::Y * 0.1, 40, 6.5, v(16.0, 24.0, 36.0));
            for _ in 0..10 {
                let away = show.fx.chance.direction() * v(1.0, 0.3, 1.0);
                show.fx.puff(target + away * 0.3, away * 1.8, 0.18, 0.9, 0.35);
            }
        } else if left > -0.25 {
            show.stage.shine_first(target + Vec3::Y * 1.2, v(0.75, 0.88, 1.0), 300_000.0 * (1.0 + left * 4.0), 11.0);
        }
    }
}

/// The airship has seen the signal, and comes to the jetty.
fn arrive(show: &mut Show, rules: &Rules, known: &mut Known) {
    let ship = *known.ship.get_or_insert_with(|| show.put(|l| &l.airship, NOWHERE));
    let opened = rules.coop.as_ref().and_then(|c| c.opened);
    let share = opened.map_or(0.0, |t| (rules.now - t) as f32 / 3_400.0).clamp(0.0, 1.0);
    let clock = show.stage.clock;
    let dock = show.stage.place(vec2(29.6, 10.6)) + v(0.0, 0.1 + 0.08 * (clock * 0.9).sin(), 0.0);
    // Somewhere far behind the islands until then.
    let away = 1.0 - (1.0 - (1.0 - share).powi(3));
    let from = dock + v(13.0, 5.0, -15.0) + v(1.5 * (clock * 0.11).sin(), 0.0, 0.0);
    let yaw = PI / 2.0 + 0.25 + 0.7 * away;
    show.set(ship, Transform::from_translation(dock.lerp(from, away)).with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(0.03 * (clock * 0.7).sin())).with_scale(Vec3::splat(0.92)));
}

/// Rain, and lightning somewhere in the clouds.
fn rage(show: &mut Show, known: &mut Known) {
    let half = show.stage.half();
    let many = (show.stage.dt * 420.0).ceil() as usize;
    for _ in 0..many.min(14) {
        let c = &mut show.fx.chance;
        let at = v(c.range(-half.x - 3.0, half.x + 4.0), c.range(4.0, 7.0), c.range(-half.y - 2.0, half.y + 3.0));
        show.fx.drop(at, v(-5.5, -15.0, 1.0));
    }
    known.next_flash -= show.stage.dt;
    if known.next_flash < 0.0 {
        let c = &mut show.fx.chance;
        known.next_flash = c.range(2.5, 7.0);
        let side = if c.unit() < 0.5 { -1.0 } else { 1.0 };
        let from = v(side * c.range(6.0, half.x + 6.0), 7.0, -half.y - c.range(4.0, 9.0));
        let to = from + v(c.range(-4.0, 4.0), -13.0, c.range(-2.0, 3.0));
        flash(show, known, from, to, 1.0, 0.20);
    }
    if known.next_flash < 0.12 {
        show.stage.shine_little(v(0.0, 6.0, -half.y - 3.0), v(0.7, 0.8, 1.0), 260_000.0, 16.0);
    }
}

/// How large it is, compared with its models.
const LARGE: f32 = 1.12;

/// In front of an edge of the board, so many tiles outside.
fn beyond(show: &Show, rules: &Rules, side: Dir, lane: f32, out: f32) -> Vec3 {
    let (w, h) = (rules.width as f32, rules.height as f32);
    show.stage.place(match side {
        Dir::Left => vec2(-0.5 - out, lane),
        Dir::Right => vec2(w - 0.5 + out, lane),
        Dir::Down => vec2(lane, -0.5 - out),
        Dir::Up => vec2(lane, h - 0.5 + out),
    })
}

fn soar(show: &mut Show, rules: &Rules, r: &Roc, known: &mut Known) {
    let (now, dt) = (rules.now, show.stage.dt);
    let clock = if rules.are_foes_held() { show.stage.foes_clock } else { show.stage.clock };
    let (lane, since) = (r.lane as f32, (now - r.since) as f32 / 1000.0);
    if known.bird.is_none() {
        let mut parts = [Entity::PLACEHOLDER; 7];
        for (k, part) in parts.iter_mut().enumerate() {
            *part = if k == 2 { show.put_light(|l| &l.roc[2], |l| &l.calm, NOWHERE) } else { show.put(move |l| &l.roc[k], NOWHERE) };
        }
        let shade = show.put(|l| &l.shade, NOWHERE);
        known.bird = Some(Bird { parts, shade, at: beyond(show, rules, r.side, lane, 6.0) + Vec3::Y * 6.0, yaw: 0.0, fold: 0.0, hurt: 0.0, seen: r.hurt_at, mood: r.mood });
    }
    let Some(mut bird) = known.bird.take() else { return };
    let died = rules.coop.as_ref().and_then(|c| c.outcome).filter(|e| e.is_won).map(|e| (now - e.at) as f32 / 1000.0);
    let is_dead = r.health <= 0;
    let nest = show.stage.middle(r.nest);
    let into = turn_to(r.side.opposite());
    let is_first = std::mem::replace(&mut bird.mood, r.mood) != r.mood;

    // Where it is, how fast it gets there, which way it looks, how it leans, how far its wings are folded, how fast
    // they beat, and how far its beak is open.
    let (mut roll, mut pitch) = (0.0, 0.0);
    let (to, pace, yaw, fold, beats, gape) = match r.mood {
        Soars::Circles => {
            let sway = 0.8 * (clock * 0.8).sin();
            roll = 0.22 * (clock * 0.8).cos();
            (beyond(show, rules, r.side, lane + sway, 2.6) + Vec3::Y * (2.5 + 0.35 * (clock * 1.3).sin()), 2.6, into, 0.0, 4.2, 0.1)
        }
        Soars::Dives => {
            let (warns, goes) = (StrikeKind::Dive.warns() as f32 / 1000.0, 1000.0 / StrikeKind::Dive.pace() as f32);
            if since < warns {
                let back = smooth(since / warns);
                pitch = -0.45 * back;
                (beyond(show, rules, r.side, lane, 2.0 + 2.2 * back) + Vec3::Y * (2.4 + 1.4 * back), 7.0, into, 0.0, 11.0, 0.8 * back)
            } else {
                let far = (since - warns) * goes - 1.0;
                pitch = 0.20;
                (beyond(show, rules, r.side, lane, 0.0) + heading(r.side.opposite()) * far + Vec3::Y * 1.05, 60.0, into, 0.35, 0.0, 0.9)
            }
        }
        Soars::Beats => {
            pitch = -0.75;
            (beyond(show, rules, r.side, lane, 1.9) + Vec3::Y * (1.9 + 0.35 * (clock * 9.0).sin()), 5.0, into, 0.0, 9.0, 0.5)
        }
        Soars::Calls => {
            pitch = -0.55;
            (nest + v(0.0, 4.6, -2.2), 5.0, 0.0, 0.0, 7.0, 1.0)
        }
        Soars::Falls => {
            let share = (since * 1000.0 / StrikeKind::Tumble.warns() as f32).min(1.0);
            roll = 5.4 * (1.0 - share) * share;
            ((nest + v(0.0, 7.0, -1.0)).lerp(nest + Vec3::Y * 0.66, share * share), if is_first { 30.0 } else { 24.0 }, PI / 2.0, 0.55, 0.0, 1.0)
        }
        Soars::Stunned => {
            roll = 0.10 + 0.04 * (clock * 2.1).sin();
            (nest + Vec3::Y * 0.62, 20.0, PI / 2.0, 0.42, 1.6, 0.35 + 0.15 * (clock * 2.7).sin())
        }
    };
    let (to, beats) = match died {
        Some(s) => {
            roll = 0.25 + 0.5 * smooth(s / 1.5);
            (nest + Vec3::Y * (0.62 - 0.12 * smooth(s / 2.0)), 0.0)
        }
        _ => (to, beats),
    };
    if r.hurt_at != bird.seen {
        let is_later = r.hurt_at > bird.seen && now - r.hurt_at < 400;
        bird.seen = r.hurt_at;
        if is_later {
            bird.hurt = 1.0;
            show.stage.thump(0.6);
            for _ in 0..22 {
                let c = &mut show.fx.chance;
                let (off, size) = (c.direction() * v(1.6, 0.6, 1.0), c.range(0.06, 0.12));
                show.fx.flake(bird.at + off, off * 1.6 + Vec3::Y * 2.2, size, 2.0, v(0.16, 0.34, 0.90), true);
            }
        }
    }
    bird.hurt = (bird.hurt - dt * 2.6).max(0.0);
    if r.mood == Soars::Stunned && is_first {
        show.stage.thump(1.0);
        for k in 0..36 {
            let away = polar(k as f32 * TAU / 36.0, 1.0, 0.0);
            show.fx.dust(nest + away * v(2.4, 0.0, 1.4) + Vec3::Y * 0.12, away * 3.0 + Vec3::Y * 0.5, 0.36, 1.4, 0.5, v(0.72, 0.66, 0.70));
        }
    }
    bird.at = bird.at.lerp(to, 1.0 - (-dt * pace).exp());
    bird.yaw = turns(bird.yaw, yaw, dt, 8.0);
    bird.fold = glides(bird.fold, fold, dt, 9.0);

    let shudder = v((clock * 77.0).sin(), 0.0, (clock * 69.0).cos()) * 0.07 * bird.hurt;
    let whole = Transform::from_translation(bird.at + shudder).with_rotation(Quat::from_rotation_y(bird.yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll)).with_scale(Vec3::splat(LARGE));
    let beat = 0.10 + 0.55 * (clock * beats).sin() * if beats > 0.0 { 1.0 } else { 0.0 } - if matches!(r.mood, Soars::Stunned) { 0.35 } else { 0.0 };
    let wing = |side: f32| Transform::from_xyz(side * 0.36, 0.20, 0.30).with_rotation(Quat::from_rotation_y(side * 1.1 * bird.fold) * Quat::from_rotation_z(side * beat));
    let nods = Quat::from_rotation_x(-pitch * 0.6 + 0.08 * (clock * 1.9).sin()) * Quat::from_rotation_y(0.18 * (clock * 1.1).sin());
    let head = Transform::from_xyz(0.0, 0.42, 1.28).with_rotation(nods);
    let beak = head * Transform::from_xyz(0.0, 0.0, 0.40).with_rotation(Quat::from_rotation_x(0.10 + 0.60 * gape));
    let tail = Transform::from_xyz(0.0, 0.05, -1.25).with_rotation(Quat::from_rotation_x(0.12 * (clock * 2.3).sin()));
    for (part, place) in bird.parts.into_iter().zip([HERE, head, head, beak, wing(-1.0), wing(1.0), tail]) {
        show.set(part, whole * place);
    }
    let kit = show.kit;
    let looks = &kit.ideas.perils.aloft;
    show.tint(bird.parts[2], if is_dead { &looks.empty } else if r.is_angry() || r.mood == Soars::Dives { &looks.angry } else { &looks.calm });
    // A shadow on the ground, in line with where it will come from.
    let low = v(bird.at.x, 0.035, bird.at.z);
    let is_low = r.mood == Soars::Stunned || is_dead;
    show.set(bird.shade, if is_low { NOWHERE } else { Transform::from_translation(low).with_rotation(Quat::from_rotation_y(bird.yaw)).with_scale(Vec3::splat(LARGE * 0.9)) });

    match r.mood {
        Soars::Calls if !is_dead => {
            show.stage.shine(bird.at - Vec3::Y * 0.8, v(0.55, 0.80, 1.0), 90_000.0 * smooth(since / 0.8));
            if show.chance(26.0) {
                let side = if show.fx.chance.unit() < 0.5 { -1.0 } else { 1.0 };
                let from = whole * v(side * show.fx.chance.range(0.8, 2.3), 0.2, 0.0);
                let to = from + show.fx.chance.direction() * 1.1;
                flash(show, known, from, to, 1.0, 0.08);
            }
        }
        Soars::Dives if since * 1000.0 > StrikeKind::Dive.warns() as f32 => {
            show.stage.thump(0.10);
            for _ in 0..3 {
                let c = &mut show.fx.chance;
                let off = c.direction() * v(1.4, 0.2, 1.4);
                show.fx.dust(v(bird.at.x, 0.15, bird.at.z) + off, off * 1.4 + Vec3::Y * 0.8, 0.26, 0.9, 0.4, v(0.70, 0.62, 0.66));
            }
        }
        Soars::Stunned if !is_dead => {
            // It sees stars, and what it had called runs over it.
            for k in 0..5 {
                let t = clock * 2.6 + k as f32 * TAU / 5.0;
                if show.chance(26.0) {
                    show.fx.spark(whole * v(0.0, 1.15, 1.35) + polar(t, 0.60, 0.0), Vec3::Y * 0.6, 0.30, 0.050, v(24.0, 18.0, 4.0));
                }
            }
            if show.chance(8.0) {
                let off = show.fx.chance.direction() * v(2.0, 0.4, 0.8);
                flash(show, known, bird.at + off, bird.at + off * 0.4 + Vec3::Y * 0.7, 1.0, 0.09);
            }
        }
        _ => {}
    }
    if died.is_some_and(|s| s < 2.8) && show.chance(9.0) {
        let off = show.fx.chance.direction() * v(2.0, 0.6, 1.0);
        show.fx.burst(bird.at + off, 34, 6.0, v(12.0, 22.0, 34.0));
        flash(show, known, bird.at + off, bird.at + off + Vec3::Y * 9.0, 1.0, 0.14);
        show.stage.thump(0.5);
    }
    known.bird = Some(bird);
}

/// The hook of the grapnel, and its rope.
fn reel(show: &mut Show, rules: &Rules, known: &mut Known) {
    let is_out = |key: &(i64, usize)| rules.hooks.iter().any(|h| (h.since, h.owner) == *key && rules.now < h.ends());
    known.hooks.retain(|key, both| is_out(key) || { both.iter().for_each(|e| show.commands.entity(*e).despawn()); false });
    for h in rules.hooks.iter().filter(|h| rules.now < h.ends()) {
        let key = (h.since, h.owner);
        if !known.hooks.contains_key(&key) {
            let both = [show.put(|l| &l.rope, NOWHERE), show.put(|l| &l.hook, NOWHERE)];
            known.hooks.insert(key, both);
        }
        let [rope, claw] = known.hooks[&key];
        let (from, to) = (show.stage.middle(h.from) + Vec3::Y * 0.42, show.stage.middle(h.to) + Vec3::Y * 0.42);
        let out = ((rules.now - h.since) as f32 / (h.holds_at() - h.since).max(1) as f32).clamp(0.0, 1.0);
        let back = ((rules.now - h.holds_at()) as f32 / (h.ends() - h.holds_at()).max(1) as f32).clamp(0.0, 1.0);
        // Whoever is pulled gets to the hook, or else the hook comes back.
        let (hand, tip) = match h.reels {
            Some(land) => (from.lerp(show.stage.middle(land) + Vec3::Y * 0.42, back), to),
            None => (from, from.lerp(to, out).lerp(from, back)),
        };
        let tip = if back > 0.0 { tip } else { from.lerp(to, out) };
        show.set(rope, along(hand, tip, 1.0));
        show.set(claw, Transform::from_translation(tip).with_rotation(Quat::from_rotation_y(turn_to(h.dir)) * Quat::from_rotation_x(-PI / 2.0)).with_scale(Vec3::splat(1.5)) * Transform::from_xyz(0.0, 0.40, -0.05));
        if (0.0..0.12).contains(&back) && out >= 1.0 && show.chance(90.0) {
            show.fx.burst(to, 6, 3.5, v(26.0, 20.0, 9.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for (name, shape) in [
            ("brazier", brazier()), ("engine", engine()), ("rod", rod()), ("its light", rod_light()), ("bolt", bolt(1)), ("streak", streak()), ("grapnel", grapnel()), ("hook", hook()), ("cap", cap()), ("scarf", scarf()),
            ("body", roc_body()), ("head", roc_head()), ("eyes", roc_eyes()), ("beak", roc_beak()), ("wing", roc_wing()), ("tail", roc_tail()), ("shade", shade()),
        ] {
            shape.check_faces(name, 20_000);
        }
        for (name, parts) in [("Gremlin", gremlin()), ("Buzzard", buzzard())] {
            for (shape, limb, _) in parts {
                shape.check_faces(&format!("{name} {limb:?}"), 12_000);
            }
        }
    }
}
