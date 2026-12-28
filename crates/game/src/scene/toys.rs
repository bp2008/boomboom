//! The room of a child, for people who are as tiny as toys: the desk at night with a cat behind it, the carpet with a
//! train on it, and what is at the bottom of the toy box. For whatever moves there see [`super::playthings`].

use super::{
    arenas::{self, row, thing},
    bulwarks,
    Chance,
    models::{STILL, polar, v},
    pirates::CORNER,
    saurs::flow,
    shape::{Paint, Shape, lit, on_ball},
    theme::{Air, Draft, Drift, Facing, Fitted, Gate, Ground, HERE, Land, Placed, RawModel, Rubble, Skin, Theme, day, dry, painted, placed, prop, rgb, rubble, scenery},
};
use bevy::prelude::*;
use boomboom_rules::World as Rules;
use std::f32::consts::{PI, TAU};

pub fn overview(stage: u8) -> Option<Rect> {
    Some(match stage {
        0 => Rect::new(-2.6, -2.2, 28.6, 19.4),
        1 => Rect::new(-2.0, -2.2, 34.0, 20.6),
        _ => Rect::new(-2.2, -2.4, 23.2, 17.6),
    })
}

pub(super) fn even(_: f32, _: f32) -> f32 {
    1.0
}
pub(super) fn glossy(paint: Paint) -> impl Fn(f32, f32, Vec3, Vec3) -> (Paint, f32) {
    move |_, _, _, n| (paint, lit(0.05, 1.0, n))
}
/// A ring that lies flat, or stands if it is turned.
pub(super) fn hoop(s: &mut Shape, at: Vec3, turn: Quat, radius: f32, thick: f32, paint: Paint) {
    let ring: Vec<(Vec3, f32)> = (0..=26).map(|k| if k == 26 { 0.0 } else { k as f32 * TAU / 26.0 }).map(|a| (at + turn * polar(a, radius, 0.0), thick)).collect();
    s.tube(&ring, 9, even, glossy(paint));
}
/// Spins a profile somewhere, in one paint.
pub(super) fn spun(s: &mut Shape, at: Transform, profile: &[(f32, f32)], around: usize, paint: Paint) {
    let mut part = Shape::default();
    part.turned(profile, around, glossy(paint));
    s.add(&part, at);
}
pub(super) fn on(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
/// Flat, along x and y, looking at the viewer.
fn star(s: &mut Shape, at: Vec3, turn: Quat, size: f32, paint: Paint) {
    let corner = |k: usize| {
        let a = PI / 2.0 + k as f32 * PI / 5.0;
        at + turn * (v(a.cos(), a.sin(), 0.0) * size * if k % 2 == 0 { 1.0 } else { 0.45 })
    };
    let middle = at + turn * Vec3::Z * size * 0.12;
    for k in 0..10 {
        s.flat(&[middle, corner(k), corner((k + 1) % 10)], paint, 0.75 + 0.25 * (k % 2) as f32);
    }
}

// --- Letters -------------------------------------------------------------------------------------

/// Those that are written anywhere, in five by seven dots.
fn dots(letter: char) -> [u8; 7] {
    match letter {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        _ => [0b11111; 7],
    }
}
/// A letter as high as 1, upright, its middle at the origin.
pub fn letter(which: char, paint: Paint) -> Shape {
    let mut s = Shape::default();
    let dot = 1.0 / 7.0;
    for (row, bits) in dots(which).into_iter().enumerate() {
        // Dots beside each other are one piece.
        let mut x = 0;
        while x < 5 {
            let long = (x..5).take_while(|k| bits & (0b10000 >> k) != 0).count();
            if long > 0 {
                let middle = (x as f32 + long as f32 / 2.0 - 2.5) * dot;
                s.brick(v(middle, (3.0 - row as f32) * dot, 0.0), v(long as f32 * dot / 2.0, dot / 2.0, 0.05), 0.012, STILL, paint, (0.3, 1.0));
            }
            x += long.max(1);
        }
    }
    s
}

// --- On the tiles --------------------------------------------------------------------------------

/// A wooden cube with a letter on each side that can be seen.
fn letter_cube(look: usize) -> Shape {
    let mut s = Shape::default();
    let frame = [Paint::ToyRed, Paint::ToyBlue, Paint::ToyGreen][look % 3];
    s.brick(v(0.0, 0.37, 0.0), Vec3::splat(0.37), 0.035, STILL, Paint::Beech, (0.15, 0.95));
    let which = ['A', 'B', 'C'][look % 3];
    for (turn, letters) in [(STILL, which), (Quat::from_rotation_x(-PI / 2.0), which), (Quat::from_rotation_y(PI / 2.0), 'O'), (Quat::from_rotation_y(-PI / 2.0), 'T')] {
        let out = |x: f32, y: f32, z: f32| v(0.0, 0.37, 0.0) + turn * v(x, y, z);
        for (x, y, half) in [(0.0, 0.29, v(0.33, 0.035, 0.012)), (0.0, -0.29, v(0.33, 0.035, 0.012)), (0.29, 0.0, v(0.035, 0.26, 0.012)), (-0.29, 0.0, v(0.035, 0.26, 0.012))] {
            s.brick(out(x, y, 0.372), half, 0.008, turn, frame, (0.2, 1.0));
        }
        s.add(&letter(letters, [Paint::ToyBlue, Paint::ToyRed, Paint::ToyOrange][look % 3]), Transform::from_translation(out(0.0, 0.0, 0.37)).with_rotation(turn).with_scale(v(0.44, 0.44, 0.35)));
    }
    s
}
/// Plastic bricks that hold on to each other.
fn studs(look: usize) -> Shape {
    let mut s = Shape::default();
    let paints = [[Paint::ToyRed, Paint::ToyYellow, Paint::ToyBlue], [Paint::ToyGreen, Paint::ToyRed, Paint::ToyYellow]][look % 2];
    let bricks = [(v(0.0, 0.0, 0.0), 0.39, 0.0), (v(-0.02, 0.25, 0.01), 0.38, 0.05), (v(0.08, 0.50, -0.02), 0.27, -0.30)];
    for ((at, wide, turn), paint) in bricks.into_iter().zip(paints) {
        let turn = Quat::from_rotation_y(turn);
        s.brick(at + Vec3::Y * 0.12, v(wide, 0.115, 0.33), 0.018, turn, paint, (0.15, 1.0));
        let count = if wide > 0.3 { 3 } else { 2 };
        for k in 0..count {
            for z in [-0.16, 0.16] {
                let x = (k as f32 - (count - 1) as f32 / 2.0) * 0.245;
                let foot = at + turn * v(x, 0.235, z);
                s.rod(foot, foot + Vec3::Y * 0.045, (0.075, 0.072), 12, paint, (0.15, 1.0));
            }
        }
    }
    s
}
fn dice() -> Shape {
    let mut s = Shape::default();
    for (at, half, turn, paint) in [(v(-0.12, 0.26, 0.08), 0.26, 0.3, Paint::ToyRed), (v(0.20, 0.17, -0.20), 0.17, -0.5, Paint::Bone), (v(0.02, 0.66, 0.02), 0.145, 0.8, Paint::ToyBlue)] {
        let turn = Quat::from_rotation_y(turn);
        s.brick(at, Vec3::splat(half), half * 0.14, turn, paint, (0.2, 1.0));
        let pip = if paint == Paint::Bone { Paint::Coal } else { Paint::Bone };
        let faces: [(Quat, &[(f32, f32)]); 3] = [
            (STILL, &[(-0.5, 0.5), (0.0, 0.0), (0.5, -0.5)]),
            (Quat::from_rotation_x(-PI / 2.0), &[(-0.5, -0.5), (-0.5, 0.5), (0.0, 0.0), (0.5, -0.5), (0.5, 0.5)]),
            (Quat::from_rotation_y(PI / 2.0), &[(-0.4, 0.4), (0.4, -0.4)]),
        ];
        for (face, pips) in faces {
            for (x, y) in pips {
                let spot = at + turn * face * v(x * half, y * half, half);
                s.ball(spot, Vec3::splat(half * 0.17), STILL, 5, pip, (0.3, 0.9));
            }
        }
    }
    s
}
/// Rubber in a paper sleeve, worn at one end.
fn eraser() -> Shape {
    let mut s = Shape::default();
    let turn = Quat::from_rotation_y(0.22);
    s.brick(v(0.0, 0.17, 0.0), v(0.41, 0.17, 0.27), 0.07, turn, Paint::Pink, (0.2, 1.0));
    s.brick(turn * v(0.12, 0.0, 0.0) + Vec3::Y * 0.17, v(0.27, 0.182, 0.282), 0.012, turn, Paint::ToyBlue, (0.15, 0.95));
    s.brick(turn * v(0.12, 0.0, 0.0) + Vec3::Y * 0.17, v(0.27, 0.186, 0.10), 0.012, turn, Paint::Bone, (0.3, 1.0));
    // Another one across it.
    let turn = Quat::from_rotation_y(-0.75);
    s.brick(v(-0.04, 0.46, 0.0), v(0.28, 0.105, 0.17), 0.05, turn, Paint::Bone, (0.2, 1.0));
    s.brick(v(-0.04, 0.46, 0.0) + turn * v(0.09, 0.0, 0.0), v(0.17, 0.115, 0.18), 0.010, turn, Paint::ToyGreen, (0.15, 0.95));
    s
}
/// A block of notes with a clip on it.
fn notes() -> Shape {
    let mut s = Shape::default();
    for k in 0..9 {
        let turn = Quat::from_rotation_y(0.10 + 0.035 * (k as f32 * 1.7).sin());
        s.brick(v(0.0, 0.03 + 0.058 * k as f32, 0.0), v(0.37, 0.027, 0.37), 0.004, turn, if k < 6 { Paint::ToyYellow } else { Paint::Pink }, (0.25, 0.95 - 0.10 * (k % 2) as f32));
    }
    let clip = [(-0.22, -0.10), (0.20, -0.10), (0.27, 0.0), (0.20, 0.10), (-0.24, 0.10), (-0.30, 0.03), (-0.24, -0.04), (0.12, -0.04)];
    let path: Vec<(Vec3, f32)> = clip.into_iter().map(|(x, z)| (Quat::from_rotation_y(0.6) * v(x, 0.0, z) + Vec3::Y * 0.555, 0.018)).collect();
    s.tube(&flow(&path, 4), 7, even, |_, _, _, n| (Paint::Chrome, lit(0.1, 1.0, n)));
    s
}
/// A ball of wool with two needles in it.
fn wool() -> Shape {
    let mut s = Shape::default();
    let middle = v(0.0, 0.36, 0.0);
    s.ball(middle, Vec3::splat(0.33), STILL, 12, Paint::Pink, (0.0, 0.6));
    for k in 0..15 {
        let turn = Quat::from_euler(EulerRot::YXZ, k as f32 * 1.9, 0.5 + 0.35 * (k as f32 * 2.3).sin(), k as f32 * 0.7);
        let r = 0.34 * (1.0 - (0.12 * (k % 3) as f32).powi(2)).sqrt();
        hoop(&mut s, middle + turn * Vec3::Y * 0.12 * ((k % 3) as f32 - 1.0), turn, r - 0.02 * ((k % 3) as f32 - 1.0).abs(), 0.030, if k % 5 == 0 { Paint::Violet } else { Paint::Pink });
    }
    for side in [-1.0, 1.0] {
        s.rod(v(side * 0.28, 0.12, 0.10), v(-side * 0.24, 0.78, -0.08), (0.016, 0.022), 7, Paint::Beech, (0.2, 1.0));
        s.ball(v(-side * 0.25, 0.80, -0.08), Vec3::splat(0.045), STILL, 6, Paint::ToyRed, (0.2, 1.0));
    }
    s
}
fn gift() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.27, 0.0), v(0.36, 0.27, 0.36), 0.02, STILL, Paint::ToyPurple, (0.15, 0.95));
    s.brick(v(0.0, 0.52, 0.0), v(0.385, 0.075, 0.385), 0.02, STILL, Paint::ToyPurple, (0.2, 1.0));
    for (x, z) in [(1.0, 0.0), (0.0, 1.0)] {
        s.brick(v(0.0, 0.30, 0.0), v(0.07 + 0.32 * x, 0.305, 0.07 + 0.32 * z), 0.008, STILL, Paint::ToyYellow, (0.2, 1.0));
    }
    for side in [-1.0, 1.0] {
        s.tube(&flow(&[(v(0.0, 0.60, 0.0), 0.03), (v(side * 0.16, 0.76, 0.04), 0.055), (v(side * 0.27, 0.70, 0.04), 0.060), (v(side * 0.15, 0.61, 0.02), 0.045), (v(0.0, 0.60, 0.0), 0.02)], 5), 8, even, glossy(Paint::ToyYellow));
        s.leaf(v(0.0, 0.61, 0.0), v(side * 0.20, 0.01, 0.26), 0.13, Vec3::Y, Paint::ToyYellow, (0.3, 1.0));
    }
    s
}

/// Everybody's favourite, and nothing can harm it.
pub fn duck() -> Shape {
    let mut s = Shape::default();
    let yellow = Paint::ToyYellow;
    s.sheet(28, 16, |u, t| {
        let d = on_ball(u, t);
        let tail = (-d.z - 0.45).max(0.0);
        v(0.0, 0.24, -0.02) + d * v(0.30, 0.24, 0.37) + Vec3::Y * tail * 0.42
    }, |_, _, _, n| (yellow, lit(0.05, 1.0, n)));
    s.ball(v(0.0, 0.60, 0.15), v(0.20, 0.195, 0.20), STILL, 13, yellow, (0.1, 1.0));
    s.ball(v(0.0, 0.565, 0.35), v(0.105, 0.030, 0.10), Quat::from_rotation_x(-0.12), 8, Paint::ToyOrange, (0.2, 1.0));
    s.ball(v(0.0, 0.530, 0.33), v(0.085, 0.024, 0.075), Quat::from_rotation_x(0.12), 8, Paint::ToyOrange, (0.1, 0.8));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.095, 0.66, 0.315), v(0.040, 0.050, 0.022), STILL, 7, Paint::Bone, (0.6, 1.0));
        s.ball(v(side * 0.092, 0.66, 0.335), v(0.020, 0.028, 0.012), STILL, 6, Paint::Hollow, (0.0, 0.2));
        s.ball(v(side * 0.28, 0.27, -0.06), v(0.055, 0.12, 0.20), Quat::from_rotation_x(0.35), 9, yellow, (0.1, 0.95));
    }
    s
}
/// Instead of a block that somebody has hammered: a box out of cardboard.
fn cardboard() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.30, 0.0), v(0.37, 0.30, 0.36), 0.012, STILL, Paint::Straw, (0.25, 0.95));
    s.brick(v(0.0, 0.602, 0.0), v(0.065, 0.006, 0.365), 0.002, STILL, Paint::Bone, (0.3, 0.9));
    for z in [-1.0, 1.0] {
        s.brick(v(0.0, 0.52, z * 0.361), v(0.065, 0.08, 0.005), 0.002, STILL, Paint::Bone, (0.3, 0.9));
    }
    s
}

// --- Large things on the board -------------------------------------------------------------------

/// Three tiles by three, each of them.
fn cocoa() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (1.02, 0.0), (1.10, 0.08), (1.18, 0.55), (1.20, 1.38), (1.17, 1.44), (1.10, 1.40), (1.08, 1.12), (0.0, 1.12)], 44, |_, t, p, n| {
        if t > 0.86 { (Paint::Bark, 0.30 + 0.10 * (p.x * 4.0).sin() * (p.z * 5.0).cos()) } else { (if (0.62..0.82).contains(&p.y) { Paint::Bone } else { Paint::ToyRed }, lit(0.05, 1.0, n)) }
    });
    // The handle, and what swims on it.
    s.tube(&flow(&[(v(1.10, 1.16, 0.20), 0.12), (v(1.42, 1.10, 0.28), 0.12), (v(1.46, 0.72, 0.28), 0.12), (v(1.12, 0.40, 0.20), 0.12)], 7), 12, even, glossy(Paint::ToyRed));
    for (x, z, turn) in [(-0.35, 0.15, 0.3), (0.30, -0.30, 1.1), (0.15, 0.42, 0.7), (-0.25, -0.48, 0.1), (0.62, 0.20, 0.5)] {
        s.brick(v(x, 1.17, z), v(0.19, 0.12, 0.17), 0.06, Quat::from_rotation_y(turn), Paint::Bone, (0.55, 1.0));
    }
    for k in 0..7 {
        let a = k as f32 * TAU / 7.0 + 0.2;
        star(&mut s, polar(a, 1.225, 0.72), Quat::from_rotation_y(PI / 2.0 - a), 0.15, Paint::ToyYellow);
    }
    s
}
fn piggy() -> Shape {
    let mut s = Shape::default();
    let pink = Paint::Porcelain;
    s.sheet(40, 24, |u, t| v(0.0, 0.98, -0.02) + on_ball(u, t) * v(0.98, 0.84, 1.10), |u, t, _, n| {
        // Flowers on its sides.
        let (a, b) = ((u * 9.0).fract() - 0.5, ((t - 0.30) * 5.0).fract() - 0.5);
        let is_dot = (a * a + b * b).sqrt() < 0.17 && (0.32..0.70).contains(&t);
        (if is_dot { Paint::ToyBlue } else { pink }, lit(0.05, 1.0, n))
    });
    s.rod(v(0.0, 0.98, 0.95), v(0.0, 0.98, 1.32), (0.34, 0.31), 22, pink, (0.1, 1.0));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.12, 1.00, 1.32), v(0.06, 0.09, 0.03), STILL, 7, Paint::Maw, (0.1, 0.8));
        s.ball(v(side * 0.38, 1.36, 0.86), v(0.075, 0.10, 0.06), STILL, 7, Paint::Hollow, (0.0, 0.4));
        s.ball(v(side * 0.40, 1.39, 0.91), Vec3::splat(0.028), STILL, 5, Paint::Bone, (0.9, 1.0));
        s.ball(v(side * 0.56, 1.72, 0.45), v(0.22, 0.27, 0.07), Quat::from_rotation_z(-side * 0.5) * Quat::from_rotation_x(0.5), 10, pink, (0.1, 1.0));
        for z in [-0.55, 0.52] {
            s.rod(v(side * 0.52, 0.0, z), v(side * 0.46, 0.45, z), (0.20, 0.26), 14, pink, (0.05, 0.9));
        }
    }
    let curl: Vec<(Vec3, f32)> = (0..=18).map(|k| k as f32 / 18.0).map(|t| (v(0.11 * (t * 11.0).cos(), 1.05 + 0.11 * (t * 11.0).sin(), -1.05 - 0.32 * t), 0.042)).collect();
    s.tube(&curl, 8, even, glossy(pink));
    // The slot, with a coin in it.
    s.brick(v(0.0, 1.815, 0.0), v(0.055, 0.02, 0.30), 0.01, STILL, Paint::Hollow, (0.0, 0.5));
    s.rod(v(-0.035, 1.93, 0.0), v(0.035, 1.93, 0.0), (0.24, 0.24), 24, Paint::Brass, (0.2, 1.0));
    s
}
/// Two by three: a box of matches, with some of them outside of it.
fn matchbox() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.34, 0.12), v(0.90, 0.34, 1.12), 0.02, STILL, Paint::ToyRed, (0.15, 0.95));
    s.brick(v(0.0, 0.34, 0.12), v(0.915, 0.24, 1.10), 0.01, STILL, Paint::Bark, (0.05, 0.6));
    s.brick(v(0.0, 0.33, -0.28), v(0.82, 0.29, 1.12), 0.02, STILL, Paint::Navy, (0.1, 0.8));
    s.brick(v(0.0, 0.60, -1.24), v(0.74, 0.03, 0.10), 0.01, STILL, Paint::Hollow, (0.0, 0.4));
    s.brick(v(0.0, 0.685, 0.12), v(0.72, 0.006, 0.90), 0.002, STILL, Paint::Bone, (0.4, 1.0));
    star(&mut s, v(0.0, 0.695, 0.10), Quat::from_rotation_x(-PI / 2.0), 0.58, Paint::ToyRed);
    star(&mut s, v(0.0, 0.715, 0.10), Quat::from_rotation_x(-PI / 2.0), 0.34, Paint::ToyYellow);
    for (k, x) in [-0.45, -0.15, 0.18, 0.46].into_iter().enumerate() {
        let (a, b) = (v(x, 0.62, -1.05), v(x + 0.05, 0.66 + 0.05 * (k % 2) as f32, -1.44));
        s.rod(a, b, (0.045, 0.045), 5, Paint::Beech, (0.2, 1.0));
        s.ball(b, v(0.075, 0.075, 0.10), STILL, 7, Paint::Crimson, (0.2, 1.0));
    }
    s
}
/// Five by three: two large books with a globe on them. Nobody would think of walking over that.
fn globe_on_books() -> Shape {
    let mut s = Shape::default();
    let lying = |high: f32, turn: f32| Transform::from_xyz(0.0, high, 0.0).with_rotation(Quat::from_rotation_y(turn - PI / 2.0));
    s.add(&book(v(1.26, 0.34, 2.44), Paint::ToyPurple), lying(0.34, 0.0));
    s.add(&book(v(1.08, 0.26, 2.12), Paint::ToyBlue), lying(0.94, 0.05));
    // A star on the cover, where one can see it.
    star(&mut s, v(-1.35, 1.21, 0.15), Quat::from_rotation_x(-PI / 2.0), 0.42, Paint::ToyYellow);
    s.turned(&[(0.0, 1.20), (0.46, 1.20), (0.42, 1.28), (0.12, 1.34), (0.07, 1.50), (0.0, 1.50)], 32, |_, _, _, n| (Paint::Walnut, lit(0.1, 1.0, n)));
    let (at, r, lean) = (v(0.0, 2.10, 0.0), 0.58, Quat::from_rotation_z(-0.40));
    // Land and sea, as in an old atlas, and snow at both ends.
    s.sheet(48, 26, |u, t| {
        let (a, b) = (if u >= 1.0 { 0.0 } else { u * TAU }, PI * (t - 0.5));
        at + lean * (v(a.cos() * b.cos(), b.sin(), -a.sin() * b.cos()) * r)
    }, |u, t, _, n| {
        let a = u * TAU;
        let land = (a * 2.0 + 0.6).sin() * (t * 7.0 + 0.4).cos() + 0.6 * (a * 3.0 - t * 9.0).sin() + 0.35 * (a * 7.0 + t * 13.0).cos();
        (if !(0.09..0.91).contains(&t) { Paint::Petal } else if land > 0.28 { Paint::ToyGreen } else { Paint::ToyBlue }, lit(0.2, 1.0, n))
    });
    let bow: Vec<(Vec3, f32)> = (0..=24).map(|k| PI * (k as f32 / 24.0 - 0.5)).map(|a| (at + lean * (v(a.cos(), a.sin(), 0.0) * (r + 0.09)), 0.035)).collect();
    s.tube(&bow, 8, |_, _| 1.0, |_, _, _, n| (Paint::Brass, lit(0.2, 1.0, n)));
    for side in [-1.0, 1.0] {
        s.ball(at + lean * (Vec3::Y * side * (r + 0.09)), Vec3::splat(0.06), STILL, 10, Paint::Brass, (0.3, 1.0));
    }
    s
}
/// Two by two.
fn drum() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (0.86, 0.0), (0.86, 0.95), (0.80, 1.0), (0.0, 1.0)], 40, |u, t, _, n| if t > 0.60 { (Paint::Bone, 0.95) } else { (if (u * 12.0) as i32 % 2 == 0 { Paint::ToyRed } else { Paint::ToyBlue }, lit(0.1, 1.0, n)) });
    for y in [0.07, 0.96] {
        hoop(&mut s, v(0.0, y, 0.0), STILL, 0.88, 0.055, Paint::ToyYellow);
    }
    for k in 0..12 {
        let (a, b) = (k as f32 * TAU / 12.0, (k as f32 + 0.5) * TAU / 12.0);
        s.rod(polar(a, 0.89, 0.92), polar(b, 0.89, 0.10), (0.016, 0.016), 5, Paint::Bone, (0.4, 1.0));
        s.rod(polar(a, 0.89, 0.92), polar(b - TAU / 12.0, 0.89, 0.10), (0.016, 0.016), 5, Paint::Bone, (0.4, 1.0));
    }
    for (a, b) in [(v(-0.55, 1.05, 0.55), v(0.35, 1.10, -0.42)), (v(0.58, 1.05, 0.42), v(-0.30, 1.16, -0.20))] {
        s.rod(a, b, (0.030, 0.040), 8, Paint::Beech, (0.2, 1.0));
        s.ball(b, Vec3::splat(0.085), STILL, 8, Paint::Beech, (0.2, 1.0));
    }
    s
}
/// Two by two: cubes on each other, with letters on them.
fn pyramid() -> Shape {
    let mut s = Shape::default();
    for (k, (x, y, z, turn)) in [(-0.47, 0.0, 0.42, 0.08), (0.47, 0.0, 0.45, -0.10), (-0.45, 0.0, -0.46, 0.05), (0.46, 0.0, -0.44, 0.12), (0.02, 0.84, 0.0, 0.45)].into_iter().enumerate() {
        s.add(&letter_cube(k), Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(1.13)));
    }
    s
}
/// Three by two: a castle of wooden blocks.
fn castle() -> Shape {
    let mut s = Shape::default();
    for (x, z, high, paint) in [(-1.10, 0.52, 1.0, Paint::ToyBlue), (1.10, 0.52, 1.0, Paint::ToyBlue), (-1.10, -0.55, 1.25, Paint::ToyGreen), (1.10, -0.55, 1.25, Paint::ToyGreen)] {
        s.rod(v(x, 0.0, z), v(x, high, z), (0.29, 0.29), 20, Paint::Beech, (0.15, 1.0));
        spun(&mut s, on(x, high, z), &[(0.0, 0.0), (0.36, 0.0), (0.36, 0.05), (0.0, 0.62)], 20, paint);
    }
    s.brick(v(0.0, 0.36, 0.56), v(0.82, 0.36, 0.17), 0.02, STILL, Paint::ToyRed, (0.15, 0.95));
    s.brick(v(0.0, 0.42, -0.55), v(0.82, 0.42, 0.17), 0.02, STILL, Paint::ToyYellow, (0.15, 0.95));
    for side in [-1.0, 1.0] {
        s.brick(v(side * 1.12, 0.32, 0.0), v(0.16, 0.32, 0.36), 0.02, STILL, Paint::ToyOrange, (0.15, 0.95));
    }
    // A gate, and somebody's flag on the tower in the middle.
    s.sheet(14, 1, |u, t| v(-0.27 + 0.54 * u, t * (0.30 + 0.22 * (u * PI).sin()), 0.735), |_, _, _, _| (Paint::Hollow, 0.6));
    for k in 0..5 {
        s.brick(v(-0.66 + 0.33 * k as f32, 0.79, 0.56), v(0.10, 0.07, 0.15), 0.015, STILL, Paint::Beech, (0.2, 1.0));
    }
    s.brick(v(0.0, 0.62, 0.0), v(0.42, 0.62, 0.34), 0.02, STILL, Paint::Beech, (0.15, 1.0));
    s.brick(v(0.0, 1.29, 0.0), v(0.48, 0.06, 0.40), 0.02, STILL, Paint::ToyRed, (0.2, 1.0));
    s.rod(v(0.0, 1.35, 0.0), v(0.0, 2.05, 0.0), (0.028, 0.022), 6, Paint::Beech, (0.2, 1.0));
    s.flat(&[v(0.02, 2.03, 0.0), v(0.02, 1.70, 0.0), v(0.50, 1.86, 0.05)], Paint::ToyYellow, 0.95);
    s.flat(&[v(0.50, 1.86, 0.05), v(0.02, 1.70, 0.0), v(0.02, 2.03, 0.0)], Paint::ToyYellow, 0.75);
    s
}
/// Three by two.
fn xylophone() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.brick(v(0.0, 0.20, side * 0.42), v(1.40, 0.10, 0.09), 0.03, Quat::from_rotation_y(side * 0.13), Paint::Beech, (0.15, 1.0));
        for x in [-1.2, 1.2] {
            s.ball(v(x, 0.07, side * (0.42 - 0.12 * x)), Vec3::splat(0.10), STILL, 7, Paint::ToyRed, (0.1, 0.9));
        }
    }
    let paints = [Paint::ToyRed, Paint::ToyOrange, Paint::ToyYellow, Paint::ToyGreen, Paint::ToyBlue, Paint::ToyPurple, Paint::Pink, Paint::ToyRed];
    for (k, paint) in paints.into_iter().enumerate() {
        let x = -1.20 + 0.343 * k as f32;
        let long = 0.88 - 0.055 * k as f32;
        s.brick(v(x, 0.36, 0.0), v(0.145, 0.055, long), 0.03, STILL, paint, (0.2, 1.0));
        for side in [-1.0, 1.0] {
            s.ball(v(x, 0.42, side * (long - 0.17)), v(0.042, 0.026, 0.042), STILL, 5, Paint::Chrome, (0.2, 1.0));
        }
    }
    s.rod(v(-0.95, 0.50, 0.55), v(0.55, 0.56, -0.25), (0.030, 0.030), 8, Paint::Beech, (0.2, 1.0));
    s.ball(v(0.60, 0.57, -0.28), Vec3::splat(0.12), STILL, 9, Paint::ToyBlue, (0.1, 1.0));
    s
}
/// Three by two: a racing car.
fn race_car() -> Shape {
    let mut s = Shape::default();
    let red = Paint::ToyRed;
    s.sheet(26, 22, |u, t| {
        let d = on_ball(u, t);
        let x = d.y;
        // It lies along x: thin at its nose, and wide at the back.
        let wide = if x > 0.0 { 1.0 - 0.45 * x * x } else { 1.0 };
        v(1.42 * x, 0.42 + 0.27 * d.x * wide, 0.46 * d.z * wide)
    }, |_, _, p, n| (if p.z.abs() < 0.11 { Paint::Bone } else { red }, lit(0.05, 1.0, n)));
    s.ball(v(-0.18, 0.66, 0.0), v(0.36, 0.13, 0.25), STILL, 10, Paint::Hollow, (0.2, 0.9));
    s.ball(v(-0.30, 0.86, 0.0), v(0.19, 0.20, 0.19), STILL, 11, Paint::ToyBlue, (0.1, 1.0));
    s.ball(v(-0.18, 0.86, 0.0), v(0.12, 0.07, 0.15), STILL, 7, Paint::Hollow, (0.2, 0.9));
    s.brick(v(-1.30, 0.95, 0.0), v(0.20, 0.03, 0.62), 0.012, Quat::from_rotation_z(0.12), Paint::ToyBlue, (0.2, 1.0));
    for side in [-1.0, 1.0] {
        s.rod(v(-1.18, 0.55, side * 0.30), v(-1.28, 0.93, side * 0.40), (0.035, 0.035), 6, Paint::Chrome, (0.2, 1.0));
        for (x, r) in [(-0.85, 0.40), (0.86, 0.33)] {
            let turn = Transform::from_xyz(x, r, side * 0.70).with_rotation(Quat::from_rotation_x(side * PI / 2.0));
            spun(&mut s, turn, &[(0.0, -0.13), (r * 0.9, -0.13), (r, -0.08), (r, 0.08), (r * 0.9, 0.13), (r * 0.55, 0.13), (r * 0.5, 0.09), (0.0, 0.10)], 24, Paint::Rubber);
            spun(&mut s, turn, &[(r * 0.5, 0.10), (r * 0.45, 0.13), (r * 0.12, 0.12), (0.0, 0.17)], 16, Paint::ToyYellow);
            s.rod(v(x, r, 0.0), v(x, r, side * 0.62), (0.04, 0.04), 6, Paint::Chrome, (0.1, 0.9));
        }
        s.rod(v(-0.85, 0.42, side * 0.42), v(-1.55, 0.50, side * 0.46), (0.05, 0.06), 9, Paint::Chrome, (0.1, 1.0));
    }
    let seven = Quat::from_rotation_x(-PI / 2.0);
    s.ball(v(0.62, 0.655, 0.0), v(0.22, 0.025, 0.19), STILL, 9, Paint::Bone, (0.7, 1.0));
    star(&mut s, v(0.62, 0.685, 0.0), seven, 0.15, Paint::ToyBlue);
    s
}

// --- Around the desk -----------------------------------------------------------------------------

/// The desk itself, and the shelf that the ruler leads to: what is below their edges.
fn slab(from: Vec2, to: Vec2, thick: f32) -> Shape {
    let mut s = Shape::default();
    let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0);
    s.brick(v(middle.x, -thick / 2.0 - 0.015, -middle.y), v(half.x, thick / 2.0, half.y), 0.06, STILL, Paint::Walnut, (0.10, 0.75));
    s.brick(v(middle.x, -0.07, -middle.y), v(half.x + 0.05, 0.05, half.y + 0.05), 0.03, STILL, Paint::Walnut, (0.25, 1.0));
    s
}
/// The board has its own pencils along its edge.
fn pencil(look: usize) -> Shape {
    let mut s = Shape::default();
    let paint = [Paint::ToyYellow, Paint::ToyGreen, Paint::ToyRed][look % 3];
    let r = 0.085;
    if look % 3 == 2 {
        // The end of one, with its eraser, and the point of the next.
        s.rod(v(-0.50, r, 0.0), v(-0.26, r, 0.0), (r, r), 6, paint, (0.2, 1.0));
        s.rod(v(-0.27, r, 0.0), v(-0.14, r, 0.0), (r * 1.04, r * 1.04), 12, Paint::Brass, (0.2, 1.0));
        s.rod(v(-0.15, r, 0.0), v(-0.02, r, 0.0), (r * 0.95, r * 0.80), 12, Paint::Pink, (0.2, 1.0));
        s.rod(v(0.08, r * 0.6, 0.0), v(0.16, r * 0.75, 0.0), (0.012, 0.028), 6, Paint::Coal, (0.2, 0.8));
        s.rod(v(0.16, r * 0.75, 0.0), v(0.34, r, 0.0), (0.028, r), 9, Paint::Beech, (0.2, 1.0));
        s.rod(v(0.34, r, 0.0), v(0.50, r, 0.0), (r, r), 6, Paint::ToyYellow, (0.2, 1.0));
    } else {
        s.rod(v(-0.50, r, 0.0), v(0.50, r, 0.0), (r, r), 6, paint, (0.2, 1.0));
        s.brick(v(0.0, r * 1.86, 0.0), v(0.30, 0.004, 0.018), 0.001, STILL, Paint::Brass, (0.6, 1.0));
    }
    s
}
/// How far the screen leans back, and where its middle is above the desk.
pub const SCREEN_LEANS: f32 = 0.42;
pub const SCREEN: Vec3 = Vec3::new(0.0, 1.62, 0.62);
/// In tiles, where the monitor stands.
pub const MONITOR: Vec2 = Vec2::new(16.2, 16.7);

/// An old one, as deep as it is wide. The words that have to be typed are on it.
fn monitor() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.10, -0.35), v(1.55, 0.10, 1.0), 0.05, STILL, Paint::Bone, (0.05, 0.75));
    s.rod(v(0.0, 0.18, -0.35), v(0.0, 0.42, -0.35), (0.85, 0.62), 26, Paint::Bone, (0.05, 0.6));
    let turn = Quat::from_rotation_x(-SCREEN_LEANS);
    let part = |x: f32, y: f32, z: f32| SCREEN + turn * v(x, y, z);
    s.brick(part(0.0, 0.0, -0.95), v(2.45, 1.05, 0.72), 0.30, turn, Paint::Bone, (0.05, 0.75));
    // A frame around the glass.
    for (x, y, half) in [(0.0, 1.13, v(2.95, 0.17, 0.32)), (0.0, -1.16, v(2.95, 0.22, 0.32)), (2.75, 0.0, v(0.20, 1.0, 0.32)), (-2.75, 0.0, v(0.20, 1.0, 0.32))] {
        s.brick(part(x, y, -0.10), half, 0.07, turn, Paint::Bone, (0.15, 1.0));
    }
    s.brick(part(0.0, 0.0, -0.18), v(2.60, 1.02, 0.10), 0.02, turn, Paint::Hollow, (0.0, 0.8));
    for k in 0..3 {
        s.rod(part(1.75 + 0.32 * k as f32, -1.16, 0.20), part(1.75 + 0.32 * k as f32, -1.16, 0.29), (0.10, 0.09), 14, Paint::Iron, (0.2, 1.0));
    }
    star(&mut s, part(-2.45, -1.16, 0.23), turn, 0.13, Paint::ToyRed);
    for k in 0..6 {
        s.brick(part(-1.4 + 0.56 * k as f32, 1.06, -0.95), v(0.20, 0.02, 0.40), 0.008, turn, Paint::Coal, (0.1, 0.5));
    }
    s
}
/// Its light comes from here.
const LAMP: Vec3 = Vec3::new(2.45, 3.05, 1.25);

fn desk_lamp() -> Shape {
    let mut s = Shape::default();
    let green = Paint::ToyGreen;
    s.turned(&[(0.0, 0.0), (0.95, 0.0), (0.98, 0.08), (0.88, 0.17), (0.30, 0.26), (0.18, 0.34), (0.0, 0.35)], 34, glossy(green));
    let (elbow, head) = (v(-0.45, 2.35, -0.25), v(1.75, 3.55, 0.80));
    s.rod(v(0.0, 0.30, 0.0), elbow, (0.075, 0.075), 10, Paint::Chrome, (0.1, 1.0));
    s.rod(elbow, head, (0.070, 0.070), 10, Paint::Chrome, (0.1, 1.0));
    for at in [v(0.0, 0.36, 0.0), elbow, head] {
        s.ball(at, Vec3::splat(0.16), STILL, 9, Paint::Brass, (0.1, 1.0));
    }
    // The spring that holds it.
    let spring: Vec<(Vec3, f32)> = (0..=60).map(|k| k as f32 / 60.0).map(|t| (v(0.12, 0.62, 0.05).lerp(elbow + v(0.12, -0.35, 0.05), t) + v((t * 75.0).cos(), 0.0, (t * 75.0).sin()) * 0.065, 0.014)).collect();
    s.tube(&spring, 5, even, |_, _, _, n| (Paint::Chrome, lit(0.1, 1.0, n)));
    let mut shade = Shape::default();
    shade.turned(&[(0.80, -0.62), (0.84, -0.60), (0.66, -0.10), (0.32, 0.22), (0.20, 0.42), (0.0, 0.45)], 34, glossy(green));
    shade.turned(&[(0.0, 0.12), (0.28, 0.12), (0.60, -0.12), (0.80, -0.62)], 34, |_, _, _, _| (Paint::Bone, 0.95));
    s.add(&shade, Transform::from_translation(head + v(0.35, -0.12, 0.22)).with_rotation(Quat::from_rotation_z(0.62) * Quat::from_rotation_x(-0.40)));
    s
}
fn bulb() -> Shape {
    let mut s = Shape::default();
    s.ball(LAMP + v(-0.12, 0.10, -0.06), Vec3::splat(0.27), STILL, 11, Paint::Mould, (1.0, 1.0));
    s
}
/// A mug full of pencils, brushes and a pair of scissors.
fn pencil_mug() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(3100));
    s.turned(&[(0.0, 0.0), (0.92, 0.0), (0.96, 0.06), (0.96, 1.62), (0.90, 1.66), (0.85, 1.55), (0.84, 0.9), (0.0, 0.9)], 34, |_, _, p, n| (if (p.y * 3.3).fract() < 0.28 { Paint::Bone } else { Paint::ToyBlue }, lit(0.05, 1.0, n)));
    let paints = [Paint::ToyYellow, Paint::ToyRed, Paint::ToyGreen, Paint::ToyOrange, Paint::ToyPurple, Paint::Pink, Paint::ToyBlue];
    for (k, paint) in paints.into_iter().enumerate() {
        let a = k as f32 * 2.4;
        let (from, to) = (polar(a, 0.30, 0.9), polar(a + 0.2, 0.62 + 0.10 * (k % 3) as f32, 2.35 + c.range(0.0, 0.65)));
        let way = (to - from).normalize();
        s.rod(from, to, (0.095, 0.095), 6, paint, (0.2, 1.0));
        if k % 3 == 2 {
            // A brush.
            s.rod(to, to + way * 0.16, (0.11, 0.10), 10, Paint::Chrome, (0.2, 1.0));
            s.tube(&[(to + way * 0.14, 0.085), (to + way * 0.30, 0.13), (to + way * 0.52, 0.0)], 10, even, glossy(paints[(k + 3) % 7]));
        } else {
            s.rod(to, to + way * 0.26, (0.095, 0.030), 9, Paint::Beech, (0.2, 1.0));
            s.rod(to + way * 0.25, to + way * 0.36, (0.032, 0.004), 7, paint, (0.1, 0.9));
        }
    }
    s
}
/// A book: its spine looks at +x if it lies.
fn book(half: Vec3, cover: Paint) -> Shape {
    let mut s = Shape::default();
    s.brick(v(-0.04, 0.0, 0.0), v(half.x - 0.05, half.y - 0.035, half.z - 0.06), 0.005, STILL, Paint::Bone, (0.25, 0.75));
    for side in [-1.0, 1.0] {
        s.brick(v(0.0, side * (half.y - 0.02), 0.0), v(half.x, 0.025, half.z), 0.01, STILL, cover, (0.15, 1.0));
    }
    s.rod(v(half.x - 0.03, 0.0, -half.z), v(half.x - 0.03, 0.0, half.z), (half.y, half.y), 14, cover, (0.15, 1.0));
    for z in [-0.6, 0.6] {
        s.rod(v(half.x - 0.02, 0.0, half.z * z - 0.04), v(half.x - 0.02, 0.0, half.z * z + 0.04), (half.y + 0.012, half.y + 0.012), 14, Paint::Brass, (0.2, 1.0));
    }
    s
}
fn pile_of_books() -> Shape {
    let mut s = Shape::default();
    let mut y = 0.0;
    for (half, turn, cover) in [(v(1.55, 0.24, 1.10), PI / 2.0 + 0.05, Paint::Crimson), (v(1.40, 0.18, 1.0), PI / 2.0 - 0.14, Paint::ToyGreen), (v(1.30, 0.22, 0.92), PI / 2.0 + 0.10, Paint::Navy)] {
        y += half.y;
        // Their spines are towards the viewer.
        s.add(&book(half, cover), Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_y(-turn)));
        y += half.y;
    }
    s
}
/// Books that stand on the shelf, with their spines to the viewer, up to `wide`.
fn library(seed: u32, wide: f32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    let mut x = 0.0;
    let covers = [Paint::ToyRed, Paint::Navy, Paint::ToyGreen, Paint::ToyPurple, Paint::Leather, Paint::ToyOrange, Paint::ToyBlue];
    let mut k = seed as usize;
    while x < wide {
        let (thick, high) = (c.range(0.16, 0.30), c.range(1.35, 2.05));
        let lean = if k % 5 == 4 { 0.12 } else { 0.0 };
        let turn = Quat::from_rotation_z(lean) * Quat::from_rotation_y(-PI / 2.0) * Quat::from_rotation_x(PI / 2.0);
        s.add(&book(v(0.75, thick, high / 2.0), covers[k * 3 % 7]), Transform::from_xyz(x + thick, high / 2.0, 0.0).with_rotation(turn));
        x += 2.0 * thick + 0.015 + lean * 0.6;
        k += 1;
    }
    s
}
fn alarm_clock() -> Shape {
    let mut s = Shape::default();
    let turn = Quat::from_rotation_x(PI / 2.0 - 0.25);
    let middle = v(0.0, 1.05, 0.0);
    let mut face = Shape::default();
    face.turned(&[(0.0, -0.42), (0.80, -0.42), (0.92, -0.25), (0.92, 0.28), (0.86, 0.36), (0.78, 0.30), (0.0, 0.30)], 36, |_, t, _, n| if t > 0.80 { (Paint::Bone, 0.95) } else { (Paint::ToyRed, lit(0.05, 1.0, n)) });
    for k in 0..12 {
        let a = k as f32 * TAU / 12.0;
        face.brick(polar(a, 0.64, 0.315), v(0.055, 0.012, 0.022), 0.004, Quat::from_rotation_y(-a), Paint::Coal, (0.2, 0.6));
    }
    s.add(&face, Transform::from_translation(middle).with_rotation(turn));
    let hand = |a: f32, long: f32, wide: f32| (middle + turn * v(0.0, 0.345, 0.0), middle + turn * (polar(a, long, 0.345)), wide);
    for (from, to, wide) in [hand(-PI / 2.0, 0.58, 0.028), hand(-PI / 2.0 - 0.02, 0.36, 0.045)] {
        s.rod(from, to, (wide, wide * 0.5), 6, Paint::Coal, (0.1, 0.7));
    }
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.48, 1.95, -0.10), v(0.34, 0.26, 0.34), Quat::from_rotation_z(-side * 0.45), 11, Paint::Brass, (0.1, 1.0));
        s.rod(v(side * 0.45, 0.30, 0.0), v(side * 0.62, 0.0, 0.10), (0.07, 0.10), 8, Paint::Brass, (0.1, 1.0));
    }
    s.rod(v(0.0, 1.85, -0.1), v(0.0, 2.25, -0.1), (0.035, 0.035), 6, Paint::Chrome, (0.1, 1.0));
    s.ball(v(0.0, 2.27, -0.1), v(0.12, 0.08, 0.08), STILL, 7, Paint::Chrome, (0.1, 1.0));
    s
}
fn paper_plane() -> Shape {
    let mut s = Shape::default();
    let (nose, tail) = (v(1.25, 0.32, 0.0), -0.95);
    for side in [-1.0f32, 1.0] {
        let wing = [nose, v(tail, 0.42, side * 0.78), v(tail, 0.36, side * 0.10)];
        let keel = [nose, v(tail, 0.36, side * 0.10), v(tail, 0.02, 0.0)];
        for face in [wing, keel] {
            s.flat(&face, Paint::Bone, 0.95);
            s.flat(&[face[2], face[1], face[0]], Paint::Bone, 0.70);
        }
    }
    s
}
fn crumbs(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(3120 + look as u32));
    match look {
        // A thumbtack, a button, and a marble.
        0 => {
            spun(&mut s, Transform::from_xyz(0.0, 0.10, 0.0).with_rotation(Quat::from_rotation_z(1.9)), &[(0.0, -0.02), (0.02, 0.0), (0.16, 0.02), (0.17, 0.05), (0.09, 0.09), (0.08, 0.20), (0.12, 0.23), (0.0, 0.25)], 16, Paint::ToyRed);
        }
        1 => {
            spun(&mut s, on(0.0, 0.0, 0.0), &[(0.0, 0.0), (0.24, 0.0), (0.26, 0.03), (0.24, 0.06), (0.18, 0.04), (0.0, 0.04)], 20, Paint::ToyBlue);
            for k in 0..4 {
                s.ball(polar(k as f32 * PI / 2.0, 0.06, 0.045), v(0.026, 0.01, 0.026), STILL, 5, Paint::Hollow, (0.0, 0.4));
            }
        }
        2 => s.ball(v(0.0, 0.16, 0.0), Vec3::splat(0.16), STILL, 13, Paint::ToyGreen, (0.0, 1.0)),
        _ => {
            for _ in 0..7 {
                let size = c.range(0.03, 0.07);
                s.ball(v(c.range(-0.3, 0.3), size * 0.7, c.range(-0.3, 0.3)), v(size, size * 0.7, size), STILL, 5, Paint::Straw, (0.2, 1.0));
            }
        }
    }
    s
}
/// Two tiles over the gap, along −z.
fn ruler(long: f32, wide: f32) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.03, -long / 2.0), v(wide / 2.0, 0.045, long / 2.0), 0.02, STILL, Paint::Beech, (0.2, 0.95));
    for k in 1..(long * 8.0) as i32 {
        let tick = if k % 8 == 0 { 0.32 } else if k % 4 == 0 { 0.22 } else { 0.13 };
        s.brick(v(wide / 2.0 - tick / 2.0 - 0.04, 0.078, -(k as f32) / 8.0), v(tick / 2.0, 0.004, 0.010), 0.001, STILL, Paint::Coal, (0.1, 0.5));
    }
    s.brick(v(-wide / 2.0 + 0.04, 0.05, -long / 2.0), v(0.03, 0.035, long / 2.0), 0.008, STILL, Paint::Brass, (0.2, 1.0));
    s
}

pub(super) fn furniture(decks: Vec<Vec<[Vec2; 2]>>, rocks: Vec<((i32, i32), RawModel)>) -> Land<RawModel> {
    Land { beyond: None, level: -1.0, depth: 1.0, bank: 0.4, flows: None, decks, rocks, bridge: None, gate: None, speed: 0.0 }
}
pub(super) fn deck(from: Vec2, to: Vec2) -> Vec<[Vec2; 2]> {
    vec![[from, vec2(from.x, to.y)], [vec2(to.x, from.y), to]]
}
const PLASTIC: [usize; 3] = [23, 24, 25];

/// Late at night, by the light of the lamp.
pub fn desk() -> Draft {
    let air = Air {
        sun: Vec3::new(-6.0, 8.0, 3.0),
        sunlight: rgb(1.0, 0.74, 0.46),
        lux: 400.0,
        above: rgb(0.30, 0.36, 0.72),
        around: rgb(0.44, 0.40, 0.62),
        below: rgb(0.24, 0.14, 0.08),
        strength: 62.0,
        smoke: rgb(0.30, 0.26, 0.26),
        exposure: 1.08,
        saturation: 1.08,
        vignette: 0.55,
    };
    let mut around = scenery((0..3).map(pencil).collect());
    around.gap = 0.14;
    around.fullness = 0.07;
    around.props = (0..4).map(|k| prop(crumbs(k), 0.2, 0.35, 1.0)).collect();
    let lamp = painted(desk_lamp()).and(bulb().finish(), Skin::Lamp, HERE, None).shining(LAMP + v(0.7, -0.5, 0.6), rgb(1.0, 0.74, 0.40), 260_000.0, 17.0);
    around.pieces = vec![
        placed(painted(slab(vec2(-4.6, -1.9), vec2(22.1, 21.0), 0.75)), CORNER, 0.0),
        placed(painted(slab(vec2(24.0, -8.0), vec2(34.0, 26.0), 0.45)), CORNER, 0.0),
        Placed { size: 1.05, ..placed(lamp, vec2(-1.6, 13.6), 1.6) },
        Placed { size: 0.86, ..placed(painted(monitor()), MONITOR, 3.2) },
        Placed { size: 0.88, ..placed(painted(pencil_mug()), vec2(20.6, 16.4), 1.2) },
        Placed { size: 0.95, ..placed(painted(pile_of_books()), vec2(1.7, 16.5), 1.6) },
        Placed { turn: 0.55, ..placed(painted(paper_plane()), vec2(-2.4, 5.4), 1.2) },
        placed(painted(library(3131, 4.2)), vec2(24.4, 11.2), 0.0),
        Placed { size: 0.95, ..placed(painted(alarm_clock()), vec2(26.0, 2.4), 0.0) },
        Placed { size: 0.9, turn: -0.3, ..placed(painted(duck()), vec2(25.4, -0.6), 0.0) },
    ];
    let gate = Gate { model: painted(ruler(2.55, 2.94)).raised(0.0), at: vec2(23.76, 7.0), turn: PI / 2.0, lifted: 0.80, covers: Rect::new(22.0, 6.0, 24.0, 9.0) };
    around.land = Some(Land {
        gate: Some(gate),
        ..furniture(
            vec![deck(vec2(-4.6, -1.9), vec2(22.1, 21.0)), deck(vec2(24.0, -8.0), vec2(34.0, 26.0))],
            vec![((3, 3), painted(cocoa())), ((3, 3), painted(piggy()).sized(v(1.36, 1.15, 1.08))), ((2, 3), painted(matchbox())), ((5, 3), painted(globe_on_books()))],
        )
    });
    around.drop = 6.0;
    Theme {
        blocks: [painted(eraser()), painted(notes()), painted(letter_cube(0))],
        barriers: bulwarks::steel_on_the_desk(),
        hammered: painted(cardboard()),
        facing: Facing::Viewer,
        rubble: [rubble(&[24, 10], 0.4), rubble(&[25, 10], 0.05), rubble(&[3], 0.35), rubble(&[3], 0.15), rubble(&[3, 4], 0.6)],
        floor: Ground { shine: 0.72, ..dry(13, Vec3::ONE) },
        ground: dry(14, rgb(0.20, 0.22, 0.34)),
        sky: day(&air),
        air,
        drift: Drift::Dust,
        critters: None,
        scenery: Some(around),
    }
}

// --- Around the carpet ---------------------------------------------------------------------------

/// A row of dominoes along the edge.
fn dominoes(look: usize) -> Shape {
    let mut s = Shape::default();
    for k in 0..3 {
        let x = -0.333 + 0.333 * k as f32;
        s.brick(v(x, 0.14, 0.0), v(0.055, 0.14, 0.085), 0.014, STILL, if (k + look) % 2 == 0 { Paint::Bone } else { [Paint::ToyRed, Paint::ToyBlue, Paint::ToyGreen][look % 3] }, (0.2, 1.0));
    }
    s
}
/// It sits there and watches. About three tiles high.
fn teddy() -> Shape {
    let mut s = Shape::default();
    let fur = |s: &mut Shape, at: Vec3, radii: Vec3, turn: Quat, paint: Paint| {
        s.sheet(34, 22, |u, t| at + turn * (on_ball(u, t) * radii * (1.0 + 0.018 * (u * 190.0).sin() * (t * 90.0).sin())), move |u, t, _, n| (paint, (lit(0.05, 0.95, n) - 0.10 * (u * 190.0).sin() * (t * 90.0).cos()).clamp(0.0, 1.0)));
    };
    fur(&mut s, v(0.0, 1.0, 0.0), v(1.0, 1.05, 0.85), STILL, Paint::Teddy);
    fur(&mut s, v(0.0, 0.95, 0.30), v(0.72, 0.80, 0.62), STILL, Paint::Straw);
    fur(&mut s, v(0.0, 2.45, 0.12), v(0.86, 0.78, 0.76), STILL, Paint::Teddy);
    fur(&mut s, v(0.0, 2.28, 0.74), v(0.40, 0.31, 0.30), STILL, Paint::Straw);
    s.ball(v(0.0, 2.42, 1.02), v(0.13, 0.09, 0.07), STILL, 9, Paint::Hollow, (0.2, 1.0));
    s.tube(&flow(&[(v(-0.16, 2.17, 1.00), 0.018), (v(-0.05, 2.12, 1.03), 0.020), (v(0.0, 2.24, 1.05), 0.020), (v(0.05, 2.12, 1.03), 0.020), (v(0.16, 2.17, 1.00), 0.018)], 4), 6, even, |_, _, _, _| (Paint::Hollow, 0.5));
    for side in [-1.0, 1.0] {
        fur(&mut s, v(side * 0.68, 3.08, 0.02), v(0.30, 0.30, 0.16), STILL, Paint::Teddy);
        fur(&mut s, v(side * 0.68, 3.08, 0.12), v(0.19, 0.19, 0.09), STILL, Paint::Straw);
        fur(&mut s, v(side * 1.0, 1.35, 0.32), v(0.30, 0.68, 0.32), Quat::from_rotation_z(side * 0.75) * Quat::from_rotation_x(-0.5), Paint::Teddy);
        fur(&mut s, v(side * 0.78, 0.42, 0.95), v(0.40, 0.40, 0.78), Quat::from_rotation_y(side * 0.32), Paint::Teddy);
        fur(&mut s, v(side * 1.02, 0.45, 1.62), v(0.33, 0.36, 0.12), Quat::from_rotation_y(side * 0.32), Paint::Straw);
        // One of its eyes is a button.
        if side > 0.0 {
            spun(&mut s, Transform::from_xyz(0.30, 2.62, 0.80).with_rotation(Quat::from_rotation_x(PI / 2.0 - 0.15) * Quat::from_rotation_z(-0.25)), &[(0.0, 0.0), (0.13, 0.0), (0.14, 0.03), (0.11, 0.05), (0.0, 0.035)], 18, Paint::ToyBlue);
        } else {
            s.ball(v(-0.30, 2.62, 0.80), v(0.105, 0.115, 0.06), STILL, 10, Paint::Hollow, (0.2, 1.0));
            s.ball(v(-0.27, 2.66, 0.86), Vec3::splat(0.026), STILL, 5, Paint::Bone, (1.0, 1.0));
        }
        // A bow tie.
        s.ball(v(side * 0.27, 1.80, 0.74), v(0.27, 0.19, 0.10), Quat::from_rotation_z(side * 0.25), 9, Paint::ToyRed, (0.1, 1.0));
    }
    s.ball(v(0.0, 1.80, 0.80), Vec3::splat(0.10), STILL, 8, Paint::ToyRed, (0.1, 1.0));
    s
}
/// Four tiles wide: its roof, its windows, and its door.
fn dollhouse() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 1.0, 0.0), v(1.75, 1.0, 0.70), 0.03, STILL, Paint::Pink, (0.15, 0.95));
    s.brick(v(0.0, 0.06, 0.05), v(1.90, 0.06, 0.85), 0.02, STILL, Paint::Beech, (0.2, 0.9));
    s.brick(v(0.0, 1.03, 0.02), v(1.80, 0.05, 0.72), 0.02, STILL, Paint::Bone, (0.3, 1.0));
    let (wide, low, top) = (2.05, 1.96, 3.05);
    for z in [-1.0f32, 1.0] {
        let slope = [v(-wide, low, z * 0.95), v(wide, low, z * 0.95), v(wide - 0.45, top, 0.0), v(-wide + 0.45, top, 0.0)];
        let slope = if z > 0.0 { slope } else { [slope[1], slope[0], slope[3], slope[2]] };
        s.flat(&slope, Paint::ToyPurple, 0.70);
        // Tiles on it.
        for row in 0..6 {
            let t = (row as f32 + 0.5) / 6.0;
            let at = v(0.0, low.lerp(top, t) + 0.03, z * 0.95 * (1.0 - t));
            s.brick(at, v(wide - 0.45 * t, 0.018, 0.075), 0.01, Quat::from_rotation_x(z * 0.85), Paint::ToyPurple, (0.4, 1.0));
        }
    }
    for side in [-1.0, 1.0] {
        s.flat(&if side > 0.0 { [v(wide, low, 0.95), v(wide, low, -0.95), v(wide - 0.45, top, 0.0)] } else { [v(-wide, low, -0.95), v(-wide, low, 0.95), v(-wide + 0.45, top, 0.0)] }, Paint::ToyPurple, 0.55);
    }
    for (x, y) in [(-1.05, 1.48), (0.0, 1.48), (1.05, 1.48), (-1.05, 0.55), (1.05, 0.55)] {
        s.brick(v(x, y, 0.71), v(0.33, 0.33, 0.03), 0.01, STILL, Paint::Bone, (0.3, 1.0));
        for side in [-1.0, 1.0] {
            s.brick(v(x + side * 0.43, y, 0.72), v(0.09, 0.32, 0.025), 0.01, STILL, Paint::ToyGreen, (0.3, 1.0));
        }
    }
    s.brick(v(0.0, 0.45, 0.72), v(0.28, 0.45, 0.035), 0.012, STILL, Paint::ToyRed, (0.2, 1.0));
    s.ball(v(0.18, 0.45, 0.78), Vec3::splat(0.04), STILL, 6, Paint::Brass, (0.3, 1.0));
    s.brick(v(1.0, 2.85, -0.25), v(0.18, 0.45, 0.18), 0.02, STILL, Paint::ToyRed, (0.2, 1.0));
    s
}
fn dollhouse_light() -> Shape {
    let mut s = Shape::default();
    for (x, y) in [(-1.05, 1.48), (0.0, 1.48), (1.05, 1.48), (-1.05, 0.55), (1.05, 0.55)] {
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            s.brick(v(x + dx * 0.14, y + dy * 0.14, 0.745), v(0.115, 0.115, 0.012), 0.004, STILL, Paint::Mould, (0.8, 1.0));
        }
    }
    s
}
/// Whose room this is: one of their shoes. Along x, two and a half tiles long.
fn sneaker() -> Shape {
    let mut s = Shape::default();
    let outline = |t: f32| 0.42 + 0.16 * (t * PI).sin() + if t > 0.5 { 0.10 * ((t - 0.5) * PI).sin() } else { 0.0 };
    s.sheet(30, 20, |u, t| {
        // From the heel to the toes, high at the ankle.
        let a = u * TAU;
        let high = if t < 0.45 { 1.15 - 0.25 * t } else { 1.04 - 1.10 * (t - 0.45) };
        let end = (1.0 - (2.0 * t - 1.0).abs().powi(6)).max(0.0).sqrt();
        v(-1.35 + 2.7 * t, 0.20 + (high * 0.5) * (1.0 - a.cos()) * end.max(0.05), outline(t) * a.sin() * end)
    }, |u, t, _, n| (if (0.42..0.58).contains(&u) && t < 0.42 { Paint::Hollow } else if t > 0.86 { Paint::Bone } else { Paint::ToyRed }, lit(0.08, 1.0, n)));
    s.sheet(40, 3, |u, t| {
        let a = u * TAU;
        let x = -a.cos();
        v(1.42 * x, 0.24 * t, (outline((x + 1.0) / 2.0) + 0.05) * a.sin().signum() * a.sin().abs().powf(0.55))
    }, |_, _, _, n| (Paint::Bone, lit(0.3, 1.0, n)));
    for k in 0..4 {
        let x = -0.05 + 0.20 * k as f32;
        let y = 1.05 - 0.17 * k as f32;
        s.rod(v(x, y, -0.26), v(x + 0.10, y, 0.26), (0.045, 0.045), 7, Paint::Bone, (0.3, 1.0));
    }
    for side in [-1.0, 1.0] {
        s.tube(&flow(&[(v(-0.05, 1.08, 0.0), 0.04), (v(0.05, 1.32, side * 0.28), 0.04), (v(0.10, 1.10, side * 0.52), 0.04), (v(0.0, 1.06, side * 0.10), 0.04)], 6), 7, even, glossy(Paint::Bone));
        star(&mut s, v(-0.55, 0.62, side * 0.54), if side > 0.0 { STILL } else { Quat::from_rotation_y(PI) }, 0.26, Paint::Bone);
    }
    s
}
/// With stripes in all colours, from pole to pole.
pub fn beach_ball(radius: f32) -> Shape {
    let mut s = Shape::default();
    s.sheet(36, 20, |u, t| on_ball(u, t) * radius, |u, t, _, n| {
        let paints = [Paint::ToyRed, Paint::Bone, Paint::ToyBlue, Paint::Bone, Paint::ToyYellow, Paint::Bone];
        (if !(0.07..0.93).contains(&t) { Paint::Bone } else { paints[(u * 6.0) as usize % 6] }, lit(0.05, 1.0, n))
    });
    s
}
/// A glass that has fallen over, along −x: its foot is far from the milk that comes out of it.
fn glass() -> Shape {
    let mut s = Shape::default();
    let lies = Transform::from_xyz(0.0, 0.92, 0.0).with_rotation(Quat::from_rotation_x(PI / 2.0 - 0.02));
    spun(&mut s, lies, &[(0.0, -2.3), (0.72, -2.3), (0.76, -2.2), (0.92, 0.55), (0.88, 0.57), (0.72, -2.0), (0.0, -2.0)], 34, Paint::Facet);
    // What is left in it.
    s.sheet(16, 8, |u, t| v((u - 0.5) * 1.5, 0.30 + 0.05 * (u * PI).sin(), -2.0 + 2.9 * t), |_, _, _, _| (Paint::Bone, 1.0));
    s
}
fn crayon(paint: Paint) -> Shape {
    let mut s = Shape::default();
    let r = 0.20;
    s.rod(v(-1.0, r, 0.0), v(0.72, r, 0.0), (r, r), 18, paint, (0.1, 1.0));
    s.rod(v(-0.80, r, 0.0), v(0.55, r, 0.0), (r + 0.015, r + 0.015), 18, paint, (0.3, 1.0));
    for x in [-0.72, 0.46] {
        s.rod(v(x - 0.03, r, 0.0), v(x + 0.03, r, 0.0), (r + 0.02, r + 0.02), 18, Paint::Coal, (0.1, 0.6));
    }
    s.rod(v(0.70, r, 0.0), v(1.06, r, 0.0), (r * 0.82, r * 0.30), 16, paint, (0.1, 1.0));
    s
}

/// Where the milk is, in tiles from the left.
const MILK: f32 = 29.0;
fn milk_height(p: Vec2) -> f32 {
    let bump = super::land::bumps(p * 0.7);
    let wide = 1.05 + 0.12 * bump + 1.5 * ((-1.0 - p.y) / 4.0).clamp(0.0, 1.0);
    let deep = ((wide + 0.25 - (p.x - MILK).abs()) / 0.6).min((19.2 - p.y) / 0.6).clamp(0.0, 1.0);
    -deep * deep * (3.0 - 2.0 * deep)
}
fn milk_flows(p: Vec2) -> bool {
    (p.x - MILK).abs() < 2.4
}

/// A Saturday morning, with the sun in the room.
fn carpet() -> Draft {
    let air = Air {
        sun: Vec3::new(-6.5, 8.0, 4.5),
        sunlight: rgb(1.0, 0.90, 0.70),
        lux: 900.0,
        above: rgb(0.56, 0.66, 0.90),
        around: rgb(0.80, 0.74, 0.68),
        below: rgb(0.26, 0.24, 0.30),
        strength: 92.0,
        smoke: rgb(0.52, 0.48, 0.48),
        exposure: 0.98,
        saturation: 1.10,
        vignette: 0.40,
    };
    let mut around = scenery((0..3).map(dominoes).collect());
    around.gap = 0.18;
    around.fullness = 0.16;
    around.props = vec![
        prop(crumbs(1), 0.1, 0.35, 0.8),
        prop(crumbs(2), 0.3, 0.35, 1.0),
        prop(crumbs(3), 0.1, 0.35, 1.0),
    ];
    let house = painted(dollhouse()).and(dollhouse_light().finish(), Skin::Lamp, HERE, None);
    around.pieces = vec![
        Placed { size: 0.92, turn: 0.15, ..placed(painted(teddy()), vec2(5.2, 18.5), 1.9) },
        Placed { size: 0.92, ..placed(house, vec2(15.0, 18.7), 2.3) },
        placed(painted(beach_ball(1.25)).raised(1.25), vec2(22.4, 18.9), 1.5),
        Placed { opens: Some(Rect::new(27.5, 16.6, 30.5, 19.0)), size: 0.95, ..placed(painted(glass()), vec2(MILK - 0.5, 18.2), 1.6) },
        Placed { turn: 0.25, ..placed(painted(sneaker()), vec2(-1.8, 14.7), 1.7) },
        Placed { turn: -0.35, ..placed(painted(crayon(Paint::ToyOrange)), vec2(6.2, -1.9), 1.0) },
        Placed { turn: 0.20, ..placed(painted(crayon(Paint::ToyPurple)), vec2(9.0, -2.1), 1.0) },
        Placed { turn: 0.9, size: 0.95, ..placed(painted(race_car()), vec2(33.8, 13.2), 1.6) },
        Placed { turn: -0.15, size: 0.8, ..placed(painted(drum()), vec2(33.2, 3.3), 1.3) },
        Placed { turn: 0.5, ..placed(painted(crayon(Paint::ToyGreen)), vec2(20.5, -1.9), 1.0) },
    ];
    around.land = Some(Land {
        beyond: Some(milk_height),
        level: -0.16,
        depth: 0.6,
        bank: 0.22,
        flows: Some(milk_flows),
        ..furniture(vec![], vec![((3, 2), painted(castle())), ((3, 2), painted(xylophone())), ((2, 2), painted(drum())), ((2, 2), painted(pyramid()))])
    });
    around.drop = 0.02;
    let milk = rgb(0.80, 0.78, 0.72);
    Theme {
        blocks: [painted(letter_cube(2)), painted(studs(0)), painted(dice())],
        barriers: bulwarks::steel_on_the_carpet(),
        hammered: painted(cardboard()),
        facing: Facing::Viewer,
        rubble: [rubble(&[3], 0.6), rubble(&PLASTIC, 0.5), rubble(&[23, 24], 0.8), rubble(&[3], 0.15), rubble(&PLASTIC, 0.6)],
        floor: dry(14, Vec3::ONE),
        ground: Ground { texture: None, tint: milk, shine: 0.5, params: Vec4::new(0.0, 0.86, 0.84, 0.79), look: Vec4::new(4.0, 0.12, 0.0, 0.0) },
        sky: day(&air),
        air,
        drift: Drift::Dust,
        critters: None,
        scenery: Some(around),
    }
}

// --- In the box ----------------------------------------------------------------------------------

/// Wooden beads on a string.
fn beads(look: usize) -> Shape {
    let mut s = Shape::default();
    for k in 0..4 {
        let paint = [Paint::ToyRed, Paint::ToyYellow, Paint::ToyBlue, Paint::ToyGreen, Paint::Beech][(k + look * 4) % 5];
        s.ball(v(-0.375 + 0.25 * k as f32, 0.115, 0.0), v(0.118, 0.115, 0.115), STILL, 9, paint, (0.05, 1.0));
    }
    s
}
/// A side of the box, along x, with painted stars on it.
fn side(long: f32, high: f32, seed: u32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    let boards = 5;
    for k in 0..boards {
        let y = (k as f32 + 0.5) * high / boards as f32;
        s.brick(v(0.0, y, 0.0), v(long / 2.0, high / boards as f32 / 2.0 - 0.012, 0.16), 0.03, STILL, Paint::ToyBlue, (0.10 + 0.05 * (k % 2) as f32, 0.80));
    }
    s.brick(v(0.0, high + 0.08, 0.0), v(long / 2.0 + 0.1, 0.09, 0.26), 0.04, STILL, Paint::Beech, (0.2, 1.0));
    for k in 0..(long * 0.62) as i32 {
        let x = -long / 2.0 + 0.8 + k as f32 * (long - 1.6) / (long * 0.62 - 1.0).max(1.0);
        let y = high * c.range(0.30, 0.78);
        star(&mut s, v(x, y, 0.165), Quat::from_rotation_z(c.range(-0.4, 0.4)), c.range(0.20, 0.42), if k % 3 == 1 { Paint::Bone } else { Paint::ToyYellow });
    }
    s
}
/// A tin one, with springs for arms. Three tiles high.
fn robot() -> Shape {
    let mut s = Shape::default();
    let tin = Paint::Silver;
    s.brick(v(0.0, 1.35, 0.0), v(0.72, 0.68, 0.45), 0.06, STILL, tin, (0.1, 1.0));
    s.brick(v(0.0, 2.45, 0.0), v(0.52, 0.42, 0.40), 0.06, STILL, tin, (0.1, 1.0));
    s.rod(v(0.0, 1.98, 0.0), v(0.0, 2.10, 0.0), (0.24, 0.24), 14, Paint::Iron, (0.1, 1.0));
    s.brick(v(0.0, 1.45, 0.45), v(0.50, 0.38, 0.03), 0.015, STILL, Paint::ToyRed, (0.2, 1.0));
    for (k, paint) in [Paint::ToyYellow, Paint::ToyGreen, Paint::ToyBlue].into_iter().enumerate() {
        s.rod(v(-0.28 + 0.28 * k as f32, 1.62, 0.46), v(-0.28 + 0.28 * k as f32, 1.62, 0.54), (0.09, 0.08), 12, paint, (0.2, 1.0));
    }
    for k in 0..4 {
        s.brick(v(-0.27 + 0.18 * k as f32, 1.25, 0.49), v(0.06, 0.13, 0.015), 0.006, STILL, Paint::Bone, (0.3, 1.0));
        s.brick(v(-0.21 + 0.14 * k as f32, 2.25, 0.41), v(0.055, 0.08, 0.015), 0.005, STILL, Paint::Bone, (0.3, 1.0));
    }
    s.rod(v(0.0, 2.86, 0.0), v(0.0, 3.20, 0.0), (0.03, 0.02), 6, Paint::Chrome, (0.2, 1.0));
    s.ball(v(0.0, 3.24, 0.0), Vec3::splat(0.09), STILL, 8, Paint::ToyRed, (0.2, 1.0));
    for side in [-1.0, 1.0] {
        s.rod(v(side * 0.21, 2.55, 0.40), v(side * 0.21, 2.55, 0.47), (0.135, 0.125), 16, Paint::Iron, (0.1, 1.0));
        let arm: Vec<(Vec3, f32)> = (0..=70).map(|k| k as f32 / 70.0).map(|t| (v(side * (0.76 + 0.38 * (t * 1.8).sin()), 1.75 - 0.95 * t, 0.25 * t) + v(0.0, (t * 62.0).cos(), (t * 62.0).sin()) * 0.12, 0.028)).collect();
        s.tube(&arm, 6, even, |_, _, _, n| (Paint::Chrome, lit(0.1, 1.0, n)));
        s.rod(v(side * 1.12, 0.82, 0.25), v(side * 1.14, 0.60, 0.27), (0.16, 0.18), 12, Paint::ToyRed, (0.2, 1.0));
        s.brick(v(side * 0.34, 0.42, 0.0), v(0.20, 0.30, 0.22), 0.03, STILL, Paint::Iron, (0.1, 0.9));
        s.brick(v(side * 0.36, 0.12, 0.10), v(0.27, 0.12, 0.42), 0.04, STILL, Paint::ToyRed, (0.1, 0.95));
    }
    s
}
fn robot_light() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.rod(v(side * 0.21, 2.55, 0.46), v(side * 0.21, 2.55, 0.49), (0.095, 0.09), 14, Paint::Mould, (1.0, 1.0));
    }
    s
}
/// It stands on three fins. Four tiles high.
fn rocket() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.55), (0.50, 0.55), (0.62, 0.75), (0.78, 1.45), (0.74, 2.20), (0.52, 2.95), (0.24, 3.50), (0.0, 3.80)], 32, |_, _, p, n| {
        (if p.y > 2.75 { Paint::ToyRed } else if (p.y * 1.4).fract() < 0.20 { Paint::ToyBlue } else { Paint::Bone }, lit(0.05, 1.0, n))
    });
    s.turned(&[(0.0, 0.32), (0.44, 0.32), (0.36, 0.60), (0.0, 0.62)], 22, glossy(Paint::Iron));
    for k in 0..3 {
        let a = PI / 2.0 + 0.5 + k as f32 * TAU / 3.0;
        let (out, across) = (polar(a, 1.0, 0.0), polar(a + PI / 2.0, 0.045, 0.0));
        let fin = [out * 0.60 + Vec3::Y * 1.45, out * 1.18 + Vec3::Y * 0.55, out * 1.25, out * 1.02, out * 0.55 + Vec3::Y * 0.72];
        let front: Vec<Vec3> = fin.iter().map(|p| *p + across).collect();
        let back: Vec<Vec3> = fin.iter().rev().map(|p| *p - across).collect();
        s.flat(&front, Paint::ToyRed, 0.9);
        s.flat(&back, Paint::ToyRed, 0.6);
        for i in 0..5 {
            let (p, q) = (fin[i], fin[(i + 1) % 5]);
            s.flat(&[p - across, q - across, q + across, p + across], Paint::ToyRed, 0.8);
        }
    }
    let look = Quat::from_rotation_x(PI / 2.0);
    s.add(&{ let mut w = Shape::default(); w.turned(&[(0.0, 0.0), (0.33, 0.0), (0.33, 0.10), (0.25, 0.10), (0.24, 0.05), (0.0, 0.05)], 24, |_, t, _, n| if t > 0.7 { (Paint::Facet, 0.75) } else { (Paint::Brass, lit(0.1, 1.0, n)) }); w }, Transform::from_xyz(0.0, 1.95, 0.70).with_rotation(look));
    s
}
/// The bulbs along the back of the box, and the wire that they hang from.
fn wire(long: f32) -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=60).map(|k| k as f32 / 60.0).map(|t| (hangs(t, long), 0.022)).collect();
    s.tube(&path, 6, even, |_, _, _, n| (Paint::Rubber, lit(0.1, 0.9, n)));
    s
}
fn hangs(t: f32, long: f32) -> Vec3 {
    v(long * (t - 0.5), 2.05 - 0.42 * ((t * 4.0).fract() * PI).sin(), 0.30)
}
fn bulbs(long: f32, colour: usize) -> Shape {
    let mut s = Shape::default();
    for k in (colour..20).step_by(4) {
        let at = hangs((k as f32 + 0.5) / 20.0, long);
        s.ball(at - Vec3::Y * 0.13, v(0.095, 0.13, 0.095), STILL, 8, Paint::Mould, (1.0, 1.0));
    }
    s
}

/// At the bottom of the box, on an old quilt, after dark.
fn toy_box() -> Draft {
    let air = Air {
        sun: Vec3::new(5.0, 9.0, 3.5),
        sunlight: rgb(0.62, 0.70, 1.0),
        lux: 480.0,
        above: rgb(0.30, 0.32, 0.72),
        around: rgb(0.52, 0.36, 0.60),
        below: rgb(0.20, 0.12, 0.16),
        strength: 72.0,
        smoke: rgb(0.26, 0.22, 0.32),
        exposure: 1.08,
        saturation: 1.12,
        vignette: 0.55,
    };
    let mut around = scenery((0..2).map(beads).collect());
    around.gap = 0.16;
    around.fullness = 0.12;
    around.props = vec![
        prop(crumbs(1), 0.1, 0.35, 1.0),
        prop(crumbs(2), 0.3, 0.35, 0.8),
    ];
    let long = 26.4;
    let mut lights = painted(wire(long));
    for (k, colour) in super::theme::BULBS.into_iter().enumerate() {
        lights = lights.and(bulbs(long, k).finish(), Skin::Bulb(k), HERE, None);
        for i in 0..2 {
            let at = hangs((k as f32 + 0.5 + 8.0 * i as f32 + 2.0) / 20.0, long);
            lights = lights.shining(at + v(0.0, -0.2, 0.8), colour, 9_000.0, 5.0);
        }
    }
    let tin = painted(robot()).and(robot_light().finish(), Skin::Lamp, HERE, None).shining(v(0.0, 2.6, 1.0), rgb(1.0, 0.85, 0.50), 9_000.0, 3.0);
    around.pieces = vec![
        placed(painted(side(long, 2.3, 3200)), vec2(10.0, 17.55), 0.0),
        placed(lights, vec2(10.0, 17.55), 0.0),
        Placed { turn: PI / 2.0, ..placed(painted(side(20.6, 2.3, 3201)), vec2(-3.2, 7.3), 0.0) },
        Placed { turn: -PI / 2.0, ..placed(painted(side(20.6, 2.3, 3202)), vec2(23.2, 7.3), 0.0) },
        Placed { turn: PI, ..placed(painted(side(long, 0.55, 3203)), vec2(10.0, -2.9), 0.0) },
        Placed { size: 0.86, turn: 0.25, ..placed(painted(rocket()), vec2(0.0, 15.2), 1.4) },
        Placed { size: 0.80, turn: -0.2, ..placed(tin, vec2(20.4, 15.2), 1.4) },
        Placed { turn: 0.1, ..placed(painted(beach_ball(0.95)).raised(0.95), vec2(6.2, 16.0), 1.1) },
        Placed { size: 0.85, ..placed(painted(drum()), vec2(14.2, 16.1), 1.1) },
        Placed { size: 1.7, turn: 0.35, ..placed(painted(duck()), vec2(-1.6, -1.2), 1.0) },
        Placed { size: 0.95, turn: -0.4, ..placed(painted(pyramid()), vec2(21.6, -0.9), 1.3) },
    ];
    around.land = Some(furniture(vec![deck(vec2(-2.7, -2.4), vec2(23.7, 18.0))], vec![((3, 2), painted(race_car()))]));
    around.drop = 3.0;
    Theme {
        blocks: [painted(wool()), painted(gift()), painted(studs(1))],
        barriers: bulwarks::steel_on_the_carpet(),
        hammered: painted(cardboard()),
        facing: Facing::Viewer,
        rubble: [rubble(&[19], 0.3), Rubble { skins: vec![Skin::Plain(25), Skin::Plain(19)], flat: 0.05 }, rubble(&PLASTIC, 0.5), rubble(&[3], 0.15), rubble(&PLASTIC, 0.6)],
        floor: dry(15, Vec3::ONE),
        ground: dry(8, rgb(0.20, 0.18, 0.22)),
        sky: day(&air),
        air,
        drift: Drift::Dust,
        critters: None,
        scenery: Some(around),
    }
}

/// Those after the first one.
pub fn drafts() -> Vec<Draft> {
    vec![carpet(), toy_box()]
}

// --- Toy Room, for everybody against everybody ---------------------------------------------------

fn on_the_carpet(rules: &Rules) -> Fitted {
    let size = arenas::size(rules);
    let behind = size.y + 2.7;
    let mut spots = row(&[
        thing(1, 2.4).scaled(0.92),
        thing(2, 1.5),
        thing(0, 1.9).scaled(0.92).turned(0.15),
        thing(3, 1.6),
        thing(4, 1.4),
        thing(5, 1.7).turned(-0.2),
        thing(6, 1.6).turned(0.1),
    ], vec2(-1.5, behind), vec2(size.x + 1.5, behind));
    spots.extend(row(&[thing(8, 1.6).scaled(0.95).turned(0.9), thing(9, 1.2).scaled(0.8).turned(-0.15), thing(11, 1.0).turned(0.4)], vec2(size.x + 2.4, 0.0), vec2(size.x + 2.4, size.y + 0.5)));
    spots.extend(row(&[thing(7, 1.7).turned(0.25), thing(12, 1.0).turned(-0.4), thing(9, 1.2).scaled(0.8)], vec2(-2.5, 0.0), vec2(-2.5, size.y + 0.5)));
    spots.extend(row(&[thing(13, 1.5).turned(-0.35), thing(14, 1.5).turned(0.2), thing(11, 0.8).turned(0.3), thing(15, 1.5).turned(0.5), thing(12, 0.8).turned(-0.3)], vec2(0.0, -1.9), vec2(size.x, -1.9)));
    spots.extend(arenas::aside(size, 6.8, 4.9, &[thing(2, 2.4), thing(1, 2.6).turned(0.3), thing(0, 2.3).turned(-0.2), thing(11, 1.4).turned(0.5), thing(5, 2.4).turned(0.4), thing(9, 1.8), thing(3, 2.3), thing(8, 2.0).turned(2.2), thing(13, 1.6), thing(4, 2.0), thing(6, 2.1)]));
    Fitted { spots, beyond: Some(Box::new(|_| 0.0)), ..default() }
}

/// The carpet, with a railway on it.
pub fn arena() -> Draft {
    let stock = vec![
        painted(teddy()),
        painted(dollhouse()).and(dollhouse_light().finish(), Skin::Lamp, HERE, None),
        painted(beach_ball(1.25)).raised(1.25),
        painted(castle()),
        painted(pyramid()),
        painted(xylophone()),
        painted(robot()).and(robot_light().finish(), Skin::Lamp, HERE, None),
        painted(sneaker()),
        painted(race_car()),
        painted(drum()),
        painted(rocket()),
        painted(letter_cube(0)),
        painted(letter_cube(1)),
        painted(crayon(Paint::ToyOrange)),
        painted(crayon(Paint::ToyPurple)),
        painted(crayon(Paint::ToyGreen)),
    ];
    let mut own = arenas::fitted(carpet(), stock, on_the_carpet);
    own.ground = dry(14, rgb(0.42, 0.42, 0.44));
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..4 {
            for (name, shape) in [("cube", letter_cube(look)), ("studs", studs(look)), ("pencil", pencil(look)), ("crumbs", crumbs(look)), ("dominoes", dominoes(look)), ("beads", beads(look)), ("bulbs", bulbs(20.0, look))] {
                shape.check(name);
            }
        }
        for (name, shape) in [
            ("dice", dice()), ("eraser", eraser()), ("notes", notes()), ("wool", wool()), ("gift", gift()),
            ("duck", duck()), ("cardboard", cardboard()),
        ] {
            shape.check_faces(name, 16_000);
        }
        for (name, shape) in [
            ("cocoa", cocoa()), ("piggy", piggy()), ("matches", matchbox()), ("globe", globe_on_books()), ("drum", drum()), ("pyramid", pyramid()), ("castle", castle()), ("xylophone", xylophone()), ("car", race_car()),
            ("slab", slab(Vec2::ZERO, vec2(20.0, 10.0), 0.5)), ("monitor", monitor()), ("lamp", desk_lamp()), ("bulb", bulb()), ("mug", pencil_mug()), ("pile", pile_of_books()), ("library", library(3131, 4.0)), ("clock", alarm_clock()),
            ("plane", paper_plane()), ("ruler", ruler(2.5, 3.0)), ("teddy", teddy()), ("house", dollhouse()), ("its light", dollhouse_light()), ("sneaker", sneaker()), ("ball", beach_ball(1.0)), ("glass", glass()),
            ("crayon", crayon(Paint::ToyRed)), ("side", side(20.0, 2.0, 1)), ("robot", robot()), ("its eyes", robot_light()), ("rocket", rocket()), ("wire", wire(20.0)),
        ] {
            shape.check_faces(name, 60_000);
        }
    }
}
