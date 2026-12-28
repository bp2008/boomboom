//! Skull Cove: a beach with a river, two ships that lie side by side, and the ship of the captain, which something from
//! below holds on to.

use super::{
    arenas::{self, row, thing},
    bulwarks,
    Chance,
    models::{STILL, boulder, palm, pebbles, polar, undergrowth, v},
    shape::{Paint, Shape, lit},
    theme::{Air, Draft, Drift, Facing, Fitted, Gate, Ground, HERE, Land, Motion, Placed, Prop, RawModel, Skin, Theme, day, dry, painted, placed, prop, rgb, rubble, scenery, solo},
};
use bevy::prelude::*;
use boomboom_rules::{Terrain, World as Rules};
use std::f32::consts::{PI, TAU};

/// What has to be in the picture. The beach with the ship that lies off it, both ships, and the last one with whatever
/// is around it.
pub fn overview(stage: u8) -> Option<Rect> {
    Some(match stage {
        0 => Rect::new(-2.2, -2.6, 31.6, 19.0),
        1 => Rect::new(-2.6, -2.8, 30.4, 18.2),
        _ => Rect::new(-6.6, -2.6, 27.6, 22.0),
    })
}

/// A place on the board, in tiles from its lower left corner, for shapes that are made for all of it at once. They have
/// to be put at [`CORNER`].
pub fn on(p: Vec2, y: f32) -> Vec3 {
    v(p.x, y, -p.y)
}
pub const CORNER: Vec2 = Vec2::splat(-0.5);

fn round(u: f32) -> f32 {
    if u >= 1.0 { 0.0 } else { u * TAU }
}

// --- What ships are made of ----------------------------------------------------------------------

/// The outline of a deck: from the lower left corner to the right along its lower side, and back along the upper one.
fn rim(band: &[[Vec2; 2]]) -> Vec<Vec2> {
    band.iter().map(|b| b[0]).chain(band.iter().rev().map(|b| b[1])).collect()
}

/// The colours of a ship: its hull, the band along it, and its rails.
#[derive(Clone, Copy)]
struct Livery {
    hull: Paint,
    band: Paint,
    rail: Paint,
}

/// The sides of a ship around a deck, `high` above it at each place, with gun ports.
fn sides(outline: &[Vec2], livery: Livery, high: impl Fn(Vec2) -> f32) -> Shape {
    let mut s = Shape::default();
    let n = outline.len();
    let middle = outline.iter().sum::<Vec2>() / n as f32;
    let point = |i: usize| outline[i % n];
    let out = |i: usize| {
        let along = point(i + 1) - point(i + n - 1);
        vec2(along.y, -along.x).normalize_or(point(i) - middle)
    };
    // From the inside of the rail over it and down into the water. How far out, and how high.
    let profile = |h: f32| [(-0.13, 0.0), (-0.13, h), (0.16, h), (0.16, h - 0.10), (0.08, h - 0.12), (0.10, -0.02), (0.18, -0.06), (0.18, -0.16), (0.09, -0.18), (0.02, -0.75), (-0.30, -1.5)];
    let last = profile(0.0).len() - 1;
    s.sheet(
        n,
        last,
        |u, t| {
            let i = (u * n as f32).round() as usize % n;
            let (away, y) = profile(high(point(i)).max(0.02))[(t * last as f32).round() as usize];
            on(point(i) + out(i) * away, y)
        },
        |u, t, _, normal| {
            let k = (t * last as f32) as usize;
            let paint = match k { 1 | 2 => livery.rail, 5 | 6 | 7 => livery.band, _ => livery.hull };
            (paint, lit(0.12, 0.92, normal) - if k >= 8 { 0.10 * ((u * n as f32) as i32 % 2) as f32 } else { 0.0 })
        },
    );
    // Posts along the rail, and a gun behind every third gap.
    for i in 0..n {
        let (p, o) = (point(i), out(i));
        let h = high(p);
        if h < 0.2 {
            continue;
        }
        let turn = Quat::from_rotation_y(o.y.atan2(o.x));
        s.brick(on(p + o * 0.02, h * 0.5), v(0.19, h * 0.5 + 0.03, 0.05), 0.015, turn, livery.hull, (0.3, 1.0));
        if i % 3 == 1 {
            let at = (p + point(i + 1)) / 2.0;
            s.brick(on(at + o * 0.10, h * 0.42), v(0.05, 0.13, 0.15), 0.01, turn, livery.band, (0.2, 0.9));
            s.rod(on(at + o * 0.05, h * 0.42), on(at + o * 0.42, h * 0.42), (0.075, 0.060), 9, Paint::Iron, (0.1, 0.9));
        }
    }
    s
}

/// A mast that has been shot away, with what holds it.
fn broken_mast(high: f32, seed: u32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    s.turned(&[(0.34, 0.0), (0.34, 0.10), (0.28, 0.14), (0.22, 0.16), (0.20, high)], 16, |u, t, _, n| (if (0.30..0.42).contains(&t) { Paint::Iron } else { Paint::Timber }, lit(0.15, 0.95, n) - 0.10 * ((u * 16.0) as i32 % 2) as f32));
    for k in 0..9 {
        let a = k as f32 * TAU / 9.0;
        let from = polar(a, 0.14, high - 0.05);
        s.crystal(from, from + polar(a, c.range(0.0, 0.09), c.range(0.12, 0.42)), 0.06, Paint::Straw, (0.2, 1.0));
    }
    // Ropes around it.
    for y in [0.45, 0.50, 0.55] {
        s.tube(&(0..=14).map(|k| (polar(k as f32 * TAU / 14.0, 0.235, y), 0.025)).collect::<Vec<_>>(), 5, |_, _| 1.0, |_, _, _, n| (Paint::Straw, lit(0.2, 1.0, n)));
    }
    s
}

/// A mast with its sails, which are taken in or set. It is as high as the ship is long, so only for those further away.
fn mast(high: f32, wide: f32, is_set: bool, cloth: Paint) -> Shape {
    let mut s = Shape::default();
    s.rod(Vec3::ZERO, v(0.0, high, 0.0), (0.17, 0.07), 10, Paint::Timber, (0.1, 0.9));
    s.turned(&[(0.10, high * 0.60), (0.34, high * 0.64), (0.36, high * 0.68), (0.33, high * 0.68), (0.30, high * 0.65), (0.0, high * 0.65)], 14, |_, _, _, n| (Paint::Timber, lit(0.1, 0.9, n)));
    for (at, share) in [(0.40, 1.0), (0.62, 0.78), (0.84, 0.55)] {
        let (y, half) = (high * at, wide * share / 2.0);
        s.rod(v(-half, y, 0.16), v(half, y, 0.16), (0.055, 0.055), 7, Paint::Timber, (0.1, 0.9));
        if is_set {
            // Full of wind.
            let drop = high * 0.19;
            let place = |u: f32, t: f32| {
                let x = (u * 2.0 - 1.0) * half * (0.94 + 0.10 * t);
                let belly = 0.55 * share * (PI * u).sin().max(0.0).powf(0.7) * (PI * (0.15 + 0.80 * t)).sin();
                v(x, y - drop * t, 0.20 + belly)
            };
            s.sheet(14, 8, |u, t| place(u, 1.0 - t), |u, t, _, n| (cloth, lit(0.25, 1.0, n) - 0.08 * ((u * 7.0) as i32 % 2) as f32 - 0.1 * t));
            s.sheet(14, 8, |u, t| place(1.0 - u, 1.0 - t) - Vec3::Z * 0.02, |_, _, _, n| (cloth, lit(0.05, 0.7, n)));
        } else {
            // Rolled up along the spar.
            let path: Vec<(Vec3, f32)> = (0..=18).map(|k| k as f32 / 18.0).map(|t| (v(-half * 0.94 + half * 1.88 * t, y - 0.10, 0.20), 0.13 * (1.0 + 0.25 * (t * 40.0).sin()) * (0.35 + 0.65 * (t * PI).sin().max(0.0).powf(0.3)))).collect();
            s.tube(&path, 9, |_, _| 1.0, |_, _, _, n| (cloth, lit(0.15, 1.0, n)));
        }
    }
    // Shrouds down to both sides.
    for side in [-1.0, 1.0] {
        for k in 0..3 {
            s.rod(v(0.0, high * 0.63, 0.0), v(side * 1.7, 0.4, -0.5 + 0.5 * k as f32), (0.018, 0.018), 4, Paint::Tar, (0.1, 0.8));
        }
        for k in 1..7 {
            let t = k as f32 / 8.0;
            let at = |z: f32| v(0.0, high * 0.63, 0.0).lerp(v(side * 1.7, 0.4, z), t);
            s.rod(at(-0.5), at(0.5), (0.012, 0.012), 4, Paint::Tar, (0.1, 0.8));
        }
    }
    s
}

/// A black flag with a skull on it, that hangs to the right of its pole.
fn flag(size: f32) -> Shape {
    let mut s = Shape::default();
    let at = |u: f32, t: f32| v(u * 1.5, t - 1.0 + 0.06 * (u * 7.0).sin() * u, 0.10 * (u * 6.0 + t).sin() * u) * size;
    for (front, z) in [(true, 0.0), (false, -0.012)] {
        s.sheet(12, 6, |u, t| at(if front { u } else { 1.0 - u }, t) + Vec3::Z * z, |_, _, _, n| (Paint::Rubber, lit(0.05, 0.6, n)));
    }
    let on_flag = |x: f32, y: f32, z: f32| at(x / 1.5, y + 1.0) + Vec3::Z * z;
    s.ball(on_flag(0.72, -0.40, 0.03 * size), v(0.20, 0.18, 0.03) * size, STILL, 8, Paint::Bone, (0.6, 1.0));
    s.brick(on_flag(0.72, -0.60, 0.03 * size), v(0.11, 0.07, 0.025) * size, 0.01 * size, STILL, Paint::Bone, (0.5, 0.95));
    for side in [-1.0, 1.0] {
        s.ball(on_flag(0.72 + side * 0.08, -0.42, 0.06 * size), v(0.055, 0.055, 0.02) * size, STILL, 6, Paint::Hollow, (0.0, 0.5));
        let bone = |x: f32, y: f32| on_flag(0.72 + x, -0.72 + y, 0.04 * size);
        s.rod(bone(side * -0.26, -0.10), bone(side * 0.26, 0.10), (0.032 * size, 0.032 * size), 6, Paint::Bone, (0.5, 1.0));
    }
    s
}

// --- On the board --------------------------------------------------------------------------------

/// A crate with a cross on it, or two barrels, or a net full of cargo.
fn cargo(look: usize) -> Shape {
    let mut s = Shape::default();
    match look {
        0 => {
            let h = 0.33;
            s.cuboid(v(0.0, h, 0.0), v(0.37, h, 0.37), STILL, Paint::Timber, (0.25, 0.75));
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                s.brick(v(x * 0.36, h, z * 0.36), v(0.055, h + 0.02, 0.055), 0.012, STILL, Paint::Straw, (0.2, 0.9));
            }
            for y in [0.05, h * 2.0 - 0.03] {
                for (at, half) in [(v(0.0, y, 0.38), v(0.36, 0.05, 0.03)), (v(0.0, y, -0.38), v(0.36, 0.05, 0.03)), (v(0.38, y, 0.0), v(0.03, 0.05, 0.36)), (v(-0.38, y, 0.0), v(0.03, 0.05, 0.36))] {
                    s.brick(at, half, 0.01, STILL, Paint::Straw, (0.25, 0.95));
                }
            }
            for a in [0.72, -0.72] {
                s.brick(v(0.0, h, 0.385), v(0.045, 0.40, 0.018), 0.008, Quat::from_rotation_z(a), Paint::Straw, (0.3, 0.9));
                s.brick(v(0.0, h * 2.0 + 0.01, 0.0), v(0.045, 0.45, 0.018), 0.008, Quat::from_rotation_y(a) * Quat::from_rotation_x(PI / 2.0), Paint::Straw, (0.4, 1.0));
            }
        }
        1 => {
            for (x, z, turn) in [(-0.20, -0.08, 0.0), (0.21, 0.10, 0.4)] {
                s.add(&barrel(), Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(turn)));
            }
        }
        _ => {
            for (x, y, z, r) in [(-0.17, 0.16, 0.08, 0.23), (0.18, 0.15, 0.10, 0.22), (0.02, 0.17, -0.17, 0.24), (0.02, 0.42, 0.0, 0.23)] {
                s.ball(v(x, y, z), v(r * 1.05, r * 0.86, r), STILL, 9, Paint::Canvas, (0.0, 0.85));
                s.ball(v(x, y + r * 0.86, z), v(0.05, 0.06, 0.05), STILL, 5, Paint::Straw, (0.1, 0.9));
            }
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0;
                let path: Vec<(Vec3, f32)> = (0..=8).map(|j| j as f32 / 8.0).map(|t| (polar(a + 0.25 * (t * 9.0).sin(), 0.42 * (t * 1.45).cos().powf(0.6) + 0.02, 0.02 + 0.68 * (t * 1.5).sin()), 0.016)).collect();
                s.tube(&path, 5, |_, _| 1.0, |_, _, _, n| (Paint::Tar, lit(0.2, 1.0, n)));
            }
        }
    }
    s
}
pub fn barrel() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (0.155, 0.0), (0.178, 0.12), (0.192, 0.28), (0.178, 0.44), (0.155, 0.56), (0.135, 0.56), (0.13, 0.53), (0.0, 0.53)], 18, |u, t, _, n| (Paint::Timber, lit(0.10, 0.85, n) - 0.12 * ((u * 18.0) as i32 % 2) as f32 - if t > 0.8 { 0.1 } else { 0.0 }));
    for (y, r) in [(0.09, 0.176), (0.19, 0.189), (0.36, 0.189), (0.46, 0.178)] {
        s.turned(&[(r - 0.01, y - 0.025), (r + 0.008, y - 0.022), (r + 0.008, y + 0.022), (r - 0.01, y + 0.025)], 18, |_, _, _, n| (Paint::Iron, lit(0.1, 0.9, n)));
    }
    s
}

/// A bush of broad leaves, with coconuts.
fn thicket(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1500 + look as u32));
    s.ball(v(0.0, 0.10, 0.0), v(0.26, 0.14, 0.26), STILL, 6, Paint::LeafDeep, (0.0, 0.2));
    for ring in 0..3 {
        for k in 0..7 {
            let a = (k as f32 + ring as f32 * 0.5) * TAU / 7.0 + c.range(-0.15, 0.15);
            let out = polar(a, 1.0, 0.0);
            let (reach, lift) = (0.50 - 0.12 * ring as f32, 0.30 + 0.16 * ring as f32);
            let at = |t: f32| v(0.0, 0.12, 0.0) + out * reach * t + Vec3::Y * (lift * 1.9 * t - lift * 1.5 * t * t);
            let side = out.cross(Vec3::Y);
            let paint = if (k + ring) % 3 == 0 { Paint::LeafBright } else { Paint::LeafDeep };
            for (flip, low) in [(1.0, 0.30), (-1.0, 0.12)] {
                s.sheet(2, 6, |u, t| at(t) + side * flip * (u - 0.5) * 0.22 * (t * PI).sin().max(0.03) + Vec3::Y * (u - 0.5).abs() * 0.09, |u, t, _, _| (paint, low + 0.55 * t + 0.10 * (1.0 - (u - 0.5).abs() * 2.0) + 0.05 * ring as f32));
            }
        }
    }
    if look != 1 {
        for k in 0..3 {
            s.ball(polar(k as f32 * 2.1 + 0.6, 0.13, 0.36), Vec3::splat(0.080), STILL, 7, Paint::Bark, (0.2, 1.0));
        }
    }
    s
}

/// Rocks of the shore, with something green on them.
fn crag(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1520 + look as u32));
    let paint = [Paint::Stone, Paint::Tomb, Paint::Sandstone][look];
    boulder(&mut s, &mut c, v(0.0, 0.26, 0.0), v(0.43, 0.42, 0.41), 16, 9, paint);
    let side = [-1.0, 1.0, 0.4][look];
    boulder(&mut s, &mut c, v(0.27 * side, 0.12, 0.27), v(0.20, 0.18, 0.19), 11, 6, paint);
    boulder(&mut s, &mut c, v(-0.24 * side, 0.52, -0.08), v(0.24, 0.22, 0.24), 12, 7, paint);
    for _ in 0..26 {
        let d = polar(c.range(0.0, TAU), c.range(0.05, 0.30), 0.0);
        let from = d + Vec3::Y * (0.70 - 0.7 * d.length_squared() * 5.0 * 0.6);
        s.leaf(from, (d * 0.5 + c.direction() * 0.10 + Vec3::Y * 0.10) * 0.7, 0.06, Vec3::Y, Paint::Moss, (0.2, 0.95));
    }
    s
}


/// A ship's gun that looks at the viewer.
pub fn gun() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        for (z, high) in [(-0.22, 0.17), (0.06, 0.25)] {
            s.brick(v(side * 0.17, 0.10 + high / 2.0, z), v(0.045, high / 2.0, 0.15), 0.015, STILL, Paint::Crimson, (0.15, 0.9));
        }
        for z in [-0.26, 0.10] {
            s.rod(v(side * 0.17, 0.09, z), v(side * 0.26, 0.09, z), (0.09, 0.09), 12, Paint::Timber, (0.1, 0.9));
            s.rod(v(side * 0.25, 0.09, z), v(side * 0.275, 0.09, z), (0.035, 0.03), 8, Paint::Iron, (0.2, 1.0));
        }
    }
    s.brick(v(0.0, 0.14, -0.08), v(0.16, 0.04, 0.26), 0.01, STILL, Paint::Timber, (0.1, 0.7));
    // The barrel, which points up a little.
    let turn = Quat::from_rotation_x(PI / 2.0 - 0.14);
    let mut barrel = Shape::default();
    barrel.turned(&[(0.0, -0.40), (0.045, -0.385), (0.05, -0.345), (0.13, -0.31), (0.145, -0.27), (0.130, -0.10), (0.148, -0.09), (0.148, -0.04), (0.115, -0.02), (0.095, 0.36), (0.125, 0.40), (0.125, 0.46), (0.072, 0.465), (0.068, 0.30), (0.0, 0.30)], 18, |_, t, _, n| if t > 0.9 { (Paint::Hollow, 0.1) } else { (Paint::Iron, lit(0.05, 0.95, turn * n)) });
    s.add(&barrel, Transform::from_xyz(0.0, 0.40, -0.02).with_rotation(turn));
    s
}

/// A chest with gold in it.
pub fn chest() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1540));
    s.brick(v(0.0, 0.17, 0.02), v(0.36, 0.17, 0.25), 0.02, STILL, Paint::Timber, (0.2, 0.85));
    // Its lid stands open.
    let lid = Quat::from_rotation_x(-0.95);
    s.sheet(16, 6, |u, t| {
        let a = t * PI;
        v(0.0, 0.34, -0.23) + lid * v((u * 2.0 - 1.0) * 0.36, 0.20 * a.sin(), 0.25 + 0.25 * -a.cos())
    }, |_, _, _, n| (Paint::Timber, lit(0.2, 0.95, n)));
    s.sheet(16, 6, |u, t| {
        let a = t * PI;
        v(0.0, 0.34, -0.23) + lid * v((1.0 - u * 2.0) * 0.35, 0.18 * a.sin(), 0.25 + 0.24 * -a.cos())
    }, |_, _, _, n| (Paint::Tar, lit(0.1, 0.7, n)));
    for x in [-0.26, 0.26] {
        s.brick(v(x, 0.17, 0.02), v(0.035, 0.18, 0.262), 0.01, STILL, Paint::Brass, (0.15, 0.95));
    }
    s.brick(v(0.0, 0.27, 0.275), v(0.05, 0.06, 0.02), 0.01, STILL, Paint::Brass, (0.3, 1.0));
    gold(&mut s, &mut c, v(0.0, 0.33, 0.02), vec2(0.30, 0.19), 0.13, 46);
    s
}

/// A heap of coins with some stones and cups in it.
fn gold(s: &mut Shape, c: &mut Chance, at: Vec3, half: Vec2, high: f32, coins: usize) {
    s.sheet(18, 6, |u, t| at + v(half.x * (1.0 - t).powf(0.7) * round(u).cos() * -1.0, high * (t * PI / 2.0).sin() * (1.0 + 0.10 * (u * 40.0).sin()), half.y * (1.0 - t).powf(0.7) * round(u).sin()), |_, _, _, n| (Paint::Brass, lit(0.25, 0.85, n)));
    for k in 0..coins {
        let (a, r) = (c.range(0.0, TAU), c.unit().sqrt());
        let place = at + v(half.x * r * a.cos(), high * (1.0 - r.powf(1.6)) + 0.012, half.y * r * a.sin());
        let turn = Quat::from_rotation_y(c.range(0.0, 3.0)) * Quat::from_rotation_x(c.range(-0.7, 0.7));
        match k % 12 {
            5 => s.crystal(place, place + (c.direction() + Vec3::Y * 1.5).normalize() * 0.10, 0.04, [Paint::Garnet, Paint::Beryl, Paint::Amethyst][k % 3], (0.3, 1.0)),
            _ => s.rod(place - turn * Vec3::Y * 0.008, place + turn * Vec3::Y * 0.008, (0.045, 0.045), 9, Paint::Brass, (0.3, 1.0)),
        }
    }
}

/// A low rail around the decks, one tile long.
fn railing(look: usize) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.045, 0.0), v(0.50, 0.045, 0.06), 0.012, STILL, Paint::Tar, (0.2, 0.8));
    match look {
        0 | 1 => {
            for x in [-0.25, 0.25] {
                s.turned_post(v(x, 0.09, 0.0));
            }
            s.brick(v(0.0, 0.26, 0.0), v(0.50, 0.025, 0.055), 0.010, STILL, Paint::Timber, (0.3, 1.0));
        }
        _ => {
            // Ropes are coiled up here.
            for y in 0..3 {
                s.tube(&(0..=16).map(|k| (polar(k as f32 * TAU / 16.0, 0.15 - 0.012 * y as f32, 0.12 + 0.045 * y as f32), 0.028)).collect::<Vec<_>>(), 6, |_, _| 1.0, |_, _, _, n| (Paint::Straw, lit(0.1, 1.0, n)));
            }
        }
    }
    s
}
impl Shape {
    fn turned_post(&mut self, at: Vec3) {
        let mut post = Shape::default();
        post.turned(&[(0.030, 0.0), (0.045, 0.05), (0.022, 0.09), (0.035, 0.15)], 8, |_, _, _, n| (Paint::Timber, lit(0.2, 1.0, n)));
        self.add(&post, Transform::from_translation(at));
    }
}

/// Stones, shells and driftwood along the edge of the beach.
fn tideline(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1560 + look as u32));
    for k in 0..7 {
        let x = -0.45 + 0.15 * k as f32;
        let size = c.range(0.05, 0.11);
        boulder(&mut s, &mut c, v(x, size * 0.4, 0.0), v(size, size * 0.7, size), 8, 5, if k % 3 == look { Paint::Sandstone } else { Paint::Stone });
    }
    match look {
        0 => s.rod(v(-0.42, 0.10, 0.10), v(0.40, 0.13, 0.02), (0.05, 0.03), 8, Paint::Bone, (0.0, 0.6)),
        1 => {
            // A starfish.
            for k in 0..5 {
                let a = k as f32 * TAU / 5.0;
                s.crystal(v(0.12, 0.10, 0.10), v(0.12, 0.09, 0.10) + polar(a, 0.13, 0.0), 0.035, Paint::Carrot, (0.2, 1.0));
            }
        }
        _ => s.ball(v(-0.15, 0.11, 0.08), v(0.08, 0.05, 0.06), Quat::from_rotation_z(0.4), 7, Paint::Pink, (0.3, 1.0)),
    }
    s
}

/// A tile of a bridge: planks on two ropes, from left to right.
pub fn footbridge() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1570));
    for k in 0..6 {
        let x = -0.417 + 0.167 * k as f32;
        s.brick(v(x, -0.035 + c.range(-0.008, 0.008), c.range(-0.02, 0.02)), v(0.072, 0.030, 0.46), 0.010, Quat::from_rotation_y(c.range(-0.04, 0.04)), if k % 4 == 1 { Paint::Straw } else { Paint::Timber }, (0.25, 0.75 + c.range(0.0, 0.25)));
    }
    for z in [-0.36, 0.36] {
        s.rod(v(-0.51, -0.09, z), v(0.51, -0.09, z), (0.045, 0.045), 7, Paint::Tar, (0.1, 0.8));
    }
    s
}

/// The planks that lead aboard, `long` tiles away from the viewer and `wide`.
fn gangplank(long: f32, wide: f32) -> Shape {
    let mut s = Shape::default();
    let count = (wide * 3.0) as i32;
    for k in 0..count {
        let x = (k as f32 + 0.5) / count as f32 * wide - wide / 2.0;
        s.brick(v(x, 0.0, -long / 2.0), v(wide / count as f32 / 2.0 - 0.012, 0.035, long / 2.0 + 0.12 + 0.05 * (k % 2) as f32), 0.012, STILL, Paint::Timber, (0.25, if k % 2 == 0 { 0.95 } else { 0.78 }));
    }
    for k in 0..(long * 2.0) as i32 + 1 {
        s.brick(v(0.0, 0.045, -0.15 - k as f32 * 0.5), v(wide / 2.0 - 0.05, 0.018, 0.035), 0.008, STILL, Paint::Straw, (0.3, 1.0));
    }
    s
}

// --- Large things on the beach -------------------------------------------------------------------

/// What is left of a ship, four tiles wide and three high: ribs, planks, and sand where its cargo was.
fn wreck() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1580));
    let half = |x: f32| 1.32 * (1.0 - ((x + 0.25) / 2.3).powi(2)).max(0.0).powf(0.6);
    // Its keel, a little askew.
    s.rod(v(-1.85, 0.10, 0.0), v(1.75, 0.10, 0.0), (0.13, 0.13), 8, Paint::Tar, (0.1, 0.8));
    for k in 0..8 {
        let x = -1.62 + 0.45 * k as f32;
        for side in [-1.0, 1.0] {
            let high = c.range(0.55, 1.05) * if side > 0.0 { 0.62 } else { 1.0 };
            let path: Vec<(Vec3, f32)> = (0..=8).map(|j| j as f32 / 8.0).map(|t| (v(x + 0.05 * t, 0.10 + high * t * t, side * half(x) * (t * 1.7).sin().min(1.0)), 0.085 - 0.03 * t)).collect();
            s.tube(&path, 7, |_, _| 1.0, |_, t, _, n| (if t > 0.86 { Paint::Straw } else { Paint::Tar }, lit(0.15, 0.95, n)));
        }
    }
    // Planks that are still there, more of them at the back.
    for (side, rows) in [(-1.0, 4), (1.0, 2)] {
        for row in 0..rows {
            let t = 0.42 + 0.17 * row as f32;
            let (from, to) = (c.range(-1.75, -1.2), c.range(0.3, 1.55));
            let steps = 8;
            for k in 0..steps {
                let at = |i: i32| {
                    let x = from.lerp(to, i as f32 / steps as f32);
                    v(x, 0.12 + 0.85 * t * t * if side > 0.0 { 0.6 } else { 1.0 }, side * (half(x) * (t * 1.7).sin().min(1.0) + 0.06))
                };
                let (a, b) = (at(k), at(k + 1));
                let turn = Quat::from_rotation_arc(Vec3::X, (b - a).normalize_or(Vec3::X));
                s.brick((a + b) / 2.0, v((b - a).length() / 2.0 + 0.01, 0.085, 0.03), 0.01, turn * Quat::from_rotation_x(side * 0.5), if (row + k) % 5 == 2 { Paint::Straw } else { Paint::Timber }, (0.15, 0.80));
            }
        }
    }
    // The mast has come down across it.
    s.rod(v(-1.3, 0.62, -1.05), v(1.70, 0.30, 0.95), (0.13, 0.09), 9, Paint::Timber, (0.1, 0.95));
    s.sheet(9, 5, |u, t| v(0.10 + 1.25 * u, 0.42 - 0.12 * u + 0.10 * (u * 9.0).sin() * t - 0.36 * t, 0.10 + 0.55 * u + 0.62 * t), |u, _, _, n| (Paint::Canvas, lit(0.2, 0.95, n) - 0.1 * ((u * 9.0) as i32 % 2) as f32));
    // Sand has blown into it, and there are things in the sand.
    s.sheet(24, 5, |u, t| v(-0.15 - 1.70 * (1.0 - t) * round(u).cos(), 0.20 * (t * PI / 2.0).sin(), 1.10 * (1.0 - t) * round(u).sin()), |_, _, _, n| (Paint::Sandstone, lit(0.55, 0.95, n)));
    s.add(&barrel(), Transform::from_xyz(-0.95, 0.20, 0.35).with_rotation(Quat::from_rotation_z(1.35) * Quat::from_rotation_y(0.5)));
    gold(&mut s, &mut c, v(0.0, 0.17, -0.25), vec2(0.36, 0.24), 0.12, 34);
    s
}

/// A rock three tiles wide that looks like a skull. The sea has made it, or somebody else.
fn skull_rock() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1590));
    let dent = |d: Vec3, to: Vec3, wide: f32| (1.0 - (d - to.normalize()).length() / wide).max(0.0);
    s.sheet(56, 34, |u, t| {
        let d = super::shape::on_ball(u, t);
        let mut r = 1.0 + 0.035 * (d.x * 9.0 + 1.0).sin() * (d.y * 8.0).sin() + 0.02 * (d.z * 21.0 + d.x * 13.0).sin();
        // Eyes, nose, and the hollows of its cheeks.
        for side in [-1.0, 1.0] {
            r -= 0.62 * dent(d, v(side * 0.42, 0.34, 0.80), 0.44).powf(0.6);
            r -= 0.20 * dent(d, v(side * 0.95, -0.35, 0.35), 0.55);
        }
        r -= 0.40 * dent(d, v(0.0, 0.02, 1.0), 0.24).powf(0.7);
        v(0.0, 0.70, -0.12) + d * v(1.30, 1.12, 1.20) * r
    }, |_, _, p, n| {
        let is_hole = p.z < 0.62 && p.z > 0.1 && p.y > 0.55 && p.y < 1.55 && p.x.abs() < 0.95 && n.z.abs() > 0.05 && p.length() < 1.22;
        if is_hole { (Paint::Hollow, 0.7) } else { (Paint::Bone, lit(-0.05, 0.92, n)) }
    });
    // Teeth, some of which are missing.
    for k in 0..7 {
        if k == 2 {
            continue;
        }
        let a = (k as f32 - 3.0) * 0.235;
        s.brick(v(1.02 * a.sin(), 0.16, 0.05 + 1.12 * a.cos()), v(0.115, 0.18, 0.08), 0.035, Quat::from_rotation_y(a), Paint::Bone, (0.15, 0.95));
    }
    for k in 0..9 {
        let a = c.range(0.0, TAU);
        let size = c.range(0.16, 0.28);
        if a.sin() > 0.35 && k % 2 == 0 {
            continue;
        }
        boulder(&mut s, &mut c, v(1.25 * a.cos(), size * 0.4, 1.22 * a.sin()), v(size, size * 0.8, size), 10, 6, Paint::Tomb);
    }
    // Moss on top.
    for _ in 0..80 {
        let d = polar(c.range(0.0, TAU), c.unit().sqrt() * 0.62, 0.0);
        s.leaf(d + v(0.0, 1.78 - 0.55 * d.length_squared(), -0.12), (d * 0.6 + c.direction() * 0.15 + Vec3::Y * 0.10) * 0.8, 0.10, Vec3::Y, Paint::LeafDeep, (0.15, 0.9));
    }
    s
}
/// Somebody has put a light into it.
fn skull_light() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.42, 1.02, 0.60), v(0.13, 0.13, 0.06), STILL, 7, Paint::Mould, (0.8, 1.0));
    }
    s
}

/// Two tiles wide: a large rock and the palms that grow on it.
fn palm_rock(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1600 + look as u32));
    for (x, y, z, wide, high) in [(-0.38, 0.22, 0.10, 0.62, 0.55), (0.42, 0.18, -0.16, 0.56, 0.46), (0.22, 0.12, 0.52, 0.42, 0.34), (-0.30, 0.10, -0.52, 0.44, 0.36)] {
        boulder(&mut s, &mut c, v(x, y, z), v(wide, high, wide * 0.92), 16, 9, if look == 0 { Paint::Stone } else { Paint::Tomb });
    }
    for (k, (x, z, turn)) in [(-0.25, -0.05, 0.3), (0.35, -0.25, 2.6)].into_iter().enumerate() {
        s.add(&palm((look + k) % 2), Transform::from_xyz(x, 0.45, z).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(0.80)));
    }
    s
}

/// A wall of rock with a waterfall in the middle, at the origin, where the river comes from.
pub fn cliff() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1610));
    for k in 0..22 {
        let x = -13.0 + 1.24 * k as f32;
        if x.abs() < 1.5 {
            continue;
        }
        let far = (x.abs() / 13.0).min(1.0);
        let high = 2.3 - 1.1 * far + c.range(-0.2, 0.4);
        let at = v(x, high * 0.38, -0.6 - 0.8 * (1.0 - far) + c.range(-0.3, 0.3));
        boulder(&mut s, &mut c, at, v(1.0, high * 0.72, 1.1), 16, 10, if k % 3 == 0 { Paint::Tomb } else { Paint::Stone });
    }
    for side in [-1.0, 1.0] {
        boulder(&mut s, &mut c, v(side * 1.75, 1.15, -0.9), v(0.95, 1.75, 1.0), 20, 12, Paint::Stone);
        boulder(&mut s, &mut c, v(side * 1.25, 0.18, 0.55), v(0.42, 0.40, 0.42), 12, 7, Paint::Tomb);
    }
    boulder(&mut s, &mut c, v(0.0, 2.0, -2.4), v(1.8, 0.75, 1.0), 16, 9, Paint::Tomb);
    s
}
pub fn waterfall() -> Shape {
    let mut s = Shape::default();
    s.sheet(16, 12, |u, t| {
        let x = (u * 2.0 - 1.0) * (0.86 + 0.18 * (1.0 - t));
        v(x, 2.5 * t - 0.35, -0.95 + 1.15 * (1.0 - t * t).max(0.0).sqrt() + 0.05 * (u * 31.0).sin())
    }, |u, t, _, _| (Paint::Facet, 0.45 + 0.35 * (u * 47.0 + (t * 3.0).sin()).sin().abs() + 0.25 * (1.0 - t)));
    s
}

// --- The ships -----------------------------------------------------------------------------------

/// The one that lies off the beach, from its stern at the viewer's side to its bow. The way aboard is on its left.
const ABOARD: [f32; 3] = [25.0, 30.2, 27.6];
fn galleon_band() -> Vec<[Vec2; 2]> {
    // From left to right, so its sides are the ends of the bands.
    let wide = |x: f32| ((x - ABOARD[2]) / (ABOARD[1] - ABOARD[2])).abs().min(1.0);
    (0..=12).map(|k| ABOARD[0] + (ABOARD[1] - ABOARD[0]) * k as f32 / 12.0).map(|x| [vec2(x, -2.4 + 1.1 * wide(x).powi(4)), vec2(x, 9.5 + 8.2 * (1.0 - wide(x).powi(2)).max(0.0).powf(0.62))]).collect()
}
/// More corners along both of its long sides, which the bands do not have.
fn galleon_outline() -> Vec<Vec2> {
    let (low, high) = (galleon_band().iter().map(|b| b[0]).collect::<Vec<_>>(), galleon_band().iter().rev().map(|b| b[1]).collect::<Vec<_>>());
    let side = |from: Vec2, to: Vec2| (1..14).map(move |k| from.lerp(to, k as f32 / 14.0)).collect::<Vec<_>>();
    let mut all = low.clone();
    all.extend(side(low[12], high[0]));
    all.extend(&high);
    all.extend(side(high[12], low[0]));
    all
}
fn galleon() -> Shape {
    let livery = Livery { hull: Paint::Timber, band: Paint::Navy, rail: Paint::Brass };
    let mut s = sides(&galleon_outline(), livery, |p| if p.x < 25.4 && (5.6..9.4).contains(&p.y) { 0.0 } else { 0.42 + 0.55 * smooth(3.0, -1.0, p.y) + 0.35 * smooth(12.0, 17.0, p.y) });
    // Its planks, over the sand that the rest of the ground here is made of.
    let band = galleon_band();
    let ends = |x: f32| {
        let share = ((x - ABOARD[0]) / (ABOARD[1] - ABOARD[0]) * 12.0).clamp(0.0, 11.999);
        let (a, b) = (band[share as usize], band[share as usize + 1]);
        [0, 1].map(|k| a[k].y.lerp(b[k].y, share.fract()))
    };
    let mut c = Chance::new(1490);
    for k in 0..20 {
        let (left, right) = (ABOARD[0] + 0.26 * k as f32 + 0.012, ABOARD[0] + 0.26 * (k + 1) as f32 - 0.012);
        let ([l0, l1], [r0, r1]) = (ends(left), ends(right));
        // Dark, for the gaps.
        s.flat(&[on(vec2(left - 0.013, l0), 0.008), on(vec2(right + 0.013, r0), 0.008), on(vec2(right + 0.013, r1), 0.008), on(vec2(left - 0.013, l1), 0.008)], Paint::Tar, 0.1);
        let mut from = l0.min(r0) - 0.5 - c.range(0.0, 2.0);
        while from < l1.max(r1) {
            let to = from + 2.6;
            if to <= l0.max(r0) || from + 0.02 >= l1.min(r1) {
                from = to;
                continue;
            }
            let clip = |x: f32, y: f32, low: f32, high: f32| on(vec2(x, y.clamp(low, high)), 0.014);
            s.flat(&[clip(left, from + 0.02, l0, l1), clip(right, from + 0.02, r0, r1), clip(right, to, r0, r1), clip(left, to, l0, l1)], Paint::Timber, c.range(0.45, 0.80));
            from = to;
        }
    }
    // The cabin at the stern, with its windows and lanterns.
    s.brick(on(vec2(27.6, 0.2), 0.62), v(2.25, 0.62, 1.7), 0.05, STILL, Paint::Timber, (0.15, 0.85));
    s.brick(on(vec2(27.6, 0.2), 1.27), v(2.38, 0.05, 1.82), 0.02, STILL, Paint::Timber, (0.1, 0.6));
    for k in 0..16 {
        let y = -1.45 + 0.22 * k as f32;
        s.brick(on(vec2(27.6, y), 1.325), v(2.30, 0.012, 0.100), 0.004, STILL, Paint::Timber, (0.3, c.range(0.62, 0.95)));
    }
    for k in 0..9 {
        s.brick(on(vec2(25.5 + 0.525 * k as f32, -1.52), 1.42), v(0.035, 0.15, 0.035), 0.01, STILL, Paint::Brass, (0.2, 1.0));
    }
    s.brick(on(vec2(27.6, -1.52), 1.58), v(2.38, 0.03, 0.05), 0.01, STILL, Paint::Brass, (0.3, 1.0));
    for x in [25.5, 29.7] {
        s.rod(on(vec2(x, -1.5), 1.3), on(vec2(x, -1.62), 1.95), (0.04, 0.03), 6, Paint::Iron, (0.1, 0.9));
        s.ball(on(vec2(x, -1.62), 2.05), v(0.13, 0.16, 0.13), STILL, 7, Paint::Brass, (0.1, 0.9));
    }
    // Steps up to its roof, a hatch, and crates.
    for k in 0..5 {
        s.brick(on(vec2(26.1, 2.95 - 0.20 * k as f32), 0.12 + 0.22 * k as f32), v(0.42, 0.05, 0.13), 0.012, STILL, Paint::Straw, (0.2, 0.95));
    }
    s.brick(on(vec2(28.3, 7.6), 0.10), v(0.75, 0.10, 0.85), 0.03, STILL, Paint::Tar, (0.2, 0.9));
    for k in 0..5 {
        s.brick(on(vec2(27.72 + 0.29 * k as f32, 7.6), 0.215), v(0.04, 0.02, 0.72), 0.008, STILL, Paint::Straw, (0.3, 1.0));
    }
    for (look, x, y) in [(0, 29.1, 10.2), (1, 29.0, 4.4), (2, 28.9, 11.4), (1, 26.0, 11.6)] {
        s.add(&cargo(look), Transform::from_translation(on(vec2(x, y), 0.0)));
    }
    // The bowsprit.
    s.rod(on(vec2(27.6, 16.4), 0.55), on(vec2(27.6, 20.4), 1.7), (0.13, 0.06), 9, Paint::Timber, (0.1, 0.9));
    for (y, high, wide) in [(4.2, 7.2, 4.6), (12.6, 6.4, 4.2)] {
        s.add(&mast(high, wide, false, Paint::Canvas), Transform::from_translation(on(vec2(27.6, y), 0.0)));
    }
    s
}
fn galleon_light() -> Shape {
    let mut s = Shape::default();
    for k in 0..5 {
        s.brick(on(vec2(26.0 + 0.8 * k as f32, -1.51), 0.72), v(0.26, 0.22, 0.02), 0.01, STILL, Paint::Mould, (0.6, 1.0));
    }
    for x in [25.5, 29.7] {
        s.ball(on(vec2(x, -1.70), 2.05), v(0.10, 0.12, 0.08), STILL, 6, Paint::Mould, (1.0, 1.0));
    }
    s
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The decks of two ships side by side, with their bows to the right. The lower one is that of the players.
fn deck_band(is_foe: bool) -> Vec<[Vec2; 2]> {
    (0..=30).map(|k| k as f32 / 30.0).map(|t| {
        if is_foe {
            // It goes the other way, so that the boat lies at its stern. Towards the players it is straight, as that is
            // where its guns are.
            let x = -2.0 + 26.15 * t;
            let bow = smooth(0.12, 0.0, t);
            let stern = smooth(0.90, 1.0, t);
            [vec2(x, 9.0 + 2.6 * bow * bow + 0.1 * stern), vec2(x, 15.3 - 3.4 * bow - 1.1 * stern)]
        } else {
            let x = -0.9 + 28.6 * t;
            let bow = smooth(0.84, 1.0, t).powi(2);
            let stern = smooth(0.10, 0.0, t);
            [vec2(x, -0.35 + 2.0 * bow + 1.1 * stern), vec2(x, 6.0 - 1.9 * bow - 0.2 * stern)]
        }
    }).collect()
}
/// Where the planks between them are.
const PLANKS: [f32; 3] = [3.5, 13.5, 22.5];

/// At its stern, where nobody walks.
const FLAGSTAFF: Vec2 = Vec2::new(23.0, 14.05);

fn warship(is_foe: bool) -> Shape {
    let livery = if is_foe { Livery { hull: Paint::Tar, band: Paint::Crimson, rail: Paint::Crimson } } else { Livery { hull: Paint::Timber, band: Paint::Navy, rail: Paint::Brass } };
    let outline = rim(&deck_band(is_foe));
    let mut s = sides(&outline, livery, |p| {
        let inner = if is_foe { p.y < 9.7 } else { p.y > 5.5 };
        let has_way = PLANKS.iter().any(|x| (p.x - x).abs() < 0.8) || is_foe && p.x > 23.9 && (9.8..12.4).contains(&p.y);
        // Nobody could look over a high rail in front.
        if inner && has_way { 0.0 } else if inner || p.y < 3.0 { 0.30 } else if is_foe { 0.50 + 0.4 * smooth(4.0, 0.0, p.x) } else { 0.50 + 0.5 * smooth(4.0, 0.0, p.x) }
    });
    // Its bowsprit, and what is on its stern.
    let (y, bow, ahead) = if is_foe { (11.75, -0.6, -1.0) } else { (2.8, 26.4, 1.0) };
    s.rod(on(vec2(bow, y), 0.45), on(vec2(bow + 4.4 * ahead, y), 1.55), (0.15, 0.06), 9, livery.hull, (0.2, 1.0));
    for k in 0..3 {
        s.rod(on(vec2(bow + (1.0 + 1.1 * k as f32) * ahead, y), 0.75 + 0.27 * k as f32), on(vec2(bow - 1.2 * ahead, y + 1.6), 0.5), (0.02, 0.02), 4, Paint::Tar, (0.1, 0.8));
    }
    if is_foe {
        // For its flag.
        s.rod(on(FLAGSTAFF + 0.5, 0.2), on(FLAGSTAFF + 0.5, 3.9), (0.09, 0.06), 9, Paint::Timber, (0.2, 1.0));
        s.ball(on(FLAGSTAFF + 0.5, 3.95), Vec3::splat(0.11), STILL, 8, Paint::Brass, (0.3, 1.0));
    }
    s
}

/// The mast of a ship that has seen better days, two tiles wide, with what lies around it.
fn mast_foot(look: usize) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.06, 0.0), v(0.94, 0.06, 0.94), 0.03, STILL, Paint::Tar, (0.25, 0.85));
    s.add(&broken_mast(1.25 + 0.25 * look as f32, 1620 + look as u32), Transform::from_xyz(0.0, 0.10, 0.0));
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        s.brick(v(x * 0.78, 0.30, z * 0.78), v(0.07, 0.24, 0.07), 0.02, STILL, Paint::Timber, (0.2, 0.95));
    }
    for (at, half) in [(v(0.0, 0.46, 0.78), v(0.80, 0.04, 0.055)), (v(0.0, 0.46, -0.78), v(0.80, 0.04, 0.055)), (v(0.78, 0.46, 0.0), v(0.055, 0.04, 0.80)), (v(-0.78, 0.46, 0.0), v(0.055, 0.04, 0.80))] {
        s.brick(at, half, 0.012, STILL, Paint::Timber, (0.3, 1.0));
    }
    for k in 0..6 {
        let x = -0.6 + 0.24 * k as f32;
        s.rod(v(x, 0.62, 0.78), v(x, 0.28, 0.78), (0.024, 0.020), 5, Paint::Brass, (0.2, 1.0));
    }
    s.add(&if look == 0 { barrel() } else { Shape::default() }, Transform::from_xyz(-0.48, 0.12, 0.42));
    s.brick(v(0.50, 0.24, -0.42), v(0.20, 0.13, 0.17), 0.02, Quat::from_rotation_y(0.3), Paint::Straw, (0.2, 0.9));
    s
}

/// What the captain sits on: the foot of the main mast, in the middle of all that has been taken from others.
fn hoard() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1630));
    s.add(&broken_mast(2.3, 1631), Transform::from_scale(vec3(1.45, 1.0, 1.45)));
    gold(&mut s, &mut c, Vec3::ZERO, vec2(1.40, 1.36), 0.62, 330);
    for (x, z, turn) in [(-0.85, 0.72, 0.4), (0.90, 0.62, -0.5), (0.72, -0.80, 2.8)] {
        s.add(&chest(), Transform::from_xyz(x, 0.16, z).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(0.92)));
    }
    s.add(&barrel(), Transform::from_xyz(-0.95, 0.12, -0.70).with_rotation(Quat::from_rotation_z(0.25)));
    // A crown on top of it all.
    let crown = v(0.05, 0.60, 0.62);
    s.sheet(20, 1, |u, t| crown + polar(round(u), 0.16 + 0.02 * t, 0.12 * t), |_, _, _, n| (Paint::Brass, lit(0.4, 1.0, n)));
    for k in 0..6 {
        let a = k as f32 * TAU / 6.0;
        s.crystal(crown + polar(a, 0.17, 0.10), crown + polar(a, 0.20, 0.25), 0.04, Paint::Brass, (0.4, 1.0));
        s.ball(crown + polar(a, 0.20, 0.26), Vec3::splat(0.025), STILL, 5, Paint::Garnet, (0.4, 1.0));
    }
    s
}

/// The deck of the captain's ship. Its bow points at the viewer.
fn flagship_band() -> Vec<[Vec2; 2]> {
    (0..=32).map(|k| k as f32 / 32.0 * 2.0 - 1.0).map(|t| {
        let a = (1.0 - t.abs().powf(2.6)).max(0.0);
        [vec2(10.5 + 11.4 * t, 7.6 - 8.6 * a.powf(0.62)), vec2(10.5 + 11.4 * t, 7.6 + 9.7 * a.powf(0.46))]
    }).collect()
}
fn flagship() -> Shape {
    let livery = Livery { hull: Paint::Tar, band: Paint::Brass, rail: Paint::Crimson };
    let mut s = sides(&rim(&flagship_band()), livery, |p| if p.y < 6.0 { 0.30 } else { 0.40 + 0.75 * smooth(9.0, 17.0, p.y) });
    // Its stern rises behind the captain, with a wheel on it.
    for (k, (y, high)) in [(17.7, 0.75), (18.7, 1.45)].into_iter().enumerate() {
        let half = 6.6 - 1.3 * k as f32;
        s.brick(on(vec2(10.5, y), high / 2.0 - 0.3), v(half, high / 2.0 + 0.3, 0.62), 0.05, STILL, Paint::Tar, (0.2, 0.9));
        s.brick(on(vec2(10.5, y - 0.60), high - 0.10), v(half + 0.06, 0.07, 0.06), 0.02, STILL, Paint::Brass, (0.2, 1.0));
        for i in 0..(half * 2.6) as i32 {
            let x = 10.5 - half + 0.4 + i as f32 * (2.0 * half - 0.8) / ((half * 2.6) as i32 - 1) as f32;
            s.turned_post(on(vec2(x, y - 0.55), high));
        }
        s.brick(on(vec2(10.5, y - 0.55), high + 0.17), v(half, 0.03, 0.05), 0.01, STILL, Paint::Crimson, (0.3, 1.0));
    }
    let wheel = on(vec2(10.5, 18.0), 1.35);
    s.rod(wheel - Vec3::Y * 0.6, wheel, (0.12, 0.08), 8, Paint::Timber, (0.1, 0.9));
    s.tube(&(0..=20).map(|k| k as f32 * TAU / 20.0).map(|a| (wheel + v(0.46 * a.cos(), 0.46 * a.sin(), 0.12), 0.045)).collect::<Vec<_>>(), 7, |_, _| 1.0, |_, _, _, n| (Paint::Brass, lit(0.2, 1.0, n)));
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0;
        s.rod(wheel + Vec3::Z * 0.12, wheel + v(0.64 * a.cos(), 0.64 * a.sin(), 0.12), (0.028, 0.036), 6, Paint::Timber, (0.2, 1.0));
    }
    // A figurehead below its bow, which is a skull with horns.
    let nose = on(vec2(10.5, -1.5), 0.10);
    s.ball(nose, v(0.50, 0.46, 0.50), STILL, 11, Paint::Bone, (0.1, 1.0));
    s.brick(nose + v(0.0, -0.34, 0.22), v(0.27, 0.15, 0.24), 0.05, STILL, Paint::Bone, (0.1, 0.9));
    for side in [-1.0, 1.0] {
        s.ball(nose + v(side * 0.19, 0.06, 0.43), v(0.13, 0.13, 0.08), STILL, 7, Paint::Hollow, (0.0, 0.5));
        s.tube(&[(nose + v(side * 0.36, 0.28, 0.0), 0.12), (nose + v(side * 0.85, 0.45, 0.05), 0.10), (nose + v(side * 1.15, 0.85, 0.25), 0.06), (nose + v(side * 1.05, 1.10, 0.45), 0.0)], 9, |_, _| 1.0, |_, _, _, n| (Paint::Horn, lit(0.1, 1.0, n)));
    }
    s
}
fn lanterns() -> Shape {
    let mut s = Shape::default();
    for x in [4.4, 16.6] {
        s.rod(on(vec2(x, 17.6), 0.6), on(vec2(x, 17.6), 2.0), (0.05, 0.04), 7, Paint::Iron, (0.1, 0.9));
        s.turned_at(on(vec2(x, 17.6), 2.0), &[(0.0, 0.0), (0.16, 0.02), (0.20, 0.10)]);
        s.crystal(on(vec2(x, 17.6), 2.42), on(vec2(x, 17.6), 2.70), 0.19, Paint::Brass, (0.2, 1.0));
    }
    s
}
fn lantern_light() -> Shape {
    let mut s = Shape::default();
    for x in [4.4, 16.6] {
        s.ball(on(vec2(x, 17.6), 2.24), v(0.17, 0.19, 0.17), STILL, 8, Paint::Mould, (1.0, 1.0));
    }
    s
}

// --- What lives in the sea -----------------------------------------------------------------------

/// An arm of the kraken that comes out of the water at the origin and bends to the right. `curl` says how much.
pub fn tentacle(high: f32, curl: f32, thick: f32) -> Shape {
    let mut s = Shape::default();
    let place = |t: f32| {
        // Turns more and more towards its end.
        let steps = 24;
        let mut p = Vec3::ZERO;
        for k in 0..(t * steps as f32) as i32 {
            let a = curl * (k as f32 / steps as f32).powf(1.6);
            p += v(a.sin(), a.cos(), 0.0) * high / steps as f32;
        }
        p
    };
    let radius = |t: f32| thick * (1.0 - t).powf(0.75) + 0.02;
    let path: Vec<(Vec3, f32)> = (0..=26).map(|k| k as f32 / 26.0).map(|t| (place(t), if t >= 1.0 { 0.0 } else { radius(t) })).collect();
    s.tube(&path, 14, |_, t| 1.0 + 0.05 * (t * 90.0).sin(), |u, t, _, n| (Paint::Kraken, lit(0.05, 0.95, n) - if (u * 23.0).sin() * (t * 41.0).sin() > 0.6 { 0.3 } else { 0.0 }));
    // Suckers along the inside of the bend.
    for k in 2..21 {
        let t = k as f32 / 24.0;
        let a = curl * t.powf(1.6);
        let inward = v(a.cos(), -a.sin(), 0.0);
        let r = radius(t);
        for side in [-1.0, 1.0] {
            let at = place(t) + (inward * 0.88 + Vec3::Z * side * 0.42).normalize() * r * 0.97;
            let turn = Quat::from_rotation_arc(Vec3::Y, (inward + Vec3::Z * side * 0.4).normalize());
            let size = 0.36 * r;
            s.ball(at, v(size, size * 0.45, size), turn, 6, Paint::Sucker, (0.3, 1.0));
        }
    }
    s
}

/// Its head, which is out of the water as far as its eyes.
fn kraken() -> Shape {
    let mut s = Shape::default();
    s.sheet(44, 24, |u, t| {
        let d = super::shape::on_ball(u, t);
        // Longer at the back, with bumps all over.
        let r = 1.0 + 0.04 * (d.x * 13.0).sin() * (d.y * 11.0).cos() + 0.05 * (d.z * 9.0).sin();
        v(0.0, 0.5, 0.0) + d * v(2.5, 2.1, if d.z < 0.0 { 3.4 } else { 2.0 }) * r
    }, |u, t, _, n| (Paint::Kraken, lit(0.0, 0.95, n) - if (u * 61.0).sin() * (t * 37.0).sin() > 0.55 { 0.28 } else { 0.0 }));
    for side in [-1.0, 1.0] {
        // Lids that make it look angry.
        s.ball(v(side * 1.45, 1.10, 1.30), v(0.72, 0.62, 0.62), Quat::from_rotation_z(side * 0.5), 11, Paint::Kraken, (0.1, 1.0));
        s.ball(v(side * 1.50, 1.03, 1.66), v(0.48, 0.44, 0.40), STILL, 11, Paint::Hollow, (0.3, 0.9));
        s.ball(v(side * 1.52, 1.05, 2.05), v(0.09, 0.32, 0.06), Quat::from_rotation_z(side * -0.12), 7, Paint::Hollow, (0.0, 0.1));
        s.spike(v(side * 1.9, 1.7, 0.6), v(side * 2.7, 2.7, 0.3), 0.26, Paint::Kraken, (0.1, 1.0));
    }
    s
}
fn kraken_eyes() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.ball(v(side * 1.51, 1.04, 1.78), v(0.36, 0.34, 0.30), STILL, 10, Paint::Mould, (0.9, 1.0));
    }
    s
}

/// A rock in the sea.
fn reef(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1640 + look as u32));
    for k in 0..6 {
        let at = polar(k as f32 * 1.13 + look as f32, c.range(0.1, 1.2), c.range(-0.2, 0.3));
        let size = c.range(0.5, 1.0);
        let high = size * c.range(0.8, 1.7);
        boulder(&mut s, &mut c, at, v(size, high, size), 14, 9, if k % 2 == 0 { Paint::Tomb } else { Paint::Coal });
    }
    s
}

// --- The stages ----------------------------------------------------------------------------------

/// The river, from the cliff behind the beach to the sea in front of it: where its middle is at this height.
fn river(y: f32) -> f32 {
    const MIDDLE: [f32; 15] = [11.5, 12.0, 11.8, 11.5, 11.4, 11.0, 11.0, 11.0, 12.0, 11.7, 12.4, 13.0, 13.0, 13.0, 13.0];
    let at = (y - 0.5).clamp(0.0, 14.0);
    let k = (at as usize).min(13);
    // Those are counted from the top on the drawing.
    let inside = MIDDLE[k].lerp(MIDDLE[k + 1], at - k as f32);
    inside + if y > 15.0 { (y - 15.0) * 0.12 } else { 0.0 } + if y < 0.0 { y * 0.45 } else { 0.0 } - if y < 7.0 { (1.0 - y / 7.0).clamp(0.0, 1.0) * 1.0 } else { 0.0 }
}
fn beach_height(p: Vec2) -> f32 {
    let bump = super::land::bumps(p * 0.6);
    let shore = 24.0 - ((p.y - 7.0) / 7.5).powi(2) * 2.4 + 0.5 * bump;
    let side = (shore - p.x) * if p.x > shore { 0.55 } else { 0.16 };
    let front = (p.y + 1.35 + 0.5 * bump) * if p.y < -1.35 { 0.55 } else { 0.25 };
    // Dunes to the left and behind.
    let dune = 0.22 * (-p.x - 0.5).max(0.0).min(6.0) * 0.55 + 0.20 * (p.y - 15.4).clamp(0.0, 4.0) + 0.10 * bump;
    let land = side.min(front).min(0.02 + dune).max(-1.4);
    if !(0.0..15.0).contains(&p.y) && (p.x - river(p.y)).abs() < 1.15 { land.min(-0.95) } else { land }
}
fn in_river(p: Vec2) -> bool {
    (p.x - river(p.y)).abs() < 1.6 && p.y > -1.5
}

fn sea(deep: Vec3, shallow: Vec3, wild: f32) -> Ground<usize> {
    Ground { texture: None, tint: deep, shine: 0.5, params: Vec4::new(0.0, shallow.x, shallow.y, shallow.z), look: Vec4::new(4.0, wild, 0.0, 0.0) }
}

/// A beach in the sun, with a ship that waits for whoever lights its beacons.
pub fn beach() -> Draft {
    let air = Air {
        sun: Vec3::new(-5.0, 10.0, 4.5),
        sunlight: rgb(1.0, 0.94, 0.80),
        lux: 900.0,
        above: rgb(0.32, 0.62, 1.0),
        around: rgb(0.62, 0.78, 0.86),
        below: rgb(0.34, 0.28, 0.18),
        strength: 108.0,
        smoke: rgb(0.46, 0.46, 0.44),
        exposure: 0.94,
        saturation: 1.10,
        vignette: 0.32,
    };
    let mut around = scenery((0..3).map(tideline).collect());
    around.gap = 0.16;
    around.fullness = 0.62;
    around.props = vec![
        Prop { model: painted(palm(0)).moving(Motion::Sway(0.030)), high: 1.8, wide: 0.8, share: 2.0 },
        Prop { model: painted(palm(1)).moving(Motion::Sway(0.030)), high: 2.2, wide: 0.8, share: 2.0 },
        prop(crag(0), 0.8, 0.5, 0.7),
        prop(undergrowth(0), 0.3, 0.35, 2.6),
        prop(pebbles(Paint::Sandstone, 0), 0.12, 0.35, 1.0),
    ];
    around.pieces = vec![
        placed(painted(galleon()).and(galleon_light().finish(), Skin::Lamp, HERE, None).shining(on(vec2(27.6, -2.4), 1.2), rgb(1.0, 0.66, 0.30), 9_000.0, 5.0), CORNER, 0.0),
        placed(painted(flag(1.0)).moving(Motion::Sway(0.05)).raised(7.2), vec2(27.1, 3.7), 0.0),
        placed(painted(cliff()), vec2(13.6, 19.6), 3.0),
        placed(solo(waterfall().finish(), Skin::Ice), vec2(13.6, 19.6), 0.0),
        placed(painted(reef(0)), vec2(-4.5, -3.4), 1.2),
        Placed { size: 0.8, turn: 1.0, ..placed(painted(reef(1)), vec2(20.6, -3.3), 1.2) },
        Placed { size: 0.7, turn: 2.0, ..placed(painted(reef(2)), vec2(22.8, 17.8), 1.2) },
    ];
    around.land = Some(Land {
        beyond: Some(beach_height),
        level: -0.36,
        depth: 0.95,
        bank: 0.42,
        flows: Some(in_river),
        decks: vec![galleon_band()],
        rocks: vec![
            ((2, 2), painted(palm_rock(0))),
            ((2, 2), painted(palm_rock(1))),
            ((4, 3), painted(wreck())),
            ((3, 3), painted(skull_rock()).and(skull_light().finish(), Skin::Lamp, HERE, None).shining(v(0.0, 1.0, 1.3), rgb(1.0, 0.62, 0.25), 2_500.0, 3.0)),
        ],
        bridge: Some(painted(footbridge())),
        gate: Some(Gate { model: painted(gangplank(2.0, 2.8)).raised(0.06), at: vec2(24.62, 7.0), turn: PI / 2.0, lifted: 1.25, covers: Rect::new(23.0, 6.0, 25.0, 9.0) }),
        speed: 0.0,
    });
    around.drop = 0.36;
    Theme {
        blocks: [painted(cargo(0)), painted(thicket(0)).moving(Motion::Sway(0.014)), painted(thicket(1)).moving(Motion::Sway(0.014))],
        barriers: bulwarks::skull_stone(),
        hammered: painted(chest()),
        facing: Facing::Viewer,
        rubble: [rubble(&[3], 0.35), rubble(&[1, 2], 0.2), rubble(&[1, 2], 0.2), rubble(&[3, 4], 0.3), rubble(&[8], 0.9)],
        floor: dry(2, rgb(1.12, 1.06, 0.98)),
        ground: sea(rgb(0.004, 0.090, 0.150), rgb(0.050, 0.420, 0.400), 1.0),
        sky: day(&air),
        air,
        drift: Drift::Nothing,
        critters: None,
        scenery: Some(around),
    }
}

/// What all ships have on their decks.
fn on_deck(air: Air, around: super::theme::Scenery<RawModel>, water: Ground<usize>, tint: Vec3) -> Draft {
    Theme {
        blocks: [0, 1, 2].map(|i| painted(cargo(i))),
        barriers: bulwarks::anchor_block(),
        hammered: painted(chest()),
        facing: Facing::Viewer,
        rubble: [rubble(&[3], 0.35), rubble(&[3, 8], 0.4), rubble(&[22, 10], 0.5), rubble(&[3, 4], 0.3), rubble(&[8], 0.9)],
        floor: Ground { shine: 0.35, ..dry(8, tint) },
        ground: water,
        sky: day(&air),
        air,
        drift: Drift::Nothing,
        critters: None,
        scenery: Some(around),
    }
}
fn afloat(decks: Vec<Vec<[Vec2; 2]>>, rocks: Vec<((i32, i32), RawModel)>, gate: Option<Gate<RawModel>>) -> Land<RawModel> {
    Land { beyond: None, level: -0.62, depth: 1.0, bank: 0.4, flows: None, decks, rocks, bridge: Some(painted(footbridge())), gate, speed: 0.0 }
}

/// One of theirs, with all sails set.
fn far_ship() -> Shape {
    let mut s = sides(&rim(&(0..=16).map(|k| k as f32 / 8.0 - 1.0).map(|t| [vec2(5.0 * t, -1.2 * (1.0 - t.powi(4)).max(0.0).sqrt()), vec2(5.0 * t, 1.2 * (1.0 - t.powi(4)).max(0.0).sqrt())]).collect::<Vec<_>>()), Livery { hull: Paint::Tar, band: Paint::Crimson, rail: Paint::Timber }, |_| 0.4);
    s.brick(v(0.0, 0.0, 0.0), v(4.4, 0.05, 1.0), 0.02, STILL, Paint::Timber, (0.2, 0.8));
    for (x, high) in [(-2.6, 5.0), (0.3, 5.8), (2.9, 4.8)] {
        s.add(&mast(high, 3.0, true, Paint::Crimson), Transform::from_xyz(x, 0.0, 0.0).with_rotation(Quat::from_rotation_y(0.9)));
    }
    s
}

/// Two ships side by side while the sun goes down.
fn broadside() -> Draft {
    let air = Air {
        sun: Vec3::new(-8.0, 5.0, 3.0),
        sunlight: rgb(1.0, 0.64, 0.36),
        lux: 620.0,
        above: rgb(0.34, 0.38, 0.78),
        around: rgb(0.86, 0.50, 0.38),
        below: rgb(0.12, 0.14, 0.18),
        strength: 74.0,
        smoke: rgb(0.30, 0.22, 0.20),
        exposure: 1.02,
        saturation: 1.08,
        vignette: 0.42,
    };
    let mut around = scenery((0..3).map(railing).collect());
    around.gap = 0.05;
    around.fullness = 0.0;
    around.pieces = vec![
        placed(painted(warship(false)), CORNER, 0.0),
        placed(painted(warship(true)), CORNER, 0.0),
        placed(painted(flag(1.2)).moving(Motion::Sway(0.06)).raised(3.0), FLAGSTAFF, 0.0),
        // More of them wait behind it.
        Placed { turn: 0.12, ..placed(painted(far_ship()).raised(-0.1).moving(Motion::Bob(0.10)), vec2(4.0, 19.0), 0.0) },
        Placed { turn: -0.10, ..placed(painted(far_ship()).raised(-0.1).moving(Motion::Bob(0.12)), vec2(20.5, 19.4), 0.0) },
        Placed { turn: 1.4, ..placed(painted(reef(0)).raised(-0.5), vec2(31.3, -1.2), 0.0) },
        placed(painted(reef(2)).raised(-0.5), vec2(-3.8, 6.4), 0.0),
    ];
    let boat = {
        // The boat that takes them to the last ship.
        let half = |t: f32| 1.38 * (1.0 - t.abs().powi(3)).max(0.0).powf(0.7);
        let band: Vec<[Vec2; 2]> = (0..=12).map(|k| k as f32 / 6.0 - 1.0).map(|t| [vec2(26.2 + 1.25 * t, 11.0 - half(t)), vec2(26.2 + 1.25 * t, 11.0 + half(t))]).collect();
        band
    };
    around.pieces.push(placed(painted(sides(&rim(&boat), Livery { hull: Paint::Timber, band: Paint::Canvas, rail: Paint::Straw }, |p| if p.x < 25.2 { 0.0 } else { 0.22 })), CORNER, 0.0));
    let gate = Gate { model: painted(gangplank(1.0, 1.8)).raised(0.05), at: vec2(23.45, 10.5), turn: -PI / 2.0, lifted: 1.35, covers: Rect::new(24.0, 10.0, 25.0, 12.0) };
    around.land = Some(afloat(vec![deck_band(false), deck_band(true), boat], vec![((2, 2), painted(mast_foot(0))), ((2, 2), painted(mast_foot(1)))], Some(gate)));
    around.drop = 0.62;
    on_deck(air, around, sea(rgb(0.010, 0.050, 0.110), rgb(0.080, 0.230, 0.280), 1.5), rgb(1.0, 0.94, 0.86))
}

/// The captain's ship at night, in a storm, and the arms of the kraken around it.
fn flagship_stage() -> Draft {
    let air = Air {
        sun: Vec3::new(-6.0, 9.0, 4.0),
        sunlight: rgb(0.62, 0.80, 1.0),
        lux: 520.0,
        above: rgb(0.30, 0.40, 0.66),
        around: rgb(0.34, 0.40, 0.46),
        below: rgb(0.07, 0.08, 0.10),
        strength: 66.0,
        smoke: rgb(0.12, 0.15, 0.19),
        exposure: 1.08,
        saturation: 1.02,
        vignette: 0.60,
    };
    let mut around = scenery((0..3).map(railing).collect());
    around.gap = 0.05;
    around.fullness = 0.0;
    let arm = |high, curl, thick| painted(tentacle(high, curl, thick)).moving(Motion::Sway(0.10)).raised(-0.9);
    let glow = rgb(1.0, 0.58, 0.22);
    around.pieces = vec![
        placed(painted(flagship()), CORNER, 0.0),
        placed(
            painted(lanterns()).and(lantern_light().finish(), Skin::Lamp, HERE, None).shining(on(vec2(4.4, 16.8), 2.0), glow, 34_000.0, 8.0).shining(on(vec2(16.6, 16.8), 2.0), glow, 34_000.0, 8.0),
            CORNER,
            0.0,
        ),
        // It is on both sides of the ship, and looks over its stern.
        Placed { turn: 0.32, ..placed(painted(kraken()).and(kraken_eyes().finish(), Skin::Ember, HERE, None).raised(-0.9).moving(Motion::Bob(0.30)).shining(v(0.0, 1.6, 2.6), rgb(1.0, 0.45, 0.10), 9_000.0, 5.0), vec2(19.2, 19.4), 0.0) },
        Placed { turn: 0.2, ..placed(arm(5.6, 3.6, 0.62), vec2(-3.4, 12.0), 0.0) },
        Placed { turn: PI + 0.3, ..placed(arm(5.2, 3.9, 0.58), vec2(23.8, 9.5), 0.0) },
        Placed { turn: -0.5, ..placed(arm(4.6, 4.6, 0.50), vec2(-2.8, 3.6), 0.0) },
        Placed { turn: PI - 0.4, ..placed(arm(4.4, 4.4, 0.48), vec2(23.2, 2.4), 0.0) },
        Placed { turn: 0.9, ..placed(arm(4.8, 3.2, 0.52), vec2(1.2, 18.0), 0.0) },
        placed(painted(reef(1)).raised(-0.4), vec2(-4.6, -1.0), 0.0),
    ];
    around.land = Some(afloat(vec![flagship_band()], vec![((3, 3), painted(hoard()))], None));
    around.drop = 0.75;
    let mut own = on_deck(air, around, sea(rgb(0.006, 0.030, 0.045), rgb(0.040, 0.150, 0.170), 2.3), rgb(0.86, 0.84, 0.86));
    own.floor.params = Vec4::new(0.0, 0.42, 1.0, 0.0);
    own
}

/// Those after the first one.
pub fn drafts() -> Vec<Draft> {
    vec![broadside(), flagship_stage()]
}

// --- Skull Cove, for everybody against everybody -------------------------------------------------

/// The outline of a ship that lies along x and has a board of this length on it, from the front to the back in `across`.
/// Its bow is to the right, and both of its ends are further out than the board is.
fn hull(long: f32, across: [f32; 2]) -> Vec<Vec2> {
    const BOW: f32 = 3.0;
    let middle = (across[0] + across[1]) / 2.0;
    let count = (long * 1.1) as usize + 8;
    let side = |k: usize, y: f32| {
        let x = -1.1 + (long + 1.1 + BOW) * k as f32 / count as f32;
        let bow = ((x - long - 0.3) / (BOW - 0.3)).clamp(0.0, 1.0).powi(2) * 0.94;
        let stern = 0.10 * ((-0.3 - x) / 0.8).clamp(0.0, 1.0);
        vec2(x, y.lerp(middle, bow + stern))
    };
    (0..=count).map(|k| side(k, across[0])).chain((0..=count).rev().map(|k| side(k, across[1]))).collect()
}
/// How far a floor with this outline goes from the front to the back, from left to right.
fn band_of(outline: &[Vec2]) -> Vec<[Vec2; 2]> {
    let (left, right) = outline.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
    let count = ((right - left) * 2.0) as usize + 2;
    (0..=count).map(|k| left + 0.01 + (right - left - 0.02) * k as f32 / count as f32).map(|x| {
        let ends = outline.iter().zip(outline.iter().cycle().skip(1)).filter(|(a, b)| (a.x <= x) != (b.x <= x)).map(|(a, b)| a.y.lerp(b.y, (x - a.x) / (b.x - a.x)));
        let (low, high) = ends.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        [vec2(x, low), vec2(x, high)]
    }).collect()
}

/// A ship for each half of the board, with the water between them. They look opposite ways.
fn two_ships(rules: &Rules) -> Fitted {
    let size = arenas::size(rules);
    let is_wide = size.x >= size.y;
    let (long, wide) = (size.max_element(), size.min_element());
    let strips = arenas::strips(rules, !is_wide);
    let mut fitted = Fitted::default();
    for (k, (from, to)) in strips.iter().enumerate() {
        let is_foe = k > 0;
        // On the outside there is room for the masts, but not between the board and the viewer.
        let out = [if is_wide { 0.7 } else { 2.0 }, 2.0];
        let across = [*from as f32 - if *from == 0 { out[0] } else { 0.02 }, *to as f32 + if *to as f32 == wide { out[1] } else { 0.02 }];
        // One of them goes the other way, and a board that is higher than wide has them side by side.
        let place = |p: Vec2| {
            let along = if is_foe { long - p.x } else { p.x };
            if is_wide { vec2(along, p.y) } else { vec2(p.y, along) }
        };
        let mut outline: Vec<Vec2> = hull(long, across).into_iter().map(place).collect();
        if is_foe == is_wide {
            outline.reverse();
        }
        let livery = if is_foe { Livery { hull: Paint::Tar, band: Paint::Crimson, rail: Paint::Crimson } } else { Livery { hull: Paint::Timber, band: Paint::Navy, rail: Paint::Brass } };
        let mut s = sides(&outline, livery, |p| {
            let has_way = rules.squares().any(|(b, s)| s.terrain == Terrain::Bridge && (vec2(b.x as f32, b.y as f32) + 0.5 - p).abs().max_element() < 0.95);
            // Nobody could look over a high rail in front.
            // Nor could they see the water between the ships.
            let is_inside = p.cmpgt(Vec2::ZERO).all() && p.cmplt(size).all();
            if has_way { 0.0 } else if is_inside { 0.13 } else if p.y < 1.0 { 0.30 } else { 0.46 }
        });
        let middle = (across[0] + across[1]) / 2.0;
        s.rod(on(place(vec2(long + 2.7, middle)), 0.40), on(place(vec2(long + 6.0, middle)), 1.40), (0.14, 0.05), 9, livery.hull, (0.2, 1.0));
        fitted.pieces.push(placed(painted(s), CORNER, 0.0));
        fitted.decks.push(band_of(&outline));
        for (edge, out) in [(across[0], 1.0), (across[1], -1.0)].into_iter().filter(|(edge, _)| (-3.0..-1.0).contains(edge) || *edge > wide + 1.0) {
            let line = |x: f32| place(vec2(x, edge + 0.95 * out));
            let cloth = if is_foe { 1 } else { 0 };
            let turn = if is_wide { 0.22 } else { 0.0 };
            fitted.spots.extend(row(&[thing(cloth, 2.6).turned(turn), thing(3, 0.6), thing(4, 0.6), thing(2, 0.7)], line(0.0), line(long)));
        }
        if is_foe {
            let at = place(vec2(-0.6, middle));
            fitted.spots.extend([thing(5, 0.0).at(at.x, at.y), thing(6, 0.0).at(at.x, at.y)]);
        }
    }
    // More of them wait behind, and there are rocks all around.
    let behind = size.y + 7.5;
    fitted.spots.extend(row(&[thing(7, 6.0).turned(0.12), thing(9, 2.0), thing(7, 6.0).turned(-0.1)], vec2(-3.0, behind), vec2(size.x + 4.0, behind + 0.8)));
    let side = if is_wide { 6.5 } else { 5.0 };
    fitted.spots.extend(row(&[thing(8, 2.4), thing(9, 2.4).turned(1.4)], vec2(-side, -1.0), vec2(-side, size.y + 3.0)));
    fitted.spots.extend(row(&[thing(9, 2.4).turned(2.0), thing(8, 2.4).turned(0.6)], vec2(size.x + side, 0.0), vec2(size.x + side, size.y + 4.0)));
    fitted.spots.extend(arenas::aside(size, side + 5.5, 6.5, &[thing(8, 3.6), thing(9, 3.0).turned(1.0), thing(7, 6.5).turned(1.4), thing(9, 3.4).turned(2.6)]));
    fitted
}

/// Two ships side by side, or one if there is no room for more.
pub fn arena() -> Draft {
    let sail = |cloth| painted(mast(4.6, 3.0, true, cloth));
    let pole = {
        let mut s = Shape::default();
        s.rod(Vec3::ZERO, v(0.0, 3.3, 0.0), (0.08, 0.05), 9, Paint::Timber, (0.2, 1.0));
        s.ball(v(0.0, 3.35, 0.0), Vec3::splat(0.10), STILL, 8, Paint::Brass, (0.3, 1.0));
        s
    };
    let stock = vec![
        sail(Paint::Canvas),
        sail(Paint::Crimson),
        painted(chest()),
        painted(cargo(0)),
        painted(cargo(1)),
        painted(pole),
        painted(flag(1.0)).moving(Motion::Sway(0.06)).raised(2.9),
        painted(far_ship()).raised(-0.1).moving(Motion::Bob(0.10)),
        painted(reef(0)).raised(-0.5),
        painted(reef(2)).raised(-0.5),
    ];
    arenas::fitted(broadside(), stock, two_ships)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..3 {
            for (name, shape) in [("cargo", cargo(look)), ("crag", crag(look)), ("railing", railing(look)), ("tideline", tideline(look)), ("reef", reef(look))] {
                shape.check(name);
            }
        }
        for look in 0..2 {
            for (name, shape) in [("thicket", thicket(look)), ("palms", palm_rock(look)), ("mast", mast_foot(look)), ("ship", warship(look == 1))] {
                shape.check_faces(name, 16_000);
            }
        }
        for (name, shape) in [
            ("chest", chest()), ("gun", gun()), ("bridge", footbridge()), ("planks", gangplank(2.0, 3.0)), ("wreck", wreck()), ("skull", skull_rock()), ("its eyes", skull_light()), ("cliff", cliff()),
            ("water", waterfall()), ("galleon", galleon()), ("its windows", galleon_light()), ("hoard", hoard()), ("flagship", flagship()), ("lanterns", lanterns()), ("light", lantern_light()),
            ("arm", tentacle(5.0, 4.0, 0.5)), ("kraken", kraken()), ("eyes", kraken_eyes()), ("flag", flag(1.0)), ("sails", mast(6.0, 4.0, true, Paint::Canvas)),
        ] {
            shape.check_faces(name, 40_000);
        }
    }

    #[test]
    fn everybody_can_stand_on_the_beach_but_not_in_the_sea() {
        for y in 0..15 {
            assert!(beach_height(vec2(0.5, y as f32 + 0.5)) > -0.3 && beach_height(vec2(20.5, y as f32 + 0.5)) > -0.3, "{y}");
            assert!(beach_height(vec2(26.0, y as f32 + 0.5)) < -0.5, "{y}");
        }
        assert!(in_river(vec2(river(8.0), 8.0)));
    }
}
