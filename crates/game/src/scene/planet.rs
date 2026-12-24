//! The things of the alien planet, modelled like those in [`super::models`]. What can be broken is coloured, and
//! what cannot is black. Some of it has parts with a light of their own, which are shapes of their own.

use super::{
    Chance,
    models::{STILL, boulder, polar, v},
    shape::{Paint, Shape, lit},
};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Round the Y axis, for [`Shape::sheet`], whose last corner has to be exactly where the first one is.
fn round(u: f32) -> f32 {
    if u >= 1.0 { 0.0 } else { u * TAU }
}

/// The rock that crystals grow on.
pub fn crystal_bed() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(900));
    boulder(&mut s, &mut c, v(0.0, 0.05, 0.0), v(0.42, 0.17, 0.40), 14, 7, Paint::Plum);
    s
}
pub fn crystals() -> Shape {
    let mut s = Shape::default();
    for (x, z, high, wide, lean) in
        [(0.0, -0.10, 0.86, 0.15, 0.06), (-0.22, 0.04, 0.60, 0.12, 0.34), (0.23, 0.0, 0.66, 0.12, 0.30), (0.08, 0.22, 0.46, 0.10, 0.30), (-0.13, 0.26, 0.34, 0.08, 0.40), (0.31, 0.22, 0.30, 0.07, 0.42), (-0.30, -0.20, 0.44, 0.09, 0.40)]
    {
        let from = v(x * 0.8, 0.02, z * 0.8);
        let to = from + v(x, 0.0, z).normalize_or(Vec3::Z) * lean * high + Vec3::Y * high;
        s.crystal(from, to, wide, Paint::Amethyst, (0.10, 0.90));
    }
    s
}

/// What bombs can break here: crystals, tubes that something lives in, and something asleep.
pub fn growth(look: usize) -> Shape {
    let mut s = Shape::default();
    match look {
        0 => {
            s = crystal_bed();
            s.add(&crystals(), Transform::IDENTITY);
        }
        1 => {
            for (from, to, r) in tubes() {
                tube(&mut s, from, to, r);
            }
        }
        _ => {
            // Something with lobes that is asleep, or so one hopes, with its mouth open.
            s.sheet(54, 16, |u, t| lobes(round(u), t, 0.0), |u, t, _, n| (Paint::Pink, lit(0.0, 0.70, n) * (0.25 + 0.75 * bulge(u * TAU)) - 0.3 * (1.0 - t).powi(4)));
            s.sheet(27, 4, |u, t| lobes(round(u), 1.0, 0.0) * v(1.0 - 0.9 * t, 1.0, 1.0 - 0.9 * t) - Vec3::Y * 0.16 * t, |_, t, _, _| (Paint::Gut, 0.35 - 0.35 * t));
            for k in 0..9 {
                let a = (k as f32 + 0.5) * TAU / 9.0;
                let tip = lobes(a, 1.0, 0.0);
                s.crystal(tip * v(1.12, 1.0, 1.12) - Vec3::Y * 0.02, tip * v(0.62, 1.0, 0.62) + Vec3::Y * 0.10, 0.022, Paint::Fang, (0.1, 0.9));
            }
        }
    }
    s
}

/// The parts of those that glow.
pub fn growth_light(look: usize) -> Shape {
    let mut s = Shape::default();
    match look {
        0 => {
            for k in 0..5 {
                let from = polar(k as f32 * TAU / 5.0 + 0.5, 0.36, 0.05);
                s.crystal(from, from * v(1.22, 1.0, 1.22) + Vec3::Y * 0.17, 0.035, Paint::Mould, (0.3, 1.0));
            }
        }
        1 => {
            for (from, to, r) in tubes() {
                // Something round sits in each of them.
                let along = (to - from).normalize();
                s.ball(to - along * r * 0.62, Vec3::splat(r * 0.50), STILL, 6, Paint::Mould, (0.2, 0.9));
            }
        }
        _ => {
            // In the furrows between the lobes.
            for k in 0..9 {
                let path: Vec<(Vec3, f32)> = (0..=9).map(|i| i as f32 / 9.0).map(|t| (lobes(k as f32 * TAU / 9.0, 0.12 + 0.74 * t, 0.012), 0.021 * (1.0 - (2.0 * t - 1.0).powi(4)))).collect();
                s.tube(&path, 6, |_, _| 1.0, |_, _, _, _| (Paint::Mould, 0.9));
            }
        }
    }
    s
}

/// How far out the lobes of the sleeper are at this angle: 0 in a furrow, and 1 in the middle of one.
fn bulge(angle: f32) -> f32 {
    (angle * 4.5).sin().abs().powf(0.6)
}
/// A place on it, from the ground to its mouth, and a little `out` from there.
fn lobes(angle: f32, t: f32, out: f32) -> Vec3 {
    let r = 0.36 + 0.11 * (t * 2.6 + 0.25).sin() - 0.31 * t.powf(2.6);
    polar(angle, r * (0.86 + 0.14 * bulge(angle)) + out, 0.62 * (t * 1.75).sin() / 0.985)
}

/// From where to where, and how wide.
fn tubes() -> [(Vec3, Vec3, f32); 7] {
    [
        (v(0.0, 0.0, -0.06), v(0.02, 0.74, -0.10), 0.155),
        (v(-0.18, 0.0, -0.12), v(-0.31, 0.54, -0.20), 0.120),
        (v(0.18, 0.0, -0.10), v(0.32, 0.60, -0.15), 0.125),
        (v(-0.14, 0.0, 0.12), v(-0.25, 0.42, 0.18), 0.115),
        (v(0.12, 0.0, 0.14), v(0.20, 0.36, 0.23), 0.110),
        (v(0.0, 0.0, 0.22), v(-0.03, 0.22, 0.34), 0.085),
        (v(0.26, 0.0, 0.06), v(0.40, 0.26, 0.09), 0.075),
    ]
}

/// Open at its end, with a lip.
fn tube(s: &mut Shape, from: Vec3, to: Vec3, r: f32) {
    let along = to - from;
    let inner = along.normalize();
    let path: Vec<(Vec3, f32)> = (0..=8)
        .map(|k| k as f32 / 8.0)
        .map(|t| (from + along * t, r * (0.80 + 0.08 * (t * 19.0).sin() + 0.12 * t * t)))
        .chain([(to + inner * 0.012, r * 1.10), (to + inner * 0.030, r * 1.02), (to + inner * 0.034, r * 0.90)])
        .collect();
    s.tube(&path, 16, |a, _| 1.0 + 0.045 * (a * 8.0).sin(), |_, _, _, n| (Paint::LeafTeal, lit(0.0, 0.85, n)));
    // As far as one can look into it.
    let side = inner.any_orthonormal_vector();
    let other = side.cross(inner);
    s.sheet(
        16,
        4,
        |u, t| {
            let (sin, cos) = round(u).sin_cos();
            to + inner * (0.036 - 1.5 * r * t) + (side * cos + other * sin) * r * (0.91 - 0.86 * t.powi(3))
        },
        |_, t, _, _| (Paint::LeafTeal, 0.30 - 0.30 * t),
    );
}

/// What no bomb will ever break: something that somebody built here, or that grew.
pub fn spire(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(920 + look as u32));
    let hull = |low: f32, high: f32, n: Vec3| (Paint::Carapace, lit(low, high, n));
    match look {
        // A trunk of rings with claws around its top.
        0 => {
            let mut profile = vec![(0.47, 0.0)];
            for k in 0..8 {
                let (y, r) = (0.02 + 0.085 * k as f32, 0.45 - 0.17 * (k as f32 / 7.0).powf(0.7));
                profile.extend([(r - 0.045, y), (r, y + 0.028), (r - 0.012, y + 0.060)]);
            }
            profile.extend([(0.20, 0.71), (0.0, 0.68)]);
            s.turned(&profile, 30, |_, _, _, n| hull(0.05, 0.85, n));
            for k in 0..6 {
                let a = (k as f32 + 0.5) * TAU / 6.0;
                let path: Vec<(Vec3, f32)> = (0..=8).map(|i| i as f32 / 8.0).map(|t| (polar(a, 0.27 + 0.16 * (t * 2.6).sin() - 0.10 * t, 0.58 + 0.40 * t), 0.050 * (1.0 - t).powf(0.7))).collect();
                s.tube(&path, 7, |_, _| 1.0, |_, _, _, n| hull(0.10, 1.0, n));
            }
        }
        // Three of them that have grown around each other.
        1 => {
            boulder(&mut s, &mut c, v(0.0, 0.04, 0.0), v(0.46, 0.13, 0.46), 14, 6, Paint::Coal);
            for k in 0..3 {
                let path: Vec<(Vec3, f32)> = (0..=22)
                    .map(|i| i as f32 / 22.0)
                    .map(|t| (polar(k as f32 * TAU / 3.0 + t * 4.4, 0.25 - 0.13 * t + 0.10 * t.powi(4), 0.95 * t), 0.165 * (1.0 - 0.62 * t) * (1.0 + 0.10 * (t * 60.0).sin())))
                    .chain([(polar(k as f32 * TAU / 3.0 + 4.5, 0.25, 1.06), 0.0)])
                    .collect();
                s.tube(&path, 12, |_, _| 1.0, |_, _, _, n| hull(0.05, 0.90, n));
            }
        }
        // A stone that was cut by somebody, a very long time ago.
        _ => {
            s.brick(v(0.0, 0.05, 0.0), v(0.47, 0.06, 0.47), 0.025, STILL, Paint::Coal, (0.05, 0.75));
            s.brick(v(0.0, 0.15, 0.0), v(0.38, 0.05, 0.38), 0.025, STILL, Paint::Coal, (0.05, 0.80));
            let ring = |y: f32, r: f32, up: f32| [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].map(|(x, z)| v(x * r, y - up * z, z * r));
            let rings = [ring(0.19, 0.29, 0.0), ring(0.96, 0.22, 0.10)];
            for i in 0..4 {
                let k = (i + 1) % 4;
                s.flat(&[rings[0][i], rings[0][k], rings[1][k], rings[1][i]], Paint::Carapace, [0.45, 0.10, 0.30, 0.65][i]);
            }
            s.flat(&rings[1], Paint::Carapace, 0.95);
        }
    }
    s
}

/// And what glows on them.
pub fn spire_light(look: usize) -> Shape {
    let mut s = Shape::default();
    let glow = |_: f32, _: f32, _: Vec3, _: Vec3| (Paint::Mould, 1.0);
    match look {
        0 => s.ball(v(0.0, 0.74, 0.0), v(0.15, 0.13, 0.15), STILL, 9, Paint::Mould, (0.4, 1.0)),
        1 => {
            for k in 0..3 {
                // In the gaps between them.
                let path: Vec<(Vec3, f32)> = (0..=16).map(|i| i as f32 / 16.0).map(|t| (polar((k as f32 + 0.5) * TAU / 3.0 + t * 4.4, 0.21 - 0.12 * t, 0.10 + 0.76 * t), 0.030 * (1.0 - 0.5 * t))).collect();
                s.tube(&path, 6, |_, _| 1.0, glow);
            }
        }
        _ => {
            // Signs that nobody can read, on the side of the viewer.
            let at = |x: f32, y: f32| v(x, y, 0.29 - 0.07 * (y - 0.19) / 0.67 + 0.004);
            let stroke = |s: &mut Shape, x0: f32, y0: f32, x1: f32, y1: f32| s.rod(at(x0, y0), at(x1, y1), (0.013, 0.013), 5, Paint::Mould, (1.0, 1.0));
            for (x0, y0, x1, y1) in [(-0.13, 0.30, 0.13, 0.30), (0.0, 0.30, 0.0, 0.46), (-0.10, 0.40, 0.0, 0.46), (0.10, 0.40, 0.0, 0.46), (-0.11, 0.56, 0.11, 0.56), (-0.11, 0.56, -0.05, 0.64), (0.11, 0.56, 0.05, 0.64)] {
                stroke(&mut s, x0, y0, x1, y1);
            }
            let ring: Vec<(Vec3, f32)> = (0..=18).map(|k| (k as f32 / 18.0 * TAU).sin_cos()).map(|(sin, cos)| (at(0.065 * cos, 0.74 + 0.065 * sin), 0.013)).collect();
            s.tube(&ring, 5, |_, _| 1.0, glow);
        }
    }
    s
}

/// What a hammer makes here: a crate of supplies, from whoever sent the players.
pub fn supplies() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.34, 0.0), v(0.38, 0.32, 0.38), 0.03, STILL, Paint::Chrome, (0.0, 0.55));
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            s.brick(v(x * 0.36, 0.34, z * 0.36), v(0.06, 0.345, 0.06), 0.018, STILL, Paint::Yellow, (0.0, 0.85));
        }
        s.brick(v(x * 0.36, 0.665, 0.0), v(0.05, 0.035, 0.31), 0.012, STILL, Paint::Coal, (0.1, 0.9));
        s.brick(v(0.0, 0.665, x * 0.36), v(0.31, 0.035, 0.05), 0.012, STILL, Paint::Coal, (0.1, 0.9));
    }
    // A cross on the lid and on the front.
    for half in [v(0.055, 0.012, 0.19), v(0.19, 0.012, 0.055)] {
        s.brick(v(0.0, 0.668, 0.0), half, 0.004, STILL, Paint::Carrot, (0.3, 0.9));
        s.brick(v(0.0, 0.34, 0.385), v(half.x, half.z, 0.010), 0.004, STILL, Paint::Carrot, (0.2, 0.7));
    }
    s
}

/// Jagged rocks around the board, and now and then a crystal.
pub fn edge(look: usize) -> Shape {
    let mut s = jags(look);
    if look == 1 {
        s.add(&edge_crystals(), Transform::IDENTITY);
    }
    s
}
pub fn edge_crystals() -> Shape {
    let mut s = Shape::default();
    for (x, high) in [(-0.12, 0.30), (-0.02, 0.22)] {
        s.crystal(v(x, 0.0, 0.10), v(x * 1.7, high, 0.17), 0.05, Paint::Amethyst, (0.1, 0.85));
    }
    s
}
/// The rocks alone.
pub fn jags(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(940 + look as u32));
    for k in 0..5 {
        let x = -0.40 + 0.20 * k as f32;
        let high = c.range(0.20, 0.46);
        let from = v(x, -0.03, c.range(-0.03, 0.03));
        s.crystal(from, from + v(c.range(-0.10, 0.10), high, c.range(-0.08, 0.02)), c.range(0.11, 0.15), Paint::Coal, (0.0, 0.65));
    }
    let x = c.range(-0.2, 0.2);
    boulder(&mut s, &mut c, v(x, 0.03, 0.09), v(0.16, 0.12, 0.12), 9, 6, Paint::Plum);
    s
}

/// What grows on one tile. Half of the tiles have more of it, and paler, so that they can be told apart.
pub fn feelers(look: usize, light: bool) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(960 + look as u32 + if light { 10 } else { 0 }));
    for _ in 0..if light { 15 } else { 8 } {
        // In little bunches.
        let middle = v(c.range(-0.44, 0.44), 0.0, c.range(-0.44, 0.44));
        let paint = if c.unit() < 0.35 { Paint::Violet } else { Paint::LeafTeal };
        for _ in 0..5 {
            let along = v(c.range(-0.9, 0.9), 1.0, c.range(-0.9, 0.9)) * c.range(0.03, 0.075);
            let top = if light { c.range(0.35, 0.75) } else { c.range(0.15, 0.5) };
            s.leaf(middle + polar(c.range(0.0, TAU), c.range(0.0, 0.03), 0.0), along, 0.022, (Vec3::Y * 2.0 + along).normalize(), paint, (0.0, top));
        }
    }
    s
}

/// Out there: something with a long neck and a bulb at its end, without the bulb.
pub fn stalk(look: usize) -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=14).map(|k| k as f32 / 14.0).map(|t| (bend(look, t), 0.10 * (1.0 - 0.72 * t) + 0.05 * (1.0 - t).powi(6))).collect();
    s.tube(&path, 9, |a, _| 1.0 + 0.10 * (a * 4.0).sin(), |_, _, _, n| (Paint::Plum, lit(0.05, 0.95, n)));
    for k in 0..7 {
        let along = polar(k as f32 * TAU / 7.0, 0.42, 0.20);
        s.leaf(Vec3::Y * 0.03, along, 0.17, Vec3::Y, Paint::LeafTeal, (0.0, 0.6));
    }
    s
}
pub fn stalk_light(look: usize) -> Shape {
    let mut s = Shape::default();
    s.ball(bend(look, 1.0) - Vec3::Y * 0.07, v(0.12, 0.15, 0.12), STILL, 9, Paint::Mould, (0.3, 1.0));
    s
}
fn bend(look: usize, t: f32) -> Vec3 {
    let (high, side) = [(1.55, 0.42), (1.95, -0.5)][look % 2];
    v(side * t.powi(2), high * (t * 2.0).sin(), 0.18 * t.powi(3))
}

/// The ribs of something large that came here and stayed.
pub fn ribs() -> Shape {
    let mut s = Shape::default();
    let spine: Vec<(Vec3, f32)> = (0..=12).map(|k| k as f32 / 12.0).map(|t| (v(-0.62 + 1.24 * t, 0.05, 0.0), 0.055 * (1.0 + 0.35 * (t * 38.0).sin()))).chain([(v(0.66, 0.04, 0.0), 0.0)]).collect();
    s.tube(&spine, 8, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.0, 0.75, n)));
    for k in 0..5 {
        let (x, size) = (-0.48 + 0.24 * k as f32, 1.0 - 0.13 * (k as f32 - 1.6).abs());
        for side in [-1.0, 1.0] {
            let path: Vec<(Vec3, f32)> = (0..=9).map(|i| i as f32 / 9.0).map(|t| (v(x + 0.10 * t, 0.05 + 0.68 * size * (t * 1.75).sin(), side * 0.36 * size * (t * 2.75).sin()), 0.034 * (1.0 - t).powf(0.6))).collect();
            s.tube(&path, 6, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.05, 0.85, n)));
        }
    }
    s
}

/// A lamp that nobody has to light: a claw that holds something bright.
pub fn beacon() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.17, 0.0), (0.13, 0.05), (0.06, 0.10), (0.045, 0.40), (0.06, 0.70), (0.10, 0.80), (0.0, 0.82)], 14, |_, _, _, n| (Paint::Carapace, lit(0.1, 0.9, n)));
    for k in 0..4 {
        let a = (k as f32 + 0.5) * TAU / 4.0;
        let path: Vec<(Vec3, f32)> = (0..=7).map(|i| i as f32 / 7.0).map(|t| (polar(a, 0.07 + 0.10 * (t * 2.8).sin(), 0.76 + 0.34 * t), 0.026 * (1.0 - t).powf(0.6))).collect();
        s.tube(&path, 6, |_, _| 1.0, |_, _, _, n| (Paint::Carapace, lit(0.1, 1.0, n)));
    }
    s
}
pub fn beacon_light() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, 0.94, 0.0), v(0.095, 0.12, 0.095), STILL, 8, Paint::Mould, (0.8, 1.0));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..3 {
            for (name, shape) in [
                ("growth", growth(look)),
                ("its light", growth_light(look)),
                ("spire", spire(look)),
                ("its signs", spire_light(look)),
                ("edge", edge(look)),
                ("feelers", feelers(look, look == 0)),
                ("stalk", stalk(look)),
                ("bulb", stalk_light(look)),
            ] {
                shape.check(name);
            }
        }
        for (name, shape) in [("supplies", supplies()), ("ribs", ribs()), ("beacon", beacon()), ("beacon light", beacon_light())] {
            shape.check(name);
        }
    }
}
