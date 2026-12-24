//! The werewolf, and the players who have become one. Their bodies are made of parts that move against
//! each other, like those of the old men in [`super::people`].

use super::{
    Chance,
    fx::{FROST, Fx},
    kit::{Kit, Metal, turn_along, turn_to},
    models::{STILL, v},
    shape::{Paint, Shape, lit, on_ball},
    stage::{Stage, heading, solid, turn_between},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{Attack, Claws, WolfPhase, Werewolf};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

// --- What it is made of ----------------------------------------------------------------------------

/// Where the legs begin, from the ground.
const HIP: f32 = 0.44;
/// From the hip to where it bends.
const WAIST: Vec3 = Vec3::new(0.0, 0.12, 0.0);
/// From the hip to where the head and the arms are fixed.
const NECK: Vec3 = Vec3::new(0.0, 0.51, 0.17);
const SHOULDER: Vec3 = Vec3::new(0.215, 0.39, 0.09);
const SIZE: f32 = 1.16;
/// How long the parts of its limbs are, from joint to joint.
const UPPER_ARM: f32 = 0.19;
const FOREARM: f32 = 0.19;
const THIGH: f32 = 0.20;
const SHIN: f32 = 0.19;
const FOOT: f32 = 0.145;
const TAIL: f32 = 0.14;
/// How high the ball of a foot is when it stands on the ground.
const SOLE: f32 = 0.034;
/// How far it gets with one stride of both legs, in tiles, and how much of that a foot is on the ground.
const STRIDE: f32 = 1.45;
const STANCE: f32 = 0.34;
/// So a foot comes down this far in front of the hips, and leaves the ground as far behind them.
const REACH: f32 = STRIDE * STANCE / SIZE / 2.0;

pub struct Pelt {
    hips: Handle<Mesh>,
    chest: Handle<Mesh>,
    head: Handle<Mesh>,
    eyes: Handle<Mesh>,
    jaw: Handle<Mesh>,
    ears: [Handle<Mesh>; 2],
    /// From the shoulder down, for either side.
    arms: [[Handle<Mesh>; 3]; 2],
    /// From the hip down.
    legs: [[Handle<Mesh>; 4]; 2],
    tail: [Handle<Mesh>; 3],
    rags: Handle<Mesh>,
    /// What claws leave in the air, for either hand.
    cuts: [Handle<Mesh>; 2],
    coat: Metal,
    glare: Metal,
    cut: Metal,
    gauge: Metal,
}

fn hair(s: &mut Shape, c: &mut Chance, at: Vec3, along: Vec3, wide: f32, up: Vec3, paint: Paint) {
    let shade = c.range(0.05, 0.5);
    s.leaf(at, along, wide, up, paint, (shade, shade + 0.45));
}

fn fur(n: Vec3, p: Vec3) -> (Paint, f32) {
    (Paint::Fur, lit(0.12, 0.72, n) + 0.10 * ((p.x * 71.0).sin() + (p.y * 53.0 + p.z * 47.0).sin()))
}

/// The lower half of its trunk, around the hips.
fn hips() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(701));
    let path = [
        (v(0.0, -0.10, 0.0), 0.0), (v(0.0, -0.08, 0.0), 0.10), (v(0.0, 0.0, -0.01), 0.150), (v(0.0, 0.08, -0.005), 0.146),
        (v(0.0, 0.16, 0.0), 0.128), (v(0.0, 0.20, 0.005), 0.09), (v(0.0, 0.22, 0.005), 0.0),
    ];
    s.tube(&path, 22, |a, _| 1.0 + 0.13 * (a * 2.0).cos(), |_, _, p, n| if n.z > 0.75 && p.y > 0.04 { (Paint::Hide, lit(0.2, 0.9, n)) } else { fur(n, p) });
    for _ in 0..90 {
        let angle = c.range(-2.4, 2.4);
        let out = v(angle.sin() * 1.12, 0.0, -angle.cos());
        let along = (out * 0.45 + Vec3::NEG_Y + c.direction() * 0.3).normalize_or(out) * c.range(0.07, 0.13);
        let paint = if angle.abs() < 0.8 { Paint::Mane } else { Paint::Fur };
        let at = v(0.0, c.range(0.02, 0.19), 0.0) + out * 0.128;
        hair(&mut s, &mut c, at, along, 0.046, (out + Vec3::Y * 0.5).normalize(), paint);
    }
    s
}

/// The upper half, from the waist to the neck.
fn chest() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(700));
    let path = [
        (v(0.0, -0.05, 0.0), 0.0), (v(0.0, -0.03, 0.0), 0.10), (v(0.0, 0.04, 0.005), 0.136), (v(0.0, 0.13, 0.03), 0.176), (v(0.0, 0.22, 0.065), 0.206),
        (v(0.0, 0.295, 0.09), 0.186), (v(0.0, 0.36, 0.125), 0.132), (v(0.0, 0.42, 0.165), 0.094), (v(0.0, 0.45, 0.19), 0.0),
    ];
    // Broader than deep, with two strong muscles in front and a furrow between them.
    let bulge = |a: f32, t: f32| {
        let front = (a.sin().max(0.0) * 1.2).powi(4).min(1.0);
        1.0 + 0.15 * (a * 2.0).cos() + 0.07 * front * ((a * 2.0).cos() + 0.75) * (1.0 - (t * 2.0 - 1.1).abs()).max(0.0) * 2.0
    };
    s.tube(&path, 28, bulge, |_, _, p, n| if n.z > 0.72 && p.y < 0.30 { (Paint::Hide, lit(0.2, 0.9, n)) } else { fur(n, p) });
    for side in [-1.0f32, 1.0] {
        // Where the shoulders come out of it.
        s.sheet(14, 8, |u, t| v(side * 0.165, 0.265, 0.075) + on_ball(u, t) * v(0.098, 0.092, 0.095), |_, _, p, n| fur(n, p));
    }
    // A mane down its back, thickest on its neck.
    for _ in 0..300 {
        let t = c.unit().sqrt();
        let (y, z, r) = (0.42 * t, 0.17 * t * t, 0.135 + 0.065 * (t * PI).sin() - 0.03 * t * t);
        let angle = c.range(-1.9, 1.9);
        let out = v(angle.sin() * 1.15, 0.0, -angle.cos());
        let along = (out * 0.8 + v(0.0, c.range(-0.6, 0.35), -0.5) + c.direction() * 0.35).normalize_or(out) * c.range(0.08, 0.13 + 0.07 * t);
        let paint = if angle.abs() < 1.0 { Paint::Mane } else { Paint::Fur };
        hair(&mut s, &mut c, v(0.0, y, z) + out * r * 0.93, along, 0.05, (out + Vec3::Y * 0.6).normalize(), paint);
    }
    // And a beard on its chest.
    for _ in 0..50 {
        let angle = c.range(-0.8, 0.8);
        let out = v(angle.sin(), 0.0, angle.cos());
        let y = c.range(0.27, 0.37);
        let along = (out * 0.35 + Vec3::NEG_Y + c.direction() * 0.25).normalize() * c.range(0.06, 0.11);
        hair(&mut s, &mut c, v(0.0, y, 0.09 + (y - 0.27) * 0.5) + out * (0.185 - (y - 0.27) * 0.8), along, 0.04, out, Paint::Fur);
    }
    s
}

/// A tooth or a claw.
fn spike(s: &mut Shape, from: Vec3, to: Vec3, radius: f32) {
    let middle = from.lerp(to, 0.55);
    s.tube(&[(from, radius), (middle, radius * 0.72), (to, 0.0)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Fang, lit(0.35, 1.0, n)));
}

fn head() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(710));
    let skull = (v(0.0, 0.07, 0.03), v(0.128, 0.115, 0.135));
    s.sheet(22, 11, |u, t| skull.0 + on_ball(u, t) * skull.1, |_, _, p, n| fur(n, p));
    // Its snout, which gets thinner to the nose.
    let snout = [(v(0.0, 0.055, 0.08), 0.092), (v(0.0, 0.045, 0.16), 0.072), (v(0.0, 0.035, 0.25), 0.056), (v(0.0, 0.032, 0.295), 0.042), (v(0.0, 0.032, 0.31), 0.0)];
    s.tube(&snout, 16, |_, _| 1.0, |_, t, p, n| if t > 0.55 { (Paint::Hide, lit(0.2, 0.9, n)) } else { fur(n, p) });
    s.ball(v(0.0, 0.062, 0.302), v(0.034, 0.024, 0.024), STILL, 6, Paint::Hollow, (0.2, 1.0));
    for side in [-1.0f32, 1.0] {
        // Fangs, the longest ones at the front.
        spike(&mut s, v(side * 0.034, 0.012, 0.272), v(side * 0.040, -0.082, 0.292), 0.016);
        for (z, long) in [(0.232, 0.038), (0.200, 0.046), (0.168, 0.034), (0.138, 0.030)] {
            spike(&mut s, v(side * 0.050, 0.010, z), v(side * 0.053, -long, z + 0.004), 0.011);
        }
        // Angry brows.
        s.ball(v(side * 0.060, 0.128, 0.128), v(0.052, 0.018, 0.032), Quat::from_rotation_z(side * 0.45) * Quat::from_rotation_y(-side * 0.3), 6, Paint::Mane, (0.1, 0.9));
    }
    for _ in 0..120 {
        let (side, back) = (if c.unit() < 0.5 { -1.0 } else { 1.0 }, c.range(-0.10, 0.09));
        let out = v(side * c.range(0.6, 1.0), c.range(-0.7, 0.7), -0.25);
        let at = v(0.0, 0.06, back) + out.normalize() * 0.112;
        let along = (out + v(0.0, -0.3, -0.7) + c.direction() * 0.35).normalize_or(out) * c.range(0.06, 0.12);
        hair(&mut s, &mut c, at, along, 0.042, out.normalize(), Paint::Fur);
    }
    s
}

fn jaw() -> Shape {
    let mut s = Shape::default();
    let path = [(v(0.0, -0.012, -0.01), 0.0), (v(0.0, -0.012, 0.0), 0.058), (v(0.0, -0.018, 0.10), 0.046), (v(0.0, -0.016, 0.175), 0.032), (v(0.0, -0.014, 0.195), 0.0)];
    s.tube(&path, 14, |_, _| 1.0, |_, _, p, n| if n.y > 0.55 { (Paint::Maw, 0.5) } else { fur(n, p) });
    s.ball(v(0.0, 0.026, 0.085), v(0.028, 0.012, 0.085), STILL, 6, Paint::Maw, (0.3, 1.0));
    for side in [-1.0f32, 1.0] {
        spike(&mut s, v(side * 0.027, 0.0, 0.168), v(side * 0.031, 0.066, 0.180), 0.013);
        for (z, long) in [(0.130, 0.032), (0.098, 0.030), (0.066, 0.026)] {
            spike(&mut s, v(side * 0.038, 0.012, z), v(side * 0.041, 0.018 + long, z), 0.009);
        }
    }
    s
}

fn eyes() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0f32, 1.0] {
        let turn = Quat::from_rotation_z(side * 0.42) * Quat::from_rotation_y(side * 0.35) * Quat::from_rotation_x(-0.55);
        s.ball(v(side * 0.058, 0.098, 0.142), v(0.031, 0.019, 0.016), turn, 6, Paint::Berry, (0.0, 1.0));
    }
    s
}

/// Its lower side is pointed, and its front is hollow.
fn ear(side: f32) -> Shape {
    let mut s = Shape::default();
    let path = [(v(0.0, -0.030, 0.0), 0.0), (v(0.0, -0.015, 0.0), 0.050), (v(side * 0.020, 0.062, -0.012), 0.036), (v(side * 0.038, 0.142, -0.022), 0.0)];
    s.tube(&path, 9, |a, _| 0.72 + 0.28 * (a * 2.0).cos().abs(), |_, _, p, n| fur(n, p));
    s.leaf(v(side * 0.002, 0.008, 0.040), v(side * 0.028, 0.088, -0.032), 0.045, v(0.0, 0.3, 1.0), Paint::Hide, (0.2, 0.7));
    s
}

/// Part of a limb. It hangs down from its joint, and its ends are round, so that the next part can bend there.
fn limb(path: &[(Vec3, f32)], tufts: usize, seed: u32, out: Vec3) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    s.tube(path, 14, |a, _| 1.0 + 0.06 * (a * 2.0).cos(), |_, _, p, n| fur(n, p));
    let inner = &path[1..path.len() - 1];
    for _ in 0..tufts {
        let t = c.unit() * (inner.len() - 1) as f32;
        let (i, t) = (t as usize, t.fract());
        let (at, r) = (inner[i].0.lerp(inner[i + 1].0, t), inner[i].1.lerp(inner[i + 1].1, t));
        let away = (c.direction() * v(1.0, 0.15, 1.0) + out).normalize_or(Vec3::NEG_Z);
        let along = (away * 0.55 + Vec3::NEG_Y + c.direction() * 0.2).normalize() * c.range(0.05, 0.10);
        hair(&mut s, &mut c, at + away * r * 0.88, along, 0.038, away, Paint::Fur);
    }
    s
}

fn upper_arm(side: f32) -> Shape {
    let path = [
        (v(0.0, 0.065, 0.0), 0.0), (v(0.0, 0.050, 0.0), 0.055), (v(0.0, 0.0, 0.0), 0.088), (v(0.0, -0.07, 0.006), 0.080), (v(0.0, -0.14, 0.002), 0.062),
        (v(0.0, -UPPER_ARM, 0.0), 0.054), (v(0.0, -UPPER_ARM - 0.035, 0.0), 0.034), (v(0.0, -UPPER_ARM - 0.048, 0.0), 0.0),
    ];
    limb(&path, 45, 720, v(side * 0.5, 0.0, -0.4))
}

fn forearm(side: f32) -> Shape {
    let path = [
        (v(0.0, 0.048, 0.0), 0.0), (v(0.0, 0.034, 0.0), 0.034), (v(0.0, 0.0, 0.0), 0.054), (v(0.0, -0.06, -0.006), 0.063), (v(0.0, -0.13, 0.0), 0.050),
        (v(0.0, -FOREARM, 0.0), 0.037), (v(0.0, -FOREARM - 0.03, 0.0), 0.0),
    ];
    // Long hair at the elbow.
    limb(&path, 60, 721, v(side * 0.2, 0.0, 0.7))
}

/// Its fingers are bent to the palm, which is behind.
fn hand(side: f32) -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, -0.045, 0.0), v(0.056, 0.066, 0.034), STILL, 7, Paint::Hide, (0.1, 0.9));
    let mut finger = |root: Vec3, spread: f32, long: f32| {
        let middle = root + v(spread * 0.45, -0.052, 0.012) * long;
        let tip = middle + v(spread * 0.20, -0.046, -0.024) * long;
        s.tube(&[(root + v(0.0, 0.02, 0.0), 0.0), (root, 0.019), (middle, 0.018), (tip, 0.014), (tip + v(0.0, -0.008, -0.006), 0.0)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Hide, lit(0.1, 0.85, n)));
        spike(&mut s, tip + v(0.0, 0.006, 0.0), tip + v(spread * 0.05, -0.060, -0.058) * long, 0.013);
    };
    for k in 0..4 {
        let x = k as f32 - 1.5;
        finger(v(x * 0.029, -0.088 + 0.006 * x.abs(), 0.004), x * 0.030, 1.0 - 0.07 * x.abs());
    }
    finger(v(-side * 0.046, -0.040, -0.004), -side * 0.075, 0.82);
    s
}

fn thigh(side: f32) -> Shape {
    let path = [
        (v(0.0, 0.075, 0.0), 0.0), (v(0.0, 0.055, 0.0), 0.070), (v(0.0, 0.0, 0.0), 0.106), (v(0.0, -0.07, 0.004), 0.100), (v(0.0, -0.14, 0.004), 0.076),
        (v(0.0, -THIGH, 0.0), 0.058), (v(0.0, -THIGH - 0.035, 0.0), 0.036), (v(0.0, -THIGH - 0.048, 0.0), 0.0),
    ];
    limb(&path, 45, 730, v(side * 0.5, 0.0, -0.4))
}

fn shin(side: f32) -> Shape {
    let path = [
        (v(0.0, 0.050, 0.0), 0.0), (v(0.0, 0.036, 0.0), 0.036), (v(0.0, 0.0, 0.0), 0.058), (v(0.0, -0.055, -0.012), 0.060), (v(0.0, -0.12, -0.006), 0.044),
        (v(0.0, -SHIN, 0.0), 0.034), (v(0.0, -SHIN - 0.03, 0.0), 0.0),
    ];
    limb(&path, 45, 731, v(side * 0.2, 0.0, -0.8))
}

/// From the heel, which never touches the ground, to the ball of the foot.
fn foot(side: f32) -> Shape {
    let path = [
        (v(0.0, 0.034, 0.0), 0.0), (v(0.0, 0.022, 0.0), 0.024), (v(0.0, 0.0, 0.0), 0.035), (v(0.0, -0.07, 0.0), 0.031), (v(0.0, -FOOT, 0.0), 0.040), (v(0.0, -FOOT - 0.03, 0.0), 0.0),
    ];
    limb(&path, 22, 732, v(side * 0.2, 0.0, -0.6))
}

fn toes() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, 0.0, 0.020), v(0.060, 0.032, 0.062), STILL, 6, Paint::Hide, (0.1, 0.8));
    for k in 0..4 {
        let x = k as f32 - 1.5;
        let toe = v(x * 0.032, -0.004, 0.074 - 0.010 * x.abs());
        s.ball(toe, v(0.019, 0.021, 0.036), Quat::from_rotation_y(x * 0.16), 5, Paint::Hide, (0.1, 0.85));
        spike(&mut s, toe + v(x * 0.004, 0.004, 0.022), toe + v(x * 0.016, -0.020, 0.078), 0.012);
    }
    s
}

/// One of the three parts of the tail, which points backwards.
fn tail(part: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(740 + part as u32));
    let r: [f32; 4] = [0.036, 0.056, 0.050, 0.0];
    let (from, to) = (r[part], r[part + 1]);
    let mut path = vec![(v(0.0, 0.0, 0.03), 0.0), (v(0.0, 0.0, 0.012), from * 0.8), (v(0.0, 0.0, -0.03), from), (v(0.0, 0.0, -TAIL * 0.6), from.lerp(to, 0.6)), (v(0.0, 0.0, -TAIL), to.max(0.008))];
    path.push((v(0.0, 0.0, -TAIL - 0.025), 0.0));
    s.tube(&path, 10, |_, _| 1.0, |_, _, p, n| fur(n, p));
    for _ in 0..45 {
        let t = c.unit();
        let out = (c.direction() * v(1.0, 1.0, 0.2)).normalize_or(Vec3::Y);
        let along = (out * 0.45 + v(0.0, -0.1, -1.0)).normalize() * c.range(0.07, 0.12);
        hair(&mut s, &mut c, v(0.0, 0.0, -TAIL * t) + out * from.lerp(to, t) * 0.8, along, 0.042, out, Paint::Mane);
    }
    s
}

/// What is left of its trousers.
fn rags() -> Shape {
    let mut s = Shape::default();
    s.sheet(
        36,
        4,
        |u, t| {
            let (sin, cos) = if u >= 1.0 { (0.0, 1.0) } else { (u * TAU).sin_cos() };
            let torn = 0.10 + 0.035 * (u * TAU * 7.0).cos() + 0.025 * (u * TAU * 4.0 + 1.0).cos();
            let (y, r) = (0.075 - (1.0 - t) * (0.075 + torn), 0.166 + 0.030 * (1.0 - t));
            v(cos * r * 1.14, y, sin * r - 0.005)
        },
        |_, t, _, n| (Paint::Fur, 0.3 + 0.4 * t + 0.2 * n.y),
    );
    s
}

/// Three claws, drawn through the air from one side down to the other.
fn cuts(side: f32) -> Shape {
    let mut s = Shape::default();
    for k in 0..3 {
        let k = k as f32 - 1.0;
        let at = |t: f32| {
            let a = -0.95 + 1.9 * t;
            v(side * -0.44 * a.sin() + k * 0.10 * side, 0.40 * a.cos() - 0.28 - k * 0.095 - 0.12 * a, 0.10 * a.cos())
        };
        for i in 0..10 {
            let (t, u) = (i as f32 / 10.0, (i + 1) as f32 / 10.0);
            let wide = |t: f32| Vec3::Y * 0.020 * (t * PI).sin();
            let corners = [at(t) - wide(t), at(u) - wide(u), at(u) + wide(u), at(t) + wide(t)];
            s.flat(&corners, Paint::Fang, 1.0);
            s.flat(&[corners[3], corners[2], corners[1], corners[0]], Paint::Fang, 1.0);
        }
    }
    s
}

impl Pelt {
    pub fn new(meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, painted: &Metal) -> Self {
        let mut glow = |r: f32, g: f32, b: f32, strength: f32| {
            mats.add(StandardMaterial {
                base_color: Color::BLACK,
                emissive: LinearRgba::rgb(r, g, b) * strength,
                emissive_exposure_weight: 1.0,
                ..default()
            })
        };
        let (glare, cut, gauge) = (glow(1.0, 0.035, 0.012, 900.0), glow(1.0, 0.62, 0.50, 260.0), glow(1.0, 0.05, 0.03, 120.0));
        let mut mesh = |shape: Shape| meshes.add(shape.finish());
        Pelt {
            hips: mesh(hips()),
            chest: mesh(chest()),
            head: mesh(head()),
            eyes: mesh(eyes()),
            jaw: mesh(jaw()),
            ears: [-1.0, 1.0].map(|s| mesh(ear(s))),
            arms: [-1.0, 1.0].map(|s| [upper_arm(s), forearm(s), hand(s)].map(&mut mesh)),
            legs: [-1.0, 1.0].map(|s| [thigh(s), shin(s), foot(s), toes()].map(&mut mesh)),
            tail: [0, 1, 2].map(|part| mesh(tail(part))),
            rags: mesh(rags()),
            cuts: [-1.0, 1.0].map(|s| mesh(cuts(s))),
            coat: painted.clone(),
            glare,
            cut,
            gauge,
        }
    }

    /// Its head alone, as something to pick up. The middle is where the parent is.
    pub fn trophy(&self, parent: &mut ChildSpawnerCommands) {
        let at = Transform::from_xyz(0.0, -0.20, -0.10).with_scale(Vec3::splat(2.1));
        parent.spawn((at, Visibility::Inherited)).with_children(|p| {
            p.spawn(solid(&self.head, &self.coat, HERE));
            p.spawn(solid(&self.eyes, &self.glare, HERE));
            for (ear, side) in self.ears.iter().zip([-1.0, 1.0]) {
                p.spawn(solid(ear, &self.coat, ear_at(side)));
            }
            p.spawn(solid(&self.jaw, &self.coat, Transform::from_translation(JAW).with_rotation(Quat::from_rotation_x(0.45))));
        });
    }
}

const HERE: Transform = Transform::IDENTITY;
/// Where the lower jaw is fixed to the head.
const JAW: Vec3 = Vec3::new(0.0, 0.0, 0.085);

fn ear_at(side: f32) -> Transform {
    Transform::from_xyz(side * 0.082, 0.150, 0.0)
}

// --- How it moves ----------------------------------------------------------------------------------

#[derive(Component, Default)]
pub struct Beast {
    /// Whose clothes it has torn, if it was a player.
    who: Option<usize>,
    spot: Vec3,
    facing: f32,
    /// Its own time, which stands still while it is frozen.
    clock: f32,
    /// How often it has breathed. Faster after it has run.
    breath: f32,
    effort: f32,
    /// How many strides it has made.
    stride: f32,
    moving: f32,
    /// Leans forward when it gets faster and back when it stops, like anything heavy.
    push: Spring,
    /// Leans into a turn.
    bank: Spring,
    /// Each part of the tail follows the one before, to the side and up.
    tail: [Vec2; 3],
    /// Where it looks, to the side, seen from where it faces.
    look: f32,
    fallen: f32,
    slips: bool,
    health: i32,
    /// Jerks when it is hit.
    flinch: Spring,
    /// How much it reels after a hit, from 0 to 1.
    dazed: f32,
    /// Frozen by a popsicle.
    iced: bool,
    /// The last attack that was shown, and how far it is, from 0 to 1.
    strike: Option<(Attack, f32)>,
    /// How far it has raised its claws already, and for what.
    wound: f32,
    winds_up: Option<Attack>,
    /// How much it crouches, and how much it raises its head to howl.
    crouch: f32,
    howl: f32,
    /// In the middle of a jump.
    leap: f32,
    /// Stretched out flat above the ground.
    dash: f32,
    /// Has run into something while it dashed.
    slammed: bool,
    /// How far it is shown behind its place, so that it does not stand inside of whom it bites.
    back: f32,
}

/// Something that swings into its place.
#[derive(Default, Clone, Copy)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    /// `stiff` is how often it would swing, times 2 pi. It overshoots a little.
    fn pull(&mut self, to: f32, stiff: f32, dt: f32) {
        // In small steps, or it would fly apart when a picture takes long.
        let steps = (dt * stiff * 4.0).ceil().clamp(1.0, 16.0);
        let dt = dt.min(0.1) / steps;
        for _ in 0..steps as usize {
            self.speed += ((to - self.at) * stiff * stiff - self.speed * 1.1 * stiff) * dt;
            self.at += self.speed * dt;
        }
    }
}

#[derive(Component, Clone, Copy)]
pub enum Limb {
    Hips,
    Chest,
    Head,
    Jaw,
    Ear(f32),
    UpperArm(f32),
    Forearm(f32),
    Hand(f32),
    Thigh(f32),
    Shin(f32),
    Foot(f32),
    Toes(f32),
    Tail(usize),
    /// What the claws of that hand leave in the air.
    Cut(f32),
    /// Around all of it, while it is frozen.
    Ice,
}

/// The health bar over its head: what is behind it, and what is left.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Gauge {
    Back,
    Front,
}

const GAUGE: Vec2 = Vec2::new(0.92, 0.085);
/// How long an attack is seen.
const STRIKE_MS: f32 = 400.0;
/// How far outside it waits, from the middle of the first tile, and where it is seen first.
const LURKS: f32 = 1.45;
const COMES: f32 = 5.5;

fn spawn(commands: &mut Commands, kit: &Kit, root: Entity, beast: Beast) -> Entity {
    let pelt = &kit.pelt;
    let rags = beast.who.map_or(&kit.dark, |i| &kit.clothes[i].coat).clone();
    let place = Transform::from_translation(beast.spot);
    let mut whole = commands.spawn((beast, place, Visibility::Inherited, ChildOf(root)));
    whole.with_children(|b| {
        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            for (mesh, limb) in pelt.legs[i].iter().zip([Limb::Thigh(side), Limb::Shin(side), Limb::Foot(side), Limb::Toes(side)]) {
                b.spawn((limb, solid(mesh, &pelt.coat, HERE)));
            }
            b.spawn((Limb::Cut(side), solid(&pelt.cuts[i], &pelt.cut, Transform::from_scale(Vec3::ZERO)), NotShadowCaster));
        }
        b.spawn((Limb::Ice, solid(&kit.chunk, &kit.ice, Transform::from_scale(Vec3::ZERO)), NotShadowCaster));
        b.spawn((Limb::Hips, solid(&pelt.hips, &pelt.coat, HERE))).with_children(|h| {
            h.spawn(solid(&pelt.rags, &rags, HERE));
            h.spawn((Limb::Tail(0), solid(&pelt.tail[0], &pelt.coat, HERE))).with_children(|t| {
                t.spawn((Limb::Tail(1), solid(&pelt.tail[1], &pelt.coat, HERE))).with_children(|t| {
                    t.spawn((Limb::Tail(2), solid(&pelt.tail[2], &pelt.coat, HERE)));
                });
            });
            h.spawn((Limb::Chest, solid(&pelt.chest, &pelt.coat, HERE))).with_children(|c| {
                for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
                    let [upper, fore, hand] = &pelt.arms[i];
                    c.spawn((Limb::UpperArm(side), solid(upper, &pelt.coat, HERE))).with_children(|a| {
                        a.spawn((Limb::Forearm(side), solid(fore, &pelt.coat, HERE))).with_children(|f| {
                            f.spawn((Limb::Hand(side), solid(hand, &pelt.coat, HERE)));
                        });
                    });
                }
                c.spawn((Limb::Head, solid(&pelt.head, &pelt.coat, HERE))).with_children(|h| {
                    h.spawn((solid(&pelt.eyes, &pelt.glare, HERE), NotShadowCaster));
                    h.spawn((Limb::Jaw, solid(&pelt.jaw, &pelt.coat, HERE)));
                    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
                        h.spawn((Limb::Ear(side), solid(&pelt.ears[i], &pelt.coat, HERE)));
                    }
                });
            });
        });
    });
    whole.id()
}

/// What there is to be shown of one of them.
struct Seen {
    who: Option<usize>,
    at: Vec3,
    facing: f32,
    claws: Claws,
    health: i32,
    is_down: bool,
    /// Slides on its back.
    slips: bool,
    is_dazed: bool,
    is_iced: bool,
    crouch: f32,
    howl: f32,
    leap: f32,
    /// Which way it dashes, and how far that is, from 0 to 1.
    dash: Option<(Vec3, f32)>,
    /// How far it has got with raising its claws, from 0 to 1.
    winds_up: f32,
    /// Nobody has seen it move yet.
    is_new: bool,
}

/// Where the werewolf is before it hunts: how far outside, how high, and how far it is in its jump.
fn approach(phase: WolfPhase, age: f32) -> (f32, f32, f32) {
    let along = |length: i64| (age / length as f32).clamp(0.0, 1.0);
    match phase {
        WolfPhase::Stalking => {
            let t = along(Werewolf::STALK_MS);
            (COMES + (LURKS - COMES) * (1.0 - (1.0 - t).powf(1.5)), 0.0, 0.0)
        }
        WolfPhase::Lurking => (LURKS, 0.0, 0.0),
        WolfPhase::Leaping => {
            let t = along(Werewolf::LEAP_MS);
            (LURKS * (1.0 - t), 3.4 * t * (1.0 - t), (t * PI).sin())
        }
        _ => (0.0, 0.0, 0.0),
    }
}

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    beasts: HashMap<Option<usize>, Entity>,
    gauge: Option<[Entity; 2]>,
    /// Where the players among them were last.
    places: HashMap<usize, Vec2>,
    phase: Option<WolfPhase>,
}

#[allow(clippy::too_many_arguments)]
pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    kit: Res<Kit>,
    mut known: Local<Known>,
    mut beasts: Query<(&mut Beast, &mut Transform), Without<Gauge>>,
    mut gauges: Query<(&Gauge, &mut Transform, &mut Visibility)>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    if known.root != Some(root) {
        *known = Known { root: Some(root), ..default() };
    }
    let (spots, now) = (round.spots(), rules.now);

    // --- Who is there ---
    let mut seen: Vec<Seen> = vec![];
    if let Some(w) = rules.wolf.as_ref().filter(|w| w.phase != WolfPhase::Howling) {
        let (away, high, leap) = approach(w.phase, (now - w.since) as f32);
        let at = match spots.wolf {
            Some(spot) => stage.place(spot),
            None if w.phase == WolfPhase::Dead => stage.place(crate::round::spot(w.pos, w.offset)),
            None => stage.middle(w.pos) - heading(w.facing) * away + Vec3::Y * high,
        };
        seen.push(Seen {
            who: None,
            at,
            facing: turn_to(w.facing),
            claws: w.claws,
            health: w.health,
            is_down: w.phase == WolfPhase::Dead || w.is_slipping(now),
            slips: w.is_slipping(now),
            is_dazed: w.is_stunned(now) && !w.is_iced(now) && !w.is_slipping(now),
            is_iced: w.is_iced(now),
            crouch: if w.phase == WolfPhase::Lurking { 1.0 } else { 0.0 },
            howl: 0.0,
            leap,
            dash: None,
            winds_up: w.wind_up(now),
            is_new: false,
        });
        if known.phase != Some(w.phase) {
            match w.phase {
                // Comes down hard.
                WolfPhase::Hunting if known.phase == Some(WolfPhase::Leaping) => {
                    stage.thump(0.9);
                    for _ in 0..16 {
                        let away = fx.chance.direction() * Vec3::new(1.0, 0.15, 1.0);
                        fx.puff(at + away * 0.35 + Vec3::Y * 0.08, away * 1.6, 0.16, 0.8, 0.4);
                    }
                }
                WolfPhase::Dead => fx.burst(at + Vec3::Y * 0.6, 30, 4.5, BLOOD),
                _ => {}
            }
        }
        if w.phase == WolfPhase::Dead {
            // Goes up in smoke, slowly at first.
            let t = (now - w.since) as f32 / Werewolf::DEAD_MS as f32;
            if t < 1.1 && fx.chance.unit() < stage.dt * 24.0 * t {
                let off = fx.chance.direction() * Vec3::new(0.5, 0.2, 0.5);
                fx.puff(at + off + Vec3::Y * 0.2, Vec3::Y * 0.6, 0.16, 0.8, 0.32);
            }
        }
    }
    known.phase = rules.wolf.as_ref().map(|w| w.phase);
    for (i, p) in rules.players.iter().enumerate() {
        let Some(claws) = p.claws else { continue };
        seen.push(Seen {
            who: Some(i),
            at: stage.place(spots.players[i]),
            facing: turn_along(p.facing, spots.players[i] - known.places.insert(i, spots.players[i]).unwrap_or(spots.players[i])),
            claws,
            health: p.health,
            is_down: !p.is_alive() || (p.slipping.is_some() && p.is_frozen(now)),
            slips: p.is_alive() && p.slipping.is_some() && p.is_frozen(now),
            is_dazed: false,
            is_iced: p.iced && p.is_frozen(now) && p.is_alive(),
            crouch: 0.0,
            howl: if rules.winner() == Some(i) || now - claws.since < 900 { 1.0 } else { 0.0 },
            leap: 0.0,
            dash: p.dash.map(|d| (heading(d.dir), (now - d.since) as f32 / (d.until - d.since) as f32)),
            winds_up: 0.0,
            is_new: now - claws.since < 250,
        });
    }
    // One that has gone up in smoke is gone, even if the rules still wait for the torches.
    seen.retain(|s| s.who.is_some() || rules.wolf.as_ref().is_some_and(|w| w.phase != WolfPhase::Dead || now - w.since < Werewolf::DEAD_MS));

    known.beasts.retain(|who, entity| {
        let keep = seen.iter().any(|s| s.who == *who);
        if !keep {
            commands.entity(*entity).despawn();
        }
        keep
    });

    let dt = stage.dt;
    let mut bar = None;
    for s in &seen {
        let entity = *known.beasts.entry(s.who).or_insert_with(|| {
            if s.is_new {
                fx.burst(s.at + Vec3::Y * 0.6, 40, 4.0, Vec3::new(26.0, 3.0, 2.0));
                for _ in 0..14 {
                    let away = fx.chance.direction();
                    fx.puff(s.at + away * 0.3 + Vec3::Y * 0.5, away, 0.22, 1.0, 0.5);
                }
            }
            let beast = Beast {
                who: s.who.map(|i| round.slots[i]),
                spot: s.at,
                facing: s.facing,
                health: s.health,
                ..default()
            };
            spawn(&mut commands, &kit, root, beast)
        });
        let Ok((mut b, mut place)) = beasts.get_mut(entity) else { continue };
        let went = (s.at - b.spot).xz().length();
        // Portals and the like.
        let is_step = went < 1.6;
        b.spot = if is_step && !rules.is_smooth() && s.who.is_some() { b.spot + (s.at - b.spot) * (1.0 - (-dt * 22.0).exp()) } else { s.at };
        let went = if is_step { went } else { 0.0 };
        if s.health < b.health && b.health > 0 {
            fx.burst(place.translation + Vec3::Y * 0.7, 9, 3.2, BLOOD);
        }
        if s.is_iced && fx.chance.unit() < dt * 20.0 {
            let off = fx.chance.direction() * 0.6;
            fx.spark(s.at + off + Vec3::Y * 0.8, off * 0.4 + Vec3::Y, 0.5, 0.012, FROST);
        }
        // It keeps an eye on whoever is closest.
        let others = (0..rules.players.len()).filter(|i| s.who != Some(*i) && rules.players[*i].is_alive());
        let gaps = others.map(|i| (stage.place(spots.players[i]) - b.spot).xz());
        let closest = gaps.min_by(|a, b| a.length().total_cmp(&b.length()));
        let near = closest.map_or(f32::MAX, |gap| gap.length());
        let look = closest.filter(|gap| (0.3..7.0).contains(&gap.length())).map(|gap| gap.x.atan2(gap.y));
        let since = (now - s.claws.last) as f32 / STRIKE_MS;
        b.live(s, went, look, since, dt);
        if let Some((ahead, _)) = s.dash {
            // Dust behind it, and a cloud if there is something in the way.
            let runs = went > 0.2 * dt;
            if runs && fx.chance.unit() < dt * 70.0 {
                let off = fx.chance.direction() * Vec3::new(0.22, 0.05, 0.22);
                fx.puff(s.at - ahead * 0.35 + off + Vec3::Y * 0.10, Vec3::Y * 0.35 - ahead * 0.8, 0.13, 0.5, 0.34);
            }
            if !runs && dt > 0.0 && !b.slammed {
                b.slammed = true;
                b.flinch.speed += 11.0;
                stage.thump(0.25);
                for _ in 0..9 {
                    let off = fx.chance.direction() * Vec3::new(0.9, 0.5, 0.9);
                    fx.puff(s.at + ahead * 0.45 + off * 0.2 + Vec3::Y * 0.4, off * 1.1 - ahead * 0.4, 0.14, 0.6, 0.4);
                }
            }
        } else {
            b.slammed = false;
        }

        // On its back when it is dead, and smaller and smaller at the end.
        let lies = b.fallen * b.fallen;
        let turn = Quat::from_rotation_y(if s.slips { stage.clock * 9.0 } else { b.facing }) * Quat::from_rotation_x(-1.45 * lies - 0.35 * b.leap + 0.22 * b.dash);
        let lean = Quat::from_rotation_x(-0.26 * (1.0 - lies));
        let gone = match (&rules.wolf, s.who) {
            (Some(w), None) if w.phase == WolfPhase::Dead => ((now - w.since) as f32 / Werewolf::DEAD_MS as f32 * 4.0 - 3.0).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let back = if s.leap > 0.0 || s.is_down { 0.0 } else { (0.72 - near).max(0.0) };
        b.back += (back - b.back) * (dt * 10.0).min(1.0);
        let mut at = b.spot + Vec3::Y * (0.16 * lies + 0.16 * b.dash) - Quat::from_rotation_y(b.facing) * Vec3::Z * b.back;
        let mut gone = gone;
        let fell = s.who.map(|i| &rules.players[i]).filter(|p| !p.is_alive() || p.is_falling(now)).and_then(|p| p.fell);
        if let Some((fell, hole)) = fell {
            let since = (now - fell) as f32 / 1000.0;
            at = stage.middle(hole) - Vec3::Y * 6.0 * since * since;
            gone = (since * 0.9).min(0.98);
        }
        *place = Transform::from_translation(at).with_rotation(lean * turn).with_scale(Vec3::splat(SIZE * (1.0 - gone).max(0.01)));

        // --- What it shines on ---
        if !s.is_down {
            let ahead = Quat::from_rotation_y(b.facing) * Vec3::Z;
            let face = at + ahead * 0.85 + Vec3::Y * 0.95;
            stage.shine_little(face, Vec3::new(1.0, 0.07, 0.03), 1100.0, 2.8);
            // Those who play one have no torch, but see in the dark.
            if s.who.is_some() && stage.mood.torches {
                stage.shine(at + Vec3::Y * 1.7 + ahead * 0.3, Vec3::new(0.62, 0.72, 1.0), 6000.0);
            }
        }
        if s.who.is_none() && s.health > 0 && s.health < Werewolf::HEALTH {
            bar = Some((at + Vec3::new(0.0, 1.62, 0.0), s.health as f32 / Werewolf::HEALTH as f32));
        }
    }

    // --- How much it can still take ---
    if known.gauge.is_none() {
        let back = commands.spawn((Gauge::Back, solid(&kit.chunk, &kit.dark, HERE), Visibility::Hidden, NotShadowCaster, ChildOf(root))).id();
        let front = commands.spawn((Gauge::Front, solid(&kit.chunk, &kit.pelt.gauge, HERE), Visibility::Hidden, NotShadowCaster, ChildOf(root))).id();
        known.gauge = Some([back, front]);
    }
    for (gauge, mut place, mut visibility) in &mut gauges {
        visibility.set_if_neq(if bar.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((at, left)) = bar else { continue };
        // Seen straight on from above.
        let turn = Quat::from_rotation_x(-PI / 3.0);
        let (off, size) = match gauge {
            Gauge::Back => (Vec3::ZERO, Vec3::new(GAUGE.x + 0.06, GAUGE.y + 0.06, 0.02)),
            Gauge::Front => (Vec3::new(-GAUGE.x * (1.0 - left) * 0.5, 0.0, 0.02), Vec3::new(GAUGE.x * left, GAUGE.y, 0.02)),
        };
        *place = Transform::from_translation(at + turn * off).with_rotation(turn).with_scale(size);
    }
}

const BLOOD: Vec3 = Vec3::new(16.0, 0.8, 0.5);

impl Beast {
    /// What changes in `dt` seconds. It `went` so many tiles, `look` is the direction of whoever is closest, and
    /// `since` is how much of the last attack is over, from 0 to 1.
    fn live(&mut self, s: &Seen, went: f32, look: Option<f32>, since: f32, dt: f32) {
        let b = self;
        let towards = |at: &mut f32, to: f32, pace: f32| *at += (to - *at) * (1.0 - (-dt * pace).exp());
        if s.health < b.health && b.health > 0 {
            b.flinch.speed += 13.0;
        }
        (b.health, b.iced, b.slips) = (s.health, s.is_iced, s.slips);
        if b.iced {
            // Stands there stiffly, all of it inside the ice.
            (b.moving, b.dazed, b.wound, b.strike, b.winds_up) = (0.0, 0.0, 0.0, None, None);
            (b.push, b.bank, b.flinch) = default();
            b.facing += turn_between(b.facing, s.facing) * (dt * 13.0).min(1.0);
            return;
        }
        b.clock += dt;

        // --- Going ---
        let speed = if dt > 0.0 { (went / dt / 2.5).min(1.0) } else { 0.0 };
        b.stride += went / STRIDE;
        b.push.pull((speed - b.moving) * 0.55, 13.0, dt);
        towards(&mut b.moving, speed, 9.0);
        b.effort += ((b.moving - b.effort) * dt * if b.moving > b.effort { 1.2 } else { 0.35 }).clamp(-1.0, 1.0);
        b.breath += dt * (0.42 + 1.5 * b.effort);
        let before = b.facing;
        b.facing += turn_between(b.facing, s.facing) * (1.0 - (-dt * 13.0).exp());
        let turns = if dt > 0.0 { (b.facing - before) / dt } else { 0.0 };
        b.bank.pull((-0.030 * turns).clamp(-0.32, 0.32) * (0.4 + 0.6 * b.moving), 14.0, dt);

        // --- Its mood ---
        // The head is there before the body.
        let seen = look.map_or(0.0, |to| turn_between(b.facing, to));
        let seen = if seen.abs() < 2.0 { seen.clamp(-0.95, 0.95) } else { 0.0 };
        let around = 0.55 * drift(b.clock * 0.35) * (1.0 - b.moving);
        towards(&mut b.look, if s.is_down { 0.0 } else { seen * 0.8 + around * 0.5 }, 7.0);
        b.fallen = (b.fallen + if s.is_down { dt * 5.0 } else { -dt * 8.0 }).clamp(0.0, 1.0);
        towards(&mut b.crouch, s.crouch, 8.0);
        towards(&mut b.howl, s.howl, 6.0);
        towards(&mut b.dazed, if s.is_dazed { 1.0 } else { 0.0 }, if s.is_dazed { 25.0 } else { 9.0 });
        b.leap = s.leap;
        // One long and flat jump, as long as nothing is in the way. It is back on its feet at the end.
        let flies = s.dash.is_some_and(|(_, t)| t < 0.8) && speed > 0.2;
        towards(&mut b.dash, if flies { 1.0 } else { 0.0 }, if flies { 22.0 } else { 14.0 });
        if flies {
            b.howl *= 1.0 - (dt * 20.0).min(1.0);
        }
        b.flinch.pull(0.0, 15.0, dt);

        // --- Attacks ---
        b.strike = (s.claws.count > 0 && since < 1.0 && !s.is_down).then(|| (s.claws.attack(), since.max(0.0)));
        match b.strike {
            // What it has raised comes down now.
            Some((_, t)) => {
                b.winds_up = None;
                if t > 0.5 {
                    b.wound = 0.0;
                }
            }
            None => {
                b.wound += (s.winds_up - b.wound).clamp(-dt * 7.0, dt * 11.0);
                b.winds_up = if s.winds_up > 0.0 { Some(s.claws.next_attack()) } else { b.winds_up.filter(|_| b.wound > 0.0) };
            }
        }

        // --- The tail, from its root to its tip ---
        let swing = (b.stride * TAU).cos() * b.moving;
        let mut to = Vec2::new(
            (-0.055 * turns).clamp(-0.7, 0.7) + 0.24 * drift(b.clock * 0.8) + 0.20 * swing,
            0.34 * b.moving + 0.25 * b.dash - 0.20 * b.crouch - 0.9 * b.push.at + 0.35 * b.leap + 0.25 * b.howl + 0.10 * drift(b.clock * 0.6 + 9.0),
        );
        for (part, pace) in b.tail.iter_mut().zip([13.0, 9.0, 6.5]) {
            *part += (to - *part) * (1.0 - (-dt * pace).exp());
            to = *part * 1.25;
        }
    }
}

/// Smoothly from one key to the next, each a time and a value.
fn keys(t: f32, keys: &[(f32, f32)]) -> f32 {
    let Some(i) = keys.iter().position(|k| t < k.0) else { return keys[keys.len() - 1].1 };
    if i == 0 {
        return keys[0].1;
    }
    let ((from, a), (to, b)) = (keys[i - 1], keys[i]);
    a + (b - a) * smooth((t - from) / (to - from))
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Goes up and down a little without ever repeating itself, about once a second.
fn drift(t: f32) -> f32 {
    ((t * 2.1).sin() + (t * 3.37 + 1.3).sin() * 0.6 + (t * 5.23 + 4.1).sin() * 0.3) / 1.9
}

/// A short twitch every now and then, at a time that can't be foreseen.
fn twitch(t: f32, seed: f32) -> f32 {
    let (n, t) = ((t / 1.7 + seed).floor(), ((t / 1.7 + seed).fract()) * 1.7);
    let chance = ((n * 12.9898 + seed * 78.233).sin() * 43_758.547).fract().abs();
    if chance > 0.45 || t > 0.35 { 0.0 } else { (t / 0.35 * PI * 3.0).sin() * (1.0 - t / 0.35) }
}

/// Points a part that hangs down from `from` at `to`, without turning it to the side.
fn aim(from: Vec3, to: Vec3) -> Transform {
    let y = (from - to).normalize_or(Vec3::Y);
    let x = (Vec3::X - y * y.x).normalize_or(Vec3::X);
    Transform::from_translation(from).with_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
}

/// Of a leg: the knee, the heel, the ball of the foot, and how far the toes are bent up. The knee goes wherever
/// it has to, so that the foot is where it should be.
struct Leg {
    hip: Vec3,
    knee: Vec3,
    heel: Vec3,
    ball: Vec3,
    toes: f32,
}

impl Leg {
    /// `pitch` is how far the heel is behind the ball of the foot, from 0, right above it.
    fn new(hip: Vec3, ball: Vec3, pitch: f32, toes: f32) -> Self {
        let wanted = ball + v(0.0, pitch.cos(), -pitch.sin()) * FOOT;
        let gap = wanted - hip;
        let long = gap.length().clamp(0.08, (THIGH + SHIN) * 0.985);
        let way = gap.normalize_or(Vec3::NEG_Y);
        let heel = hip + way * long;
        let along = (THIGH * THIGH + long * long - SHIN * SHIN) / (2.0 * long);
        let aside = (THIGH * THIGH - along * along).max(0.0).sqrt();
        // Knees bend forward, even if the heel is up behind.
        let front = way.cross(Vec3::X).normalize_or(Vec3::Z);
        let knee = hip + way * along + front * aside;
        // If that is too far for the leg, the foot comes along.
        Leg { hip, knee, heel, ball: ball + (heel - wanted), toes }
    }
}

/// Where a foot is while it runs, as seen from below the hips: forwards and up, with the pitch of the foot and of
/// its toes. `at` is how much of a stride has passed since it came down, from 0 to 1.
fn footfall(at: f32) -> (f32, f32, f32, f32) {
    if at < STANCE {
        // Stays where it is on the ground, while everything else moves on.
        let t = at / STANCE;
        let rolls = keys(t, &[(0.0, 0.30), (0.45, 0.38), (1.0, 0.95)]);
        return (REACH * (1.0 - 2.0 * t), 0.0, rolls, 0.0);
    }
    let t = (at - STANCE) / (1.0 - STANCE);
    let ahead = -REACH + 2.0 * REACH * keys(t, &[(0.0, -0.05), (0.15, -0.08), (0.80, 1.06), (1.0, 1.0)]) + 0.10 * REACH * (1.0 - t);
    let up = keys(t, &[(0.0, 0.0), (0.38, 0.15), (0.75, 0.09), (1.0, 0.0)]);
    let pitch = keys(t, &[(0.0, 0.95), (0.30, 1.45), (0.75, 0.25), (1.0, 0.30)]);
    (ahead, up, pitch, keys(t, &[(0.0, 0.0), (0.25, 0.8), (0.7, -0.35), (1.0, 0.0)]))
}

/// Everything about one of them that more than one part needs.
struct Pose {
    hips: Transform,
    chest: Transform,
    head: Transform,
    jaw: f32,
    legs: [Leg; 2],
    /// Of either arm: forward (less than 0) and outwards at the shoulder, and how the elbow and the wrist bend.
    arms: [[f32; 4]; 2],
}

fn pose_of(b: &Beast) -> Pose {
    let clock = b.clock;
    let run = smooth(b.moving);
    let still = 1.0 - run;
    let up = 1.0 - b.fallen;
    let breath = (b.breath * TAU).sin();
    // 0 at the moment the foot of that side comes down.
    let phase = |side: f32| (b.stride + if side > 0.0 { 0.5 } else { 0.0 }).rem_euclid(1.0);
    let swing = ((phase(-1.0) + 0.05) * TAU).cos();
    // While it stands it shifts its weight now and then.
    let weight = drift(clock * 0.45) * still * up;

    // --- Attacks: it draws back, strikes, follows through, and comes back slowly ---
    let (attack, t) = match (b.strike, b.winds_up) {
        (Some((attack, t)), _) => (Some(attack), Some(t)),
        (None, winds_up) => (winds_up, None),
    };
    let wound = smooth(b.wound);
    let through = |calm: f32, drawn: f32, struck: f32| {
        let start = calm + (drawn - calm) * wound;
        t.map_or(start, |t| keys(t, &[(0.0, start), (0.12, drawn), (0.36, struck), (0.50, struck + (calm - struck) * 0.1), (1.0, calm)]))
    };
    let bites = attack == Some(Attack::Bite);
    let claws = match attack {
        Some(Attack::LeftClaw) => -1.0,
        Some(Attack::RightClaw) => 1.0,
        _ => 0.0,
    };
    let lunge = if attack.is_some() { through(0.0, -0.45, 1.0) } else { 0.0 } * if bites { 1.0 } else { 0.55 };
    let twist = claws * if claws != 0.0 { through(0.0, 0.62, -0.60) } else { 0.0 };
    // Shakes what it has got between its teeth.
    let shake = match t {
        Some(t) if bites && t > 0.3 => ((t - 0.3) * 38.0).sin() * (1.0 - (t - 0.3) / 0.7).powi(2) * 0.42,
        _ => 0.0,
    };

    // --- Trunk ---
    let bob = 0.032 * ((b.stride * 2.0 - (STANCE + 0.5)) * TAU).cos() * run;
    let low = 0.045 * run + 0.10 * b.crouch + 0.055 * lunge.abs() + 0.06 * b.dazed + 0.012 * weight.abs();
    let reel = (clock * 11.0).sin() * b.dazed;
    let bent = 0.10 + 0.24 * run + 0.22 * b.crouch + 0.16 * lunge - 0.10 * b.howl - 0.20 * b.leap + 0.34 * b.dash + 0.5 * b.push.at;
    let hips = Transform::from_xyz(0.030 * weight + 0.018 * swing * run, HIP - low + bob + 0.004 * breath, -0.04 + 0.13 * lunge - 0.02 * run).with_rotation(
        Quat::from_rotation_y(0.22 * swing * run + 0.25 * twist) * Quat::from_rotation_z(-0.10 * weight + 0.07 * swing * run + 0.6 * b.bank.at + 0.10 * reel) * Quat::from_rotation_x(bent),
    );
    let bent = 0.10 + 0.20 * run + 0.20 * b.crouch + 0.24 * lunge - 0.42 * b.howl - 0.55 * b.flinch.at - 0.22 * b.leap + 0.16 * b.dash + 0.35 * b.push.at + 0.022 * breath + 0.05 * bob * 20.0
        - 0.30 * b.fallen;
    // The shoulders turn against the hips.
    let chest = Transform::from_translation(WAIST)
        .with_rotation(
            Quat::from_rotation_y(-0.46 * swing * run + 0.85 * twist + 0.06 * drift(clock * 0.6 + 7.0) * still + 0.3 * b.look * still)
                * Quat::from_rotation_z(0.13 * weight - 0.08 * swing * run + 0.5 * b.bank.at - 0.12 * twist + 0.20 * reel)
                * Quat::from_rotation_x(bent),
        )
        .with_scale(Vec3::new(1.0 + 0.018 * breath, 1.0 + 0.008 * breath, 1.0 + 0.034 * breath));

    // --- Head: it stays level and on what it looks at, whatever the rest does ---
    let nod = -0.14 - 0.36 * run - 0.34 * b.crouch - 0.85 * b.howl - 0.32 * lunge + 0.22 * b.leap - 0.52 * b.dash + 0.45 * b.dazed - 0.4 * b.push.at + 0.6 * b.flinch.at - 0.05 * bob * 20.0
        + 0.07 * drift(clock * 0.7 + 3.0) * still;
    let head = Transform::from_translation(NECK - WAIST + v(0.0, 0.0, 0.11 * lunge.max(0.0) * if bites { 1.0 } else { 0.2 })).with_rotation(
        Quat::from_rotation_y(0.7 * b.look + 0.20 * swing * run - 0.75 * twist + shake + 0.40 * (clock * 13.0).sin() * b.dazed)
            * Quat::from_rotation_z(0.16 * drift(clock * 0.5 + 11.0) * still - 0.3 * b.bank.at + 0.35 * shake + 0.25 * reel)
            * Quat::from_rotation_x(nod),
    );
    let snaps = if bites {
        t.map_or(0.75 * wound, |t| keys(t, &[(0.0, 0.75 * wound), (0.14, 0.95), (0.25, 0.95), (0.33, -0.10), (0.75, 0.0)]))
    } else if attack.is_some() {
        through(0.0, 0.35, 0.45)
    } else {
        0.0
    };
    let jaw = (0.13 + 0.05 * breath * (0.6 + 1.4 * b.effort) + 0.10 * b.effort + snaps + (0.55 + 0.03 * (clock * 31.0).sin()) * b.howl + 0.35 * b.leap + 0.3 * b.flinch.at.max(0.0)).max(0.02);

    // --- Legs ---
    let kicks = if b.slips { 1.0 } else { 0.0 };
    let legs = [-1.0f32, 1.0].map(|side| {
        let hip = hips.transform_point(v(side * 0.105, -0.015, 0.0));
        let stand = v(side * 0.135, SOLE, if side > 0.0 { 0.075 } else { -0.035 });
        let (ahead, high, pitch, toes) = footfall(phase(side));
        let running = v(side * 0.085, SOLE + high, ahead - 0.01);
        let mut ball = stand.lerp(running, run);
        let mut pitch = 0.42 + (pitch - 0.42) * run;
        let mut toes = toes * run;
        // One foot goes ahead when it strikes.
        if attack.is_some() && side != claws {
            ball.z += 0.10 * lunge.max(0.0) * still;
        }
        // In the air it pulls them up behind it, and stretches them out for the landing.
        let tucked = v(side * 0.10, 0.17, -0.27).lerp(v(side * 0.12, 0.20 + 0.05 * side, -0.40), b.dash);
        let flies = b.leap.max(b.dash);
        ball = ball.lerp(tucked, flies);
        (pitch, toes) = (pitch + (1.3 - pitch) * flies, toes + (0.7 - toes) * flies);
        // On its back they are drawn up, and kick when it slides.
        let kick = (clock * 15.0 + if side > 0.0 { PI } else { 0.0 }).sin() * kicks;
        ball = ball.lerp(v(side * 0.17, 0.13 + 0.07 * kick, 0.17 + 0.09 * kick), b.fallen);
        (pitch, toes) = (pitch + (0.2 - pitch) * b.fallen, toes + (0.5 - toes) * b.fallen);
        Leg::new(hip, ball, pitch, toes)
    });

    // --- Arms ---
    let arms = [-1.0f32, 1.0].map(|side| {
        // Against the leg of the same side.
        let s = -swing * side * run;
        let idle = drift(clock * 0.55 + side * 5.0) * still;
        let flail = (clock * 17.0 + side * 1.6).sin();
        let mut lift = -0.12 - 0.22 * run + 0.72 * s + 0.07 * idle - 0.40 * b.crouch - 0.30 * b.howl + 0.35 * b.push.at + 0.02 * breath;
        let mut out = 0.24 + 0.05 * idle + 0.025 * breath + 0.08 * run + 0.75 * b.howl + 0.15 * b.crouch + 0.5 * b.dazed + 0.35 * b.flinch.at.max(0.0);
        let mut elbow = -0.62 - 0.45 * run + 0.38 * s - 0.35 * b.crouch + 0.10 * idle - 0.35 * b.howl;
        // The hands lag behind the arms.
        let mut wrist = 0.22 + 0.35 * (((phase(-1.0) - 0.07) * TAU).cos() * side) * run + 0.10 * drift(clock * 0.9 + side * 3.0) * still + 0.25 * b.crouch - 0.45 * b.howl;
        // Reaches out for whoever it jumps at, or lies there with its arms spread.
        for (weight, to) in [(b.leap, [-2.25, 0.30, -0.35, -0.45]), (b.dash, [-2.05 - 0.15 * side, 0.12, -0.25, -0.35]), (b.fallen, [-0.75 + 0.35 * flail * kicks, 1.05 + 0.25 * flail * kicks, -0.7, 0.35])] {
            lift += (to[0] - lift) * weight;
            out += (to[1] - out) * weight;
            elbow += (to[2] - elbow) * weight;
            wrist += (to[3] - wrist) * weight;
        }
        if claws == side {
            (lift, out) = (through(lift, -2.55, -0.55), through(out, 0.75, -0.50));
            (elbow, wrist) = (through(elbow, -1.35, -0.22), through(wrist, -0.75, 0.65));
        } else if claws != 0.0 {
            // The other one swings back.
            (lift, out, elbow) = (through(lift, lift - 0.25, lift + 0.65), through(out, out, out + 0.30), through(elbow, elbow - 0.2, elbow - 0.4));
        } else if bites {
            // Holds on to it with both.
            (lift, out) = (through(lift, lift + 0.45, -1.15), through(out, out + 0.30, -0.02));
            (elbow, wrist) = (through(elbow, elbow - 0.5, -0.75), through(wrist, -0.3, 0.75));
        }
        [lift, out, elbow, wrist]
    });
    Pose { hips, chest, head, jaw, legs, arms }
}

pub fn pose(beasts: Query<(Entity, &Beast)>, below: Query<&Children>, mut limbs: Query<(&Limb, &mut Transform), Without<Beast>>) {
    for (entity, b) in &beasts {
        let p = pose_of(b);
        let of = |side: f32| if side > 0.0 { 1 } else { 0 };
        let claw = match b.strike {
            Some((Attack::LeftClaw, t)) => Some((-1.0, t)),
            Some((Attack::RightClaw, t)) => Some((1.0, t)),
            _ => None,
        };
        for part in below.iter_descendants(entity) {
            let Ok((limb, mut place)) = limbs.get_mut(part) else { continue };
            *place = match *limb {
                Limb::Hips => p.hips,
                Limb::Chest => p.chest,
                Limb::Head => p.head,
                Limb::Jaw => Transform::from_translation(JAW).with_rotation(Quat::from_rotation_x(p.jaw)),
                Limb::Ear(side) => {
                    // Laid back when it runs or strikes, and pricked up one after the other when nothing happens.
                    let angry = (0.75 * b.moving + 0.9 * b.wound + if b.strike.is_some() { 0.9 } else { 0.0 } + 0.5 * b.howl + 0.6 * b.dazed).min(1.0);
                    let flick = twitch(b.clock, if side > 0.0 { 0.37 } else { 0.81 });
                    ear_at(side).with_rotation(
                        Quat::from_rotation_y(side * 0.35 * flick) * Quat::from_rotation_z(-side * (0.30 * angry + 0.22 * flick.abs())) * Quat::from_rotation_x(-0.75 * angry + 0.15 * flick),
                    )
                }
                Limb::UpperArm(side) => {
                    let [lift, out, ..] = p.arms[of(side)];
                    Transform::from_translation((SHOULDER - WAIST) * Vec3::new(side, 1.0, 1.0)).with_rotation(Quat::from_rotation_z(side * out) * Quat::from_rotation_x(lift))
                }
                Limb::Forearm(side) => {
                    // Turned in a little, like arms that hang.
                    Transform::from_xyz(0.0, -UPPER_ARM, 0.0).with_rotation(Quat::from_rotation_y(-side * 0.35) * Quat::from_rotation_x(p.arms[of(side)][2]))
                }
                Limb::Hand(side) => Transform::from_xyz(0.0, -FOREARM, 0.0).with_rotation(Quat::from_rotation_z(-side * 0.08) * Quat::from_rotation_x(p.arms[of(side)][3])),
                Limb::Thigh(side) => aim(p.legs[of(side)].hip, p.legs[of(side)].knee),
                Limb::Shin(side) => aim(p.legs[of(side)].knee, p.legs[of(side)].heel),
                Limb::Foot(side) => aim(p.legs[of(side)].heel, p.legs[of(side)].ball),
                Limb::Toes(side) => {
                    let leg = &p.legs[of(side)];
                    Transform::from_translation(leg.ball).with_rotation(Quat::from_rotation_y(side * 0.12) * Quat::from_rotation_x(leg.toes))
                }
                Limb::Tail(part) => {
                    let at = if part == 0 { v(0.0, 0.02, -0.125) } else { v(0.0, 0.0, -TAIL) };
                    let sag = [-0.42, -0.16, 0.20][part];
                    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(b.tail[part].x) * Quat::from_rotation_x(sag + b.tail[part].y))
                }
                Limb::Ice => Transform::from_xyz(0.0, 0.62, 0.08).with_scale(if b.iced { Vec3::new(1.02, 1.30, 0.92) } else { Vec3::ZERO }),
                Limb::Cut(side) => {
                    let t = claw.filter(|(s, _)| *s == side).map_or(1.0, |(_, t)| t);
                    let seen = smooth((t - 0.14) / 0.08) * (1.0 - smooth((t - 0.30) / 0.28));
                    let size = if seen > 0.0 { Vec3::new(1.0 + 0.25 * t, seen, 1.0) } else { Vec3::ZERO };
                    Transform::from_xyz(0.0, 0.62, 0.66).with_rotation(Quat::from_rotation_x(-0.5)).with_scale(size)
                }
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_body_is_sound() {
        for (name, shape) in [
            ("hips", hips()), ("chest", chest()), ("head", head()), ("eyes", eyes()), ("jaw", jaw()), ("ear", ear(-1.0)),
            ("upper arm", upper_arm(-1.0)), ("forearm", forearm(1.0)), ("left hand", hand(-1.0)), ("right hand", hand(1.0)),
            ("thigh", thigh(1.0)), ("shin", shin(1.0)), ("foot", foot(1.0)), ("toes", toes()),
            ("tail", tail(0)), ("middle of the tail", tail(1)), ("end of the tail", tail(2)), ("rags", rags()), ("cuts", cuts(1.0)),
        ] {
            shape.check(name);
        }
    }

    fn seen() -> Seen {
        let claws = Claws { since: 0, count: 0, last: 0 };
        Seen {
            who: None, at: Vec3::ZERO, facing: 0.0, claws, health: 60, is_down: false, slips: false, is_dazed: false, is_iced: false,
            crouch: 0.0, howl: 0.0, leap: 0.0, dash: None, winds_up: 0.0, is_new: false,
        }
    }

    /// Where its joints and the ends of its limbs are, without turning around.
    fn joints(b: &Beast) -> Vec<Vec3> {
        let p = pose_of(b);
        let chest = p.hips * p.chest;
        let mut all = vec![p.hips.translation, chest.translation, chest * p.head * v(0.0, 0.03, 0.31)];
        for (side, [lift, out, elbow, wrist]) in [-1.0, 1.0].into_iter().zip(p.arms) {
            let upper = chest * Transform::from_translation((SHOULDER - WAIST) * v(side, 1.0, 1.0)).with_rotation(Quat::from_rotation_z(side * out) * Quat::from_rotation_x(lift));
            let fore = upper * Transform::from_xyz(0.0, -UPPER_ARM, 0.0).with_rotation(Quat::from_rotation_x(elbow));
            let hand = fore * Transform::from_xyz(0.0, -FOREARM, 0.0).with_rotation(Quat::from_rotation_x(wrist));
            all.extend([fore.translation, hand.translation, hand * v(0.0, -0.15, 0.0)]);
        }
        p.legs.iter().for_each(|l| all.extend([l.knee, l.heel, l.ball]));
        all
    }

    /// Runs, stops, raises its claws, strikes, bites, gets hit, stands about, falls and gets up again.
    #[test]
    fn nothing_of_it_ever_jumps() {
        // In such small steps that only a jump can be far.
        const DT: f32 = 1.0 / 1920.0;
        let (mut b, mut s) = (Beast { health: 60, ..default() }, seen());
        let mut last: Option<Vec<Vec3>> = None;
        for frame in 0..1920 * 8 {
            let t = frame as f32 * DT;
            let runs = t < 1.0 || (5.0..6.0).contains(&t);
            // Attacks every half a second, with something in the way.
            let since = (t - 1.2) % 0.5;
            let attacks = (1.2..3.2).contains(&t);
            s.winds_up = if (1.0..2.9).contains(&t) { ((t - 1.0) % 0.5 / 0.2).min(1.0) * if (t - 1.0) % 0.5 < 0.2 { 1.0 } else { 0.0 } } else { 0.0 };
            s.claws.count = if t < 1.2 { 0 } else { 1 + ((t.min(3.1) - 1.2) / 0.5) as u32 };
            s.facing = if t > 5.5 { PI / 2.0 } else { 0.0 };
            s.health = if t > 3.5 { 50 } else { 60 };
            s.is_dazed = (3.5..3.8).contains(&t);
            s.is_down = (6.5..7.2).contains(&t);
            s.dash = (5.0..5.3).contains(&t).then(|| (Vec3::Z, (t - 5.0) / 0.3));
            b.live(&s, if runs { 5.0 * DT } else { 0.0 }, Some(1.0), if attacks { since / 0.4 } else { 9.0 }, DT);
            let now = joints(&b);
            assert!(now.iter().all(|j| j.is_finite()));
            if let Some(last) = &last {
                for (i, (a, b)) in now.iter().zip(last).enumerate() {
                    assert!(a.distance(*b) < 0.025, "joint {i} at {t}: {b} to {a}");
                }
            }
            last = Some(now);
        }
    }

    #[test]
    fn feet_stay_where_they_are_on_the_ground() {
        let mut b = Beast { health: 60, ..default() };
        let mut far = 0.0;
        let mut last: [Option<f32>; 2] = [None; 2];
        let mut stood = 0;
        for _ in 0..600 {
            let went = 5.0 / 200.0;
            far += went;
            b.live(&seen(), went, None, 9.0, 1.0 / 200.0);
            for (i, leg) in pose_of(&b).legs.iter().enumerate() {
                let gap = leg.heel.distance(leg.hip);
                assert!((leg.knee.distance(leg.hip) - THIGH).abs() < 1e-3 && gap <= THIGH + SHIN, "{gap}");
                let at = (b.stride + if i == 1 { 0.5 } else { 0.0 }).rem_euclid(1.0);
                // Only once it is at full speed.
                if far > 3.0 && at < STANCE * 0.85 {
                    let ground = far + leg.ball.z * SIZE;
                    assert!((leg.ball.y - SOLE).abs() < 0.02, "{at}: {}", leg.ball);
                    if let Some(before) = last[i].replace(ground) {
                        assert!((ground - before).abs() < 0.012, "{at}: slides by {}", ground - before);
                        stood += 1;
                    }
                } else {
                    last[i] = None;
                }
            }
        }
        assert!(stood > 100);
    }

    #[test]
    fn it_comes_closer_without_a_jump() {
        use WolfPhase::*;
        let far = |phase, age: i64| approach(phase, age as f32).0;
        assert_eq!((far(Stalking, 0), far(Lurking, 0), far(Leaping, Werewolf::LEAP_MS)), (COMES, LURKS, 0.0));
        assert!((far(Stalking, Werewolf::STALK_MS) - LURKS).abs() < 1e-3 && (far(Leaping, 0) - LURKS).abs() < 1e-3);
        // Over the wall, not through it.
        let over_the_wall = (0..Werewolf::LEAP_MS).map(|t| approach(Leaping, t as f32)).find(|(away, ..)| *away < 0.75).unwrap();
        assert!(over_the_wall.1 > 0.6, "{over_the_wall:?}");
    }
}
