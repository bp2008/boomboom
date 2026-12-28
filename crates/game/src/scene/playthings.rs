//! What moves in the toy room: the keys of the desk and the words on its screen, the cat behind it, the train on its
//! rails, a bridge out of pieces of a puzzle, and the jack-in-the-box. Then its tin soldiers and its mice.

use super::{
    creatures::{Limb, Parts},
    foes::Doing,
    fx::Fx,
    kit::{Kit, Metal, turn_to},
    models::{STILL, polar, v},
    saurs::flow,
    shape::{Paint, Shape, lit, on_ball},
    stage::{Stage, solid, turn_between},
    toys::{self, beach_ball},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{Act, CARS, Coop, Dir, ItemKind, Jack, Level, Loco, Pos, Strike, StrikeKind, World as Rules};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

fn even(_: f32, _: f32) -> f32 {
    1.0
}
fn glossy(paint: Paint) -> impl Fn(f32, f32, Vec3, Vec3) -> (Paint, f32) {
    move |_, _, _, n| (paint, lit(0.05, 1.0, n))
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// --- The desk ------------------------------------------------------------------------------------

/// So high that one can see it, and so low that one can stand on it.
fn key_cap() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.020, 0.0), v(0.475, 0.020, 0.475), 0.010, STILL, Paint::Coal, (0.1, 0.7));
    s.brick(v(0.0, 0.055, 0.0), v(0.430, 0.035, 0.430), 0.030, STILL, Paint::Bone, (0.1, 0.95));
    s
}
const LETTERS: [char; 6] = ['B', 'O', 'M', 'S', 'T', 'R'];

/// Its head, seen from the front, about three tiles wide.
fn cat_head() -> Shape {
    let mut s = Shape::default();
    let fur = |u: f32, t: f32, p: Vec3, n: Vec3| {
        // Stripes from the forehead to the back, and white around its mouth.
        let is_white = p.z > 0.70 && p.y < -0.12 && p.x.abs() < 0.75;
        let stripe = (p.x * 6.5).sin() > 0.35 && p.y > 0.42 || (p.y * 7.5 + p.x.abs() * 2.0).sin() > 0.62 && p.x.abs() > 0.85;
        let tuft = 0.10 * (u * 260.0).sin() * (t * 120.0).sin();
        (if is_white { Paint::Bone } else if stripe { Paint::Rust } else { Paint::Ginger }, (lit(0.08, 0.95, n) + tuft).clamp(0.0, 1.0))
    };
    s.sheet(56, 34, |u, t| {
        let d = on_ball(u, t);
        let cheek = 1.0 + 0.10 * (1.0 - (d.y + 0.25).abs() * 2.0).max(0.0) * d.x.abs();
        d * v(1.42 * cheek, 1.12, 1.10)
    }, fur);
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.27, -0.36, 0.98), v(0.34, 0.25, 0.25), STILL, 12, Paint::Bone, (0.2, 1.0));
        // Ears, pink inside.
        for (size, z, paint) in [(1.0, 0.0, Paint::Ginger), (0.68, 0.075, Paint::Pink)] {
            s.sheet(16, 10, |u, t| {
                let a = if u >= 1.0 { 0.0 } else { u * TAU };
                let r = (1.0 - t) * size;
                v(side * (0.86 + 0.20 * t), 0.72 + 0.92 * t * (0.6 + 0.4 * size), 0.05 + z) + v(0.46 * r * a.cos(), -0.10 * r * a.cos() * side, 0.17 * r * a.sin())
            }, |_, t, _, n| (paint, lit(0.10, 1.0, n) * (0.7 + 0.3 * t)));
        }
        for k in 0..3 {
            let from = v(side * 0.42, -0.36 - 0.08 * k as f32, 1.14);
            let to = from + v(side * 1.25, 0.22 - 0.24 * k as f32, -0.12);
            s.tube(&flow(&[(from, 0.014), (from.lerp(to, 0.5) + Vec3::Y * 0.06, 0.011), (to, 0.003)], 5), 5, even, |_, _, _, _| (Paint::Bone, 0.95));
        }
        s.tube(&flow(&[(v(0.0, -0.30, 1.24), 0.022), (v(side * 0.10, -0.42, 1.22), 0.022), (v(side * 0.27, -0.42, 1.19), 0.016)], 4), 6, even, |_, _, _, _| (Paint::Hollow, 0.7));
    }
    s.ball(v(0.0, -0.16, 1.20), v(0.14, 0.09, 0.08), STILL, 9, Paint::Porcelain, (0.1, 0.9));
    s
}
fn cat_eyes() -> [Shape; 2] {
    let (mut ball, mut slit) = (Shape::default(), Shape::default());
    for side in [-1.0, 1.0] {
        ball.ball(v(side * 0.52, 0.14, 0.89), v(0.30, 0.25, 0.15), Quat::from_rotation_y(side * 0.42), 14, Paint::Amber, (0.5, 1.0));
        slit.ball(v(side * 0.52, 0.14, 1.005), v(0.075, 0.215, 0.05), Quat::from_rotation_y(side * 0.35), 9, Paint::Hollow, (0.0, 0.2));
    }
    [ball, slit]
}
fn cat_body() -> Shape {
    let mut s = Shape::default();
    let striped = |u: f32, t: f32, p: Vec3, n: Vec3| (if (p.x * 3.4 + 0.5 * (p.y * 3.0).sin()).sin() > 0.45 { Paint::Rust } else { Paint::Ginger }, (lit(0.06, 0.90, n) + 0.09 * (u * 260.0).sin() * (t * 120.0).sin()).clamp(0.0, 1.0));
    s.sheet(46, 26, |u, t| v(0.0, 0.95, -1.5) + on_ball(u, t) * v(1.95, 1.35, 1.9), striped);
    s.sheet(30, 18, |u, t| v(0.0, 0.95, -0.2) + on_ball(u, t) * v(1.15, 1.05, 0.85), |_, _, _, n| (Paint::Bone, lit(0.15, 1.0, n)));
    s
}
fn cat_tail() -> Shape {
    let mut s = Shape::default();
    let path = flow(&[(v(0.0, 0.0, 0.0), 0.28), (v(0.75, 0.25, 0.0), 0.29), (v(1.25, 1.05, 0.0), 0.28), (v(1.10, 1.95, 0.0), 0.25), (v(1.35, 2.55, 0.0), 0.08)], 7);
    s.tube(&path, 14, even, |_, t, _, n| (if t > 0.88 { Paint::Bone } else if (t * 22.0).sin() > 0.35 { Paint::Rust } else { Paint::Ginger }, lit(0.08, 0.95, n)));
    s
}
/// How long the arm of the cat is.
const ARM: f32 = 8.0;
/// Along +z, from the edge of the board.
fn cat_arm() -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=22).map(|k| k as f32 / 22.0).map(|t| (v(0.0, 0.80 + 0.12 * (t * PI).sin(), -4.0 + (ARM + 2.9) * t), 1.0 - 0.18 * (t * PI).sin())).collect();
    s.tube(&path, 30, |a, t| 1.0 + 0.015 * (a * 31.0).sin() * (t * 90.0).sin(), |u, t, p, n| {
        (if t > 0.90 { Paint::Bone } else if (p.z * 3.6 + 0.6 * (u * TAU).cos()).sin() > 0.45 { Paint::Rust } else { Paint::Ginger }, (lit(0.06, 0.95, n) + 0.08 * (u * 150.0).sin()).clamp(0.0, 1.0))
    });
    // The paw.
    let paw = v(0.0, 0.70, ARM - 1.35);
    s.ball(paw, v(1.38, 0.72, 1.22), STILL, 18, Paint::Bone, (0.10, 1.0));
    for (k, x) in [-0.92, -0.32, 0.32, 0.92].into_iter().enumerate() {
        let toe = paw + v(x, -0.12, if k == 0 || k == 3 { 0.75 } else { 1.0 });
        s.ball(toe, v(0.38, 0.42, 0.42), STILL, 12, Paint::Bone, (0.15, 1.0));
        s.tube(&flow(&[(toe + v(0.0, 0.05, 0.30), 0.10), (toe + v(0.0, 0.02, 0.58), 0.065), (toe + v(0.0, -0.32, 0.72), 0.0)], 4), 8, even, glossy(Paint::Horn));
    }
    s
}

// --- The carpet ----------------------------------------------------------------------------------

fn rail(is_bent: bool) -> Shape {
    let mut s = Shape::default();
    if is_bent {
        // Around the corner where +x and +z meet.
        let arc = |r: f32, a: f32, y: f32| v(0.5 - r * a.cos(), y, 0.5 - r * a.sin());
        for (low, high, y, paint, shade) in [(0.20, 0.80, 0.045, Paint::Beech, 0.90), (0.30, 0.37, 0.050, Paint::Bark, 0.35), (0.63, 0.70, 0.050, Paint::Bark, 0.35)] {
            s.sheet(10, 1, |u, t| arc(high + (low - high) * t, u * PI / 2.0, y), |u, _, _, _| (paint, shade - 0.12 * ((u * 10.0) as i32 % 2) as f32));
        }
        for r in [0.20, 0.80f32] {
            s.sheet(10, 1, |u, t| arc(r, if r > 0.5 { u } else { 1.0 - u } * PI / 2.0, 0.045 * t), |_, _, _, _| (Paint::Beech, 0.45));
        }
    } else {
        s.brick(v(0.0, 0.022, 0.0), v(0.496, 0.022, 0.30), 0.008, STILL, Paint::Beech, (0.2, 0.90));
        for z in [-0.165, 0.165] {
            s.brick(v(0.0, 0.045, z), v(0.50, 0.005, 0.035), 0.001, STILL, Paint::Bark, (0.1, 0.35));
        }
        s.brick(v(0.0, 0.047, 0.0), v(0.05, 0.003, 0.09), 0.001, STILL, Paint::Bark, (0.1, 0.35));
    }
    s
}
fn wheels(s: &mut Shape, r: f32, at: &[f32], paint: Paint) {
    for z in at {
        for side in [-1.0, 1.0] {
            s.rod(v(side * 0.20, r + 0.05, *z), v(side * 0.27, r + 0.05, *z), (r, r), 18, paint, (0.1, 1.0));
            s.rod(v(side * 0.26, r + 0.05, *z), v(side * 0.29, r + 0.05, *z), (r * 0.4, r * 0.3), 10, Paint::ToyYellow, (0.2, 1.0));
        }
    }
}
/// The engine, and what it pulls. They run along +z.
fn car(look: usize) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.18, 0.0), v(0.23, 0.055, 0.43), 0.02, STILL, Paint::Beech, (0.2, 0.95));
    wheels(&mut s, 0.11, &[-0.26, 0.26], [Paint::ToyRed, Paint::ToyBlue, Paint::ToyGreen, Paint::ToyRed, Paint::ToyBlue][look % 5]);
    s.ball(v(0.0, 0.18, -0.46), Vec3::splat(0.045), STILL, 6, Paint::Iron, (0.2, 1.0));
    match look {
        0 => {
            s.tube(&[(v(0.0, 0.42, -0.10), 0.0), (v(0.0, 0.42, -0.10), 0.19), (v(0.0, 0.42, 0.40), 0.19), (v(0.0, 0.42, 0.44), 0.16), (v(0.0, 0.42, 0.45), 0.0)], 24, even, |_, t, _, n| (if t > 0.70 { Paint::ToyYellow } else { Paint::ToyBlue }, lit(0.05, 1.0, n)));
            s.brick(v(0.0, 0.48, -0.26), v(0.23, 0.26, 0.17), 0.02, STILL, Paint::ToyRed, (0.15, 0.95));
            s.brick(v(0.0, 0.77, -0.26), v(0.28, 0.04, 0.23), 0.02, STILL, Paint::ToyYellow, (0.2, 1.0));
            for side in [-1.0, 1.0] {
                s.brick(v(side * 0.232, 0.56, -0.26), v(0.008, 0.10, 0.09), 0.003, STILL, Paint::Hollow, (0.2, 0.9));
            }
            let mut chimney = Shape::default();
            chimney.turned(&[(0.065, 0.0), (0.065, 0.16), (0.115, 0.27), (0.115, 0.31), (0.07, 0.31), (0.05, 0.22), (0.0, 0.22)], 18, |_, t, _, n| if t > 0.75 { (Paint::Hollow, 0.4) } else { (Paint::ToyRed, lit(0.1, 1.0, n)) });
            s.add(&chimney, Transform::from_xyz(0.0, 0.58, 0.26));
            s.ball(v(0.0, 0.62, 0.04), v(0.075, 0.07, 0.075), STILL, 9, Paint::Brass, (0.1, 1.0));
            // A face, as such engines have.
            for side in [-1.0, 1.0] {
                s.ball(v(side * 0.065, 0.47, 0.440), v(0.040, 0.050, 0.020), STILL, 7, Paint::Bone, (0.7, 1.0));
                s.ball(v(side * 0.058, 0.465, 0.458), v(0.018, 0.024, 0.010), STILL, 5, Paint::Hollow, (0.0, 0.2));
                s.rod(v(side * 0.025, 0.525, 0.452), v(side * 0.10, 0.555, 0.445), (0.012, 0.012), 5, Paint::Coal, (0.0, 0.5));
            }
            s.tube(&flow(&[(v(-0.08, 0.36, 0.445), 0.012), (v(0.0, 0.335, 0.455), 0.014), (v(0.08, 0.36, 0.445), 0.012)], 4), 6, even, |_, _, _, _| (Paint::Hollow, 0.5));
        }
        1 => {
            // Coal, or rather marbles.
            s.brick(v(0.0, 0.36, 0.0), v(0.24, 0.14, 0.40), 0.02, STILL, Paint::ToyGreen, (0.15, 0.95));
            for k in 0..14 {
                let at = v(-0.13 + 0.13 * (k % 3) as f32, 0.50 + 0.025 * (k % 2) as f32, -0.30 + 0.05 * k as f32);
                s.ball(at, Vec3::splat(0.078), STILL, 8, [Paint::ToyBlue, Paint::ToyRed, Paint::ToyYellow, Paint::ToyPurple][k * 3 % 4], (0.1, 1.0));
            }
        }
        2 => {
            for (k, paint) in [Paint::ToyYellow, Paint::ToyRed].into_iter().enumerate() {
                s.brick(v(0.0, 0.40, -0.20 + 0.40 * k as f32), Vec3::splat(0.17), 0.02, Quat::from_rotation_y(0.12 - 0.3 * k as f32), paint, (0.15, 1.0));
            }
            s.brick(v(0.0, 0.70, 0.0), Vec3::splat(0.135), 0.02, Quat::from_rotation_y(0.5), Paint::ToyBlue, (0.15, 1.0));
        }
        3 => s.add(&toys::duck(), Transform::from_xyz(0.0, 0.22, -0.02).with_scale(Vec3::splat(0.80))),
        _ => {
            s.brick(v(0.0, 0.47, 0.0), v(0.23, 0.24, 0.38), 0.02, STILL, Paint::ToyRed, (0.15, 0.95));
            s.brick(v(0.0, 0.74, 0.0), v(0.28, 0.04, 0.45), 0.02, STILL, Paint::ToyBlue, (0.2, 1.0));
            for side in [-1.0, 1.0] {
                for z in [-0.18, 0.18] {
                    s.brick(v(side * 0.232, 0.53, z), v(0.008, 0.09, 0.09), 0.003, STILL, Paint::Bone, (0.4, 1.0));
                }
            }
        }
    }
    s
}
/// One tile of the bridge. The knobs go to the right and away from the viewer.
fn puzzle_piece(look: usize) -> Shape {
    let mut s = Shape::default();
    let paint = [Paint::ToyRed, Paint::ToyYellow, Paint::ToyBlue, Paint::ToyGreen, Paint::ToyOrange, Paint::ToyPurple][look % 6];
    let (half, high) = (0.485, 0.055);
    s.brick(v(0.0, 0.0, 0.0), v(half, high, half), 0.015, STILL, paint, (0.2, 0.95));
    for way in [Vec3::X, Vec3::NEG_Z] {
        let across = way.cross(Vec3::Y);
        s.brick(way * 0.53, (way * 0.07 + across * 0.085).abs() + Vec3::Y * high, 0.008, STILL, paint, (0.2, 0.95));
        s.rod(way * 0.62 - Vec3::Y * high, way * 0.62 + Vec3::Y * high * 1.02, (0.135, 0.135), 18, paint, (0.2, 0.97));
    }
    // Part of a picture.
    for k in 0..5 {
        let a = PI / 2.0 + k as f32 * TAU / 5.0;
        s.flat(&[v(0.0, high + 0.008, 0.0) + polar(a - 0.63, 0.11, 0.0), v(0.0, high + 0.008, 0.0) + polar(a, 0.29, 0.0), v(0.0, high + 0.008, 0.0) + polar(a + 0.63, 0.11, 0.0)].map(|p| v(p.x, p.y, -p.z)), Paint::Bone, 1.0);
        s.flat(&[v(0.0, high + 0.008, 0.0), v(0.0, high + 0.008, 0.0) + polar(a - 0.63, 0.11, 0.0), v(0.0, high + 0.008, 0.0) + polar(a + 0.63, 0.11, 0.0)].map(|p| v(p.x, p.y, -p.z)), Paint::Bone, 1.0);
    }
    s
}

// --- The jack ------------------------------------------------------------------------------------

/// The rim of a hatch, and the dark below it. Then its lid, whose hinge is at the origin and which lies along +z.
fn hatch() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(1.26, 0.0), (1.42, 0.0), (1.44, 0.03), (1.38, 0.065), (1.28, 0.065), (1.25, 0.02)], 44, |u, _, _, n| (if (u * 22.0) as i32 % 2 == 0 { Paint::ToyYellow } else { Paint::ToyRed }, lit(0.1, 1.0, n)));
    s.turned(&[(1.27, 0.012), (0.0, 0.012)], 44, |_, _, _, _| (Paint::Hollow, 0.0));
    s
}
fn lid() -> Shape {
    let mut s = Shape::default();
    let mut disc = Shape::default();
    disc.turned(&[(0.0, -0.02), (1.24, -0.02), (1.26, 0.01), (1.22, 0.045), (0.80, 0.055), (0.78, 0.075), (0.0, 0.085)], 44, |u, t, _, n| (if t > 0.62 { Paint::ToyPurple } else if (u * 16.0) as i32 % 2 == 0 { Paint::ToyPurple } else { Paint::ToyBlue }, lit(0.1, 0.95, n)));
    for k in 0..5 {
        let a = PI / 2.0 + k as f32 * TAU / 5.0;
        let ring = |a: f32, r: f32| v(r * a.cos(), 0.092, -r * a.sin());
        disc.flat(&[ring(a - 0.63, 0.24), ring(a, 0.66), ring(a + 0.63, 0.24)], Paint::ToyYellow, 0.95);
        disc.flat(&[v(0.0, 0.092, 0.0), ring(a - 0.63, 0.24), ring(a + 0.63, 0.24)], Paint::ToyYellow, 1.0);
    }
    s.add(&disc, Transform::from_xyz(0.0, 0.0, 1.27));
    s
}
/// Cloth in folds, one tile high.
fn bellows() -> Shape {
    let mut s = Shape::default();
    let profile: Vec<(f32, f32)> = (0..=16).map(|k| (if k % 2 == 0 { 0.50 } else { 0.66 } * (1.0 - 0.012 * k as f32), k as f32 / 16.0)).collect();
    s.turned(&profile, 30, |_, t, _, n| (if (t * 8.0) as i32 % 2 == 0 { Paint::ToyPurple } else { Paint::ToyYellow }, lit(0.05, 0.95, n)));
    s
}
fn jack_head() -> Shape {
    let mut s = Shape::default();
    // A collar with bells on its points.
    for k in 0..10 {
        let a = k as f32 * TAU / 10.0;
        let (b, c) = (a - 0.33, a + 0.33);
        let paint = if k % 2 == 0 { Paint::ToyRed } else { Paint::ToyBlue };
        s.flat(&[polar(c, 0.40, -0.62), polar(b, 0.40, -0.62), polar(a, 1.02, -0.86)], paint, 0.85);
        s.flat(&[polar(b, 0.40, -0.62), polar(c, 0.40, -0.62), polar(a, 1.02, -0.86)], paint, 0.35);
        s.ball(polar(a, 1.02, -0.88), Vec3::splat(0.075), STILL, 7, Paint::Brass, (0.1, 1.0));
    }
    s.sheet(38, 26, |u, t| {
        let d = on_ball(u, t);
        let chin = (-d.y - 0.3).max(0.0) * d.z.max(0.0);
        d * v(0.72, 0.74, 0.68) + v(0.0, -0.10, 0.16) * chin
    }, |_, _, _, n| (Paint::Bone, lit(0.12, 1.0, n)));
    s.ball(v(0.0, -0.02, 0.76), v(0.17, 0.16, 0.16), STILL, 11, Paint::ToyRed, (0.05, 1.0));
    // It grins from ear to ear.
    s.sheet(22, 5, |u, t| {
        let a = (u - 0.5) * 1.9;
        let y = -0.42 + 0.30 * (2.0 * u - 1.0).powi(2) + (t - 0.5) * 0.26 * (1.0 - (2.0 * u - 1.0).powi(4));
        let r = (1.0 - (y / 0.78).powi(2)).max(0.0).sqrt() * 0.74;
        v(a.sin() * r, y, a.cos() * r + 0.03)
    }, |u, t, _, _| if (0.2..0.8).contains(&t) { (Paint::Fang, if ((u * 14.0).fract() - 0.5).abs() > 0.42 { 0.1 } else { 0.95 }) } else { (Paint::Crimson, 0.6) });
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.46, -0.16, 0.50), v(0.14, 0.12, 0.05), Quat::from_rotation_y(side * 0.7), 8, Paint::Pink, (0.5, 1.0));
        s.ball(v(side * 0.27, 0.20, 0.58), v(0.17, 0.21, 0.09), Quat::from_rotation_y(side * 0.35), 11, Paint::Fang, (0.6, 1.0));
        // Brows that mean no good, and a star around each eye.
        s.tube(&flow(&[(v(side * 0.09, 0.32, 0.72), 0.035), (v(side * 0.28, 0.48, 0.64), 0.050), (v(side * 0.50, 0.46, 0.50), 0.018)], 4), 8, even, glossy(Paint::ToyRed));
        s.leaf(v(side * 0.27, 0.05, 0.665), v(0.0, -0.26, 0.06), 0.13, Vec3::Z, Paint::ToyBlue, (0.4, 0.9));
    }
    // A cap with three horns.
    s.sheet(34, 9, |u, t| on_ball(u, 0.60 + 0.40 * t) * v(0.77, 0.80, 0.74) + v(0.0, 0.02, -0.03), |u, _, _, n| (if (u * 6.0) as i32 % 2 == 0 { Paint::ToyRed } else { Paint::ToyBlue }, lit(0.1, 1.0, n)));
    for (paint, path) in [
        (Paint::ToyBlue, [v(-0.30, 0.50, 0.0), v(-0.72, 1.02, 0.05), v(-1.20, 0.86, 0.10), v(-1.32, 0.40, 0.14)]),
        (Paint::ToyRed, [v(0.30, 0.50, 0.0), v(0.72, 1.02, 0.05), v(1.20, 0.86, 0.10), v(1.32, 0.40, 0.14)]),
        (Paint::ToyYellow, [v(0.0, 0.55, -0.15), v(0.02, 1.20, -0.20), v(0.06, 1.50, 0.15), v(0.08, 1.28, 0.50)]),
    ] {
        let path: Vec<(Vec3, f32)> = path.into_iter().zip([0.36, 0.27, 0.17, 0.05]).collect();
        s.tube(&flow(&path, 6), 14, even, glossy(paint));
        s.ball(path[3].0 - Vec3::Y * 0.08, Vec3::splat(0.13), STILL, 9, Paint::Brass, (0.1, 1.0));
    }
    s
}
fn jack_pupils() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.24, 0.18, 0.665), v(0.065, 0.085, 0.030), STILL, 8, Paint::Garnet, (0.4, 1.0));
    }
    s
}
/// Along +z, one tile long. It gets stretched.
fn spring() -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=150).map(|k| k as f32 / 150.0).map(|t| (v(0.24 * (t * 56.0).cos(), 0.24 * (t * 56.0).sin(), t), 0.040)).collect();
    s.tube(&path, 7, even, |_, _, _, n| (Paint::Chrome, lit(0.1, 1.0, n)));
    s
}
/// A boxing glove that points along +z. About two tiles and a half wide at its full size.
fn glove() -> Shape {
    let mut s = Shape::default();
    s.sheet(34, 22, |u, t| {
        let d = on_ball(u, t);
        d * v(1.0, 0.92, 1.05) * (1.0 + 0.06 * d.z)
    }, |_, _, p, n| (Paint::ToyRed, lit(0.05, 1.0, n) - if (p.y + 0.10).abs() < 0.03 && p.z > 0.3 { 0.35 } else { 0.0 }));
    s.ball(v(-0.92, 0.05, 0.05), v(0.34, 0.36, 0.62), Quat::from_rotation_y(0.25), 12, Paint::ToyRed, (0.05, 1.0));
    s.tube(&[(v(0.0, 0.0, -1.55), 0.0), (v(0.0, 0.0, -1.55), 0.66), (v(0.0, 0.0, -1.10), 0.70), (v(0.0, 0.0, -0.70), 0.62)], 26, even, |_, t, _, n| (if t < 0.7 { Paint::Bone } else { Paint::ToyRed }, lit(0.1, 1.0, n)));
    s
}

// --- Who comes -----------------------------------------------------------------------------------

/// Wound up, and very fast. Its wheels are its legs, and its key is on its back.
pub fn mouse() -> Parts {
    let mut body = Shape::default();
    body.sheet(34, 22, |u, t| {
        let d = on_ball(u, t);
        // A nose in front, and flat below.
        let slim = 1.0 - 0.45 * d.z.max(0.0).powi(2);
        v(0.23 * d.x * slim, (0.24 * d.y * slim).max(-0.10), 0.36 * d.z)
    }, |u, t, p, n| {
        let (a, b) = ((u * 10.0).fract() - 0.5, (t * 7.0).fract() - 0.5);
        let is_dot = a * a + b * b < 0.05 && p.y > -0.05 && p.z < 0.12;
        (if p.y < -0.085 { Paint::Iron } else if is_dot { Paint::ToyYellow } else { Paint::Tin }, lit(0.05, 1.0, n))
    });
    body.ball(v(0.0, 0.0, 0.365), Vec3::splat(0.045), STILL, 8, Paint::ToyRed, (0.1, 1.0));
    for side in [-1.0, 1.0] {
        body.ball(v(side * 0.15, 0.24, 0.03), v(0.115, 0.125, 0.030), Quat::from_rotation_y(-side * 0.35), 10, Paint::Tin, (0.1, 1.0));
        body.ball(v(side * 0.15, 0.24, 0.050), v(0.080, 0.090, 0.025), Quat::from_rotation_y(-side * 0.35), 9, Paint::Pink, (0.3, 1.0));
        body.ball(v(side * 0.085, 0.095, 0.245), v(0.036, 0.042, 0.022), Quat::from_rotation_y(side * 0.5), 7, Paint::Fang, (0.6, 1.0));
        body.ball(v(side * 0.082, 0.092, 0.268), v(0.016, 0.022, 0.010), STILL, 5, Paint::Hollow, (0.0, 0.2));
        body.tube(&[(v(side * 0.035, 0.150, 0.262), 0.012), (v(side * 0.105, 0.172, 0.225), 0.014)], 5, even, glossy(Paint::Coal));
        // Two long teeth.
        body.brick(v(side * 0.020, -0.055, 0.345), v(0.016, 0.040, 0.008), 0.004, STILL, Paint::Fang, (0.5, 1.0));
        for k in 0..2 {
            body.rod(v(side * 0.04, 0.0, 0.34), v(side * 0.20, 0.03 - 0.05 * k as f32, 0.30), (0.006, 0.003), 4, Paint::Coal, (0.1, 0.6));
        }
    }
    let wheel = |side: f32| {
        let mut s = Shape::default();
        for z in [-0.17, 0.14] {
            s.rod(v(-side * 0.02, 0.0, z), v(side * 0.05, 0.0, z), (0.085, 0.085), 14, Paint::Rubber, (0.1, 1.0));
            s.rod(v(side * 0.045, 0.0, z), v(side * 0.06, 0.0, z), (0.045, 0.04), 10, Paint::ToyRed, (0.2, 1.0));
        }
        s
    };
    let mut tail = Shape::default();
    tail.tube(&flow(&[(v(0.0, 0.0, 0.0), 0.022), (v(0.05, 0.06, -0.14), 0.020), (v(-0.06, 0.13, -0.27), 0.017), (v(0.04, 0.24, -0.36), 0.006)], 5), 7, even, glossy(Paint::Pink));
    let mut key = Shape::default();
    key.rod(v(0.0, 0.0, 0.0), v(0.0, 0.17, 0.0), (0.020, 0.020), 8, Paint::Brass, (0.1, 1.0));
    for side in [-1.0, 1.0] {
        let ring: Vec<(Vec3, f32)> = (0..=16).map(|k| if k == 16 { 0.0 } else { k as f32 * TAU / 16.0 }).map(|a| (v(side * 0.075 + 0.062 * a.cos(), 0.215 + 0.062 * a.sin(), 0.0), 0.020)).collect();
        key.tube(&ring, 7, even, glossy(Paint::Brass));
    }
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y, z);
    vec![
        (body, Limb::Body, at(0.0, 0.19, 0.0)),
        (wheel(-1.0), Limb::Leg(-1.0), at(-0.20, 0.085, 0.0)),
        (wheel(1.0), Limb::Leg(1.0), at(0.20, 0.085, 0.0)),
        (tail, Limb::Tail, at(0.0, 0.16, -0.34)),
        (key, Limb::Frill, at(0.0, 0.40, -0.10)),
    ]
}
/// How the parts of a mouse move.
pub fn pose_mouse(limb: Limb, home: Transform, d: &Doing) -> Transform {
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    let runs = d.moving * (1.0 - d.aims.min(1.0));
    let turn = match limb {
        Limb::Body => x(-0.10 * runs - 0.35 * d.strike + 0.10 * d.aims) * z(0.05 * (d.t * 31.0).sin() * runs + 0.06 * (d.t * 23.0).sin() * d.aims),
        Limb::Tail => y(0.5 * (d.t * 9.0).sin() * (0.3 + runs)) * x(-0.3 * d.aims),
        // It runs down while it runs, and is wound up again the other way.
        Limb::Frill => y(d.t * if d.aims > 0.0 { -13.0 } else { 3.5 * runs }),
        _ => STILL,
    };
    let mut to = home.with_rotation(turn);
    to.translation.y += 0.012 * (d.t * 40.0).sin().abs() * runs;
    to
}

// --- What there is to take ------------------------------------------------------------------------

/// The relic of the room, along −y as all of them: a tank full of soap, and a ring in front.
pub fn blaster() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.015, 0.0), v(0.024, 0.036, 0.055), 0.012, STILL, Paint::ToyOrange, (0.1, 1.0));
    s.brick(v(0.0, -0.060, 0.065), v(0.030, 0.105, 0.032), 0.014, STILL, Paint::ToyBlue, (0.1, 1.0));
    s.rod(v(0.0, -0.160, 0.065), v(0.0, -0.215, 0.065), (0.022, 0.018), 12, Paint::ToyYellow, (0.1, 1.0));
    s.ball(v(0.0, -0.025, 0.140), v(0.052, 0.066, 0.052), STILL, 11, Paint::Beryl, (0.3, 1.0));
    s.rod(v(0.0, -0.025, 0.190), v(0.0, -0.025, 0.205), (0.026, 0.024), 10, Paint::ToyRed, (0.1, 1.0));
    let ring: Vec<(Vec3, f32)> = (0..=22).map(|k| if k == 22 { 0.0 } else { k as f32 * TAU / 22.0 }).map(|a| (v(0.055 * a.cos(), -0.265, 0.065 + 0.055 * a.sin()), 0.012)).collect();
    s.tube(&ring, 7, even, glossy(Paint::ToyRed));
    for side in [-1.0, 1.0] {
        s.rod(v(0.0, -0.210, 0.065), v(side * 0.050, -0.262, 0.065), (0.008, 0.008), 5, Paint::ToyRed, (0.2, 1.0));
    }
    s
}
/// What everybody wears there: a nightcap that hangs to one side. The end of it is another model.
pub fn nightcap() -> Shape {
    let mut s = Shape::default();
    let path = flow(&[(v(0.0, 0.17, 0.0), 0.186), (v(0.0, 0.27, 0.0), 0.176), (v(0.03, 0.38, -0.01), 0.130), (v(0.14, 0.44, -0.02), 0.085), (v(0.25, 0.37, 0.0), 0.050), (v(0.29, 0.26, 0.02), 0.022)], 6);
    s.tube(&path, 26, |a, t| 1.0 + 0.03 * (a * 5.0 + t * 9.0).sin(), |_, t, _, n| (Paint::Canvas, lit(0.2, 1.0, n) - if (t * 13.0) as i32 % 2 == 0 { 0.30 } else { 0.0 }));
    s
}
pub fn pompon() -> Shape {
    let mut s = Shape::default();
    s.sheet(18, 12, |u, t| v(0.292, 0.225, 0.02) + on_ball(u, t) * 0.052 * (1.0 + 0.10 * (u * 60.0).sin() * (t * 40.0).sin()), |_, _, _, n| (Paint::Canvas, lit(0.3, 1.0, n)));
    let ring: Vec<(Vec3, f32)> = (0..=26).map(|k| if k == 26 { 0.0 } else { k as f32 * TAU / 26.0 }).map(|a| (v(0.180 * a.cos(), 0.185, 0.176 * a.sin()), 0.028)).collect();
    s.tube(&ring, 8, |a, t| 1.0 + 0.08 * (a * 4.0 + t * 90.0).sin(), |_, _, _, n| (Paint::Canvas, lit(0.3, 1.0, n)));
    s
}
pub fn cork() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.0, -0.10), v(0.0, 0.0, 0.12), (0.065, 0.085), 12, Paint::Straw, (0.2, 1.0));
    s.rod(v(0.0, 0.0, 0.11), v(0.0, 0.0, 0.14), (0.086, 0.080), 12, Paint::ToyRed, (0.2, 1.0));
    s
}

// --- Showing them --------------------------------------------------------------------------------

pub struct Looks {
    cap: Handle<Mesh>,
    letters: Vec<Handle<Mesh>>,
    cat: [Handle<Mesh>; 3],
    eyes: [Handle<Mesh>; 2],
    arm: Handle<Mesh>,
    rails: [Handle<Mesh>; 2],
    cars: Vec<Handle<Mesh>>,
    pieces: Vec<Handle<Mesh>>,
    hatch: Handle<Mesh>,
    lid: Handle<Mesh>,
    bellows: Handle<Mesh>,
    head: Handle<Mesh>,
    pupils: Handle<Mesh>,
    spring: Handle<Mesh>,
    glove: Handle<Mesh>,
    ball: Handle<Mesh>,
    pub sphere: Handle<Mesh>,
    pub cork: Handle<Mesh>,
    /// On the screen and on the keys: not there yet, next, and done.
    ink: [Metal; 3],
    /// The key that is next.
    key: Metal,
    amber: Metal,
    red: Metal,
    pub bubble: Metal,
}
impl Looks {
    pub fn new(mesh: &mut impl FnMut(Shape) -> Handle<Mesh>, glow: &mut impl FnMut([f32; 3], f32, f32) -> Metal, bubble: Metal) -> Self {
        let mut sphere = Shape::default();
        // Its colours are added to what is behind it, so that only its rim is to be seen, and what shines on it.
        let seen_from = v(0.0, 0.82, 0.57);
        sphere.sheet(48, 30, on_ball, |u, t, _, n| {
            let rim = (1.0 - n.dot(seen_from).abs()).powi(2);
            let shine = ((n.dot(v(-0.42, 0.80, 0.42).normalize()) - 0.968) / 0.02).clamp(0.0, 1.0);
            let film = [Paint::ToyBlue, Paint::Beryl, Paint::Pink, Paint::ToyPurple][((u * 2.0 + t * 1.5) * 4.0) as usize % 4];
            if shine > 0.0 { (Paint::Bone, shine) } else { (film, (1.15 * rim).min(1.0)) }
        });
        Looks {
            cap: mesh(key_cap()),
            letters: LETTERS.iter().map(|c| mesh(toys::letter(*c, Paint::Coal))).collect(),
            cat: [mesh(cat_head()), mesh(cat_body()), mesh(cat_tail())],
            eyes: cat_eyes().map(&mut *mesh),
            arm: mesh(cat_arm()),
            rails: [false, true].map(|bent| mesh(rail(bent))),
            cars: (0..CARS).map(|k| mesh(car(k))).collect(),
            pieces: (0..6).map(|k| mesh(puzzle_piece(k))).collect(),
            hatch: mesh(hatch()),
            lid: mesh(lid()),
            bellows: mesh(bellows()),
            head: mesh(jack_head()),
            pupils: mesh(jack_pupils()),
            spring: mesh(spring()),
            glove: mesh(glove()),
            ball: mesh(beach_ball(0.92)),
            sphere: mesh(sphere),
            cork: mesh(cork()),
            ink: [glow([0.10, 0.55, 0.22], 0.35, 26.0), glow([1.0, 0.62, 0.10], 0.8, 950.0), glow([0.25, 1.0, 0.45], 0.7, 520.0)],
            key: glow([1.0, 0.60, 0.06], 0.9, 620.0),
            amber: glow([1.0, 0.66, 0.08], 0.6, 260.0),
            red: glow([1.0, 0.10, 0.04], 0.5, 700.0),
            bubble,
        }
    }
}

#[derive(Component)]
pub struct Toy;

#[derive(Default)]
struct JackBox {
    rims: Vec<Entity>,
    lids: Vec<(Pos, Entity)>,
    /// Bellows, head, eyes, two springs and two gloves.
    parts: Vec<Entity>,
    yaw: f32,
    up: f32,
    hurt: f32,
}
#[derive(Default)]
struct Cat {
    /// Body, tail, head, and its eyes.
    parts: Vec<Entity>,
    x: f32,
    high: f32,
    yaw: f32,
    /// What it hits with, by strike.
    arms: HashMap<u32, Entity>,
}

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    /// Which stage all of this belongs to.
    stage: Option<u8>,
    keys: Vec<(char, Pos, [Entity; 2], f32)>,
    /// Both words, letter by letter.
    words: Vec<Vec<Entity>>,
    typed: usize,
    cars: Vec<Entity>,
    tilt: f32,
    /// Pieces of the bridge, and when they have come.
    pieces: Vec<(Entity, f32)>,
    cat: Option<Cat>,
    jack: Option<JackBox>,
    balls: HashMap<u32, Entity>,
    bubbles: HashMap<u32, Entity>,
    landed: Vec<u32>,
}

type Places<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut Visibility, &'static mut MeshMaterial3d<StandardMaterial>), With<Toy>>;

fn set(places: &mut Places, entity: Entity, to: Transform) {
    if let Ok((mut place, ..)) = places.get_mut(entity) {
        *place = to;
    }
}
fn tint(places: &mut Places, entity: Entity, metal: &Metal) {
    if let Ok((_, _, mut material)) = places.get_mut(entity) && material.0 != *metal {
        material.0 = metal.clone();
    }
}
fn show(places: &mut Places, entity: Entity, is_there: bool) {
    if let Ok((_, mut visibility, _)) = places.get_mut(entity) {
        visibility.set_if_neq(if is_there { Visibility::Inherited } else { Visibility::Hidden });
    }
}

const COLOURS: [Vec3; 5] = [Vec3::new(1.6, 0.25, 0.20), Vec3::new(0.25, 0.75, 1.8), Vec3::new(1.8, 1.4, 0.25), Vec3::new(0.35, 1.5, 0.35), Vec3::new(1.3, 0.45, 1.7)];

pub fn follow(mut commands: Commands, mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, round: Res<Round>, kit: Res<Kit>, mut known: Local<Known>, mut places: Places) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let (level, number) = rules.place();
    if known.root != Some(root) || known.stage != Some(number) {
        *known = Known { root: Some(root), stage: Some(number), ..default() };
    }
    let known = &mut *known;
    float(&mut commands, &stage, &mut fx, rules, &round, &kit, known, root, &mut places);
    if level != Level::ToyCoop {
        return;
    }
    if let Some(loco) = &rules.hazards.loco {
        run_train(&mut commands, &mut stage, &mut fx, rules, loco, &kit, known, root, &mut places);
    }
    let Some(coop) = &rules.coop else { return };
    type_words(&mut commands, &mut stage, &mut fx, rules, coop, &kit, known, root, &mut places);
    if coop.stage == 0 {
        prowl(&mut commands, &mut stage, &mut fx, rules, &kit, known, root, &mut places);
    }
    build_bridge(&mut commands, &mut stage, &mut fx, rules, coop, &kit, known, root, &mut places);
    if let Some(jack) = &coop.jack {
        jump_out(&mut commands, &mut stage, &mut fx, rules, jack, &kit, known, root, &mut places);
    }
    throw(&mut commands, &mut stage, &mut fx, rules, &kit, known, root, &mut places);
}

/// Bubbles around whoever has been caught in one.
#[allow(clippy::too_many_arguments)]
fn float(commands: &mut Commands, stage: &Stage, fx: &mut Fx, rules: &Rules, round: &Round, kit: &Kit, known: &mut Known, root: Entity, places: &mut Places) {
    let looks = &kit.ideas.perils.toys;
    let spots = round.spots();
    let npcs = rules.npcs.iter().zip(&spots.npcs).filter(|(n, _)| n.bubbled.is_some()).map(|(_, (id, spot))| (*id, *spot));
    let players = rules.players.iter().zip(&spots.players).enumerate().filter(|(_, (p, _))| p.is_alive() && p.is_bubbled(rules.now));
    let caught: Vec<(u32, Vec2)> = npcs.chain(players.map(|(i, (_, spot))| (floater(i), *spot))).collect();
    known.bubbles.retain(|id, entity| {
        let stays = caught.iter().any(|(c, _)| c == id);
        if !stays {
            if let Ok((place, ..)) = places.get(*entity) {
                for _ in 0..14 {
                    let away = fx.chance.direction();
                    fx.water(place.translation + away * 0.55, away * 1.6 + Vec3::Y * 0.6, 0.035);
                }
            }
            commands.entity(*entity).despawn();
        }
        stays
    });
    for (id, spot) in &caught {
        let entity = *known.bubbles.entry(*id).or_insert_with(|| commands.spawn((Toy, solid(&looks.sphere, &looks.bubble, Transform::from_scale(Vec3::ZERO)), NotShadowCaster, ChildOf(root))).id());
        let t = stage.clock * 3.0 + *id as f32;
        let at = stage.place(*spot) + Vec3::Y * (rises(stage.clock, *id) + 0.50);
        set(places, entity, Transform::from_translation(at).with_scale(v(0.74 + 0.03 * t.sin(), 0.78 - 0.03 * t.sin(), 0.74 + 0.02 * t.cos())));
    }
}
/// The number that a player has in there, which nobody else has.
pub fn floater(player: usize) -> u32 {
    u32::MAX - player as u32
}
/// How high somebody in a bubble is.
pub fn rises(clock: f32, id: u32) -> f32 {
    0.42 + 0.10 * (clock * 2.3 + id as f32).sin()
}

/// The keys, and the screen.
#[allow(clippy::too_many_arguments)]
fn type_words(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, rules: &Rules, coop: &Coop, kit: &Kit, known: &mut Known, root: Entity, places: &mut Places) {
    let Some(typing) = &coop.typing else { return };
    let (looks, paint) = (&kit.ideas.perils.toys, &kit.ideas.painted);
    let glyph = |c: char| &looks.letters[LETTERS.iter().position(|l| *l == c).unwrap_or(0)];
    if known.keys.is_empty() {
        let mut put = |mesh: &Handle<Mesh>, metal: &Metal| commands.spawn((Toy, solid(mesh, metal, Transform::from_scale(Vec3::ZERO)), ChildOf(root))).id();
        known.keys = coop.keys().map(|(c, at)| (c, at, [put(&looks.cap, paint), put(glyph(c), paint)], 0.0)).collect();
        known.words = typing.words.iter().map(|word| word.chars().map(|c| put(glyph(c), &looks.ink[0])).collect()).collect();
        known.typed = typing.done;
    }
    let next = coop.next_key();
    let beat = 0.5 + 0.5 * (stage.clock * 5.0).sin();
    for (_, pos, [cap, letter], down) in &mut known.keys {
        let is_next = Some(*pos) == next;
        let is_pressed = rules.players.iter().any(|p| p.is_alive() && p.pos == *pos);
        *down += (f32::from(u8::from(is_pressed)) - *down) * (stage.dt * 18.0).min(1.0);
        let at = stage.middle(*pos) - Vec3::Y * 0.035 * *down;
        set(places, *cap, Transform::from_translation(at));
        let size = if is_next { 0.62 + 0.05 * beat } else { 0.58 };
        set(places, *letter, Transform::from_translation(at + Vec3::Y * 0.090).with_rotation(Quat::from_rotation_x(-PI / 2.0)).with_scale(v(size, size, 0.25)));
        tint(places, *cap, if is_next { &looks.key } else { paint });
        if is_next {
            stage.shine_little(at + v(0.0, 0.8, 0.0), Vec3::new(1.0, 0.68, 0.22), 9_000.0 + 7_000.0 * beat, 2.6);
            if fx.chance.unit() < stage.dt * 16.0 {
                let off = v(fx.chance.range(-0.42, 0.42), 0.1, fx.chance.range(-0.42, 0.42));
                fx.spark(at + off, Vec3::Y * 1.8, 0.8, 0.026, Vec3::new(18.0, 11.0, 2.0));
            }
        }
    }
    if typing.done > known.typed {
        known.typed = typing.done;
        if let Some(at) = rules.players.iter().find(|p| known.keys.iter().any(|(_, pos, ..)| *pos == p.pos)).map(|p| stage.middle(p.pos)) {
            fx.burst(at + Vec3::Y * 0.3, 24, 4.0, Vec3::new(6.0, 26.0, 9.0));
        }
    }
    // The word they are at is in the middle of the screen, and what they have done goes up and away.
    let first = typing.words[0].len();
    let which = usize::from(typing.done >= first);
    let turn = Quat::from_rotation_x(-toys::SCREEN_LEANS);
    let size = 0.86;
    let middle = stage.place(toys::MONITOR) + toys::SCREEN * size;
    for (w, letters) in known.words.iter().enumerate() {
        let count = letters.len();
        for (k, letter) in letters.iter().enumerate() {
            let number = k + if w == 1 { first } else { 0 };
            let is_done = number < typing.done;
            let is_next = number == typing.done;
            let high = 1.05 * if is_next { 1.0 + 0.10 * beat } else { 1.0 };
            let x = (k as f32 - (count - 1) as f32 / 2.0) * 0.84;
            let flicker = 0.006 * (stage.clock * 41.0 + k as f32).sin();
            let at = middle + turn * v(x, 0.02 + flicker, -0.02) * size;
            set(places, *letter, Transform::from_translation(at).with_rotation(turn).with_scale(v(high, high, 0.5) * size));
            show(places, *letter, w == which);
            tint(places, *letter, &looks.ink[if is_done { 2 } else { usize::from(is_next) }]);
        }
    }
    stage.shine_little(middle + v(0.0, 0.3, 1.6), Vec3::new(0.30, 1.0, 0.50), 9_000.0, 4.5);
}

/// It goes to where it will hit, and its eyes follow whoever is closest.
#[allow(clippy::too_many_arguments)]
fn prowl(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, rules: &Rules, kit: &Kit, known: &mut Known, root: Entity, places: &mut Places) {
    let (looks, paint) = (&kit.ideas.perils.toys, &kit.ideas.painted);
    let cat = known.cat.get_or_insert_with(|| {
        let mut put = |mesh: &Handle<Mesh>, metal: &Metal| commands.spawn((Toy, solid(mesh, metal, Transform::from_scale(Vec3::ZERO)), ChildOf(root))).id();
        Cat { parts: vec![put(&looks.cat[1], paint), put(&looks.cat[2], paint), put(&looks.cat[0], paint), put(&looks.eyes[0], &looks.amber), put(&looks.eyes[1], paint)], x: 8.0, ..default() }
    });
    let is_held = rules.are_foes_held();
    let (now, dt, clock) = (rules.now, if is_held { 0.0 } else { stage.dt }, if is_held { stage.foes_clock } else { stage.clock });
    let strike = rules.strikes.iter().filter(|s| s.kind == StrikeKind::Paw).max_by_key(|s| s.at);
    let people = rules.players.iter().filter(|p| p.is_alive()).map(|p| Vec2::new(p.pos.x as f32, p.pos.y as f32));
    let prey = people.max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(vec2(10.0, 7.0));
    let to = strike.map_or(cat.x.lerp(prey.x, 0.5), |s| (s.area.from.x + s.area.to.x) as f32 / 2.0).clamp(3.5, 19.5);
    let speed = if strike.is_some() { 4.0 } else { 0.7 };
    cat.x += (to - cat.x) * (1.0 - (-dt * speed).exp());
    // Over the monitor, if that is in its way.
    let behind = smooth(1.0 - ((cat.x - toys::MONITOR.x).abs() - 1.6) / 2.2);
    cat.high += (1.35 * behind - cat.high) * (1.0 - (-dt * 5.0).exp());
    let ready = strike.map_or(0.0, |s| smooth((now - s.since) as f32 / 700.0) * smooth(1.0 - (now - s.at) as f32 / 500.0));
    let base = stage.place(vec2(cat.x, 18.2)) + Vec3::Y * cat.high;
    let breath = 0.02 * (clock * 1.7).sin();
    set(places, cat.parts[0], Transform::from_translation(base).with_scale(v(1.0, 1.0 + breath, 1.0)));
    set(places, cat.parts[1], Transform::from_translation(base + v(1.4, 0.7, -2.2)).with_rotation(Quat::from_rotation_z(0.35 * (clock * (1.3 + 2.0 * ready)).sin()) * Quat::from_rotation_y(0.3 * (clock * 0.9).cos())));
    let way = stage.place(prey) - base;
    let yaw = way.x.atan2(way.z).clamp(-0.7, 0.7);
    cat.yaw += (yaw - cat.yaw) * (1.0 - (-dt * 3.0).exp());
    let turn = Quat::from_rotation_y(cat.yaw) * Quat::from_rotation_x(0.10 - 0.22 * ready + breath) * Quat::from_rotation_z(0.10 * (clock * 0.7).sin() * (1.0 - ready));
    let head = Transform::from_translation(base + v(0.0, 2.05 - 0.25 * ready, 0.45)).with_rotation(turn);
    set(places, cat.parts[2], head);
    // It blinks slowly, and its pupils get large before it strikes.
    let blink = ((clock * 0.31).fract() * 40.0 - 1.0).abs().min(1.0).max(0.06);
    set(places, cat.parts[3], head * Transform::from_xyz(0.0, 0.14 * (1.0 - blink), 0.0).with_scale(v(1.0, blink, 1.0)));
    let wide = 0.9 + 1.4 * ready;
    set(places, cat.parts[4], head * Transform::from_xyz(0.02 * cat.yaw, 0.14 * (1.0 - blink), 0.012).with_scale(v(1.0 + 0.05 * (wide - 1.0), blink, 1.0)));
    stage.shine_little(base + v(0.0, 2.6, 3.0), Vec3::new(1.0, 0.72, 0.42), 16_000.0, 5.0);

    // --- Its paws ---
    cat.arms.retain(|id, entity| rules.strikes.iter().any(|s| s.id == *id) || { commands.entity(*entity).despawn(); false });
    for strike in rules.strikes.iter().filter(|s| s.kind == StrikeKind::Paw) {
        let arm = *cat.arms.entry(strike.id).or_insert_with(|| commands.spawn((Toy, solid(&looks.arm, paint, Transform::from_scale(Vec3::ZERO)), ChildOf(root))).id());
        let (since, left) = ((now - strike.since) as f32 / 1000.0, (strike.at - now) as f32 / 1000.0);
        let edge = stage.place(vec2((strike.area.from.x + strike.area.to.x) as f32 / 2.0, rules.height as f32 - 0.5));
        // Up from behind the edge, a moment in the air, and down.
        let comes = smooth(since / 0.8);
        let falls = (1.0 - (left / 0.16).clamp(0.0, 1.0)).powi(2);
        let gone = smooth((-left - 0.40) / 0.45);
        let lifted = -(0.95 + 0.05 * (clock * 9.0).sin()) * (1.0 - falls) * comes;
        let back = 7.5 * (1.0 - comes) + 11.0 * gone;
        let place = Transform::from_translation(edge + v(0.0, 0.05 - 1.6 * (1.0 - comes), -back)).with_rotation(Quat::from_rotation_x(lifted));
        set(places, arm, place);
        if left <= 0.0 && !known.landed.contains(&strike.id) {
            known.landed.push(strike.id);
            stage.thump(0.9);
            for pos in strike.area.tiles() {
                let at = stage.middle(pos);
                for _ in 0..4 {
                    let away = fx.chance.direction() * v(1.0, 0.2, 1.0);
                    fx.dust(at + away * 0.3 + Vec3::Y * 0.1, away * 2.2, 0.20, 0.9, 0.45, Vec3::new(0.80, 0.66, 0.52));
                }
            }
        }
    }
}

/// Where the train is, so many tiles along its rails, and which way it looks.
fn on_rails(loco: &Loco, stage: &Stage, along: f32) -> (Vec3, f32) {
    let count = loco.rails.len();
    let tile = |k: i64| stage.middle(loco.rails[k.rem_euclid(count as i64) as usize]);
    let spot = |g: f32| tile(g.floor() as i64).lerp(tile(g.floor() as i64 + 1), g - g.floor());
    // Cut short in the corners, as the rails are.
    let (a, b) = (spot(along - 0.3), spot(along + 0.3));
    let way = b - a;
    ((a + b) / 2.0, way.x.atan2(way.z))
}
#[allow(clippy::too_many_arguments)]
fn run_train(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, rules: &Rules, loco: &Loco, kit: &Kit, known: &mut Known, root: Entity, places: &mut Places) {
    let (looks, paint) = (&kit.ideas.perils.toys, &kit.ideas.painted);
    if known.cars.is_empty() {
        let is_rail = |p: Pos| loco.rails.contains(&p);
        for pos in &loco.rails {
            let [right, left, up, down] = [Dir::Right, Dir::Left, Dir::Up, Dir::Down].map(|d| is_rail(*pos + d));
            // Down on the board is towards the viewer.
            let (bent, turn) = match (right, left, up, down) {
                (true, true, ..) => (0, 0.0),
                (_, _, true, true) => (0, PI / 2.0),
                (true, _, _, true) => (1, 0.0),
                (true, _, true, _) => (1, PI / 2.0),
                (_, true, true, _) => (1, PI),
                _ => (1, -PI / 2.0),
            };
            commands.spawn((solid(&looks.rails[bent], paint, Transform::from_translation(stage.middle(*pos)).with_rotation(Quat::from_rotation_y(turn))), ChildOf(root)));
        }
        known.cars = looks.cars.iter().map(|mesh| commands.spawn((Toy, solid(mesh, paint, Transform::from_scale(Vec3::ZERO)), ChildOf(root))).id()).collect();
    }
    let (now, dt) = (rules.now, stage.dt);
    known.tilt += (f32::from(u8::from(loco.is_derailed)) - known.tilt) * (dt * 9.0).min(1.0);
    let is_running = !loco.is_held(now) && !rules.are_foes_held();
    // About to leave again.
    let left = (loco.held_until - now) as f32 / 1000.0;
    let shakes = if loco.is_held(now) && left < 1.6 { 0.02 } else { 0.0 };
    for (k, entity) in known.cars.iter().enumerate() {
        let (at, yaw) = on_rails(loco, stage, loco.along() - 1.0 - 0.98 * k as f32);
        let phase = stage.clock * 26.0 + k as f32 * 1.7;
        let rolls = if is_running { 0.025 * phase.sin() } else { shakes * (phase * 1.7).sin() };
        // Thrown off to alternate sides.
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let turn = Quat::from_rotation_y(yaw + 0.45 * side * known.tilt) * Quat::from_rotation_z(rolls + 0.42 * side * known.tilt);
        let off = Quat::from_rotation_y(yaw) * Vec3::X * 0.16 * side * known.tilt;
        set(places, *entity, Transform::from_translation(at + off + Vec3::Y * (0.045 + 0.10 * known.tilt)).with_rotation(turn).with_scale(Vec3::splat(1.12)));
        if k == 0 {
            let ahead = Quat::from_rotation_y(yaw);
            let chimney = at + ahead * v(0.0, 1.06, 0.30);
            stage.shine_little(at + ahead * v(0.0, 0.9, 1.3), Vec3::new(1.0, 0.86, 0.55), 4_500.0, 2.8);
            if is_running && fx.chance.unit() < dt * 13.0 || loco.is_derailed && fx.chance.unit() < dt * 20.0 {
                let off = fx.chance.direction() * 0.25;
                fx.puff(chimney, v(0.0, 1.5, 0.0) + off - ahead * Vec3::Z * 0.8, 0.15, 1.3, 0.55);
            }
        }
        if loco.is_derailed && fx.chance.unit() < dt * 5.0 {
            let off = fx.chance.direction() * 1.2;
            fx.spark(at + Vec3::Y * 0.2, off + Vec3::Y, 0.4, 0.02, super::fx::EMBER);
        }
    }
}

/// Every piece that somebody has found flies to its place.
#[allow(clippy::too_many_arguments)]
fn build_bridge(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, rules: &Rules, coop: &Coop, kit: &Kit, known: &mut Known, root: Entity, places: &mut Places) {
    const FLIES: f32 = 0.9;
    let Some(puzzle) = &coop.puzzle else { return };
    let (looks, paint) = (&kit.ideas.perils.toys, &kit.ideas.painted);
    let gap: Vec<Pos> = coop.bridge().collect();
    while known.pieces.len() < (puzzle.found.max(0) as usize).min(gap.len()) {
        let k = known.pieces.len();
        let entity = commands.spawn((Toy, solid(&looks.pieces[k % looks.pieces.len()], paint, Transform::from_scale(Vec3::ZERO)), ChildOf(root))).id();
        known.pieces.push((entity, 0.0));
    }
    for (k, (entity, age)) in known.pieces.iter_mut().enumerate() {
        // From the side that everybody comes from.
        let to = stage.middle(gap[(k * 5) % gap.len()]) - Vec3::Y * 0.035;
        let before = *age;
        *age += stage.dt;
        let t = (*age / FLIES).clamp(0.0, 1.0);
        let from = to + v(-4.0, 6.0, 1.0);
        let at = from.lerp(to, t) + Vec3::Y * 1.4 * (t * PI).sin();
        let turn = Quat::from_euler(EulerRot::YXZ, (1.0 - t) * 5.0, (1.0 - t) * 3.0, 0.0);
        set(places, *entity, Transform::from_translation(at).with_rotation(turn));
        if t < 1.0 {
            fx.spark(at, Vec3::ZERO, 0.5, 0.04, Vec3::new(16.0, 13.0, 4.0));
        } else if before < FLIES {
            for _ in 0..22 {
                let away = fx.chance.direction();
                fx.water(to + away * 0.4, away * v(2.2, 0.0, 2.2) + Vec3::Y * 2.4, 0.045);
            }
            stage.thump(0.2);
        }
    }
    // Those that lie there shine, so that nobody overlooks them.
    for (pos, _) in rules.squares().filter(|(_, s)| s.item.kind == ItemKind::PuzzlePiece) {
        let at = stage.middle(pos);
        stage.shine_little(at + Vec3::Y * 1.2, Vec3::new(1.0, 0.86, 0.42), 11_000.0, 2.8);
        if fx.chance.unit() < stage.dt * 20.0 {
            let off = polar(fx.chance.range(0.0, TAU), 0.42, 0.05);
            fx.spark(at + off, Vec3::Y * 2.6, 0.8, 0.030, Vec3::new(16.0, 13.0, 4.0));
        }
    }
}

/// How far it is out of its box: springs up, swings for a while, and goes down again.
fn height(jack: &Jack, rules: &Rules) -> f32 {
    let since = (rules.now - jack.since) as f32 / 1000.0;
    match jack.act {
        Act::Hides | Act::Rattles => 0.0,
        Act::Out => 1.0 - (-since * 5.0).exp() * (since * 13.0).cos(),
        Act::Ducks => 1.0 - smooth(since * 1000.0 / boomboom_rules::DUCKS_MS as f32),
    }
}
#[allow(clippy::too_many_arguments)]
fn jump_out(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, rules: &Rules, jack: &Jack, kit: &Kit, known: &mut Known, root: Entity, places: &mut Places) {
    let (looks, paint) = (&kit.ideas.perils.toys, &kit.ideas.painted);
    let boxed = known.jack.get_or_insert_with(|| {
        let mut put = |mesh: &Handle<Mesh>, metal: &Metal| commands.spawn((Toy, solid(mesh, metal, Transform::from_scale(Vec3::ZERO)), ChildOf(root))).id();
        let hatches: Vec<Pos> = rules.coop.iter().flat_map(|c| c.hatches()).collect();
        JackBox {
            rims: hatches.iter().map(|_| put(&looks.hatch, paint)).collect(),
            lids: hatches.into_iter().map(|p| (p, put(&looks.lid, paint))).collect(),
            parts: vec![put(&looks.bellows, paint), put(&looks.head, paint), put(&looks.pupils, &looks.red), put(&looks.spring, paint), put(&looks.spring, paint), put(&looks.glove, paint), put(&looks.glove, paint)],
            ..default()
        }
    });
    let is_held = rules.are_foes_held();
    let (now, dt, clock) = (rules.now, if is_held { 0.0 } else { stage.dt }, if is_held { stage.foes_clock } else { stage.clock });
    // The rims do not move, but can only be put down once they are there.
    for (rim, (pos, _)) in boxed.rims.iter().zip(&boxed.lids) {
        set(places, *rim, Transform::from_translation(stage.middle(*pos)));
    }
    let won = rules.coop.as_ref().and_then(|c| c.outcome).filter(|o| o.is_won).map(|o| (now - o.at) as f32 / 1000.0);
    let mut up = height(jack, rules);
    if let Some(s) = won {
        // One last time, up and down, and then it is gone.
        up = (1.25 + 0.35 * (s * 14.0).sin()) * (1.0 - smooth((s - 1.4) / 0.8));
        if s < 2.0 && fx.chance.unit() < stage.dt * 90.0 {
            confetti(fx, stage.middle(jack.pos) + Vec3::Y * 2.0, 1);
        }
    }
    let was_up = std::mem::replace(&mut boxed.up, up);
    let rattles = jack.act == Act::Rattles && !is_held;
    let share = ((now - jack.since) as f32 / (jack.until - jack.since).max(1) as f32).clamp(0.0, 1.0);
    for (pos, lid) in &boxed.lids {
        let is_here = *pos == jack.pos;
        let shakes = if rattles && (is_here || jack.decoy == Some(*pos)) { (0.04 + 0.10 * share) * (clock * 46.0).sin().abs() } else { 0.0 };
        let open = if is_here { (up * 1.4).clamp(0.0, 1.0) } else { 0.0 };
        let hinge = stage.middle(*pos) + v(0.0, 0.075, -1.27);
        set(places, *lid, Transform::from_translation(hinge).with_rotation(Quat::from_rotation_x(-shakes - 1.95 * open)));
        if shakes > 0.0 && fx.chance.unit() < stage.dt * 22.0 {
            let away = polar(fx.chance.range(0.0, TAU), 1.3, 0.1);
            fx.spark(stage.middle(*pos) + away, away * 0.8 + Vec3::Y * 1.6, 0.5, 0.03, Vec3::new(16.0, 10.0, 2.0));
        }
    }
    let base = stage.middle(jack.pos);
    if jack.act == Act::Out && was_up < 0.05 && up > 0.0 {
        stage.thump(0.8);
        confetti(fx, base + Vec3::Y * 0.8, 70);
    }
    if now - jack.hurt_at < 40 && dt > 0.0 {
        confetti(fx, base + Vec3::Y * 1.8, 9);
        boxed.hurt = 1.0;
    }
    boxed.hurt = (boxed.hurt - stage.dt * 2.6).max(0.0);

    // --- Its glove ---
    let punch = rules.strikes.iter().filter(|s| s.kind == StrikeKind::Punch).max_by_key(|s| s.at);
    let reach = punch.map_or((0.0, 0.0), |s| stretch(s, now));
    let prey = rules.players.iter().filter(|p| p.is_alive()).min_by_key(|p| p.pos.distance(jack.pos)).map(|p| stage.middle(p.pos) - base);
    let yaw = if punch.is_some() { turn_to(jack.facing) } else { prey.map_or(0.0, |w| w.x.atan2(w.z)) };
    boxed.yaw += turn_between(boxed.yaw, yaw) * (1.0 - (-dt * if punch.is_some() { 14.0 } else { 4.0 }).exp());
    let is_there = if up > 0.01 { 1.0 } else { 0.0 };
    let sway = v(0.14 * (clock * 2.9).sin(), 0.0, 0.10 * (clock * 2.1).cos()) * up;
    let tall = 1.45 * up.max(0.02);
    let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y * tall.max(0.3) + sway - v(0.0, 0.0, 0.35 * boxed.hurt)).normalize());
    set(places, boxed.parts[0], Transform::from_translation(base).with_rotation(lean).with_scale(v(1.0, tall, 1.0) * is_there));
    let turn = Quat::from_rotation_y(boxed.yaw);
    let neck = base + lean * Vec3::Y * tall;
    let nod = 0.10 * (clock * 6.0).sin() - 0.55 * boxed.hurt - 0.16;
    let head = Transform::from_translation(neck + Vec3::Y * 0.62).with_rotation(turn * Quat::from_rotation_x(nod) * Quat::from_rotation_z(0.16 * (clock * 3.7).sin())).with_scale(Vec3::splat(1.08 * is_there));
    set(places, boxed.parts[1], head);
    set(places, boxed.parts[2], head);
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let shoulder = neck + turn * v(side * 0.52, -0.42, 0.0);
        let (long, size) = if side > 0.0 { (reach.0, reach.1) } else { (0.0, 0.0) };
        // At rest they hang in front of it like a boxer's, and one of them hits.
        let guard = turn * v(side * 0.62, 0.10 + 0.10 * (clock * 5.0 + side).sin(), 0.62 - 0.35 * size * (1.0 - long.min(1.0)));
        let target = base + turn * Vec3::Z * long + Vec3::Y * 0.95;
        let end = (shoulder + guard).lerp(target, smooth(long / 1.5));
        let way = end - shoulder;
        let aim = if long > 0.3 { turn } else { turn * Quat::from_rotation_x(-0.4) };
        set(places, boxed.parts[3 + k], Transform::from_translation(shoulder).with_rotation(Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z))).with_scale(v(1.0, 1.0, (way.length() - 0.2).max(0.05)) * is_there));
        set(places, boxed.parts[5 + k], Transform::from_translation(end).with_rotation(aim).with_scale(Vec3::splat((0.42 + 0.76 * size) * is_there)));
        if long > 1.5 {
            fx.puff(end - turn * Vec3::Z * 0.8, Vec3::ZERO, 0.25, 0.4, 0.25);
        }
    }
    if up > 0.1 {
        let colour = if jack.is_angry() { Vec3::new(1.0, 0.45, 0.35) } else { Vec3::new(1.0, 0.88, 0.70) };
        stage.shine_little(base + v(0.0, 3.8, 2.6), colour, 26_000.0, 5.5);
    }
    if let Some(strike) = punch && now >= strike.at && !known.landed.contains(&strike.id) {
        known.landed.push(strike.id);
        stage.thump(0.6);
    }
}

/// How many tiles away from the box the glove is, and how much of its full size it has.
fn stretch(strike: &Strike, now: i64) -> (f32, f32) {
    let left = (strike.at - now) as f32 / 1000.0;
    let area = strike.area;
    let far = (area.to.x - area.from.x).max(area.to.y - area.from.y) as f32 + 1.6;
    if left > 0.0 {
        // Swells while it is drawn back.
        return (0.0, smooth(1.0 - left / 0.8));
    }
    let goes = (-left / (far * 0.032)).min(1.0);
    let comes = smooth((-left - far * 0.032 - 0.20) / 0.35);
    (far * goes * (1.0 - comes), 1.0 - 0.8 * comes)
}
fn confetti(fx: &mut Fx, at: Vec3, count: usize) {
    for k in 0..count {
        let away = fx.chance.direction() * v(1.0, 0.5, 1.0);
        let up = fx.chance.range(2.0, 5.0);
        let colour = COLOURS[(k + (fx.chance.unit() * 5.0) as usize) % 5];
        fx.dust(at + away * 0.4, away * 3.4 + Vec3::Y * up, 0.07, 1.6, 0.95, colour);
        fx.spark(at + away * 0.3, away * 4.2 + Vec3::Y * up, 1.0, 0.035, colour * 7.0);
    }
}

/// Balls that fall onto the board.
#[allow(clippy::too_many_arguments)]
fn throw(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, rules: &Rules, kit: &Kit, known: &mut Known, root: Entity, places: &mut Places) {
    let (looks, paint) = (&kit.ideas.perils.toys, &kit.ideas.painted);
    known.balls.retain(|id, entity| rules.strikes.iter().any(|s| s.id == *id) || { commands.entity(*entity).despawn(); false });
    known.landed.retain(|id| rules.strikes.iter().any(|s| s.id == *id));
    for strike in rules.strikes.iter().filter(|s| s.kind == StrikeKind::ToyBall) {
        let entity = *known.balls.entry(strike.id).or_insert_with(|| commands.spawn((Toy, solid(&looks.ball, paint, Transform::from_scale(Vec3::ZERO)), ChildOf(root))).id());
        let left = (strike.at - rules.now) as f32 / 1000.0;
        let area = strike.area;
        let middle = stage.place(vec2((area.from.x + area.to.x) as f32, (area.from.y + area.to.y) as f32) / 2.0);
        let (high, squash, size) = if left > 0.0 {
            (0.92 + 7.0 * left * left + 2.0 * left, 0.0, smooth((1.3 - left) / 0.3))
        } else {
            // It bounces once, and bursts.
            let t = (-left / 0.7).min(1.0);
            (0.92 + 1.5 * (t * PI).sin(), 0.35 * (1.0 - t * 8.0).max(0.0), 1.0 - smooth((t - 0.85) / 0.15))
        };
        let turn = Quat::from_euler(EulerRot::YXZ, 0.6, left * 4.0, left * 2.0);
        set(places, entity, Transform::from_translation(middle + Vec3::Y * high * (1.0 - 0.4 * squash)).with_rotation(turn).with_scale(v(1.0 + squash * 0.4, 1.0 - squash, 1.0 + squash * 0.4) * size));
        if left <= 0.0 && !known.landed.contains(&strike.id) {
            known.landed.push(strike.id);
            stage.thump(0.5);
            for _ in 0..18 {
                let away = fx.chance.direction() * v(1.0, 0.15, 1.0);
                fx.dust(middle + away * 0.8 + Vec3::Y * 0.1, away * 2.8, 0.20, 0.8, 0.45, Vec3::new(0.80, 0.74, 0.72));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        let [eyes, slits] = cat_eyes();
        for (name, shape) in [
            ("cap", key_cap()), ("head", cat_head()), ("eyes", eyes), ("slits", slits), ("body", cat_body()), ("tail", cat_tail()), ("arm", cat_arm()), ("rail", rail(false)), ("bent", rail(true)), ("hatch", hatch()), ("lid", lid()),
            ("bellows", bellows()), ("jack", jack_head()), ("pupils", jack_pupils()), ("spring", spring()), ("glove", glove()), ("blaster", blaster()), ("nightcap", nightcap()), ("pompon", pompon()), ("cork", cork()),
        ] {
            shape.check_faces(name, 40_000);
        }
        (0..CARS).for_each(|k| car(k).check("car"));
        (0..6).for_each(|k| puzzle_piece(k).check("piece"));
        LETTERS.iter().for_each(|c| toys::letter(*c, Paint::Coal).check("letter"));
        mouse().iter().for_each(|(shape, limb, _)| shape.check_faces(&format!("mouse, {limb:?}"), 20_000));
    }
}
