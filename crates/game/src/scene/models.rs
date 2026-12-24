//! The things of all themes but the temple, modelled with [`Shape`]. They stand on the ground at the
//! origin and face the viewer. A tile is one wide, and what stands on one should stay below 0.9.

use super::{
    Chance,
    shape::{Paint, Shape, lit, on_ball},
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

pub(super) fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub(super) fn polar(angle: f32, radius: f32, y: f32) -> Vec3 {
    v(radius * angle.cos(), y, radius * angle.sin())
}

pub(super) const STILL: Quat = Quat::IDENTITY;

// --- Forest --------------------------------------------------------------------------------------

/// A ball of leaves around a dark heart.
pub(super) fn foliage(s: &mut Shape, c: &mut Chance, at: Vec3, radii: Vec3, leaves: usize, length: f32, paint: Paint) {
    s.ball(at, radii * 0.86, STILL, 6, paint, (0.0, 0.18));
    let lumps: Vec<Vec3> = (0..7).map(|_| c.direction()).collect();
    for _ in 0..leaves {
        let d = c.direction();
        if d.y < -0.55 {
            continue;
        }
        let lump = lumps.iter().map(|l| (l.dot(d) - 0.72).max(0.0)).fold(0.0, f32::max);
        let from = at + d * radii * (0.80 + lump * 0.55 + c.range(-0.06, 0.06));
        let along = (d + c.direction() * 0.75).normalize_or(d) * length * c.range(0.75, 1.25);
        let shade = 0.12 + 0.42 * (d.y * 0.5 + 0.5) + lump * 0.7 + c.range(-0.08, 0.2);
        s.leaf(from, along, length * 0.55, (d + c.direction() * 0.3).normalize_or(d), paint, (shade - 0.12, shade + 0.15));
    }
}

pub fn bush(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(40 + look as u32));
    let paint = [Paint::LeafTeal, Paint::LeafBright, Paint::LeafDeep][look];
    let radii = [v(0.40, 0.33, 0.40), v(0.42, 0.35, 0.39), v(0.39, 0.37, 0.41)][look];
    foliage(&mut s, &mut c, Vec3::Y * 0.33, radii, 520, 0.15, paint);
    // Blossoms on the first, berries on the last.
    for _ in 0..[16, 0, 14][look] {
        let mut d = c.direction();
        d.y = d.y.abs() * 0.8 + 0.2;
        let at = Vec3::Y * 0.33 + d.normalize() * radii * 1.08;
        if look == 0 {
            flower(&mut s, at, d.normalize(), 0.045, Paint::Petal);
        } else {
            s.ball(at, Vec3::splat(0.026), STILL, 4, Paint::Berry, (0.2, 1.0));
        }
    }
    s
}

fn flower(s: &mut Shape, at: Vec3, up: Vec3, size: f32, paint: Paint) {
    let side = up.any_orthonormal_vector();
    for k in 0..5 {
        let out = Quat::from_axis_angle(up, k as f32 / 5.0 * TAU) * side;
        s.leaf(at, (out + up * 0.25) * size, size * 0.85, up, paint, (0.5, 1.0));
    }
    s.ball(at + up * size * 0.12, Vec3::splat(size * 0.28), STILL, 3, Paint::Yellow, (0.4, 1.0));
}

fn grass_tuft(s: &mut Shape, c: &mut Chance, at: Vec3, blades: usize, height: f32) {
    for _ in 0..blades {
        let from = at + v(c.range(-0.06, 0.06), 0.0, c.range(-0.06, 0.06));
        let lean = v(c.range(-0.5, 0.5), 1.0, c.range(-0.5, 0.5));
        s.leaf(from, lean * height * c.range(0.6, 1.2), 0.02, (Vec3::Y + lean * 0.2).normalize(), Paint::Grass, (0.15, c.range(0.6, 1.0)));
    }
}

/// Concentric rings on the cut end of a log, which `up` points out of.
fn rings(s: &mut Shape, at: Vec3, up: Vec3, radius: f32, wobble: impl Fn(f32) -> f32) {
    let side = up.any_orthonormal_vector();
    let other = side.cross(up);
    const COUNT: usize = 9;
    s.sheet(
        28,
        COUNT * 2,
        |u, t| {
            let angle = if u >= 1.0 { 0.0 } else { u * TAU };
            let r = radius * (1.0 - t) * 1.0.lerp(wobble(angle), 1.0 - t);
            at + (side * angle.cos() + other * angle.sin()) * r + up * 0.012 * t
        },
        |_, t, _, _| (Paint::Rings, if (t * COUNT as f32).fract() < 0.5 { 0.85 - 0.25 * t } else { 0.25 }),
    );
}

pub fn stump(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(70 + look as u32));
    let phase = look as f32 * 1.3;
    let wobble = move |a: f32| 1.0 + 0.035 * (a * 3.0 + phase).sin() + 0.02 * (a * 7.0 + phase * 2.0).cos();
    let roots = move |a: f32| (0.5 + 0.5 * (a * 5.0 + phase).cos()).powi(3);
    let path = [(0.0, 0.40), (0.05, 0.385), (0.14, 0.365), (0.30, 0.36), (0.44, 0.37), (0.47, 0.35), (0.47, 0.0)];
    let path = path.map(|(y, r)| (Vec3::Y * y, r));
    s.tube(
        &path,
        56,
        |a, t| wobble(a) * (1.0 + 0.28 * roots(a) * (1.0 - t * 2.6).max(0.0)) + 0.045 * (a * 19.0 + phase).sin() * (1.0 - t),
        |u, t, _, n| (Paint::Bark, 0.32 + 0.33 * (u * TAU * 19.0 + phase).sin() + 0.2 * n.y + 0.12 * t),
    );
    rings(&mut s, Vec3::Y * 0.472, Vec3::Y, 0.325, wobble);
    match look {
        0 => {
            // Mushrooms at its foot.
            for (angle, size) in [(1.1, 1.0), (1.45, 0.7), (0.8, 0.6)] {
                let at = polar(angle, 0.42, 0.0);
                s.rod(at, at + Vec3::Y * 0.13 * size, (0.028 * size, 0.022 * size), 7, Paint::Bone, (0.4, 1.0));
                let cap = [(0.0, 0.10), (0.075, 0.105), (0.07, 0.14), (0.04, 0.17), (0.0, 0.18)].map(|(r, y)| (r * size, y * size));
                let mut top = Shape::default();
                top.turned(&cap, 12, |_, _, _, n| (Paint::Berry, lit(0.1, 1.0, n)));
                s.add(&top, Transform::from_translation(at));
                for k in 0..4 {
                    let dot = polar(k as f32 * 1.7, 0.042 * size, 0.158 * size);
                    s.ball(at + dot, Vec3::splat(0.011 * size), STILL, 3, Paint::Petal, (0.6, 1.0));
                }
            }
        }
        1 => {
            // Moss over the edge.
            for _ in 0..90 {
                let (angle, out) = (2.4 + c.range(-0.7, 0.7), c.range(0.18, 0.39));
                let at = polar(angle, out, if out > 0.33 { c.range(0.25, 0.46) } else { 0.475 });
                let up = if out > 0.33 { polar(angle, 1.0, 0.6) } else { Vec3::Y };
                s.leaf(at, (up + c.direction() * 0.8) * 0.05, 0.035, up, Paint::Moss, (0.2, c.range(0.5, 1.0)));
            }
        }
        _ => {
            // A shoot that wants to be a tree again.
            for (angle, height) in [(5.2, 0.24), (5.6, 0.16)] {
                let at = polar(angle, 0.30, 0.46);
                s.rod(at, at + v(0.02, height, 0.03), (0.012, 0.008), 5, Paint::Bark, (0.3, 0.8));
                for k in 0..7 {
                    let up = at + v(0.02, height, 0.03) * (0.4 + k as f32 * 0.1);
                    let out = polar(k as f32 * 2.4, 0.11, 0.05);
                    s.leaf(up, out, 0.06, (Vec3::Y + out).normalize(), Paint::LeafBright, (0.4, 0.95));
                }
            }
        }
    }
    s
}

/// Three logs, for a hammer in the forest.
pub fn logs() -> Shape {
    let mut s = Shape::default();
    for (y, z, x) in [(0.19, 0.20, 0.0), (0.19, -0.20, 0.03), (0.50, 0.0, -0.02)] {
        let ends = [v(x - 0.43, y, z), v(x + 0.43, y, z)];
        s.tube(
            &[(ends[0], 0.188), (ends[0].lerp(ends[1], 0.5), 0.194), (ends[1], 0.185)],
            30,
            |a, _| 1.0 + 0.03 * (a * 9.0 + z * 9.0).sin(),
            |u, _, _, n| (Paint::Bark, 0.3 + 0.35 * n.y + 0.25 * (u * TAU * 9.0).sin()),
        );
        rings(&mut s, ends[0], Vec3::NEG_X, 0.19, |_| 1.0);
        rings(&mut s, ends[1], Vec3::X, 0.19, |_| 1.0);
    }
    s
}

pub fn tree(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(100 + look as u32));
    let height = 1.5 + 0.35 * look as f32;
    let path = [(Vec3::ZERO, 0.22), (v(0.0, 0.2, 0.0), 0.13), (v(0.05, height * 0.6, 0.0), 0.10), (v(0.0, height, 0.02), 0.06)];
    s.tube(&path, 14, |a, t| 1.0 + 0.15 * (a * 5.0).cos() * (1.0 - t), |u, _, _, n| (Paint::Bark, 0.4 + 0.3 * n.y + 0.2 * (u * 40.0).sin()));
    let paint = [Paint::LeafBright, Paint::LeafDeep, Paint::LeafWarm][look];
    for k in 0..5 {
        let at = if k == 0 { Vec3::Y * (height + 0.35) } else { polar(k as f32 * 1.6 + look as f32, 0.45, height + c.range(-0.12, 0.12)) };
        let size = if k == 0 { 0.62 } else { 0.48 };
        foliage(&mut s, &mut c, at, v(size, size * 0.8, size), 300, 0.2, paint);
    }
    s
}

/// Grass with a few flowers, or a fern.
pub fn undergrowth(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(130 + look as u32));
    if look == 3 {
        for k in 0..9 {
            let out = polar(k as f32 / 9.0 * TAU + c.range(-0.2, 0.2), 0.36, 0.0);
            for j in 1..10 {
                let t = j as f32 / 10.0;
                let at = out * t + Vec3::Y * (0.34 * (t * PI * 0.62).sin());
                for side in [-1.0, 1.0] {
                    let across = out.cross(Vec3::Y).normalize() * side * 0.13 * (1.05 - t) + out * 0.12;
                    s.leaf(at, across, 0.045, (Vec3::Y + out).normalize(), Paint::LeafDeep, (0.3, 0.55 + 0.4 * t));
                }
            }
        }
        return s;
    }
    for _ in 0..5 {
        let at = v(c.range(-0.25, 0.25), 0.0, c.range(-0.25, 0.25));
        grass_tuft(&mut s, &mut c, at, 12, 0.2);
    }
    let paint = [Paint::Petal, Paint::Violet, Paint::Yellow][look];
    for _ in 0..4 {
        let at = v(c.range(-0.25, 0.25), 0.0, c.range(-0.25, 0.25));
        let top = at + v(c.range(-0.05, 0.05), c.range(0.14, 0.24), c.range(-0.05, 0.05));
        s.rod(at, top, (0.007, 0.006), 4, Paint::Grass, (0.3, 0.7));
        flower(&mut s, top, (Vec3::Y + Vec3::Z * 0.5).normalize(), 0.075, paint);
    }
    s
}

/// Short grass for one tile. It is mown in a pattern, so that tiles can be told apart.
pub fn lawn(look: usize, light: bool) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(150 + look as u32));
    // Blades grow in clumps, and those of a clump bend the same way.
    for _ in 0..46 {
        let middle = v(c.range(-0.5, 0.5), 0.0, c.range(-0.5, 0.5));
        let (bend, high) = (v(c.range(-0.45, 0.45), 0.0, c.range(-0.35, 0.55)), c.range(0.075, 0.15));
        let tone = c.range(0.0, 0.16) + if light { 0.20 } else { 0.0 };
        for _ in 0..7 {
            let at = middle + v(c.range(-0.07, 0.07), 0.0, c.range(-0.07, 0.07));
            let lean = Vec3::Y + bend + v(c.range(-0.35, 0.35), 0.0, c.range(-0.35, 0.35));
            let tip = c.range(0.45, 0.72) + tone;
            s.leaf(at, lean * high * c.range(0.6, 1.15), 0.026, (Vec3::Y * 1.6 + lean).normalize(), Paint::Grass, (0.02 + tone * 0.4, tip));
        }
    }
    // Daisies here and there.
    if look == 0 {
        for _ in 0..3 {
            let at = v(c.range(-0.42, 0.42), 0.0, c.range(-0.42, 0.42));
            let top = at + v(c.range(-0.03, 0.03), 0.13, 0.02);
            s.rod(at, top, (0.006, 0.005), 4, Paint::Grass, (0.3, 0.7));
            flower(&mut s, top, (Vec3::Y + Vec3::Z * 0.4).normalize(), 0.034, Paint::Petal);
        }
    }
    s
}

pub fn log_border(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(160 + look as u32));
    let r = 0.09 + 0.012 * look as f32;
    let (a, b) = (v(-0.49, r * 0.8, 0.0), v(0.49, r * 0.8, 0.01));
    s.tube(&[(a, r), (b, r * 0.95)], 16, |a, _| 1.0 + 0.05 * (a * 6.0).sin(), |u, _, _, n| (Paint::Bark, 0.35 + 0.3 * n.y + 0.2 * (u * 38.0).sin()));
    rings(&mut s, a, Vec3::NEG_X, r, |_| 1.0);
    rings(&mut s, b, Vec3::X, r * 0.95, |_| 1.0);
    let at = v(c.range(-0.3, 0.3), 0.0, 0.14);
    grass_tuft(&mut s, &mut c, at, 10, 0.12);
    s
}

/// Half of a butterfly, to be flapped.
pub fn butterfly_wing(side: f32, look: usize) -> Shape {
    let mut s = Shape::default();
    let paint = [Paint::Yellow, Paint::Violet, Paint::Pink][look];
    s.leaf(Vec3::ZERO, v(side * 0.13, 0.0, -0.08), 0.12, Vec3::Y, paint, (0.6, 1.0));
    s.leaf(Vec3::ZERO, v(side * 0.09, 0.0, 0.08), 0.10, Vec3::Y, paint, (0.4, 0.8));
    s.rod(v(0.0, 0.0, -0.06), v(0.0, 0.0, 0.06), (0.008, 0.008), 4, Paint::Hollow, (0.0, 1.0));
    s
}

// --- Stone ---------------------------------------------------------------------------------------

/// A boulder: a ball cut by many planes, with the corners worn off.
pub(super) fn boulder(s: &mut Shape, c: &mut Chance, at: Vec3, radii: Vec3, cuts: usize, detail: usize, paint: Paint) {
    let planes: Vec<(Vec3, f32)> = (0..cuts).map(|_| (c.direction(), c.range(0.66, 0.92))).collect();
    let (a, b) = (c.range(0.0, TAU), c.range(0.0, TAU));
    s.sheet(
        detail * 2,
        detail,
        |u, t| {
            let d = on_ball(u, t);
            let cut = planes.iter().map(|(n, h)| h / d.dot(*n).max(0.05)).fold(1.05, f32::min);
            let rough = 0.02 * ((d.x * 9.0 + a).sin() + (d.z * 11.0 + b).sin() + (d.y * 13.0).cos());
            at + d * radii * (cut + rough)
        },
        |_, _, p, n| (paint, lit(0.05, 0.72, n) + 0.16 * ((p.x * 23.0 + a).sin() * (p.z * 19.0 + p.y * 17.0).cos())),
    );
}

pub fn wasteland_rock(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(210 + look as u32 * 7));
    match look {
        0 => {
            // A den: a pointed heap with a way in.
            boulder(&mut s, &mut c, v(0.0, 0.16, -0.04), v(0.47, 0.42, 0.44), 14, 12, Paint::Rust);
            boulder(&mut s, &mut c, v(-0.05, 0.38, -0.10), v(0.28, 0.40, 0.28), 12, 9, Paint::Rust);
            boulder(&mut s, &mut c, v(0.27, 0.16, 0.10), v(0.20, 0.30, 0.26), 10, 8, Paint::Rust);
            s.ball(v(-0.05, 0.16, 0.25), v(0.17, 0.24, 0.19), STILL, 8, Paint::Hollow, (0.0, 0.5));
            for x in [-0.23, 0.13] {
                boulder(&mut s, &mut c, v(x, 0.17, 0.33), v(0.075, 0.24, 0.10), 9, 6, Paint::Rust);
            }
        }
        1 => {
            boulder(&mut s, &mut c, v(-0.03, 0.24, -0.02), v(0.46, 0.36, 0.42), 16, 13, Paint::Coal);
            boulder(&mut s, &mut c, v(0.30, 0.10, 0.24), v(0.17, 0.15, 0.17), 10, 7, Paint::Coal);
            boulder(&mut s, &mut c, v(-0.30, 0.07, 0.30), v(0.11, 0.10, 0.11), 9, 6, Paint::Coal);
        }
        _ => {
            boulder(&mut s, &mut c, v(-0.10, 0.22, -0.08), v(0.34, 0.50, 0.36), 13, 12, Paint::Plum);
            boulder(&mut s, &mut c, v(0.24, 0.16, 0.06), v(0.24, 0.32, 0.28), 11, 9, Paint::Plum);
            for (x, z, tip, r) in [
                (-0.10, 0.22, v(-0.17, 0.46, 0.40), 0.055),
                (0.02, 0.24, v(0.03, 0.58, 0.36), 0.065),
                (0.13, 0.24, v(0.21, 0.40, 0.42), 0.05),
                (-0.18, 0.18, v(-0.36, 0.34, 0.32), 0.04),
                (0.05, 0.28, v(0.10, 0.28, 0.47), 0.045),
            ] {
                s.crystal(v(x, 0.10, z), tip, r, Paint::Amethyst, (0.1, 1.0));
            }
        }
    }
    s
}

pub fn pebbles(paint: Paint, look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(240 + look as u32));
    for _ in 0..5 {
        let size = c.range(0.04, 0.13);
        let at = v(c.range(-0.3, 0.3), size * 0.35, c.range(-0.3, 0.3));
        boulder(&mut s, &mut c, at, v(size, size * 0.7, size * 0.9), 8, 5, paint);
    }
    s
}

pub fn rock_border(paint: Paint, look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(250 + look as u32));
    let mut x = -0.42;
    while x < 0.42 {
        let size = c.range(0.10, 0.17);
        let at = v(x + size * 0.5, size * 0.4, c.range(-0.03, 0.03));
        boulder(&mut s, &mut c, at, v(size, size * 0.8, size * 0.8), 9, 6, paint);
        x += size * 1.5;
    }
    s
}

// --- Desert --------------------------------------------------------------------------------------

/// One wing of a statue: feathers that fan out from the shoulder.
fn stone_wing(s: &mut Shape, side: f32, from: f32, to: f32, length: f32) {
    let shoulder = v(side * 0.05, 0.60, -0.10);
    for k in 0..7 {
        let t = k as f32 / 6.0;
        let angle = from.lerp(to, t);
        let out = v(side * angle.cos(), angle.sin(), -0.18 - 0.05 * t);
        let reach = length * (1.0 - 0.45 * t);
        let turn = Quat::from_rotation_arc(Vec3::Y, out.normalize());
        s.ball(shoulder + out * reach * 0.5, v(0.045, reach * 0.55, 0.018), turn, 6, Paint::Gold, (0.15, 1.0));
    }
}

/// The golden angels of the desert, or a boy with his lion.
pub fn statue(look: usize) -> Shape {
    let gold = |low: f32, high: f32| move |_: f32, _: f32, _: Vec3, n: Vec3| (Paint::Gold, lit(low, high, n));
    let mut s = Shape::default();
    s.brick(v(0.0, 0.045, 0.0), v(0.40, 0.045, 0.36), 0.02, STILL, Paint::Sandstone, (0.3, 0.9));
    s.brick(v(0.0, 0.12, 0.0), v(0.30, 0.03, 0.27), 0.015, STILL, Paint::Gold, (0.1, 0.7));
    if look == 3 {
        // The lion lies in front, the boy leans on it.
        s.ball(v(0.0, 0.27, 0.08), v(0.27, 0.13, 0.13), STILL, 8, Paint::Gold, (0.1, 0.9));
        for x in [-0.18, 0.18] {
            s.rod(v(x, 0.24, 0.12), v(x - 0.05, 0.17, 0.24), (0.05, 0.045), 8, Paint::Gold, (0.1, 0.9));
        }
        s.ball(v(-0.24, 0.40, 0.13), v(0.13, 0.13, 0.09), STILL, 8, Paint::Gold, (0.0, 0.7));
        s.ball(v(-0.26, 0.40, 0.21), v(0.08, 0.08, 0.07), STILL, 8, Paint::Gold, (0.3, 1.0));
        s.ball(v(-0.27, 0.37, 0.28), v(0.035, 0.03, 0.03), STILL, 5, Paint::Gold, (0.3, 1.0));
        s.rod(v(0.25, 0.27, 0.05), v(0.33, 0.42, 0.0), (0.02, 0.03), 6, Paint::Gold, (0.1, 0.9));
        s.tube(
            &[(v(0.1, 0.15, -0.08), 0.0), (v(0.1, 0.16, -0.08), 0.08), (v(0.09, 0.35, -0.07), 0.11), (v(0.07, 0.52, -0.04), 0.10), (v(0.06, 0.60, -0.03), 0.045), (v(0.06, 0.62, -0.03), 0.0)],
            14,
            |_, _| 1.0,
            gold(0.15, 1.0),
        );
        s.ball(v(0.06, 0.70, -0.01), v(0.095, 0.10, 0.095), STILL, 8, Paint::Gold, (0.25, 1.0));
        for k in 0..9 {
            let at = v(0.06, 0.73, -0.03) + polar(k as f32 * 0.7, 0.085, 0.035 * (k as f32 * 2.0).sin());
            s.ball(at, Vec3::splat(0.035), STILL, 4, Paint::Gold, (0.1, 0.8));
        }
        s.rod(v(0.0, 0.52, -0.02), v(-0.17, 0.44, 0.08), (0.04, 0.03), 7, Paint::Gold, (0.2, 1.0));
        s.rod(v(0.15, 0.52, -0.05), v(0.20, 0.36, 0.05), (0.04, 0.03), 7, Paint::Gold, (0.2, 1.0));
        return s;
    }
    let sway = [0.0, 0.03, -0.07][look];
    let robe: [(f32, f32); 9] = [(0.15, 0.0), (0.155, 0.20), (0.25, 0.165), (0.40, 0.115), (0.50, 0.115), (0.58, 0.12), (0.635, 0.085), (0.67, 0.04), (0.69, 0.0)];
    let robe = robe.map(|(y, r)| (v(sway * (1.0 - (y - 0.4).abs() * 4.0), y, 0.0), r));
    s.tube(
        &robe,
        36,
        |a, t| 1.0 + 0.13 * (a * 8.0 + t * 3.0).cos() * (1.0 - t).max(0.15),
        |u, t, _, n| (Paint::Gold, lit(0.15, 0.9, n) + 0.22 * (u * TAU * 8.0 + t * 3.0).cos() * (1.0 - t)),
    );
    s.ball(v(0.0, 0.755, 0.015), v(0.07, 0.085, 0.075), STILL, 8, Paint::Gold, (0.3, 1.0));
    s.ball(v(0.0, 0.775, -0.015), v(0.082, 0.085, 0.08), STILL, 8, Paint::Gold, (0.05, 0.7));
    let arm = |s: &mut Shape, side: f32, elbow: Vec3, hand: Vec3| {
        s.rod(v(side * 0.10, 0.61, 0.01), elbow, (0.042, 0.036), 8, Paint::Gold, (0.2, 1.0));
        s.rod(elbow, hand, (0.036, 0.024), 8, Paint::Gold, (0.2, 1.0));
        s.ball(hand, Vec3::splat(0.028), STILL, 4, Paint::Gold, (0.3, 1.0));
    };
    match look {
        0 => {
            // Praying, both wings high.
            arm(&mut s, 1.0, v(0.14, 0.49, 0.10), v(0.02, 0.56, 0.18));
            arm(&mut s, -1.0, v(-0.14, 0.49, 0.10), v(-0.02, 0.56, 0.18));
            for side in [-1.0, 1.0] {
                stone_wing(&mut s, side, 1.25, 0.05, 0.44);
            }
        }
        1 => {
            // With a harp.
            arm(&mut s, 1.0, v(0.16, 0.48, 0.09), v(-0.04, 0.50, 0.17));
            arm(&mut s, -1.0, v(-0.17, 0.52, 0.06), v(-0.16, 0.50, 0.17));
            for side in [-1.0f32, 1.0] {
                let at = |t: f32| v(-0.13 + side * (0.07 + 0.045 * (t * PI * 1.2).sin()), 0.44 + 0.24 * t, 0.19);
                let path: Vec<_> = (0..=6).map(|k| (at(k as f32 / 6.0), 0.014)).collect();
                s.tube(&path, 6, |_, _| 1.0, gold(0.3, 1.0));
            }
            s.rod(v(-0.22, 0.66, 0.19), v(-0.04, 0.66, 0.19), (0.012, 0.012), 6, Paint::Gold, (0.3, 1.0));
            for k in 0..4 {
                let x = -0.17 + 0.027 * k as f32;
                s.rod(v(x, 0.44, 0.19), v(x, 0.66, 0.19), (0.004, 0.004), 4, Paint::Gold, (0.6, 1.0));
            }
            stone_wing(&mut s, 1.0, 1.05, -0.45, 0.42);
            stone_wing(&mut s, -1.0, 0.80, -0.55, 0.36);
        }
        _ => {
            // Blowing a trumpet.
            arm(&mut s, 1.0, v(0.17, 0.62, 0.10), v(0.12, 0.74, 0.16));
            arm(&mut s, -1.0, v(-0.18, 0.55, 0.02), v(-0.25, 0.44, 0.08));
            s.tube(
                &[(v(0.02, 0.74, 0.09), 0.01), (v(0.18, 0.78, 0.18), 0.013), (v(0.27, 0.81, 0.23), 0.028), (v(0.31, 0.82, 0.25), 0.06)],
                10,
                |_, _| 1.0,
                gold(0.3, 1.0),
            );
            stone_wing(&mut s, -1.0, 1.35, 0.25, 0.44);
            stone_wing(&mut s, 1.0, 0.95, -0.20, 0.38);
        }
    }
    s
}

/// A step pyramid with a door. The light inside is a model of its own.
pub fn pyramid(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(300 + look as u32));
    const STEPS: usize = 5;
    for step in 0..STEPS {
        let half = 0.47 - 0.085 * step as f32;
        let (low, tall) = (0.145 * step as f32, 0.145);
        // The heart, then stones around it.
        s.cuboid(v(0.0, low + tall * 0.5, 0.0), v(half - 0.03, tall * 0.47, half - 0.03), STILL, Paint::Sandstone, (0.0, 0.35));
        let count = 5 - step.min(3);
        let long = half * 2.0 / count as f32;
        for side in 0..4 {
            let turn = Quat::from_rotation_y(side as f32 * PI / 2.0);
            for k in 0..count {
                let x = -half + long * (k as f32 + 0.5) + if step % 2 == 1 { c.range(-0.012, 0.012) } else { 0.0 };
                if side == 0 && step < 2 && x.abs() < 0.11 {
                    continue;
                }
                let shade = c.range(0.45, 0.85);
                let at = turn * v(x, low + tall * 0.5, half - 0.05 + c.range(-0.008, 0.008));
                let half = v(long * 0.5 - 0.006, tall * 0.5 - 0.005, 0.05);
                s.brick(at, half, 0.014, turn, Paint::Sandstone, (shade - 0.4, shade));
            }
        }
    }
    s.brick(v(0.0, 0.76, 0.0), v(0.075, 0.04, 0.075), 0.02, STILL, Paint::Sandstone, (0.4, 1.0));
    // The door: a frame around a dark way in.
    s.cuboid(v(0.0, 0.13, 0.36), v(0.09, 0.13, 0.05), STILL, Paint::Hollow, (0.0, 0.3));
    for x in [-0.115, 0.115] {
        s.brick(v(x, 0.13, 0.44), v(0.03, 0.13, 0.045), 0.01, STILL, Paint::Sandstone, (0.3, 0.95));
    }
    s.brick(v(0.0, 0.285, 0.44), v(0.17, 0.03, 0.05), 0.01, STILL, Paint::Sandstone, (0.3, 1.0));
    s
}

/// The glow behind its door.
pub fn doorway() -> Shape {
    let mut s = Shape::default();
    s.flat(&[v(-0.085, 0.0, 0.415), v(0.085, 0.0, 0.415), v(0.085, 0.25, 0.415), v(-0.085, 0.25, 0.415)], Paint::Yellow, 1.0);
    s
}

pub fn palm(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(330 + look as u32));
    let height = 1.5 + 0.4 * look as f32;
    let bend = [0.35, -0.3][look % 2];
    let path: Vec<_> = (0..=14)
        .map(|k| {
            let t = k as f32 / 14.0;
            (v(bend * t * t, height * t, 0.0), 0.10 - 0.04 * t + if k % 2 == 0 { 0.012 } else { 0.0 })
        })
        .collect();
    s.tube(&path, 10, |_, _| 1.0, |_, t, _, n| (Paint::Straw, 0.35 + 0.3 * n.y + if (t * 14.0) as i32 % 2 == 0 { 0.25 } else { 0.0 }));
    let top = v(bend, height, 0.0);
    for k in 0..10 {
        let out = polar(k as f32 / 10.0 * TAU + c.range(-0.15, 0.15), 1.0, 0.0);
        let (lift, reach) = (c.range(0.25, 0.6), c.range(0.75, 0.95));
        let at = |t: f32| top + out * reach * t + Vec3::Y * (lift * t - (lift + 0.45) * t * t);
        for j in 1..12 {
            let t = j as f32 / 12.0;
            for side in [-1.0, 1.0] {
                let across = out.cross(Vec3::Y) * side * 0.26 * (t * PI).sin().max(0.25) + out * 0.13 - Vec3::Y * 0.06;
                s.leaf(at(t), across, 0.06, (Vec3::Y + out * t).normalize(), Paint::LeafDeep, (0.35, 0.95));
            }
        }
        s.rod(at(0.0), at(0.5), (0.02, 0.012), 4, Paint::Moss, (0.3, 0.9));
        s.rod(at(0.5), at(0.95), (0.012, 0.004), 4, Paint::Moss, (0.3, 0.9));
    }
    for k in 0..4 {
        s.ball(top + polar(k as f32 * 1.7, 0.09, -0.07), Vec3::splat(0.055), STILL, 6, Paint::Bark, (0.2, 0.9));
    }
    s
}

pub fn ruin(look: usize) -> Shape {
    let mut s = Shape::default();
    let stone = |low: f32, high: f32| move |u: f32, _: f32, _: Vec3, n: Vec3| (Paint::Sandstone, lit(low, high, n) + 0.12 * (u * TAU * 12.0).cos());
    match look {
        0 => {
            // What is left of a column.
            s.brick(v(0.0, 0.07, 0.0), v(0.32, 0.07, 0.32), 0.03, STILL, Paint::Sandstone, (0.2, 0.9));
            let path = [(0.14, 0.23), (0.55, 0.225), (0.95, 0.22), (1.0, 0.17), (0.93, 0.0)].map(|(y, r)| (v(0.0, y, 0.0), r));
            s.tube(&path, 36, |a, t| (1.0 + 0.04 * (a * 12.0).cos()) * (1.0 + 0.12 * (a + 0.5).sin() * (t - 0.4).max(0.0)), stone(0.2, 0.95));
        }
        1 => {
            // An obelisk.
            s.brick(v(0.0, 0.10, 0.0), v(0.28, 0.10, 0.28), 0.03, STILL, Paint::Sandstone, (0.2, 0.9));
            let ring = |y: f32, r: f32| [v(-r, y, r), v(r, y, r), v(r, y, -r), v(-r, y, -r)];
            let (low, high, tip) = (ring(0.2, 0.17), ring(1.6, 0.11), Vec3::Y * 1.85);
            for i in 0..4 {
                let k = (i + 1) % 4;
                s.flat(&[low[i], low[k], high[k], high[i]], Paint::Sandstone, [0.75, 0.6, 0.3, 0.55][i]);
                s.flat(&[high[i], high[k], tip], Paint::Gold, [0.9, 0.7, 0.4, 0.8][i]);
            }
            for k in 0..5 {
                let y = 0.45 + 0.21 * k as f32;
                s.cuboid(v(0.02 - 0.03 * (k % 3) as f32, y, 0.163 - 0.043 * (y - 0.2)), v(0.045, 0.05, 0.004), STILL, Paint::Sandstone, (0.0, 0.1));
            }
        }
        _ => {
            // An urn.
            let path = [(0.0, 0.0), (0.0, 0.10), (0.10, 0.17), (0.24, 0.20), (0.36, 0.14), (0.42, 0.09), (0.47, 0.12), (0.48, 0.09), (0.40, 0.06), (0.38, 0.0)];
            let profile: Vec<_> = path.iter().map(|(y, r)| (*r, *y)).collect();
            s.turned(&profile, 20, |_, t, _, n| (Paint::Rust, if t > 0.33 && t < 0.45 { 0.15 } else { lit(0.35, 1.0, n) }));
        }
    }
    s
}

pub fn sandstone_border(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(350 + look as u32));
    for x in [-0.25, 0.25] {
        let shade = c.range(0.6, 0.95);
        let tall = if look == 2 && x > 0.0 { 0.04 } else { c.range(0.075, 0.095) };
        s.brick(v(x, tall, 0.0), v(0.235, tall, 0.13), 0.02, Quat::from_rotation_y(c.range(-0.04, 0.04)), Paint::Sandstone, (shade - 0.45, shade));
    }
    s
}

// --- Wasteland -----------------------------------------------------------------------------------

fn cactus_limb(s: &mut Shape, c: &mut Chance, path: &[(Vec3, f32)], ribs: f32) {
    s.tube(
        path,
        36,
        |a, _| 1.0 + 0.10 * (a * ribs).cos(),
        |u, _, _, n| (Paint::Cactus, 0.42 + 0.22 * n.y + 0.34 * (u * TAU * ribs).cos()),
    );
    // Spines along the ribs.
    for pair in path.windows(2).skip(1) {
        let along = (pair[1].0 - pair[0].0).normalize_or(Vec3::Y);
        let side = along.any_orthonormal_vector();
        let steps = ((pair[1].0 - pair[0].0).length() / 0.11).ceil() as i32;
        for k in 0..steps {
            let t = (k as f32 + 0.5) / steps as f32;
            for _ in 0..4 {
                let out = Quat::from_axis_angle(along, c.range(0.0, TAU)) * side;
                let at = pair[0].0.lerp(pair[1].0, t) + out * pair[0].1.lerp(pair[1].1, t);
                s.leaf(at, (out + c.direction() * 0.6) * 0.045, 0.007, (out + Vec3::Y).normalize_or(Vec3::Y), Paint::Spine, (0.7, 1.0));
            }
        }
    }
}

/// Look 3 is the one a hammer makes, which is not happy about it.
pub fn cactus(look: usize, scale: f32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(400 + look as u32));
    let h = scale;
    let top = [0.84, 0.76, 0.88, 0.84][look] * h;
    let r = 0.215;
    let trunk = [(0.0, r * 0.9), (0.12, r), (top - 0.20, r * 1.02), (top - 0.09, r * 0.9), (top - 0.02, r * 0.5), (top, 0.0)];
    cactus_limb(&mut s, &mut c, &trunk.map(|(y, r)| (Vec3::Y * y, r)), 11.0);
    let arms: &[(f32, f32, f32)] = match look {
        0 => &[(-1.0, 0.36, 0.64), (1.0, 0.28, 0.60)],
        1 => &[(1.0, 0.30, 0.66)],
        2 => &[(-1.0, 0.30, 0.58), (1.0, 0.44, 0.76)],
        _ => &[(-1.0, 0.32, 0.62), (1.0, 0.32, 0.62)],
    };
    for (side, low, high) in arms {
        let (low, high, a) = (low * h, high * h, 0.108);
        let path = [
            (v(side * 0.10, low, 0.02), a * 0.9),
            (v(side * 0.27, low, 0.03), a),
            (v(side * 0.345, low + 0.05, 0.03), a),
            (v(side * 0.365, low + 0.13, 0.03), a),
            (v(side * 0.365, high - 0.06, 0.03), a),
            (v(side * 0.365, high - 0.015, 0.03), a * 0.6),
            (v(side * 0.365, high, 0.03), 0.0),
        ];
        cactus_limb(&mut s, &mut c, &path, 7.0);
    }
    if look == 1 || look == 2 {
        flower(&mut s, v(0.0, top, 0.02), v(0.1, 1.0, 0.25).normalize(), 0.12, Paint::Pink);
    }
    if look == 3 {
        for side in [-1.0, 1.0] {
            s.ball(v(side * 0.080, 0.68, 0.185), v(0.032, 0.055, 0.050), STILL, 6, Paint::Hollow, (0.0, 0.4));
        }
        let mouth: Vec<_> = (0..=6)
            .map(|k| {
                let a = k as f32 / 6.0 * PI;
                (v(0.075 * a.cos(), 0.49 + 0.065 * a.sin(), 0.222), 0.021)
            })
            .collect();
        s.tube(&mouth, 6, |_, _| 1.0, |_, _, _, _| (Paint::Hollow, 0.2));
    }
    s
}

pub fn dead_tree() -> Shape {
    fn branch(s: &mut Shape, c: &mut Chance, from: Vec3, along: Vec3, radius: f32, left: usize) {
        let middle = from + along * 0.5 + c.direction() * along.length() * 0.10;
        let to = from + along;
        let path = [(from, radius), (middle, radius * 0.8), (to, radius * if left == 0 { 0.15 } else { 0.62 })];
        s.tube(&path, 7, |_, _| 1.0, |_, _, _, n| (Paint::Bark, lit(0.15, 0.8, n)));
        for _ in 0..if left == 0 { 0 } else { 3 } {
            let next = (along.normalize() + c.direction() * 0.9 + Vec3::Y * 0.15).normalize_or(Vec3::Y);
            let next = next * along.length() * c.range(0.5, 0.75);
            branch(s, c, to, next, radius * 0.55, left - 1);
        }
    }
    let (mut s, mut c) = (Shape::default(), Chance::new(431));
    branch(&mut s, &mut c, Vec3::ZERO, v(0.1, 0.8, 0.0), 0.12, 3);
    s
}

/// A steer that did not make it.
pub fn skull() -> Shape {
    let mut s = Shape::default();
    let bone = (0.25, 1.0);
    s.ball(v(0.0, 0.14, 0.0), v(0.13, 0.11, 0.13), STILL, 8, Paint::Bone, bone);
    s.rod(v(0.0, 0.13, 0.05), v(0.0, 0.07, 0.30), (0.09, 0.06), 9, Paint::Bone, bone);
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.075, 0.16, 0.10), v(0.035, 0.035, 0.04), STILL, 5, Paint::Hollow, (0.0, 0.3));
        s.ball(v(side * 0.025, 0.09, 0.35), v(0.014, 0.018, 0.02), STILL, 4, Paint::Hollow, (0.0, 0.3));
        let horn = [(0.10, 0.18, 0.040), (0.24, 0.20, 0.034), (0.34, 0.28, 0.022), (0.36, 0.38, 0.0)];
        let horn = horn.map(|(x, y, r)| (v(side * x, y, -0.02), r));
        s.tube(&horn, 7, |_, _| 1.0, |_, t, _, n| (Paint::Bone, lit(0.2, 1.0, n) * (1.0 - 0.6 * t)));
    }
    s
}

pub fn tumbleweed() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(440));
    for _ in 0..46 {
        let (axis, r) = (c.direction(), c.range(0.16, 0.25));
        let side = axis.any_orthonormal_vector();
        let (start, long) = (c.range(0.0, TAU), c.range(1.5, 3.5));
        let mut last = None;
        for k in 0..=5 {
            let at = Quat::from_axis_angle(axis, start + long * k as f32 / 5.0) * side * r + axis * c.range(0.02, 0.06);
            if let Some(from) = last {
                let along: Vec3 = at - from;
                s.leaf(from, along, 0.018, at.normalize_or(Vec3::Y), Paint::Straw, (0.2, 0.9));
            }
            last = Some(at);
        }
    }
    s
}

/// A fence that has seen better days.
pub fn wire_border(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(450 + look as u32));
    let lean = v(c.range(-0.05, 0.05), 0.30, c.range(-0.04, 0.04));
    s.rod(v(-0.5, 0.0, 0.0), v(-0.5, 0.0, 0.0) + lean, (0.050, 0.042), 7, Paint::Bone, (0.1, 0.7));
    for y in [0.13, 0.24] {
        let sag = |t: f32| v(t - 0.5, y - 0.03 * (t * PI).sin(), 0.0);
        for k in 0..5 {
            s.rod(sag(k as f32 / 5.0), sag((k + 1) as f32 / 5.0), (0.009, 0.009), 4, Paint::Bone, (0.1, 0.6));
            let at = sag((k as f32 + 0.5) / 5.0);
            s.leaf(at - v(0.01, 0.025, 0.0), v(0.02, 0.05, 0.0), 0.008, Vec3::Z, Paint::Coal, (0.6, 1.0));
            s.leaf(at - v(-0.01, 0.025, 0.0), v(-0.02, 0.05, 0.0), 0.008, Vec3::Z, Paint::Coal, (0.6, 1.0));
        }
    }
    s
}

// --- Snow ----------------------------------------------------------------------------------------

fn fir_at(s: &mut Shape, c: &mut Chance, at: Vec3, height: f32, radius: f32, tiers: usize) {
    s.rod(at, at + Vec3::Y * height * 0.4, (radius * 0.20, radius * 0.16), 8, Paint::Bark, (0.2, 0.8));
    for k in 0..tiers {
        let t = k as f32 / tiers as f32;
        let low = height * (0.16 + 0.74 * t);
        let high = height * (0.16 + 0.74 * t + 0.92 / tiers as f32 + 0.10 * (1.0 - t));
        let (r, phase) = (radius * (1.0 - 0.78 * t), c.range(0.0, TAU));
        let points = 9.0;
        let edge = move |a: f32| 1.0 + 0.13 * (a * points + phase).cos();
        s.sheet(
            36,
            6,
            |u, w| {
                let a = if u >= 1.0 { 0.0 } else { u * TAU };
                // Under the branches first, then over them to the tip.
                let (out, y) = [(0.25, 0.10), (0.96, -0.02), (1.0, 0.0), (0.80, 0.22), (0.50, 0.52), (0.22, 0.82), (0.0, 1.0)][(w * 6.0).round() as usize];
                let droop = if out > 0.7 { 0.10 * (a * points + phase).cos() } else { 0.0 };
                at + polar(a, r * out * 1.0.lerp(edge(a), out), low + (high - low) * (y - droop * 0.6))
            },
            |u, w, _, n| {
                let snowy = 0.42 + 0.13 * (u * TAU * points + phase).cos() + 0.05 * (u * TAU * 4.0).sin();
                if w > snowy { (Paint::Snow, lit(0.35, 1.0, n)) } else { (Paint::Needle, 0.15 + 0.55 * w + 0.25 * n.y) }
            },
        );
    }
}

/// One fir, two or three, all under snow. The last is the one a hammer makes, with a star.
pub fn firs(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(500 + look as u32));
    let trees: &[(f32, f32, f32, f32)] = match look {
        0 => &[(0.0, 0.0, 0.94, 0.47)],
        1 => &[(-0.15, -0.06, 0.90, 0.36), (0.22, 0.14, 0.66, 0.28)],
        2 => &[(0.04, -0.16, 0.90, 0.33), (-0.21, 0.15, 0.64, 0.27), (0.22, 0.17, 0.72, 0.27)],
        _ => &[(0.0, 0.0, 0.86, 0.47)],
    };
    for (x, z, height, radius) in trees {
        fir_at(&mut s, &mut c, v(*x, 0.0, *z), *height, *radius, 4);
    }
    if look == 3 {
        for k in 0..9 {
            let paint = [Paint::Berry, Paint::Yellow, Paint::Violet][k % 3];
            s.ball(on_tree(k as f32 * 2.0 + 0.5), Vec3::splat(0.034), STILL, 5, paint, (0.3, 1.0));
        }
        for k in 0..5 {
            let (sin, cos) = (k as f32 / 5.0 * TAU).sin_cos();
            s.leaf(v(0.0, 0.86, 0.02), v(sin, cos, 0.25) * 0.11, 0.07, v(0.0, 0.6, 1.0).normalize(), Paint::Yellow, (0.8, 1.0));
        }
    }
    drift(&mut s, &mut c, v(0.0, 0.0, 0.0), 0.40, 0.07);
    s
}

/// Up and round the Christmas tree, from 0 at the bottom to 18.
fn on_tree(k: f32) -> Vec3 {
    let t = k / 18.0;
    polar(k * 2.4, 0.41 * (1.0 - 0.75 * t), 0.20 + 0.52 * t)
}

/// The light bulbs of one colour on it.
pub fn bulbs(colour: usize) -> Shape {
    let mut s = Shape::default();
    for k in (colour..18).step_by(4) {
        s.ball(on_tree(k as f32), v(0.019, 0.027, 0.019), STILL, 5, Paint::Snow, (1.0, 1.0));
    }
    s
}

/// Where the light of one colour comes from: a little outside, so that it falls on the branches too.
pub fn bulb_light(colour: usize) -> Vec3 {
    polar(colour as f32 / 4.0 * TAU + 0.4, 0.52, [0.24, 0.42, 0.30, 0.56][colour])
}

fn drift(s: &mut Shape, c: &mut Chance, at: Vec3, radius: f32, height: f32) {
    let phase = c.range(0.0, TAU);
    s.sheet(
        22,
        3,
        |u, w| {
            let a = if u >= 1.0 { 0.0 } else { u * TAU };
            let r = radius * (1.0 + 0.10 * (a * 3.0 + phase).sin()) * [1.0, 0.78, 0.4, 0.0][(w * 3.0).round() as usize];
            at + polar(a, r, height * [-0.05, 0.55, 0.92, 1.0][(w * 3.0).round() as usize])
        },
        |_, _, _, n| (Paint::Snow, lit(0.4, 1.0, n)),
    );
}

pub fn big_fir(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(520 + look as u32));
    fir_at(&mut s, &mut c, Vec3::ZERO, 1.9 + 0.5 * look as f32, 0.62 + 0.08 * look as f32, 5);
    drift(&mut s, &mut c, Vec3::ZERO, 0.5, 0.09);
    s
}

/// Ice that has grown out of the ground. Its own material makes it glow, so the paint hardly matters.
pub fn ice(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(540 + look as u32));
    let lean = [0.10, -0.12, 0.02][look];
    s.crystal(v(0.0, -0.05, -0.02), v(lean, 0.84, 0.03), 0.20, Paint::Facet, (0.35, 1.0));
    for k in 0..7 {
        let a = k as f32 / 7.0 * TAU + look as f32;
        let (out, high) = (c.range(0.32, 0.44), c.range(0.26, 0.52));
        s.crystal(polar(a, 0.14, -0.05), polar(a, out, high), c.range(0.06, 0.10), Paint::Facet, (0.35, 1.0));
    }
    s
}

pub fn ice_foot() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(550));
    for k in 0..6 {
        let at = polar(k as f32 / 6.0 * TAU, 0.27, 0.0);
        let size = c.range(0.15, 0.20);
        drift(&mut s, &mut c, at, size, 0.09);
    }
    s
}

pub fn snowman() -> Shape {
    let mut s = Shape::default();
    let snow = (0.3, 1.0);
    for (y, r) in [(0.26, 0.30), (0.65, 0.22), (0.96, 0.155)] {
        s.ball(v(0.0, y, 0.0), Vec3::splat(r), STILL, 12, Paint::Snow, snow);
    }
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.055, 1.00, 0.135), Vec3::splat(0.02), STILL, 4, Paint::Hollow, (0.0, 1.0));
        s.rod(v(side * 0.18, 0.70, 0.0), v(side * 0.48, 0.88, 0.05), (0.015, 0.010), 5, Paint::Bark, (0.2, 0.8));
        s.rod(v(side * 0.40, 0.83, 0.04), v(side * 0.42, 0.95, 0.08), (0.009, 0.006), 4, Paint::Bark, (0.2, 0.8));
    }
    s.rod(v(0.0, 0.96, 0.13), v(0.02, 0.94, 0.34), (0.03, 0.003), 7, Paint::Carrot, (0.2, 1.0));
    for y in [0.56, 0.66, 0.76] {
        s.ball(v(0.0, y, 0.215), Vec3::splat(0.02), STILL, 4, Paint::Hollow, (0.0, 1.0));
    }
    // A scarf, and a hat.
    s.turned(&[(0.0, 0.80), (0.17, 0.80), (0.185, 0.835), (0.16, 0.87), (0.0, 0.87)], 18, |u, _, _, _| (Paint::Berry, if (u * 18.0) as i32 % 4 < 2 { 0.9 } else { 0.3 }));
    s.brick(v(0.09, 0.70, 0.20), v(0.035, 0.12, 0.012), 0.005, Quat::from_rotation_z(0.15), Paint::Berry, (0.3, 0.9));
    s.turned(&[(0.0, 1.07), (0.20, 1.07), (0.20, 1.09), (0.12, 1.10), (0.115, 1.28), (0.0, 1.29)], 18, |_, _, _, n| (Paint::Coal, lit(0.0, 0.5, n)));
    s
}

pub fn snow_border(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(560 + look as u32));
    let (a, b) = (c.range(0.0, TAU), 0.17 + 0.02 * look as f32);
    s.sheet(
        10,
        8,
        |u, w| {
            let x = u * 1.04 - 0.52;
            let across = (w - 0.5) * 2.0;
            // The ends of all of them fit together.
            let bump = 1.0 + 0.22 * (x * PI).cos() * (x * 9.0 + a).sin();
            v(x, b.min(0.17) * bump * (1.0 - across * across) - 0.01, across * 0.24)
        },
        |_, _, _, n| (Paint::Snow, lit(0.3, 1.0, n)),
    );
    s
}

/// A lamp post; its light is a model of its own.
pub fn iron_lantern() -> Shape {
    let mut s = Shape::default();
    let iron = |s: &mut Shape, profile: &[(f32, f32)]| s.turned(profile, 14, |_, _, _, n| (Paint::Coal, lit(0.0, 0.6, n)));
    iron(&mut s, &[(0.0, 0.0), (0.11, 0.0), (0.10, 0.05), (0.04, 0.09), (0.028, 0.14), (0.026, 0.88), (0.05, 0.91), (0.09, 0.95), (0.0, 0.95)]);
    iron(&mut s, &[(0.0, 1.14), (0.12, 1.14), (0.10, 1.18), (0.03, 1.25), (0.0, 1.29)]);
    for k in 0..4 {
        let at = polar((k as f32 + 0.5) * PI / 2.0, 0.085, 0.94);
        s.rod(at, at + Vec3::Y * 0.21, (0.009, 0.009), 4, Paint::Coal, (0.0, 0.6));
    }
    s
}

/// The same with snow on it.
pub fn lantern() -> Shape {
    let mut s = iron_lantern();
    s.turned(&[(0.125, 1.145), (0.115, 1.19), (0.05, 1.255), (0.0, 1.30)], 14, |_, _, _, n| (Paint::Snow, lit(0.4, 1.0, n)));
    s
}

pub fn lamp_light() -> Shape {
    let mut s = Shape::default();
    s.ball(Vec3::Y * 1.04, v(0.065, 0.085, 0.065), STILL, 7, Paint::Yellow, (1.0, 1.0));
    s
}

// --- Retro ---------------------------------------------------------------------------------------

/// Everything out here is made of cubes this wide.
const VOXEL: f32 = 0.125;

/// Cubes from pictures: one text per layer from the bottom up, one letter per cube, rows away from the
/// viewer first.
fn voxels(s: &mut Shape, size: f32, layers: &[&[&str]], paint: impl Fn(char) -> Paint) {
    let cell = |x: i32, y: i32, z: i32| -> Option<char> {
        let row = layers.get(usize::try_from(y).ok()?)?.get(usize::try_from(z).ok()?)?;
        row.chars().nth(usize::try_from(x).ok()?).filter(|c| *c != ' ')
    };
    for (y, layer) in layers.iter().enumerate() {
        for (z, row) in layer.iter().enumerate() {
            for (x, letter) in row.chars().enumerate() {
                if letter == ' ' {
                    continue;
                }
                let (x, y, z) = (x as i32, y as i32, z as i32);
                let at = v(
                    x as f32 + 0.5 - row.len() as f32 / 2.0,
                    y as f32 + 0.5,
                    z as f32 + 0.5 - layer.len() as f32 / 2.0,
                );
                // Every cube has a shade of its own, and only the sides that can be seen.
                let own = ((x * 7 + y * 13 + z * 5) % 4) as f32 * 0.07;
                for (normal, shade) in [
                    (Vec3::X, 0.45),
                    (Vec3::NEG_X, 0.45),
                    (Vec3::Y, 0.75),
                    (Vec3::NEG_Y, 0.0),
                    (Vec3::Z, 0.55),
                    (Vec3::NEG_Z, 0.25),
                ] {
                    let next = normal.as_ivec3() + IVec3::new(x, y, z);
                    if cell(next.x, next.y, next.z).is_some() {
                        continue;
                    }
                    let u = if normal.y != 0.0 { Vec3::X } else { Vec3::Y.cross(normal) };
                    let w = normal.cross(u);
                    let corner = |a: f32, b: f32| (at + (normal + u * a + w * b) * 0.5) * size;
                    s.flat(&[corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], paint(letter), shade + own);
                }
            }
        }
    }
}

fn paint8(letter: char) -> Paint {
    match letter {
        'g' => Paint::Green8,
        'b' => Paint::Brown8,
        'r' => Paint::Red8,
        'w' => Paint::White8,
        'c' => Paint::Coin8,
        's' => Paint::Brick8,
        _ => Paint::Hollow,
    }
}

/// The solid ones: a slab with slanted edges, as home computers drew them.
pub fn retro_barrier() -> Shape {
    let mut s = Shape::default();
    let (half, high, bevel) = (0.49, 0.68, 0.10);
    let ring = |r: f32, y: f32| [v(-r, y, r), v(r, y, r), v(r, y, -r), v(-r, y, -r)];
    let rings = [ring(half, 0.0), ring(half, high - bevel), ring(half - bevel, high)];
    for i in 0..4 {
        let k = (i + 1) % 4;
        // Lit from the top left, whatever the real light does.
        s.flat(&[rings[0][i], rings[0][k], rings[1][k], rings[1][i]], Paint::Brick8, [0.10, 0.0, 0.1, 0.55][i]);
        s.flat(&[rings[1][i], rings[1][k], rings[2][k], rings[2][i]], Paint::Brick8, [0.05, 0.0, 1.0, 1.0][i]);
    }
    s.flat(&rings[2], Paint::Brick8, 0.6);
    s
}

pub fn retro_tree(look: usize) -> Shape {
    let mut s = Shape::default();
    let trunk: &[&str] = &["       ", "       ", "   b   ", "  bbb  ", "   b   ", "       ", "       "];
    let thin: &[&str] = &["       ", "       ", "       ", "   b   ", "       ", "       ", "       "];
    let wide: &[&str] = &["  ggg  ", " ggggg ", "ggggggg", "ggggggg", "ggggggg", " ggggg ", "  ggg  "];
    let less: &[&str] = &["       ", "  ggg  ", " ggggg ", " ggggg ", " ggggg ", "  ggg  ", "       "];
    let tip: &[&str] = &["       ", "       ", "   g   ", "  ggg  ", "   g   ", "       ", "       "];
    let fruit: &[&str] = &["  ggr  ", " ggggg ", "ggggggr", "ggggggg", "rgggggg", " ggggg ", "  grg  "];
    let layers: Vec<&[&str]> = match look {
        0 => vec![trunk, thin, thin, less, wide, fruit, wide, less, tip],
        _ => vec![trunk, thin, wide, less, wide, less, less, tip, tip],
    };
    voxels(&mut s, VOXEL * 1.5, &layers, paint8);
    s
}

pub fn retro_flower(look: usize) -> Shape {
    let mut s = Shape::default();
    let stem: &[&str] = &["   ", " g ", "   "];
    let leaves: &[&str] = &["   ", "ggg", "   "];
    let bloom: &[&str] = if look == 0 { &[" r ", "rcr", " r "] } else { &[" w ", "wcw", " w "] };
    voxels(&mut s, VOXEL * 0.7, &[stem, leaves, stem, bloom], paint8);
    s
}

pub fn retro_mushroom() -> Shape {
    let mut s = Shape::default();
    let stem: &[&str] = &["     ", " www ", " www ", " www ", "     "];
    let cap: &[&str] = &[" rrr ", "rrwrr", "rrrrr", "wrrrw", " rrr "];
    let top: &[&str] = &["     ", " rrr ", " rwr ", " rrr ", "     "];
    voxels(&mut s, VOXEL * 0.8, &[stem, stem, cap, cap, top], paint8);
    s
}

pub fn retro_cloud(look: usize) -> Shape {
    let mut s = Shape::default();
    let low: &[&str] = &["  wwwww   ", " wwwwwwww ", "wwwwwwwwww", " wwwwwwww ", "  wwww    "];
    let high: &[&str] = &["          ", "  wwww    ", " wwwwwww  ", "   wwwww  ", "          "];
    let tip: &[&str] = &["          ", "          ", "  www     ", "          ", "          "];
    let layers: &[&[&str]] = if look == 0 { &[low, high, tip] } else { &[low, high] };
    voxels(&mut s, 0.22, layers, paint8);
    s
}

pub fn retro_coin() -> Shape {
    let mut s = Shape::default();
    let layers: [&[&str]; 8] =
        [&["  cc  "], &[" cccc "], &["cc  cc"], &["cc  cc"], &["cc  cc"], &["cc  cc"], &[" cccc "], &["  cc  "]];
    voxels(&mut s, 0.06, &layers, paint8);
    s
}

pub fn retro_border() -> Shape {
    let mut s = Shape::default();
    // A white fence, one tile wide.
    for x in [-0.375, -0.125, 0.125, 0.375] {
        s.cuboid(v(x, 0.13, 0.0), v(0.06, 0.13, 0.03), STILL, Paint::White8, (0.1, 1.0));
        s.cuboid(v(x, 0.28, 0.0), v(0.03, 0.02, 0.03), STILL, Paint::White8, (0.1, 1.0));
    }
    s.cuboid(v(0.0, 0.17, -0.035), v(0.5, 0.025, 0.02), STILL, Paint::White8, (0.0, 0.8));
    s
}

// --- The club ------------------------------------------------------------------------------------

/// A ball of little mirrors around the origin.
pub fn mirror_ball(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(700 + look as u32));
    const RADIUS: f32 = 0.42;
    s.ball(Vec3::ZERO, Vec3::splat(RADIUS * 0.965), STILL, 10, Paint::Hollow, (0.0, 0.6));
    const ROWS: usize = 13;
    for j in 0..ROWS {
        let (low, high) = (j as f32 / ROWS as f32, (j + 1) as f32 / ROWS as f32);
        let count = ((((low + high) * 0.5 * PI).sin() * 26.0) as usize).max(4);
        for i in 0..count {
            // Not quite in line, so that they do not all glint at once.
            let tilt = c.direction() * 0.010;
            let corner = |a: f32, b: f32| {
                let u = (i as f32 + a) / count as f32;
                on_ball(u.min(0.99999), low.lerp(high, b)) * RADIUS
            };
            let mut corners = [corner(0.06, 0.06), corner(0.06, 0.94), corner(0.94, 0.94), corner(0.94, 0.06)];
            corners[0] += tilt;
            corners[2] -= tilt;
            let zone = ((i as f32 / count as f32 + look as f32 * 0.3) * TAU).sin() * 0.25 + low * 0.6;
            s.flat(&corners, Paint::Mirror, (zone + c.range(0.0, 0.45)).rem_euclid(1.0));
        }
    }
    s
}

/// A loudspeaker that points up. Its cone is a model of its own, because it moves.
pub fn speaker(look: usize) -> Shape {
    let mut s = Shape::default();
    let wood = if look == 2 { Paint::Rubber } else { Paint::Cabinet };
    let (half, high) = (0.46, 0.50);
    // A cabinet with the corners cut off, open at the top.
    let corner = |k: usize, r: f32, y: f32| {
        let cut = r * 0.72;
        let (x, z) = [(-cut, r), (cut, r), (r, cut), (r, -cut), (cut, -r), (-cut, -r), (-r, -cut), (-r, cut)][k];
        v(x, y, z)
    };
    for k in 0..8 {
        let n = (k + 1) % 8;
        let side = [0.55, 0.4, 0.35, 0.3, 0.2, 0.3, 0.45, 0.6][k];
        s.flat(&[corner(k, half, 0.0), corner(n, half, 0.0), corner(n, half, high - 0.03), corner(k, half, high - 0.03)], wood, side);
        s.flat(&[corner(k, half, high - 0.03), corner(n, half, high - 0.03), corner(n, half - 0.03, high), corner(k, half - 0.03, high)], wood, 1.0);
        // The front, up to the round hole.
        let hole = |k: usize| polar(PI * 0.5 + PI / 8.0 - k as f32 * PI / 4.0, 0.365, high);
        s.flat(&[corner(k, half - 0.03, high), corner(n, half - 0.03, high), hole(n), hole(k)], wood, 0.7);
    }
    // The ring around the cone, with screws.
    let ring = [(0.34, high - 0.02), (0.405, high), (0.40, high + 0.02), (0.35, high + 0.025), (0.335, high)];
    s.turned(&ring, 32, |_, _, _, n| (if look == 2 { Paint::Coal } else { Paint::Rubber }, lit(0.1, 0.9, n)));
    for k in 0..4 {
        let at = polar((k as f32 + 0.5) * PI / 2.0, 0.53, high + 0.004);
        s.ball(at * v(0.98, 1.0, 0.98), v(0.022, 0.012, 0.022), STILL, 5, Paint::Chrome, (0.2, 1.0));
    }
    s
}

pub fn speaker_cone(look: usize) -> Shape {
    let mut s = Shape::default();
    let high = 0.50;
    // The soft edge, the cone, and the cap in its middle.
    s.turned(&[(0.342, high - 0.01), (0.325, high + 0.022), (0.30, high + 0.018), (0.285, high - 0.01)], 32, |_, _, _, n| (Paint::Rubber, lit(0.0, 1.0, n)));
    let deep = if look == 2 { 0.24 } else { 0.13 };
    s.turned(&[(0.285, high - 0.01), (0.21, high - deep * 0.55), (0.10, high - deep)], 32, |u, t, _, _| {
        (Paint::Cone, 0.75 - 0.5 * t + 0.08 * (u * TAU * 16.0).cos())
    });
    if look == 2 {
        // A horn with a plug on three struts.
        s.ball(v(0.0, high - 0.12, 0.0), v(0.055, 0.09, 0.055), STILL, 8, Paint::Chrome, (0.2, 1.0));
        s.turned(&[(0.105, high - deep), (0.0, high - deep)], 16, |_, _, _, _| (Paint::Hollow, 0.0));
        for k in 0..3 {
            let out = polar(k as f32 / 3.0 * TAU + 0.5, 0.23, high - 0.09);
            s.rod(v(0.0, high - 0.12, 0.0), out, (0.013, 0.013), 5, Paint::Chrome, (0.2, 1.0));
        }
    } else {
        let cap = [(0.115, high - deep - 0.005), (0.105, high - deep + 0.045), (0.07, high - deep + 0.085), (0.0, high - deep + 0.10)];
        s.turned(&cap, 24, |_, _, _, n| (Paint::Copper, lit(0.1, 1.0, n)));
    }
    s
}

/// A tower of loudspeakers for the edge of the floor, on a platform of its own.
pub fn tower() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, -0.07, 0.0), v(0.54, 0.07, 0.46), 0.02, STILL, Paint::Chrome, (0.05, 0.4));
    for (y, half, cone) in [(0.45, 0.45, 0.33), (1.22, 0.32, 0.23), (1.72, 0.18, 0.10)] {
        let wide = 0.45;
        s.brick(v(0.0, y, 0.0), v(wide, half - 0.01, 0.36), 0.03, STILL, Paint::Rubber, (0.0, 0.8));
        let mut front = Shape::default();
        front.turned(&[(cone, 0.0), (cone * 0.97, 0.03), (cone * 0.85, 0.025), (cone * 0.35, -0.05)], 26, |_, t, _, n| {
            (if t < 0.55 { Paint::Chrome } else { Paint::Cone }, lit(0.1, 0.9, n))
        });
        front.ball(v(0.0, -0.03, 0.0), Vec3::splat(cone * 0.4), STILL, 7, Paint::Copper, (0.1, 1.0));
        for x in if half < 0.2 { &[-0.22f32, 0.22] as &[f32] } else { &[0.0] } {
            s.add(&front, Transform::from_xyz(*x, y, 0.37).with_rotation(Quat::from_rotation_x(PI / 2.0)));
        }
    }
    s
}

/// The edge of the dance floor. The light tube on it is a model of its own.
pub fn club_border() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, -0.02, 0.0), v(0.5, 0.07, 0.10), 0.02, STILL, Paint::Chrome, (0.05, 0.5));
    s
}

pub fn light_tube() -> Shape {
    let mut s = Shape::default();
    s.rod(v(-0.48, 0.075, 0.0), v(0.48, 0.075, 0.0), (0.028, 0.028), 8, Paint::White8, (1.0, 1.0));
    s
}

/// One bar of a sound level meter, one high, to be stretched.
pub fn level_bar() -> Shape {
    let mut s = Shape::default();
    s.cuboid(v(0.0, 0.5, 0.0), v(0.15, 0.5, 0.10), STILL, Paint::White8, (1.0, 1.0));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snow_lies_the_right_way_up() {
        for shape in [snow_border(0), snow_border(2), ice_foot()] {
            assert!(shape.faces_up() > 0.9);
        }
    }

    #[test]
    fn models_are_sound() {
        for look in 0..3 {
            for (name, shape) in [
                ("bush", bush(look)),
                ("stump", stump(look)),
                ("statue", statue(look)),
                ("pyramid", pyramid(look)),
                ("cactus", cactus(look, 1.0)),
                ("rock", wasteland_rock(look)),
                ("firs", firs(look)),
                ("ice", ice(look)),
                ("ball", mirror_ball(look)),
                ("speaker", speaker(look)),
                ("cone", speaker_cone(look)),
            ] {
                shape.check(name);
            }
        }
        for (name, shape) in [
            ("logs", logs()),
            ("lion", statue(3)),
            ("sad cactus", cactus(3, 1.0)),
            ("christmas tree", firs(3)),
            ("bulbs", bulbs(3)),
            ("lawn", lawn(0, true)),
            ("palm", palm(1)),
            ("dead tree", dead_tree()),
            ("skull", skull()),
            ("tumbleweed", tumbleweed()),
            ("snowman", snowman()),
            ("lantern", lantern()),
            ("tower", tower()),
            ("coin", retro_coin()),
            ("snow bank", snow_border(0)),
            ("barrier", retro_barrier()),
        ] {
            shape.check(name);
        }
    }
}
