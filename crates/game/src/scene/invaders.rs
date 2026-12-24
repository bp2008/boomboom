//! Those who live on the planet of the co-op levels: a small one that comes in numbers, a large one, and the one that
//! waits at the end, which plays like a player and so is one, but has a body of its own.

use super::{
    creatures::{Limb, Parts},
    fx::{EMBER, FROST, Fx},
    kit::{Kit, turn_along, turn_to},
    models::{STILL, polar, v},
    shape::{Paint, Shape, lit},
    stage::{Stage, solid, turn_between},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{ItemKind, Level};
use std::f32::consts::{PI, TAU};

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}

/// Where the eyes of somebody's head are, and how large.
pub type Eyes = &'static [(f32, f32, f32, f32)];
pub const RAIDER_EYES: Eyes = &[(0.075, 0.085, 0.165, 0.032), (0.118, 0.115, 0.110, 0.020)];
pub const BRUTE_EYES: Eyes = &[(0.062, 0.060, 0.182, 0.026), (0.112, 0.085, 0.140, 0.020)];
const BOSS_EYES: Eyes = &[(0.070, 0.085, 0.172, 0.027), (0.125, 0.120, 0.128, 0.018)];

/// A muscle: a ball that is longer than it is wide, from one place to another.
fn muscle(s: &mut Shape, from: Vec3, to: Vec3, wide: f32, paint: Paint, shades: (f32, f32)) {
    let along = to - from;
    let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
    s.ball((from + to) / 2.0, v(wide, along.length() * 0.62, wide), turn, 8, paint, shades);
}

/// Bent, quick and thin, with blades instead of hands.
pub fn raider() -> Parts {
    let skin = move |n: Vec3| (Paint::Scale, lit(0.02, 0.95, n));
    let mut body = Shape::default();
    body.tube(
        &[(v(0.0, -0.05, -0.08), 0.0), (v(0.0, -0.02, -0.07), 0.10), (v(0.0, 0.08, -0.02), 0.085), (v(0.0, 0.20, 0.05), 0.125), (v(0.0, 0.30, 0.10), 0.135), (v(0.0, 0.37, 0.14), 0.07), (v(0.0, 0.41, 0.17), 0.05)],
        20,
        |a, _| 1.0 + 0.18 * (2.0 * a).cos(),
        |u, t, _, n| if (0.10..0.40).contains(&u) && t > 0.2 && t < 0.85 { (Paint::Belly, lit(0.05, 0.75, n) - 0.12 * ((t * 40.0).sin() > 0.3) as u8 as f32) } else { skin(n) },
    );
    // Plates along the back, that end in points.
    for k in 0..5 {
        let t = k as f32 / 4.0;
        let from = v(0.0, 0.04 + 0.30 * t, -0.11 + 0.12 * t);
        body.crystal(from, from + v(0.0, 0.10, -0.13 - 0.05 * (t * PI).sin()), 0.045, Paint::Carapace, (0.1, 1.0));
    }
    let mut head = Shape::default();
    head.tube(
        &[(v(0.0, 0.14, -0.30), 0.0), (v(0.0, 0.14, -0.28), 0.03), (v(0.0, 0.13, -0.14), 0.085), (v(0.0, 0.09, 0.0), 0.120), (v(0.0, 0.055, 0.12), 0.105), (v(0.0, 0.02, 0.20), 0.060), (v(0.0, 0.01, 0.225), 0.0)],
        20,
        |a, _| 1.0 + 0.14 * (2.0 * a).cos(),
        |_, _, _, n| skin(n),
    );
    // Horns that sweep back.
    for side in [-1.0, 1.0] {
        head.tube(&[(v(side * 0.09, 0.14, -0.02), 0.040), (v(side * 0.16, 0.23, -0.12), 0.030), (v(side * 0.17, 0.27, -0.27), 0.0)], 8, |_, _| 1.0, |_, _, _, n| (Paint::Carapace, lit(0.1, 1.0, n)));
        // And jaws that open to the sides.
        head.tube(&[(v(side * 0.05, -0.01, 0.13), 0.028), (v(side * 0.085, -0.04, 0.22), 0.022), (v(side * 0.025, -0.055, 0.30), 0.0)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Fang, lit(0.1, 0.9, n)));
    }
    let arm = |side: f32| {
        let mut s = Shape::default();
        let (elbow, wrist) = (v(side * 0.15, -0.10, 0.02), v(side * 0.13, -0.10, 0.20));
        s.tube(&[(Vec3::ZERO, 0.0), (v(0.0, 0.01, 0.0), 0.050), (elbow * 0.6, 0.038), (elbow, 0.042), (elbow.lerp(wrist, 0.5), 0.036), (wrist, 0.030)], 10, |_, _| 1.0, |_, _, _, n| skin(n));
        // The blade.
        s.sheet(
            10,
            8,
            |u, t| {
                let (sin, cos) = if u >= 1.0 { (0.0, 1.0) } else { (u * TAU).sin_cos() };
                let middle = wrist + v(-side * 0.10 * t * t, 0.16 * (t * 2.6).sin() - 0.10 * t, 0.34 * t);
                middle + v(0.010 * cos, 0.050 * (1.0 - t).powf(0.7) * sin, 0.0)
            },
            |_, t, _, n| (Paint::Fang, lit(0.1, 0.9, n) * (0.55 + 0.45 * t)),
        );
        s
    };
    let leg = |side: f32| {
        let mut s = Shape::default();
        let (knee, heel, toe) = (v(side * 0.06, -0.13, 0.13), v(side * 0.05, -0.25, -0.05), v(side * 0.06, -0.385, 0.05));
        s.tube(&[(v(0.0, 0.03, 0.0), 0.0), (Vec3::ZERO, 0.068), (knee * 0.6, 0.058), (knee, 0.038), (heel, 0.028), (toe, 0.034)], 10, |_, _| 1.0, |_, _, _, n| skin(n));
        for k in 0..3 {
            s.crystal(toe, toe + v((k as f32 - 1.0) * 0.075, -0.012, 0.12), 0.022, Paint::Carapace, (0.1, 0.9));
        }
        s
    };
    let mut tail = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=14).map(|k| k as f32 / 14.0).map(|t| (v(0.10 * (t * 5.0).sin() * t, 0.10 * (t * 3.6).sin(), -0.50 * t), 0.055 * (1.0 - t).powf(0.8))).collect();
    tail.tube(&path, 8, |_, t| 1.0 + 0.10 * (t * 70.0).sin(), |_, _, _, n| skin(n));
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.42, 0.0)), (head, Limb::Head, at(0.0, 0.82, 0.19)), (tail, Limb::Tail, at(0.0, 0.41, -0.10))];
    for side in [-1.0, 1.0] {
        parts.push((arm(side), Limb::Arm(side), at(side * 0.13, 0.72, 0.10)));
        parts.push((leg(side), Limb::Leg(side), at(side * 0.08, 0.40, -0.02)));
    }
    parts
}

/// As wide as it is high, and hits with its fists.
pub fn brute() -> Parts {
    let skin = move |n: Vec3| (Paint::Welt, lit(0.0, 0.92, n));
    let mut body = Shape::default();
    body.tube(
        &[(v(0.0, -0.06, 0.0), 0.0), (v(0.0, -0.04, 0.0), 0.15), (v(0.0, 0.08, 0.01), 0.17), (v(0.0, 0.22, 0.02), 0.235), (v(0.0, 0.34, 0.02), 0.245), (v(0.0, 0.43, 0.0), 0.16), (v(0.0, 0.46, 0.0), 0.0)],
        24,
        |a, _| 1.0 + 0.16 * (2.0 * a).cos(),
        |u, t, _, n| if (0.13..0.37).contains(&u) && t < 0.75 && t > 0.15 { (Paint::Belly, lit(0.0, 0.70, n) - 0.14 * ((t * 34.0).sin() > 0.4) as u8 as f32) } else { skin(n) },
    );
    for side in [-1.0, 1.0] {
        muscle(&mut body, v(side * 0.05, 0.30, 0.17), v(side * 0.21, 0.36, 0.13), 0.085, Paint::Welt, (0.1, 0.95));
        // A shell over the shoulders, with spikes.
        body.ball(v(side * 0.20, 0.42, -0.04), v(0.145, 0.10, 0.155), Quat::from_rotation_z(side * -0.35), 9, Paint::Carapace, (0.05, 1.0));
        for (x, y, z, long) in [(0.24, 0.48, -0.02, 0.19), (0.16, 0.51, -0.08, 0.15), (0.29, 0.43, -0.10, 0.13)] {
            let from = v(side * x, y, z);
            body.crystal(from, from + v(side * 0.45, 0.9, -0.25).normalize() * long, 0.036, Paint::Bone, (0.1, 0.95));
        }
    }
    let mut head = Shape::default();
    head.ball(v(0.0, 0.05, 0.04), v(0.145, 0.125, 0.150), STILL, 10, Paint::Welt, (0.0, 0.95));
    head.ball(v(0.0, -0.045, 0.085), v(0.125, 0.065, 0.115), STILL, 8, Paint::Welt, (0.0, 0.8));
    head.ball(v(0.0, -0.005, 0.165), v(0.090, 0.028, 0.040), STILL, 6, Paint::Maw, (0.0, 0.5));
    // A brow of bone, and tusks.
    head.tube(&[(v(-0.15, 0.09, 0.10), 0.0), (v(-0.12, 0.105, 0.145), 0.030), (v(0.0, 0.115, 0.180), 0.034), (v(0.12, 0.105, 0.145), 0.030), (v(0.15, 0.09, 0.10), 0.0)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.0, 0.85, n)));
    for side in [-1.0, 1.0] {
        head.tube(&[(v(side * 0.075, -0.045, 0.17), 0.026), (v(side * 0.105, 0.0, 0.225), 0.018), (v(side * 0.095, 0.06, 0.235), 0.0)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Fang, lit(0.1, 0.95, n)));
        head.tube(&[(v(side * 0.12, 0.10, 0.02), 0.042), (v(side * 0.22, 0.16, 0.0), 0.034), (v(side * 0.26, 0.27, 0.04), 0.0)], 8, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.0, 0.9, n)));
    }
    let arm = |side: f32| {
        let mut s = Shape::default();
        let (elbow, fist) = (v(side * 0.13, -0.19, 0.0), v(side * 0.10, -0.35, 0.13));
        s.ball(Vec3::ZERO, v(0.105, 0.105, 0.105), STILL, 8, Paint::Welt, (0.0, 0.95));
        muscle(&mut s, Vec3::ZERO, elbow, 0.083, Paint::Welt, (0.0, 0.9));
        muscle(&mut s, elbow * 0.9, fist, 0.092, Paint::Welt, (0.0, 0.9));
        s.ball(fist, v(0.098, 0.090, 0.100), STILL, 8, Paint::Welt, (0.0, 0.85));
        // Bone around the lower arm, and on its knuckles.
        for k in 0..3 {
            let from = elbow.lerp(fist, 0.25 + 0.22 * k as f32) + v(side * 0.06, 0.04, 0.0);
            s.crystal(from, from + v(side * 0.07, 0.06, -0.05), 0.030, Paint::Bone, (0.1, 0.9));
            s.crystal(fist + v((k as f32 - 1.0) * 0.050, 0.015, 0.075), fist + v((k as f32 - 1.0) * 0.060, 0.020, 0.140), 0.022, Paint::Bone, (0.2, 0.95));
        }
        s
    };
    let leg = |side: f32| {
        let mut s = Shape::default();
        muscle(&mut s, v(0.0, 0.03, 0.0), v(side * 0.03, -0.16, 0.04), 0.100, Paint::Welt, (0.0, 0.85));
        muscle(&mut s, v(side * 0.03, -0.12, 0.03), v(side * 0.03, -0.30, 0.0), 0.075, Paint::Welt, (0.0, 0.8));
        s.ball(v(side * 0.03, -0.325, 0.05), v(0.085, 0.045, 0.125), STILL, 7, Paint::Welt, (0.0, 0.7));
        for k in 0..3 {
            let from = v(side * 0.03 + (k as f32 - 1.0) * 0.052, -0.33, 0.14);
            s.crystal(from, from + v(0.0, -0.02, 0.07), 0.024, Paint::Bone, (0.1, 0.9));
        }
        s
    };
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.42, 0.0)), (head, Limb::Head, at(0.0, 0.83, 0.12))];
    for side in [-1.0, 1.0] {
        parts.push((arm(side), Limb::Arm(side), at(side * 0.29, 0.76, 0.02)));
        parts.push((leg(side), Limb::Leg(side), at(side * 0.13, 0.36, 0.0)));
    }
    parts
}

/// All muscle, from the neck down.
pub fn boss() -> Parts {
    let skin = (0.0, 0.95);
    let mut body = Shape::default();
    // From a narrow waist to shoulders that hardly fit between two walls.
    body.tube(
        &[(v(0.0, -0.05, 0.0), 0.0), (v(0.0, -0.04, 0.0), 0.120), (v(0.0, 0.06, 0.0), 0.115), (v(0.0, 0.17, 0.0), 0.140), (v(0.0, 0.29, 0.0), 0.185), (v(0.0, 0.37, -0.01), 0.170), (v(0.0, 0.43, -0.01), 0.090), (v(0.0, 0.47, 0.01), 0.075), (v(0.0, 0.50, 0.02), 0.0)],
        26,
        |a, _| 1.0 + 0.24 * (2.0 * a).cos(),
        |_, _, _, n| (Paint::Brawn, lit(skin.0, skin.1, n)),
    );
    for side in [-1.0, 1.0] {
        // Chest, belly, flanks and what is between neck and shoulders.
        body.ball(v(side * 0.088, 0.305, 0.105), v(0.100, 0.070, 0.058), Quat::from_rotation_z(side * 0.18), 9, Paint::Belly, (0.0, 0.92));
        for (k, wide) in [(0, 0.046), (1, 0.044), (2, 0.040)] {
            body.ball(v(side * 0.042, 0.215 - 0.066 * k as f32, 0.118 - 0.010 * k as f32), v(wide, 0.032, 0.030), STILL, 7, Paint::Belly, (0.0, 0.85));
        }
        muscle(&mut body, v(side * 0.105, 0.07, 0.055), v(side * 0.150, 0.23, 0.045), 0.040, Paint::Brawn, (0.05, 0.9));
        muscle(&mut body, v(side * 0.06, 0.47, -0.02), v(side * 0.20, 0.39, -0.02), 0.058, Paint::Brawn, skin);
        muscle(&mut body, v(side * 0.10, 0.36, -0.12), v(side * 0.13, 0.18, -0.10), 0.080, Paint::Brawn, skin);
        // Spikes out of its back.
        for k in 0..3 {
            let from = v(side * (0.07 + 0.025 * k as f32), 0.40 - 0.10 * k as f32, -0.14);
            body.crystal(from, from + v(side * 0.05, 0.11, -0.15), 0.034, Paint::Bone, (0.05, 0.95));
        }
    }
    // A belt with a skull on it, and what hangs from it.
    body.tube(&(0..=20).map(|k| k as f32 / 20.0).map(|t| (polar(t * TAU, 1.0, 0.0) * v(0.156, 1.0, 0.128) - Vec3::Y * 0.005, 0.026)).collect::<Vec<_>>(), 8, |_, _| 1.0, |_, _, _, n| (Paint::Cabinet, lit(0.0, 0.8, n)));
    body.ball(v(0.0, 0.005, 0.145), v(0.044, 0.042, 0.030), STILL, 8, Paint::Bone, (0.05, 1.0));
    for side in [-1.0, 1.0] {
        body.ball(v(side * 0.017, 0.012, 0.170), v(0.012, 0.012, 0.008), STILL, 5, Paint::Hollow, (0.0, 0.3));
    }
    for (z, turn) in [(0.120, 0.0), (-0.115, PI)] {
        for k in 0..5 {
            let x = (k as f32 - 2.0) * 0.036;
            body.leaf(v(x, -0.01, z), v(x * 0.35, -0.19 + 0.02 * (k as f32 - 2.0).abs(), if turn == 0.0 { 0.025 } else { -0.025 }), 0.062, v(0.0, 0.5, if turn == 0.0 { 1.0 } else { -1.0 }), Paint::Rust, (0.10, 0.75));
        }
    }

    let mut head = Shape::default();
    head.ball(v(0.0, 0.085, 0.02), v(0.130, 0.125, 0.140), STILL, 11, Paint::Brawn, skin);
    head.ball(v(0.0, -0.005, 0.070), v(0.105, 0.070, 0.105), STILL, 9, Paint::Brawn, (0.0, 0.85));
    head.ball(v(0.0, 0.012, 0.145), v(0.070, 0.030, 0.036), STILL, 7, Paint::Maw, (0.0, 0.5));
    for k in 0..6 {
        let x = (k as f32 - 2.5) * 0.022;
        head.crystal(v(x, 0.036, 0.166 - x.abs() * 0.35), v(x, 0.004, 0.176 - x.abs() * 0.35), 0.010, Paint::Fang, (0.2, 1.0));
    }
    // It looks angry, because it is.
    for side in [-1.0, 1.0] {
        head.tube(&[(v(side * 0.015, 0.095, 0.168), 0.020), (v(side * 0.075, 0.120, 0.158), 0.026), (v(side * 0.135, 0.158, 0.095), 0.0)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Brawn, lit(0.0, 0.75, n)));
        // Horns like those of a bull.
        let horn: Vec<(Vec3, f32)> = (0..=9).map(|k| k as f32 / 9.0).map(|t| (v(side * (0.10 + 0.22 * (t * 1.9).sin()), 0.14 + 0.24 * t * t, -0.01 + 0.14 * t), 0.048 * (1.0 - t).powf(0.7) * (1.0 + 0.06 * (t * 40.0).sin()))).collect();
        head.tube(&horn, 10, |_, _| 1.0, |_, t, _, n| (Paint::Bone, lit(0.0, 0.35 + 0.6 * t, n)));
        head.tube(&[(v(side * 0.055, -0.03, 0.140), 0.022), (v(side * 0.075, 0.015, 0.190), 0.017), (v(side * 0.066, 0.065, 0.196), 0.0)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Fang, lit(0.1, 1.0, n)));
    }
    for k in 0..4 {
        let from = v(0.0, 0.20 - 0.035 * k as f32, 0.02 - 0.05 * k as f32);
        head.crystal(from, from + v(0.0, 0.07, -0.05), 0.024, Paint::Bone, (0.1, 0.9));
    }

    let arm = |side: f32| {
        let mut s = Shape::default();
        let (elbow, fist) = (v(side * 0.125, -0.165, -0.01), v(side * 0.105, -0.300, 0.125));
        s.ball(v(side * 0.015, 0.015, 0.0), v(0.105, 0.100, 0.108), STILL, 9, Paint::Brawn, skin);
        // Biceps and triceps, a lower arm like a club, and a bracer around it.
        muscle(&mut s, v(side * 0.02, -0.01, 0.030), elbow + v(0.0, 0.02, 0.030), 0.066, Paint::Brawn, skin);
        muscle(&mut s, v(side * 0.03, -0.01, -0.030), elbow + v(0.0, 0.01, -0.025), 0.060, Paint::Brawn, (0.0, 0.85));
        muscle(&mut s, elbow, fist, 0.076, Paint::Brawn, skin);
        let (from, to) = (elbow.lerp(fist, 0.42), elbow.lerp(fist, 0.86));
        s.tube(&[(from, 0.074), (from, 0.086), (from.lerp(to, 0.5), 0.078), (to, 0.084), (to, 0.068)], 14, |_, _| 1.0, |_, _, _, n| (Paint::Gold, lit(0.0, 0.8, n)));
        s.ball(fist + v(0.0, -0.012, 0.025), v(0.074, 0.070, 0.074), STILL, 8, Paint::Brawn, skin);
        for k in 0..4 {
            s.ball(fist + v((k as f32 - 1.5) * 0.034, 0.008, 0.088), v(0.021, 0.030, 0.021), STILL, 5, Paint::Brawn, (0.1, 1.0));
        }
        // Spikes on the shoulder.
        for (x, z) in [(0.03, 0.0), (0.075, 0.04), (0.075, -0.045)] {
            let from = v(side * x, 0.085, z);
            s.crystal(from, from + v(side * 0.07, 0.12, z * 0.6), 0.030, Paint::Bone, (0.05, 0.95));
        }
        s
    };
    let leg = |side: f32| {
        let mut s = Shape::default();
        let (knee, foot) = (v(side * 0.045, -0.175, 0.035), v(side * 0.050, -0.340, 0.0));
        muscle(&mut s, v(0.0, 0.03, 0.0), knee, 0.090, Paint::Brawn, (0.0, 0.9));
        muscle(&mut s, knee + v(0.0, 0.03, -0.01), foot, 0.066, Paint::Brawn, (0.0, 0.85));
        s.ball(knee + v(0.0, 0.0, 0.045), v(0.045, 0.048, 0.030), STILL, 7, Paint::Bone, (0.0, 0.85));
        s.ball(foot + v(0.0, -0.008, 0.045), v(0.068, 0.040, 0.110), STILL, 7, Paint::Brawn, (0.0, 0.8));
        for k in 0..3 {
            let from = foot + v((k as f32 - 1.0) * 0.042, -0.012, 0.125);
            s.crystal(from, from + v(0.0, -0.014, 0.060), 0.020, Paint::Bone, (0.1, 0.9));
        }
        s
    };
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.40, 0.0)), (head, Limb::Head, at(0.0, 0.875, 0.035))];
    for side in [-1.0, 1.0] {
        parts.push((arm(side), Limb::Arm(side), at(side * 0.225, 0.755, 0.0)));
        parts.push((leg(side), Limb::Leg(side), at(side * 0.090, 0.385, 0.0)));
    }
    parts
}

/// How much larger than a player it is.
const SIZE: f32 = 1.95;

/// The body of the boss.
#[derive(Component)]
pub struct Boss {
    spot: Vec2,
    walk: f32,
    moving: f32,
    facing: f32,
    health: i32,
    hurt: f32,
    fallen: f32,
    /// Seconds since it has put something down or used something.
    acted: f32,
    bombs: usize,
    /// When his gun is loaded, and how much it still kicks.
    ready: i64,
    kick: f32,
}

/// The block of ice around it, while it is frozen.
#[derive(Component)]
pub struct Block;

/// Glows on both sides of a head.
pub fn put_eyes(head: &mut ChildSpawnerCommands, kit: &Kit, eyes: Eyes) {
    for (x, y, z, r) in eyes {
        for side in [-1.0, 1.0] {
            head.spawn((solid(&kit.ball, &kit.glaring, Transform::from_xyz(side * x, *y, *z).with_scale(Vec3::splat(*r))), NotShadowCaster));
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    kit: Res<Kit>,
    mut bosses: Query<(&mut Boss, &mut Transform, &Children), Without<Limb>>,
    mut limbs: Query<(&Limb, &super::creatures::Home, &mut Transform), Without<Boss>>,
    mut blocks: Query<&mut Visibility, With<Block>>,
    mut shown: Local<Option<Entity>>,
    mut revived: Local<Vec<(i32, i64)>>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let spots = round.spots();
    let (dt, clock, now) = (stage.dt, stage.clock, rules.now);

    // --- Whoever comes back ---
    let is_same = *shown == Some(root);
    let people: Vec<(i32, i64)> = rules.players.iter().map(|p| (p.health, p.safe_until)).collect();
    if rules.coop.is_some() && is_same && revived.len() == people.len() {
        for (i, (old, new)) in revived.iter().zip(&people).enumerate() {
            let at = stage.place(spots.players[i]);
            if old.0 <= 0 && new.0 > 0 {
                for _ in 0..46 {
                    let away = fx.chance.direction() * Vec3::new(1.0, 0.0, 1.0);
                    let up = fx.chance.range(1.5, 5.0);
                    fx.spark(at + away * 0.4, away * 0.5 + Vec3::Y * up, 0.9, 0.016, Vec3::new(16.0, 13.0, 5.0));
                }
                fx.burst(at + Vec3::Y * 0.6, 24, 4.0, Vec3::new(10.0, 14.0, 22.0));
            }
            // Until then, a light is with them.
            if new.0 > 0 && new.1 > now {
                stage.shine(at + Vec3::Y * 1.5, Vec3::new(1.0, 0.85, 0.45), 9_000.0);
                if fx.chance.unit() < dt * 30.0 {
                    let away = Quat::from_rotation_y(clock * 7.0) * Vec3::X * 0.42;
                    fx.spark(at + away + Vec3::Y * 0.1, Vec3::Y * 1.6, 0.6, 0.012, Vec3::new(14.0, 11.0, 4.0));
                }
            }
        }
    }
    *revived = people;

    // --- The boss ---
    let Some((i, player)) = rules.players.iter().enumerate().find(|(_, p)| p.is_boss()) else {
        *shown = Some(root);
        return;
    };
    let spot = spots.players[i];
    let is_captain = rules.level == Level::PirateCoop;
    let is_held = rules.are_foes_held() && player.is_alive();
    let (dt, clock) = if is_held { (0.0, stage.foes_clock) } else { (dt, clock) };
    if is_held {
        super::creatures::tick_around(&mut fx, stage.place(spot) + Vec3::Y * 1.1, stage.dt * 3.0);
    }
    if !is_same {
        *shown = Some(root);
        let boss = Boss { spot, walk: 0.0, moving: 0.0, facing: turn_to(player.facing), health: player.health, hurt: 0.0, fallen: 0.0, acted: 9.0, bombs: 0, ready: player.relic_ready, kick: 0.0 };
        let looks = &kit.ideas;
        commands.spawn((boss, Transform::from_translation(stage.place(spot)), Visibility::Inherited, ChildOf(root))).with_children(|p| {
            for (mesh, limb, home) in if is_captain { &looks.captain } else { &looks.boss } {
                let mut part = p.spawn((*limb, super::creatures::Home::at(*home), solid(mesh, &looks.painted, *home)));
                if *limb == Limb::Head && !is_captain {
                    part.with_children(|h| put_eyes(h, &kit, BOSS_EYES));
                }
            }
            p.spawn((Block, Visibility::Hidden, solid(&kit.chunk, &kit.ice, Transform::from_xyz(0.0, 0.52, 0.0).with_scale(Vec3::new(0.86, 1.12, 0.62)))));
        });
        return;
    }
    let Ok((mut b, mut place, children)) = bosses.single_mut() else { return };
    let gap = spot - b.spot;
    let went = if gap.length() > 1.6 { 0.0 } else if rules.is_smooth() { gap.length() } else { gap.length() * (1.0 - (-dt * 22.0).exp()) };
    let way = gap.normalize_or_zero() * went;
    b.spot = if gap.length() > 1.6 { spot } else { b.spot + way };
    let steps = |walk: f32| (walk / PI).floor();
    let step = steps(b.walk);
    b.walk += went * 4.4;
    if steps(b.walk) != step && player.is_alive() {
        // The ground knows that it is there.
        let foot = stage.place(b.spot) + Vec3::Y * 0.04;
        for _ in 0..4 {
            let away = fx.chance.direction() * Vec3::new(1.0, 0.15, 1.0);
            fx.puff(foot + away * 0.2, away * 0.7, 0.10, 0.6, 0.35);
        }
        stage.thump(0.10);
    }
    let speed = if dt > 0.0 { went / dt } else { 0.0 };
    b.moving += (speed.min(1.0) - b.moving) * (dt * 12.0).min(1.0);
    b.facing += turn_between(b.facing, turn_along(player.facing, way)) * (dt * 13.0).min(1.0);
    if player.health < b.health {
        b.hurt = 0.4;
        fx.burst(stage.place(b.spot) + Vec3::Y * 1.0, 22, 4.5, if is_captain { Vec3::new(22.0, 9.0, 2.0) } else { Vec3::new(7.0, 18.0, 2.0) });
    }
    b.health = player.health;
    b.hurt = (b.hurt - stage.dt).max(0.0);
    let bombs = rules.bombs.iter().filter(|bomb| bomb.owner == i).count();
    b.acted = if bombs > b.bombs { 0.0 } else { b.acted + dt };
    b.bombs = bombs;
    // His gun kicks.
    if player.relic_ready > b.ready {
        b.kick = 1.0;
    }
    (b.ready, b.kick) = (player.relic_ready, (b.kick - dt * 3.0).max(0.0));
    let is_frozen = player.is_frozen(now);
    let slips = player.slipping.is_some() && is_frozen;
    let was = b.fallen;
    let speed = if player.is_alive() && !slips { -4.0 } else if slips { 6.0 } else { 0.9 };
    b.fallen = (b.fallen + dt * speed).clamp(0.0, 1.0);
    let since = rules.coop.as_ref().map_or(9.0, |c| (now - c.since) as f32 / 1000.0);
    // It roars at whoever comes in, and once more when it falls.
    let roar = (1.0 - ((since - 1.3) / 0.9).powi(2)).clamp(0.0, 1.0);
    if roar > 0.0 && player.is_alive() {
        stage.thump(0.5 * roar);
    }

    let mut at = stage.place(b.spot);
    let mut turn = Quat::from_rotation_y(b.facing);
    let swings = super::perils::swinging(&stage, rules);
    if let Some([on, top]) = swings {
        // Hangs on a rope, with his feet ahead.
        at = on;
        turn = Quat::from_rotation_arc(Vec3::Y, (top - on).normalize_or(Vec3::Y)) * turn;
    }
    if slips {
        turn = Quat::from_rotation_y(clock * 7.0) * Quat::from_rotation_x(-PI / 2.0 * b.fallen);
        at.y += 0.30 * b.fallen;
    } else if b.fallen > 0.0 {
        // Like a tree, to the side, as from above it would hardly be seen that it lies on its back.
        let t = b.fallen * b.fallen;
        turn = Quat::from_rotation_y(0.25) * Quat::from_rotation_z(-PI / 2.0 * t) * Quat::from_rotation_x(-0.55 * t);
        at += Vec3::new(-0.75 * t, 0.42 * t, 0.0);
        if was < 0.97 && b.fallen >= 0.97 && !player.is_alive() {
            stage.thump(1.0);
            for _ in 0..26 {
                let away = fx.chance.direction() * Vec3::new(1.0, 0.1, 1.0);
                fx.puff(at + away * 0.9, away * 2.4 + Vec3::Y * 0.2, 0.22, 1.0, 0.35);
            }
            fx.burst(at + Vec3::Y * 0.5, 50, 6.0, EMBER);
        }
    }
    let lean = Quat::from_rotation_x(-0.30 * (1.0 - b.fallen));
    *place = Transform::from_translation(at).with_rotation(lean * turn).with_scale(Vec3::splat(SIZE));
    if player.is_alive() {
        // Light from above, so that it stands out from everything else in its cave.
        stage.shine_little(at + Vec3::new(0.0, 2.9, 1.9), Vec3::new(1.0, 0.84, 0.66), 15_000.0, 4.6);
    }
    let iced = player.iced && is_frozen;
    for mut visibility in &mut blocks {
        visibility.set_if_neq(if iced { Visibility::Inherited } else { Visibility::Hidden });
    }
    if iced && fx.chance.unit() < dt * 20.0 {
        let off = fx.chance.direction() * 0.7;
        fx.spark(at + off + Vec3::Y * 0.9, off * 0.4 + Vec3::Y, 0.5, 0.014, FROST);
    }
    if player.is_sick() && player.is_alive() && fx.chance.unit() < dt * 8.0 {
        fx.dust(at + Vec3::Y * 1.5, Vec3::Y * 0.5, 0.12, 0.9, 0.4, Vec3::new(0.4, 0.95, 0.2));
    }
    if player.item.kind == ItemKind::Laser && player.item.charges > 0 && fx.chance.unit() < dt * 10.0 {
        fx.spark(at + turn * Vec3::new(0.0, 1.5, 0.4), Vec3::Y * 0.3, 0.4, 0.012, super::fx::LASER);
    }

    // --- Its limbs ---
    let (still, hurt) = (if iced { 0.0 } else { 1.0 - b.moving }, b.hurt / 0.4);
    let swing = b.walk.sin() * b.moving * (1.0 - b.fallen);
    let t = if iced { 0.0 } else { clock };
    let throws = (1.0 - b.acted / 0.35).max(0.0);
    let breath = (t * 2.0).sin() * still;
    let mut parts = limbs.iter_many_mut(children);
    while let Some(Ok((limb, home, mut place))) = parts.fetch_next() {
        let mut to = home.rest();
        to.rotation = match *limb {
            Limb::Body => Quat::from_rotation_y(-swing * 0.14) * Quat::from_rotation_x(0.10 * b.moving - 0.16 * b.kick + 0.25 * throws - 0.30 * roar - hurt * 0.25 + 0.02 * breath),
            Limb::Head => Quat::from_rotation_x(0.08 + 0.02 * breath - 0.45 * roar - hurt * 0.35 + 0.15 * throws) * Quat::from_rotation_y(0.20 * (t * 0.7).sin() * still * (1.0 - roar)),
            Limb::Arm(s) if s < 0.0 && swings.is_some() => Quat::from_rotation_x(-3.0),
            // One arm always has the gun in it.
            Limb::Arm(s) if s > 0.0 && is_captain && player.is_alive() => Quat::from_rotation_x(-1.30 - 0.05 * breath - 0.7 * b.kick * b.kick - 0.6 * roar + swing * 0.06),
            Limb::Arm(s) => {
                let up = Quat::from_rotation_z(s * (0.10 + 0.04 * breath + 1.25 * roar + 0.5 * b.fallen)) * Quat::from_rotation_x(-0.5 * roar);
                up * Quat::from_rotation_x(-swing * s * 0.75 - if s > 0.0 { 1.2 * throws } else { 0.0 } - hurt * 0.4)
            }
            Limb::Leg(s) => Quat::from_rotation_x(swing * s * 0.70) * Quat::from_rotation_z(s * 0.05),
            Limb::Tail | Limb::Frill => STILL,
        };
        if matches!(limb, Limb::Head | Limb::Arm(_)) {
            // They sit on a body that bends.
            to.translation += Vec3::new(0.0, 0.006 * breath, 0.42 * (0.10 * b.moving + 0.25 * throws - 0.30 * roar - hurt * 0.25));
        }
        *place = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boss_has_all_its_parts() {
        let parts = boss();
        for (shape, limb, _) in &parts {
            shape.check(&format!("{limb:?}"));
        }
        assert_eq!(parts.iter().filter(|p| matches!(p.1, Limb::Leg(_) | Limb::Arm(_))).count(), 4);
    }
}
