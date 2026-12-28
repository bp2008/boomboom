//! The Midnight Express: its last cars at sunset, the roofs of the others by moonlight, and its engine at dawn. The train
//! stands still, and the country flies past it.

use super::{
    arenas::{self, thing},
    bulwarks,
    Chance,
    models::{STILL, boulder, cactus, polar, v},
    pirates::{CORNER, barrel, chest},
    shape::{Paint, Shape, lit},
    theme::{Air, Draft, Drift, Facing, Fitted, Ground, HERE, Land, Motion, Placed, RawModel, Scenery, Skin, Theme, day, dry, painted, placed, rgb, rubble, scenery},
};
use bevy::prelude::*;
use boomboom_rules::World as Rules;
use std::f32::consts::{PI, TAU};

/// Only the engine is seen all at once. The rest of the train is too long.
pub fn overview(stage: u8) -> Option<Rect> {
    (stage == 2).then(|| Rect::new(-2.6, -2.8, 33.6, 15.6))
}

/// How fast it goes, in tiles a second.
const SPEED: f32 = 15.0;
/// The country beside the track repeats after so many tiles.
const PERIOD: f32 = 84.0;
/// Turns a second of a wheel of this size.
const fn turns(radius: f32) -> f32 {
    SPEED / TAU / radius
}

// --- The country ---------------------------------------------------------------------------------

/// Flies past. `x` is where the left end is at first, and `z` how far behind the middle of the board.
fn passing(shape: impl Fn() -> Shape, slower: f32, at: Vec2, drop: f32) -> Placed<RawModel> {
    let next = Transform::from_xyz(PERIOD, 0.0, 0.0);
    placed(painted(shape()).and(shape().finish(), Skin::Painted, next, None).raised(-drop).moving(Motion::Scroll { speed: SPEED * slower, period: PERIOD }), at, 0.0)
}

/// Poles with wires, and what grows close to the track.
fn wayside(seed: u32, has_poles: bool) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    if has_poles {
        for k in 0..7 {
            let x = 12.0 * k as f32 + 3.0;
            s.rod(v(x, -0.1, 0.0), v(x, 4.3, 0.0), (0.10, 0.075), 7, Paint::Bark, (0.1, 0.9));
            for y in [3.7, 4.05] {
                s.brick(v(x, y, 0.0), v(0.05, 0.05, 0.62), 0.01, STILL, Paint::Bark, (0.2, 1.0));
                for z in [-0.52, 0.52] {
                    s.rod(v(x, y + 0.04, z), v(x, y + 0.16, z), (0.045, 0.035), 6, Paint::Facet, (0.2, 1.0));
                    // The wire to the next pole hangs through.
                    let wire: Vec<(Vec3, f32)> = (0..=8).map(|j| j as f32 / 8.0).map(|t| (v(x + 12.0 * t, y + 0.16 - 0.9 * t * (1.0 - t), z), 0.012)).collect();
                    s.tube(&wire, 4, |_, _| 1.0, |_, _, _, _| (Paint::Rubber, 0.4));
                }
            }
        }
    }
    for k in 0..17 {
        let at = v(PERIOD * (k as f32 + c.range(0.1, 0.9)) / 17.0, 0.0, c.range(-1.8, 1.6));
        let turn = Quat::from_rotation_y(c.range(0.0, TAU));
        if has_poles && (at.x - 3.0).rem_euclid(12.0) < 1.0 {
            continue;
        }
        match k % 4 {
            0 => s.add(&cactus(k % 3, 1.0), Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(c.range(1.2, 2.0)))),
            1 => {
                let size = c.range(0.3, 0.7);
                boulder(&mut s, &mut c, at, v(size, size * 0.7, size), 10, 6, Paint::Mesa);
            }
            _ => {
                for _ in 0..16 {
                    let d = polar(c.range(0.0, TAU), c.range(0.02, 0.22), 0.0);
                    s.leaf(at + d, d * 1.1 + Vec3::Y * c.range(0.2, 0.42), 0.07, Vec3::Y, if k % 8 == 2 { Paint::Straw } else { Paint::Cactus }, (0.2, 0.95));
                }
            }
        }
    }
    s
}

/// Table mountains, and towers of rock, layer on layer.
fn mesas(seed: u32, high: f32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    for k in 0..7 {
        let at = v(12.0 * k as f32 + c.range(1.0, 6.0), -0.5, c.range(-1.5, 1.5));
        let (r, high) = (c.range(1.4, 4.2), high * c.range(0.55, 1.15));
        let long = c.range(1.0, 1.7);
        let mut one = Shape::default();
        let steps = 11;
        let profile: Vec<(f32, f32)> = (0..=steps)
            .flat_map(|k| {
                let t = k as f32 / steps as f32;
                let wide = r * (1.35 - 0.55 * t.powf(0.4)) * if k % 2 == 0 { 1.0 } else { 0.94 };
                [(wide, high * t), (wide * 0.985, high * (t + 0.6 / steps as f32).min(1.0))]
            })
            .chain([(0.0, high)])
            .collect();
        one.turned(&profile, 22, |u, t, _, n| (if t > 0.93 { Paint::Sandstone } else { Paint::Mesa }, lit(0.05, 0.75, n) + 0.13 * ((t * 23.0).sin()) + 0.07 * (u * 30.0).sin()));
        s.add(&one, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(c.range(0.0, PI))).with_scale(v(long, 1.0, 1.0)));
        for _ in 0..4 {
            let size = c.range(0.3, 0.8);
            let a = c.range(0.0, TAU);
            boulder(&mut s, &mut c, at + polar(a, r * 1.5, 0.4), v(size, size * 0.8, size), 10, 6, Paint::Mesa);
        }
    }
    s
}

/// The rails, which look the same everywhere, and the sleepers below them. `z` is that of the middle of the track.
fn rails(from: f32, to: f32, wide: f32) -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        let z = side * wide / 2.0;
        for (y, half) in [(0.05, v((to - from) / 2.0, 0.02, 0.12)), (0.12, v((to - from) / 2.0, 0.06, 0.035)), (0.20, v((to - from) / 2.0, 0.035, 0.075))] {
            s.brick(v((from + to) / 2.0, y, z), half, 0.01, STILL, Paint::Chrome, (0.1, 0.8));
        }
    }
    s
}
fn sleepers(count: usize, wide: f32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1950));
    for k in 0..count {
        s.brick(v(k as f32 * 1.4, 0.0, 0.0), v(0.26, 0.05, wide / 2.0 + 0.7), 0.02, Quat::from_rotation_y(c.range(-0.02, 0.02)), Paint::Bark, (0.05, 0.75));
    }
    s
}
fn track(z: f32, wide: f32, drop: f32) -> Vec<Placed<RawModel>> {
    vec![
        placed(painted(rails(-30.0, 80.0, wide)).raised(-drop), vec2(0.0, z), 0.0),
        placed(painted(sleepers(76, wide)).raised(-drop).moving(Motion::Scroll { speed: SPEED, period: 1.4 }), vec2(-26.0, z), 0.0),
    ]
}

// --- The cars ------------------------------------------------------------------------------------

/// Four wheels in a frame, below the middle of the origin.
fn wheels(radius: f32, wide: f32, y: f32) -> Vec<(Mesh, Transform)> {
    let mut all = vec![];
    for x in [-1.0, 1.0] {
        let mut s = Shape::default();
        for side in [-1.0, 1.0] {
            let z = side * wide / 2.0;
            let mut wheel = Shape::default();
            wheel.turned(&[(radius * 0.88, -0.07), (radius, -0.07), (radius, 0.05), (radius * 1.08, 0.05), (radius * 1.08, 0.09), (radius * 0.86, 0.09), (radius * 0.84, 0.0)], 22, |_, _, _, n| (Paint::Iron, lit(0.15, 0.95, n)));
            wheel.turned(&[(0.0, -0.12), (radius * 0.22, -0.12), (radius * 0.24, 0.12), (0.0, 0.12)], 10, |_, _, _, n| (Paint::Iron, lit(0.15, 0.95, n)));
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0;
                wheel.rod(polar(a, radius * 0.2, 0.0), polar(a, radius * 0.88, 0.0), (0.05, 0.04), 5, Paint::Wagon, (0.2, 1.0));
            }
            s.add(&wheel, Transform::from_xyz(0.0, 0.0, z).with_rotation(Quat::from_rotation_x(PI / 2.0)));
        }
        s.rod(v(0.0, 0.0, -wide / 2.0), v(0.0, 0.0, wide / 2.0), (0.07, 0.07), 7, Paint::Iron, (0.1, 0.8));
        all.push((s.finish(), Transform::from_xyz(x * radius * 1.35, y, 0.0)));
    }
    all
}

/// What is below a floor or a roof: the sides of a car from `from` to `to`, `low` tiles deep, with windows if it is high
/// enough. The floor is `wide` tiles from the front to the back, and its lower left corner is at the origin.
fn body(from: f32, to: f32, wide: f32, low: f32, paint: Paint) -> Shape {
    let mut s = Shape::default();
    let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0);
    let front = 0.25;
    s.brick(v(middle, -low / 2.0 - 0.02, -wide / 2.0), v(half + 0.25, low / 2.0, wide / 2.0 + front), 0.04, STILL, paint, (0.05, 0.75));
    // A line of gold along the top, and one along the bottom.
    for y in [-0.10, -low + 0.12] {
        s.brick(v(middle, y, front), v(half + 0.26, 0.035, 0.03), 0.01, STILL, Paint::Brass, (0.2, 0.95));
    }
    if low > 1.6 {
        let count = ((to - from) / 1.55) as i32;
        for k in 0..count {
            let x = from + (k as f32 + 0.5) * (to - from) / count as f32;
            s.brick(v(x, -0.95, front + 0.01), v(0.52, 0.50, 0.035), 0.02, STILL, Paint::Brass, (0.1, 0.85));
            s.brick(v(x, -0.95, front + 0.03), v(0.44, 0.42, 0.03), 0.01, STILL, Paint::Hollow, (0.3, 0.8));
        }
    } else {
        let count = ((to - from) / 1.1) as i32;
        for k in 0..count {
            let x = from + (k as f32 + 0.5) * (to - from) / count as f32;
            s.brick(v(x, -low / 2.0, front + 0.01), v(0.42, low / 2.0 - 0.20, 0.02), 0.015, STILL, paint, (0.15, 0.95));
        }
    }
    // The steps at both ends, and buffers.
    for (x, side) in [(from, -1.0), (to, 1.0)] {
        for z in [-0.6, 0.6 - wide] {
            s.rod(v(x + side * 0.20, -low * 0.75, z), v(x + side * 0.55, -low * 0.75, z), (0.07, 0.07), 8, Paint::Iron, (0.1, 0.9));
        }
        s.brick(v(x + side * 0.45, -low * 0.8, -wide / 2.0), v(0.35, 0.10, 0.16), 0.03, STILL, Paint::Iron, (0.1, 0.9));
    }
    s
}
fn windows(from: f32, to: f32) -> Shape {
    let mut s = Shape::default();
    let count = ((to - from) / 1.55) as i32;
    for k in 0..count {
        let x = from + (k as f32 + 0.5) * (to - from) / count as f32;
        for side in [-0.21, 0.21] {
            s.brick(v(x + side, -0.95, 0.292), v(0.18, 0.37, 0.02), 0.01, STILL, Paint::Mould, (0.5, 1.0));
        }
    }
    s
}
/// A car with everything that turns.
fn car(from: f32, to: f32, wide: f32, low: f32, paint: Paint, is_lit: bool) -> RawModel {
    let mut all = painted(body(from, to, wide, low, paint));
    if is_lit {
        all = all.and(windows(from, to).finish(), Skin::Lamp, HERE, None);
    }
    for x in [from + 2.2, to - 2.2] {
        for (mesh, at) in wheels(0.42, wide + 0.10, -low - 0.12) {
            all = all.and(mesh, Skin::Painted, Transform::from_xyz(x, 0.0, -wide / 2.0) * at, Some(Motion::Roll(turns(0.42))));
        }
    }
    all
}
fn floor_of(from: f32, to: f32, wide: f32) -> Vec<[Vec2; 2]> {
    vec![[vec2(from - 0.25, -0.25), vec2(from - 0.25, wide + 0.25)], [vec2(to + 0.25, -0.25), vec2(to + 0.25, wide + 0.25)]]
}

/// The low wall in front, and the one behind with its windows. One tile each.
fn panel(look: usize) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.13, 0.0), v(0.50, 0.13, 0.055), 0.015, STILL, Paint::Wagon, (0.15, 0.85));
    s.brick(v(0.0, 0.28, 0.0), v(0.50, 0.030, 0.085), 0.012, STILL, Paint::Brass, (0.2, 1.0));
    if look == 1 {
        s.brick(v(0.0, 0.17, 0.0), v(0.06, 0.17, 0.075), 0.015, STILL, Paint::Timber, (0.2, 0.95));
    }
    s
}
fn back_wall(look: usize) -> Shape {
    let mut s = Shape::default();
    // It stands behind the board and is seen from there, so its front looks inwards, along -z.
    s.brick(v(0.0, 0.28, 0.06), v(0.50, 0.28, 0.06), 0.015, STILL, Paint::Timber, (0.1, 0.85));
    s.brick(v(0.0, 1.32, 0.06), v(0.50, 0.12, 0.08), 0.02, STILL, Paint::Timber, (0.1, 0.9));
    s.brick(v(0.0, 0.58, 0.05), v(0.50, 0.03, 0.10), 0.01, STILL, Paint::Brass, (0.2, 0.95));
    s.brick(v(0.0, 1.46, 0.06), v(0.52, 0.03, 0.12), 0.01, STILL, Paint::Brass, (0.2, 1.0));
    s.brick(v(0.0, 0.28, -0.01), v(0.38, 0.18, 0.02), 0.01, STILL, Paint::Timber, (0.3, 1.0));
    for x in [-0.5, 0.5] {
        s.brick(v(x, 0.75, 0.05), v(0.07, 0.72, 0.09), 0.02, STILL, Paint::Timber, (0.15, 0.95));
    }
    if look < 2 {
        // Curtains, tied back.
        for side in [-1.0, 1.0] {
            s.sheet(8, 8, |u, t| {
                let wide = 0.10 + 0.17 * ((t - 0.35) * 1.4).abs().min(1.0).powf(1.4);
                v(side * (0.43 - wide * (1.0 - u)) * 1.0, 0.62 + 0.60 * t, -0.01 - 0.03 * (u * 16.0).sin())
            }, |_, _, _, n| (Paint::Crimson, lit(0.35, 1.0, n)));
            s.sheet(8, 8, |u, t| {
                let u = 1.0 - u;
                let wide = 0.10 + 0.17 * ((t - 0.35) * 1.4).abs().min(1.0).powf(1.4);
                v(side * (0.43 - wide * (1.0 - u)) * 1.0, 0.62 + 0.60 * t, -0.012 - 0.03 * (u * 16.0).sin())
            }, |_, _, _, n| (Paint::Crimson, lit(0.35, 1.0, n)));
        }
    } else {
        // A lamp instead of a window.
        s.brick(v(0.0, 0.92, 0.06), v(0.46, 0.34, 0.05), 0.02, STILL, Paint::Timber, (0.2, 0.8));
        s.tube(&[(v(0.0, 0.88, 0.0), 0.022), (v(0.0, 0.84, -0.14), 0.022), (v(0.0, 0.96, -0.18), 0.022)], 6, |_, _| 1.0, |_, _, _, n| (Paint::Brass, lit(0.2, 1.0, n)));
        s.turned_at(v(0.0, 0.94, -0.18), &[(0.0, 0.0), (0.05, 0.0), (0.04, 0.02)]);
    }
    s
}
fn wall_lamp() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, 1.05, -0.18), v(0.070, 0.10, 0.070), STILL, 7, Paint::Mould, (1.0, 1.0));
    s
}

/// A tile of the way from one car to the next.
fn gangway() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, -0.04, 0.0), v(0.50, 0.035, 0.48), 0.012, STILL, Paint::Iron, (0.1, 0.6));
    for k in 0..5 {
        s.brick(v(-0.4 + 0.2 * k as f32, 0.0, 0.0), v(0.03, 0.012, 0.42), 0.006, STILL, Paint::Chrome, (0.1, 0.9));
    }
    s
}

// --- On the board --------------------------------------------------------------------------------

/// Suitcases, a crate marked with a star, and sacks of mail.
fn luggage(look: usize) -> Shape {
    let mut s = Shape::default();
    match look {
        0 => {
            for (at, half, turn, paint) in [
                (v(0.0, 0.14, 0.02), v(0.39, 0.13, 0.27), 0.05, Paint::Leather),
                (v(-0.03, 0.38, -0.02), v(0.33, 0.10, 0.24), -0.18, Paint::Wagon),
                (v(0.04, 0.56, 0.0), v(0.25, 0.08, 0.18), 0.25, Paint::Navy),
            ] {
                let turn = Quat::from_rotation_y(turn);
                s.brick(at, half, 0.035, turn, paint, (0.15, 0.95));
                for x in [-0.6, 0.6] {
                    s.brick(at + turn * v(x * half.x, 0.0, 0.0), v(0.025, half.y + 0.008, half.z + 0.008), 0.01, turn, Paint::Straw, (0.2, 0.95));
                }
                s.brick(at + turn * v(0.0, 0.0, half.z + 0.015), v(0.07, 0.018, 0.02), 0.008, turn, Paint::Brass, (0.3, 1.0));
                for (x, y) in [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
                    s.ball(at + turn * v(x * (half.x - 0.02), y * (half.y - 0.02), half.z - 0.02), Vec3::splat(0.036), STILL, 5, Paint::Brass, (0.2, 1.0));
                }
            }
        }
        1 => {
            s.brick(v(0.0, 0.32, 0.0), v(0.38, 0.32, 0.38), 0.02, STILL, Paint::Timber, (0.2, 0.80));
            for y in [0.07, 0.32, 0.57] {
                s.brick(v(0.0, y, 0.0), v(0.395, 0.055, 0.395), 0.012, STILL, Paint::Straw, (0.2, 0.90));
            }
            for k in 0..5 {
                let a = PI / 2.0 + k as f32 * TAU / 5.0;
                s.crystal(v(0.0, 0.32, 0.395), v(0.17 * a.cos(), 0.32 + 0.17 * a.sin(), 0.405), 0.045, Paint::Crimson, (0.4, 1.0));
                s.crystal(v(0.0, 0.645, 0.0), v(0.20 * a.cos(), 0.65, -0.20 * a.sin()), 0.05, Paint::Crimson, (0.4, 1.0));
            }
        }
        _ => {
            for (x, z, r, high) in [(-0.18, 0.06, 0.21, 0.46), (0.20, 0.12, 0.20, 0.40), (0.03, -0.18, 0.22, 0.54)] {
                let mut sack = Shape::default();
                sack.turned(&[(0.0, 0.0), (r * 0.9, 0.01), (r * 1.08, high * 0.30), (r * 0.92, high * 0.68), (r * 0.40, high * 0.86), (r * 0.30, high * 0.90), (r * 0.55, high * 1.06), (0.0, high * 1.0)], 14, |u, _, _, n| (Paint::Canvas, lit(0.05, 0.9, n) - 0.08 * (u * 30.0).sin().abs()));
                sack.tube(&(0..=10).map(|k| (polar(k as f32 * TAU / 10.0, r * 0.36, high * 0.88), 0.022)).collect::<Vec<_>>(), 5, |_, _| 1.0, |_, _, _, n| (Paint::Crimson, lit(0.3, 1.0, n)));
                s.add(&sack, Transform::from_xyz(x, 0.0, z));
            }
        }
    }
    s
}

/// What sticks out of the roofs: a chimney, a lamp with a hood, and a box that has been tied down.
fn roof_thing(look: usize) -> Shape {
    let mut s = Shape::default();
    match look {
        0 => s.turned(&[(0.34, 0.0), (0.34, 0.05), (0.22, 0.09), (0.20, 0.62), (0.34, 0.66), (0.35, 0.72), (0.22, 0.90), (0.0, 0.96)], 20, |_, _, _, n| (Paint::Boiler, lit(0.1, 1.0, n))),
        1 => {
            s.brick(v(0.0, 0.05, 0.0), v(0.36, 0.05, 0.36), 0.02, STILL, Paint::Iron, (0.1, 0.8));
            for k in 0..5 {
                s.turned(&[(0.30, 0.13 + 0.12 * k as f32), (0.34, 0.12 + 0.12 * k as f32), (0.24, 0.21 + 0.12 * k as f32), (0.20, 0.21 + 0.12 * k as f32)], 18, |_, _, _, n| (Paint::Iron, lit(0.1, 1.0, n)));
            }
            s.turned(&[(0.18, 0.1), (0.18, 0.72), (0.30, 0.74), (0.18, 0.86), (0.0, 0.90)], 18, |_, _, _, n| (Paint::Iron, lit(0.0, 0.9, n)));
        }
        _ => {
            s.brick(v(0.0, 0.28, 0.0), v(0.38, 0.28, 0.34), 0.03, STILL, Paint::Wagon, (0.1, 0.8));
            s.brick(v(0.0, 0.58, 0.0), v(0.41, 0.03, 0.37), 0.015, STILL, Paint::Iron, (0.2, 0.9));
            for x in [-0.2, 0.2] {
                s.brick(v(x, 0.30, 0.0), v(0.022, 0.32, 0.375), 0.01, STILL, Paint::Straw, (0.2, 0.95));
            }
        }
    }
    s
}
/// The edge of a roof.
fn gutter(look: usize) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.03, 0.0), v(0.50, 0.035, 0.07), 0.015, STILL, Paint::Iron, (0.1, 0.8));
    if look == 0 {
        s.rod(v(-0.5, 0.14, 0.0), v(0.5, 0.14, 0.0), (0.022, 0.022), 6, Paint::Brass, (0.2, 1.0));
        s.rod(v(0.0, 0.03, 0.0), v(0.0, 0.14, 0.0), (0.02, 0.02), 5, Paint::Brass, (0.2, 1.0));
    } else {
        s.rod(v(-0.5, 0.14, 0.0), v(0.5, 0.14, 0.0), (0.022, 0.022), 6, Paint::Brass, (0.2, 1.0));
    }
    s
}

/// Along the seats of a car, three or four tiles wide and one high: a bar with bottles, and a table for cards.
fn bar_counter(wide: f32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1960));
    let half = wide / 2.0 - 0.10;
    s.brick(v(0.0, 0.30, 0.0), v(half, 0.30, 0.30), 0.03, STILL, Paint::Timber, (0.1, 0.8));
    s.brick(v(0.0, 0.64, 0.0), v(half + 0.05, 0.04, 0.38), 0.02, STILL, Paint::Rings, (0.0, 0.55));
    for k in 0..(wide * 2.0) as i32 {
        let x = -half + 0.25 + 0.5 * k as f32;
        if x < half {
            s.brick(v(x, 0.30, 0.31), v(0.17, 0.20, 0.02), 0.012, STILL, Paint::Timber, (0.3, 1.0));
        }
    }
    s.rod(v(-half, 0.12, 0.42), v(half, 0.12, 0.42), (0.028, 0.028), 7, Paint::Brass, (0.2, 1.0));
    for k in 0..(wide * 3.0) as i32 {
        let at = v(-half + 0.18 + k as f32 * (2.0 * half - 0.36) / (wide * 3.0 - 1.0), 0.68, c.range(-0.22, 0.10));
        match k % 4 {
            3 => s.rod(at, at + Vec3::Y * 0.12, (0.045, 0.055), 8, Paint::Amber, (0.3, 1.0)),
            n => {
                let mut bottle = Shape::default();
                bottle.turned(&[(0.0, 0.0), (0.052, 0.0), (0.055, 0.17), (0.020, 0.23), (0.020, 0.31), (0.0, 0.32)], 9, |_, t, _, n2| (if t > 0.8 { Paint::Straw } else { [Paint::Beryl, Paint::Amber, Paint::Garnet][n as usize] }, lit(0.1, 1.0, n2)));
                s.add(&bottle, Transform::from_translation(at));
            }
        }
    }
    s
}
/// Two tiles wide: crates under a net, or a piano that nobody plays.
fn freight() -> Shape {
    let mut s = Shape::default();
    for (x, y, z, half, turn, paint) in [(-0.45, 0.42, -0.35, 0.42, 0.04, Paint::Timber), (0.48, 0.36, -0.42, 0.36, -0.10, Paint::Straw), (-0.42, 0.33, 0.50, 0.33, -0.08, Paint::Straw), (0.46, 0.40, 0.44, 0.40, 0.09, Paint::Timber), (0.05, 1.02, -0.05, 0.27, 0.45, Paint::Timber)] {
        let turn = Quat::from_rotation_y(turn);
        s.brick(v(x, y, z), Vec3::splat(half), 0.03, turn, paint, (0.15, 0.85));
        for side in [-0.75, 0.75] {
            s.brick(v(x, y, z) + turn * v(side * half, 0.0, 0.0), v(0.05, half + 0.015, half + 0.015), 0.012, turn, Paint::Iron, (0.15, 0.9));
        }
    }
    s.add(&barrel(), Transform::from_xyz(0.0, 0.0, 0.86).with_scale(Vec3::splat(0.72)));
    s
}
/// A window in a roof, three tiles wide, with light below.
fn skylight() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.14, 0.0), v(1.42, 0.14, 0.42), 0.03, STILL, Paint::Wagon, (0.1, 0.8));
    for side in [-1.0, 1.0] {
        let turn = Quat::from_rotation_x(side * 0.72);
        for k in 0..5 {
            s.brick(v(-1.38 + 0.69 * k as f32, 0.40, side * 0.20), v(0.035, 0.03, 0.27), 0.01, turn, Paint::Iron, (0.2, 1.0));
        }
        s.brick(v(0.0, 0.27, side * 0.39), v(1.42, 0.03, 0.03), 0.01, STILL, Paint::Iron, (0.2, 1.0));
    }
    s.brick(v(0.0, 0.56, 0.0), v(1.44, 0.035, 0.05), 0.012, STILL, Paint::Iron, (0.2, 1.0));
    s
}
fn skylight_glow() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.brick(v(0.0, 0.385, side * 0.19), v(1.36, 0.012, 0.25), 0.005, Quat::from_rotation_x(side * 0.72), Paint::Mould, (0.6, 1.0));
    }
    s
}

// --- The engine ----------------------------------------------------------------------------------

/// The coal behind it, two tiles wide and five high.
fn coal() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1970));
    for (at, half) in [(v(0.0, 0.32, 2.38), v(0.98, 0.32, 0.08)), (v(0.0, 0.32, -2.38), v(0.98, 0.32, 0.08)), (v(0.92, 0.32, 0.0), v(0.08, 0.32, 2.40)), (v(-0.92, 0.32, 0.0), v(0.08, 0.32, 2.40))] {
        s.brick(at, half, 0.02, STILL, Paint::Boiler, (0.1, 0.9));
        s.brick(at.with_y(0.66), half.with_y(0.03) + v(0.02, 0.0, 0.02), 0.01, STILL, Paint::Brass, (0.2, 1.0));
    }
    for k in 0..90 {
        let at = v(c.range(-0.75, 0.75), 0.0, c.range(-2.15, 2.15));
        let high = 0.40 + 0.40 * (1.0 - (at.x / 0.9).powi(2)) * (1.0 - (at.z / 2.5).powi(2));
        let size = c.range(0.13, 0.25);
        s.crystal(at + v(0.0, high - size, 0.0), at + v(c.range(-0.1, 0.1), high + size * 0.4, c.range(-0.1, 0.1)), size, if k % 9 == 0 { Paint::Carapace } else { Paint::Coal }, (0.0, 0.75));
    }
    s
}

/// The boiler, eleven tiles long and five wide. It is sunk into the frame, so that one can see who is behind it.
fn boiler() -> Shape {
    let mut s = Shape::default();
    let (left, right) = (-5.45, 5.35);
    let (r, sunk) = (2.35, 1.10);
    // Around its axis, which goes from left to right.
    let round_part = |s: &mut Shape, profile: &[(f32, f32)], paint: &dyn Fn(f32, f32, Vec3) -> (Paint, f32)| {
        let last = profile.len() - 1;
        s.sheet(26, last, |u, t| {
            let (r, x) = profile[(t * last as f32).round() as usize];
            let a = PI * (0.03 + 0.94 * u);
            v(x, r * a.sin() - sunk, r * a.cos())
        }, |u, t, _, n| paint(u, t, n));
    };
    let mut profile = vec![(0.6, left - 0.02), (r * 0.98, left)];
    for k in 0..=10 {
        let x = left.lerp(right - 1.6, k as f32 / 10.0);
        profile.extend([(r, x + 0.02), (r, x + 0.9)]);
    }
    profile.extend([(r, right - 1.5), (r * 0.99, right - 0.12), (r * 0.94, right), (0.0, right + 0.04)]);
    round_part(&mut s, &profile, &|u, t, n| (if t > 0.90 { Paint::Iron } else { Paint::Boiler }, lit(0.05, 1.0, n) - 0.05 * ((u * 26.0) as i32 % 2) as f32));
    // Bands of brass around it.
    for k in 0..6 {
        let x = left + 0.35 + 1.62 * k as f32;
        round_part(&mut s, &[(r - 0.01, x), (r + 0.045, x + 0.02), (r + 0.045, x + 0.14), (r - 0.01, x + 0.16)], &|_, _, n| (Paint::Brass, lit(0.15, 1.0, n)));
    }
    let top = r - sunk;
    // Domes, a bell, and the chimney near the front.
    for (x, wide, high) in [(-2.7, 0.62, 0.72), (0.4, 0.52, 0.62)] {
        let mut dome = Shape::default();
        dome.turned(&[(wide * 1.25, -0.12), (wide * 1.05, 0.05), (wide * 0.92, 0.14), (wide * 0.92, high * 0.6), (wide * 0.62, high * 0.92), (0.0, high)], 22, |_, _, _, n| (Paint::Brass, lit(0.1, 1.0, n)));
        s.add(&dome, Transform::from_xyz(x, top, 0.0));
    }
    let mut chimney = Shape::default();
    chimney.turned(&[(0.62, -0.15), (0.50, 0.05), (0.40, 0.14), (0.36, 0.70), (0.74, 1.35), (0.78, 1.42), (0.72, 1.48), (0.52, 1.48), (0.46, 1.20), (0.0, 1.20)], 24, |_, t, _, n| if t > 0.80 { (Paint::Hollow, 0.5) } else { (if (0.50..0.72).contains(&t) { Paint::Brass } else { Paint::Boiler }, lit(0.05, 1.0, n)) });
    s.add(&chimney, Transform::from_xyz(3.9, top, 0.0));
    for side in [-1.0, 1.0] {
        s.rod(v(-1.15, top + 0.0, side * 0.30), v(-1.15, top + 0.62, side * 0.30), (0.05, 0.04), 7, Paint::Brass, (0.2, 1.0));
        // Rails along both sides, and pipes.
        s.rod(v(left + 0.2, 0.42, side * 2.10), v(right - 0.3, 0.42, side * 2.10), (0.05, 0.05), 7, Paint::Brass, (0.2, 1.0));
        s.tube(&[(v(-2.7, top - 0.1, side * 0.6), 0.07), (v(-1.9, top - 0.32, side * 1.25), 0.07), (v(1.8, top - 0.32, side * 1.25), 0.07), (v(2.6, 0.45, side * 1.95), 0.07)], 8, |_, _| 1.0, |_, _, _, n| (Paint::Copper, lit(0.1, 1.0, n)));
    }
    s.rod(v(-1.15, top + 0.62, -0.32), v(-1.15, top + 0.62, 0.32), (0.04, 0.04), 7, Paint::Brass, (0.2, 1.0));
    let mut bell = Shape::default();
    bell.turned(&[(0.24, 0.0), (0.22, 0.05), (0.14, 0.18), (0.10, 0.28), (0.0, 0.32)], 16, |_, _, _, n| (Paint::Brass, lit(0.1, 1.0, n)));
    s.add(&bell, Transform::from_xyz(-1.15, top + 0.26, 0.0));
    // A star on its nose.
    for k in 0..5 {
        let a = PI / 2.0 + k as f32 * TAU / 5.0;
        s.crystal(v(right + 0.03, 0.38, 0.0), v(right + 0.10, 0.38 + 0.42 * a.sin(), 0.42 * a.cos()), 0.11, Paint::Brass, (0.3, 1.0));
    }
    s
}

/// The front of the engine, right of the board, with its cowcatcher and lamp. Its middle is at the origin.
fn front() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, -0.35, 0.0), v(0.35, 0.32, 5.2), 0.05, STILL, Paint::Wagon, (0.1, 0.9));
    s.brick(v(0.02, -0.02, 0.0), v(0.38, 0.03, 5.25), 0.01, STILL, Paint::Brass, (0.2, 1.0));
    for k in 0..17 {
        let z = -4.4 + 0.55 * k as f32;
        let far = 2.3 * (1.0 - (z / 5.2).abs());
        s.rod(v(0.35, -0.20, z), v(0.65 + far, -1.45, z * 0.94), (0.075, 0.065), 7, Paint::Wagon, (0.15, 1.0));
    }
    for side in [-1.0, 1.0] {
        s.rod(v(0.5, -1.45, side * 4.5), v(3.0, -1.45, 0.0), (0.10, 0.10), 8, Paint::Iron, (0.1, 0.9));
        s.rod(v(0.3, -0.30, side * 3.4), v(0.75, -0.30, side * 3.4), (0.16, 0.16), 12, Paint::Iron, (0.1, 0.9));
    }
    // The lamp.
    s.brick(v(0.05, 0.42, 0.0), v(0.26, 0.42, 0.34), 0.05, STILL, Paint::Boiler, (0.1, 1.0));
    s.rod(v(0.25, 0.52, 0.0), v(0.52, 0.52, 0.0), (0.34, 0.42), 20, Paint::Brass, (0.1, 1.0));
    s
}
fn headlight() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.52, 0.52, 0.0), v(0.55, 0.52, 0.0), (0.35, 0.34), 18, Paint::Mould, (1.0, 1.0));
    s
}
/// A rod that drives its wheels, along the side that can be seen.
fn driving_rod(long: f32) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.0, 0.0), v(long / 2.0, 0.085, 0.045), 0.02, STILL, Paint::Chrome, (0.1, 1.0));
    for x in [-long / 2.0, 0.0, long / 2.0] {
        s.rod(v(x, 0.0, -0.07), v(x, 0.0, 0.09), (0.16, 0.14), 12, Paint::Brass, (0.2, 1.0));
    }
    s
}
fn big_wheel(radius: f32) -> Shape {
    let mut s = Shape::default();
    let mut wheel = Shape::default();
    wheel.turned(&[(radius * 0.86, -0.08), (radius, -0.08), (radius, 0.08), (radius * 0.86, 0.08), (radius * 0.84, 0.0), (radius * 0.86, -0.08)], 32, |_, _, _, n| (Paint::Iron, lit(0.1, 1.0, n)));
    wheel.turned(&[(0.0, -0.14), (radius * 0.20, -0.14), (radius * 0.20, 0.14), (0.0, 0.14)], 14, |_, _, _, n| (Paint::Iron, lit(0.1, 1.0, n)));
    for k in 0..12 {
        let a = k as f32 * TAU / 12.0;
        wheel.rod(polar(a, radius * 0.18, 0.0), polar(a, radius * 0.88, 0.0), (0.065, 0.045), 6, Paint::Wagon, (0.2, 1.0));
    }
    s.add(&wheel, Transform::from_rotation(Quat::from_rotation_x(PI / 2.0)));
    s
}

/// The train that comes the other way, with light in all of its windows.
fn other_train() -> Shape {
    let mut s = Shape::default();
    for k in 0..6 {
        let x = 9.5 * k as f32;
        s.brick(v(x + 4.5, 1.25, 0.0), v(4.4, 1.0, 1.1), 0.12, STILL, Paint::Navy, (0.05, 0.75));
        s.brick(v(x + 4.5, 2.32, 0.0), v(4.5, 0.12, 1.2), 0.05, STILL, Paint::Iron, (0.1, 0.9));
        s.brick(v(x + 4.5, 0.18, 0.0), v(4.2, 0.12, 0.8), 0.04, STILL, Paint::Iron, (0.0, 0.5));
        s.brick(v(x + 4.5, 0.62, 1.11), v(4.4, 0.03, 0.02), 0.01, STILL, Paint::Brass, (0.2, 1.0));
    }
    s
}
fn other_windows() -> Shape {
    let mut s = Shape::default();
    for k in 0..6 {
        for i in 0..7 {
            s.brick(v(9.5 * k as f32 + 0.95 + 1.18 * i as f32, 1.45, 1.10), v(0.38, 0.34, 0.03), 0.01, STILL, Paint::Mould, (0.6, 1.0));
        }
    }
    s
}

// --- The stages ----------------------------------------------------------------------------------

/// What is below everything, and the country to both sides. `back` and `front` are where the train ends there.
/// If there is another track behind the train, `beyond` is how much further away everything has to be for it.
fn country(drop: f32, middle: f32, back: f32, beyond: f32, high: f32) -> Vec<Placed<RawModel>> {
    let mut all = track(middle, 4.4, drop);
    let back = back + beyond;
    all.extend([
        passing(|| wayside(2000, true), 1.0, vec2(-16.0, back + 2.6), drop),
        passing(|| wayside(2001, false), 1.0, vec2(-18.0, back + 5.2), drop),
        passing(|| wayside(2002, false), 1.0, vec2(-17.0, -4.4), drop),
        passing(|| mesas(2003, high), 0.42, vec2(-20.0, back + 11.0), drop),
        passing(|| mesas(2004, high * 1.5), 0.24, vec2(-20.0, back + 19.0), drop),
    ]);
    all
}
fn ride(decks: Vec<Vec<[Vec2; 2]>>, rocks: Vec<((i32, i32), RawModel)>) -> Land<RawModel> {
    Land { beyond: None, level: -1.0, depth: 1.0, bank: 0.4, flows: None, decks, rocks, bridge: Some(painted(gangway())), gate: None, speed: SPEED }
}
fn aboard(air: Air, around: Scenery<RawModel>, floor: Ground<usize>, barriers: [RawModel; 3], sand: Vec3) -> Draft {
    Theme {
        blocks: [0, 1, 2].map(|i| painted(luggage(i))),
        barriers,
        hammered: painted(chest()),
        facing: Facing::Viewer,
        rubble: [rubble(&[7, 3], 0.4), rubble(&[3], 0.35), rubble(&[22, 10], 0.4), rubble(&[3, 4], 0.3), rubble(&[8], 0.9)],
        floor,
        ground: dry(12, sand),
        sky: day(&air),
        air,
        drift: Drift::Nothing,
        critters: None,
        scenery: Some(around),
    }
}

/// Inside of the last cars, whose roofs are not shown.
pub fn cars() -> Draft {
    let air = Air {
        sun: Vec3::new(-7.0, 7.0, 4.5),
        sunlight: rgb(1.0, 0.70, 0.42),
        lux: 640.0,
        above: rgb(0.36, 0.40, 0.76),
        around: rgb(0.90, 0.54, 0.38),
        below: rgb(0.26, 0.15, 0.09),
        strength: 72.0,
        smoke: rgb(0.34, 0.24, 0.20),
        exposure: 1.02,
        saturation: 1.06,
        vignette: 0.40,
    };
    let (wide, drop) = (9.0, 1.45);
    let mut around = scenery(vec![panel(0), panel(1), panel(0)]);
    around.gap = 0.18;
    let lamp = || painted(back_wall(2)).and(wall_lamp().finish(), Skin::Lamp, HERE, None).shining(v(0.0, 1.05, -0.65), rgb(1.0, 0.62, 0.26), 7_000.0, 4.0);
    around.wall = vec![painted(back_wall(0)), painted(back_wall(0)), lamp(), painted(back_wall(0)), painted(back_wall(0)), painted(back_wall(0))];
    around.pieces = country(drop, 4.0, 9.0, 0.0, 4.0);
    for (from, to, paint) in [(0.0, 14.0, Paint::Wagon), (16.0, 29.0, Paint::Navy), (31.0, 45.0, Paint::Wagon)] {
        around.pieces.push(placed(car(from, to, wide, 1.05, paint, false), CORNER, 0.0));
    }
    around.land = Some(ride(
        vec![floor_of(0.0, 14.0, wide), floor_of(16.0, 29.0, wide), floor_of(31.0, 45.0, wide)],
        vec![((3, 1), painted(bar_counter(3.0))), ((4, 1), painted(bar_counter(4.0))), ((2, 2), painted(freight()))],
    ));
    around.drop = drop;
    aboard(air, around, Ground { shine: 0.5, ..dry(8, rgb(0.92, 0.74, 0.62)) }, bulwarks::valve_block(), rgb(1.0, 0.94, 0.90))
}

/// On the roofs, by the light of the moon.
fn roofs() -> Draft {
    let air = Air {
        sun: Vec3::new(-6.0, 9.0, 4.0),
        sunlight: rgb(0.62, 0.78, 1.0),
        lux: 400.0,
        above: rgb(0.20, 0.28, 0.64),
        around: rgb(0.24, 0.28, 0.48),
        below: rgb(0.07, 0.06, 0.08),
        strength: 52.0,
        smoke: rgb(0.12, 0.13, 0.17),
        exposure: 1.10,
        saturation: 1.04,
        vignette: 0.52,
    };
    let (wide, drop) = (7.0, 2.70);
    let mut around = scenery((0..3).map(gutter).collect());
    around.gap = 0.16;
    around.pieces = country(drop, 3.0, 7.0, 4.9, 4.6);
    for (from, to, paint) in [(0.0, 15.0, Paint::Navy), (16.0, 29.0, Paint::Wagon), (30.0, 45.0, Paint::Navy)] {
        around.pieces.push(placed(car(from, to, wide, 2.25, paint, true), CORNER, 0.0));
    }
    // It comes every now and then.
    let other = painted(other_train()).and(other_windows().finish(), Skin::Lamp, HERE, None).shining(v(20.0, 1.6, 2.2), rgb(1.0, 0.70, 0.36), 60_000.0, 12.0);
    around.pieces.extend(track(10.8, 1.5, drop));
    around.pieces.push(placed(other.raised(-drop + 0.18).moving(Motion::Scroll { speed: 38.0, period: 520.0 }), vec2(260.0, 10.8), 0.0));
    around.land = Some(ride(
        vec![floor_of(0.0, 15.0, wide), floor_of(16.0, 29.0, wide), floor_of(30.0, 45.0, wide)],
        vec![
            ((1, 1), painted(roof_thing(0))),
            ((1, 1), painted(roof_thing(1))),
            ((3, 1), painted(skylight()).and(skylight_glow().finish(), Skin::Ember, HERE, None).shining(v(0.0, 0.9, 0.5), rgb(1.0, 0.62, 0.28), 9_000.0, 4.0)),
        ],
    ));
    around.drop = drop;
    aboard(air, around, dry(11, rgb(1.7, 1.75, 1.85)), bulwarks::vent(), rgb(0.92, 0.94, 1.0))
}

/// The engine, while the sun comes up.
fn engine() -> Draft {
    let air = Air {
        sun: Vec3::new(8.0, 6.0, 4.0),
        sunlight: rgb(1.0, 0.78, 0.54),
        lux: 620.0,
        above: rgb(0.38, 0.50, 0.92),
        around: rgb(0.94, 0.62, 0.52),
        below: rgb(0.24, 0.16, 0.12),
        strength: 74.0,
        smoke: rgb(0.40, 0.34, 0.34),
        exposure: 1.0,
        saturation: 1.05,
        vignette: 0.40,
    };
    let (wide, drop) = (11.0, 1.85);
    let mut around = scenery((0..3).map(gutter).collect());
    around.gap = 0.14;
    around.pieces = country(drop, 5.0, 11.0, 4.9, 4.4);
    // For the raiders. See raiders.rs.
    around.pieces.extend(track(10.0 + super::raiders::TRACK, 1.5, drop));
    around.pieces.push(placed(car(0.0, 11.0, wide, 1.05, Paint::Boiler, false), CORNER, 0.0));
    // Its wheels are as high as a house, and what drives them is on the outside.
    let mut chassis = painted(body(13.0, 30.6, wide, 0.55, Paint::Boiler));
    for (k, x) in [15.6, 18.6, 21.6, 24.6].into_iter().enumerate() {
        chassis = chassis.and(big_wheel(1.22).finish(), Skin::Painted, Transform::from_xyz(x, -0.62, 0.38).with_rotation(Quat::from_rotation_z(k as f32 * 0.2)), Some(Motion::Roll(turns(1.22))));
    }
    chassis = chassis.and(driving_rod(9.0).finish(), Skin::Painted, Transform::from_xyz(20.1, -0.62, 0.56), Some(Motion::Crank { speed: turns(1.22), radius: 0.62 }));
    around.pieces.push(placed(chassis, CORNER, 0.0));
    around.pieces.push(placed(
        painted(front()).and(headlight().finish(), Skin::Lamp, HERE, None).shining(v(1.6, 0.6, 0.0), rgb(1.0, 0.86, 0.55), 40_000.0, 9.0),
        vec2(30.65, 5.0),
        0.0,
    ));
    let nose = |x: f32| 0.5 * ((x - 28.0) / 2.7).max(0.0).powi(2);
    let deck = [13.0, 28.0, 29.0, 30.0, 30.7].into_iter().map(|x| [vec2(x - 0.2, -0.25 + 2.2 * nose(x)), vec2(x - 0.2, wide + 0.25 - 2.2 * nose(x))]).collect();
    around.land = Some(ride(vec![floor_of(0.0, 11.0, wide), deck], vec![((2, 5), painted(coal())), ((11, 5), painted(boiler()))]));
    around.drop = drop;
    aboard(air, around, dry(11, rgb(1.65, 1.60, 1.55)), bulwarks::valve_block(), rgb(1.0, 0.95, 0.92))
}

/// Those after the first one.
pub fn drafts() -> Vec<Draft> {
    vec![roofs(), engine()]
}

// --- Midnight Express, for everybody against everybody -------------------------------------------

/// A train for each part of the board between the gaps that go from left to right. It is longer than the board.
fn trains(rules: &Rules) -> Fitted {
    let size = arenas::size(rules);
    // Much of it can be seen beside a high and narrow board.
    let more = (size.y - size.x / 2.0 + 4.0).max(14.0);
    let mut fitted = Fitted::default();
    let cars = arenas::strips(rules, true).into_iter().map(|(from, to)| (from as f32, to as f32));
    let cars: Vec<(f32, f32)> = [(-1.0 - more, -1.0)].into_iter().chain(cars).chain([(size.x + 1.0, size.x + 1.0 + more)]).collect();
    for (k, (front, back)) in arenas::strips(rules, false).into_iter().enumerate() {
        let wide = (back - front) as f32;
        for (i, (from, to)) in cars.iter().enumerate() {
            let paint = if (i + k) % 2 == 0 { Paint::Navy } else { Paint::Wagon };
            fitted.pieces.push(placed(car(*from, *to, wide, 2.25, paint, true), CORNER + vec2(0.0, front as f32), 0.0));
            fitted.decks.push(vec![[vec2(from - 0.25, front as f32 - 0.25), vec2(from - 0.25, back as f32 + 0.25)], [vec2(to + 0.25, front as f32 - 0.25), vec2(to + 0.25, back as f32 + 0.25)]]);
        }
        let middle = (front + back) as f32 / 2.0;
        fitted.spots.extend([thing(0, 0.0).at(0.0, middle), thing(1, 0.0).at(-49.0, middle)]);
    }
    // What sticks out of the roofs that nobody plays on, and the country.
    for (k, (front, back)) in arenas::strips(rules, false).into_iter().enumerate() {
        for (i, x) in [-3.0, -6.0, -9.0, -12.0, size.x + 3.0, size.x + 6.0, size.x + 9.0, size.x + 12.0].into_iter().enumerate() {
            let y = (front + back) as f32 / 2.0 + if (i + k) % 2 == 0 { -1.0 } else { 0.9 };
            fitted.spots.push(thing(8 + (i + k) % 2, 0.0).at(x, y));
        }
    }
    let far = size.y + 4.9;
    fitted.spots.extend([(2, -15.5, far + 2.1), (3, -17.5, far + 4.7), (4, -16.5, -4.0), (5, -19.5, far + 10.5), (6, -19.5, far + 18.5), (0, 0.0, far - 0.6), (1, -49.0, far - 0.6), (7, 260.0, far - 0.6)].map(|(model, x, y)| thing(model, 0.0).at(x, y)));
    fitted
}

/// The roofs of a train at night, or of two or three beside each other.
pub fn arena() -> Draft {
    const DROP: f32 = 2.70;
    let on_track = |shape: Shape| painted(shape).raised(-DROP);
    let past = |shape: &dyn Fn() -> Shape, slower: f32| passing(shape, slower, Vec2::ZERO, DROP).model;
    let other = painted(other_train()).and(other_windows().finish(), Skin::Lamp, HERE, None).shining(v(20.0, 1.6, 2.2), rgb(1.0, 0.70, 0.36), 60_000.0, 12.0);
    let stock = vec![
        on_track(rails(-60.0, 130.0, 1.5)),
        on_track(sleepers(130, 1.5)).moving(Motion::Scroll { speed: SPEED, period: 1.4 }),
        past(&|| wayside(2000, true), 1.0),
        past(&|| wayside(2001, false), 1.0),
        past(&|| wayside(2002, false), 1.0),
        past(&|| mesas(2003, 4.6), 0.42),
        past(&|| mesas(2004, 6.9), 0.24),
        other.raised(-DROP + 0.18).moving(Motion::Scroll { speed: 38.0, period: 520.0 }),
        painted(roof_thing(0)),
        painted(roof_thing(1)),
    ];
    arenas::fitted(roofs(), stock, trains)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..3 {
            for (name, shape) in [("luggage", luggage(look)), ("roof", roof_thing(look)), ("panel", panel(look)), ("wall", back_wall(look)), ("gutter", gutter(look))] {
                shape.check(name);
            }
        }
        for (name, shape) in [
            ("wayside", wayside(1, true)), ("mesas", mesas(1, 4.0)), ("rails", rails(0.0, 9.0, 4.0)), ("sleepers", sleepers(9, 4.0)), ("body", body(0.0, 15.0, 7.0, 2.2, Paint::Navy)), ("windows", windows(0.0, 15.0)),
            ("lamp", wall_lamp()), ("gangway", gangway()), ("bar", bar_counter(4.0)), ("freight", freight()), ("skylight", skylight()), ("its glow", skylight_glow()), ("coal", coal()), ("boiler", boiler()),
            ("front", front()), ("headlight", headlight()), ("rod", driving_rod(9.0)), ("wheel", big_wheel(1.0)), ("other train", other_train()), ("its windows", other_windows()),
        ] {
            shape.check_faces(name, 60_000);
        }
    }
}
