//! What moves in the sunken temple: air that rises from vents, mirrors and the ray of light that they lead to an eye,
//! a turtle as large as a cart, crystals, and what comes for their light. Then those who swim about there, and what
//! there is to take and to wear. For what only stands there see [`super::sunken`].

use super::{
    Chance,
    creatures::{Limb, Parts},
    foes::Doing,
    fx::Fx,
    kit::{Kit, Metal, turn_to},
    models::{STILL, polar, v},
    saurs::flow,
    shape::{Paint, Shape, lit, on_ball},
    stage::{Stage, heading, solid},
    toys::{even, glossy, hoop, on, spun},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{Angler, Dir, Hunt, Light, NpcKind, Pos, SHINES_MS, SWIMS_MS, StrikeKind, ThingKind, Turtle, WAVE_MS, WAVE_REACH, Waits, World as Rules};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// --- Models: air and light -----------------------------------------------------------------------

/// A ring of stones around a hole that air comes out of. One can walk over it.
fn vent() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(5401));
    spun(&mut s, on(0.0, 0.0, 0.0), &[(0.42, 0.0), (0.38, 0.035), (0.29, 0.050), (0.22, 0.030), (0.17, 0.008), (0.0, 0.006)], 26, Paint::Hollow);
    for k in 0..13 {
        let a = k as f32 * TAU / 13.0;
        let r = c.range(0.050, 0.075);
        s.ball(polar(a, 0.34 + c.range(-0.02, 0.03), 0.015), v(r, r * 0.65, r), STILL, 7, if k % 4 == 0 { Paint::Verdigris } else { Paint::Marble }, (0.1, 1.0));
    }
    s
}
/// What a mirror stands on.
fn mirror_foot() -> Shape {
    let mut s = Shape::default();
    spun(&mut s, HERE, &[(0.33, 0.0), (0.34, 0.05), (0.28, 0.09), (0.15, 0.12), (0.10, 0.17), (0.12, 0.20), (0.0, 0.21)], 28, Paint::Verdigris);
    for k in 0..4 {
        let a = (k as f32 + 0.5) * PI / 2.0;
        s.tube(&flow(&[(polar(a, 0.12, 0.10), 0.045), (polar(a, 0.30, 0.09), 0.050), (polar(a, 0.40, 0.02), 0.035)], 4), 8, even, glossy(Paint::Brass));
    }
    s
}
/// A disc in a frame of bronze, that looks along +z. Its middle is where the light gets to.
fn mirror() -> Shape {
    let mut s = Shape::default();
    let stands = Quat::from_rotation_x(PI / 2.0);
    for side in [0.0, PI] {
        spun(&mut s, Transform::from_rotation(Quat::from_rotation_y(side) * stands), &[(0.355, 0.0), (0.355, 0.022), (0.30, 0.030), (0.15, 0.022), (0.0, 0.020)], 36, Paint::Facet);
    }
    hoop(&mut s, Vec3::ZERO, stands, 0.365, 0.042, Paint::Brass);
    for k in 0..12 {
        let a = k as f32 * TAU / 12.0;
        let (sin, cos) = a.sin_cos();
        s.spike(v(cos * 0.39, sin * 0.39, 0.0), v(cos * 0.48, sin * 0.48, 0.0), 0.030, Paint::Gold, (0.2, 1.0));
    }
    // The fork that holds it.
    let fork: Vec<(Vec3, f32)> = (0..=16).map(|k| PI + k as f32 * PI / 16.0).map(|a| (v(a.cos() * 0.435, a.sin() * 0.435, 0.0), 0.026)).collect();
    s.tube(&fork, 8, even, glossy(Paint::Verdigris));
    s
}
/// Along +z, as long and as thick as one.
fn beam() -> Shape {
    let mut s = Shape::default();
    s.rod(Vec3::ZERO, Vec3::Z, (1.0, 1.0), 14, Paint::Petal, (1.0, 1.0));
    s
}
/// Light that comes down from the surface and gets lost: a sheet one wide and one high, darker towards its edges.
fn slope() -> Shape {
    let mut s = Shape::default();
    s.sheet(14, 12, |u, t| v((u - 0.5) * (1.35 - 0.35 * t), t, 0.0), |u, t, _, _| {
        let streaks = 0.75 + 0.25 * (u * 23.0).sin() * (u * 9.0 + 1.0).cos();
        (Paint::Coal, (PI * u).sin().max(0.0).powf(1.5) * streaks * smooth(t / 0.45) * smooth((1.0 - t) / 0.35))
    });
    s
}
/// The eye of the gate, and what is around it when it is open. It looks along +z.
fn eyeball() -> Shape {
    let mut s = Shape::default();
    s.ball(Vec3::ZERO, Vec3::splat(0.66), STILL, 26, Paint::Petal, (0.2, 1.0));
    let front = Quat::from_rotation_x(PI / 2.0);
    spun(&mut s, Transform::from_xyz(0.0, 0.0, 0.565).with_rotation(front), &[(0.40, 0.0), (0.38, 0.055), (0.30, 0.070)], 34, Paint::Gold);
    s.ball(v(0.0, 0.0, 0.625), v(0.13, 0.26, 0.06), STILL, 14, Paint::Hollow, (0.0, 0.5));
    s
}
fn iris() -> Shape {
    let mut s = Shape::default();
    spun(&mut s, Transform::from_xyz(0.0, 0.0, 0.600).with_rotation(Quat::from_rotation_x(PI / 2.0)), &[(0.32, 0.0), (0.30, 0.030), (0.0, 0.050)], 34, Paint::Mould);
    s
}
/// Half a ball that goes over it from above.
fn lid() -> Shape {
    let mut s = Shape::default();
    s.sheet(30, 14, |u, t| {
        let (a, b) = (u * PI, t * PI / 2.0);
        // From side to side, and over the top to the front.
        v(-a.cos(), a.sin() * b.sin(), a.sin() * b.cos()) * 0.72
    }, |u, t, _, n| (if t < 0.10 { Paint::Gold } else if (u * 12.0).fract() < 0.12 { Paint::Brass } else { Paint::Verdigris }, lit(0.1, 1.0, n)));
    s
}
fn eye_socket() -> Shape {
    let mut s = Shape::default();
    hoop(&mut s, Vec3::ZERO, Quat::from_rotation_x(PI / 2.0), 0.80, 0.13, Paint::Verdigris);
    for k in 0..16 {
        let (sin, cos) = (k as f32 * TAU / 16.0).sin_cos();
        s.spike(v(cos * 0.88, sin * 0.88, 0.0), v(cos * 1.22, sin * 1.22, -0.05), 0.09, Paint::Gold, (0.1, 1.0));
    }
    s
}

// --- Models: the turtle --------------------------------------------------------------------------

/// Its shell, with a garden on it, and the ruin of a very small temple. It looks along +z.
fn turtle_shell() -> Shape {
    let mut s = Shape::default();
    s.sheet(56, 24, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let up = t * PI / 2.0;
        let ridge = 1.0 + 0.035 * (a * 13.0).cos() * (1.0 - t) + 0.025 * (up * 11.0).sin() * (1.0 - t);
        // Pointed at the back.
        let long = if a.sin() < 0.0 { 1.34 + 0.22 * (-a.sin()).powi(6) } else { 1.20 };
        v(a.cos() * 1.10 * up.cos() * ridge, 0.10 + 0.72 * up.sin() * ridge, a.sin() * long * up.cos() * ridge)
    }, |u, t, p, n| {
        let (row, k) = ((t * 4.2) as i32, (u * 13.0).fract());
        let is_seam = (t * 4.2).fract() < 0.13 || (k - 0.5).abs() > 0.44 && row < 3;
        let paint = if is_seam { Paint::Bark } else if (p.x * 5.0).sin() * (p.z * 4.0 + p.x).cos() > 0.55 { Paint::Moss } else if t < 0.10 { Paint::Sandstone } else { Paint::Verdigris };
        (paint, lit(0.05, if is_seam { 0.7 } else { 1.0 }, n))
    });
    // Below it.
    s.sheet(40, 3, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        v(a.cos() * 1.08 * t, -0.02 + 0.12 * t * t, a.sin() * 1.20 * t)
    }, |_, _, _, n| (Paint::Sandstone, lit(0.1, 0.7, n)));
    // The temple.
    s.brick(v(0.0, 0.83, -0.12), v(0.34, 0.035, 0.28), 0.012, STILL, Paint::Marble, (0.1, 0.9));
    for (k, (x, z)) in [(-0.26, -0.32), (0.0, -0.32), (0.26, -0.32), (-0.26, 0.08), (0.26, 0.08)].into_iter().enumerate() {
        s.rod(v(x, 0.86, z), v(x, if k == 4 { 1.00 } else { 1.18 }, z), (0.045, 0.040), 10, Paint::Marble, (0.1, 1.0));
    }
    s.brick(v(0.0, 1.21, -0.32), v(0.32, 0.035, 0.06), 0.01, STILL, Paint::Marble, (0.1, 1.0));
    s.brick(v(-0.26, 1.21, -0.12), v(0.06, 0.035, 0.24), 0.01, STILL, Paint::Gold, (0.1, 1.0));
    let mut c = Chance::new(5411);
    for (x, z, paint) in [(0.62, 0.35, Paint::Pink), (-0.60, 0.42, Paint::ToyOrange), (0.55, -0.62, Paint::Violet), (-0.48, -0.70, Paint::Crimson)] {
        let foot = v(x, 0.10 + 0.72 * (1.0f32 - (x / 1.10f32).powi(2) - (z / 1.25f32).powi(2)).max(0.0).sqrt(), z);
        for k in 0..7 {
            let out = polar(k as f32 * 0.9, 0.10, c.range(0.13, 0.24));
            s.tube(&[(foot, 0.034), (foot + out * 0.6, 0.030), (foot + out, 0.026), (foot + out * 1.1, 0.0)], 7, even, glossy(paint));
        }
    }
    s
}
fn turtle_head() -> Shape {
    let mut s = Shape::default();
    let skin = |_: f32, _: f32, p: Vec3, n: Vec3| (if (p.x * 21.0).sin() * (p.z * 19.0).cos() + (p.y * 17.0).sin() > 0.95 { Paint::Slate } else { Paint::LeafTeal }, lit(0.05, 1.0, n));
    s.tube(&flow(&[(v(0.0, 0.0, -0.25), 0.24), (v(0.0, 0.05, 0.10), 0.21), (v(0.0, 0.14, 0.32), 0.23), (v(0.0, 0.17, 0.52), 0.27), (v(0.0, 0.12, 0.76), 0.19), (v(0.0, 0.06, 0.88), 0.09), (v(0.0, 0.03, 0.92), 0.0)], 6), 22, even, skin);
    s.tube(&flow(&[(v(-0.17, 0.02, 0.62), 0.03), (v(0.0, 0.00, 0.86), 0.035), (v(0.17, 0.02, 0.62), 0.03)], 6), 7, even, glossy(Paint::Bone));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.17, 0.28, 0.60), Vec3::splat(0.085), STILL, 11, Paint::Hollow, (0.2, 1.0));
        s.ball(v(side * 0.185, 0.325, 0.645), Vec3::splat(0.026), STILL, 6, Paint::Petal, (0.8, 1.0));
        s.tube(&flow(&[(v(side * 0.08, 0.38, 0.62), 0.02), (v(side * 0.18, 0.385, 0.585), 0.038), (v(side * 0.265, 0.30, 0.55), 0.02)], 4), 7, even, glossy(Paint::LeafTeal));
    }
    s
}
/// Out along +x, bent backwards.
fn flipper(long: f32) -> Shape {
    let mut s = Shape::default();
    s.sheet(26, 14, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let wide = long * (0.20 + 0.10 * (t * PI).sin()) * (1.0 - t.powi(3)).max(0.0).sqrt();
        // The front edge bends more than the back one.
        v(long * t, a.sin() * 0.07 * (1.0 - 0.7 * t) * f32::from(u8::from(t > 0.0 && t < 1.0)), -a.cos() * wide - long * 0.42 * t * t)
    }, |_, _, p, n| (if (p.x * 17.0).sin() * (p.z * 19.0).cos() > 0.35 { Paint::Slate } else { Paint::LeafTeal }, lit(0.1, 1.0, n)));
    s
}

// --- Models: crystals, and what they are good for ------------------------------------------------

/// Rock with something in it that rings when it is hit, and that itself.
fn crystal_foot() -> Shape {
    let mut s = Shape::default();
    for (x, z, r) in [(0.0, 0.0, 0.34), (0.22, 0.14, 0.18), (-0.22, 0.12, 0.20), (0.04, -0.24, 0.20)] {
        s.sheet(12, 7, |u, t| v(x, 0.05, z) + on_ball(u, t) * v(r, r * 0.55, r) * (1.0 + 0.12 * (u * TAU * 3.0 + x * 9.0).sin()), |_, _, _, n| (Paint::Slate, lit(0.05, 1.0, n)));
    }
    s
}
fn crystals() -> Shape {
    let mut s = Shape::default();
    for (x, z, high, lean, r) in [(0.0, -0.02, 1.02, 0.02, 0.135), (0.17, 0.05, 0.72, 0.20, 0.095), (-0.17, 0.03, 0.80, -0.18, 0.100), (0.07, 0.20, 0.50, 0.10, 0.075), (-0.10, 0.21, 0.42, -0.14, 0.070), (0.02, -0.22, 0.62, 0.05, 0.085)] {
        s.crystal(v(x, 0.10, z), v(x + lean, high, z * 1.7), r, Paint::Facet, (0.35, 1.0));
    }
    s
}

/// The body of what lives below. It looks along +z, and its middle is at the origin.
fn angler_body() -> Shape {
    let mut s = Shape::default();
    let outline = [(0.0, -2.05), (0.15, -1.98), (0.21, -1.60), (0.46, -1.15), (0.82, -0.55), (1.04, 0.05), (1.10, 0.52), (1.03, 0.92), (0.92, 1.12), (0.80, 1.05), (0.70, 0.70), (0.42, 0.35), (0.0, 0.25)];
    let profile: Vec<(f32, f32)> = flow(&outline.map(|(r, z)| (v(r, z, 0.0), 0.0)), 3).into_iter().map(|(p, _)| (p.x.max(0.0), p.y)).collect();
    let mut skin = Shape::default();
    skin.turned(&profile, 40, |u, t, p, n| {
        let is_throat = t > 0.74;
        let is_belly = (0.58..0.92).contains(&u);
        let patch = (p.x * 6.0 + p.y * 3.0).sin() * (p.y * 7.0 - p.z * 5.0).cos();
        (if t > 0.86 { Paint::Hollow } else if is_throat { Paint::Crimson } else if patch > 0.62 { Paint::Coal } else if is_belly { Paint::Navy } else { Paint::Plum }, if is_throat { 0.45 } else { lit(0.10, 1.0, Quat::from_rotation_x(PI / 2.0) * n) })
    });
    s.add(&skin, Transform::from_rotation(Quat::from_rotation_x(PI / 2.0)).with_scale(v(1.0, 1.0, 0.84)));
    let on_back = |a: f32, z: f32, r: f32| v(a.cos() * r, a.sin() * r * 0.84, z);
    let mut c = Chance::new(5421);
    for _ in 0..70 {
        let z = c.range(-1.2, 0.95);
        let r = if z < 0.0 { 1.02 + 0.45 * z } else { 1.06 };
        let at = on_back(c.range(0.1, PI - 0.1), z, r * 0.99);
        s.ball(at, Vec3::splat(c.range(0.025, 0.070)), STILL, 5, Paint::Plum, (0.3, 1.0));
    }
    // Teeth as long as an arm, above.
    for k in 0..15 {
        let a = 0.20 + (PI - 0.40) * k as f32 / 14.0;
        let long = [0.46, 0.26, 0.38][k % 3];
        let root = on_back(a, 1.08, 0.88);
        s.spike(root, root + v(-a.cos() * 0.10, -long, 0.20), 0.055, Paint::Bone, (0.4, 1.0));
    }
    // Eyes that have never seen much.
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.52, 0.76, 0.62), v(0.21, 0.19, 0.21), STILL, 12, Paint::Coal, (0.1, 1.0));
        s.tube(&flow(&[(v(side * 0.30, 0.93, 0.80), 0.04), (v(side * 0.52, 0.98, 0.66), 0.075), (v(side * 0.76, 0.80, 0.55), 0.04)], 4), 8, even, glossy(Paint::Plum));
    }
    // Spines along its back, with skin between them.
    let spine = |k: usize| { let z = 0.10 - 0.24 * k as f32; let r = if z < 0.0 { 1.02 + 0.45 * z } else { 1.06 }; (v(0.0, r * 0.82, z), v(0.0, r * 0.82 + 0.46 - 0.05 * k as f32, z - 0.24)) };
    for k in 0..7 {
        let (from, to) = spine(k);
        s.spike(from, to, 0.045, Paint::Bone, (0.2, 1.0));
        if k > 0 {
            let (a, b) = spine(k - 1);
            for face in [[a, from, to.lerp(from, 0.25), b.lerp(a, 0.25)], [b.lerp(a, 0.25), to.lerp(from, 0.25), from, a]] {
                s.flat(&face, Paint::Kraken, 0.6);
            }
        }
    }
    s
}
/// What glows on it: its eyes, and rows of spots along its sides.
fn angler_spots() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0f32, 1.0] {
        s.ball(v(side * 0.55, 0.83, 0.74), v(0.125, 0.115, 0.125), STILL, 10, Paint::Mould, (1.0, 1.0));
        for k in 0..10 {
            let z = 0.75 - 0.24 * k as f32;
            let r = (if z < 0.0 { 1.02 + 0.43 * z } else { 1.07 }) * 1.0;
            for (row, a) in [0.42f32, 0.95].into_iter().enumerate() {
                let a = a + 0.10 * (k as f32 * 1.3).sin();
                s.ball(v(side * a.cos() * r, a.sin() * r * 0.84, z), Vec3::splat(if row == 0 { 0.045 } else { 0.030 }), STILL, 5, Paint::Mould, (1.0, 1.0));
            }
        }
    }
    s
}
/// It hangs where the head ends, and is longer than that. The hinge is at the origin.
fn angler_jaw() -> Shape {
    let mut s = Shape::default();
    let bow = |t: f32| { let a = PI * t; v(-a.cos() * 0.98, 0.10 * a.sin(), 1.42 * a.sin().max(0.0).powf(0.8)) };
    let rim: Vec<(Vec3, f32)> = (0..=24).map(|k| k as f32 / 24.0).map(|t| (bow(t), 0.13 + 0.06 * (PI * t).sin())).collect();
    s.tube(&rim, 12, even, |_, _, p, n| (if (p.x * 8.0).sin() * (p.z * 9.0).cos() > 0.55 { Paint::Coal } else { Paint::Plum }, lit(0.1, 1.0, n)));
    // The floor of its mouth, and below.
    for under in [false, true] {
        s.sheet(20, 7, |u, t| {
            let u = if under { 1.0 - u } else { u };
            let edge = bow(u);
            v(edge.x * t, edge.y - (if under { 0.46 } else { 0.34 }) * (1.0 - t * t), edge.z * t + 0.10 * (1.0 - t))
        }, |_, t, _, n| (if under { Paint::Navy } else if t < 0.55 { Paint::Hollow } else { Paint::Crimson }, lit(0.1, 0.75, n)));
    }
    for k in 0..19 {
        let t = 0.07 + 0.86 * k as f32 / 18.0;
        let long = [0.62, 0.30, 0.44, 0.26][k % 4] * (0.65 + 0.35 * (PI * t).sin());
        let root = bow(t) + Vec3::Y * 0.08;
        s.spike(root, root + v(-root.x * 0.12, long, 0.10), 0.062, Paint::Bone, (0.4, 1.0));
    }
    s
}
/// Out along +x, with rays.
fn angler_fin() -> Shape {
    let mut s = Shape::default();
    let ray = |k: f32, t: f32| { let a = -0.5 + 1.25 * k / 6.0; v(a.cos() * t, 0.06 * (k * 2.0).sin() * t, -a.sin() * t) * (0.86 + 0.10 * (k * 1.7).sin()) };
    for back in [false, true] {
        s.sheet(12, 4, |u, t| ray(if back { 1.0 - u } else { u } * 6.0, 0.10 + 0.90 * t), |_, t, _, n| (Paint::Kraken, lit(0.1, 0.35 + 0.6 * t, n)));
    }
    for k in 0..7 {
        s.rod(ray(k as f32, 0.05), ray(k as f32, 1.06), (0.030, 0.012), 6, Paint::Plum, (0.2, 1.0));
    }
    s
}
/// What it catches fish with: a rod that grows out of its forehead, and at its end the only light down here.
fn lure() -> [Shape; 2] {
    let (mut s, mut light) = (Shape::default(), Shape::default());
    s.tube(&flow(&[(v(0.0, 0.0, 0.0), 0.075), (v(0.0, 0.65, -0.05), 0.050), (v(0.0, 1.12, 0.45), 0.038), (v(0.0, 1.05, 1.15), 0.030), (LURE_AT + v(0.0, 0.16, -0.04), 0.034)], 7), 9, |_, t| 1.0 + 0.14 * (t * 80.0).sin(), glossy(Paint::Plum));
    for k in 0..6 {
        let a = k as f32 * TAU / 6.0;
        s.tube(&flow(&[(LURE_AT + v(0.0, 0.16, 0.0), 0.02), (LURE_AT + polar(a, 0.21, 0.02), 0.018), (LURE_AT + polar(a + 0.5, 0.15, -0.30), 0.004)], 4), 5, even, glossy(Paint::Kraken));
    }
    light.ball(LURE_AT, Vec3::splat(0.17), STILL, 14, Paint::Mould, (1.0, 1.0));
    [s, light]
}
const LURE_AT: Vec3 = Vec3::new(0.0, 0.72, 1.55);

// --- Models: the wave ----------------------------------------------------------------------------

/// One tile of a wave that runs along +z and is about to break: streaked water, a lip that curls over, and foam
/// on it and in front of it.
fn crest() -> Shape {
    let mut s = Shape::default();
    let at = |x: f32, t: f32, thin: f32| {
        // Up the long back, over the top, and into the curl.
        let lip = 0.05 * (x * 11.0).sin() + 0.03 * (x * 23.0 + 1.0).sin();
        if t < 0.5 {
            let k = t / 0.5;
            // The water behind it runs out in tongues.
            let tail = 0.55 + 0.20 * (x * 13.0).sin() + 0.13 * (x * 29.0 + 2.0).sin();
            v(x, k.powf(1.6) * 0.86 - thin, -tail * (1.0 - k))
        } else {
            let k = (t - 0.5) / 0.5;
            let (a, r) = (k * 1.25 * PI, 0.33 * (1.0 - 0.50 * k));
            v(x, 0.86 - 0.33 + a.cos() * 0.33 - thin * a.cos(), a.sin() * r * 1.25 + lip * k)
        }
    };
    for back in [false, true] {
        s.sheet(12, 26, |u, t| at(if back { 0.51 - 1.02 * u } else { 1.02 * u - 0.51 }, t, if back { 0.04 } else { 0.0 }), |u, t, _, n| {
            let streak = ((u * 7.0 + (t * 9.0).sin() * 0.22).fract() - 0.5).abs() * 2.0;
            let is_foam = t > 0.80 + 0.06 * (u * 31.0).sin() || t < 0.07 || streak > 0.93 - 0.55 * (0.5 - t).max(0.0);
            (if is_foam { Paint::Petal } else if back { Paint::Navy } else if t < 0.5 && streak < 0.45 { Paint::ToyBlue } else { Paint::Tin }, lit(0.15 + 0.30 * t, 0.70 + 0.3 * t, n) + 0.10 * streak)
        });
    }
    let mut c = Chance::new(5471);
    for _ in 0..12 {
        let r = c.range(0.02, 0.05);
        s.ball(at(c.range(-0.46, 0.46), c.range(0.08, 0.42), -0.01), v(r * 1.3, r * 0.6, r), STILL, 6, Paint::Petal, (0.35, 1.0));
    }
    for k in 0..26 {
        let x = -0.48 + 0.96 * (k as f32 + c.unit()) / 26.0;
        let is_low = k % 3 == 0;
        let r = c.range(0.035, 0.075) * if is_low { 1.3 } else { 1.0 };
        let place = if is_low { v(x, 0.03, 0.42 + c.range(-0.08, 0.14)) } else { at(x, c.range(0.86, 0.99), 0.0) };
        s.ball(place, v(r, r * 0.8, r), STILL, 6, Paint::Petal, (0.35, 1.0));
    }
    s
}

// --- Those who swim about ------------------------------------------------------------------------

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
/// It is always in a bad mood.
pub fn crab() -> Parts {
    let shell = |_: f32, _: f32, p: Vec3, n: Vec3| (if p.y < -0.02 { Paint::Bone } else if (p.x * 23.0).sin() * (p.z * 25.0).cos() > 0.6 { Paint::ToyOrange } else { Paint::Crimson }, lit(0.05, 1.0, n));
    let mut body = Shape::default();
    body.sheet(34, 18, |u, t| {
        let p = on_ball(u, t);
        let a = p.z.atan2(p.x);
        p * v(0.285, 0.135, 0.205) * (1.0 + 0.04 * (a * 11.0).cos() * (1.0 - p.y.abs()))
    }, shell);
    for side in [-1.0, 1.0] {
        for k in 0..3 {
            body.spike(v(side * (0.20 + 0.035 * k as f32), 0.03, 0.13 - 0.07 * k as f32), v(side * (0.27 + 0.045 * k as f32), 0.07, 0.17 - 0.08 * k as f32), 0.022, Paint::ToyOrange, (0.2, 1.0));
        }
    }
    body.ball(v(0.0, -0.01, 0.19), v(0.075, 0.035, 0.03), STILL, 7, Paint::Hollow, (0.1, 0.7));
    let mut head = Shape::default();
    for side in [-1.0, 1.0] {
        head.tube(&flow(&[(v(side * 0.070, 0.0, 0.0), 0.020), (v(side * 0.085, 0.09, 0.02), 0.017), (v(side * 0.090, 0.145, 0.035), 0.018)], 4), 7, even, glossy(Paint::Crimson));
        head.ball(v(side * 0.090, 0.180, 0.045), Vec3::splat(0.046), STILL, 9, Paint::Petal, (0.4, 1.0));
        head.ball(v(side * 0.088, 0.198, 0.078), Vec3::splat(0.022), STILL, 6, Paint::Hollow, (0.2, 0.9));
        // Brows, of course.
        head.brick(v(side * 0.090, 0.232, 0.060), v(0.050, 0.010, 0.020), 0.004, Quat::from_rotation_z(side * 0.45), Paint::Coal, (0.2, 0.9));
    }
    let claw = |side: f32| {
        // One of them is much larger.
        let big = if side > 0.0 { 1.25 } else { 0.92 };
        let mut s = Shape::default();
        s.tube(&flow(&[(Vec3::ZERO, 0.040), (v(side * 0.13, 0.03, 0.05), 0.042), (v(side * 0.13, 0.05, 0.17), 0.036)], 5), 9, even, glossy(Paint::Crimson));
        let hand = v(side * 0.12, 0.07, 0.22);
        s.ball(hand, v(0.085, 0.065, 0.095) * big, STILL, 11, Paint::Crimson, (0.1, 1.0));
        for way in [-1.0, 1.0] {
            let tip = hand + v(way * 0.022, 0.02, 0.245) * big;
            s.tube(&flow(&[(hand + v(way * 0.05, 0.01, 0.05) * big, 0.042 * big), (hand + v(way * 0.088, 0.02, 0.15) * big, 0.036 * big), (tip, 0.004)], 5), 9, even, |_, t, _, n| (if t > 0.6 { Paint::Bone } else { Paint::ToyOrange }, lit(0.1, 1.0, n)));
        }
        s
    };
    let legs = |side: f32| {
        let mut s = Shape::default();
        for k in 0..4 {
            let z = 0.10 - 0.085 * k as f32;
            let out = z * 1.3 - 0.02;
            s.tube(&flow(&[(v(0.0, 0.0, z), 0.028), (v(side * 0.13, 0.08, out), 0.026), (v(side * 0.22, -0.04, out * 1.15), 0.018), (v(side * 0.25, -0.19, out * 1.2), 0.004)], 4), 7, even, |_, t, _, n| (if t > 0.7 { Paint::Bone } else { Paint::Crimson }, lit(0.1, 1.0, n)));
        }
        s
    };
    vec![
        (body, Limb::Body, at(0.0, 0.235, 0.0)),
        (head, Limb::Head, at(0.0, 0.30, 0.12)),
        (legs(-1.0), Limb::Leg(-1.0), at(-0.20, 0.20, 0.0)),
        (legs(1.0), Limb::Leg(1.0), at(0.20, 0.20, 0.0)),
        (claw(-1.0), Limb::Arm(-1.0), at(-0.20, 0.24, 0.12)),
        (claw(1.0), Limb::Arm(1.0), at(0.20, 0.24, 0.12)),
    ]
}
/// It means no harm, but it is not careful either.
pub fn jelly() -> Parts {
    let mut bell = Shape::default();
    bell.sheet(48, 16, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let up = t * PI / 2.0;
        let frill = 1.0 + 0.07 * (a * 8.0).cos() * (1.0 - t).powi(3);
        polar(a, 0.275 * up.cos().max(0.0).powf(0.8) * frill, 0.25 * up.sin() - 0.03 * (a * 8.0).cos() * (1.0 - t).powi(3))
    }, |u, t, _, n| {
        let is_line = (u * 8.0 + 0.5).fract() < 0.13;
        (if t < 0.12 { Paint::Petal } else if is_line { Paint::Pink } else if t > 0.70 { Paint::Pink } else { Paint::Violet }, lit(0.25, 1.0, n))
    });
    bell.sheet(48, 5, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        polar(a, 0.27 * t, 0.12 * (1.0 - t * t))
    }, |_, _, _, n| (Paint::Pink, lit(0.2, 0.8, n)));
    let mut arms = Shape::default();
    for k in 0..4 {
        let a = k as f32 * PI / 2.0 + 0.4;
        let path: Vec<(Vec3, f32)> = (0..=14).map(|i| i as f32 / 14.0).map(|t| (polar(a + 0.5 * (t * 6.0).sin(), 0.055 + 0.035 * (t * 9.0).sin().abs(), 0.10 - 0.40 * t), 0.040 * (1.0 - 0.85 * t) * (1.0 + 0.35 * (t * 38.0).sin()))).collect();
        arms.tube(&path, 7, even, glossy(Paint::Petal));
    }
    let threads = |k: usize| {
        let mut s = Shape::default();
        for i in 0..3 {
            let a = (k as f32 + (i as f32 - 1.0) * 0.30) * TAU / 6.0;
            let long = 0.40 + 0.09 * ((k * 3 + i) as f32 * 1.7).sin();
            let path: Vec<(Vec3, f32)> = (0..=10).map(|i| i as f32 / 10.0).map(|t| (polar(a + 0.12 * (t * 7.0).sin(), 0.03 * (t * 5.0 + a).sin() + 0.05 * t, -long * t), 0.011 * (1.0 - 0.7 * t))).collect();
            s.tube(&path, 5, even, glossy(Paint::Pink));
        }
        s
    };
    let mut parts = vec![(bell, Limb::Head, at(0.0, 0.56, 0.0)), (arms, Limb::Tail, at(0.0, 0.56, 0.0))];
    parts.extend((0..6).map(|k| {
        let edge = polar(k as f32 * TAU / 6.0, 0.235, 0.0);
        (threads(k), Limb::Leg(k as f32), at(edge.x, 0.555, edge.z))
    }));
    parts
}
/// How their parts move.
pub fn pose_swimmer(kind: NpcKind, limb: Limb, home: Transform, d: &Doing) -> Transform {
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    let mut to = home;
    if kind == NpcKind::Jelly {
        // It draws itself together, and that pushes it up.
        let beat = (d.t * 3.1).sin();
        let push = beat.max(0.0).powi(2) + 0.5 * d.aims;
        let high = v(0.0, 0.07 * (d.t * 3.1 - 1.1).sin() + 0.05 * d.aims, 0.0);
        let shakes = z(0.5 * d.hurt * (d.t * 40.0).sin()) * x(0.16 * d.moving + 0.04 * (d.t * 37.0).sin() * d.aims);
        let middle = v(0.0, 0.56, 0.0);
        to.translation = middle + high + shakes * ((home.translation - middle) * v(1.0 - 0.18 * push, 1.0, 1.0 - 0.18 * push));
        to.rotation = match limb {
            Limb::Head => shakes,
            Limb::Tail => shakes * y(0.5 * (d.t * 0.9).sin()) * x(0.25 * d.moving + 0.10 * (d.t * 2.2).sin()),
            Limb::Leg(k) => {
                let a = k * TAU / 6.0;
                let out = 0.16 - 0.40 * push + 0.10 * (d.t * 2.3 + k).sin();
                Quat::from_axis_angle(polar(a + PI / 2.0, 1.0, 0.0), -out) * x(0.35 * d.moving)
            }
            _ => shakes,
        };
        if limb == Limb::Head {
            to.scale = v(1.0 - 0.18 * push, 1.0 + 0.20 * push, 1.0 - 0.18 * push);
        }
        return to;
    }
    let step = d.t * 19.0;
    let snap = (d.strike * PI).sin();
    to.rotation = match limb {
        Limb::Body => z(0.07 * d.moving * step.sin()) * x(-0.12 * snap + 0.35 * d.hurt),
        Limb::Head => x(-0.10 * snap) * y(0.20 * (d.t * 1.3).sin()),
        Limb::Leg(s) => z(s * 0.20 * d.moving * (step + s).sin()) * y(0.22 * d.moving * (step + s * 1.5).cos()),
        Limb::Arm(s) => x(-0.30 - 0.12 * (d.t * 2.1 + s).sin() - 0.9 * d.aims + 0.8 * snap) * y(-s * (0.12 + 0.55 * snap)),
        _ => STILL,
    };
    if !matches!(limb, Limb::Leg(_)) {
        to.translation += v(0.0, 0.012 * d.moving * (step * 2.0).sin(), 0.10 * snap);
    }
    to
}

// --- What there is to take, and to wear ----------------------------------------------------------

/// The relic of the temple, along −y as all of them.
pub fn trident() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.22, 0.05), v(0.0, -0.33, 0.05), (0.018, 0.018), 9, Paint::Verdigris, (0.1, 1.0));
    for y in [0.10, 0.02, -0.06, -0.31] {
        hoop(&mut s, v(0.0, y, 0.05), STILL, 0.020, 0.009, Paint::Gold);
    }
    s.ball(v(0.0, 0.235, 0.05), Vec3::splat(0.030), STILL, 8, Paint::Gold, (0.2, 1.0));
    s.tube(&flow(&[(v(-0.095, -0.44, 0.05), 0.014), (v(-0.088, -0.36, 0.05), 0.018), (v(0.0, -0.325, 0.05), 0.022), (v(0.088, -0.36, 0.05), 0.018), (v(0.095, -0.44, 0.05), 0.014)], 5), 8, even, glossy(Paint::Gold));
    s.rod(v(0.0, -0.33, 0.05), v(0.0, -0.46, 0.05), (0.018, 0.014), 8, Paint::Gold, (0.2, 1.0));
    s
}
/// Its three points.
pub fn trident_light() -> Shape {
    let mut s = Shape::default();
    for (x, y) in [(-0.095, -0.43), (0.0, -0.45), (0.095, -0.43)] {
        s.crystal(v(x, y, 0.05), v(x, y - 0.115, 0.05), 0.026, Paint::Mould, (1.0, 1.0));
    }
    s
}
/// Where the middle of a helmet is, and how large that is.
const HELMET: (Vec3, f32) = (Vec3::new(0.0, 0.145, 0.0), 0.262);
/// A diver's helmet of brass with three windows, open in front so that one can see who it is.
pub fn diving_helmet() -> Shape {
    let mut s = Shape::default();
    let (middle, r) = HELMET;
    let ahead = Quat::from_rotation_x(PI / 2.0);
    let outline: Vec<(f32, f32)> = (0..=16).map(|k| -PI / 2.0 + (PI / 2.0 + 0.86) * k as f32 / 16.0).map(|a| (a.cos() * r, a.sin() * r)).chain((0..=8).rev().map(|k| -PI / 2.0 + (PI / 2.0 + 0.84) * k as f32 / 8.0).map(|a| (a.cos() * (r - 0.018), a.sin() * (r - 0.018)))).map(|(x, y)| (x.max(0.0), y)).collect();
    let mut dome = Shape::default();
    dome.turned(&outline, 40, |_, t, _, n| (Paint::Brass, lit(0.1, if t > 0.66 { 0.3 } else { 1.0 }, ahead * n)));
    s.add(&dome, Transform::from_translation(middle).with_rotation(ahead));
    for side in [-1.0, 1.0] {
        let out = Transform::from_translation(middle + v(side * (r - 0.012), 0.02, 0.01)).with_rotation(Quat::from_rotation_z(-side * PI / 2.0));
        spun(&mut s, out, &[(0.095, 0.0), (0.097, 0.030), (0.074, 0.036), (0.068, 0.018), (0.0, 0.016)], 20, Paint::Copper);
        spun(&mut s, out, &[(0.066, 0.017), (0.040, 0.026), (0.0, 0.030)], 16, Paint::Tin);
    }
    for k in 0..12 {
        let a = k as f32 * TAU / 12.0;
        s.ball(middle + polar(a, 0.236, -0.175), Vec3::splat(0.017), STILL, 5, Paint::Copper, (0.2, 1.0));
    }
    // A valve at the back, and the hose that has come off.
    s.rod(middle + v(0.0, 0.14, -0.20), middle + v(0.0, 0.21, -0.29), (0.040, 0.034), 12, Paint::Copper, (0.1, 1.0));
    s
}
/// Rings around its window and its neck, a crest over the top, and a knob on it: in the colour of whoever wears it.
pub fn helmet_rings() -> Shape {
    let mut s = Shape::default();
    let (middle, r) = HELMET;
    let tint = |_: f32, _: f32, _: Vec3, n: Vec3| (Paint::Canvas, lit(0.3, 1.0, n));
    let ring = |s: &mut Shape, at: Vec3, turn: Quat, wide: f32, thick: f32| {
        let path: Vec<(Vec3, f32)> = (0..=30).map(|k| if k == 30 { 0.0 } else { k as f32 * TAU / 30.0 }).map(|a| (at + turn * polar(a, wide, 0.0), thick)).collect();
        s.tube(&path, 9, even, tint);
    };
    ring(&mut s, middle + v(0.0, 0.0, 0.198), Quat::from_rotation_x(PI / 2.0), 0.174, 0.026);
    ring(&mut s, middle - Vec3::Y * 0.178, STILL, 0.226, 0.034);
    let crest: Vec<(Vec3, f32)> = (0..=18).map(|k| 0.72 + 2.0 * k as f32 / 18.0).map(|a| (middle + v(0.0, a.sin() * r, a.cos() * r), 0.026)).collect();
    s.tube(&crest, 8, even, tint);
    s
}

// --- Showing them --------------------------------------------------------------------------------

pub struct Looks {
    vent: Handle<Mesh>,
    mirror: [Handle<Mesh>; 2],
    beam: Handle<Mesh>,
    eye: [Handle<Mesh>; 4],
    shell: Handle<Mesh>,
    head: Handle<Mesh>,
    flippers: [Handle<Mesh>; 2],
    pearl: Handle<Mesh>,
    crystal: [Handle<Mesh>; 2],
    angler: [Handle<Mesh>; 4],
    lure: [Handle<Mesh>; 2],
    crest: Handle<Mesh>,
    slope: Handle<Mesh>,
    /// Sunlight, and the water that it lights up.
    sun: Metal,
    shaft: Metal,
    haze: Metal,
    shafts: Metal,
    /// Bright enough to be seen in the dark.
    water: Metal,
    asleep: Metal,
    /// Crystals as they are, and as they shine.
    quartz: Metal,
    shine: [Metal; 2],
    spots: Metal,
    angry: Metal,
    bait: Metal,
    pub sea: Metal,
}
impl Looks {
    /// `air` is a light that only adds to what is behind it, sorted from strong to weak.
    pub fn new(mesh: &mut impl FnMut(Shape) -> Handle<Mesh>, glow: &mut impl FnMut([f32; 3], f32, f32) -> Metal, air: [Metal; 2], shafts: Metal, water: Metal) -> Self {
        let [shaft, haze] = air;
        Looks {
            vent: mesh(vent()),
            mirror: [mesh(mirror_foot()), mesh(mirror())],
            beam: mesh(beam()),
            eye: [eye_socket(), eyeball(), iris(), lid()].map(&mut *mesh),
            shell: mesh(turtle_shell()),
            head: mesh(turtle_head()),
            flippers: [flipper(0.95), flipper(0.52)].map(&mut *mesh),
            pearl: mesh({
                let mut s = Shape::default();
                s.ball(Vec3::ZERO, Vec3::splat(0.055), STILL, 7, Paint::Mould, (1.0, 1.0));
                s
            }),
            crystal: [mesh(crystal_foot()), mesh(crystals())],
            angler: [angler_body(), angler_spots(), angler_jaw(), angler_fin()].map(&mut *mesh),
            lure: lure().map(&mut *mesh),
            crest: mesh(crest()),
            sun: glow([1.0, 0.90, 0.55], 1.0, 2600.0),
            shaft,
            haze,
            shafts,
            water,
            slope: mesh(slope()),
            asleep: glow([0.10, 0.20, 0.22], 0.5, 8.0),
            quartz: glow([0.20, 0.42, 0.72], 0.9, 26.0),
            shine: [glow([0.50, 0.90, 1.0], 1.0, 900.0), glow([0.40, 0.80, 1.0], 1.0, 330.0)],
            spots: glow([0.10, 0.75, 1.0], 0.8, 520.0),
            angry: glow([1.0, 0.16, 0.10], 0.8, 700.0),
            bait: glow([0.62, 1.0, 0.45], 1.0, 1900.0),
            sea: glow([0.16, 0.70, 1.0], 0.8, 620.0),
        }
    }
}

#[derive(Component)]
pub struct Drifter;

struct Beast {
    shell: Entity,
    head: Entity,
    flippers: [Entity; 4],
    pearls: Vec<Entity>,
    yaw: f32,
    /// How far through a stroke, and how much its head is out.
    stroke: f32,
    peeks: f32,
    seen: i32,
}
struct Hunter {
    /// Body, spots, jaw, two fins and a tail.
    parts: [Entity; 6],
    lure: [Entity; 2],
    at: Vec3,
    yaw: f32,
    jaw: f32,
    hurt: f32,
    seen: i64,
    hunt: Hunt,
}
struct Gaze {
    parts: [Entity; 4],
    /// How far it is open, and how far it has risen out of the way.
    open: f32,
}

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    stage: Option<u8>,
    /// Foot and disc of each mirror, and how it stands.
    mirrors: HashMap<Pos, ([Entity; 2], f32)>,
    /// The core and the glow of each straight piece of the ray.
    rays: Vec<[Entity; 2]>,
    gaze: Option<Gaze>,
    beast: Option<Beast>,
    crystals: HashMap<Pos, [Entity; 2]>,
    hunter: Option<Hunter>,
    waves: HashMap<i64, [Entity; 3]>,
    vents: Vec<Vec3>,
    /// Light from the surface, where it gets to the ground, and how wide it is.
    shafts: Vec<(Entity, Vec3, f32)>,
}

type Places<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut MeshMaterial3d<StandardMaterial>), With<Drifter>>;

fn set(places: &mut Places, entity: Entity, to: Transform) {
    if let Ok((mut place, _)) = places.get_mut(entity) {
        *place = to;
    }
}
fn tint(places: &mut Places, entity: Entity, metal: &Metal) {
    if let Ok((_, mut material)) = places.get_mut(entity) && material.0 != *metal {
        material.0 = metal.clone();
    }
}
const HERE: Transform = Transform::IDENTITY;
const NOWHERE: Transform = Transform::from_scale(Vec3::ZERO);

/// Everything that one of the parts of [`follow`] needs.
struct Show<'a, 'w, 's> {
    commands: Commands<'w, 's>,
    stage: &'a mut Stage,
    fx: &'a mut Fx,
    kit: &'a Kit,
    root: Entity,
    places: Places<'w, 's>,
}
impl Show<'_, '_, '_> {
    fn put(&mut self, mesh: impl Fn(&Looks) -> &Handle<Mesh>, place: Transform) -> Entity {
        let kit = self.kit;
        self.commands.spawn((Drifter, solid(mesh(&kit.ideas.perils.depths), &kit.ideas.painted, place), ChildOf(self.root))).id()
    }
    fn put_light(&mut self, mesh: impl Fn(&Looks) -> &Handle<Mesh>, metal: impl Fn(&Looks) -> &Metal, place: Transform) -> Entity {
        let looks = &self.kit.ideas.perils.depths;
        self.commands.spawn((Drifter, solid(mesh(looks), metal(looks), place), NotShadowCaster, ChildOf(self.root))).id()
    }
    fn chance(&mut self, per_second: f32) -> bool {
        self.fx.chance.unit() < self.stage.dt * per_second
    }
    /// A bubble somewhere around there.
    fn bubble(&mut self, around: Vec3, wide: f32, size: (f32, f32)) {
        let c = &mut self.fx.chance;
        let (off, size, up) = (c.direction() * wide, c.range(size.0, size.1), c.range(0.9, 1.6));
        self.fx.bubble(around + off, Vec3::Y * up, size, 2.2 / up);
    }
}
/// A ray from one place to another, as thick as this.
fn along(from: Vec3, to: Vec3, thick: f32) -> Transform {
    let way = to - from;
    Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z))).with_scale(v(thick, thick, way.length()))
}
fn glides(from: f32, to: f32, dt: f32, pace: f32) -> f32 {
    from + (to - from) * (1.0 - (-dt * pace).exp())
}
/// The short way round.
fn turns(from: f32, to: f32, dt: f32, pace: f32) -> f32 {
    let far = (to - from + PI).rem_euclid(TAU) - PI;
    from + far * (1.0 - (-dt * pace).exp())
}

pub fn follow(commands: Commands, mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, round: Res<Round>, kit: Res<Kit>, mut known: Local<Known>, places: Places) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let part = rules.coop.as_ref().map(|c| c.stage);
    let is_new = known.root != Some(root) || known.stage != part;
    if is_new {
        *known = Known { root: Some(root), stage: part, ..default() };
    }
    let known = &mut *known;
    let mut show = Show { commands, stage: &mut stage, fx: &mut fx, kit: &kit, root, places };
    // The trident gets around.
    surge(&mut show, rules, known);
    if !rules.is_deep_down() {
        return;
    }
    breathe(&mut show, rules, known, is_new);
    shock(&mut show, rules);
    if let Some(light) = rules.light() {
        turn_mirrors(&mut show, rules, known);
        shine(&mut show, rules, light, known);
    }
    if let Some(turtle) = rules.turtle() {
        swim(&mut show, rules, turtle, known);
    }
    ring(&mut show, rules, known);
    if let Some(angler) = rules.angler() {
        hunt(&mut show, rules, angler, known);
    }
}

// --- Air -----------------------------------------------------------------------------------------

fn breathe(show: &mut Show, rules: &Rules, known: &mut Known, is_new: bool) {
    if is_new {
        known.vents = rules.squares().filter(|(_, s)| s.has_air).map(|(p, _)| show.stage.middle(p)).collect();
        for at in known.vents.clone() {
            show.put(|l| &l.vent, Transform::from_translation(at));
        }
    }
    let clock = show.stage.clock;
    if is_new && rules.angler().is_none() {
        let mut c = Chance::new(5431);
        let (w, h) = (rules.width as f32, rules.height as f32);
        for k in 0..9 {
            let at = show.stage.place(vec2(w * (k as f32 + c.range(0.1, 0.9)) / 9.0, h * c.range(0.0, 1.1)));
            let sheet = show.put_light(|l| &l.slope, |l| &l.shafts, NOWHERE);
            known.shafts.push((sheet, at, c.range(1.6, 3.6)));
        }
    }
    for (k, (sheet, at, wide)) in known.shafts.iter().enumerate() {
        // They come and go as the waves above do.
        let t = clock * 0.21 + k as f32 * 1.7;
        let wide = wide * (0.55 + 0.45 * t.sin());
        let lean = Quat::from_rotation_z(0.42 + 0.05 * (t * 0.7).sin()) * Quat::from_rotation_x(-0.30);
        set(&mut show.places, *sheet, Transform::from_translation(*at + Vec3::X * 0.8 * (t * 0.6).sin()).with_rotation(lean).with_scale(v(wide.max(0.05), 8.5, 1.0)));
    }
    for (k, at) in known.vents.iter().enumerate() {
        // In gushes, but never without any.
        let gush = 0.55 + 0.45 * (clock * 1.7 + k as f32 * 2.0).sin();
        for _ in 0..2 {
            if show.chance(26.0 * gush) {
                show.bubble(*at + Vec3::Y * 0.10, 0.13, (0.025, 0.085));
            }
        }
        show.stage.shine_little(*at + Vec3::Y * 0.8, Vec3::new(0.35, 0.95, 1.0), 6_500.0, 2.4);
    }
    // Everybody breathes out now and then.
    for (k, p) in rules.players.iter().enumerate().filter(|(_, p)| p.is_alive()) {
        let beat = (clock * 0.55 + k as f32 * 0.37).fract();
        if beat < 0.16 && show.chance(24.0) {
            show.bubble(show.stage.middle(p.pos) + Vec3::Y * 0.95, 0.06, (0.016, 0.040));
        }
    }
}

/// Jellyfish glow before they give anybody a shock, and then it goes in all directions.
fn shock(show: &mut Show, rules: &Rules) {
    const SPARK: Vec3 = Vec3::new(14.0, 7.0, 26.0);
    for n in rules.npcs.iter().filter(|n| n.kind == NpcKind::Jelly) {
        let at = show.stage.middle(n.pos) + Vec3::Y * 0.6;
        let Some(until) = n.aims_until else {
            show.stage.shine_little(at + Vec3::Y * 0.4, Vec3::new(0.9, 0.45, 1.0), 2_600.0, 1.8);
            if rules.now - n.last < 260 && show.chance(140.0) {
                for _ in 0..5 {
                    let a = show.fx.chance.range(0.0, TAU);
                    show.fx.spark(at + polar(a, 0.3, -0.3), polar(a, 6.5, 0.6), 0.28, 0.040, SPARK);
                }
                show.stage.shine_little(at + Vec3::Y * 0.5, Vec3::new(0.75, 0.5, 1.0), 90_000.0, 5.0);
            }
            continue;
        };
        let share = 1.0 - (until - rules.now) as f32 / boomboom_rules::JELLY_GLOWS_MS as f32;
        let flicker = 0.6 + 0.4 * (show.stage.clock * 34.0).sin();
        show.stage.shine_little(at + Vec3::Y * 0.5, Vec3::new(0.85, 0.45, 1.0), 42_000.0 * share * flicker, 3.6);
        if show.chance(60.0 * share) {
            let a = show.fx.chance.range(0.0, TAU);
            show.fx.spark(at + polar(a, 1.35, -0.5), polar(a, -2.6, 0.9), 0.45, 0.030, SPARK);
        }
    }
}

// --- Light ---------------------------------------------------------------------------------------

/// How high above the ground it runs.
const RAY_AT: Vec3 = Vec3::new(0.0, 0.54, 0.0);

fn turn_mirrors(show: &mut Show, rules: &Rules, known: &mut Known) {
    for t in rules.things.iter().filter(|t| t.kind == ThingKind::Mirror) {
        let at = show.stage.middle(t.pos);
        let stands = if t.is_turned { -PI / 4.0 } else { PI / 4.0 };
        if !known.mirrors.contains_key(&t.pos) {
            let both = [show.put(|l| &l.mirror[0], Transform::from_translation(at)), show.put(|l| &l.mirror[1], NOWHERE)];
            known.mirrors.insert(t.pos, (both, stands));
        }
        let dt = show.stage.dt;
        let Some((both, yaw)) = known.mirrors.get_mut(&t.pos) else { continue };
        *yaw = glides(*yaw, stands, dt, 13.0);
        // It rings for a moment.
        let rings = t.hit_at.map_or(0.0, |hit| (-((rules.now - hit) as f32) / 260.0).exp()) * (show.stage.clock * 44.0).sin() * 0.10;
        let turn = Quat::from_rotation_y(*yaw) * Quat::from_rotation_x(-0.10 + rings);
        let disc = both[1];
        set(&mut show.places, disc, Transform::from_translation(at + RAY_AT).with_rotation(turn));
    }
}

fn shine(show: &mut Show, rules: &Rules, light: &Light, known: &mut Known) {
    let ray = rules.ray_of_light();
    let clock = show.stage.clock;
    let (is_lit, is_open) = (light.lit.is_some(), rules.coop.as_ref().is_some_and(|c| c.opened.is_some()));

    // --- The eye ---
    let socket = show.stage.place(vec2(light.eye.x as f32 + 0.25, light.eye.y as f32)) + Vec3::Y * 1.55;
    let look = v(-0.80, 0.52, 0.34).normalize();
    let gaze = known.gaze.get_or_insert_with(|| Gaze {
        parts: [show.put(|l| &l.eye[0], NOWHERE), show.put(|l| &l.eye[1], NOWHERE), show.put_light(|l| &l.eye[2], |l| &l.asleep, NOWHERE), show.put(|l| &l.eye[3], NOWHERE)],
        open: 0.0,
    });
    gaze.open = glides(gaze.open, if is_lit || is_open { 1.0 } else { 0.10 + 0.05 * (clock * 0.8).sin() }, show.stage.dt, 5.0);
    let faces = Quat::from_rotation_y(look.x.atan2(look.z)) * Quat::from_rotation_x(-look.y.asin());
    let wanders = if is_open { Quat::from_rotation_y(0.25 * (clock * 1.1).sin()) } else { STILL };
    let parts = gaze.parts;
    let open = gaze.open;
    set(&mut show.places, parts[0], Transform::from_translation(socket).with_rotation(faces));
    for part in &parts[1..3] {
        set(&mut show.places, *part, Transform::from_translation(socket).with_rotation(faces * wanders));
    }
    // The lid turns back over the top.
    set(&mut show.places, parts[3], Transform::from_translation(socket).with_rotation(faces * Quat::from_rotation_x(0.55 - 1.75 * open)));
    let looks = &show.kit.ideas.perils.depths;
    tint(&mut show.places, parts[2], if is_lit || is_open { &looks.sun } else { &looks.asleep });
    if is_lit || is_open {
        show.stage.shine(socket + look * 1.6, Vec3::new(1.0, 0.85, 0.45), 90_000.0);
        if show.chance(40.0) {
            let c = &mut show.fx.chance;
            let (off, out) = (c.direction() * 0.7, c.range(0.6, 2.2));
            show.fx.spark(socket + look * 0.7 + off, look * out, 0.9, 0.028, Vec3::new(20.0, 15.0, 5.0));
        }
    }

    // --- The ray ---
    let Some((first, _)) = ray.first().copied() else { return };
    let mut corners = vec![show.stage.middle(first) + RAY_AT - heading(light.way) * 0.9];
    for pair in ray.windows(2).filter(|w| w[0].1 != light_before(&ray, w[0].0, light.way)) {
        corners.push(show.stage.middle(pair[0].0) + RAY_AT);
    }
    let (last, way) = ray[ray.len() - 1];
    if last == light.eye {
        corners.push(show.stage.middle(last) + RAY_AT - heading(way) * 0.9);
        corners.push(socket + look * 0.62);
    } else {
        corners.push(show.stage.middle(last) + RAY_AT + heading(way) * if rules.things.iter().any(|t| t.pos == last && t.kind == ThingKind::Mirror) { 0.0 } else { 0.42 });
        if rules.things.iter().any(|t| t.pos == last && t.kind == ThingKind::Mirror) {
            corners.push(show.stage.middle(last) + RAY_AT + heading(way) * 0.42);
        }
    }
    // Down from the surface, where nobody can see it any more.
    let sky = corners[0] - heading(light.way) * 3.4 + v(0.0, 7.5, -1.6);
    corners.insert(0, sky);
    while known.rays.len() + 1 < corners.len() {
        known.rays.push([show.put_light(|l| &l.beam, |l| &l.shaft, NOWHERE), show.put_light(|l| &l.beam, |l| &l.haze, NOWHERE)]);
    }
    let breath = 1.0 + 0.10 * (clock * 2.1).sin();
    for (k, both) in known.rays.iter().enumerate() {
        let Some(pair) = corners.get(k..k + 2) else {
            both.iter().for_each(|e| set(&mut show.places, *e, NOWHERE));
            continue;
        };
        let wide = if k == 0 { 2.0 } else { 1.0 };
        set(&mut show.places, both[0], along(pair[0], pair[1], 0.050 * wide * breath));
        set(&mut show.places, both[1], along(pair[0], pair[1], 0.150 * wide * breath));
        if k == 0 {
            continue;
        }
        let long = (pair[1] - pair[0]).length();
        let steps = (long / 1.8).ceil() as usize;
        for i in 0..steps {
            show.stage.shine_little(pair[0].lerp(pair[1], (i as f32 + 0.5) / steps as f32) + Vec3::Y * 0.35, Vec3::new(1.0, 0.88, 0.55), 9_000.0, 2.8);
        }
        // What floats in the water glitters in it.
        if show.chance(9.0 * long) {
            let c = &mut show.fx.chance;
            let (at, off, size) = (pair[0].lerp(pair[1], c.unit()), c.direction() * 0.13, c.range(0.008, 0.018));
            let drift = c.direction() * 0.10;
            show.fx.flake(at + off, drift, size, 1.4, Vec3::new(3.2, 2.7, 1.4), false);
        }
    }
    let end = corners[corners.len() - 1];
    if last != light.eye && show.chance(16.0) {
        let up = show.fx.chance.direction() * 0.8 + Vec3::Y * 0.6;
        show.fx.spark(end, up, 0.4, 0.020, Vec3::new(16.0, 12.0, 5.0));
    }
}
/// Which way it came to a tile.
fn light_before(ray: &[(Pos, Dir)], at: Pos, first: Dir) -> Dir {
    ray.iter().position(|(p, _)| *p == at).and_then(|k| k.checked_sub(1)).map_or(first, |k| ray[k].1)
}

// --- The turtle ----------------------------------------------------------------------------------

fn swim(show: &mut Show, rules: &Rules, turtle: &Turtle, known: &mut Known) {
    let here = show.stage.middle(turtle.path[turtle.step]);
    let next = turtle.path.get(turtle.step + 1).map_or(here, |p| show.stage.middle(*p));
    let share = turtle.along as f32 / SWIMS_MS as f32;
    let health = rules.coop.as_ref().and_then(|c| c.ward()).map_or(0, |w| w.health);
    let faces = turn_to(turtle.facing());
    let beast = known.beast.get_or_insert_with(|| {
        let mut flipper = |k: usize| show.put(move |l| &l.flippers[k], NOWHERE);
        let flippers = [flipper(0), flipper(0), flipper(1), flipper(1)];
        Beast {
            shell: show.put(|l| &l.shell, NOWHERE),
            head: show.put(|l| &l.head, NOWHERE),
            flippers,
            pearls: turtle.path.iter().map(|p| show.put_light(|l| &l.pearl, |l| &l.sea, Transform::from_translation(show.stage.middle(*p) + Vec3::Y * 0.05))).collect(),
            yaw: faces,
            stroke: 0.0,
            peeks: 1.0,
            seen: health,
        }
    });
    let (dt, clock) = (show.stage.dt, show.stage.clock);
    let swims = turtle.waits.is_none() && !turtle.is_there();
    beast.stroke += dt * if swims { 4.2 } else { 1.1 };
    beast.yaw = turns(beast.yaw, faces, dt, 4.0);
    let is_gone = health <= 0;
    // It hides when there is nobody, and has a look now and then.
    let peeks = match turtle.waits {
        _ if is_gone => 0.0,
        Some(Waits::Alone) => 0.35 + 0.30 * (clock * 0.9).sin(),
        _ => 1.0,
    };
    beast.peeks = glides(beast.peeks, peeks, dt, 5.0);
    let at = here.lerp(next, share) + Vec3::Y * if is_gone { 0.10 } else { 0.40 + 0.06 * (beast.stroke * 0.5).sin() };
    let whole = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(beast.yaw) * Quat::from_rotation_x(0.04 * beast.stroke.sin()) * Quat::from_rotation_z(0.03 * (beast.stroke * 0.5).cos()));
    let looks_round = if turtle.waits.is_some() { 0.55 * (clock * 1.3).sin() } else { 0.10 * (clock * 1.3).sin() };
    let head = Transform::from_xyz(0.0, 0.20, 0.80 + 0.42 * beast.peeks).with_rotation(Quat::from_rotation_y(looks_round * beast.peeks) * Quat::from_rotation_x(0.08 * (clock * 1.7).sin()));
    set(&mut show.places, beast.shell, whole);
    set(&mut show.places, beast.head, whole * head);
    for (k, flipper) in beast.flippers.iter().enumerate() {
        let (side, is_front) = (if k % 2 == 0 { 1.0 } else { -1.0 }, k < 2);
        let beat = beast.stroke + if is_front { 0.0 } else { 1.8 };
        let high = if is_front { 0.42 } else { 0.24 };
        // The left ones are the right ones from the other side.
        let turn = Quat::from_rotation_z(side * high * beat.sin()) * Quat::from_rotation_y(side * (if is_front { -0.10 } else { 0.55 } + 0.30 * beat.cos()));
        let place = Transform::from_translation(v(side * if is_front { 0.80 } else { 0.62 }, 0.14, if is_front { 0.62 } else { -0.95 })).with_rotation(turn * Quat::from_rotation_z(if side < 0.0 { PI } else { 0.0 }));
        // Turned over it would point forwards the same way.
        set(&mut show.places, *flipper, whole * place);
    }
    for (k, pearl) in beast.pearls.iter().enumerate() {
        let beat = 0.75 + 0.35 * (clock * 3.0 - k as f32 * 0.6).sin();
        let is_ahead = k > turtle.step + 2;
        let size = if is_ahead { beat } else { 0.0 };
        set(&mut show.places, *pearl, Transform::from_translation(show.stage.middle(turtle.path[k]) + Vec3::Y * 0.05).with_scale(Vec3::splat(size)));
    }
    if health < beast.seen {
        show.stage.thump(0.35);
        show.fx.burst(at + Vec3::Y * 0.7, 26, 3.5, Vec3::new(18.0, 6.0, 4.0));
        for _ in 0..12 {
            show.bubble(at + Vec3::Y * 0.4, 1.0, (0.03, 0.08));
        }
    }
    beast.seen = health;
    if is_gone {
        return;
    }
    // The air that it has brought along.
    for _ in 0..2 {
        if show.chance(17.0) {
            let a = show.fx.chance.range(0.0, TAU);
            let out = show.fx.chance.range(0.3, 2.9);
            show.bubble(at + polar(a, out, -0.2), 0.05, (0.018, 0.055));
        }
    }
    show.stage.shine_little(at + v(0.0, 1.9, 0.6), Vec3::new(0.45, 1.0, 0.85), 24_000.0, 5.0);
    if turtle.waits == Some(Waits::Blocked) && show.chance(7.0) {
        show.fx.spark(whole * v(0.0, 0.6, 1.9), Vec3::Y * 1.6, 0.7, 0.035, Vec3::new(18.0, 9.0, 2.0));
    }
}

// --- Crystals ------------------------------------------------------------------------------------

fn ring(show: &mut Show, rules: &Rules, known: &mut Known) {
    let is_held = rules.angler().is_some_and(|a| matches!(a.hunt, Hunt::Falls | Hunt::Dazzled));
    for t in rules.things.iter().filter(|t| t.kind == ThingKind::Crystal) {
        let at = show.stage.middle(t.pos);
        if !known.crystals.contains_key(&t.pos) {
            let turn = Quat::from_rotation_y((t.pos.x * 7 + t.pos.y) as f32);
            let place = Transform::from_translation(at).with_rotation(turn);
            let both = [show.put(|l| &l.crystal[0], place), show.put_light(|l| &l.crystal[1], |l| &l.quartz, place)];
            known.crystals.insert(t.pos, both);
        }
        let gem = known.crystals[&t.pos][1];
        let turn = Quat::from_rotation_y((t.pos.x * 7 + t.pos.y) as f32);
        let looks = &show.kit.ideas.perils.depths;
        let Some(hit) = t.hit_at else {
            tint(&mut show.places, gem, &looks.quartz);
            set(&mut show.places, gem, Transform::from_translation(at).with_rotation(turn));
            show.stage.shine_little(at + Vec3::Y * 1.0, Vec3::new(0.25, 0.55, 1.0), 2_200.0, 1.8);
            continue;
        };
        let age = (rules.now - hit) as f32 / 1000.0;
        let left = if is_held { 9.0 } else { (SHINES_MS - (rules.now - hit)) as f32 / 1000.0 };
        // Shortly before it goes out it flickers.
        let flickers = left < 3.5 && (left * 5.0).fract() < 0.45;
        tint(&mut show.places, gem, if flickers { &looks.shine[1] } else { &looks.shine[0] });
        let rings = 1.0 + 0.10 * (-age * 3.0).exp() * (age * 50.0).sin();
        set(&mut show.places, gem, Transform::from_translation(at).with_rotation(turn).with_scale(v(rings, 2.0 - rings, rings)));
        show.stage.shine(at + Vec3::Y * 1.3, Vec3::new(0.50, 0.88, 1.0), if flickers { 26_000.0 } else { 70_000.0 });
        if age < 0.05 {
            show.fx.burst(at + Vec3::Y * 0.6, 14, 4.5, Vec3::new(9.0, 22.0, 30.0));
        }
        if show.chance(18.0) {
            let a = show.fx.chance.range(0.0, TAU);
            show.fx.spark(at + polar(a, 0.28, 0.3), Vec3::Y * 3.6, 0.9, 0.026, Vec3::new(8.0, 20.0, 28.0));
        }
    }
}

// --- What lives below ----------------------------------------------------------------------------

/// How large it is, compared with its models.
const LARGE: f32 = 1.14;

/// In front of an edge of the board, so many tiles outside.
fn beyond(show: &Show, rules: &Rules, side: Dir, lane: f32, out: f32) -> Vec3 {
    let (w, h) = (rules.width as f32, rules.height as f32);
    show.stage.place(match side {
        Dir::Left => vec2(-0.5 - out, lane),
        Dir::Right => vec2(w - 0.5 + out, lane),
        Dir::Down => vec2(lane, -0.5 - out),
        Dir::Up => vec2(lane, h - 0.5 + out),
    })
}

fn hunt(show: &mut Show, rules: &Rules, a: &Angler, known: &mut Known) {
    let (now, dt) = (rules.now, show.stage.dt);
    let clock = if rules.are_foes_held() { show.stage.foes_clock } else { show.stage.clock };
    let lane = a.lane as f32;
    let hunter = known.hunter.get_or_insert_with(|| Hunter {
        parts: [show.put(|l| &l.angler[0], NOWHERE), show.put_light(|l| &l.angler[1], |l| &l.spots, NOWHERE), show.put(|l| &l.angler[2], NOWHERE), show.put(|l| &l.angler[3], NOWHERE), show.put(|l| &l.angler[3], NOWHERE), show.put(|l| &l.angler[3], NOWHERE)],
        lure: [show.put(|l| &l.lure[0], NOWHERE), show.put_light(|l| &l.lure[1], |l| &l.bait, NOWHERE)],
        at: beyond(show, rules, a.side, lane, 4.0),
        yaw: 0.0,
        jaw: 0.0,
        hurt: 0.0,
        seen: a.hurt_at,
        hunt: a.hunt,
    });
    let is_dead = a.health <= 0;
    let died = rules.coop.as_ref().and_then(|c| c.outcome).filter(|e| e.is_won).map(|e| (now - e.at) as f32 / 1000.0);
    let into = turn_to(a.side.opposite());
    let since = (now - a.since) as f32 / 1000.0;
    let nest = show.stage.middle(a.nest);
    let strike = |kind: StrikeKind| rules.strikes.iter().find(|s| s.kind == kind);
    let is_first = std::mem::replace(&mut hunter.hunt, a.hunt) != a.hunt;

    // Where it is, how fast it gets there, which way it looks, how far its mouth is open, and how it lies.
    let mut roll = 0.05 * (clock * 1.3).sin();
    let (to, pace, yaw, jaw) = match a.hunt {
        Hunt::Lurks => {
            let sway = 0.25 * (clock * 0.9).sin();
            (beyond(show, rules, a.side, lane + sway, 2.1) + Vec3::Y * (1.05 + 0.18 * (clock * 1.7).sin()), 3.2, into, 0.16 + 0.10 * (clock * 2.0).sin())
        }
        Hunt::Rushes => {
            let (warns, goes) = (StrikeKind::Rush.warns() as f32 / 1000.0, 1000.0 / StrikeKind::Rush.pace() as f32);
            if since < warns {
                let back = smooth(since / warns);
                (beyond(show, rules, a.side, lane, 1.6 + 1.7 * back) + Vec3::Y * 0.95, 8.0, into, 0.25 + 0.45 * back)
            } else {
                let far = (since - warns) * goes - 1.0;
                (beyond(show, rules, a.side, lane, 0.0) + heading(a.side.opposite()) * far + Vec3::Y * 0.92, 60.0, into, 0.75)
            }
        }
        Hunt::Sucks => {
            // It breathes in, and then shuts its mouth.
            let bite = strike(StrikeKind::Gulp).map_or(-1.0, |s| (s.at - now) as f32 / 1000.0);
            let lunge = if bite < 0.16 { smooth((0.16 - bite) / 0.16) * smooth((bite + 0.45) / 0.25) } else { 0.0 };
            let swells = 0.05 * (clock * 30.0).sin();
            (beyond(show, rules, a.side, lane, 1.05 - 1.7 * lunge) + Vec3::Y * 0.85, 14.0, into, if bite < 0.10 { 0.0 } else { 0.95 + swells })
        }
        Hunt::Falls => {
            let share = (since * 1000.0 / StrikeKind::Flop.warns() as f32).min(1.0);
            roll = 6.0 * (1.0 - share) * share;
            let from = nest + v(0.0, 7.5, 0.0);
            (from.lerp(nest + Vec3::Y * 0.80, share * share), if is_first { 60.0 } else { 26.0 }, PI / 2.0, 0.6)
        }
        Hunt::Dazzled => {
            roll = 0.20 + 0.10 * (clock * 9.0).sin() * (-since * 0.5).exp() + 0.05 * (clock * 2.0).sin();
            (nest + Vec3::Y * 0.74, 20.0, PI / 2.0, 0.40 + 0.18 * (clock * 3.1).sin())
        }
    };
    let (to, jaw) = match died {
        // Down it goes, into the dark.
        Some(s) => {
            roll = 0.4 + 0.9 * smooth(s / 2.0);
            (nest + Vec3::Y * (0.74 - 0.35 * smooth(s / 2.5)), 0.75)
        }
        _ => (to, jaw),
    };
    if a.hurt_at != hunter.seen {
        let is_later = a.hurt_at > hunter.seen && now - a.hurt_at < 400;
        hunter.seen = a.hurt_at;
        if is_later {
            hunter.hurt = 1.0;
            show.stage.thump(0.6);
            show.fx.burst(hunter.at + Vec3::Y * 0.7, 46, 6.0, Vec3::new(8.0, 18.0, 28.0));
            for _ in 0..16 {
                show.bubble(hunter.at + Vec3::Y * 0.4, 1.2, (0.04, 0.11));
            }
        }
    }
    hunter.hurt = (hunter.hurt - dt * 2.6).max(0.0);
    if a.hunt == Hunt::Dazzled && is_first {
        show.stage.thump(1.0);
        for k in 0..36 {
            let away = polar(k as f32 * TAU / 36.0, 1.0, 0.0);
            show.fx.dust(nest + away * v(2.2, 0.0, 1.2) + Vec3::Y * 0.12, away * 2.6 + Vec3::Y * 0.4, 0.34, 1.5, 0.45, Vec3::new(0.7, 0.8, 1.1));
        }
    }
    let share = 1.0 - (-dt * pace).exp();
    hunter.at = hunter.at.lerp(to, share);
    hunter.yaw = turns(hunter.yaw, yaw, dt, 9.0);
    hunter.jaw = glides(hunter.jaw, jaw, dt, if jaw < hunter.jaw { 30.0 } else { 9.0 });

    let shudder = v((clock * 77.0).sin(), 0.0, (clock * 69.0).cos()) * 0.07 * hunter.hurt;
    // Always a little towards those who look at it.
    let tilts = Quat::from_rotation_x(-0.16 + 0.05 * (clock * 1.1).sin());
    let whole = Transform::from_translation(hunter.at + shudder).with_rotation(Quat::from_rotation_y(hunter.yaw) * Quat::from_rotation_z(roll) * tilts).with_scale(Vec3::splat(LARGE));
    let is_awake = !is_dead && a.hunt != Hunt::Dazzled;
    let flaps = if a.hunt == Hunt::Dazzled { 14.0 } else { 6.0 };
    let beat = (clock * flaps).sin() * if is_dead { 0.0 } else { 0.45 };
    let fin = |side: f32| Transform::from_xyz(side * 0.95, 0.05, -0.05).with_rotation(Quat::from_rotation_y(if side < 0.0 { PI } else { 0.0 }) * Quat::from_rotation_z(0.10 + beat) * Quat::from_rotation_x(0.25));
    let tail = Transform::from_xyz(0.0, 0.0, -1.85).with_rotation(Quat::from_rotation_y(PI / 2.0 + 0.10 + 0.5 * beat) * Quat::from_rotation_x(0.55));
    let hinge = Transform::from_xyz(0.0, -0.22, 0.32).with_rotation(Quat::from_rotation_x(-0.16 + 0.75 * hunter.jaw));
    let parts = hunter.parts;
    for (part, place) in parts.into_iter().zip([HERE, HERE, hinge, fin(-1.0), fin(1.0), tail]) {
        set(&mut show.places, part, whole * place);
    }
    let sways = Quat::from_rotation_z(0.12 * (clock * 1.9).sin()) * Quat::from_rotation_x(0.10 * (clock * 2.3).cos() + if is_awake { 0.0 } else { 0.5 });
    let rod = whole * Transform::from_xyz(0.0, 0.80, 0.55).with_rotation(sways);
    hunter.lure.into_iter().for_each(|e| set(&mut show.places, e, rod));
    let looks = &show.kit.ideas.perils.depths;
    tint(&mut show.places, parts[1], if is_dead { &looks.asleep } else if a.is_angry() || a.hunt == Hunt::Rushes { &looks.angry } else { &looks.spots });
    tint(&mut show.places, hunter.lure[1], if is_awake { &looks.bait } else { &looks.asleep });
    let bait = rod * LURE_AT;
    if is_awake {
        show.stage.shine(bait + Vec3::Y * 0.7, Vec3::new(0.60, 1.0, 0.45), 52_000.0 * (0.85 + 0.15 * (clock * 7.0).sin()));
        if show.chance(12.0) {
            let off = show.fx.chance.direction() * 0.4;
            show.fx.flake(bait + off, off * 0.4, 0.016, 1.3, Vec3::new(1.6, 3.2, 1.2), false);
        }
    }

    // --- What it does to the water ---
    match a.hunt {
        Hunt::Rushes if since * 1000.0 > StrikeKind::Rush.warns() as f32 => {
            for _ in 0..5 {
                show.bubble(hunter.at, 1.1, (0.03, 0.10));
            }
            show.stage.thump(0.10);
        }
        Hunt::Sucks if since > 0.4 => {
            let mouth = beyond(show, rules, a.side, lane, 0.3) + Vec3::Y * 0.55;
            let drawn: Vec<Vec3> = rules.squares().filter(|(p, _)| rules.current(*p).is_some()).map(|(p, _)| show.stage.middle(p)).collect();
            let many = (drawn.len() as f32 * dt * 9.0).ceil() as usize;
            for _ in 0..many.min(20) {
                let c = &mut show.fx.chance;
                let at = drawn.get((c.unit() * drawn.len() as f32) as usize).copied().unwrap_or(mouth) + v(c.range(-0.5, 0.5), c.range(0.1, 0.9), c.range(-0.5, 0.5));
                let way = mouth - at;
                let speed = c.range(4.5, 7.5);
                show.fx.flake(at, way.normalize_or(Vec3::X) * speed, 0.014, (way.length() / speed).clamp(0.25, 1.1), Vec3::new(0.55, 0.95, 1.2), false);
            }
        }
        Hunt::Dazzled if !is_dead => {
            // It sees stars.
            for k in 0..5 {
                let t = clock * 2.6 + k as f32 * TAU / 5.0;
                if show.chance(26.0) {
                    show.fx.spark(whole * v(0.0, 1.25, 0.9) + polar(t, 0.75, 0.0), Vec3::Y * 0.6, 0.30, 0.050, Vec3::new(24.0, 18.0, 4.0));
                }
            }
        }
        _ => {}
    }
    if died.is_some_and(|s| s < 2.8) {
        if show.chance(9.0) {
            let off = show.fx.chance.direction() * v(1.8, 0.6, 0.9);
            show.fx.burst(hunter.at + off, 34, 6.0, Vec3::new(8.0, 22.0, 30.0));
            show.stage.thump(0.5);
        }
        for _ in 0..3 {
            show.bubble(hunter.at, 1.4, (0.05, 0.14));
        }
    }
}

// --- The trident ---------------------------------------------------------------------------------

fn surge(show: &mut Show, rules: &Rules, known: &mut Known) {
    known.waves.retain(|since, lanes| rules.waves.iter().any(|w| w.since == *since) || { lanes.iter().for_each(|e| show.commands.entity(*e).despawn()); false });
    for w in &rules.waves {
        if !known.waves.contains_key(&w.since) {
            let lanes = [(); 3].map(|_| show.put_light(|l| &l.crest, |l| &l.water, NOWHERE));
            known.waves.insert(w.since, lanes);
            show.stage.thump(0.25);
        }
        let lanes = known.waves[&w.since];
        let gone = (rules.now - w.since) as f32 / WAVE_MS as f32;
        let turn = Quat::from_rotation_y(turn_to(w.dir));
        for (lane, entity) in lanes.into_iter().enumerate() {
            let (far, goes_on) = w.lanes[lane];
            let most = if goes_on { WAVE_REACH as f32 } else { far as f32 + 0.3 };
            let at = gone.min(most);
            // It gets lower towards its end, and breaks where it cannot go on.
            let high = (1.0 - (gone - most).max(0.0) / 1.6).clamp(0.0, 1.0) * (1.0 - 0.45 * (at / WAVE_REACH as f32).powi(2)) * (gone * 1.4).min(1.0);
            let place = show.stage.middle(w.tile(lane, 0)) + heading(w.dir) * at;
            let sides = if lane == 1 { 1.12 } else { 0.92 };
            set(&mut show.places, entity, if high > 0.02 { Transform::from_translation(place).with_rotation(turn).with_scale(v(1.0, high * sides, 0.6 + 0.4 * high)) } else { NOWHERE });
            if high > 0.1 {
                show.stage.shine_little(place + Vec3::Y * 0.9, Vec3::new(0.25, 0.75, 1.0), 3_500.0 * high, 2.6);
                for _ in 0..2 {
                    if show.chance(38.0) {
                        show.bubble(place + Vec3::Y * 0.5 * high, 0.40, (0.02, 0.07));
                    }
                }
                if show.chance(30.0) {
                    let c = &mut show.fx.chance;
                    let (off, up) = (c.direction() * 0.4, c.range(0.6, 1.8));
                    show.fx.water(place + Vec3::Y * 0.7 * high + off, heading(w.dir) * 3.0 + Vec3::Y * up, 0.030);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        let [rod, bulb] = lure();
        for (name, shape) in [
            ("vent", vent()), ("foot", mirror_foot()), ("mirror", mirror()), ("beam", beam()), ("socket", eye_socket()), ("eyeball", eyeball()), ("iris", iris()), ("lid", lid()), ("head", turtle_head()), ("flipper", flipper(1.0)),
            ("crystal foot", crystal_foot()), ("crystals", crystals()), ("spots", angler_spots()), ("jaw", angler_jaw()), ("fin", angler_fin()), ("rod", rod), ("bulb", bulb), ("crest", crest()), ("slope", slope()), ("trident", trident()),
            ("its points", trident_light()), ("helmet", diving_helmet()), ("its rings", helmet_rings()),
        ] {
            shape.check_faces(name, 16_000);
        }
        for (name, shape) in [("shell", turtle_shell()), ("angler", angler_body())] {
            shape.check_faces(name, 60_000);
        }
    }
}
