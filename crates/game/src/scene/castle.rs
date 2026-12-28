//! The castle that a dragon has taken: the yard before its drawbridge, the caves below it, and the place in the fire
//! where the dragon itself is.

use super::{
    arenas::{self, row, thing},
    bulwarks,
    Chance,
    models::{STILL, boulder, pebbles, polar, v},
    shape::{Paint, Shape, lit},
    theme::{Air, Draft, Drift, Facing, Fitted, Gate, Ground, HERE, Lamp, Land, Motion, Placed, RawModel, Skin, Theme, day, dry, painted, placed, prop, rgb, rubble, scenery},
};
use bevy::prelude::*;
use boomboom_rules::World as Rules;
use std::f32::consts::{PI, TAU};

/// The yard with the castle behind it, and the last stage with its dragon.
pub fn overview(stage: u8) -> Option<Rect> {
    match stage {
        0 => Some(Rect::new(-2.4, -1.8, 27.4, 23.4)),
        1 => None,
        _ => Some(Rect::new(-3.4, -2.0, 26.4, 21.4)),
    }
}

fn round(u: f32) -> f32 {
    if u >= 1.0 { 0.0 } else { u * TAU }
}

// --- Masonry -------------------------------------------------------------------------------------

/// A wall from one side to the other, whose stones can be seen. `half` is that of its box, which stands on the ground.
fn wall(s: &mut Shape, c: &mut Chance, at: Vec3, half: Vec3, turn: Quat) {
    let rows = (half.y * 2.0 / 0.42).round().max(1.0) as i32;
    let high = half.y * 2.0 / rows as f32;
    s.cuboid(at + Vec3::Y * half.y, half - v(0.03, 0.0, 0.03), turn, Paint::Coal, (0.1, 0.5));
    for row in 0..rows {
        let mut x = -half.x - if row % 2 == 0 { 0.0 } else { 0.32 };
        while x < half.x - 0.02 {
            let wide = c.range(0.55, 0.85);
            let (from, to) = (x.max(-half.x), (x + wide).min(half.x));
            if to - from > 0.05 {
                let shade = c.range(0.45, 0.92);
                let middle = turn * v((from + to) / 2.0, (row as f32 + 0.5) * high, 0.0);
                s.brick(at + middle, v((to - from) / 2.0 - 0.012, high / 2.0 - 0.012, half.z + c.range(-0.015, 0.02)), 0.03, turn, Paint::Rampart, (shade - 0.42, shade));
            }
            x += wide;
        }
    }
}
/// The teeth on top of it.
fn battlements(s: &mut Shape, at: Vec3, half: f32, deep: f32, turn: Quat) {
    let count = (half * 2.0 / 0.78).round().max(1.0) as i32;
    for k in 0..count {
        let x = (k as f32 + 0.5) / count as f32 * 2.0 * half - half;
        s.brick(at + turn * v(x, 0.22, deep), v(0.24, 0.24, 0.13), 0.03, turn, Paint::Rampart, (0.25, 0.95 - 0.12 * (k % 3) as f32));
    }
    s.brick(at + turn * v(0.0, -0.05, deep * 0.5), v(half + 0.04, 0.07, deep.abs() * 0.5 + 0.17), 0.03, turn, Paint::Rampart, (0.2, 0.8));
}
/// A round tower with a roof, or with teeth if it has lost that.
fn tower(s: &mut Shape, at: Vec3, r: f32, high: f32, has_roof: bool) {
    let mut t = Shape::default();
    let rows = (high / 0.42) as i32;
    let profile: Vec<(f32, f32)> = (0..=rows * 2).map(|k| (r * if k == 0 { 1.10 } else if k % 2 == 0 { 0.985 } else { 1.0 }, high * k as f32 / (rows * 2) as f32)).collect();
    t.turned(&profile, 28, |u, w, _, n| {
        let (row, k) = ((w * rows as f32) as i32, (u * 28.0) as i32);
        (Paint::Rampart, lit(0.10, 0.75, n) + 0.05 * ((row * 7 + (k + row % 2) / 2 * 5) % 5) as f32 - if (k + row) % 2 == 0 { 0.06 } else { 0.0 })
    });
    t.turned(&[(r, high - 0.35), (r * 1.18, high - 0.10), (r * 1.18, high + 0.12), (0.0, high + 0.12)], 28, |_, _, _, n| (Paint::Rampart, lit(0.15, 0.85, n)));
    let teeth = (r * 1.18 * TAU / 0.72) as i32;
    for k in 0..teeth {
        let a = k as f32 * TAU / teeth as f32;
        t.brick(polar(a, r * 1.10, high + 0.30), v(0.10, 0.20, 0.20), 0.03, Quat::from_rotation_y(-a), Paint::Rampart, (0.25, 0.95));
    }
    if has_roof {
        t.turned(&[(r * 1.10, high + 0.40), (r * 1.24, high + 0.42), (r * 0.72, high + 1.15), (r * 0.30, high + 1.95), (0.03, high + 2.7), (0.0, high + 2.75)], 24, |u, w, _, n| (Paint::Navy, lit(0.05, 0.85, n) - 0.10 * (((u * 24.0) as i32 + (w * 5.0) as i32) % 2) as f32));
        t.ball(v(0.0, high + 2.80, 0.0), Vec3::splat(0.09), STILL, 7, Paint::Brass, (0.2, 1.0));
    }
    // Slits that look at the viewer.
    for (k, y) in [0.45, 0.75].into_iter().enumerate() {
        let a = PI / 2.0 + 0.35 * (k as f32 - 0.5);
        t.brick(polar(a, r * 1.0, high * y), v(0.10, 0.30, 0.06), 0.02, Quat::from_rotation_y(PI / 2.0 - a), Paint::Coal, (0.2, 0.7));
    }
    s.add(&t, Transform::from_translation(at));
}

/// The gate at the origin, with its towers, and walls to both sides. Whoever is on the board comes from the front.
fn castle() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1700));
    let (gate, high) = (2.55, 4.0);
    for side in [-1.0, 1.0] {
        tower(&mut s, v(side * 3.75, 0.0, -0.4), 1.25, 5.2, true);
        wall(&mut s, &mut c, v(side * 7.9, 0.0, -1.0), v(3.1, 1.65, 0.45), STILL);
        battlements(&mut s, v(side * 7.9, 3.30, -1.0), 3.1, 0.34, STILL);
        tower(&mut s, v(side * 11.6, 0.0, -0.8), 1.05, 4.0, side > 0.0);
        wall(&mut s, &mut c, v(side * 15.6, 0.0, -1.4), v(3.4, 1.30, 0.45), Quat::from_rotation_y(side * -0.12));
        battlements(&mut s, v(side * 15.6, 2.60, -1.4), 3.4, 0.34, Quat::from_rotation_y(side * -0.12));
        // Buttresses.
        for k in 0..3 {
            s.brick(v(side * (6.0 + 1.7 * k as f32), 0.95, -0.45), v(0.20, 0.95, 0.22), 0.05, STILL, Paint::Rampart, (0.1, 0.8));
        }
    }
    // The arch, stone by stone, and the wall above it.
    for k in 0..=14 {
        let a = PI * k as f32 / 14.0;
        s.brick(v(-gate * 0.99 * a.cos(), 1.30 + 1.55 * a.sin(), 0.0), v(0.20, 0.27, 0.62), 0.04, Quat::from_rotation_z(PI / 2.0 - a) * STILL, Paint::Rampart, (0.2, 0.95));
    }
    for side in [-1.0, 1.0] {
        for k in 0..3 {
            s.brick(v(side * gate, 0.22 + 0.43 * k as f32, 0.0), v(0.22, 0.205, 0.62), 0.04, STILL, Paint::Rampart, (0.2, 0.92 - 0.1 * (k % 2) as f32));
        }
    }
    for k in 0..9 {
        let x = -2.4 + 0.6 * k as f32;
        let low = 1.30 + 1.72 * (1.0 - (x / 2.62f32).powi(2)).max(0.0).sqrt() + 0.16;
        s.brick(v(x, (low + high) / 2.0, -0.05), v(0.29, (high - low) / 2.0, 0.48), 0.03, STILL, Paint::Rampart, (0.2, 0.75 + 0.06 * (k % 3) as f32));
    }
    battlements(&mut s, v(0.0, high, -0.05), 2.6, 0.40, STILL);
    // Darkness behind it, and the portcullis, which has been drawn up.
    s.sheet(16, 1, |u, t| { let a = PI * (1.0 - u); v(2.35 * a.cos(), if t > 0.5 { 0.0 } else { 1.25 + 1.55 * a.sin() }, -0.70) }, |_, _, _, _| (Paint::Hollow, 0.4));
    for k in 0..9 {
        let x = -1.92 + 0.48 * k as f32;
        let top = 1.30 + 1.50 * (1.0 - (x / 2.4f32).powi(2)).max(0.0).sqrt();
        s.crystal(v(x, top, 0.28), v(x, top - 0.75, 0.28), 0.055, Paint::Iron, (0.2, 1.0));
    }
    s.rod(v(-2.2, 2.05, 0.30), v(2.2, 2.05, 0.30), (0.045, 0.045), 6, Paint::Iron, (0.1, 0.9));
    // A stone dragon looks down from above it.
    s.ball(v(0.0, 3.55, 0.55), v(0.34, 0.30, 0.40), STILL, 9, Paint::Brass, (0.1, 0.95));
    s.ball(v(0.0, 3.42, 0.92), v(0.22, 0.15, 0.24), STILL, 8, Paint::Brass, (0.1, 0.95));
    for side in [-1.0, 1.0] {
        s.crystal(v(side * 0.20, 3.75, 0.45), v(side * 0.62, 4.25, 0.25), 0.08, Paint::Brass, (0.2, 1.0));
        for k in 0..3 {
            s.leaf(v(side * 0.35, 3.45, 0.45), v(side * (1.1 - 0.15 * k as f32), 0.55 - 0.40 * k as f32, -0.05), 0.34, Vec3::Z, Paint::Brass, (0.2, 0.95));
        }
    }
    // Rubble where the dragon has been at the wall.
    for _ in 0..26 {
        let at = v(c.range(5.2, 11.0) * if c.unit() < 0.7 { -1.0 } else { 1.0 }, 0.0, c.range(-0.3, 0.45));
        let size = c.range(0.10, 0.26);
        s.brick(at + Vec3::Y * size * 0.6, v(size * 1.3, size * 0.8, size), 0.03, Quat::from_rotation_y(c.range(0.0, TAU)) * Quat::from_rotation_x(c.range(-0.3, 0.3)), Paint::Rampart, (0.15, c.range(0.6, 0.95)));
    }
    s
}
fn castle_light() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        for (x, z, r, high) in [(3.75, -0.4, 1.25, 5.2), (11.6, -0.8, 1.05, 4.0)] {
            for (k, y) in [0.45, 0.75].into_iter().enumerate() {
                let a = PI / 2.0 + 0.35 * (k as f32 - 0.5);
                s.brick(v(side * x, 0.0, z) + polar(a, r + 0.052, high * y), v(0.055, 0.24, 0.02), 0.01, Quat::from_rotation_y(PI / 2.0 - a), Paint::Mould, (0.6, 1.0));
            }
        }
    }
    s
}
/// A banner that hangs down a wall, with a golden dragon's head, more or less.
fn banner() -> Shape {
    let mut s = Shape::default();
    s.rod(v(-0.50, 0.0, 0.0), v(0.50, 0.0, 0.0), (0.035, 0.035), 6, Paint::Brass, (0.2, 1.0));
    s.sheet(8, 12, |u, t| {
        let y = -2.1 * (1.0 - t);
        let end = if t < 0.05 { 0.28 * (1.0 - (u * 2.0 - 1.0).abs()) } else { 0.0 };
        v((u - 0.5) * 0.86, y + end, 0.05 + 0.04 * (u * 9.0 + y * 2.0).sin())
    }, |u, _, _, n| (if (u - 0.5).abs() > 0.40 { Paint::Brass } else { Paint::Crimson }, lit(0.35, 0.95, n)));
    s.crystal(v(0.0, -1.25, 0.10), v(0.0, -0.45, 0.10), 0.19, Paint::Brass, (0.3, 1.0));
    for side in [-1.0, 1.0] {
        s.leaf(v(side * 0.05, -0.95, 0.12), v(side * 0.28, 0.35, 0.0), 0.14, Vec3::Z, Paint::Brass, (0.3, 1.0));
    }
    s
}

/// The bridge over the moat: heavy planks with iron on them, `long` tiles from its hinge and `wide`, and its chains.
fn drawbridge(long: f32, wide: f32) -> Shape {
    let mut s = Shape::default();
    let count = (long * 3.0) as i32;
    for k in 0..count {
        let z = -(k as f32 + 0.5) / count as f32 * long;
        s.brick(v(0.0, 0.0, z), v(wide / 2.0, 0.05, long / count as f32 / 2.0 - 0.010), 0.015, STILL, Paint::Timber, (0.2, 0.72 + 0.10 * (k % 3) as f32));
    }
    for x in [-0.42, 0.0, 0.42] {
        s.brick(v(x * wide, 0.055, -long / 2.0), v(0.07, 0.018, long / 2.0), 0.01, STILL, Paint::Iron, (0.2, 1.0));
        for k in 0..(long * 2.0) as i32 {
            s.ball(v(x * wide, 0.075, -0.25 - 0.5 * k as f32), v(0.045, 0.025, 0.045), STILL, 5, Paint::Iron, (0.3, 1.0));
        }
    }
    for side in [-1.0, 1.0] {
        s.brick(v(side * (wide / 2.0 - 0.02), 0.06, -long / 2.0), v(0.06, 0.05, long / 2.0), 0.015, STILL, Paint::Tar, (0.2, 0.95));
    }
    s
}

// --- On the board --------------------------------------------------------------------------------

/// Hay, a stand with weapons, and a barrel full of apples.
fn stores(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1720 + look as u32));
    match look {
        0 => {
            for (at, turn) in [(v(-0.02, 0.17, 0.04), 0.05), (v(0.05, 0.48, -0.04), 0.35)] {
                let turn = Quat::from_rotation_y(turn);
                s.brick(at, v(0.40, 0.165, 0.27), 0.05, turn, Paint::Straw, (0.15, 0.92));
                for x in [-0.2, 0.2] {
                    s.brick(at + turn * v(x, 0.0, 0.0), v(0.018, 0.172, 0.277), 0.01, turn, Paint::Bark, (0.2, 0.8));
                }
                for _ in 0..34 {
                    let from = at + turn * (v(c.range(-1.0, 1.0), c.range(-0.6, 1.0), c.range(-1.0, 1.0)) * v(0.39, 0.16, 0.26));
                    s.leaf(from, (from - at) * 0.35 + c.direction() * 0.09, 0.022, Vec3::Y, Paint::Straw, (0.3, 1.0));
                }
            }
        }
        1 => {
            s.turned(&[(0.0, 0.0), (0.24, 0.0), (0.28, 0.20), (0.24, 0.42), (0.21, 0.42), (0.20, 0.36), (0.0, 0.36)], 18, |u, t, _, n| (if (0.18..0.30).contains(&t) || (0.50..0.62).contains(&t) { Paint::Iron } else { Paint::Timber }, lit(0.1, 0.9, n) - 0.1 * ((u * 18.0) as i32 % 2) as f32));
            for k in 0..5 {
                let a = k as f32 * TAU / 5.0 + 0.4;
                let (foot, tip) = (polar(a, 0.10, 0.30), polar(a, 0.26, 0.85 + 0.12 * (k % 2) as f32));
                s.rod(foot, tip, (0.020, 0.020), 5, Paint::Straw, (0.1, 0.9));
                match k % 3 {
                    0 => s.crystal(tip, tip + (tip - foot).normalize() * 0.24, 0.05, Paint::Chrome, (0.2, 1.0)),
                    1 => s.brick(tip, v(0.14, 0.09, 0.018), 0.008, Quat::from_rotation_y(-a), Paint::Chrome, (0.2, 1.0)),
                    _ => s.rod(tip - (tip - foot).normalize() * 0.12 - polar(a + PI / 2.0, 0.10, 0.0), tip - (tip - foot).normalize() * 0.12 + polar(a + PI / 2.0, 0.10, 0.0), (0.022, 0.022), 6, Paint::Brass, (0.2, 1.0)),
                }
            }
            // A shield leans on it.
            let turn = Quat::from_rotation_x(-0.30);
            s.ball(v(0.05, 0.27, 0.29), v(0.23, 0.26, 0.05), turn, 10, Paint::Crimson, (0.2, 1.0));
            s.brick(v(0.05, 0.28, 0.335), v(0.030, 0.23, 0.012), 0.008, turn, Paint::Brass, (0.3, 1.0));
            s.brick(v(0.05, 0.30, 0.335), v(0.19, 0.030, 0.012), 0.008, turn, Paint::Brass, (0.3, 1.0));
        }
        _ => {
            for (x, z) in [(-0.02, 0.0), (0.0, 0.0)].into_iter().take(1) {
                s.turned(&[(0.0, 0.0), (0.27, 0.0), (0.34, 0.24), (0.31, 0.46), (0.28, 0.46), (0.27, 0.38), (0.0, 0.38)], 20, |u, t, _, n| (if (0.24..0.34).contains(&t) { Paint::Iron } else { Paint::Timber }, lit(0.1, 0.9, n) - 0.1 * ((u * 20.0) as i32 % 2) as f32));
                for k in 0..14 {
                    let at = v(x, 0.0, z) + polar(k as f32 * 2.4, 0.19 * (k as f32 / 14.0).sqrt() + 0.02, 0.50 - 0.004 * k as f32);
                    s.ball(at, Vec3::splat(0.078), STILL, 6, if k % 4 == 3 { Paint::LeafBright } else { Paint::Berry }, (0.2, 1.0));
                }
            }
        }
    }
    s
}


/// A low broken wall along the edge of the yard.
fn parapet(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1760 + look as u32));
    for (k, x) in [-0.33, 0.0, 0.33].into_iter().enumerate() {
        let rows = if (k + look) % 4 == 1 { 1 } else { 2 };
        for row in 0..rows {
            let shade = c.range(0.6, 0.95);
            s.brick(v(x, 0.085 + 0.16 * row as f32, 0.0), v(0.158, 0.075, 0.13), 0.022, Quat::from_rotation_y(c.range(-0.06, 0.06)), Paint::Rampart, (shade - 0.45, shade));
        }
    }
    s
}

/// A bowl of fire on three legs.
fn brazier() -> Shape {
    let mut s = Shape::default();
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0 + 0.5;
        s.rod(polar(a, 0.26, 0.0), polar(a + 0.25, 0.10, 0.72), (0.032, 0.026), 6, Paint::Iron, (0.1, 0.9));
    }
    s.turned(&[(0.0, 0.62), (0.14, 0.64), (0.27, 0.78), (0.30, 0.90), (0.26, 0.90), (0.20, 0.80), (0.0, 0.76)], 16, |_, _, _, n| (Paint::Iron, lit(0.1, 0.95, n)));
    for k in 0..6 {
        s.ball(polar(k as f32 * 1.1, 0.13, 0.84), Vec3::splat(0.07), STILL, 5, Paint::Coal, (0.0, 0.6));
    }
    s
}

/// A catapult that has not helped, two tiles wide.
fn catapult() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.brick(v(side * 0.52, 0.30, 0.0), v(0.09, 0.09, 0.90), 0.02, STILL, Paint::Timber, (0.15, 0.95));
        for z in [-0.62, 0.62] {
            s.rod(v(side * 0.62, 0.30, z), v(side * 0.80, 0.30, z), (0.29, 0.29), 16, Paint::Timber, (0.1, 0.85));
            s.rod(v(side * 0.79, 0.30, z), v(side * 0.86, 0.30, z), (0.09, 0.07), 8, Paint::Iron, (0.2, 1.0));
        }
        s.rod(v(side * 0.50, 0.35, 0.45), v(side * 0.42, 1.12, -0.05), (0.07, 0.06), 7, Paint::Timber, (0.15, 0.95));
        s.rod(v(side * 0.50, 0.35, -0.55), v(side * 0.42, 1.12, -0.05), (0.07, 0.06), 7, Paint::Timber, (0.15, 0.95));
    }
    for z in [-0.75, 0.0, 0.75] {
        s.brick(v(0.0, 0.30, z), v(0.52, 0.07, 0.08), 0.02, STILL, Paint::Timber, (0.2, 0.9));
    }
    s.rod(v(-0.52, 1.12, -0.05), v(0.52, 1.12, -0.05), (0.08, 0.08), 8, Paint::Timber, (0.15, 0.95));
    s.rod(v(-0.50, 0.42, 0.30), v(0.50, 0.42, 0.30), (0.11, 0.11), 9, Paint::Straw, (0.1, 1.0));
    // Its arm is broken.
    s.rod(v(0.0, 0.42, 0.30), v(0.06, 0.95, -0.42), (0.07, 0.065), 7, Paint::Straw, (0.2, 1.0));
    for k in 0..5 {
        let from = v(0.06, 0.93, -0.40);
        s.crystal(from, from + v(-0.05 + 0.03 * k as f32, 0.13 + 0.03 * (k % 2) as f32, -0.12), 0.035, Paint::Straw, (0.3, 1.0));
    }
    s.rod(v(0.35, 0.12, 0.86), v(-0.62, 0.08, 0.98), (0.06, 0.05), 7, Paint::Straw, (0.2, 1.0));
    s.turned_at(v(-0.70, 0.02, 0.92), &[(0.0, 0.0), (0.16, 0.04), (0.22, 0.14)]);
    for (x, z) in [(0.12, -0.15), (-0.20, -0.25), (0.24, 0.05)] {
        s.ball(v(x, 0.46, z), Vec3::splat(0.14), STILL, 8, Paint::Stone, (0.0, 0.9));
    }
    s
}
/// The founder of the castle, on a pedestal, without a head.
fn statue() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1780));
    s.brick(v(0.0, 0.12, 0.0), v(0.94, 0.12, 0.94), 0.04, STILL, Paint::Rampart, (0.15, 0.8));
    s.brick(v(0.0, 0.42, -0.05), v(0.62, 0.22, 0.62), 0.05, STILL, Paint::Rampart, (0.15, 0.9));
    s.brick(v(0.0, 0.42, 0.58), v(0.34, 0.12, 0.02), 0.01, STILL, Paint::Brass, (0.2, 0.9));
    let stone = |n: Vec3| (Paint::Tomb, lit(0.05, 1.0, n));
    s.tube(&[(v(0.0, 0.62, -0.05), 0.0), (v(0.0, 0.62, -0.05), 0.34), (v(0.0, 1.0, -0.06), 0.24), (v(0.0, 1.35, -0.05), 0.29), (v(0.0, 1.58, -0.04), 0.27), (v(0.0, 1.66, -0.04), 0.12), (v(0.0, 1.70, -0.04), 0.0)], 18, |a, t| 1.0 + 0.07 * (a * 6.0).cos() * (1.0 - t), |_, _, _, n| stone(n));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.29, 1.52, -0.04), v(0.15, 0.13, 0.15), STILL, 8, Paint::Tomb, (0.05, 1.0));
        s.tube(&[(v(side * 0.32, 1.50, -0.04), 0.09), (v(side * 0.36, 1.20, 0.08), 0.08), (v(side * 0.05, 1.08, 0.30), 0.07), (v(0.0, 1.08, 0.32), 0.0)], 9, |_, _| 1.0, |_, _, _, n| stone(n));
    }
    // Both hands are on a sword.
    s.brick(v(0.0, 0.86, 0.34), v(0.055, 0.26, 0.022), 0.015, STILL, Paint::Tomb, (0.2, 1.0));
    s.brick(v(0.0, 1.10, 0.34), v(0.17, 0.03, 0.035), 0.01, STILL, Paint::Tomb, (0.2, 1.0));
    // The head lies there.
    s.ball(v(0.66, 0.40, 0.70), v(0.17, 0.19, 0.17), Quat::from_rotation_z(0.9), 9, Paint::Tomb, (0.05, 1.0));
    for _ in 0..8 {
        let at = polar(c.range(0.2, 2.6), c.range(0.72, 0.90), 0.28);
        let size = c.range(0.04, 0.09);
        s.brick(at, v(size, size * 0.7, size), 0.015, Quat::from_rotation_y(c.range(0.0, 3.0)), Paint::Tomb, (0.2, 0.95));
    }
    s
}
/// What is left of a siege tower that was pushed over, five tiles wide and two high.
fn siege_tower() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1790));
    let beam = |s: &mut Shape, from: Vec3, to: Vec3| s.rod(from, to, (0.085, 0.080), 7, Paint::Timber, (0.1, 0.95));
    for z in [-0.72, 0.72] {
        for y in [0.12, 1.0] {
            beam(&mut s, v(-2.3, y, z), v(2.25 - 0.4 * y, y, z));
        }
        for k in 0..5 {
            let x = -2.2 + 1.05 * k as f32;
            beam(&mut s, v(x, 0.08, z), v(x, 1.05, z));
            if k < 4 {
                beam(&mut s, v(x, 0.15, z), v(x + 1.0, 0.95, z));
            }
        }
    }
    for k in 0..5 {
        let x = -2.2 + 1.05 * k as f32;
        beam(&mut s, v(x, 1.0, -0.72), v(x, 1.0, 0.72));
    }
    // Hides and planks on its side, which is on top now, with holes that a fire has made.
    for k in 0..15 {
        let x = -2.2 + 0.30 * k as f32;
        if [4, 9, 10].contains(&k) {
            continue;
        }
        let (from, to) = (c.range(-0.78, -0.68), c.range(0.55, 0.80));
        s.brick(v(x, 1.10, (from + to) / 2.0), v(0.135, 0.035, (to - from) / 2.0), 0.012, Quat::from_rotation_y(c.range(-0.03, 0.03)), if k % 5 == 3 { Paint::Coal } else { Paint::Timber }, (0.15, c.range(0.65, 1.0)));
    }
    s.sheet(10, 6, |u, t| v(-1.75 + 1.25 * u, 1.17 - 0.45 * (t - 0.75).max(0.0) * 3.0, -0.60 + 1.45 * t), |u, t, _, n| (Paint::Hide, lit(0.1, 1.0, n) - 0.1 * (u * 13.0 + t * 7.0).sin().abs()));
    // Its wheels point at the sky, and the ramp has come off.
    for (x, z) in [(-2.42, -0.5), (-2.42, 0.5)] {
        s.rod(v(x - 0.02, 0.42, z), v(x + 0.12, 0.42, z), (0.30, 0.30), 16, Paint::Timber, (0.1, 0.9));
        s.rod(v(x - 0.06, 0.42, z), v(x, 0.42, z), (0.07, 0.09), 8, Paint::Iron, (0.2, 1.0));
    }
    s.brick(v(2.12, 0.30, 0.10), v(0.30, 0.04, 0.78), 0.02, Quat::from_rotation_z(-0.75), Paint::Timber, (0.2, 0.9));
    for k in 0..6 {
        // Arrows in it.
        let from = v(-1.4 + 0.62 * k as f32, 1.1, c.range(-0.4, 0.5));
        let to = from + v(c.range(-0.2, 0.2), 0.40, c.range(0.0, 0.3));
        s.rod(from, to, (0.014, 0.014), 4, Paint::Straw, (0.3, 1.0));
        s.leaf(to, (from - to) * 0.3, 0.07, Vec3::Y, Paint::Canvas, (0.4, 1.0));
    }
    s
}

// --- Below the castle ----------------------------------------------------------------------------

/// Things that are in the way down there: a heap of bones, a crust of rock with fire in it, and a cage.
fn relic_heap(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1800 + look as u32));
    match look {
        0 => {
            for k in 0..16 {
                let a = c.range(0.0, TAU);
                let from = polar(a, c.range(0.12, 0.38), 0.06 + 0.02 * k as f32);
                let to = from + (c.direction() * v(1.0, 0.35, 1.0)).normalize_or(Vec3::X) * c.range(0.22, 0.40);
                let to = to.clamp(v(-0.42, 0.05, -0.42), v(0.42, 0.55, 0.42));
                s.rod(from, to, (0.032, 0.032), 6, Paint::Bone, (0.05, 0.9));
                for end in [from, to] {
                    s.ball(end, Vec3::splat(0.050), STILL, 5, Paint::Bone, (0.1, 0.95));
                }
            }
            for (at, turn, size) in [(v(0.02, 0.52, 0.12), 0.2, 1.0), (v(-0.25, 0.28, 0.27), -0.7, 0.85), (v(0.28, 0.25, 0.24), 0.8, 0.8)] {
                s.add(&skull(), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-0.2)).with_scale(Vec3::splat(size)));
            }
        }
        1 => {
            for k in 0..9 {
                let a = k as f32 * TAU / 8.0;
                let (r, size) = if k == 8 { (0.0, 0.34) } else { (0.27, c.range(0.17, 0.22)) };
                boulder(&mut s, &mut c, polar(a, r, size * 0.8), v(size, size * 1.05, size), 10, 6, Paint::Coal);
            }
        }
        _ => {
            s.turned(&[(0.0, 0.0), (0.34, 0.0), (0.36, 0.05), (0.32, 0.08), (0.0, 0.08)], 16, |_, _, _, n| (Paint::Iron, lit(0.1, 0.9, n)));
            for k in 0..10 {
                let a = k as f32 * TAU / 10.0;
                let path: Vec<(Vec3, f32)> = (0..=7).map(|j| j as f32 / 7.0).map(|t| (polar(a, 0.33 * (t * 1.5).cos().max(0.0).powf(0.35), 0.07 + 0.74 * t), 0.022)).collect();
                s.tube(&path, 5, |_, _| 1.0, |_, _, _, n| (Paint::Iron, lit(0.1, 1.0, n)));
            }
            s.tube(&(0..=14).map(|k| (polar(k as f32 * TAU / 14.0, 0.335, 0.42), 0.022)).collect::<Vec<_>>(), 5, |_, _| 1.0, |_, _, _, n| (Paint::Iron, lit(0.1, 1.0, n)));
            s.add(&skull(), Transform::from_xyz(0.05, 0.20, 0.08).with_rotation(Quat::from_rotation_y(0.5)));
            for k in 0..5 {
                s.tube(&[(polar(PI * 0.2 + 0.1 * k as f32, 0.03, 0.12 + 0.06 * k as f32), 0.012), (v(-0.12, 0.13 + 0.06 * k as f32, 0.12), 0.012), (v(-0.17, 0.12 + 0.06 * k as f32, -0.02), 0.008)], 5, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.1, 0.9, n)));
            }
        }
    }
    s
}
fn heap_light(look: usize) -> Shape {
    let mut s = Shape::default();
    if look == 1 {
        for k in 0..8 {
            let a = (k as f32 + 0.5) * TAU / 8.0;
            s.tube(&[(polar(a, 0.40, 0.03), 0.030), (polar(a + 0.05, 0.30, 0.24), 0.034), (polar(a - 0.05, 0.16, 0.44), 0.022)], 6, |_, _| 1.0, |_, _, _, _| (Paint::Mould, 0.9));
        }
    } else {
        s.ball(v(0.0, 0.03, 0.0), v(0.10, 0.02, 0.10), STILL, 5, Paint::Mould, (0.5, 0.5));
    }
    s
}
/// Of a human, who looks at the viewer.
pub fn skull() -> Shape {
    let mut s = Shape::default();
    s.sheet(18, 12, |u, t| {
        let d = super::shape::on_ball(u, t);
        d * v(0.115, 0.115, 0.13) * (1.0 - 0.10 * (-d.y).max(0.0))
    }, |_, _, _, n| (Paint::Bone, lit(0.1, 1.0, n)));
    s.brick(v(0.0, -0.105, 0.055), v(0.062, 0.040, 0.055), 0.015, STILL, Paint::Bone, (0.2, 0.9));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.045, -0.005, 0.105), v(0.034, 0.034, 0.028), STILL, 6, Paint::Hollow, (0.0, 0.5));
    }
    s.crystal(v(0.0, -0.045, 0.125), v(0.0, -0.075, 0.125), 0.014, Paint::Hollow, (0.0, 0.3));
    for k in 0..4 {
        s.cuboid(v(-0.036 + 0.024 * k as f32, -0.088, 0.112), v(0.004, 0.018, 0.004), STILL, Paint::Hollow, (0.2, 0.6));
    }
    s
}

/// Black columns of the caves.
fn spike(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1820 + look as u32));
    for k in 0..5 {
        let a = k as f32 * TAU / 5.0 + look as f32;
        let (r, high, wide) = if k == 0 { (0.0, 1.15, 0.24) } else { (0.24, c.range(0.35, 0.80), c.range(0.13, 0.18)) };
        let foot = polar(a, r, 0.0);
        let lean = polar(a, r * 0.35, 0.0);
        s.tube(&[(foot, wide * 1.25), (foot + lean * 0.3 + Vec3::Y * high * 0.35, wide * 0.95), (foot + lean * 0.7 + Vec3::Y * high * 0.75, wide * 0.55), (foot + lean + Vec3::Y * high, 0.0)], 9, |a, t| 1.0 + 0.10 * (a * 3.0 + t * 7.0).sin(), |u, _, _, n| (if k % 3 == 2 { Paint::Plum } else { Paint::Coal }, lit(0.0, 0.95, n) - 0.10 * ((u * 9.0) as i32 % 2) as f32));
    }
    s
}
/// A crust of cold lava along the edge.
fn crust(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1840 + look as u32));
    for k in 0..6 {
        let size = c.range(0.09, 0.17);
        let at = v(-0.42 + 0.17 * k as f32, size * 0.35, c.range(-0.03, 0.10));
        boulder(&mut s, &mut c, at, v(size * 1.1, size * 0.9, size), 9, 5, if (k + look) % 4 == 0 { Paint::Plum } else { Paint::Coal });
    }
    s
}
/// A tile of a stone bridge from left to right.
fn causeway() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1850));
    for (x, z) in [(-0.25, -0.25), (0.25, -0.24), (-0.24, 0.25), (0.26, 0.25)] {
        s.brick(v(x, -0.055, z), v(0.238, 0.055, 0.236), 0.025, Quat::from_rotation_y(c.range(-0.03, 0.03)), Paint::Rampart, (0.05, c.range(0.45, 0.65)));
    }
    s.brick(v(0.0, -0.26, 0.0), v(0.50, 0.16, 0.40), 0.04, STILL, Paint::Coal, (0.1, 0.7));
    s
}

/// Two tiles wide: a cluster of black glass. Three wide: the head of a dragon that was here before.
fn obsidian() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1860));
    for k in 0..13 {
        let a = k as f32 * 2.4;
        let r = 0.80 * (k as f32 / 13.0).sqrt();
        let foot = polar(a, r, 0.0);
        let high = (1.55 - 1.05 * r) * c.range(0.75, 1.15);
        s.crystal(foot, foot + polar(a, 0.32 * r, high), c.range(0.16, 0.26), Paint::Carapace, (0.1, 1.0));
    }
    for k in 0..9 {
        let size = c.range(0.10, 0.20);
        boulder(&mut s, &mut c, polar(k as f32 * TAU / 9.0, 0.80, size * 0.3), v(size, size * 0.7, size), 9, 5, Paint::Coal);
    }
    s
}
fn obsidian_light() -> Shape {
    let mut s = Shape::default();
    for k in 0..7 {
        let a = k as f32 * TAU / 7.0 + 0.3;
        s.ball(polar(a, 0.55, 0.05), v(0.13, 0.06, 0.13), STILL, 6, Paint::Mould, (0.6, 1.0));
    }
    s
}
fn old_dragon() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1870));
    let turn = Quat::from_rotation_y(0.30);
    let mut skull = Shape::default();
    skull.sheet(30, 18, |u, t| {
        let d = super::shape::on_ball(u, t);
        // A long snout to the front.
        let long = if d.z > 0.0 { 1.0 + 0.85 * d.z } else { 1.0 };
        let thin = if d.z > 0.0 { 1.0 - 0.52 * d.z } else { 1.0 };
        v(0.0, 0.62, -0.30) + d * v(0.62 * thin, 0.46 * thin, 0.62 * long)
    }, |_, _, _, n| (Paint::Bone, lit(-0.05, 0.95, n)));
    for side in [-1.0, 1.0] {
        skull.ball(v(side * 0.40, 0.76, 0.05), v(0.17, 0.15, 0.20), Quat::from_rotation_y(side * 0.6), 8, Paint::Hollow, (0.0, 0.5));
        skull.ball(v(side * 0.12, 0.74, 0.72), v(0.05, 0.05, 0.07), STILL, 6, Paint::Hollow, (0.0, 0.5));
        skull.tube(&[(v(side * 0.36, 0.92, -0.45), 0.14), (v(side * 0.72, 1.20, -0.55), 0.11), (v(side * 1.05, 1.22, -0.25), 0.07), (v(side * 1.18, 1.42, 0.10), 0.0)], 9, |_, t| 1.0 + 0.06 * (t * 50.0).sin(), |_, _, _, n| (Paint::Horn, lit(0.05, 0.95, n)));
        skull.tube(&[(v(side * 0.45, 0.22, -0.45), 0.10), (v(side * 0.42, 0.12, 0.05), 0.09), (v(side * 0.20, 0.14, 0.75), 0.06), (v(0.0, 0.16, 0.92), 0.0)], 8, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.0, 0.9, n)));
        for k in 0..6 {
            let z = 0.10 + 0.13 * k as f32;
            let x = side * (0.40 - 0.045 * k as f32);
            skull.crystal(v(x, 0.48, z), v(x * 1.02, 0.24, z + 0.02), 0.040, Paint::Fang, (0.2, 1.0));
        }
    }
    s.add(&skull, Transform::from_xyz(-0.35, -0.04, 0.0).with_rotation(turn));
    // What comes after it.
    for k in 0..4 {
        let at = v(0.35 + 0.30 * k as f32, 0.28 - 0.03 * k as f32, -0.52 + 0.18 * k as f32);
        s.ball(at, v(0.15, 0.17, 0.17), STILL, 7, Paint::Bone, (0.0, 0.9));
        s.crystal(at + Vec3::Y * 0.10, at + v(0.03, 0.40, -0.05), 0.06, Paint::Bone, (0.1, 0.95));
    }
    for k in 0..8 {
        let size = c.range(0.14, 0.24);
        let at = v(c.range(-1.3, 1.3), size * 0.3, c.range(0.55, 0.85) * if k % 2 == 0 { 1.0 } else { -1.0 });
        boulder(&mut s, &mut c, at, v(size, size * 0.8, size), 9, 5, Paint::Coal);
    }
    s
}

/// The wall behind the caves, eight tiles of it: pillars that somebody has carved, with chains between them.
fn old_hall() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1880));
    for x in [-3.0, 3.0] {
        s.brick(v(x, 0.35, 0.0), v(0.72, 0.35, 0.62), 0.08, STILL, Paint::Rampart, (0.05, 0.65));
        s.turned_column(v(x, 0.70, 0.0), 0.46, 3.0);
        s.brick(v(x, 3.85, 0.0), v(0.70, 0.22, 0.60), 0.06, STILL, Paint::Rampart, (0.05, 0.7));
    }
    // A face between them, as high as a house, with fire in its mouth.
    s.sheet(36, 22, |u, t| {
        let d = super::shape::on_ball(u, t);
        let brow = 0.22 * (1.0 - ((d.y - 0.42) / 0.16).powi(2)).max(0.0);
        let beard = if d.y < -0.35 { 0.10 * (d.x * 26.0).sin().abs() } else { 0.0 };
        v(0.0, 1.95, -0.75) + d * v(1.95, 2.15, 1.05) * (1.0 + brow + beard)
    }, |_, _, _, n| (Paint::Rampart, lit(-0.05, 0.75, n)));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.72, 2.42, 0.32), v(0.30, 0.17, 0.14), Quat::from_rotation_z(side * 0.22), 8, Paint::Hollow, (0.2, 0.8));
    }
    s.crystal(v(0.0, 2.55, 0.25), v(0.0, 1.55, 0.62), 0.34, Paint::Rampart, (0.0, 0.8));
    s.ball(v(0.0, 0.95, 0.12), v(0.80, 0.52, 0.42), STILL, 12, Paint::Hollow, (0.3, 0.9));
    for k in 0..6 {
        s.brick(v(-0.50 + 0.20 * k as f32, 1.32, 0.42), v(0.080, 0.12, 0.06), 0.02, STILL, Paint::Rampart, (0.2, 0.85));
    }
    for side in [-1.0, 1.0] {
        // Chains that sag from the pillars.
        for k in 0..16 {
            let t = k as f32 / 15.0;
            let at = v(side * (3.0 + 2.4 * t), 3.3 - 1.0 * (t * PI).sin() + 0.4 * t, 0.35);
            s.ball(at, v(0.11, 0.05, 0.05), Quat::from_rotation_z(if k % 2 == 0 { 0.3 } else { -0.2 }), 5, Paint::Iron, (0.1, 1.0));
        }
    }
    for k in 0..12 {
        let size = c.range(0.25, 0.55);
        let x = -4.6 + 0.84 * k as f32;
        if x.abs() < 1.0 {
            continue;
        }
        let at = v(x, size * 0.35, 0.55 + c.range(-0.1, 0.2));
        boulder(&mut s, &mut c, at, v(size, size * 0.8, size), 11, 7, Paint::Coal);
    }
    s
}
impl Shape {
    fn turned_column(&mut self, at: Vec3, r: f32, high: f32) {
        let mut column = Shape::default();
        column.turned(&[(r * 1.2, 0.0), (r * 1.2, 0.12), (r, 0.22), (r * 0.95, high * 0.5), (r * 0.98, high - 0.25), (r * 1.25, high - 0.05), (r * 1.25, high)], 16, |u, _, _, n| (Paint::Rampart, lit(0.0, 0.7, n) - 0.12 * ((u * 16.0) as i32 % 2) as f32));
        self.add(&column, Transform::from_translation(at));
    }
}
fn hall_light() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.72, 2.40, 0.40), v(0.15, 0.08, 0.10), STILL, 6, Paint::Mould, (0.9, 1.0));
    }
    s.ball(v(0.0, 0.72, 0.36), v(0.58, 0.26, 0.24), STILL, 9, Paint::Mould, (0.6, 1.0));
    s
}

/// Lava that comes down a wall and falls into the river at the origin.
fn lavafall() -> Shape {
    let mut s = Shape::default();
    s.sheet(14, 14, |u, t| {
        let x = (u * 2.0 - 1.0) * (0.95 - 0.25 * t);
        v(x + 0.06 * (t * 9.0).sin(), 3.4 * t - 0.5, -0.55 * t - 0.25 + 0.10 * (u * 17.0 + t * 3.0).sin())
    }, |u, t, _, _| (Paint::Mould, 0.55 + 0.45 * (u * 29.0 + (t * 4.0).sin() * 2.0).sin().abs()));
    s
}
fn lavafall_rocks() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1890));
    for side in [-1.0, 1.0] {
        for k in 0..5 {
            let size = 0.75 - 0.05 * k as f32;
            boulder(&mut s, &mut c, v(side * (1.45 + 0.12 * k as f32), 0.35 + 0.72 * k as f32, -0.45 - 0.22 * k as f32), v(size, size * 0.95, size), 13, 8, if k % 2 == 0 { Paint::Coal } else { Paint::Plum });
        }
    }
    s
}

/// Rock teeth as high as a tower, for the horizon.
fn fang(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1900 + look as u32));
    for k in 0..6 {
        let a = k as f32 * TAU / 5.0 + look as f32;
        let (r, high, wide) = if k == 0 { (0.0, 4.6, 0.95) } else { (0.95, c.range(1.4, 3.0), c.range(0.45, 0.65)) };
        let foot = polar(a, r, -0.6);
        let path: Vec<(Vec3, f32)> = (0..=6).map(|j| j as f32 / 6.0).map(|t| (foot + polar(a, 0.30 * t * r, high * t) + v(0.25 * t * t, 0.0, 0.0), if t >= 1.0 { 0.0 } else { wide * (1.0 - t).powf(0.8) })).collect();
        s.tube(&path, 12, |a, t| 1.0 + 0.13 * (a * 4.0 + t * 9.0).sin() + 0.06 * (a * 9.0).cos(), |u, _, _, n| (if k % 2 == 0 { Paint::Coal } else { Paint::Plum }, lit(0.0, 0.85, n) - 0.08 * ((u * 12.0) as i32 % 2) as f32));
    }
    s
}
/// The gold that it lies on.
fn dragon_hoard() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1910));
    s.sheet(40, 8, |u, t| {
        let r = (1.0 - t).powf(0.75);
        v(4.6 * r * round(u).cos(), 0.95 * (t * PI / 2.0).sin() * (1.0 + 0.10 * (u * 60.0).sin() + 0.05 * (t * 30.0).sin()) + 0.10, 2.3 * r * round(u).sin())
    }, |_, _, _, n| (Paint::Brass, lit(0.10, 0.90, n)));
    for k in 0..900 {
        let (a, r) = (c.range(0.0, TAU), c.unit().sqrt());
        let at = v(4.6 * r * a.cos(), 0.95 * (1.0 - r.powf(1.9)) + 0.16, 2.3 * r * a.sin());
        let turn = Quat::from_rotation_y(c.range(0.0, 3.0)) * Quat::from_rotation_x(c.range(-0.8, 0.8));
        match k % 15 {
            3 => s.crystal(at, at + (c.direction() + Vec3::Y * 1.4).normalize() * 0.24, 0.09, [Paint::Garnet, Paint::Beryl, Paint::Amethyst, Paint::Amber][k % 4], (0.3, 1.0)),
            8 => s.ball(at + Vec3::Y * 0.05, v(0.13, 0.16, 0.13), turn, 7, Paint::Brass, (0.2, 1.0)),
            _ => s.rod(at - turn * Vec3::Y * 0.012, at + turn * Vec3::Y * 0.012, (0.085, 0.085), 9, Paint::Brass, (0.25, 1.0)),
        }
    }
    s
}

// --- The stages ----------------------------------------------------------------------------------

fn yard_height(p: Vec2) -> f32 {
    let bump = super::land::bumps(p * 0.5);
    if (12.8..16.2).contains(&p.y) {
        return -1.1;
    }
    if p.y > 16.0 {
        return 0.0;
    }
    // Hills to both sides, and a slope in front.
    let side = (-p.x - 1.0).max(p.x - 26.0).max(0.0);
    0.10 * bump.abs() + 0.14 * side.min(5.0) + 0.06 * (-p.y - 1.0).max(0.0)
}

/// Before the castle, when the sun has just gone down.
pub fn yard() -> Draft {
    let air = Air {
        sun: Vec3::new(-7.0, 7.5, 4.0),
        sunlight: rgb(0.74, 0.70, 1.0),
        lux: 360.0,
        above: rgb(0.26, 0.28, 0.66),
        around: rgb(0.62, 0.36, 0.42),
        below: rgb(0.10, 0.09, 0.10),
        strength: 56.0,
        smoke: rgb(0.17, 0.14, 0.18),
        exposure: 1.06,
        saturation: 1.06,
        vignette: 0.55,
    };
    let mut around = scenery((0..3).map(parapet).collect());
    around.gap = 0.18;
    around.fullness = 0.30;
    around.props = vec![
        prop(super::models::dead_tree(), 1.4, 0.6, 1.4),
        prop(pebbles(Paint::Rampart, 0), 0.12, 0.35, 2.0),
        prop(super::models::undergrowth(1), 0.3, 0.35, 2.4),
    ];
    around.lamp = Some(Lamp { model: painted(brazier()), at: 0.86, colour: rgb(1.0, 0.46, 0.13), strength: 34_000.0, flame: true });
    let mut hall = painted(castle()).and(castle_light().finish(), Skin::Lamp, HERE, None).shining(v(0.0, 1.2, 1.5), rgb(1.0, 0.50, 0.18), 30_000.0, 7.0);
    for side in [-1.0, 1.0] {
        for (x, y, z) in [(5.9, 3.05, -0.48), (8.7, 3.05, -0.48)] {
            hall = hall.and(banner().finish(), Skin::Painted, Transform::from_xyz(side * x, y, z), Some(Motion::Sway(0.012)));
        }
        hall = hall.shining(v(side * 8.0, 2.3, 1.6), rgb(1.0, 0.52, 0.22), 14_000.0, 5.5);
    }
    around.pieces = vec![
        Placed { opens: Some(Rect::new(9.0, 15.0, 16.0, 18.5)), ..placed(hall, vec2(12.0, 17.45), 0.0) },
        placed(painted(fang(0)), vec2(-3.5, 21.5), 2.0),
        placed(painted(fang(1)), vec2(27.5, 21.0), 2.0),
    ];
    around.land = Some(Land {
        beyond: Some(yard_height),
        level: -0.42,
        depth: 1.1,
        bank: 0.16,
        flows: None,
        decks: vec![],
        rocks: vec![((2, 2), painted(catapult())), ((2, 2), painted(statue())), ((5, 2), painted(siege_tower()))],
        bridge: Some(painted(causeway())),
        gate: Some(Gate { model: painted(drawbridge(3.05, 4.9)).raised(0.05), at: vec2(12.0, 15.52), turn: PI, lifted: 1.42, covers: Rect::new(10.0, 13.0, 15.0, 16.0) }),
        speed: 0.0,
    });
    around.drop = 0.42;
    Theme {
        blocks: [0, 1, 2].map(|i| painted(stores(i))),
        barriers: bulwarks::battlement(),
        hammered: painted(super::pirates::chest()),
        facing: Facing::Viewer,
        rubble: [rubble(&[3, 4], 0.3), rubble(&[3, 10], 0.3), rubble(&[3, 1], 0.4), rubble(&[13, 4], 0.3), rubble(&[8], 0.9)],
        floor: dry(9, rgb(0.98, 0.96, 1.02)),
        ground: Ground { texture: None, tint: rgb(0.006, 0.022, 0.032), shine: 0.5, params: Vec4::new(0.0, 0.030, 0.085, 0.080), look: Vec4::new(4.0, 0.35, 0.0, 0.0) },
        sky: day(&air),
        air,
        drift: Drift::Nothing,
        critters: None,
        scenery: Some(around),
    }
}

/// How brightly the lava glows, in cd/m2.
const HEAT: f32 = 210.0;
fn lava() -> Ground<usize> {
    Ground { texture: None, tint: Vec3::ONE, shine: 0.4, params: Vec4::ZERO, look: Vec4::new(5.0, HEAT, 0.0, 0.0) }
}
/// Where the rivers of lava come down the wall.
const FALLS: [f32; 2] = [8.0, 28.5];

fn cave_height(p: Vec2) -> f32 {
    let bump = super::land::bumps(p * 0.8);
    if p.y < 0.0 {
        // They all end in a lake in front.
        return ((p.y + 1.1 + 0.5 * bump) * 0.6).clamp(-1.1, 0.15);
    }
    let falls = FALLS.iter().map(|x| (p.x - x).abs()).fold(9.0, f32::min);
    let back = (p.y - 14.8).max(0.0);
    if back > 0.0 && falls < 1.2 && back < 1.4 {
        return -1.0;
    }
    let side = (-p.x - 0.6).max(p.x - 41.6).max(0.0);
    (0.85 * back.powf(1.25) + 0.7 * side + 0.45 * bump.abs()).min(4.4 + bump)
}
fn all_of_it(_: Vec2) -> bool {
    true
}

/// What the light is like where there is no other than that of the lava.
fn by_fire() -> Air {
    Air {
        sun: Vec3::new(3.0, 9.0, 3.5),
        sunlight: rgb(1.0, 0.72, 0.52),
        lux: 330.0,
        above: rgb(0.40, 0.36, 0.66),
        around: rgb(0.62, 0.28, 0.20),
        below: rgb(0.34, 0.10, 0.03),
        strength: 62.0,
        smoke: rgb(0.15, 0.10, 0.09),
        exposure: 1.08,
        saturation: 1.08,
        vignette: 0.66,
    }
}

/// What both stages in the fire have in common.
fn burning(air: Air, around: super::theme::Scenery<RawModel>) -> Draft {
    let heap = |i: usize| painted(relic_heap(i)).and(heap_light(i).finish(), Skin::Warning, HERE, None);
    Theme {
        blocks: [heap(0), heap(1), heap(2)],
        barriers: bulwarks::dragon_stone(),
        hammered: painted(super::pirates::chest()),
        facing: Facing::Viewer,
        rubble: [rubble(&[22], 0.4), rubble(&[8, 20], 0.7), rubble(&[22, 8], 0.4), rubble(&[13, 4], 0.3), rubble(&[8], 0.9)],
        floor: Ground { shine: 0.6, ..dry(10, rgb(2.25, 2.15, 2.25)) },
        ground: lava(),
        sky: day(&air),
        air,
        drift: Drift::Embers,
        critters: None,
        scenery: Some(around),
    }
}

/// The caves, where the rock is thin.
fn depths() -> Draft {
    let mut around = scenery((0..3).map(crust).collect());
    around.gap = 0.16;
    around.fullness = 0.55;
    around.props = vec![
        prop(spike(0), 1.1, 0.5, 1.6),
        prop(spike(1), 1.1, 0.5, 1.6),
        prop(pebbles(Paint::Coal, 2), 0.12, 0.35, 1.5),
    ];
    let fall = || painted(lavafall_rocks()).and(lavafall().finish(), Skin::Ember, HERE, None).shining(v(0.0, 1.2, 1.4), rgb(1.0, 0.34, 0.06), 60_000.0, 9.0);
    let hall = || painted(old_hall()).and(hall_light().finish(), Skin::Ember, HERE, None).shining(v(0.0, 1.0, 1.7), rgb(1.0, 0.38, 0.08), 26_000.0, 7.0);
    around.pieces = vec![
        placed(fall(), vec2(FALLS[0] - 0.5, 16.2), 2.6),
        placed(fall(), vec2(FALLS[1] - 0.5, 16.2), 2.6),
        placed(hall(), vec2(17.9, 16.2), 4.8),
        Placed { size: 0.8, ..placed(hall(), vec2(37.6, 16.0), 3.6) },
        placed(painted(fang(0)), vec2(-3.2, 9.0), 2.0),
        placed(painted(fang(1)), vec2(1.8, 18.2), 2.0),
        placed(painted(fang(2)), vec2(13.5, -4.0), 1.8),
        Placed { size: 0.7, ..placed(painted(fang(1)), vec2(33.0, -4.2), 1.8) },
    ];
    around.land = Some(Land {
        beyond: Some(cave_height),
        level: -0.34,
        depth: 0.95,
        bank: 0.30,
        flows: Some(all_of_it),
        decks: vec![],
        rocks: vec![
            ((2, 2), painted(obsidian()).and(obsidian_light().finish(), Skin::Warning, HERE, None)),
            ((3, 2), painted(old_dragon())),
        ],
        bridge: Some(painted(causeway())),
        gate: None,
        speed: 0.0,
    });
    around.drop = 0.34;
    burning(by_fire(), around)
}

fn lair_height(p: Vec2) -> f32 {
    let bump = super::land::bumps(p * 0.7);
    // An island for the dragon, with the shore on three sides of it, and a wall behind it.
    let island = 1.0 - ((p - vec2(13.5, 13.3)) / vec2(4.5, 4.2)).length();
    let wall = p.y - 18.6;
    let shore = -1.05 + 0.75 * (1.2 - (-p.x).max(p.x - 27.0).max(-p.y).max(0.0)).clamp(0.0, 1.0);
    if wall > 0.0 {
        return -0.6 + 1.5 * wall.min(3.0) + 0.3 * bump;
    }
    let is_inside = p.x > 8.5 && p.x < 18.5 && p.y > 8.5;
    if is_inside || p.y > 17.0 { (-1.05f32).max((island * 1.6 + 0.12 * bump).min(0.30)) } else { shore + 0.15 * bump }
}
/// Where the dragon is.
fn crater() -> Draft {
    let mut air = by_fire();
    (air.above, air.lux, air.vignette) = (rgb(0.30, 0.22, 0.46), 250.0, 0.55);
    let mut around = scenery((0..3).map(crust).collect());
    around.gap = 0.16;
    around.fullness = 0.0;
    around.lamp = Some(Lamp { model: painted(brazier()), at: 0.86, colour: rgb(1.0, 0.46, 0.13), strength: 22_000.0, flame: true });
    let fall = || painted(lavafall_rocks()).and(lavafall().finish(), Skin::Ember, HERE, None).shining(v(0.0, 1.2, 1.4), rgb(1.0, 0.34, 0.06), 60_000.0, 9.0);
    around.pieces = vec![
        // The heap that it lies on, and what it has brought here besides.
        Placed { size: 1.12, ..placed(painted(dragon_hoard()), vec2(13.0, 12.9), 0.0) },
        Placed { size: 0.55, turn: 0.5, ..placed(painted(dragon_hoard()), vec2(6.5, 20.4), 0.0) },
        Placed { size: 0.55, turn: -0.5, ..placed(painted(dragon_hoard()), vec2(19.5, 20.4), 0.0) },
        Placed { size: 1.15, ..placed(fall(), vec2(2.0, 20.4), 0.0) },
        Placed { size: 1.15, ..placed(fall(), vec2(24.0, 20.4), 0.0) },
        placed(painted(fang(0)), vec2(-3.2, 14.6), 0.0),
        placed(painted(fang(1)), vec2(29.2, 14.6), 0.0),
        Placed { size: 0.8, ..placed(painted(fang(2)), vec2(-3.3, 5.0), 0.0) },
        Placed { size: 0.8, ..placed(painted(fang(1)), vec2(29.3, 5.0), 0.0) },
    ];
    around.land = Some(Land {
        beyond: Some(lair_height),
        level: -0.34,
        depth: 1.05,
        bank: 0.30,
        flows: None,
        decks: vec![],
        rocks: vec![((2, 2), painted(obsidian()).and(obsidian_light().finish(), Skin::Warning, HERE, None))],
        bridge: Some(painted(causeway())),
        gate: None,
        speed: 0.0,
    });
    around.drop = 0.34;
    burning(air, around)
}

/// Those after the first one.
pub fn drafts() -> Vec<Draft> {
    vec![depths(), crater()]
}

// --- Dragon's Keep, for everybody against everybody ----------------------------------------------

/// Rivers of lava that come down the wall behind the board and go on wherever they leave it.
fn caves(rules: &Rules) -> Fitted {
    let size = arenas::size(rules);
    let mouths = arenas::mouths(rules);
    let mut spots = vec![];
    let up = |x: f32| mouths.iter().any(|(at, out)| out.y > 0.0 && (at.x - x).abs() < 3.4);
    spots.extend(mouths.iter().filter(|(_, out)| out.y > 0.0).map(|(at, _)| thing(0, 1.7).scaled(0.8).at(at.x, size.y + 1.5)));
    let halls = row(&[thing(1, 3.2).scaled(0.8)], vec2(0.0, size.y + 1.5), vec2(size.x, size.y + 1.5));
    spots.extend(halls.into_iter().filter(|p| !up(p.at.x + 0.5)));
    spots.extend(row(&[thing(2, 1.6), thing(4, 1.6), thing(3, 1.6)], vec2(-1.0, size.y + 4.4), vec2(size.x + 1.0, size.y + 4.4)));
    for x in [-3.1, size.x + 3.1] {
        let high = row(&[thing(3, 1.7), thing(5, 1.2), thing(2, 1.7), thing(6, 1.2)], vec2(x, 1.0), vec2(x, size.y + 1.0));
        spots.extend(high.into_iter().filter(|p| !mouths.iter().any(|(at, out)| out.x * x > 0.0 && (at.y - p.at.y - 0.5).abs() < 2.4)));
    }
    spots.extend(row(&[thing(4, 1.4).scaled(0.62), thing(6, 1.6), thing(2, 1.4).scaled(0.55), thing(5, 1.6)], vec2(-2.0, -3.4), vec2(size.x + 2.0, -3.4)));
    let lakes = |p: &Placed<usize>| mouths.iter().any(|(at, out)| out.x != 0.0 && (at.y - p.at.y - 0.5).abs() < 2.4);
    spots.extend(arenas::aside(size, 6.6, 4.2, &[thing(2, 2.0), thing(6, 1.6), thing(4, 2.0), thing(5, 1.6), thing(3, 2.2)]).into_iter().filter(|p| !lakes(p)));
    let beyond = move |p: Vec2| {
        let bump = super::land::bumps(p * 0.8);
        if p.y < 0.0 {
            // They all end in a lake in front.
            return ((p.y + 1.1 + 0.5 * bump) * 0.6).clamp(-1.1, 0.15);
        }
        let is_river = mouths.iter().any(|(at, out)| {
            let (along, aside) = ((p - at).dot(*out), (p - at).perp_dot(*out).abs());
            along > -0.3 && aside < 1.0 + 0.2 * bump && (out.y == 0.0 || along < 1.4)
        });
        if is_river {
            return -1.0;
        }
        let back = (p.y - size.y + 0.2).max(0.0);
        let side = (-p.x - 0.6).max(p.x - size.x - 0.6).max(0.0);
        (0.85 * back.powf(1.25) + 0.7 * side + 0.45 * bump.abs()).min(4.4 + bump)
    };
    Fitted { spots, beyond: Some(Box::new(beyond)), ..default() }
}

/// The caves below the castle.
pub fn arena() -> Draft {
    let stock = vec![
        painted(lavafall_rocks()).and(lavafall().finish(), Skin::Ember, HERE, None).shining(v(0.0, 1.2, 1.4), rgb(1.0, 0.34, 0.06), 46_000.0, 8.0),
        painted(old_hall()).and(hall_light().finish(), Skin::Ember, HERE, None).shining(v(0.0, 1.0, 1.7), rgb(1.0, 0.38, 0.08), 26_000.0, 7.0),
        painted(fang(0)),
        painted(fang(1)),
        painted(fang(2)),
        painted(obsidian()).and(obsidian_light().finish(), Skin::Warning, HERE, None),
        painted(old_dragon()),
    ];
    arenas::fitted(depths(), stock, caves)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..3 {
            for (name, shape) in [("stores", stores(look)), ("parapet", parapet(look)), ("heap", relic_heap(look)), ("spike", spike(look)), ("crust", crust(look)), ("fang", fang(look))] {
                shape.check(name);
            }
        }
        for (name, shape) in [
            ("castle", castle()), ("its windows", castle_light()), ("banner", banner()), ("drawbridge", drawbridge(3.0, 5.0)), ("brazier", brazier()), ("catapult", catapult()), ("statue", statue()),
            ("siege tower", siege_tower()), ("skull", skull()), ("causeway", causeway()), ("obsidian", obsidian()), ("old dragon", old_dragon()), ("hall", old_hall()), ("its light", hall_light()),
            ("lava", lavafall()), ("rocks", lavafall_rocks()), ("hoard", dragon_hoard()),
        ] {
            shape.check_faces(name, 40_000);
        }
    }

    #[test]
    fn the_moat_goes_on_to_both_sides() {
        assert!(yard_height(vec2(-4.0, 14.5)) < -0.5 && yard_height(vec2(30.0, 14.5)) < -0.5);
        assert!(yard_height(vec2(12.0, 16.5)) > -0.1 && lair_height(vec2(13.5, 13.3)) > 0.0 && lair_height(vec2(9.2, 9.2)) < -0.5);
    }
}
