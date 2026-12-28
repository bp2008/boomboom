//! What is only on the levels where the players are on their way together: the ship that has brought them, the cave,
//! and the place where the boss lives. Then how all of it is put around a board that is no rectangle.

use super::{
    Chance,
    land::Relief,
    make,
    models::{STILL, boulder, polar, v},
    scenery::put,
    shape::{Paint, Shape, lit},
    stage::Stage,
    theme::{Model, Placed, Scenery},
};
use crate::settings::Quality;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{Pos, Terrain};
use std::f32::consts::{PI, TAU};

/// What has to be in the picture on a stage that is seen all at once, in tiles from the lower left corner of its board.
pub fn overview(stage: u8) -> Option<Rect> {
    match stage {
        // With all of the ship, and what is around the cave.
        0 => Some(Rect::new(-8.2, -1.6, 28.4, 27.2)),
        2 => Some(Rect::new(-2.4, -1.4, 17.4, 18.6)),
        _ => None,
    }
}

fn round(u: f32) -> f32 {
    if u >= 1.0 { 0.0 } else { u * TAU }
}

// --- The ship ------------------------------------------------------------------------------------

/// Half as wide as its hull, and where its parts begin.
const HULL: f32 = 2.2;
const SKIRT: f32 = 1.05;
const NOSE: f32 = 10.4;
const TIP: f32 = 15.2;
/// It leans back by this much, or there would be little more than its nose to be seen from up here.
const LEANS: f32 = 0.24;
/// The door that the lift goes up to: how far round, from the front to the right, and how high.
const DOOR: f32 = 0.16;
const DOOR_AT: f32 = 7.6;

/// How wide the ship is at this height.
fn hull(y: f32) -> f32 {
    let along = ((y - NOSE) / (TIP - NOSE)).clamp(0.0, 1.0);
    HULL * (1.0 - along.powf(1.85)).max(0.0).powf(0.62)
}
/// A place on it, or `out` from there. Angles go from the front to the right.
fn on_hull(angle: f32, y: f32, out: f32) -> Vec3 {
    let r = hull(y) + out;
    v(r * angle.sin(), y, r * angle.cos())
}
/// How something flat has to be turned to lie on it there.
fn along_hull(angle: f32, y: f32) -> Quat {
    let up = on_hull(angle, y + 0.05, 0.0) - on_hull(angle, y - 0.05, 0.0);
    let tilt = (up.xz().length() * up.xz().dot(v(angle.sin(), 0.0, angle.cos()).xz()).signum()).atan2(up.y);
    Quat::from_rotation_y(angle) * Quat::from_rotation_x(tilt)
}

/// The hull of the lander: white above, bare steel below, with a belt of solar cells, on stubby legs.
pub fn ship() -> Shape {
    let mut s = Shape::default();
    // Every ring of steel is seen, as there is a seam between it and the next.
    let mut profile = vec![(HULL * 0.55, SKIRT + 0.30), (HULL * 0.97, SKIRT + 0.02), (HULL, SKIRT)];
    let rings = 9;
    for k in 0..rings {
        let (from, to) = (SKIRT + (NOSE - SKIRT) * k as f32 / rings as f32, SKIRT + (NOSE - SKIRT) * (k + 1) as f32 / rings as f32);
        profile.extend([(HULL, from + 0.06), (HULL, to - 0.06), (HULL - 0.035, to)]);
    }
    for k in 1..=16 {
        // Closer to each other towards the tip, where it is rounder.
        let y = NOSE + (TIP - NOSE) * (1.0 - (1.0 - k as f32 / 16.0).powf(1.6));
        profile.push((hull(y), y));
    }
    profile.last_mut().expect("just made").0 = 0.0;
    s.turned(&profile, 44, |u, _, p, n| {
        let shade = lit(0.10, 0.95, n) - 0.06 * ((u * 44.0).floor() % 2.0);
        if p.y < SKIRT + 1.05 { (Paint::Chrome, shade * 0.75) } else { (Paint::Hull, shade) }
    });
    // Soot from the landing, higher in some places than in others.
    s.sheet(44, 2, |u, t| on_hull(round(u), SKIRT + 0.04 + t * (0.75 + 0.35 * (round(u) * 5.0).sin() * (round(u) * 3.0).cos()), 0.012), |_, t, _, _| (Paint::Coal, 0.05 + 0.5 * t));
    // The belt of solar cells, below the windows.
    for k in 0..26 {
        for row in 0..2 {
            let (a, y) = ((k as f32 + 0.5) * TAU / 26.0, NOSE - 0.42 - 0.62 * row as f32);
            s.brick(on_hull(a, y, 0.025), v(HULL * PI / 26.0 - 0.018, 0.285, 0.03), 0.012, along_hull(a, y), Paint::Solar, (0.15, 0.85));
        }
    }
    // Two rows of windows, the upper ones smaller.
    for (count, y, half) in [(11, NOSE + 1.05, v(0.16, 0.26, 0.03)), (7, NOSE + 2.25, v(0.12, 0.18, 0.03))] {
        for k in 0..count {
            let a = (k as f32 - (count - 1) as f32 / 2.0) * 0.30;
            s.brick(on_hull(a, y, 0.0), half + v(0.035, 0.035, 0.0), 0.02, along_hull(a, y), Paint::Coal, (0.3, 0.8));
        }
    }
    // The engines for the last metres sit high up, where they blow no dust.
    for k in 0..12 {
        let a = (k as f32 + 0.5) * TAU / 12.0;
        s.ball(on_hull(a, 6.55, 0.0), v(0.17, 0.12, 0.06), along_hull(a, 6.55), 6, Paint::Hollow, (0.0, 0.9));
        s.ball(on_hull(a, 6.25, 0.0), v(0.17, 0.12, 0.06), along_hull(a, 6.25), 6, Paint::Hollow, (0.0, 0.9));
    }
    // And the big ones below.
    for k in 0..3 {
        let at = polar(k as f32 * TAU / 3.0 + 0.5, 0.85, 0.0);
        let mut bell = Shape::default();
        bell.turned(&[(0.40, 0.42), (0.52, 0.42), (0.46, 0.62), (0.30, 1.00), (0.18, 1.30)], 14, |_, _, _, n| (Paint::Coal, lit(0.1, 0.9, n)));
        s.add(&bell, Transform::from_translation(at));
    }
    // Legs that have folded out.
    for k in 0..6 {
        let a = (k as f32 + 0.5) * TAU / 6.0;
        let turn = Quat::from_rotation_y(a);
        let out = |r: f32, y: f32| v(r * a.sin(), y, r * a.cos());
        s.brick(out(HULL + 0.10, 1.65), v(0.34, 0.75, 0.12), 0.04, turn, Paint::Hull, (0.1, 0.85));
        s.rod(out(HULL + 0.12, 1.70), out(HULL + 0.72, 0.12), (0.13, 0.10), 9, Paint::Chrome, (0.0, 0.8));
        s.rod(out(HULL - 0.10, 0.98), out(HULL + 0.66, 0.22), (0.07, 0.07), 7, Paint::Coal, (0.1, 0.9));
        s.turned_foot(out(HULL + 0.74, 0.0));
    }
    // The flag of everybody who lives on Earth: a blue world on white.
    let (a, y) = (-0.62, 8.55);
    s.brick(on_hull(a, y, 0.02), v(0.62, 0.42, 0.025), 0.01, along_hull(a, y), Paint::Coin8, (0.5, 0.9));
    s.brick(on_hull(a, y, 0.035), v(0.57, 0.37, 0.025), 0.01, along_hull(a, y), Paint::Solar, (0.7, 1.0));
    s.ball(on_hull(a, y, 0.055), v(0.24, 0.24, 0.02), along_hull(a, y), 10, Paint::Facet, (0.45, 0.9));
    lift(&mut s);
    s.leaning(LEANS)
}

/// The way down from the door: rails along the hull, and a platform at their end.
fn lift(s: &mut Shape) {
    let turn = Quat::from_rotation_y(DOOR);
    let side = turn * Vec3::X;
    // The doorway, which is dark, in a frame that is not.
    s.brick(on_hull(DOOR, DOOR_AT + 0.55, 0.0), v(0.92, 1.00, 0.10), 0.04, turn, Paint::Chrome, (0.1, 0.9));
    s.brick(on_hull(DOOR, DOOR_AT + 0.55, 0.05), v(0.74, 0.82, 0.08), 0.02, turn, Paint::Hollow, (0.2, 0.9));
    // The arm that holds everything, and what runs over it.
    let far = 0.95;
    for x in [-0.72, 0.72] {
        let from = on_hull(DOOR, DOOR_AT + 1.42, -0.1) + side * x;
        let to = on_hull(DOOR, DOOR_AT + 1.42, far) + side * x;
        s.rod(from, to, (0.075, 0.075), 7, Paint::Yellow, (0.0, 0.85));
        s.rod(on_hull(DOOR, DOOR_AT + 2.1, 0.0) + side * x, to, (0.04, 0.04), 6, Paint::Coal, (0.2, 0.9));
        // The rail, down to the ground, with rungs that hold it to the hull.
        let (top, foot) = (on_hull(DOOR, DOOR_AT + 1.42, 0.32) + side * x, on_hull(DOOR, 0.0, 0.32) + side * x);
        s.rod(top, foot, (0.055, 0.055), 6, Paint::Chrome, (0.0, 0.9));
        for k in 0..6 {
            let y = 1.6 + 1.25 * k as f32;
            s.rod(on_hull(DOOR, y, -0.05) + side * x, on_hull(DOOR, y, 0.34) + side * x, (0.035, 0.035), 5, Paint::Coal, (0.2, 0.9));
        }
        // The cables.
        s.rod(to, on_hull(DOOR, 1.0, far) + side * x, (0.018, 0.018), 5, Paint::Coal, (0.1, 0.9));
    }
    s.rod(on_hull(DOOR, DOOR_AT + 1.42, far) - side * 0.80, on_hull(DOOR, DOOR_AT + 1.42, far) + side * 0.80, (0.085, 0.085), 8, Paint::Yellow, (0.0, 0.85));
    // The platform, with a railing on all sides but the one everybody has left by.
    let base = on_hull(DOOR, 0.0, 0.95);
    let on = |x: f32, y: f32, z: f32| base + turn * v(x, y, z);
    s.brick(on(0.0, 0.09, 0.0), v(0.98, 0.07, 0.66), 0.02, turn, Paint::Coal, (0.2, 1.0));
    s.brick(on(0.0, 0.17, 0.0), v(0.88, 0.02, 0.56), 0.01, turn, Paint::Chrome, (0.0, 0.7));
    for k in 0..7 {
        // Warns of the edge.
        let paint = if k % 2 == 0 { Paint::Yellow } else { Paint::Rubber };
        s.brick(on(-0.84 + 0.28 * k as f32, 0.10, 0.665), v(0.135, 0.055, 0.02), 0.008, turn, paint, (0.2, 0.9));
    }
    for (x, z) in [(-0.92, -0.58), (-0.92, 0.58), (0.92, -0.58), (0.92, 0.58)] {
        s.rod(on(x, 0.14, z), on(x, 1.0, z), (0.035, 0.035), 6, Paint::Yellow, (0.0, 0.9));
    }
    for y in [0.56, 0.98] {
        for x in [-0.92, 0.92] {
            s.rod(on(x, y, -0.58), on(x, y, 0.58), (0.026, 0.026), 5, Paint::Yellow, (0.0, 0.9));
        }
    }
}

/// What shines on the ship: its windows, and what is behind the door.
pub fn ship_light() -> Shape {
    let mut s = Shape::default();
    for (count, y, half) in [(11, NOSE + 1.05, v(0.16, 0.26, 0.03)), (7, NOSE + 2.25, v(0.12, 0.18, 0.03))] {
        for k in 0..count {
            let a = (k as f32 - (count - 1) as f32 / 2.0) * 0.30;
            s.brick(on_hull(a, y, 0.016), half, 0.015, along_hull(a, y), Paint::Mould, (0.5, 1.0));
        }
    }
    let turn = Quat::from_rotation_y(DOOR);
    s.brick(on_hull(DOOR, DOOR_AT + 1.22, 0.14), v(0.60, 0.05, 0.02), 0.01, turn, Paint::Mould, (1.0, 1.0));
    s.brick(on_hull(DOOR, DOOR_AT - 0.36, 0.14), v(0.60, 0.03, 0.02), 0.01, turn, Paint::Mould, (1.0, 1.0));
    s.leaning(LEANS)
}
/// The lights of the lift, red to warn everybody.
pub fn ship_warning() -> Shape {
    let mut s = Shape::default();
    let side = Quat::from_rotation_y(DOOR) * Vec3::X;
    for x in [-0.86, 0.86] {
        s.ball(on_hull(DOOR, DOOR_AT + 1.52, 0.95) + side * x, Vec3::splat(0.075), STILL, 6, Paint::Mould, (1.0, 1.0));
        s.ball(on_hull(DOOR, 1.04, 1.53) + side * x * 1.05, Vec3::splat(0.055), STILL, 6, Paint::Mould, (1.0, 1.0));
    }
    s.ball(v(0.0, TIP, 0.0), Vec3::splat(0.07), STILL, 6, Paint::Mould, (1.0, 1.0));
    s.leaning(LEANS)
}

/// Things that have been unloaded: tanks, and a dish that points at the sky.
pub fn tanks() -> Shape {
    let mut s = Shape::default();
    for (x, z, high) in [(-0.34, 0.0, 0.92), (0.30, -0.12, 0.78), (0.05, 0.42, 0.52)] {
        let r = 0.24;
        s.add(
            &{
                let mut tank = Shape::default();
                tank.turned(&[(0.0, 0.0), (r, 0.02), (r, 0.10), (r * 0.94, 0.12), (r * 0.94, high - 0.22), (r * 0.80, high - 0.10), (r * 0.42, high - 0.02), (0.0, high)], 18, |_, t, _, n| if t < 0.4 { (Paint::Coal, lit(0.1, 0.8, n)) } else { (Paint::Hull, lit(0.05, 0.95, n)) });
                tank.turned(&[(r * 0.955, high * 0.42), (r * 0.965, high * 0.45), (r * 0.965, high * 0.56), (r * 0.955, high * 0.59)], 18, |_, _, _, n| (Paint::Carrot, lit(0.1, 0.8, n)));
                tank
            },
            Transform::from_xyz(x, 0.0, z),
        );
    }
    s
}
pub fn dish() -> Shape {
    let mut s = Shape::default();
    for k in 0..3 {
        s.rod(polar(k as f32 * TAU / 3.0, 0.36, 0.0), v(0.0, 0.62, 0.0), (0.035, 0.028), 6, Paint::Coal, (0.1, 0.9));
    }
    let turn = Quat::from_rotation_z(-0.55) * Quat::from_rotation_x(0.35);
    let at = v(0.0, 0.70, 0.0);
    // Both sides of a shallow bowl.
    for (inside, paint) in [(true, Paint::Hull), (false, Paint::Chrome)] {
        s.sheet(28, 6, |u, t| at + turn * polar(if inside { -round(u) } else { round(u) }, 0.62 * t, 0.26 * t * t - if inside { 0.0 } else { 0.02 }), |_, t, _, _| (paint, 0.45 + 0.5 * t));
    }
    s.rod(at, at + turn * v(0.0, 0.42, 0.0), (0.02, 0.015), 5, Paint::Coal, (0.1, 0.9));
    s.ball(at + turn * v(0.0, 0.44, 0.0), Vec3::splat(0.05), STILL, 6, Paint::Carrot, (0.2, 0.9));
    s
}

/// What the engines have done to the ground, seen from above: 1 where it is all black.
pub fn scorched(at: Vec2) -> f32 {
    let (r, a) = (at.length(), at.y.atan2(at.x));
    let mut c = 0.0;
    // Rays of soot that go out from the middle, each as far as it likes.
    for (k, share) in [(7.0, 0.35), (13.0, 0.30), (29.0, 0.22), (53.0, 0.13)] {
        c += share * (a * k + 2.0 * (a * (k * 0.31).floor() + k).sin()).sin();
    }
    let reach = 0.70 + 0.24 * c;
    let ray = (1.0 - (r / reach).powf(1.7)).clamp(0.0, 1.0);
    // The strongest jet has blown the middle itself clean again.
    let swept = 1.0 - 0.45 * (-(r / 0.13).powi(2)).exp();
    (ray.powf(0.8) * swept * 0.94).clamp(0.0, 1.0)
}

// --- Rock ----------------------------------------------------------------------------------------

/// The way into the mountain: an arch with nothing but darkness behind it. Its sill is at the origin, and what leads
/// there comes from the viewer's side.
pub fn mouth() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1200));
    // Darkness first, deep in there.
    s.sheet(16, 8, |u, t| {
        let a = PI * (1.0 - u);
        v(1.75 * a.cos() * (1.0 - 0.25 * t), 2.35 * a.sin() * (1.0 - 0.35 * t), 0.15 - 2.6 * t)
    }, |_, t, _, _| (Paint::Hollow, 0.9 * (1.0 - t).powi(3)));
    s.flat(&[v(-1.8, 0.012, 0.6), v(1.8, 0.012, 0.6), v(1.4, 0.012, -2.5), v(-1.4, 0.012, -2.5)], Paint::Hollow, 0.55);
    // Stones around it, one leaning on the other.
    for k in 0..=12 {
        let a = PI * k as f32 / 12.0;
        let at = v(-2.02 * a.cos(), 2.55 * a.sin(), 0.02 - 0.32 * a.sin());
        let size = c.range(0.40, 0.58);
        boulder(&mut s, &mut c, at, v(size, size * 0.95, size * 0.9), 12, 7, if k % 3 == 1 { Paint::Plum } else { Paint::Coal });
    }
    // Teeth of stone hang from it.
    for (x, long) in [(-0.95, 0.55), (-0.45, 0.80), (0.25, 0.62), (0.80, 0.85)] {
        let y = 2.40 * (1.0f32 - (x / 1.95f32).powi(2)).sqrt();
        s.crystal(v(x, y, -0.10), v(x * 0.98, y - long, 0.02), 0.14, Paint::Coal, (0.0, 0.7));
    }
    // The mountain that it leads into.
    for (x, y, z, wide, high, deep) in [
        (-3.6, 0.6, -1.1, 1.7, 1.7, 1.6), (3.5, 0.6, -1.0, 1.6, 1.9, 1.6), (-2.4, 1.9, -1.9, 1.8, 1.9, 1.6), (2.3, 2.0, -2.0, 1.8, 2.1, 1.6), (0.0, 2.9, -2.1, 2.1, 1.5, 1.6),
        (-5.3, 0.3, -1.6, 1.5, 1.0, 1.4), (5.1, 0.3, -1.6, 1.5, 1.1, 1.4), (-1.2, 3.3, -3.4, 2.1, 1.9, 1.6), (1.6, 3.2, -3.5, 2.2, 2.2, 1.6),
    ] {
        boulder(&mut s, &mut c, v(x, y, z), v(wide, high, deep), 20, 11, if x > 1.0 { Paint::Coal } else { Paint::Plum });
    }
    s
}
/// Low rocks left and right of what leads to the mouth, for as many tiles as that is long.
pub fn jaws() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1210));
    for side in [-1.0, 1.0] {
        for k in 0..5 {
            let z = 0.25 + 0.42 * k as f32;
            let size = 0.46 - 0.05 * k as f32;
            boulder(&mut s, &mut c, v(side * (1.62 + size * 0.75), size * 0.45, z), v(size, size * 1.25, size * 0.9), 12, 7, if k % 2 == 0 { Paint::Coal } else { Paint::Plum });
        }
    }
    s
}
/// Crystals beside the arch, and then something that glows in the dark behind it.
pub fn mouth_crystals() -> Shape {
    let mut s = Shape::default();
    for (x, z, high, lean) in [(-2.75, 0.75, 1.15, -0.35), (-2.45, 0.95, 0.70, 0.10), (-3.05, 0.70, 0.65, -0.55), (2.80, 0.75, 1.25, 0.40), (2.50, 0.95, 0.65, -0.05), (3.12, 0.72, 0.60, 0.60)] {
        s.crystal(v(x, 0.0, z), v(x + lean * high, high, z + 0.15), 0.16, Paint::Beryl, (0.1, 0.95));
    }
    s
}
pub fn mouth_light() -> Shape {
    let mut s = Shape::default();
    for (x, y, z) in [(-0.9, 0.16, -1.7), (0.7, 0.22, -2.0), (0.1, 0.10, -1.3)] {
        s.ball(v(x, y, z), v(0.10, 0.13, 0.10), STILL, 6, Paint::Mould, (0.3, 1.0));
    }
    s
}

/// One tile of the wall of the cave, higher and higher the further away from the board, which is where -z is.
pub fn wall(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1230 + look as u32 * 5));
    for (z, high, wide, paint) in [(0.12, 0.42, 0.34, Paint::Plum), (0.60, 1.10, 0.55, Paint::Coal), (1.20, 1.95, 0.68, Paint::Plum), (2.0, 2.7, 0.80, Paint::Coal)] {
        let x = c.range(-0.12, 0.12);
        let tall = high * c.range(0.85, 1.18);
        boulder(&mut s, &mut c, v(x, tall * 0.42, z), v(wide, tall * 0.62, 0.52), 13, 7, paint);
    }
    // A step of stone here and there.
    if look % 2 == 0 {
        s.crystal(v(-0.30, 0.0, 0.05), v(-0.36, 0.85, 0.24), 0.13, Paint::Coal, (0.0, 0.75));
        s.crystal(v(-0.12, 0.0, 0.02), v(-0.10, 0.55, 0.14), 0.10, Paint::Coal, (0.0, 0.75));
    }
    s
}
pub fn has_crystals(look: usize) -> bool {
    look % 3 == 0
}
/// What grows on it: crystals on every third, see [`has_crystals`], and else something that glows.
pub fn wall_light(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1260 + look as u32 * 3));
    if has_crystals(look) {
        for (x, long, lean) in [(0.10, 0.62, 0.16), (0.26, 0.42, 0.34), (-0.04, 0.36, -0.12)] {
            s.crystal(v(x, 0.55, 0.40), v(x + lean, 0.60 + long, 0.10), 0.085, Paint::Beryl, (0.1, 0.9));
        }
    } else {
        for _ in 0..4 {
            let at = v(c.range(-0.4, 0.4), c.range(0.35, 1.0), c.range(-0.06, 0.02));
            s.ball(at, v(0.055, 0.035, 0.05), STILL, 5, Paint::Mould, (0.2, 0.8));
        }
    }
    s
}

/// The low edge of the cave on the viewer's side, which must hide nothing.
pub fn rim(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1290 + look as u32 * 5));
    for k in 0..3 {
        let x = -0.33 + 0.33 * k as f32;
        let size = c.range(0.19, 0.27);
        let z = c.range(0.02, 0.08);
        boulder(&mut s, &mut c, v(x, size * 0.4, z), v(size, size * 0.9, size * 0.8), 10, 6, if (k + look) % 2 == 0 { Paint::Plum } else { Paint::Coal });
    }
    s
}

/// A big piece of the mountain.
pub fn crag(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1320 + look as u32 * 7));
    let paint = |k: usize| if (k + look) % 2 == 0 { Paint::Coal } else { Paint::Plum };
    boulder(&mut s, &mut c, v(0.0, 0.55, 0.0), v(0.85, 1.05, 0.80), 18, 10, paint(0));
    for k in 0..3 {
        let (a, size) = (c.range(0.0, TAU), c.range(0.32, 0.55));
        boulder(&mut s, &mut c, polar(a, 0.70, size * 0.5), v(size, size * 1.2, size), 12, 7, paint(k + 1));
    }
    s
}

// --- On the floor of the cave --------------------------------------------------------------------

/// What can be broken in the cave: mushrooms, needles of stone, and what crystals grow on.
pub fn cave_growth(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1350 + look as u32));
    match look {
        0 => {
            for (x, z, high, wide) in CAPS {
                s.tube(&[(v(x * 0.8, 0.0, z * 0.8), 0.10 * wide / 0.3), (v(x * 0.9, high * 0.5, z * 0.9), 0.06 * wide / 0.3), (v(x, high, z), 0.075 * wide / 0.3)], 9, |_, _| 1.0, |_, _, _, n| (Paint::Mould, lit(0.0, 0.7, n)));
                let mut cap = Shape::default();
                cap.turned(&[(0.0, -0.02), (wide * 0.55, 0.0), (wide, -0.05), (wide * 1.02, 0.02), (wide * 0.86, 0.12), (wide * 0.52, 0.21), (0.0, 0.25)], 22, |_, t, _, n| if t < 0.4 { (Paint::Mould, 0.25) } else { (Paint::LeafTeal, lit(0.0, 0.75, n)) });
                s.add(&cap, Transform::from_xyz(x, high, z).with_rotation(Quat::from_rotation_x(0.22) * Quat::from_rotation_z(-x * 0.7)));
            }
            boulder(&mut s, &mut c, v(0.0, 0.02, 0.0), v(0.36, 0.09, 0.34), 12, 6, Paint::Plum);
        }
        1 => {
            boulder(&mut s, &mut c, v(0.0, 0.06, 0.0), v(0.43, 0.18, 0.41), 14, 7, Paint::Coal);
            for (x, z, high, r) in [(0.02, -0.08, 0.92, 0.19), (-0.24, 0.02, 0.58, 0.14), (0.25, 0.02, 0.66, 0.15), (0.06, 0.24, 0.42, 0.12), (-0.18, 0.26, 0.28, 0.09)] {
                let path: Vec<(Vec3, f32)> = (0..=9).map(|k| k as f32 / 9.0).map(|t| (v(x, high * t, z), r * (1.0 - t).powf(0.75) * (1.0 + 0.10 * (t * 26.0).sin()))).collect();
                s.tube(&path, 11, |a, _| 1.0 + 0.06 * (a * 4.0).sin(), |_, t, _, n| (Paint::Plum, lit(0.05, 0.75, n) + 0.25 * t));
            }
        }
        _ => {
            boulder(&mut s, &mut c, v(0.0, 0.05, 0.0), v(0.42, 0.17, 0.40), 14, 7, Paint::Coal);
        }
    }
    s
}
const CAPS: [(f32, f32, f32, f32); 4] = [(0.03, -0.10, 0.52, 0.33), (-0.25, 0.10, 0.30, 0.20), (0.26, 0.12, 0.34, 0.21), (0.02, 0.29, 0.16, 0.14)];

/// The crystals themselves. Large ones the color of honey, and green ones around them.
pub fn cave_crystals() -> Shape {
    let mut s = Shape::default();
    for (x, z, high, wide, lean) in [(0.04, -0.12, 0.74, 0.19, 0.10), (-0.24, 0.0, 0.50, 0.15, 0.45), (0.27, 0.04, 0.54, 0.15, 0.42), (0.0, 0.25, 0.36, 0.12, 0.5)] {
        let from = v(x * 0.8, 0.02, z * 0.8);
        s.crystal(from, from + v(x, 0.0, z).normalize_or(Vec3::Z) * lean * high + Vec3::Y * high, wide, Paint::Amber, (0.05, 0.95));
    }
    for k in 0..4 {
        let from = polar(k as f32 * TAU / 4.0 + 0.7, 0.38, 0.04);
        s.crystal(from, from * v(1.15, 1.0, 1.15) + Vec3::Y * 0.13, 0.03, Paint::Beryl, (0.3, 1.0));
    }
    s
}

/// What glows on the other two.
pub fn cave_growth_light(look: usize) -> Shape {
    let mut s = Shape::default();
    match look {
        0 => {
            // Spots on the caps.
            for (x, z, high, wide) in CAPS {
                for k in 0..5 {
                    let a = k as f32 * TAU / 5.0 + x * 9.0;
                    let r = wide * if k % 2 == 0 { 0.72 } else { 0.42 };
                    s.ball(v(x + r * a.cos(), high + 0.17 + 0.05 * (1.0 - r / wide), z + r * a.sin()), Vec3::splat(wide * 0.10), STILL, 5, Paint::Mould, (0.4, 1.0));
                }
            }
        }
        _ => {
            // Drops on their tips.
            for (x, z, high) in [(0.02, -0.08, 0.92), (-0.24, 0.02, 0.58), (0.25, 0.02, 0.66), (0.06, 0.24, 0.42)] {
                s.ball(v(x, high - 0.02, z), v(0.032, 0.045, 0.032), STILL, 5, Paint::Mould, (0.6, 1.0));
            }
        }
    }
    s
}



/// Pebbles and slime on one tile.
pub fn litter(look: usize, light: bool) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1400 + look as u32 + if light { 10 } else { 0 }));
    for _ in 0..if light { 9 } else { 5 } {
        let size = c.range(0.016, 0.048);
        let at = v(c.range(-0.45, 0.45), size * 0.3, c.range(-0.45, 0.45));
        boulder(&mut s, &mut c, at, v(size, size * 0.7, size), 6, 4, if light { Paint::Plum } else { Paint::Coal });
    }
    for _ in 0..if light { 5 } else { 2 } {
        let at = v(c.range(-0.44, 0.44), 0.0, c.range(-0.44, 0.44));
        for _ in 0..4 {
            let along = v(c.range(-0.7, 0.7), 1.0, c.range(-0.7, 0.7)) * c.range(0.03, 0.06);
            s.leaf(at, along, 0.02, (Vec3::Y * 2.0 + along).normalize(), Paint::LeafTeal, (0.0, if light { 0.6 } else { 0.4 }));
        }
    }
    s
}

/// A lamp that has grown: a cluster of crystals as high as a man.
pub fn geode() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1420));
    for (x, z, size) in [(0.0, 0.0, 0.34), (-0.26, 0.10, 0.22), (0.27, 0.08, 0.24)] {
        boulder(&mut s, &mut c, v(x, size * 0.3, z), v(size, size * 0.8, size), 12, 7, Paint::Coal);
    }
    s
}
pub fn geode_crystals() -> Shape {
    let mut s = Shape::default();
    for (x, z, high, r, lean) in [(0.0, -0.02, 1.05, 0.13, 0.05), (-0.16, 0.06, 0.74, 0.10, -0.35), (0.17, 0.05, 0.82, 0.10, 0.32), (0.04, 0.17, 0.52, 0.08, 0.12), (-0.28, 0.12, 0.40, 0.06, -0.6), (0.30, 0.12, 0.42, 0.06, 0.55)] {
        s.crystal(v(x, 0.1, z), v(x + lean * high, high, z + 0.12 * high), r, Paint::Beryl, (0.2, 1.0));
    }
    s
}

// --- Where the boss lives ------------------------------------------------------------------------

/// What can be broken there: what is left of its meals, a pod with somebody in it, and more bones.
pub fn lair_growth(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1440 + look as u32));
    match look {
        0 => {
            for k in 0..9 {
                let a = c.range(0.0, TAU);
                let (from, up) = (polar(a, c.range(0.05, 0.28), 0.06 + 0.045 * k as f32), c.range(-0.05, 0.12));
                let along = polar(c.range(0.0, TAU), c.range(0.18, 0.34), up);
                let r = c.range(0.030, 0.045);
                s.tube(&[(from - along, 0.0), (from - along, r * 1.8), (from - along * 0.8, r), (from + along * 0.8, r), (from + along, r * 1.8), (from + along * 1.05, 0.0)], 8, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.0, 0.85, n)));
            }
            skull(&mut s, v(0.04, 0.50, 0.06), 0.24);
        }
        1 => {
            // Resin that has run down over something.
            s.sheet(
                30,
                14,
                |u, t| {
                    let a = round(u);
                    let folds = 0.07 * (a * 6.0 + 1.5 * (t * 5.0).sin()).sin() * (1.0 - t);
                    polar(a, (0.42 - 0.12 * t) * (1.0 - t.powi(5)).sqrt() * (1.0 + folds), 0.86 * t)
                },
                |u, t, _, n| (Paint::Leather, lit(0.0, 0.8, n) - 0.25 * ((u * TAU * 6.0 + 1.5 * (t * 5.0).sin()).sin() < -0.5) as u8 as f32),
            );
            for k in 0..6 {
                let a = k as f32 * TAU / 6.0 + 0.3;
                s.tube(&[(polar(a, 0.30, 0.42), 0.05), (polar(a, 0.44, 0.14), 0.045), (polar(a, 0.49, 0.0), 0.065)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Leather, lit(0.0, 0.7, n)));
            }
        }
        _ => {
            skull(&mut s, v(-0.02, 0.26, 0.02), 0.40);
            for (x, z, turn) in [(-0.32, 0.22, 0.6), (0.33, 0.20, -0.5)] {
                let along = polar(turn, 0.20, 0.0);
                s.rod(v(x, 0.05, z) - along, v(x, 0.05, z) + along, (0.040, 0.034), 7, Paint::Bone, (0.0, 0.8));
            }
        }
    }
    s
}
/// Of something with a long face and four eyes.
fn skull(s: &mut Shape, at: Vec3, size: f32) {
    let on = |x: f32, y: f32, z: f32| at + v(x, y, z) * size;
    s.ball(on(0.0, 0.25, -0.25), v(0.62, 0.55, 0.68) * size, STILL, 10, Paint::Bone, (0.0, 0.95));
    s.tube(&[(on(0.0, 0.10, 0.10), 0.42 * size), (on(0.0, -0.10, 0.62), 0.30 * size), (on(0.0, -0.20, 0.90), 0.20 * size), (on(0.0, -0.22, 0.95), 0.0)], 12, |a, _| 1.0 + 0.15 * (2.0 * a).cos(), |_, _, _, n| (Paint::Bone, lit(0.0, 0.9, n)));
    for side in [-1.0, 1.0] {
        s.ball(on(side * 0.30, 0.30, 0.30), v(0.15, 0.14, 0.12) * size, STILL, 7, Paint::Hollow, (0.0, 0.5));
        s.ball(on(side * 0.22, 0.06, 0.50), v(0.09, 0.08, 0.08) * size, STILL, 6, Paint::Hollow, (0.0, 0.5));
        s.tube(&[(on(side * 0.45, 0.45, -0.3), 0.14 * size), (on(side * 0.95, 0.75, -0.4), 0.10 * size), (on(side * 1.10, 1.15, -0.2), 0.0)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.0, 0.8, n)));
        for k in 0..3 {
            s.crystal(on(side * 0.16, -0.28, 0.55 + 0.13 * k as f32), on(side * 0.17, -0.55, 0.58 + 0.13 * k as f32), 0.05 * size, Paint::Fang, (0.1, 0.9));
        }
    }
}
pub fn lair_growth_light(look: usize) -> Shape {
    let mut s = Shape::default();
    if look == 1 {
        // It is warm in there.
        for k in 0..6 {
            let path: Vec<(Vec3, f32)> = (0..=7).map(|i| i as f32 / 7.0).map(|t| (polar(k as f32 * TAU / 6.0, 0.385 - 0.13 * t, 0.16 + 0.50 * t), 0.026 * (1.0 - (2.0 * t - 1.0).powi(4)))).collect();
            s.tube(&path, 6, |_, _| 1.0, |_, _, _, _| (Paint::Mould, 0.9));
        }
    } else {
        for (x, z) in [(0.36, -0.20), (-0.38, -0.10), (0.02, 0.40)] {
            s.ball(v(x, 0.02, z), v(0.055, 0.035, 0.05), STILL, 5, Paint::Mould, (0.4, 1.0));
        }
    }
    s
}

/// One of the ribs that hold up the roof of the lair. It bends over the board from the left; `scale.x = -1` would turn
/// it inside out, so there is one for each side.
pub fn great_rib(side: f32) -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=16)
        .map(|k| k as f32 / 16.0)
        .map(|t| (v(side * (0.95 * (t * 2.7).sin() - 1.35 * t.powi(3)), 4.6 * (t * 1.62).sin(), -0.75 * t), 0.36 * (1.0 - 0.80 * t) * (1.0 + 0.05 * (t * 50.0).sin())))
        .chain([(v(side * -1.12, 4.55, -0.80), 0.0)])
        .collect();
    s.tube(&path, 12, |a, _| 1.0 + 0.12 * (2.0 * a).cos(), |_, t, _, n| (Paint::Bone, lit(0.0, 0.62 + 0.2 * t, n)));
    let mut c = Chance::new(1470);
    for _ in 0..3 {
        let at = v(c.range(-0.4, 0.4), 0.08, c.range(-0.2, 0.4));
        let size = c.range(0.25, 0.4);
        boulder(&mut s, &mut c, at, v(size, size * 0.7, size), 11, 6, Paint::Coal);
    }
    s
}

/// A pool of something that nobody should step into. As wide as a tile, so usually made larger.
pub fn pool_edge() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1480));
    for k in 0..15 {
        let a = k as f32 * TAU / 15.0;
        let (size, r) = (c.range(0.06, 0.11), c.range(0.48, 0.53));
        boulder(&mut s, &mut c, polar(a, r, size * 0.2), v(size, size * 0.6, size), 9, 5, if k % 3 == 0 { Paint::Plum } else { Paint::Coal });
    }
    s
}
pub fn pool_light() -> Shape {
    let mut s = Shape::default();
    s.sheet(26, 3, |u, t| polar(-round(u), 0.50 * t, 0.018), |_, t, _, _| (Paint::Mould, 1.0 - 0.6 * t));
    for (x, z, r) in [(0.12, 0.08, 0.05), (-0.17, -0.10, 0.07), (0.02, -0.24, 0.035)] {
        s.ball(v(x, 0.02, z), Vec3::splat(r), STILL, 7, Paint::Mould, (0.6, 1.0));
    }
    s
}

// --- Putting it there ----------------------------------------------------------------------------

/// The floor below all of the board, and a little more, in one mesh for each rectangle of it.
pub fn floors(stage: &Stage, areas: &[Rect], gap: f32) -> Vec<Mesh> {
    let corner = stage.half();
    areas
        .iter()
        .map(|area| {
            let half = area.half_size() + gap;
            make::ground_at(Vec2::new(area.center().x - corner.x, corner.y - area.center().y), half, 4.0)
        })
        .collect()
}

/// Everything around a board of any shape: what [`super::scenery::surround`] does for the others.
pub fn surround(commands: &mut Commands, stage: &mut Stage, root: Entity, s: &Scenery, pieces: &[Placed<&Model>], relief: Option<&Relief>, seed: u32, quality: Quality) {
    let mut chance = Chance::new(seed);
    let c = &mut chance;
    let (width, height) = stage.size();
    let gap = s.gap;

    // --- What there is only once ---
    let mut taken: Vec<(Vec3, f32)> = vec![];
    for Placed { model, at, turn, size, clear, .. } in pieces {
        let place = stage.place(*at);
        put(commands, root, model, Transform::from_translation(place).with_rotation(Quat::from_rotation_y(*turn)).with_scale(Vec3::splat(*size)), true, true);
        taken.push((place, *clear));
    }
    let is_taken = |at: Vec3, more: f32| taken.iter().any(|(t, r)| (*t - at).xz().length() < r + more);

    // --- The edge, and lamps behind it ---
    let mut lamps = vec![];
    for x in 0..width {
        for y in 0..height {
            let pos = Pos::new(x, y);
            if !stage.is_part(pos) || matches!(stage.terrain(pos), Terrain::Deep | Terrain::Bridge) || s.border.is_empty() {
                continue;
            }
            // To the viewer, away from them, and to both sides. The pieces look outwards along z.
            for (dx, dy, turn) in [(0, -1, 0.0), (0, 1, PI), (1, 0, PI / 2.0), (-1, 0, -PI / 2.0)] {
                if stage.is_part(Pos::new(x + dx, y + dy)) {
                    continue;
                }
                let out = Vec3::new(dx as f32, 0.0, -dy as f32);
                let edge = stage.middle(pos) + out * (0.5 + gap);
                let k = (x + 2 * y) as usize;
                if pieces.iter().any(|p| p.opens.is_some_and(|o| o.contains(Vec2::new(x as f32 + 0.5, y as f32 + 0.5) + Vec2::new(dx as f32, dy as f32) * 0.8))) {
                    continue;
                }
                let kinds = if dy == 1 && !s.wall.is_empty() { &s.wall } else { &s.border };
                // A little longer than a tile, so that they meet at the corners.
                let place = Transform::from_translation(edge).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::new(1.0 + gap * 0.3, 1.0, 1.0));
                put(commands, root, &kinds[k % kinds.len()], place, true, true);
                let is_lit = if dx == 0 { x % 6 == if dy == 1 { 3 } else { 0 } } else { y % 6 == 3 };
                let at = edge + out * if dy == 1 && !s.wall.is_empty() { 0.10 } else { 0.55 };
                if is_lit && !is_taken(at, 0.3) && !lamps.iter().any(|l: &Vec3| l.distance(at) < 3.0) {
                    lamps.push(at);
                }
            }
        }
    }
    if let Some(lamp) = &s.lamp {
        for at in &lamps {
            put(commands, root, &lamp.model, Transform::from_translation(*at), true, true);
        }
        stage.torches = lamps.iter().map(|at| *at + Vec3::Y * lamp.at).collect();
    }

    // --- On the board. Not under snow, and not where the ship has burnt it away. ---
    if quality == Quality::High && !s.carpet[0].is_empty() && !stage.mood.weather.is_snowy() {
        for tile in 0..(width * height) as usize {
            let pos = Pos::new(tile as i32 / height, tile as i32 % height);
            if !stage.is_part(pos) || stage.terrain(pos) != Terrain::Land || pieces.iter().any(|p| p.opens.is_some_and(|o| o.contains(Vec2::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5)))) {
                continue;
            }
            let kinds = &s.carpet[(pos.x + pos.y).rem_euclid(2) as usize];
            let turn = Quat::from_rotation_y((c.unit() * 4.0).floor() * PI / 2.0);
            let model = &kinds[(c.unit() * kinds.len() as f32) as usize];
            let grass = put(commands, root, model, Transform::from_translation(stage.middle(pos)).with_rotation(turn), false, false);
            commands.entity(grass).insert(NotShadowCaster);
            stage.carpet.insert(tile, grass);
        }
    }

    // --- Further out ---
    let total: f32 = s.props.iter().map(|p| p.share).sum();
    let reach = stage.half() + Vec2::new(13.0, 7.0);
    let step = 0.98;
    let (nx, nz) = ((reach.x / step) as i32, (reach.y / step) as i32);
    for i in -nx..=nx {
        for k in -nz..=nz {
            let at = Vec3::new(i as f32 + c.range(-0.32, 0.32), 0.0, k as f32 + c.range(-0.32, 0.32)) * step;
            let (mut pick, wanted, turn, size) = (c.unit() * total, c.unit() < s.fullness, c.range(0.0, TAU), c.range(0.85, 1.15));
            let Some(prop) = s.props.iter().find(|p| {
                pick -= p.share;
                pick <= 0.0
            }) else {
                continue;
            };
            let room = prop.wide + 0.12 + gap;
            // Nothing on the board, and nothing high right in front of it.
            let spot = Vec2::new(at.x + stage.half().x, stage.half().y - at.z);
            let near = |up: f32| {
                let (from, to) = ((spot - room).floor().as_ivec2(), (spot + Vec2::new(room, room + up)).floor().as_ivec2());
                (from.x..=to.x).any(|x| (from.y..=to.y).any(|y| stage.is_part(Pos::new(x, y))))
            };
            let behind = if s.wall.is_empty() { 0.0 } else { 2.1 };
            let on_wall = behind > 0.0 && (0..=2).any(|k| stage.is_part(Pos::new(spot.x.floor() as i32, (spot.y - k as f32).floor() as i32)));
            if !wanted || near(prop.high * 0.72) || on_wall || is_taken(at, prop.wide * 0.8) || lamps.iter().any(|l| (*l - at).xz().length() < 0.35 + prop.wide) {
                continue;
            }
            // Nothing grows in the water, or right beside it.
            let high = relief.map_or(0.0, |r| r.height(spot));
            if relief.is_some_and(|r| [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().any(|d| r.height(spot + *d * prop.wide) < -0.06)) {
                continue;
            }
            let turn = if prop.high < 1.6 && prop.wide > 0.39 && prop.wide < 0.5 { (turn - PI) * 0.25 } else { turn };
            let place = Transform::from_translation(at + Vec3::Y * (high - if relief.is_some() { 0.02 } else { s.drop })).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size));
            put(commands, root, &prop.model, place, true, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..4 {
            for (name, shape) in [("wall", wall(look)), ("on it", wall_light(look)), ("rim", rim(look)), ("crag", crag(look)), ("litter", litter(look, look % 2 == 0))] {
                shape.check(name);
            }
        }
        for look in 0..3 {
            for (name, shape) in [
                ("cave", cave_growth(look)),
                ("its light", cave_growth_light(look.min(1))),
               
               
                ("lair", lair_growth(look)),
                ("its warmth", lair_growth_light(look)),
            ] {
                shape.check(name);
            }
        }
        ship().check_faces("ship", 16_000);
        for (name, shape) in [
            ("windows", ship_light()),
            ("warning", ship_warning()),
            ("tanks", tanks()),
            ("dish", dish()),
            ("mouth", mouth()),
            ("jaws", jaws()),
            ("crystals", mouth_crystals()),
            ("what is behind them", mouth_light()),
            ("those of the cave", cave_crystals()),
            ("geode", geode()),
            ("its crystals", geode_crystals()),
            ("left rib", great_rib(1.0)),
            ("right rib", great_rib(-1.0)),
            ("pool", pool_edge()),
            ("what is in it", pool_light()),
        ] {
            shape.check(name);
        }
    }

    #[test]
    fn soot_is_around_the_ship_and_ends_somewhere() {
        for k in 0..64 {
            let a = Vec2::from_angle(k as f32 * TAU / 64.0);
            assert!(scorched(a * 0.2) > 0.4, "{k}");
            assert_eq!(scorched(a), 0.0, "{k}");
        }
    }
}
