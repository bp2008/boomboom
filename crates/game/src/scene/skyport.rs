//! High above the clouds: a harbor on islands that float, the deck of an airship in a storm, and the peak where the
//! bird that brings the storm has its nest. For whatever moves see [`super::aloft`].

use super::{
    arenas::{self, row, thing},
    bulwarks,
    Chance,
    models::{self as m, STILL, polar, v},
    pirates::CORNER,
    saurs::flow,
    shape::{Paint, Shape, lit, on_ball},
    theme::{Air, Draft, Drift, Facing, Fitted, Ground, HERE, Land, Motion, Placed, RawModel, Scenery, Skin, Theme, day, dry, painted, placed, prop, rgb, rubble, scenery},
    toys::{even, glossy, hoop, on, spun},
};
use bevy::prelude::*;
use boomboom_rules::{Pos, Terrain, World as Rules};
use std::f32::consts::{PI, TAU};

pub fn overview(stage: u8) -> Option<Rect> {
    Some(match stage {
        0 => Rect::new(-2.6, -2.2, 30.0, 20.2),
        1 => Rect::new(-2.6, -3.0, 36.2, 18.2),
        _ => Rect::new(-2.8, -2.0, 27.8, 22.4),
    })
}

// --- What floats ---------------------------------------------------------------------------------

/// The way round an island, from its bands.
fn outline(bands: &[[Vec2; 2]]) -> Vec<Vec3> {
    let flat = |p: Vec2| v(p.x, 0.0, -p.y);
    bands.iter().map(|[low, _]| flat(*low)).chain(bands.iter().rev().map(|[_, high]| flat(*high))).collect()
}
/// What is below an edge: earth and rock that get narrower, down to a few points.
fn underside(bands: &[[Vec2; 2]], deep: f32, seed: f32, skin: [Paint; 3]) -> Shape {
    let corners = outline(bands);
    let count = corners.len();
    let middle = corners.iter().sum::<Vec3>() / count as f32;
    let edge = move |u: f32| {
        let u = if u >= 1.0 { 0.0 } else { u * count as f32 };
        let k = u.floor() as usize % count;
        corners[k].lerp(corners[(k + 1) % count], u.fract())
    };
    let mut s = Shape::default();
    s.sheet(count * 16, 18, |u, t| {
        let (p, down) = (edge(u), 1.0 - t);
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let out = p - middle;
        // A lip of grass first, and then it goes in quickly.
        let wide = 1.0 + 0.025 * (PI * (down / 0.10).min(1.0)).sin() - 0.92 * down.powf(1.5);
        let rough = 0.07 * ((a * 9.0 + seed).sin() + (a * 17.0 + down * 9.0 + seed * 2.0).cos()) * (down * 5.0).min(1.0) * (1.0 - down);
        let hangs = 1.0 + 0.22 * (a * 5.0 + seed).sin() * down;
        middle + out * (wide + rough).max(0.0) - Vec3::Y * deep * down * hangs
    }, move |u, t, _, n| {
        let layer = 0.955 - 0.02 * (u * 190.0).sin();
        let paint = if t > layer { skin[0] } else if t > 0.80 + 0.03 * (u * 70.0).sin() { skin[1] } else { skin[2] };
        (paint, lit(0.0, if t > layer { 1.0 } else { 0.35 + 0.65 * t }, n))
    });
    s
}
const EARTH: [Paint; 3] = [Paint::Grass, Paint::Mesa, Paint::Stone];

/// A small island by itself, its top at the origin.
fn islet(seed: u32, wide: f32, deep: f32) -> Shape {
    let mut c = Chance::new(seed);
    let (a, b) = (c.range(0.0, TAU), c.range(0.0, TAU));
    let radius = move |u: f32| wide * (1.0 + 0.10 * (u * TAU * 2.0 + a).sin() + 0.06 * (u * TAU * 5.0 + b).sin());
    let mut s = Shape::default();
    s.sheet(56, 26, |u, t| {
        let u = if u >= 1.0 { 0.0 } else { u };
        let r = radius(u);
        // Up from its lowest point, and over the top to the middle.
        if t < 0.76 {
            let down = 1.0 - t / 0.76;
            let wild = 0.10 * ((u * TAU * 7.0 + b).sin() + (u * TAU * 11.0 + down * 8.0).cos()) * (down * (1.0 - down) * 4.0);
            polar(u * TAU, r * ((1.0 - down.powf(1.6)) + wild).max(0.0), -deep * down * (1.0 + 0.15 * (u * TAU * 3.0 + a).sin() * down * (1.0 - down)))
        } else {
            let inside = (t - 0.76) / 0.24;
            polar(u * TAU, r * (1.0 - inside), 0.10 * wide.min(2.0) * (1.0 - (1.0 - inside).powi(2)))
        }
    }, |u, t, _, n| {
        let layer = 0.69 - 0.03 * (u * 80.0).sin();
        (if t > layer { Paint::Moss } else if t > 0.52 { Paint::Mesa } else { Paint::Stone }, lit(0.0, if t > layer { 1.0 } else { 0.35 + 0.9 * t }, n))
    });
    s
}
/// Heaps of white, so many units below the origin.
fn cloud(seed: u32, long: f32, below: f32, paint: Paint) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    for k in 0..15 {
        let t = (k as f32 + 0.5) / 15.0 * 2.0 - 1.0;
        let high = 1.0 - t * t * 0.75;
        let r = long * c.range(0.13, 0.22) * high;
        let at = v(t * long * 0.8, -below + r * 0.35 + c.range(0.0, 0.10) * long * high, c.range(-0.22, 0.22) * long);
        s.ball(at, v(r * 1.25, r * 0.85, r), STILL, 12, paint, (0.42, 1.0));
    }
    s
}
/// A sea of clouds: the colour of those in the light, and of whatever is below them.
fn below(lit: Vec3, gap: Vec3, light: f32, is_storm: bool) -> Ground<usize> {
    Ground { texture: None, tint: lit, shine: 0.0, params: gap.extend(0.0).wxyz(), look: Vec4::new(if is_storm { 8.0 } else { 7.0 }, light, 0.0, 0.0) }
}
/// A few of them all around, which go past slowly or quickly.
fn clouds(around: &mut Scenery<RawModel>, middle: Vec2, speed: f32, paint: Paint) {
    for (k, (y, below, _)) in CLOUDS.into_iter().enumerate() {
        let start = middle.x - 26.0 + (k as f32 * 17.3) % 52.0;
        around.pieces.push(placed(one_cloud(k, speed, paint).raised(-below), vec2(if speed == 0.0 { start } else { start + 40.0 }, y), 0.0));
    }
}
/// How far behind the front, how far below, and how long.
const CLOUDS: [(f32, f32, f32); 10] = [(23.0, 5.0, 5.6), (17.5, 8.5, 6.4), (12.0, 9.5, 5.4), (6.0, 9.0, 6.0), (0.5, 8.0, 5.2), (-4.0, 6.5, 4.6), (20.0, 7.5, 5.0), (9.0, 8.4, 4.4), (3.0, 9.4, 5.0), (26.0, 4.4, 6.0)];
fn one_cloud(k: usize, speed: f32, paint: Paint) -> RawModel {
    let motion = if speed == 0.0 { Motion::Bob(0.10) } else { Motion::Scroll { speed: speed * (0.7 + 0.1 * (k % 4) as f32), period: 66.0 } };
    painted(cloud(6000 + k as u32, CLOUDS[k].2, 0.0, paint)).moving(motion)
}

// --- Landmarks of the harbor ---------------------------------------------------------------------

/// A tower of white plaster under a red cap.
fn mill() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (0.98, 0.0), (0.96, 0.34), (0.88, 0.38), (0.80, 0.42), (0.60, 1.62), (0.66, 1.66), (0.66, 1.74), (0.0, 1.74)], 32, |u, t, p, n| {
        let is_joint = ((u * 16.0 + (p.y * 8.0).floor() * 0.5).fract() < 0.10 || (p.y * 8.0).fract() < 0.14) && p.y < 0.36;
        (if p.y < 0.38 { Paint::Rampart } else if t > 0.80 { Paint::Timber } else { Paint::Canvas }, lit(0.1, if is_joint { 0.5 } else { 1.0 }, n))
    });
    spun(&mut s, on(0.0, 1.72, 0.0), &[(0.72, 0.0), (0.66, 0.06), (0.42, 0.46), (0.14, 0.68), (0.0, 0.72)], 28, Paint::Crimson);
    s.ball(v(0.0, 2.48, 0.0), Vec3::splat(0.07), STILL, 8, Paint::Brass, (0.2, 1.0));
    s.brick(v(0.0, 0.42, 0.80), v(0.20, 0.36, 0.10), 0.03, Quat::from_rotation_x(-0.12), Paint::Timber, (0.1, 0.9));
    for (a, y) in [(0.55, 1.05), (2.6, 1.05)] {
        let r = 0.80 - 0.20 * (y - 0.42) / 1.20;
        s.brick(polar(a, r, y), v(0.12, 0.15, 0.05), 0.02, Quat::from_rotation_y(PI / 2.0 - a), Paint::Yellow, (0.6, 1.0));
    }
    s.rod(v(0.0, 1.86, 0.3), v(0.0, 1.86, 0.86), (0.07, 0.07), 12, Paint::Timber, (0.1, 1.0));
    s
}
/// Its four sails, around the origin.
fn sails(long: f32) -> Shape {
    let mut s = Shape::default();
    for k in 0..4 {
        let turn = Quat::from_rotation_z(k as f32 * PI / 2.0 + 0.3);
        let at = |x: f32, y: f32, z: f32| turn * v(x, y, z);
        s.rod(Vec3::ZERO, at(0.0, long, 0.0), (0.035, 0.022), 8, Paint::Timber, (0.1, 1.0));
        s.brick(at(0.15, long * 0.60, -0.005), v(0.13, long * 0.36, 0.010), 0.004, turn * Quat::from_rotation_y(0.22), Paint::Canvas, (0.5, 1.0));
        for i in 0..6 {
            let y = long * (0.26 + 0.137 * i as f32);
            s.rod(at(0.0, y, 0.02), at(0.28, y, -0.045), (0.012, 0.012), 5, Paint::Timber, (0.1, 1.0));
        }
        s.rod(at(0.28, long * 0.25, -0.045), at(0.28, long * 0.96, -0.045), (0.012, 0.012), 5, Paint::Timber, (0.1, 1.0));
    }
    s.ball(v(0.0, 0.0, 0.03), Vec3::splat(0.09), STILL, 10, Paint::Brass, (0.2, 1.0));
    s
}
fn windmill() -> RawModel {
    painted(mill()).and(sails(1.45).finish(), Skin::Painted, Transform::from_xyz(0.0, 1.86, 0.92), Some(Motion::Roll(0.10)))
}
/// A dome that can be opened, and what looks out of it.
fn observatory() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (1.35, 0.0), (1.35, 0.12), (1.20, 0.16), (1.16, 1.10), (1.26, 1.16), (1.26, 1.28), (0.0, 1.28)], 36, |u, _, p, n| (if (u * 12.0).fract() < 0.18 && p.y > 0.14 && p.y < 1.10 { Paint::Brass } else { Paint::Canvas }, lit(0.1, 1.0, n)));
    s.sheet(48, 14, |u, t| {
        let (a, up) = (if u >= 1.0 { 0.0 } else { u * TAU }, t * PI / 2.0);
        polar(a, 1.18 * up.cos().max(0.0), 1.26 + 1.10 * up.sin())
    }, |u, t, _, n| {
        // It looks up and to the viewer.
        let is_slit = (u - 0.25).abs() < 0.055 && t < 0.86;
        (if is_slit { Paint::Hollow } else if (u * 12.0).fract() < 0.10 { Paint::Brass } else { Paint::Verdigris }, lit(0.1, 1.0, n))
    });
    let way = v(0.0, 0.62, 0.78);
    s.rod(v(0.0, 1.62, 0.55), v(0.0, 1.62, 0.55) + way * 1.35, (0.20, 0.17), 18, Paint::Brass, (0.1, 1.0));
    s.rod(v(0.0, 1.62, 0.55) + way * 1.25, v(0.0, 1.62, 0.55) + way * 1.62, (0.25, 0.27), 18, Paint::Copper, (0.1, 1.0));
    s.ball(v(0.0, 1.62, 0.55) + way * 1.62, Vec3::splat(0.21), STILL, 10, Paint::Tin, (0.4, 1.0));
    s
}
/// Striped, with a basket below it. Its middle is the origin.
fn balloon(stripes: [Paint; 2]) -> Shape {
    let mut s = Shape::default();
    s.sheet(48, 20, |u, t| {
        let p = on_ball(u, t);
        let (narrow, a) = (if p.y < 0.0 { 1.0 - 0.42 * p.y.abs().powf(1.6) } else { 1.0 }, p.z.atan2(p.x));
        let bulge = 1.0 + 0.025 * (a * 12.0).cos().abs();
        v(p.x * narrow * bulge, p.y * 1.16, p.z * narrow * bulge)
    }, move |u, t, _, n| (if (0.40..0.46).contains(&t) { Paint::Gold } else { stripes[(u * 12.0) as usize % 2] }, lit(0.2, 1.0, n)));
    for (x, z) in [(-0.2, -0.2), (0.2, -0.2), (0.2, 0.2), (-0.2, 0.2)] {
        s.rod(v(x * 2.0, -0.95, z * 2.0), v(x, -1.72, z), (0.012, 0.012), 5, Paint::Straw, (0.1, 1.0));
    }
    s.brick(v(0.0, -1.86, 0.0), v(0.23, 0.17, 0.23), 0.05, STILL, Paint::Straw, (0.05, 0.9));
    hoop(&mut s, v(0.0, -1.70, 0.0), STILL, 0.27, 0.03, Paint::Bark);
    s
}
/// Water that runs over an edge and never gets to the ground. Its top is the origin.
fn falls(wide: f32, long: f32) -> Shape {
    let mut s = Shape::default();
    s.sheet(22, 18, |u, t| {
        let down = 1.0 - t;
        let ripple = 0.05 * (u * 26.0 + down * 5.0).sin();
        v((u - 0.5) * wide * (1.0 + 0.5 * down), 0.05 - long * down * down.sqrt(), 0.10 + 0.55 * down.sqrt() + ripple)
    }, |u, t, _, _| (if (u * 31.0 + (t * 7.0).sin()).sin() > 0.35 { Paint::Petal } else { Paint::Tin }, 0.55 + 0.45 * t));
    s
}
fn cottage() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.42, 0.0), v(0.72, 0.42, 0.56), 0.03, STILL, Paint::Canvas, (0.05, 0.95));
    for (x, z) in [(-0.72, 0.56), (0.72, 0.56), (0.0, 0.57)] {
        s.brick(v(x, 0.42, z), v(0.05, 0.43, 0.05), 0.01, STILL, Paint::Timber, (0.1, 1.0));
    }
    // Two sides of a roof, in rows of shingles.
    for side in [-1.0, 1.0] {
        for row in 0..5 {
            let t = row as f32 / 5.0;
            let at = v(0.0, 0.86 + 0.62 * t, side * 0.68 * (1.0 - t) - side * 0.04);
            s.brick(at, v(0.88 - 0.01 * row as f32, 0.045, 0.125), 0.02, Quat::from_rotation_x(side * 0.74), if row % 2 == 0 { Paint::ToyBlue } else { Paint::Navy }, (0.15, 1.0));
        }
    }
    s.brick(v(0.0, 1.42, 0.0), v(0.90, 0.05, 0.07), 0.02, STILL, Paint::Timber, (0.1, 1.0));
    s.brick(v(0.42, 1.36, -0.12), v(0.12, 0.34, 0.12), 0.02, STILL, Paint::Mesa, (0.05, 1.0));
    s.brick(v(-0.34, 0.33, 0.57), v(0.15, 0.31, 0.03), 0.02, STILL, Paint::Walnut, (0.1, 1.0));
    s.brick(v(0.36, 0.48, 0.57), v(0.17, 0.15, 0.03), 0.02, STILL, Paint::Yellow, (0.7, 1.0));
    s
}
/// Something with two wings that did not get far.
fn glider() -> Shape {
    let mut s = Shape::default();
    let lean = Transform::from_xyz(0.0, 0.42, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.35, 0.10, 0.16));
    let mut one = Shape::default();
    one.tube(&flow(&[(v(-1.05, 0.10, 0.0), 0.04), (v(-0.5, 0.05, 0.0), 0.16), (v(0.25, 0.0, 0.0), 0.24), (v(0.75, 0.0, 0.0), 0.22), (v(0.95, 0.0, 0.0), 0.02)], 7), 16, even, |u, _, p, n| (if p.x > 0.72 { Paint::Brass } else if (u * 8.0).fract() < 0.12 { Paint::Timber } else { Paint::Crimson }, lit(0.1, 1.0, n)));
    for y in [-0.14, 0.44] {
        one.brick(v(0.30, y, 0.0), v(0.24, 0.022, 1.02), 0.015, STILL, Paint::Canvas, (0.1, 1.0));
        for k in 0..9 {
            one.brick(v(0.30, y + 0.012, -0.96 + 0.24 * k as f32), v(0.24, 0.018, 0.015), 0.004, STILL, Paint::Timber, (0.1, 1.0));
        }
    }
    for z in [-0.75, -0.3, 0.3, 0.75] {
        one.rod(v(0.18, -0.14, z), v(0.18, 0.44, z), (0.016, 0.016), 6, Paint::Timber, (0.1, 1.0));
        one.rod(v(0.42, -0.14, z), v(0.42, 0.44, z), (0.016, 0.016), 6, Paint::Timber, (0.1, 1.0));
    }
    one.brick(v(-0.98, 0.24, 0.0), v(0.13, 0.20, 0.015), 0.01, STILL, Paint::Canvas, (0.2, 1.0));
    one.brick(v(-0.95, 0.12, 0.0), v(0.13, 0.015, 0.36), 0.01, STILL, Paint::Canvas, (0.2, 1.0));
    for a in [0.6, 0.6 + PI] {
        one.brick(v(1.0, a.sin() * 0.24, a.cos() * 0.24), v(0.012, 0.055, 0.26), 0.008, Quat::from_rotation_x(-a), Paint::Walnut, (0.1, 1.0));
    }
    s.add(&one, lean);
    s
}
/// Ropes and planks from left to right, a tile long.
fn rope_bridge() -> Shape {
    let mut s = Shape::default();
    for k in 0..5 {
        let x = -0.4 + 0.2 * k as f32;
        s.brick(v(x, -0.045, 0.0), v(0.085, 0.03, 0.44), 0.012, Quat::from_rotation_y(0.02 * (k as f32 * 2.3).sin()), Paint::Timber, (0.1, 0.8 + 0.2 * (k % 2) as f32));
    }
    for z in [-0.45, 0.45] {
        s.rod(v(-0.5, 0.0, z), v(0.5, 0.0, z), (0.028, 0.028), 7, Paint::Straw, (0.1, 1.0));
        let hangs: Vec<(Vec3, f32)> = (0..=8).map(|k| k as f32 / 8.0).map(|t| (v(t - 0.5, 0.40 - 0.10 * (PI * t).sin().max(0.0), z), 0.022)).collect();
        s.tube(&hangs, 7, even, glossy(Paint::Straw));
        for x in [-0.5, 0.0] {
            s.rod(v(x, -0.05, z), v(x, if x == 0.0 { 0.31 } else { 0.42 }, z), (0.020, 0.020), 6, Paint::Timber, (0.1, 1.0));
        }
    }
    s
}

// --- On its tiles --------------------------------------------------------------------------------

/// Bales and boxes for the next ship.
fn cargo(look: usize) -> Shape {
    let (mut s, tilt) = (Shape::default(), 0.10 * look as f32);
    s.brick(v(-0.05, 0.23, 0.02), v(0.31, 0.23, 0.28), 0.02, Quat::from_rotation_y(tilt), Paint::Beech, (0.05, 0.85));
    for y in [0.10, 0.36] {
        for (z, x) in [(0.30, 0.0), (-0.30, 0.0), (0.0, 0.33), (0.0, -0.33)] {
            let turn = Quat::from_rotation_y(tilt + if x == 0.0 { 0.0 } else { PI / 2.0 });
            s.brick(v(-0.05, y, 0.02) + Quat::from_rotation_y(tilt) * v(x, 0.0, z), v(if x == 0.0 { 0.33 } else { 0.29 }, 0.045, 0.012), 0.006, turn, Paint::Timber, (0.1, 1.0));
        }
    }
    let sack = [Paint::Crimson, Paint::Navy][look % 2];
    s.sheet(26, 14, |u, t| v(0.10, 0.60, -0.03) + on_ball(u, t) * v(0.25, 0.17, 0.21) * (1.0 + 0.05 * (u * TAU * 4.0).sin()), move |_, _, p, n| (if (p.x - 0.10).abs() < 0.035 { Paint::Straw } else { sack }, lit(0.1, 1.0, n)));
    s
}
/// Barrels of whatever makes things float: they are tied down.
fn gas() -> Shape {
    let mut s = Shape::default();
    for (x, z, r, high, paint) in [(-0.17, -0.06, 0.17, 0.74, Paint::Machine), (0.19, -0.10, 0.16, 0.62, Paint::ToyOrange), (0.03, 0.22, 0.15, 0.52, Paint::Machine)] {
        spun(&mut s, on(x, 0.0, z), &[(0.0, 0.0), (r, 0.0), (r, high * 0.78), (r * 0.72, high * 0.94), (r * 0.30, high), (0.0, high)], 20, paint);
        hoop(&mut s, v(x, high * 0.30, z), STILL, r, 0.018, Paint::Brass);
        hoop(&mut s, v(x, high * 0.70, z), STILL, r, 0.018, Paint::Brass);
        s.rod(v(x, high, z), v(x, high + 0.09, z), (0.035, 0.030), 8, Paint::Brass, (0.2, 1.0));
        s.rod(v(x - 0.07, high + 0.07, z), v(x + 0.07, high + 0.07, z), (0.016, 0.016), 6, Paint::Crimson, (0.2, 1.0));
    }
    s
}
/// Under a hammered block.
fn strongbox() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.33, 0.0), v(0.35, 0.33, 0.35), 0.03, STILL, Paint::Walnut, (0.05, 1.0));
    for y in [0.06, 0.33, 0.60] {
        for (x, z, turn) in [(0.0, 0.355, 0.0), (0.0, -0.355, 0.0), (0.355, 0.0, PI / 2.0), (-0.355, 0.0, PI / 2.0)] {
            s.brick(v(x, y, z), v(0.37, 0.045, 0.020), 0.01, Quat::from_rotation_y(turn), Paint::Brass, (0.1, 1.0));
        }
    }
    s.brick(v(0.0, 0.67, 0.0), v(0.26, 0.015, 0.26), 0.01, STILL, Paint::Iron, (0.2, 1.0));
    s
}
fn curb(look: usize) -> Shape {
    m::rock_border(Paint::Rampart, look)
}

/// Where the islands are, and the jetty that the airship comes to.
const WEST: [[Vec2; 2]; 4] = [[Vec2::new(-1.8, 3.6), Vec2::new(-1.8, 11.4)], [Vec2::new(-0.5, 0.6), Vec2::new(-0.5, 14.6)], [Vec2::new(1.4, -1.0), Vec2::new(1.4, 16.0)], [Vec2::new(9.12, -0.7), Vec2::new(9.12, 15.7)]];
const EAST: [[Vec2; 2]; 3] = [[Vec2::new(11.88, -0.7), Vec2::new(11.88, 15.7)], [Vec2::new(16.0, -1.1), Vec2::new(16.0, 16.1)], [Vec2::new(21.12, -0.6), Vec2::new(21.12, 15.4)]];
const JETTY: [[Vec2; 2]; 3] = [[Vec2::new(23.88, 4.2), Vec2::new(23.88, 10.8)], [Vec2::new(26.0, 3.8), Vec2::new(26.0, 11.2)], [Vec2::new(27.6, 5.4), Vec2::new(27.6, 9.6)]];

/// Smaller islands, each with something on it.
fn isles() -> [RawModel; 4] {
    let isle = |seed: u32, wide: f32, y: f32| painted(islet(seed, wide, wide * 1.35)).raised(y).moving(Motion::Bob(0.07));
    let up = |high: f32| on(0.0, high, 0.0);
    let grove = isle(6203, 1.7, 0.35).and(m::tree(0).finish(), Skin::Painted, up(0.12), Some(Motion::Sway(0.02))).and(m::tree(1).finish(), Skin::Painted, on(-0.85, 0.08, 0.5).with_scale(Vec3::splat(0.75)), Some(Motion::Sway(0.02)));
    let dome = isle(6201, 2.3, 0.5).and(observatory().finish(), Skin::Painted, up(0.14), None);
    let home = isle(6202, 1.75, 0.0).and(cottage().finish(), Skin::Painted, on(-0.2, 0.12, -0.1).with_rotation(Quat::from_rotation_y(0.3)), None).and(m::bush(1).finish(), Skin::Painted, on(1.05, 0.05, 0.55), None).and(falls(0.8, 3.4).finish(), Skin::Painted, on(0.35, 0.02, 1.62), None);
    let mill = isle(6204, 1.9, 0.6).and(self::mill().finish(), Skin::Painted, up(0.14), None).and(sails(1.45).finish(), Skin::Painted, on(0.0, 2.0, 0.92), Some(Motion::Roll(-0.12)));
    [grove, dome, home, mill]
}

/// Early in the morning, with nothing below but clouds.
fn harbor() -> Draft {
    let air = Air {
        sun: v(-6.5, 7.2, 4.5),
        sunlight: rgb(1.0, 0.86, 0.66),
        lux: 1_050.0,
        above: rgb(0.32, 0.58, 1.0),
        around: rgb(0.86, 0.76, 0.74),
        below: rgb(0.42, 0.44, 0.54),
        strength: 135.0,
        smoke: rgb(0.62, 0.62, 0.68),
        exposure: 0.94,
        saturation: 1.12,
        vignette: 0.35,
    };
    let mut around = scenery((0..3).map(curb).collect());
    around.gap = 0.16;
    around.fullness = 0.0;
    around.carpet = [false, true].map(|light| (0..4).map(|k| painted(m::lawn(k, light))).collect());
    around.props = vec![prop(m::undergrowth(0), 0.25, 0.3, 1.0), prop(m::bush(1), 0.7, 0.45, 1.0)];
    let [grove, dome, home, mill] = isles();
    around.pieces = vec![
        placed(painted(underside(&WEST, 6.0, 0.4, EARTH)), CORNER, 0.0),
        placed(painted(underside(&EAST, 6.4, 2.1, EARTH)), CORNER, 0.0),
        placed(painted(underside(&JETTY, 3.2, 4.0, EARTH)), CORNER, 0.0),
        placed(dome, vec2(10.4, 18.2), 0.0),
        placed(mill, vec2(24.6, 15.2), 0.0),
        placed(home, vec2(25.2, 0.4), 0.0),
        Placed { size: 0.72, ..placed(grove, vec2(10.5, -0.9), 0.0) },
        placed(painted(balloon([Paint::ToyRed, Paint::Canvas])).raised(1.6).moving(Motion::Circle { radius: 0.5, speed: 0.03 }), vec2(-2.6, 17.4), 0.0),
        Placed { size: 0.8, ..placed(painted(balloon([Paint::ToyBlue, Paint::ToyYellow])).raised(0.8).moving(Motion::Circle { radius: 0.6, speed: -0.025 }), vec2(18.6, 19.0), 0.0) },
    ];
    clouds(&mut around, vec2(13.0, 7.0), 0.0, Paint::Petal);
    around.land = Some(Land {
        beyond: None,
        level: -1.0,
        depth: 1.0,
        bank: 0.4,
        flows: None,
        decks: vec![WEST.to_vec(), EAST.to_vec(), JETTY.to_vec()],
        rocks: vec![((3, 3), windmill().sized(v(1.36, 1.15, 1.36))), ((3, 2), painted(glider()).sized(v(1.22, 1.1, 1.0))), ((2, 2), painted(cottage()))],
        bridge: Some(painted(rope_bridge())),
        gate: Some(super::theme::Gate { model: painted(gangway(3.0, 2.8)).raised(0.10), at: vec2(23.95, 7.5), turn: PI / 2.0, lifted: 1.25, covers: Rect::new(21.0, 6.0, 24.0, 9.0) }),
        speed: 0.0,
    });
    around.drop = 10.0;
    Theme {
        blocks: [painted(cargo(0)), painted(gas()), painted(cargo(1))],
        barriers: bulwarks::compass_stone(),
        hammered: painted(strongbox()),
        facing: Facing::Viewer,
        rubble: [rubble(&[3, 23], 0.6), rubble(&[24, 4], 0.4), rubble(&[3, 24], 0.6), rubble(&[15, 4], 0.5), rubble(&[12, 8], 0.8)],
        floor: dry(1, rgb(1.46, 1.36, 1.02)),
        ground: below(rgb(1.0, 0.95, 0.90), rgb(0.16, 0.40, 0.80), 230.0, false),
        sky: day(&air),
        air,
        drift: Drift::Leaves,
        critters: None,
        scenery: Some(around),
    }
}
/// Planks with a rail, with its hinge at the origin, along -z.
fn gangway(long: f32, wide: f32) -> Shape {
    let mut s = Shape::default();
    let count = (long / 0.2) as usize;
    for k in 0..count {
        s.brick(v(0.0, -0.03, -0.1 - 0.2 * k as f32), v(wide / 2.0, 0.035, 0.09), 0.012, STILL, Paint::Beech, (0.1, 0.85 + 0.15 * (k % 2) as f32));
    }
    for side in [-1.0, 1.0] {
        let x = side * wide / 2.0;
        s.brick(v(x, -0.03, -long / 2.0), v(0.05, 0.07, long / 2.0), 0.02, STILL, Paint::Brass, (0.1, 1.0));
        for k in 0..=3 {
            s.rod(v(x, 0.0, -long * k as f32 / 3.0), v(x, 0.42, -long * k as f32 / 3.0), (0.024, 0.020), 7, Paint::Brass, (0.1, 1.0));
        }
        s.rod(v(x, 0.42, 0.0), v(x, 0.42, -long), (0.026, 0.026), 8, Paint::Crimson, (0.1, 1.0));
    }
    s
}

/// A rope between two posts.
fn rope() -> Shape {
    let mut s = Shape::default();
    s.rod(v(-0.5, 0.0, 0.0), v(-0.5, 0.30, 0.0), (0.040, 0.034), 8, Paint::Walnut, (0.1, 1.0));
    s.ball(v(-0.5, 0.31, 0.0), Vec3::splat(0.048), STILL, 8, Paint::Brass, (0.3, 1.0));
    let sag = |t: f32| v(t - 0.5, 0.25 - 0.34 * t * (1.0 - t), 0.0);
    for k in 0..6 {
        s.rod(sag(k as f32 / 6.0), sag((k + 1) as f32 / 6.0), (0.021, 0.021), 6, Paint::Straw, (0.2, 1.0));
    }
    s
}

// --- The airship ---------------------------------------------------------------------------------

/// What carries it: a long bag in panels, with ribs, its nose at +x. As long as this.
pub fn envelope(long: f32, thick: f32) -> Shape {
    let mut s = Shape::default();
    s.sheet(48, 56, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let x = t * 2.0 - 1.0;
        let r = thick * (1.0 - x.abs().powf(2.6)).max(0.0).sqrt() * (1.0 + 0.012 * (a * 12.0).cos());
        v(-x * long / 2.0, a.sin() * r, a.cos() * r)
    }, |u, t, _, n| {
        let (is_rib, is_band) = ((t * 14.0).fract() < 0.07, (0.46..0.54).contains(&u) || (0.96..1.0).contains(&u) || u < 0.04);
        (if is_rib { Paint::Brass } else if is_band { Paint::Crimson } else if !(0.10..0.90).contains(&t) { Paint::Crimson } else { Paint::Canvas }, lit(0.15, 1.0, n))
    });
    // Its tail has four fins.
    for k in 0..4 {
        let turn = Quat::from_rotation_x(k as f32 * PI / 2.0 + PI / 4.0);
        s.brick(v(-long * 0.44, 0.0, 0.0) + turn * v(0.0, thick * 0.72, 0.0), v(long * 0.065, thick * 0.42, 0.05), 0.03, turn, Paint::Crimson, (0.15, 1.0));
    }
    s
}
/// A small one that is seen from outside, hanging below its bag. Its nose is at +x, its deck at the origin.
pub fn airship() -> Shape {
    let mut s = Shape::default();
    s.add(&envelope(8.6, 1.35), on(0.0, 3.1, 0.0));
    s.sheet(30, 34, |u, t| {
        let (x, a) = (t * 2.0 - 1.0, PI * (1.0 + u));
        let wide = (1.0 - x.abs().powf(2.4)).max(0.0).sqrt();
        v(-x * 2.7, 0.20 * x * x + a.sin() * 0.85 * wide.max(0.02), -a.cos() * 0.72 * wide)
    }, |u, _, p, n| (if (u * 9.0).fract() < 0.12 { Paint::Bark } else if p.y > -0.12 { Paint::Navy } else { Paint::Timber }, lit(0.05, 1.0, n)));
    s.brick(v(0.0, -0.02, 0.0), v(2.1, 0.04, 0.56), 0.02, STILL, Paint::Beech, (0.1, 1.0));
    s.brick(v(-1.35, 0.32, 0.0), v(0.50, 0.32, 0.40), 0.05, STILL, Paint::Beech, (0.1, 1.0));
    s.brick(v(-1.35, 0.66, 0.0), v(0.56, 0.04, 0.46), 0.02, STILL, Paint::Crimson, (0.1, 1.0));
    s.brick(v(-1.35, 0.38, 0.41), v(0.32, 0.12, 0.02), 0.01, STILL, Paint::Yellow, (0.8, 1.0));
    for (x, z) in [(-1.9, 0.5), (-0.6, 0.62), (0.7, 0.62), (1.9, 0.45), (-1.9, -0.5), (-0.6, -0.62), (0.7, -0.62), (1.9, -0.45)] {
        s.rod(v(x, 0.05, z), v(x * 1.15, 2.05, z * 1.1), (0.016, 0.016), 5, Paint::Straw, (0.1, 1.0));
    }
    s
}
/// Three blades that turn around z.
pub fn propeller(radius: f32) -> Shape {
    let mut s = Shape::default();
    for k in 0..3 {
        let turn = Quat::from_rotation_z(k as f32 * TAU / 3.0);
        s.brick(turn * v(0.0, radius * 0.54, 0.0), v(radius * 0.14, radius * 0.46, 0.022), 0.02, turn * Quat::from_rotation_y(0.5), Paint::Canvas, (0.45, 1.0));
        s.brick(turn * v(0.0, radius * 0.94, 0.0), v(radius * 0.13, radius * 0.07, 0.026), 0.02, turn * Quat::from_rotation_y(0.5), Paint::Crimson, (0.45, 1.0));
    }
    s.ball(v(0.0, 0.0, 0.05), v(radius * 0.16, radius * 0.16, radius * 0.24), STILL, 12, Paint::Brass, (0.2, 1.0));
    s
}
/// An outrigger from the side of the ship, with the housing of a large propeller at its end. It points along +z.
fn outrigger() -> Shape {
    let mut s = Shape::default();
    for x in [-0.55, 0.55] {
        s.rod(v(x, -0.12, -0.9), v(x * 0.5, 0.0, 0.7), (0.07, 0.06), 9, Paint::Iron, (0.1, 1.0));
    }
    s.tube(&flow(&[(v(-1.1, 0.0, 0.75), 0.05), (v(-0.8, 0.0, 0.75), 0.26), (v(0.0, 0.0, 0.75), 0.34), (v(0.7, 0.0, 0.75), 0.28), (v(0.95, 0.0, 0.75), 0.10)], 6), 20, even, |_, t, _, n| (if (t * 9.0).fract() < 0.14 { Paint::Brass } else { Paint::Machine }, lit(0.1, 1.0, n)));
    for k in 0..4 {
        s.rod(v(-0.45 + 0.3 * k as f32, 0.28, 0.75), v(-0.52 + 0.3 * k as f32, 0.52, 0.75), (0.05, 0.06), 8, Paint::Copper, (0.1, 1.0));
    }
    s
}
/// The wheel, on a stand of its own.
fn helm() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.10, 0.0), v(1.0, 0.10, 0.8), 0.04, STILL, Paint::Timber, (0.1, 1.0));
    spun(&mut s, on(0.0, 0.2, -0.1), &[(0.20, 0.0), (0.12, 0.10), (0.10, 0.66), (0.16, 0.74), (0.0, 0.76)], 16, Paint::Brass);
    let turn = Quat::from_rotation_x(PI / 2.0 - 0.35);
    hoop(&mut s, v(0.0, 1.02, 0.12), turn, 0.46, 0.045, Paint::Walnut);
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0;
        s.rod(v(0.0, 1.02, 0.12), v(0.0, 1.02, 0.12) + turn * polar(a, 0.60, 0.0), (0.030, 0.024), 7, Paint::Walnut, (0.1, 1.0));
    }
    s.ball(v(0.0, 1.02, 0.15), Vec3::splat(0.09), STILL, 9, Paint::Brass, (0.2, 1.0));
    s
}
/// Three by two: the furnace that makes the hot air.
fn boiler() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.09, 0.0), v(1.38, 0.09, 0.86), 0.03, STILL, Paint::Iron, (0.05, 0.8));
    let lying = Transform::from_xyz(-1.15, 0.78, 0.0).with_rotation(Quat::from_rotation_z(-PI / 2.0));
    spun(&mut s, lying, &[(0.0, 0.0), (0.42, 0.02), (0.62, 0.12), (0.66, 0.22), (0.66, 1.90), (0.60, 2.02), (0.40, 2.14), (0.0, 2.18)], 32, Paint::Boiler);
    for x in [-0.85, -0.2, 0.45] {
        hoop(&mut s, v(x, 0.78, 0.0), Quat::from_rotation_z(PI / 2.0), 0.665, 0.040, Paint::Brass);
    }
    for (x, r, high) in [(-0.55, 0.17, 1.0), (0.65, 0.13, 0.66)] {
        spun(&mut s, on(x, 1.36, -0.1), &[(r * 1.4, 0.0), (r, 0.12), (r, high), (r * 1.5, high + 0.06), (r * 1.5, high + 0.13), (r * 0.8, high + 0.10), (0.0, high)], 18, Paint::Copper);
    }
    spun(&mut s, Transform::from_xyz(0.12, 0.78, 0.62).with_rotation(Quat::from_rotation_x(PI / 2.0)), &[(0.30, 0.0), (0.32, 0.08), (0.24, 0.10), (0.22, 0.04), (0.0, 0.04)], 24, Paint::Brass);
    s
}
fn boiler_light() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.12, 0.78, 0.67), v(0.21, 0.21, 0.04), STILL, 12, Paint::Mould, (1.0, 1.0));
    s
}
/// Sacks of coal, one of them open.
fn coal() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(6301));
    for (x, z, high) in [(-0.18, -0.10, 0.44), (0.19, -0.13, 0.40), (0.02, 0.19, 0.32)] {
        s.sheet(26, 12, |u, t| {
            let a = if u >= 1.0 { 0.0 } else { u * TAU };
            let r = 0.20 * (PI * (0.10 + 0.80 * t)).sin().max(0.0).sqrt() * (1.0 + 0.05 * (a * 5.0).sin());
            v(x, high * t, z) + polar(a, r, 0.0)
        }, |_, t, _, n| (Paint::Dust, lit(0.05, 0.7 + 0.3 * t, n)));
        for _ in 0..9 {
            let at = v(x, high, z) + c.direction() * v(0.11, 0.06, 0.11);
            m::boulder(&mut s, &mut c, at, Vec3::splat(0.065), 5, 6, Paint::Tar);
        }
    }
    s
}
/// What is under the deck: planks that bend in to a keel.
const HULL: [Paint; 3] = [Paint::Brass, Paint::Navy, Paint::Timber];
const SHIP: [[Vec2; 2]; 8] = [
    [Vec2::new(-1.2, 4.2), Vec2::new(-1.2, 8.8)],
    [Vec2::new(-0.2, 2.5), Vec2::new(-0.2, 10.5)],
    [Vec2::new(1.8, 1.2), Vec2::new(1.8, 11.8)],
    [Vec2::new(4.8, 0.2), Vec2::new(4.8, 12.8)],
    [Vec2::new(8.6, -0.6), Vec2::new(8.6, 13.6)],
    [Vec2::new(22.4, -0.6), Vec2::new(22.4, 13.6)],
    [Vec2::new(25.4, 0.3), Vec2::new(25.4, 12.7)],
    [Vec2::new(28.12, 1.6), Vec2::new(28.12, 11.4)],
];
/// A rail along the whole ship, but not where one gets off.
fn railing() -> Shape {
    let mut s = Shape::default();
    let corners = outline(&SHIP);
    for (k, from) in corners.iter().enumerate() {
        let to = corners[(k + 1) % corners.len()];
        if from.x > 28.0 && to.x > 28.0 {
            continue;
        }
        let count = ((to - *from).length() / 0.9).ceil();
        for y in [0.24, 0.48] {
            s.rod(*from + Vec3::Y * y, to + Vec3::Y * y, (0.035, 0.035), 7, if y > 0.3 { Paint::Walnut } else { Paint::Brass }, (0.1, 1.0));
        }
        for i in 0..count as usize {
            let at = from.lerp(to, i as f32 / count);
            spun(&mut s, Transform::from_translation(at), &[(0.055, 0.0), (0.040, 0.10), (0.050, 0.24), (0.035, 0.40), (0.060, 0.50), (0.0, 0.54)], 9, Paint::Brass);
        }
    }
    s
}
/// Where the voyage ends: a tower of rock with a landing stage, which is far away until then.
const DOCK: [[Vec2; 2]; 3] = [[Vec2::new(29.88, 3.6), Vec2::new(29.88, 9.4)], [Vec2::new(33.0, 3.0), Vec2::new(33.0, 10.0)], [Vec2::new(36.0, 4.4), Vec2::new(36.0, 8.6)]];

/// Through the storm, at night.
fn airborne() -> Draft {
    let air = Air {
        sun: v(-4.0, 9.0, 4.5),
        sunlight: rgb(0.66, 0.78, 1.0),
        lux: 330.0,
        above: rgb(0.14, 0.18, 0.34),
        around: rgb(0.20, 0.22, 0.36),
        below: rgb(0.08, 0.08, 0.13),
        strength: 82.0,
        smoke: rgb(0.13, 0.15, 0.22),
        exposure: 1.10,
        saturation: 1.12,
        vignette: 0.60,
    };
    let mut around = scenery(vec![rope()]);
    around.fullness = 0.0;
    let engine = |turn: f32, x: f32, y: f32| {
        let one = painted(outrigger()).raised(-0.25).and(propeller(1.25).finish(), Skin::Painted, Transform::from_xyz(-1.18, 0.0, 0.75).with_rotation(Quat::from_rotation_y(-PI / 2.0 + if turn == 0.0 { 0.45 } else { -0.45 })), Some(Motion::Roll(2.2)));
        Placed { turn, ..placed(one, vec2(x, y), 0.0) }
    };
    let bag = painted(envelope(36.0, 3.3)).raised(3.4).moving(Motion::Bob(0.05));
    around.pieces = vec![
        placed(painted(underside(&SHIP, 4.6, 0.0, HULL)), CORNER, 0.0),
        placed(painted(railing()), CORNER, 0.0),
        placed(painted(underside(&DOCK, 7.0, 3.0, [Paint::Moss, Paint::Slate, Paint::Slate])), CORNER, 0.0),
        placed(bag, vec2(13.5, 19.2), 0.0),
        engine(0.0, 6.6, -1.5),
        engine(0.0, 21.4, -1.7),
        Placed { size: 0.92, ..placed(painted(helm()), vec2(-0.1, 10.7), 0.0) },
    ];
    let mut ropes = Shape::default();
    for k in 0..11 {
        let x = 1.6 + 2.4 * k as f32;
        ropes.rod(v(x, 0.4, -12.9), v(x + 0.4, 2.6, -16.8), (0.035, 0.035), 6, Paint::Straw, (0.1, 1.0));
    }
    around.pieces.push(placed(painted(ropes), CORNER, 0.0));
    for (x, y) in [(34.6, 4.4), (34.6, 9.6)] {
        let lamp = painted(m::iron_lantern()).and(m::lamp_light().finish(), Skin::Lamp, HERE, None).shining(v(0.0, 1.3, 0.3), rgb(1.0, 0.70, 0.36), 22_000.0, 4.5);
        around.pieces.push(Placed { size: 1.2, ..placed(lamp, vec2(x, y), 0.0) });
    }
    clouds(&mut around, vec2(16.0, 6.0), 9.0, Paint::Slate);
    let furnace = painted(boiler()).and(boiler_light().finish(), Skin::Ember, HERE, None).shining(v(0.12, 1.0, 1.7), rgb(1.0, 0.50, 0.14), 42_000.0, 5.5);
    around.land = Some(Land {
        gate: Some(super::theme::Gate { model: painted(gangway(2.0, 2.9)), at: vec2(28.05, 6.5), turn: -PI / 2.0, lifted: 1.25, covers: Rect::new(28.0, 5.0, 30.0, 8.0) }),
        ..super::toys::furniture(vec![SHIP.to_vec(), DOCK.to_vec()], vec![((3, 2), furnace)])
    });
    around.drop = 12.0;
    Theme {
        blocks: [painted(coal()), painted(gas()), painted(cargo(1))],
        barriers: bulwarks::gear_block(),
        hammered: painted(strongbox()),
        facing: Facing::Viewer,
        rubble: [rubble(&[8, 15], 0.7), rubble(&[24, 4], 0.4), rubble(&[3, 24], 0.6), rubble(&[15, 4], 0.5), rubble(&[4, 12], 0.5)],
        floor: Ground { shine: 0.75, params: Vec4::new(0.0, 0.03, 0.10, 0.0), ..dry(8, rgb(0.92, 0.80, 0.70)) },
        ground: below(rgb(0.36, 0.44, 0.66), rgb(0.020, 0.030, 0.070), 34.0, true),
        sky: day(&air),
        air,
        drift: Drift::Nothing,
        critters: None,
        scenery: Some(around),
    }
}

// --- The peak ------------------------------------------------------------------------------------

/// Branches as thick as a leg, laid round and round. Everything in it lies lower than its rim.
fn nest(wide: f32, deep: f32, high: f32, seed: u32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    for k in 0..90 {
        let (a, r) = (c.range(0.0, TAU), c.range(0.86, 1.10));
        let (lift, long) = (c.range(0.0, high), c.range(0.35, 0.65));
        let place = |a: f32, r: f32, y: f32| v(a.cos() * wide * r, y, a.sin() * deep * r);
        let path = flow(&[(place(a, r, lift), 0.05), (place(a + long * 0.5, r * 1.02, lift + high * 0.35), 0.06), (place(a + long, r * c.range(0.96, 1.10), lift + high * c.range(0.0, 0.5)), 0.018)], 4);
        s.tube(&path, 6, even, glossy([Paint::Bark, Paint::Dead, Paint::Straw][k % 3]));
    }
    s
}
fn egg(at: Vec3, size: f32, lean: f32) -> Shape {
    let mut s = Shape::default();
    let turn = Quat::from_euler(EulerRot::YXZ, lean * 2.0, 0.0, lean);
    s.sheet(28, 18, |u, t| {
        let p = on_ball(u, t);
        at + turn * (p * v(0.72, 1.0, 0.72) * size * (1.0 - 0.14 * p.y))
    }, |u, t, _, n| (if (u * 41.0).sin() * (t * 33.0 + u * 9.0).cos() > 0.55 { Paint::Navy } else { Paint::Tin }, lit(0.2, 1.0, n)));
    s
}
/// Two by two: those that will be storms one day.
fn clutch() -> Shape {
    let mut s = nest(0.82, 0.78, 0.22, 6401);
    for (x, z, size, lean) in [(-0.26, -0.18, 0.50, 0.2), (0.30, -0.10, 0.46, -0.25), (0.02, 0.32, 0.42, 0.1)] {
        s.add(&egg(v(x, size * 0.9, z), size, lean), HERE);
    }
    s
}
/// A stone with a sign on it that glows.
fn rune_stone(look: usize, high: f32) -> [Shape; 2] {
    let (mut s, mut light) = (Shape::default(), Shape::default());
    s.sheet(28, 14, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let square = 1.0 / a.cos().abs().max(a.sin().abs()).powf(0.7);
        let narrow = if t > 0.94 { (1.0 - t) / 0.06 } else { 1.0 };
        let r = 0.29 * (1.0 - 0.22 * t) * square * narrow * (1.0 + 0.04 * (a * 5.0 + t * 9.0 + look as f32).sin());
        v(a.cos() * r, high * t.min(0.985) + 0.06 * a.cos() * t, a.sin() * r * 0.82)
    }, |_, _, p, n| (if p.y > high * 0.90 { Paint::Snow } else { Paint::Slate }, lit(0.05, 1.0, n)));
    let sign: &[(f32, f32)] = [&[(-0.09, 0.30), (0.05, 0.48), (-0.05, 0.52), (0.09, 0.74)][..], &[(0.0, 0.28), (0.0, 0.74), (0.11, 0.60), (-0.11, 0.44)][..], &[(-0.10, 0.72), (0.10, 0.56), (-0.10, 0.42), (0.10, 0.28)][..]][look % 3];
    let path: Vec<(Vec3, f32)> = sign.iter().map(|(x, y)| (v(*x, y * high, 0.30 - 0.055 * y), 0.022)).collect();
    light.tube(&path, 6, even, |_, _, _, _| (Paint::Mould, 1.0));
    [s, light]
}
fn runes(look: usize, high: f32) -> RawModel {
    let [stone, light] = rune_stone(look, high);
    painted(stone).and(light.finish(), Skin::Neon(1), HERE, None)
}
/// Sticks that it has not used yet.
fn sticks() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(6420));
    for k in 0..15 {
        let (a, y) = (c.range(-0.7, 0.7) + if k % 2 == 0 { 0.0 } else { PI / 2.0 }, 0.05 + 0.030 * k as f32);
        let half = polar(a, c.range(0.30, 0.42), 0.0);
        s.rod(v(0.0, y, 0.0) - half, v(0.0, y + c.range(-0.05, 0.08), 0.0) + half, (c.range(0.030, 0.050), 0.022), 7, [Paint::Bark, Paint::Dead, Paint::Straw][k % 3], (0.1, 1.0));
    }
    s.add(&feather(0.62), Transform::from_xyz(0.10, 0.50, 0.10).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.6, -0.9, 0.0)));
    s
}
/// It stands on its quill.
pub fn feather(long: f32) -> Shape {
    let mut s = Shape::default();
    for back in [false, true] {
        s.sheet(8, 14, |u, t| {
            let side = (if back { 1.0 - u } else { u }) * 2.0 - 1.0;
            let wide = long * 0.15 * (PI * (0.10 + 0.88 * t)).sin().max(0.0).powf(0.6);
            v(side * wide, long * (0.12 + 0.88 * t) - side.abs() * long * 0.06, long * 0.16 * t * t - side.abs() * 0.02)
        }, |_, t, _, n| (if t > 0.80 { Paint::Navy } else if (t * 7.0).fract() < 0.3 { Paint::Tin } else { Paint::ToyBlue }, lit(0.3, 1.0, n)));
    }
    s.tube(&[(v(0.0, 0.0, 0.01), long * 0.018), (v(0.0, long * 0.5, long * 0.05), long * 0.014), (v(0.0, long * 0.98, long * 0.165), 0.0)], 6, even, glossy(Paint::Bone));
    s
}
/// Down in clothes: whatever it has torn out of itself.
fn plucked() -> Shape {
    let mut s = Shape::default();
    m::boulder(&mut s, &mut Chance::new(6431), v(0.0, 0.10, 0.0), v(0.32, 0.17, 0.30), 9, 12, Paint::Slate);
    for (x, z, turn, lean, long) in [(-0.10, 0.02, 0.4, -0.25, 0.80), (0.12, 0.00, -0.5, 0.28, 0.70), (0.0, 0.12, 0.0, 0.05, 0.60)] {
        s.add(&feather(long), Transform::from_xyz(x, 0.12, z).with_rotation(Quat::from_euler(EulerRot::YXZ, turn, -0.12, lean)));
    }
    s
}
/// Half of a ship that has been here too long.
fn wreckage() -> Shape {
    let mut s = Shape::default();
    for k in 0..7 {
        let (x, r) = (-2.4 + 0.8 * k as f32, 1.55 - 0.05 * (k as f32 - 2.0).powi(2));
        let ring: Vec<(Vec3, f32)> = (0..=22).map(|i| PI * (-0.12 + 1.20 * i as f32 / 22.0)).filter(|a| k < 5 || *a < 2.4).map(|a| (v(x, 0.2 + a.sin() * r, a.cos() * r), 0.055)).collect();
        s.tube(&ring, 7, even, glossy(Paint::Brass));
    }
    // What is left of its bag, in tatters.
    for back in [false, true] {
        s.sheet(34, 16, |u, t| {
            let (x, a) = ((if back { 1.0 - u } else { u }) * 3.4 - 2.4, PI * (0.42 + 0.60 * t));
            let torn = if t < 0.10 { 0.18 * (x * 7.0).sin() } else { 0.0 };
            let r = 1.50 - 0.05 * ((x + 2.4) / 0.8 - 2.0).powi(2) - 0.06 * (x * 3.9).sin().abs() + if back { -0.02 } else { 0.0 };
            v(x, 0.2 + (a + torn).sin() * r, (a + torn).cos() * r)
        }, |_, t, _, n| (if (0.44..0.60).contains(&t) { Paint::Crimson } else { Paint::Canvas }, lit(0.15, 0.95, n)));
    }
    s.add(&propeller(0.8), Transform::from_xyz(2.8, 0.35, 0.9).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.5, -1.0, 0.3)));
    s
}
/// A great horn of rock that bends over the peak.
fn horn_of_rock(high: f32, bend: f32) -> Shape {
    let mut s = Shape::default();
    s.sheet(36, 26, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let r = 0.95 * (1.0 - t).powf(0.72) * (1.0 + 0.10 * (a * 3.0 + t * 6.0).sin() + 0.06 * (a * 7.0).cos());
        // It grows out of the cliff, from below the edge.
        v(bend * t * t + a.cos() * r, high * t - 2.6 * (1.0 - t).powi(4), a.sin() * r)
    }, |u, t, _, n| (if n.y > 0.10 + 0.25 * (u * 40.0).sin() && t > 0.35 { Paint::Snow } else { Paint::Slate }, lit(0.05, 1.0, n)));
    s
}
const PEAK: [[Vec2; 2]; 11] = [
    [Vec2::new(-2.0, 4.2), Vec2::new(-2.0, 12.8)],
    [Vec2::new(-0.4, 1.6), Vec2::new(-0.4, 16.6)],
    [Vec2::new(1.6, 0.3), Vec2::new(1.6, 19.6)],
    [Vec2::new(5.0, -1.6), Vec2::new(5.0, 19.8)],
    [Vec2::new(8.4, -1.6), Vec2::new(8.4, 18.9)],
    // Where its nest is.
    [Vec2::new(10.0, -1.6), Vec2::new(10.0, 20.8)],
    [Vec2::new(15.0, -1.6), Vec2::new(15.0, 20.8)],
    [Vec2::new(16.6, -1.6), Vec2::new(16.6, 18.9)],
    [Vec2::new(19.8, -1.6), Vec2::new(19.8, 18.8)],
    [Vec2::new(25.2, 1.8), Vec2::new(25.2, 16.6)],
    [Vec2::new(27.2, 4.4), Vec2::new(27.2, 12.6)],
];

/// Above everything, as the sun goes down.
fn peak() -> Draft {
    let air = Air {
        sun: v(-7.0, 5.6, 2.6),
        sunlight: rgb(1.0, 0.66, 0.40),
        lux: 900.0,
        above: rgb(0.24, 0.30, 0.74),
        around: rgb(0.86, 0.48, 0.46),
        below: rgb(0.34, 0.24, 0.36),
        strength: 118.0,
        smoke: rgb(0.52, 0.38, 0.42),
        exposure: 0.98,
        saturation: 1.18,
        vignette: 0.48,
    };
    let mut around = scenery((0..3).map(|k| m::rock_border(Paint::Slate, k)).collect());
    around.gap = 0.18;
    around.fullness = 0.0;
    around.pieces = vec![
        placed(painted(underside(&PEAK, 9.0, 1.2, [Paint::Snow, Paint::Slate, Paint::Slate])), CORNER, 0.0),
        placed(painted(nest(3.2, 2.1, 0.07, 6440)), vec2(12.5, 8.5), 0.0),
        Placed { size: 1.9, ..placed(painted(clutch()), vec2(12.5, 19.0), 0.0) },
        Placed { size: 0.95, turn: 0.30, ..placed(painted(wreckage()), vec2(3.4, 18.2), 0.0) },
        Placed { turn: 0.1, ..placed(painted(horn_of_rock(4.4, 1.6)), vec2(-1.2, 15.0), 0.0) },
        Placed { turn: PI, ..placed(painted(horn_of_rock(4.8, 1.9)), vec2(26.4, 15.6), 0.0) },
        Placed { size: 0.7, turn: 0.4, ..placed(painted(horn_of_rock(3.2, 1.2)), vec2(-1.4, 1.8), 0.0) },
        Placed { size: 0.7, turn: PI - 0.4, ..placed(painted(horn_of_rock(3.0, 1.2)), vec2(26.6, 1.8), 0.0) },
    ];
    for (k, (x, y)) in [(8.0, 18.2), (17.2, 18.2), (20.4, 17.9), (6.6, -1.1), (18.4, -1.1), (-1.2, 6.4), (26.2, 6.4), (-1.3, 10.4), (26.2, 10.4)].into_iter().enumerate() {
        around.pieces.push(Placed { size: 1.25, ..placed(runes(k, 1.35), vec2(x, y), 0.0) });
    }
    clouds(&mut around, vec2(12.5, 8.0), 0.35, Paint::Petal);
    around.land = Some(super::toys::furniture(vec![PEAK.to_vec()], vec![((2, 2), painted(clutch()))]));
    around.drop = 13.0;
    Theme {
        blocks: [painted(sticks()), painted(cargo(0)), painted(plucked())],
        barriers: bulwarks::storm_stone(),
        hammered: painted(strongbox()),
        facing: Facing::Viewer,
        rubble: [rubble(&[15, 16], 0.4), rubble(&[24, 8], 0.8), rubble(&[8, 10], 0.6), rubble(&[15, 4], 0.5), rubble(&[8, 10], 0.6)],
        floor: Ground { shine: 0.4, ..dry(10, rgb(2.1, 2.0, 2.3)) },
        ground: below(rgb(1.0, 0.62, 0.46), rgb(0.20, 0.14, 0.42), 190.0, false),
        sky: day(&air),
        air,
        drift: Drift::Dust,
        critters: None,
        scenery: Some(around),
    }
}

pub fn first() -> Draft {
    harbor()
}
/// Those after the first one.
pub fn drafts() -> Vec<Draft> {
    vec![airborne(), peak()]
}

// --- Sky Harbor, for everybody against everybody -------------------------------------------------

/// The floor of an island: all tiles that belong together, and a little more. From left to right.
fn island(tiles: &[Pos], size: Vec2) -> Vec<[Vec2; 2]> {
    const LIP: f32 = 0.12;
    let columns = || tiles.iter().map(|p| p.x);
    let (left, right) = (columns().min().unwrap_or(0), columns().max().unwrap_or(0));
    // Where the board ends, it goes on for some way, and is not as straight.
    let bulge = |x: f32| 0.75 + 0.22 * (x * 1.9).sin() + 0.12 * (x * 4.3).cos();
    let mut bands = vec![];
    for x in left..=right {
        let rows = || tiles.iter().filter(|p| p.x == x).map(|p| p.y);
        let (low, high) = (rows().min().unwrap_or(0) as f32, rows().max().unwrap_or(0) as f32 + 1.0);
        let at = |x: f32| [vec2(x, if low == 0.0 { -bulge(x) } else { low - LIP }), vec2(x, if high == size.y { high + bulge(x + 3.0) } else { high + LIP })];
        let x = x as f32;
        if x == 0.0 {
            let [a, b] = at(0.0);
            bands.extend([[a + vec2(-1.3, 1.3), b + vec2(-1.3, -1.3)], [a + vec2(-0.7, 0.4), b + vec2(-0.7, -0.4)]]);
        }
        let is_first = x == left as f32 && left > 0;
        let is_last = x == right as f32 && (right as f32) < size.x - 1.0;
        bands.extend([at(x + if is_first { -LIP } else { 0.04 }), at(x + if is_last { 1.0 + LIP } else { 0.96 })]);
        if x + 1.0 == size.x {
            let [a, b] = at(size.x);
            bands.extend([[a + vec2(0.7, 0.4), b + vec2(0.7, -0.4)], [a + vec2(1.3, 1.3), b + vec2(1.3, -1.3)]]);
        }
    }
    bands
}

/// The tiles of each island.
fn islands(rules: &Rules) -> Vec<Vec<Pos>> {
    let is_ground = |p: Pos| rules.square(p).is_some_and(|s| s.terrain == Terrain::Land);
    let mut left: Vec<Pos> = rules.squares().map(|(p, _)| p).filter(|p| is_ground(*p)).collect();
    let mut islands = vec![];
    while let Some(first) = left.pop() {
        let mut one = vec![first];
        let mut k = 0;
        while k < one.len() {
            let p = one[k];
            for near in [Pos::new(p.x + 1, p.y), Pos::new(p.x - 1, p.y), Pos::new(p.x, p.y + 1), Pos::new(p.x, p.y - 1)] {
                if let Some(i) = left.iter().position(|l| *l == near) {
                    one.push(left.swap_remove(i));
                }
            }
            k += 1;
        }
        islands.push(one);
    }
    islands
}

fn among_the_clouds(rules: &Rules) -> Fitted {
    let size = arenas::size(rules);
    let mut fitted = Fitted::default();
    for (k, tiles) in islands(rules).into_iter().enumerate() {
        let bands = island(&tiles, size);
        let deep = 1.4 + 0.55 * (tiles.len() as f32).sqrt();
        fitted.pieces.push(placed(painted(underside(&bands, deep, 0.4 + 1.7 * k as f32, EARTH)), CORNER, 0.0));
        fitted.decks.push(bands);
    }
    let behind = size.y + 3.6;
    fitted.spots.extend(row(&[thing(1, 2.7), thing(4, 1.7), thing(3, 2.2), thing(0, 1.8).scaled(0.9), thing(5, 1.7).scaled(0.8), thing(2, 2.1)], vec2(-3.5, behind), vec2(size.x + 3.5, behind)));
    for (x, first) in [(-4.4, 3), (size.x + 4.4, 2)] {
        fitted.spots.extend(row(&[thing(first, 2.2), thing(0, 1.8).scaled(0.8), thing(5, 1.7).scaled(0.7)], vec2(x, -1.0), vec2(x, size.y + 0.5)));
    }
    fitted.spots.extend(arenas::aside(size, 9.6, 5.4, &[thing(0, 2.6), thing(4, 2.2), thing(2, 2.9), thing(5, 2.4), thing(3, 2.9), thing(1, 3.2)]));
    for k in 0..CLOUDS.len() {
        let (across, along) = ((k as f32 * 0.333).fract(), (CLOUDS[k].0 + 4.0) / 30.0);
        fitted.spots.push(thing(6 + k, 0.0).at(across * (size.x + 26.0) - 13.0, along * (size.y + 16.0) - 5.0));
    }
    fitted
}

/// Islands high up, with bridges between them.
pub fn arena() -> Draft {
    let [grove, dome, home, mill] = isles();
    let mut stock = vec![
        grove,
        dome,
        home,
        mill,
        painted(balloon([Paint::ToyRed, Paint::Canvas])).raised(1.2).moving(Motion::Circle { radius: 0.5, speed: 0.03 }),
        painted(balloon([Paint::ToyBlue, Paint::ToyYellow])).raised(0.8).moving(Motion::Circle { radius: 0.6, speed: -0.025 }),
    ];
    stock.extend((0..CLOUDS.len()).map(|k| one_cloud(k, 0.0, Paint::Petal).raised(-CLOUDS[k].1)));
    arenas::fitted(harbor(), stock, among_the_clouds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        let [stone, sign] = rune_stone(0, 1.0);
        for (name, shape) in [
            ("cargo", cargo(0)), ("gas", gas()), ("strongbox", strongbox()), ("bridge", rope_bridge()), ("coal", coal()),
            ("stone", stone), ("sign", sign), ("sticks", sticks()), ("feather", feather(0.6)), ("plucked", plucked()),
        ] {
            shape.check_faces(name, 16_000);
        }
        for (name, shape) in [
            ("west", underside(&WEST, 6.0, 0.4, EARTH)), ("hull", underside(&SHIP, 4.6, 0.0, HULL)), ("peak", underside(&PEAK, 9.0, 1.2, EARTH)), ("islet", islet(1, 2.0, 2.6)), ("cloud", cloud(1, 5.0, 0.0, Paint::Petal)),
            ("mill", mill()), ("sails", sails(1.45)), ("observatory", observatory()), ("balloon", balloon([Paint::ToyRed, Paint::Canvas])), ("falls", falls(0.8, 3.4)), ("cottage", cottage()), ("glider", glider()),
            ("gangway", gangway(3.0, 2.8)), ("envelope", envelope(36.0, 3.3)), ("airship", airship()), ("propeller", propeller(1.2)), ("outrigger", outrigger()), ("helm", helm()), ("boiler", boiler()), ("its light", boiler_light()),
            ("railing", railing()), ("nest", nest(3.2, 2.1, 0.07, 1)), ("clutch", clutch()), ("wreckage", wreckage()), ("horn", horn_of_rock(4.4, 1.6)),
        ] {
            shape.check_faces(name, 60_000);
        }
    }
}
