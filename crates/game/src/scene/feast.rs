//! A feast: the glutton, a ball with horns, three eyes and very sharp fangs, and the imps, who are red as long as
//! they hunt it, and blue, in tears and shaking all over once they are hunted themselves.

use super::{
    Chance,
    fx::Fx,
    ideas::Looks,
    kit::{Kit, Metal, turn_to},
    models::{STILL, v},
    shape::{Paint, Shape, lit, on_ball},
    stage::{Stage, solid, turn_between},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
};

const HERE: Transform = Transform::IDENTITY;
/// Of the glutton, and how high its middle is.
const SIZE: f32 = 0.46;

// --- The glutton ---------------------------------------------------------------------------------

/// Where the warts of its skin are, and how large.
fn warts() -> Vec<(Vec3, f32)> {
    let mut c = Chance::new(4_113);
    (0..46).map(|_| (c.direction(), c.range(0.010, 0.030))).collect()
}

/// Its skin at a place of a ball.
fn skin(warts: &[(Vec3, f32)], n: Vec3) -> Vec3 {
    let lumps: f32 = warts.iter().map(|(at, high)| high * (-n.distance_squared(*at) * 95.0).exp()).sum();
    // Folds that run back from the mouth.
    let folds = 0.008 * (n.y.abs() * 34.0).sin() * (1.0 - n.y.abs());
    n * SIZE * (1.0 + lumps * 2.0 + folds)
}

/// A bent fang, from the rim of the mouth to its point. `up` is -1 for those above.
fn fang(s: &mut Shape, angle: f32, out: f32, long: f32, up: f32) {
    let away = v(angle.sin(), 0.0, angle.cos());
    let wide = 0.016 + long * 0.13;
    let path: Vec<(Vec3, f32)> = (0..=6)
        .map(|k| {
            let t = k as f32 / 6.0;
            (away * (out + 0.030 * (t * PI).sin()) + Vec3::Y * up * (long * t - 0.015), wide * (1.0 - t).powf(0.8))
        })
        .collect();
    s.tube(&path, 8, |_, _| 1.0, |_, t, _, n| (Paint::Fang, (0.25 + 0.75 * t) * lit(0.55, 1.0, n)));
}

/// The gums all around the mouth, and what one sees behind them: `high` is how far that goes up.
fn mouth(s: &mut Shape, high: f32) {
    s.sheet(40, 5, |u, t| on_ball(u, 0.5) * 0.44 * t + Vec3::Y * high * (1.0 - t * t), |_, t, _, _| (Paint::Maw, 0.55 * t * t));
    let rim: Vec<(Vec3, f32)> = (0..=48).map(|k| (on_ball((k % 48) as f32 / 48.0, 0.5) * 0.448, 0.024)).collect();
    s.tube(&rim, 7, |_, _| 1.0, |_, _, _, n| (Paint::Gut, lit(0.1, 0.75, n)));
}

/// The upper half of the glutton, around the middle of it.
fn upper() -> Shape {
    let (mut s, warts) = (Shape::default(), warts());
    let shade = |p: Vec3, n: Vec3| {
        // Dark stripes over its back.
        let stripe = (0.5 + 0.5 * (p.z * 26.0 + (p.x * 9.0).sin() * 1.4).sin()).powi(3) * (0.35 - p.z).clamp(0.0, 0.5);
        lit(0.15, 1.0, n) * (1.0 - stripe)
    };
    s.sheet(64, 20, |u, t| skin(&warts, on_ball(u, 0.5 + 0.5 * t)), |_, _, p, n| (Paint::Glut, shade(p, n)));
    mouth(&mut s, 0.16);
    for k in -6..=6i32 {
        let long = match k.abs() { 1 => 0.205, 4 => 0.15, 0 => 0.07, 2 | 5 => 0.095, _ => 0.075 };
        fang(&mut s, k as f32 * 0.27, 0.462, long, -1.0);
    }
    for side in [-1.0, 1.0] {
        let horn: Vec<(Vec3, f32)> = (0..=9)
            .map(|k| {
                let t = k as f32 / 9.0;
                (v(side * (0.24 + 0.26 * (t * 1.7).sin()), 0.34 + 0.30 * t, -0.04 - 0.10 * t + 0.16 * t * t), 0.062 * (1.0 - t).powf(0.7))
            })
            .collect();
        s.tube(&horn, 10, |_, t| 1.0 + 0.10 * (t * 46.0).sin() * (1.0 - t), |_, t, _, n| (Paint::Fang, lit(0.1, 0.9, n) * (0.35 + 0.65 * t)));
        // A heavy brow, so that it looks as hungry as it is.
        s.rod(v(side * 0.045, 0.405, 0.265), v(side * 0.275, 0.415, 0.150), (0.040, 0.030), 9, Paint::Glut, (0.0, 0.55));
    }
    // Spikes down its back.
    for k in 0..6 {
        let a = 0.10 + k as f32 * 0.27;
        let out = v(0.0, a.cos(), -a.sin());
        let size = 1.0 - 0.10 * (k as f32 - 1.5).abs();
        s.rod(out * 0.44, out * (0.46 + 0.17 * size) - Vec3::Z * 0.05, (0.055 * size, 0.0), 8, Paint::Gut, (0.1, 0.9));
    }
    s
}

/// The lower half, with its tongue.
fn lower() -> Shape {
    let (mut s, warts) = (Shape::default(), warts());
    s.sheet(
        64,
        16,
        |u, t| skin(&warts, on_ball(u, 0.5 * t)),
        |_, _, p, n| {
            let is_belly = p.z > 0.02 && p.x.abs() < 0.10 + 0.55 * p.z;
            // The belly has plates like that of a crocodile.
            if is_belly { (Paint::Belly, lit(0.35, 1.2, n) * (0.75 + 0.25 * (p.y * 42.0).sin())) } else { (Paint::Glut, lit(0.05, 0.9, n)) }
        },
    );
    let mut floor = Shape::default();
    mouth(&mut floor, 0.10);
    s.add(&floor, Transform::from_rotation(Quat::from_rotation_z(PI)));
    for k in -5..=5i32 {
        let long = match k.abs() { 2 => 0.165, 5 => 0.11, 0 => 0.06, _ => 0.085 };
        // Between those above.
        fang(&mut s, k as f32 * 0.27 + if k < 0 { 0.135 } else { -0.135 } * f32::from(k != 0), 0.430, long, 1.0);
    }
    let tongue: Vec<(Vec3, f32)> = (0..=10)
        .map(|k| {
            let t = k as f32 / 10.0;
            (v(0.03 * (t * 5.0).sin(), 0.005 + 0.075 * (t * 2.6).sin(), -0.10 + 0.70 * t), 0.085 * (1.0 - 0.55 * t * t) * if k == 10 { 0.5 } else { 1.0 })
        })
        .collect();
    s.tube(&tongue, 12, |a, _| 0.72 + 0.28 * a.cos().abs(), |_, t, _, n| (Paint::Gut, lit(0.15, 0.85, n) * (0.6 + 0.4 * t)));
    s
}

/// Three eyes with a slit in each, one of them larger than the others: the balls, and what is dark in them.
fn eyes() -> [Shape; 2] {
    let (mut ball, mut slit) = (Shape::default(), Shape::default());
    for (at, size) in [(v(0.0, 0.30, 0.335), 0.098), (v(-0.205, 0.245, 0.315), 0.068), (v(0.205, 0.245, 0.315), 0.068)] {
        let turn = Quat::from_rotation_arc(Vec3::Z, at.normalize());
        ball.ball(at, Vec3::splat(size), turn, 10, Paint::Amber, (0.6, 1.0));
        slit.ball(at + turn * Vec3::Z * size * 0.86, v(size * 0.22, size * 0.72, size * 0.24), turn, 8, Paint::Hollow, (0.0, 0.1));
    }
    [ball, slit]
}

/// Around where it is fixed.
fn foot() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.05, 0.0), v(0.0, -0.05, 0.01), (0.060, 0.050), 9, Paint::Glut, (0.0, 0.6));
    s.ball(v(0.0, -0.065, 0.055), v(0.095, 0.050, 0.125), STILL, 8, Paint::Glut, (0.1, 0.9));
    for k in -1..=1 {
        let x = k as f32 * 0.055;
        s.rod(v(x, -0.070, 0.140), v(x * 1.35, -0.095, 0.235), (0.024, 0.0), 6, Paint::Fang, (0.3, 1.0));
    }
    s
}

// --- The imps ------------------------------------------------------------------------------------

/// All of an imp that does not move by itself, in no colour of its own.
fn imp() -> Shape {
    let mut s = Shape::default();
    s.sheet(
        36,
        20,
        |u, t| {
            let n = on_ball(u, t);
            // Wide cheeks and a pointed chin.
            let cheeks = 1.0 + 0.10 * (-(n.y + 0.25).powi(2) * 9.0).exp();
            v(0.0, 0.535, 0.0) + n * v(0.345 * cheeks, 0.335, 0.330 * cheeks)
        },
        |_, _, _, n| (Paint::Blank, lit(0.25, 1.0, n)),
    );
    s.ball(v(0.0, 0.20, 0.0), v(0.215, 0.185, 0.190), STILL, 9, Paint::Blank, (0.1, 0.8));
    // A lighter belly with a navel.
    s.ball(v(0.0, 0.19, 0.055), v(0.150, 0.140, 0.155), STILL, 8, Paint::Blank, (0.6, 1.0));
    for side in [-1.0, 1.0] {
        let ear = Quat::from_rotation_z(-side * 1.15) * Quat::from_rotation_y(side * 0.35);
        s.sheet(
            12,
            6,
            |u, t| {
                let n = on_ball(u, t);
                v(side * 0.33, 0.60, -0.02) + ear * v(n.x * 0.085 * (1.0 - 0.5 * n.y), 0.13 + 0.17 * n.y, n.z * 0.035)
            },
            |_, _, _, n| (Paint::Blank, lit(0.1, 0.8, n)),
        );
    }
    // A tuft of hair like a flame.
    for (x, lean) in [(-0.05, -0.05), (0.0, 0.03), (0.05, 0.10)] {
        s.rod(v(x, 0.845, -0.02), v(x + lean, 0.985 - x.abs(), -0.10), (0.035, 0.0), 6, Paint::Blank, (0.0, 0.5));
    }
    s
}

/// In the colour of the player.
fn horns() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        let path: Vec<(Vec3, f32)> = (0..=8)
            .map(|k| {
                let t = k as f32 / 8.0;
                (v(side * (0.17 + 0.17 * (t * 2.5).sin()), 0.77 + 0.34 * t, 0.06 + 0.10 * t * t), 0.066 * (1.0 - t).powf(0.65))
            })
            .collect();
        s.tube(&path, 9, |_, _| 1.0, |_, t, _, n| (Paint::White8, lit(0.1, 1.0, n) * (0.5 + 0.5 * t)));
    }
    s
}

/// The parts that move, each around where it is fixed.
fn limb(part: Part) -> Shape {
    let mut s = Shape::default();
    match part {
        Part::Arm(_) => {
            s.rod(Vec3::ZERO, v(0.10, -0.10, 0.07), (0.045, 0.036), 8, Paint::Blank, (0.1, 0.8));
            s.ball(v(0.115, -0.115, 0.095), Vec3::splat(0.058), STILL, 7, Paint::Blank, (0.2, 1.0));
            for k in -1..=1 {
                let k = k as f32;
                s.rod(v(0.115 + k * 0.032, -0.125, 0.135), v(0.120 + k * 0.055, -0.150, 0.215), (0.017, 0.0), 5, Paint::Fang, (0.3, 1.0));
            }
        }
        Part::Leg(_) => {
            s.rod(Vec3::ZERO, v(0.01, -0.10, 0.0), (0.058, 0.044), 8, Paint::Blank, (0.0, 0.7));
            s.ball(v(0.015, -0.105, 0.045), v(0.070, 0.038, 0.105), STILL, 7, Paint::Blank, (0.1, 0.9));
            for k in -1..=1 {
                let x = 0.015 + k as f32 * 0.040;
                s.rod(v(x, -0.112, 0.125), v(x, -0.125, 0.185), (0.016, 0.0), 5, Paint::Fang, (0.3, 1.0));
            }
        }
        Part::Wing(_) => {
            // Skin between four fingers.
            let tips = [v(0.10, 0.34, -0.03), v(0.36, 0.30, -0.08), v(0.46, 0.06, -0.12), v(0.30, -0.13, -0.08), v(0.04, -0.10, 0.0)];
            for pair in tips.windows(2) {
                let dent = (pair[0] + pair[1]) * 0.41;
                for (a, b) in [(pair[0], dent), (dent, pair[1])] {
                    s.flat(&[Vec3::ZERO, a, b], Paint::Blank, 0.30);
                    s.flat(&[Vec3::ZERO, b, a], Paint::Blank, 0.42);
                }
            }
            for tip in &tips[..4] {
                s.rod(Vec3::ZERO, *tip * 1.04, (0.020, 0.008), 6, Paint::Blank, (0.3, 1.0));
            }
        }
        Part::Tail => {
            let path: Vec<(Vec3, f32)> = (0..=12)
                .map(|k| {
                    let t = k as f32 / 12.0;
                    (v(0.13 * (t * 4.4).sin(), -0.02 + 0.40 * t * t, -0.36 * (t * 1.9).sin()), 0.032 - 0.014 * t)
                })
                .collect();
            s.tube(&path, 7, |_, _| 1.0, |_, _, _, n| (Paint::Blank, lit(0.1, 0.9, n)));
            let (end, _) = path[12];
            s.crystal(end - Vec3::Y * 0.03, end + v(-0.03, 0.15, 0.02), 0.062, Paint::Blank, (0.2, 1.0));
        }
    }
    if part.is_left() { s.mirrored() } else { s }
}

/// The eyes of an imp, and what they look with.
fn stare() -> [Shape; 2] {
    let (mut white, mut dark) = (Shape::default(), Shape::default());
    for side in [-1.0, 1.0] {
        let turn = Quat::from_rotation_y(side * 0.35);
        white.ball(v(side * 0.135, 0.57, 0.275), v(0.090, 0.110, 0.06), turn, 8, Paint::White8, (0.6, 1.0));
        dark.ball(v(side * 0.138, 0.560, 0.328), v(0.043, 0.058, 0.022), turn, 7, Paint::Hollow, (0.0, 0.3));
    }
    [white, dark]
}

/// What its face has on top of that as long as it hunts: brows that go down in the middle, and a grin full of teeth.
fn grin() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.rod(v(side * 0.030, 0.635, 0.350), v(side * 0.255, 0.735, 0.245), (0.030, 0.022), 7, Paint::Hollow, (0.0, 0.4));
    }
    let along = |x: f32| {
        let bend = 0.075 * x * x;
        v(x * 0.185, 0.375 + bend, 0.338 - 0.075 * x * x)
    };
    let mouth: Vec<(Vec3, f32)> = (0..=12).map(|k| k as f32 / 6.0 - 1.0).map(|x| (along(x), 0.050 * (1.0 - x * x).max(0.02).sqrt())).collect();
    s.tube(&mouth, 8, |_, _| 1.0, |_, _, _, _| (Paint::Hollow, 0.1));
    for k in -3..=3i32 {
        let at = along(k as f32 / 3.8) + v(0.0, 0.0, 0.044);
        s.rod(at + Vec3::Y * 0.036, at - Vec3::Y * 0.012, (0.020, 0.0), 5, Paint::Fang, (0.7, 1.0));
        if k != 3 {
            let at = along((k as f32 + 0.5) / 3.8) + v(0.0, 0.0, 0.044);
            s.rod(at - Vec3::Y * 0.038, at + Vec3::Y * 0.008, (0.018, 0.0), 5, Paint::Fang, (0.6, 0.9));
        }
    }
    s
}

/// And when it is afraid: brows that go up in the middle, and a mouth that wails.
fn wail() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.rod(v(side * 0.055, 0.750, 0.285), v(side * 0.235, 0.675, 0.262), (0.022, 0.016), 7, Paint::Hollow, (0.0, 0.4));
    }
    s.ball(v(0.0, 0.345, 0.300), v(0.105, 0.085, 0.045), STILL, 9, Paint::Hollow, (0.0, 0.1));
    // The lower lip trembles.
    let lip: Vec<(Vec3, f32)> = (0..=16)
        .map(|k| {
            let t = k as f32 / 8.0 - 1.0;
            (v(t * 0.125, 0.268 + 0.045 * t * t + 0.014 * (k as f32 * PI / 2.0).sin(), 0.305 - 0.03 * t * t), 0.018)
        })
        .collect();
    s.tube(&lip, 6, |_, _| 1.0, |_, _, _, _| (Paint::Hollow, 0.0));
    s
}

// --- What there is to eat ------------------------------------------------------------------------

/// A sweet in its paper.
fn candy(paint: Paint) -> Shape {
    let mut s = Shape::default();
    let turn = Quat::from_rotation_z(0.5);
    s.sheet(
        14,
        8,
        |u, t| turn * (on_ball(u, t) * v(0.080, 0.066, 0.066)),
        |u, t, _, n| (if ((u + t * 0.5) * 5.0).fract() < 0.4 { Paint::White8 } else { paint }, lit(0.4, 1.0, n)),
    );
    for side in [-1.0, 1.0] {
        s.rod(turn * v(side * 0.075, 0.0, 0.0), turn * v(side * 0.150, 0.0, 0.0), (0.012, 0.055), 9, paint, (0.4, 1.0));
    }
    s
}

/// Very hot.
fn chili() -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=14)
        .map(|k| {
            let t = k as f32 / 14.0;
            (v(0.20 * t * t - 0.05, 0.20 - 0.44 * t, 0.0), 0.088 * (t * 12.0).min(1.0).powf(0.5) * (1.0 - t.powi(3)))
        })
        .collect();
    s.tube(&path, 14, |a, _| 1.0 + 0.05 * (a * 3.0).cos(), |_, _, _, n| (Paint::Berry, lit(0.35, 1.0, n)));
    s.ball(v(-0.05, 0.205, 0.0), v(0.070, 0.030, 0.070), STILL, 7, Paint::LeafDeep, (0.3, 1.0));
    s.tube(&[(v(-0.05, 0.20, 0.0), 0.022), (v(-0.055, 0.27, 0.0), 0.018), (v(-0.10, 0.33, 0.02), 0.022)], 7, |_, _| 1.0, |_, _, _, n| (Paint::LeafDeep, lit(0.3, 1.0, n)));
    s
}

// --- Ready to be used ----------------------------------------------------------------------------

pub struct Dishes {
    jaws: [Handle<Mesh>; 2],
    eyes: [Handle<Mesh>; 2],
    foot: Handle<Mesh>,
    imp: Handle<Mesh>,
    horns: Handle<Mesh>,
    limbs: Vec<(Part, Handle<Mesh>)>,
    stare: [Handle<Mesh>; 2],
    grin: Handle<Mesh>,
    wail: Handle<Mesh>,
    /// What its eyes glow with, and those of the imps.
    amber: Metal,
    whites: Metal,
    tears: Metal,
    /// The skin of imps: red while they hunt, blue while they are afraid, and white for a moment before that is over.
    skins: [Metal; 3],
    pub candies: Vec<Handle<Mesh>>,
    pub chili: Handle<Mesh>,
    pub hot: Metal,
}

impl Dishes {
    pub fn new(meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, painted: &Metal) -> Self {
        let plain = mats.get(painted).expect("the paint is there").clone();
        let mut skin = |r: f32, g: f32, b: f32, glow: f32| {
            mats.add(StandardMaterial {
                base_color: Color::linear_rgb(r, g, b),
                emissive: LinearRgba::rgb(r, g, b) * glow,
                emissive_exposure_weight: 1.0,
                ..plain.clone()
            })
        };
        let skins = [skin(0.95, 0.055, 0.030, 10.0), skin(0.05, 0.13, 1.0, 22.0), skin(0.95, 0.95, 1.0, 26.0)];
        let hot = skin(1.0, 0.75, 0.65, 0.0);
        let mut glow = |r: f32, g: f32, b: f32, base: f32, strength: f32| {
            mats.add(StandardMaterial {
                base_color: Color::linear_rgb(r * base, g * base, b * base),
                emissive: LinearRgba::rgb(r, g, b) * strength,
                emissive_exposure_weight: 1.0,
                perceptual_roughness: 0.4,
                ..default()
            })
        };
        let (amber, whites, tears) = (glow(0.72, 1.0, 0.10, 0.5, 120.0), glow(1.0, 1.0, 1.0, 0.9, 60.0), glow(0.45, 0.85, 1.0, 0.7, 210.0));
        let mut mesh = |shape: Shape| meshes.add(shape.finish());
        Dishes {
            jaws: [mesh(upper()), mesh(lower())],
            eyes: eyes().map(&mut mesh),
            foot: mesh(foot()),
            imp: mesh(imp()),
            horns: mesh(horns()),
            limbs: PARTS.into_iter().map(|part| (part, mesh(limb(part)))).collect(),
            stare: stare().map(&mut mesh),
            grin: mesh(grin()),
            wail: mesh(wail()),
            amber,
            whites,
            tears,
            skins,
            candies: [Paint::Pink, Paint::Violet, Paint::LeafTeal, Paint::Carrot].map(|p| mesh(candy(p))).into(),
            chili: mesh(chili()),
            hot,
        }
    }

    /// So that they can be made ready behind the menu.
    pub fn samples(&self, painted: &Metal) -> Vec<(Handle<Mesh>, Metal)> {
        let skins = self.skins.iter().map(|skin| (self.imp.clone(), skin.clone()));
        skins.chain([(self.jaws[0].clone(), painted.clone()), (self.eyes[0].clone(), self.amber.clone()), (self.chili.clone(), self.hot.clone())]).collect()
    }
}

/// -1 is left.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Part {
    Arm(f32),
    Leg(f32),
    Wing(f32),
    Tail,
}

const PARTS: [Part; 7] = [Part::Arm(-1.0), Part::Arm(1.0), Part::Leg(-1.0), Part::Leg(1.0), Part::Wing(-1.0), Part::Wing(1.0), Part::Tail];

impl Part {
    /// Where it is fixed to the imp.
    fn home(self) -> Vec3 {
        match self {
            Part::Arm(s) => v(s * 0.185, 0.275, 0.05),
            Part::Leg(s) => v(s * 0.100, 0.130, 0.0),
            Part::Wing(s) => v(s * 0.130, 0.330, -0.20),
            Part::Tail => v(0.0, 0.160, -0.15),
        }
    }
    /// How it is turned, by how much it is afraid and moves, from 0 to 1, and by how far it has walked.
    fn turn(self, t: f32, walk: f32, moving: f32, is_scared: bool) -> Quat {
        match self {
            // Hands up, or stretched out for the glutton.
            Part::Arm(s) if is_scared => Quat::from_rotation_z(s * (1.75 + 0.22 * (t * 31.0 + s).sin())) * Quat::from_rotation_x(-0.3),
            Part::Arm(s) => Quat::from_rotation_x(-0.75 - 0.45 * (walk + if s > 0.0 { PI } else { 0.0 }).sin() * moving) * Quat::from_rotation_y(-s * (0.35 + 0.10 * (t * 5.0).sin())),
            Part::Leg(s) if is_scared => Quat::from_rotation_z(-s * (0.16 + 0.13 * (t * 43.0).sin())) * Quat::from_rotation_x(walk.sin() * s * 0.9 * moving),
            Part::Leg(s) => Quat::from_rotation_x(walk.sin() * s * 0.9 * moving),
            // Folded when it is afraid.
            Part::Wing(s) if is_scared => Quat::from_rotation_y(s * (1.15 + 0.05 * (t * 37.0).sin())),
            Part::Wing(s) => Quat::from_rotation_y(-s * (0.10 + 0.55 * (t * 13.0).sin())),
            Part::Tail if is_scared => Quat::from_rotation_x(-1.5) * Quat::from_rotation_y(0.1 * (t * 41.0).sin()),
            Part::Tail => Quat::from_rotation_z(0.35 * (t * 4.3).sin()) * Quat::from_rotation_x(0.15 * (t * 3.1).sin()),
        }
    }
    fn is_left(self) -> bool {
        matches!(self, Part::Arm(s) | Part::Leg(s) | Part::Wing(s) if s < 0.0)
    }
}

// --- On the board --------------------------------------------------------------------------------

/// What moves in a feast. With the number of the player.
#[derive(Component)]
pub(super) enum Moving {
    /// A half of the glutton: 1 is up, and -1 is down.
    Jaw(f32),
    Foot(f32),
    Limb(usize, Part),
    /// One of the tears: on which side, and how much later than the first one, from 0 to 1.
    Tear(f32, f32),
}

/// What only imps that are afraid have, or only the others.
#[derive(Component)]
pub(super) struct Face {
    is_scared: bool,
}

/// The skin of an imp.
#[derive(Component)]
pub(super) struct Skin;

struct Guest {
    entity: Entity,
    facing: f32,
    spot: Vec2,
    walk: f32,
    moving: f32,
}

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    guests: HashMap<usize, Guest>,
}

fn spawn_glutton(commands: &mut Commands, kit: &Kit, root: Entity) -> Entity {
    let (looks, painted) = (&kit.ideas.dishes, &kit.ideas.painted);
    let mut whole = commands.spawn((HERE, Visibility::Inherited, ChildOf(root)));
    whole.with_children(|p| {
        for (jaw, side) in looks.jaws.iter().zip([1.0, -1.0]) {
            p.spawn((Moving::Jaw(side), solid(jaw, painted, HERE))).with_children(|half| {
                if side > 0.0 {
                    half.spawn(solid(&looks.eyes[0], &looks.amber, HERE));
                    half.spawn(solid(&looks.eyes[1], painted, HERE));
                }
            });
        }
        for side in [-1.0, 1.0] {
            p.spawn((Moving::Foot(side), solid(&looks.foot, painted, HERE)));
        }
    });
    whole.id()
}

fn spawn_imp(commands: &mut Commands, kit: &Kit, root: Entity, player: usize, slot: usize) -> Entity {
    let (looks, painted) = (&kit.ideas.dishes, &kit.ideas.painted);
    let mut whole = commands.spawn((HERE, Visibility::Inherited, ChildOf(root)));
    whole.with_children(|p| {
        p.spawn((Skin, solid(&looks.imp, &looks.skins[0], HERE)));
        p.spawn(solid(&looks.horns, &kit.ideas.sheets[slot], HERE));
        for (part, mesh) in &looks.limbs {
            let is_bare = matches!(part, Part::Wing(_));
            let mut limb = p.spawn((Moving::Limb(player, *part), Skin, solid(mesh, &looks.skins[0], HERE)));
            if is_bare {
                limb.insert(NotShadowCaster);
            }
        }
        p.spawn(solid(&looks.stare[0], &looks.whites, HERE));
        p.spawn(solid(&looks.stare[1], painted, HERE));
        p.spawn((Face { is_scared: false }, Visibility::Inherited, solid(&looks.grin, painted, HERE)));
        p.spawn((Face { is_scared: true }, Visibility::Hidden, solid(&looks.wail, painted, HERE)));
        for k in 0..6 {
            let tear = Moving::Tear(if k % 2 == 0 { -1.0 } else { 1.0 }, (k / 2) as f32 / 3.0);
            p.spawn((tear, Face { is_scared: true }, Visibility::Hidden, NotShadowCaster, solid(&kit.ball, &looks.tears, Transform::from_scale(Vec3::ZERO))));
        }
    });
    whole.id()
}

/// How far the mouth of the glutton is open: slowly up, and then it snaps.
fn bite(t: f32) -> f32 {
    let t = (t * 2.7).fract();
    let open = if t < 0.62 { (t / 0.62 * PI / 2.0).sin() } else { (1.0 - (t - 0.62) / 0.20).max(0.0) };
    0.06 + 0.66 * open
}

#[allow(clippy::too_many_arguments)]
pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    kit: Res<Kit>,
    mut known: Local<Known>,
    mut places: Query<&mut Transform, Without<Moving>>,
    mut moving: Query<(&Moving, &mut Transform)>,
    mut faces: Query<(&Face, &mut Visibility)>,
    mut skins: Query<&mut MeshMaterial3d<StandardMaterial>, With<Skin>>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    if known.root != Some(root) {
        *known = Known { root: Some(root), ..default() };
    }
    let spots = round.spots();
    let (dt, clock, now) = (stage.dt, stage.clock, rules.now);
    known.guests.retain(|i, guest| {
        let keep = rules.feast.is_some() && rules.players[*i].is_alive();
        if !keep {
            commands.entity(guest.entity).despawn();
            let at = stage.place(spots.players[*i]);
            let is_eaten = rules.feast.is_some();
            for _ in 0..if is_eaten { 26 } else { 12 } {
                let away = fx.chance.direction();
                fx.puff(at + Vec3::Y * 0.4 + away * 0.2, away * 1.2, 0.15, 0.6, 0.5);
                if is_eaten {
                    fx.spark(at + Vec3::Y * 0.4, away * 4.0 + Vec3::Y * 2.0, 0.6, 0.022, Vec3::new(3.0, 6.0, 20.0));
                }
            }
        }
        keep
    });
    let Some(feast) = &rules.feast else { return };
    let scary = feast.is_scary(now);
    for (i, player) in rules.players.iter().enumerate().filter(|(_, p)| p.is_alive()) {
        let spot = spots.players[i];
        let ground = stage.place(spot);
        let is_glutton = i == feast.glutton;
        let guest = known.guests.entry(i).or_insert_with(|| Guest {
            entity: if is_glutton { spawn_glutton(&mut commands, &kit, root) } else { spawn_imp(&mut commands, &kit, root, i, round.slot(i).unwrap_or(0)) },
            facing: turn_to(player.facing),
            spot,
            walk: 0.0,
            moving: 0.0,
        });
        let went = guest.spot.distance(spot);
        let went = if went > 1.6 { 0.0 } else { went };
        guest.spot = spot;
        guest.walk += went * 9.0;
        let speed = if dt > 0.0 { (went / dt).min(1.0) } else { 0.0 };
        guest.moving += (speed - guest.moving) * (dt * 12.0).min(1.0);
        guest.facing += turn_between(guest.facing, turn_to(player.facing)) * (dt * 16.0).min(1.0);
        // Turned a little towards the viewer, or one would see only the back of its head.
        let turn = Quat::from_rotation_x(-0.45) * Quat::from_rotation_y(guest.facing);
        let place = if is_glutton {
            let size = if scary { 1.16 } else { 1.0 };
            let hop = 0.045 * guest.walk.sin().abs() * guest.moving;
            if scary {
                // The chili burns.
                for _ in 0..usize::from(fx.chance.unit() < dt * 60.0) {
                    let off = fx.chance.direction() * Vec3::new(0.30, 0.1, 0.30);
                    fx.spark(ground + Vec3::Y * 0.85 + off, off * 0.6 + Vec3::Y * 1.9, 0.55, 0.024, Vec3::new(22.0, 7.0, 1.0));
                }
            } else if fx.chance.unit() < dt * 5.0 {
                // Its mouth waters.
                let side = fx.chance.range(-0.2, 0.2);
                fx.water(ground + turn * Vec3::new(side, 0.0, 0.46) + Vec3::Y * 0.42, Vec3::new(0.0, -0.2, 0.1), 0.014);
            }
            stage.shine(ground + Vec3::Y * 1.5, if scary { Vec3::new(1.0, 0.42, 0.12) } else { Vec3::new(0.70, 0.40, 1.0) }, 13_000.0);
            Transform::from_translation(ground + Vec3::Y * (SIZE * size + 0.03 + hop)).with_rotation(turn).with_scale(Vec3::splat(size))
        } else if scary {
            // It cowers and shakes all over.
            let shake = |speed: f32| (clock * speed + i as f32 * 2.3).sin();
            let place = Transform::from_translation(ground + Vec3::new(0.050 * shake(61.0), 0.05, 0.022 * shake(47.0)))
                .with_rotation(turn * Quat::from_rotation_z(0.085 * shake(53.0)))
                .with_scale(Vec3::new(1.03 - 0.03 * shake(37.0), 0.90 + 0.03 * shake(37.0), 1.0));
            // Where its tears end up.
            if fx.chance.unit() < dt * 9.0 {
                let side = if fx.chance.unit() < 0.5 { -0.17 } else { 0.17 };
                let at = place.transform_point(Vec3::new(side, 0.04, 0.45));
                let away = fx.chance.direction() * Vec3::new(1.0, 0.0, 1.0);
                fx.spark(at, away * 0.9 + Vec3::Y * 1.3, 0.4, 0.018, Vec3::new(3.0, 8.0, 13.0));
            }
            stage.shine(ground + Vec3::Y * 1.4, Vec3::new(0.05, 0.10, 1.0), 7_000.0);
            place
        } else {
            // It hovers a little on its wings.
            let bob = 0.05 * (clock * 5.0 + i as f32 * 1.9).sin();
            stage.shine(ground + Vec3::Y * 1.4, Vec3::new(1.0, 0.22, 0.12), 7_000.0);
            Transform::from_translation(ground + Vec3::Y * (0.07 + bob)).with_rotation(turn * Quat::from_rotation_x(0.12 * guest.moving))
        };
        if let Ok(mut old) = places.get_mut(guest.entity) {
            *old = place;
        }
    }
    let glutton = known.guests.get(&feast.glutton).map_or((0.0, 0.0), |g| (g.walk, g.moving));
    let open = if feast.is_truce(now) { 0.06 + 0.10 * (0.5 + 0.5 * (clock * 5.0).sin()) } else { bite(clock * if scary { 1.35 } else { 1.0 }) };
    for (what, mut place) in &mut moving {
        *place = match what {
            Moving::Jaw(side) => Transform::from_rotation(Quat::from_rotation_x(-open * side * if *side > 0.0 { 0.62 } else { 0.85 })),
            Moving::Foot(side) => Transform::from_xyz(side * 0.20, -0.40, 0.02).with_rotation(Quat::from_rotation_x(0.35 - side * 0.8 * glutton.0.sin() * glutton.1)),
            Moving::Limb(player, part) => {
                let (walk, moving) = known.guests.get(player).map_or((0.0, 0.0), |g| (g.walk, g.moving));
                Transform::from_translation(part.home()).with_rotation(part.turn(clock + *player as f32 * 1.7, walk, moving, scary))
            }
            Moving::Tear(side, later) => {
                // It wells up in the eye, and then runs down over the cheek.
                let t = (clock * 1.15 + later + if *side > 0.0 { 0.17 } else { 0.0 }).fract();
                let down = ((t - 0.2) / 0.8).max(0.0).powf(1.5);
                let size = 0.052 * (t / 0.2).min(1.0);
                Transform::from_xyz(side * (0.150 + 0.03 * down), 0.485 - 0.44 * down, 0.350 + 0.030 * (down * PI).sin() + 0.045 * down)
                    .with_scale(Vec3::new(size, size * (1.25 + 0.7 * down), size * 0.7))
            }
        };
    }
    for (face, mut visibility) in &mut faces {
        visibility.set_if_neq(if face.is_scared == scary { Visibility::Inherited } else { Visibility::Hidden });
    }
    // They flash before it is over.
    let flashes = scary && feast.scared_until - now < 1500 && now % 400 < 200;
    let wanted = &kit.ideas.dishes.skins[usize::from(scary) + usize::from(flashes)];
    for mut material in &mut skins {
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

/// How much larger candy is than it was made, so that it can be seen from far away too.
pub const CANDY: f32 = 1.4;

/// How something to eat floats over its tile: its place, and what it looks like.
pub fn serve(looks: &Looks, is_chili: bool, at: Vec3) -> (Handle<Mesh>, Metal, Transform) {
    let dishes = &looks.dishes;
    let place = Transform::from_translation(at + Vec3::Y * if is_chili { 0.46 } else { 0.32 });
    if is_chili {
        return (dishes.chili.clone(), dishes.hot.clone(), place);
    }
    let kind = (at.x * 3.0 + at.z * 5.0).round().rem_euclid(dishes.candies.len() as f32) as usize;
    (dishes.candies[kind].clone(), looks.painted.clone(), place.with_rotation(Quat::from_rotation_y((at.x * 2.4 + at.z * 1.3) % TAU)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for (name, shape) in [("upper", upper()), ("lower", lower()), ("foot", foot()), ("imp", imp()), ("horns", horns()), ("grin", grin()), ("wail", wail()), ("candy", candy(Paint::Pink)), ("chili", chili())] {
            shape.check(name);
        }
        for shape in eyes().iter().chain(&stare()) {
            shape.check("eyes");
        }
        for part in PARTS {
            limb(part).check(&format!("{part:?}"));
        }
    }

    #[test]
    fn the_mouth_opens_and_shuts() {
        let open: Vec<f32> = (0..400).map(|k| bite(k as f32 * 0.005)).collect();
        assert!(open.iter().all(|o| (0.05..0.75).contains(o)));
        assert!(open.iter().any(|o| *o > 0.7) && open.iter().any(|o| *o < 0.07));
    }
}
