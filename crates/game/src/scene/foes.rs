//! Those whom the players meet in the cove, in the keep, and on the train. All of them stand at the origin and look at
//! the viewer, like those in [`super::invaders`].

use super::{
    Chance,
    castle::skull,
    creatures::{Limb, Parts},
    models::{STILL, polar, v},
    shape::{Paint, Shape, lit, on_ball},
};
use bevy::prelude::*;
use boomboom_rules::NpcKind;
use std::f32::consts::{PI, TAU};

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
fn even(_: f32, _: f32) -> f32 {
    1.0
}

/// What somebody wears.
struct Clothes {
    skin: Paint,
    /// The shirt, what is over it, and the trousers.
    shirt: Paint,
    coat: Paint,
    legs: Paint,
    boots: Paint,
    /// Stripes on the shirt.
    striped: bool,
    /// How wide they are.
    wide: f32,
}

/// Everybody has a large head, so that one can see from above who it is. What they hold and have on their heads comes
/// from outside. Arms hang down from the shoulders, so whatever is held ahead of a hand lies along -y.
fn human(clothes: &Clothes, hat: Shape, face: Shape, hands: [Shape; 2]) -> Parts {
    let Clothes { skin, shirt, coat, legs, boots, striped, wide } = *clothes;
    let w = wide;
    let mut body = Shape::default();
    body.tube(
        &[(v(0.0, -0.06, 0.0), 0.0), (v(0.0, -0.05, 0.0), 0.135 * w), (v(0.0, 0.06, 0.0), 0.150 * w), (v(0.0, 0.20, 0.0), 0.165 * w), (v(0.0, 0.31, 0.0), 0.165 * w), (v(0.0, 0.375, 0.0), 0.095), (v(0.0, 0.41, 0.0), 0.075)],
        26,
        |a, _| 1.0 + 0.20 * (2.0 * a).cos().max(0.0),
        |u, t, p, n| {
            // Open in front, where the shirt can be seen.
            let is_front = (0.15..0.35).contains(&u) && p.z > 0.0;
            if t > 0.93 {
                (skin, lit(0.1, 0.9, n))
            } else if is_front {
                let stripe = striped && (p.y * 24.0).rem_euclid(2.0) < 1.0;
                (if stripe { Paint::Crimson } else { shirt }, lit(0.1, 0.95, n))
            } else {
                (coat, lit(0.05, 0.92, n))
            }
        },
    );
    // Lapels, and a belt with a buckle.
    for side in [-1.0, 1.0] {
        body.tube(&[(v(side * 0.05, 0.36, 0.10 * w), 0.016), (v(side * 0.085 * w, 0.20, 0.158 * w), 0.022), (v(side * 0.085 * w, 0.02, 0.150 * w), 0.020)], 6, even, |_, _, _, n| (coat, lit(0.2, 1.0, n)));
    }
    let belt: Vec<(Vec3, f32)> = (0..=22).map(|k| if k == 22 { 0.0 } else { k as f32 * TAU / 22.0 }).map(|a| (v(a.cos() * 1.18, 0.0, a.sin()) * 0.158 * w + Vec3::Y * 0.035, 0.022)).collect();
    body.tube(&belt, 6, even, |_, _, _, n| (Paint::Leather, lit(0.0, 0.8, n)));
    body.brick(v(0.0, 0.035, 0.172 * w), v(0.034, 0.028, 0.012), 0.006, STILL, Paint::Brass, (0.3, 1.0));

    let mut head = Shape::default();
    head.sheet(26, 16, |u, t| on_ball(u, t) * v(0.170, 0.165, 0.160) + v(0.0, 0.15, 0.0), |_, _, _, n| (skin, lit(0.12, 0.95, n)));
    head.ball(v(0.0, 0.135, 0.162), v(0.030, 0.028, 0.032), STILL, 6, skin, (0.2, 1.0));
    for side in [-1.0, 1.0] {
        head.ball(v(side * 0.168, 0.14, 0.0), v(0.020, 0.036, 0.028), STILL, 5, skin, (0.1, 0.9));
    }
    head.add(&face, Transform::IDENTITY);
    head.add(&hat, Transform::IDENTITY);

    let mut parts = vec![(body, Limb::Body, at(0.0, 0.385, 0.0)), (head, Limb::Head, at(0.0, 0.775, 0.015))];
    for (side, held) in [-1.0, 1.0].into_iter().zip(hands) {
        let mut arm = Shape::default();
        arm.tube(&[(v(0.0, 0.03, 0.0), 0.0), (v(0.0, 0.02, 0.0), 0.058), (v(side * 0.030, -0.10, 0.0), 0.052), (v(side * 0.030, -0.20, 0.03), 0.050), (v(side * 0.030, -0.215, 0.03), 0.034)], 10, even, |_, _, _, n| (coat, lit(0.05, 0.95, n)));
        arm.ball(v(side * 0.030, -0.235, 0.035), v(0.046, 0.048, 0.046), STILL, 7, skin, (0.1, 0.95));
        arm.add(&held, Transform::from_xyz(side * 0.030, -0.235, 0.035));
        parts.push((arm, Limb::Arm(side), at(side * 0.185 * w, 0.71, 0.0)));
        let mut leg = Shape::default();
        leg.tube(&[(v(0.0, 0.03, 0.0), 0.0), (v(0.0, 0.02, 0.0), 0.080), (v(0.0, -0.16, 0.01), 0.060), (v(0.0, -0.20, 0.01), 0.056)], 10, even, |_, _, _, n| (legs, lit(0.05, 0.85, n)));
        leg.tube(&[(v(0.0, -0.15, 0.01), 0.070), (v(0.0, -0.19, 0.01), 0.062), (v(0.0, -0.31, 0.0), 0.054), (v(0.0, -0.33, 0.0), 0.0)], 10, even, |_, _, _, n| (boots, lit(0.05, 0.85, n)));
        leg.ball(v(0.0, -0.325, 0.045), v(0.060, 0.046, 0.105), STILL, 7, boots, (0.05, 0.9));
        parts.push((leg, Limb::Leg(side), at(side * 0.082, 0.365, 0.0)));
    }
    parts
}

/// Two eyes that mean no good, with a patch over one of them if wanted.
fn glare(has_patch: bool, brows: Paint) -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        if has_patch && side > 0.0 {
            s.ball(v(0.066, 0.180, 0.148), v(0.044, 0.040, 0.020), Quat::from_rotation_y(0.4), 7, Paint::Coal, (0.0, 0.5));
            s.tube(&[(v(0.066, 0.20, 0.155), 0.009), (v(0.0, 0.245, 0.140), 0.009), (v(-0.12, 0.27, 0.05), 0.009)], 5, even, |_, _, _, _| (Paint::Coal, 0.3));
            continue;
        }
        s.ball(v(side * 0.064, 0.176, 0.146), v(0.034, 0.030, 0.020), STILL, 7, Paint::Fang, (0.5, 1.0));
        s.ball(v(side * 0.058, 0.172, 0.164), v(0.014, 0.017, 0.008), STILL, 5, Paint::Hollow, (0.0, 0.2));
        s.tube(&[(v(side * 0.022, 0.198, 0.172), 0.012), (v(side * 0.070, 0.216, 0.158), 0.015), (v(side * 0.110, 0.222, 0.122), 0.005)], 6, even, |_, _, _, n| (brows, lit(0.0, 0.7, n)));
    }
    s
}
fn beard(paint: Paint, long: f32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1000 + (long * 100.0) as u32));
    for k in 0..46 {
        let a = PI / 2.0 + (k as f32 / 45.0 - 0.5) * 2.7;
        let from = polar(a, 0.148, 0.095 - 0.03 * (a - PI / 2.0).cos()) + Vec3::Y * c.range(-0.03, 0.02);
        s.leaf(from, v(from.x * 0.12, -long * (0.55 + 0.45 * (a - PI / 2.0).cos()) * c.range(0.8, 1.1), 0.05 + from.z * 0.12), 0.062, polar(a, 1.0, 0.3), paint, (0.1, c.range(0.6, 1.0)));
    }
    for side in [-1.0, 1.0] {
        s.tube(&[(v(0.0, 0.098, 0.172), 0.018), (v(side * 0.055, 0.082, 0.166), 0.024), (v(side * 0.115, 0.098, 0.140), 0.0)], 6, even, |_, _, _, n| (paint, lit(0.1, 1.0, n)));
    }
    s
}

/// A cloth around the head, with a knot at the side.
pub fn bandana(paint: Paint) -> Shape {
    let mut s = Shape::default();
    s.sheet(26, 9, |u, t| on_ball(u, 0.56 + 0.44 * t) * v(0.183, 0.180, 0.176) + v(0.0, 0.152, -0.004), |u, t, _, n| (if ((u * 14.0) as i32 + (t * 5.0) as i32 * 3) % 5 == 0 && t > 0.15 { Paint::Canvas } else { paint }, lit(0.15, 1.0, n)));
    s.ball(v(0.16, 0.18, -0.09), v(0.034, 0.030, 0.034), STILL, 6, paint, (0.2, 1.0));
    for (x, z) in [(0.10, -0.06), (0.05, -0.12)] {
        s.leaf(v(0.17, 0.17, -0.10), v(x, -0.12, z), 0.060, Vec3::Y, paint, (0.3, 1.0));
    }
    s
}
/// With three corners, and feathers for whoever leads them.
pub fn tricorn(paint: Paint, trim: Paint, has_feather: bool) -> Shape {
    let mut s = Shape::default();
    s.sheet(36, 5, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU } + PI / 2.0;
        // The brim is folded up between the corners, one of which is in front.
        let corner = (1.5 * (a - PI / 2.0)).cos().abs().powf(1.4);
        let r = 0.165 + (0.085 + 0.085 * corner) * t;
        polar(a, r, 0.235 + (0.135 * (1.0 - corner) + 0.005) * t.powf(1.3))
    }, |_, t, _, n| (if t > 0.85 { trim } else { paint }, lit(0.05, 0.95, n)));
    s.sheet(36, 5, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { (1.0 - u) * TAU } + PI / 2.0;
        let corner = (1.5 * (a - PI / 2.0)).cos().abs().powf(1.4);
        let r = 0.160 + (0.095 + 0.085 * corner) * t;
        polar(a, r, 0.225 + (0.135 * (1.0 - corner) + 0.010) * t.powf(1.3))
    }, |_, t, _, n| (if t > 0.85 { trim } else { paint }, lit(0.0, 0.8, n)));
    s.sheet(22, 8, |u, t| on_ball(u, 0.5 + 0.5 * t) * v(0.170, 0.150, 0.165) + v(0.0, 0.225, 0.0), |_, _, _, n| (paint, lit(0.1, 0.95, n)));
    if has_feather {
        for k in 0..13 {
            let t = k as f32 / 12.0;
            let along = v(0.12 + 0.17 * t, 0.36 + 0.16 * (t * 2.4).sin(), -0.02 - 0.24 * t);
            for side in [-1.0, 1.0] {
                s.leaf(along, v(0.05, 0.02 + 0.02 * side, 0.075 * side) * (1.1 - 0.6 * t), 0.050, Vec3::Y, Paint::Crimson, (0.4, 1.0));
            }
        }
    }
    s
}
/// With a wide brim that is bent up at the sides.
pub fn stetson(paint: Paint, band: Paint) -> Shape {
    let mut s = Shape::default();
    for under in [false, true] {
        s.sheet(36, 5, |u, t| {
            let u = if under { 1.0 - u } else { u };
            let a = if u >= 1.0 || u <= 0.0 { 0.0 } else { u * TAU };
            let r = 0.150 + 0.165 * t;
            polar(a, r, 0.232 + 0.085 * t * t * a.cos().powi(2) - 0.022 * t * a.sin().powi(2) - if under { 0.010 } else { 0.0 })
        }, |_, _, _, n| (paint, if under { lit(0.0, 0.6, n) } else { lit(0.15, 1.0, n) }));
    }
    s.sheet(26, 9, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        // Pinched along the top.
        let r = 0.168 * (1.0 - 0.18 * t) * if t >= 1.0 { 0.0 } else { (1.0 - t.powi(7)).powf(0.4) };
        let y = 0.225 + 0.185 * t.min(0.95) - 0.045 * t.powi(3) * (1.0 - (a.cos() * r * 9.0).powi(2)).max(0.0);
        polar(a, r, y) * v(0.93, 1.0, 1.06)
    }, |_, t, _, n| (if (0.08..0.26).contains(&t) { band } else { paint }, lit(0.1, 1.0, n)));
    s
}

fn cutlass() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.0, -0.05), v(0.0, 0.0, 0.05), (0.022, 0.022), 7, Paint::Leather, (0.1, 0.9));
    // A guard of brass around the hand.
    s.tube(&[(v(0.0, 0.0, 0.065), 0.016), (v(0.0, -0.065, 0.04), 0.013), (v(0.0, -0.065, -0.04), 0.013), (v(0.0, 0.0, -0.065), 0.016)], 6, even, |_, _, _, n| (Paint::Brass, lit(0.2, 1.0, n)));
    s.sheet(8, 10, |u, t| {
        let (sin, cos) = if u >= 1.0 { (0.0, 1.0) } else { (u * TAU).sin_cos() };
        v(0.010 * cos, 0.012 + 0.10 * t * t + 0.036 * (1.0 - t.powi(5)) * sin, 0.06 + 0.40 * t)
    }, |u, t, _, _| (Paint::Chrome, 0.55 + 0.45 * (u * TAU).sin().abs() - 0.1 * t));
    s
}
/// Along the arm, as whoever holds it aims with it.
fn musket(long: f32) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.10, 0.0), v(0.020, 0.13, 0.036), 0.012, Quat::from_rotation_x(0.16), Paint::Timber, (0.1, 1.0));
    s.brick(v(0.0, -long * 0.35, 0.022), v(0.018, long * 0.38, 0.020), 0.010, STILL, Paint::Timber, (0.1, 1.0));
    s.rod(v(0.0, -0.02, 0.046), v(0.0, -long, 0.046), (0.018, 0.015), 8, Paint::Iron, (0.2, 1.0));
    s.rod(v(0.0, -long, 0.046), v(0.0, -long - 0.035, 0.046), (0.018, 0.032), 8, Paint::Brass, (0.2, 1.0));
    s.brick(v(0.0, -0.01, 0.062), v(0.011, 0.030, 0.022), 0.006, STILL, Paint::Brass, (0.2, 1.0));
    s
}
pub fn revolver() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.0, 0.0), v(0.016, 0.030, 0.045), 0.010, STILL, Paint::Timber, (0.1, 1.0));
    s.rod(v(0.0, -0.030, 0.050), v(0.0, -0.090, 0.050), (0.030, 0.030), 9, Paint::Chrome, (0.1, 1.0));
    s.rod(v(0.0, -0.085, 0.062), v(0.0, -0.225, 0.062), (0.014, 0.013), 8, Paint::Chrome, (0.2, 1.0));
    s.crystal(v(0.0, -0.215, 0.074), v(0.0, -0.215, 0.092), 0.007, Paint::Chrome, (0.3, 1.0));
    s
}

/// With a cutlass, in a striped shirt.
pub fn pirate() -> Parts {
    let clothes = Clothes { skin: Paint::Hide, shirt: Paint::Canvas, coat: Paint::Crimson, legs: Paint::Navy, boots: Paint::Tar, striped: true, wide: 1.0 };
    human(&clothes, bandana(Paint::Crimson), { let mut s = glare(true, Paint::Tar); s.add(&beard(Paint::Tar, 0.10), Transform::IDENTITY); s }, [Shape::default(), cutlass()])
}
/// With a musket and a tricorn.
pub fn gunner() -> Parts {
    let clothes = Clothes { skin: Paint::Hide, shirt: Paint::Canvas, coat: Paint::Navy, legs: Paint::Canvas, boots: Paint::Tar, striped: false, wide: 0.95 };
    human(&clothes, tricorn(Paint::Navy, Paint::Brass, false), glare(false, Paint::Tar), [Shape::default(), musket(0.42)])
}
/// With his fists, a waistcoat, and a hat.
pub fn outlaw() -> Parts {
    let clothes = Clothes { skin: Paint::Hide, shirt: Paint::Dust, coat: Paint::Leather, legs: Paint::Navy, boots: Paint::Bark, striped: false, wide: 1.14 };
    let mut face = glare(false, Paint::Bark);
    face.add(&beard(Paint::Bark, 0.05), Transform::IDENTITY);
    // Something over the knuckles, and a bottle in the other hand.
    let mut fist = Shape::default();
    fist.brick(v(0.0, -0.03, 0.02), v(0.050, 0.018, 0.034), 0.010, STILL, Paint::Brass, (0.3, 1.0));
    let mut bottle = Shape::default();
    bottle.turned(&[(0.0, -0.02), (0.018, -0.02), (0.018, 0.02), (0.042, 0.07), (0.042, 0.18), (0.0, 0.18)], 10, |_, _, _, n| (Paint::Beryl, lit(0.1, 1.0, n)));
    let mut held = Shape::default();
    held.add(&bottle, Transform::from_rotation(Quat::from_rotation_x(PI / 2.0)));
    human(&clothes, stetson(Paint::Leather, Paint::Crimson), face, [held, fist])
}
/// With a scarf over the face, and a revolver.
pub fn bandit() -> Parts {
    let clothes = Clothes { skin: Paint::Hide, shirt: Paint::Dust, coat: Paint::Coal, legs: Paint::Coal, boots: Paint::Leather, striped: false, wide: 0.95 };
    let mut face = glare(false, Paint::Coal);
    face.sheet(20, 6, |u, t| {
        let a = PI * (1.12 - 1.24 * u);
        let r = 0.183 - 0.02 * (1.0 - t);
        polar(a, r, 0.145 - 0.15 * (1.0 - t) * (0.45 + 0.55 * a.sin().max(0.0))) + v(0.0, 0.0, 0.004)
    }, |u, t, _, n| (if ((u * 11.0) as i32 + (t * 3.0) as i32) % 3 == 0 { Paint::Canvas } else { Paint::Crimson }, lit(0.3, 1.0, n)));
    human(&clothes, stetson(Paint::Coal, Paint::Brass), face, [Shape::default(), revolver()])
}

/// Out of tin, and painted: a red coat, a tall black hat, round cheeks, and a gun that shoots corks. Its key is on its back.
pub fn soldier() -> Parts {
    let clothes = Clothes { skin: Paint::Porcelain, shirt: Paint::Bone, coat: Paint::ToyRed, legs: Paint::Navy, boots: Paint::Coal, striped: false, wide: 1.0 };
    let gloss = |paint: Paint| move |_: f32, _: f32, _: Vec3, n: Vec3| (paint, lit(0.05, 1.0, n));
    let mut hat = Shape::default();
    hat.turned(&[(0.180, 0.200), (0.188, 0.235), (0.172, 0.250), (0.166, 0.420), (0.182, 0.500), (0.170, 0.535), (0.0, 0.545)], 24, gloss(Paint::Coal));
    hat.turned(&[(0.178, 0.262), (0.182, 0.275), (0.178, 0.288)], 24, gloss(Paint::Brass));
    hat.sheet(16, 3, |u, t| {
        let a = PI * (0.12 + 0.76 * u);
        polar(a, 0.165 + 0.090 * t, 0.232 - 0.035 * t)
    }, |_, _, _, n| (Paint::Coal, lit(0.2, 1.0, n.abs())));
    hat.ball(v(0.0, 0.375, 0.172), v(0.044, 0.052, 0.018), STILL, 8, Paint::Brass, (0.2, 1.0));
    hat.tube(&[(v(0.0, 0.50, 0.155), 0.0), (v(0.0, 0.52, 0.160), 0.026), (v(0.0, 0.64, 0.165), 0.040), (v(0.0, 0.70, 0.150), 0.0)], 10, |_, _| 1.0, gloss(Paint::ToyBlue));
    // Dots for eyes, a moustache with a twirl, and red cheeks.
    let mut face = Shape::default();
    for side in [-1.0, 1.0] {
        face.ball(v(side * 0.068, 0.165, 0.168), v(0.019, 0.026, 0.010), STILL, 6, Paint::Hollow, (0.0, 0.3));
        face.ball(v(side * 0.110, 0.100, 0.150), v(0.030, 0.026, 0.010), Quat::from_rotation_y(side * 0.6), 7, Paint::ToyRed, (0.5, 0.9));
        face.tube(&[(v(side * 0.006, 0.092, 0.188), 0.013), (v(side * 0.055, 0.082, 0.186), 0.014), (v(side * 0.095, 0.096, 0.172), 0.008), (v(side * 0.108, 0.118, 0.165), 0.002)], 7, |_, _| 1.0, gloss(Paint::Coal));
    }
    face.ball(v(0.0, 0.122, 0.190), Vec3::splat(0.022), STILL, 7, Paint::Porcelain, (0.3, 1.0));
    let mut parts = human(&clothes, hat, face, [Shape::default(), musket(0.40)]);
    for (shape, limb, _) in &mut parts {
        if *limb == Limb::Body {
            // Straps across the chest, buttons, and the key.
            for side in [-1.0, 1.0] {
                shape.rod(v(side * 0.115, 0.30, 0.125), v(-side * 0.100, 0.05, 0.165), (0.014, 0.014), 6, Paint::Bone, (0.4, 1.0));
                shape.ball(v(side * 0.155, 0.315, 0.0), v(0.066, 0.026, 0.062), STILL, 8, Paint::Brass, (0.2, 1.0));
                let ring: Vec<(Vec3, f32)> = (0..=16).map(|k| if k == 16 { 0.0 } else { k as f32 * TAU / 16.0 }).map(|a| (v(side * 0.070 + 0.058 * a.cos(), 0.20 + 0.058 * a.sin(), -0.31), 0.018)).collect();
                shape.tube(&ring, 7, |_, _| 1.0, gloss(Paint::Brass));
            }
            shape.rod(v(0.0, 0.20, -0.10), v(0.0, 0.20, -0.31), (0.020, 0.020), 8, Paint::Brass, (0.2, 1.0));
        }
    }
    parts
}

/// Who leads the pirates: a coat with gold on it, a beard, a hook, and a gun that is meant for ships. He is nearly twice
/// as large as everybody else.
pub fn captain() -> Parts {
    let clothes = Clothes { skin: Paint::Hide, shirt: Paint::Canvas, coat: Paint::Crimson, legs: Paint::Tar, boots: Paint::Tar, striped: false, wide: 1.22 };
    let mut hook = Shape::default();
    hook.rod(v(0.0, 0.06, 0.0), v(0.0, -0.03, 0.0), (0.056, 0.050), 10, Paint::Brass, (0.2, 1.0));
    let path: Vec<(Vec3, f32)> = (0..=12).map(|k| k as f32 / 12.0).map(|t| {
        let a = -PI / 2.0 + 4.0 * t;
        (v(0.0, -0.115 - 0.055 * a.cos() * 0.2 + 0.055 * a.sin(), 0.055 * a.cos() + 0.0) + Vec3::Y * 0.05, 0.017 * (1.0 - t).powf(0.4))
    }).collect();
    hook.tube(&path, 7, even, |_, _, _, n| (Paint::Chrome, lit(0.2, 1.0, n)));
    let mut face = glare(true, Paint::Tar);
    face.add(&beard(Paint::Tar, 0.24), Transform::IDENTITY);
    // Beads in it.
    for (x, y) in [(-0.05, -0.08), (0.04, -0.11), (0.0, -0.05)] {
        face.ball(v(x, y, 0.215), Vec3::splat(0.018), STILL, 5, Paint::Brass, (0.3, 1.0));
    }
    let mut parts = human(&clothes, tricorn(Paint::Coal, Paint::Brass, true), face, [hook, hand_cannon()]);
    let body = &mut parts[0].0;
    // The tails of his coat, buttons, epaulettes, and a sash.
    body.sheet(20, 6, |u, t| {
        let a = PI * 0.62 + u * PI * 1.76;
        polar(a, 0.19 + 0.10 * (1.0 - t), 0.04 - 0.24 * (1.0 - t)) * v(1.12, 1.0, 1.0)
    }, |u, t, _, n| (if t < 0.12 || !(0.06..0.94).contains(&u) { Paint::Brass } else { Paint::Crimson }, lit(0.05, 0.95, n)));
    for side in [-1.0, 1.0] {
        for k in 0..4 {
            body.ball(v(side * 0.128, 0.09 + 0.07 * k as f32, 0.185 - 0.012 * (k as f32 - 1.0).abs()), Vec3::splat(0.017), STILL, 5, Paint::Brass, (0.3, 1.0));
        }
        body.ball(v(side * 0.215, 0.345, 0.0), v(0.090, 0.030, 0.085), Quat::from_rotation_z(side * -0.25), 8, Paint::Brass, (0.2, 1.0));
        for k in 0..9 {
            let a = PI / 2.0 - side * (k as f32 / 8.0 * PI);
            body.crystal(v(side * 0.225, 0.335, 0.0) + polar(a, 0.080, 0.0), v(side * 0.235, 0.265, 0.0) + polar(a, 0.092, 0.0), 0.014, Paint::Brass, (0.2, 1.0));
        }
    }
    body.tube(&[(v(-0.20, 0.31, 0.10), 0.028), (v(-0.02, 0.18, 0.215), 0.032), (v(0.19, 0.05, 0.12), 0.030)], 7, even, |_, _, _, n| (Paint::Amethyst, lit(0.1, 0.9, n)));
    parts
}
/// The relic of the cove. It lies along the arm of whoever aims with it, like all of them.
pub fn hand_cannon() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.035, 0.0), v(0.030, 0.080, 0.045), 0.018, Quat::from_rotation_x(0.35), Paint::Timber, (0.1, 1.0));
    let mut barrel = Shape::default();
    barrel.turned(&[(0.0, -0.05), (0.030, -0.045), (0.060, -0.02), (0.075, 0.03), (0.068, 0.10), (0.080, 0.11), (0.080, 0.14), (0.058, 0.16), (0.055, 0.27), (0.088, 0.35), (0.090, 0.375), (0.060, 0.378), (0.050, 0.30), (0.0, 0.29)], 18, |_, t, _, n| {
        let paint = if t > 0.90 { Paint::Hollow } else if (0.33..0.48).contains(&t) || (0.68..0.88).contains(&t) { Paint::Brass } else { Paint::Iron };
        (paint, lit(0.1, 1.0, v(n.x, -n.y, -n.z)))
    });
    s.add(&barrel, Transform::from_xyz(0.0, -0.02, 0.045).with_rotation(Quat::from_rotation_x(PI)));
    s.ball(v(0.0, -0.015, 0.125), v(0.018, 0.022, 0.018), STILL, 6, Paint::Brass, (0.3, 1.0));
    s
}
/// The relic of the keep: a head of runes that glow, see [`hammer_light`], on a long handle.
pub fn storm_hammer() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.17, 0.0), v(0.0, -0.36, 0.0), (0.022, 0.020), 8, Paint::Leather, (0.1, 0.9));
    for k in 0..7 {
        s.rod(v(0.0, 0.12 - 0.055 * k as f32, 0.0), v(0.0, 0.10 - 0.055 * k as f32, 0.0), (0.027, 0.027), 8, Paint::Brass, (0.2, 1.0));
    }
    s.ball(v(0.0, 0.18, 0.0), Vec3::splat(0.034), STILL, 7, Paint::Brass, (0.2, 1.0));
    s.brick(v(0.0, -0.42, 0.0), v(0.085, 0.085, 0.150), 0.030, STILL, Paint::Chrome, (0.1, 0.9));
    for z in [-0.150, 0.150] {
        s.brick(v(0.0, -0.42, z), v(0.100, 0.100, 0.026), 0.016, STILL, Paint::Iron, (0.2, 1.0));
    }
    for side in [-1.0, 1.0] {
        s.crystal(v(side * 0.075, -0.42, 0.0), v(side * 0.145, -0.42, 0.0), 0.042, Paint::Brass, (0.2, 1.0));
    }
    s.crystal(v(0.0, -0.49, 0.0), v(0.0, -0.57, 0.0), 0.040, Paint::Brass, (0.2, 1.0));
    s
}
pub fn hammer_light() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        for (y, z, long, turn) in [(-0.42, -0.085, 0.045, 0.0), (-0.40, -0.060, 0.026, 0.8), (-0.42, 0.085, 0.045, 0.0), (-0.44, 0.060, 0.026, 0.8), (-0.42, 0.0, 0.030, 0.4)] {
            s.brick(v(side * 0.086, y, z), v(0.004, long, 0.009), 0.002, Quat::from_rotation_x(turn), Paint::Facet, (0.8, 1.0));
        }
    }
    for z in [-0.09, 0.0, 0.09] {
        s.brick(v(0.0, -0.506, z), v(0.030, 0.004, 0.008), 0.002, Quat::from_rotation_y(z * 9.0), Paint::Facet, (0.8, 1.0));
        s.brick(v(0.0, -0.334, z), v(0.030, 0.004, 0.008), 0.002, Quat::from_rotation_y(z * 9.0), Paint::Facet, (0.8, 1.0));
    }
    s
}

/// Nothing but bones, a helmet, a shield and a sword.
pub fn skeleton() -> Parts {
    let bone = |n: Vec3| (Paint::Bone, lit(0.05, 1.0, n));
    let stick = |s: &mut Shape, from: Vec3, to: Vec3, r: f32| {
        s.tube(&[(from, r * 1.5), (from.lerp(to, 0.18), r), (from.lerp(to, 0.82), r), (to, r * 1.5)], 8, even, |_, _, _, n| bone(n));
        for end in [from, to] {
            s.ball(end, Vec3::splat(r * 1.65), STILL, 6, Paint::Bone, (0.05, 1.0));
        }
    };
    let mut body = Shape::default();
    for k in 0..7 {
        body.ball(v(0.0, 0.0 + 0.055 * k as f32, -0.025), v(0.030, 0.024, 0.032), STILL, 6, Paint::Bone, (0.0, 0.9));
    }
    // Ribs, of which some are missing.
    for (k, wide) in [(0, 0.115), (1, 0.140), (2, 0.150), (3, 0.140), (4, 0.115)] {
        for side in [-1.0, 1.0] {
            if k == 1 && side > 0.0 {
                continue;
            }
            let y = 0.13 + 0.048 * k as f32;
            let path: Vec<(Vec3, f32)> = (0..=8).map(|j| j as f32 / 8.0).map(|t| {
                let a = -PI / 2.0 + t * PI * 0.92;
                (v(side * wide * a.cos(), y - 0.030 * t, 0.095 * a.sin() + 0.02), 0.0135)
            }).collect();
            body.tube(&path, 6, even, |_, _, _, n| bone(n));
        }
    }
    body.brick(v(0.0, 0.20, 0.112), v(0.017, 0.085, 0.010), 0.008, STILL, Paint::Bone, (0.1, 1.0));
    stick(&mut body, v(-0.17, 0.345, 0.0), v(0.17, 0.345, 0.0), 0.018);
    body.tube(&[(v(-0.11, -0.01, 0.0), 0.0), (v(-0.09, -0.02, 0.0), 0.040), (v(0.0, -0.035, 0.0), 0.034), (v(0.09, -0.02, 0.0), 0.040), (v(0.11, -0.01, 0.0), 0.0)], 9, even, |_, _, _, n| bone(n));
    // Rags of what they wore.
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU;
        body.leaf(polar(a, 0.095, -0.005), v(0.0, -0.15 - 0.03 * (k % 3) as f32, 0.0) + polar(a, 0.02, 0.0), 0.085, polar(a, 1.0, 0.2), Paint::Crimson, (0.15, 0.7));
    }
    let mut head = Shape::default();
    head.add(&skull(), Transform::from_xyz(0.0, 0.13, 0.01).with_scale(Vec3::splat(1.38)));
    // The helmet of a guard.
    head.sheet(24, 8, |u, t| on_ball(u, 0.60 + 0.40 * t) * v(0.180, 0.185, 0.190) + v(0.0, 0.140, 0.0), |_, t, _, n| (if t < 0.16 { Paint::Brass } else { Paint::Iron }, lit(0.15, 1.0, n)));
    head.brick(v(0.0, 0.165, 0.180), v(0.014, 0.050, 0.010), 0.006, STILL, Paint::Brass, (0.2, 1.0));
    head.crystal(v(0.0, 0.31, 0.0), v(0.0, 0.42, 0.0), 0.030, Paint::Iron, (0.2, 1.0));
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.385, 0.0)), (head, Limb::Head, at(0.0, 0.765, 0.01))];
    for side in [-1.0, 1.0] {
        let mut arm = Shape::default();
        stick(&mut arm, v(0.0, 0.0, 0.0), v(side * 0.03, -0.125, -0.01), 0.018);
        stick(&mut arm, v(side * 0.03, -0.125, -0.01), v(side * 0.02, -0.235, 0.035), 0.015);
        arm.ball(v(side * 0.02, -0.25, 0.04), v(0.028, 0.030, 0.030), STILL, 6, Paint::Bone, (0.1, 1.0));
        if side > 0.0 {
            let mut sword = Shape::default();
            sword.rod(v(0.0, 0.0, -0.05), v(0.0, 0.0, 0.045), (0.017, 0.017), 6, Paint::Leather, (0.1, 0.9));
            sword.brick(v(0.0, 0.0, 0.05), v(0.014, 0.070, 0.013), 0.006, STILL, Paint::Brass, (0.2, 1.0));
            sword.crystal(v(0.0, 0.0, 0.06), v(0.0, 0.0, 0.46), 0.036, Paint::Chrome, (0.25, 1.0));
            arm.add(&sword, Transform::from_xyz(0.02, -0.25, 0.04).with_rotation(Quat::from_rotation_x(-0.25)));
        } else {
            // A round shield with a boss of iron.
            let mut shield = Shape::default();
            shield.turned(&[(0.0, 0.034), (0.045, 0.034), (0.050, 0.016), (0.155, 0.006), (0.170, 0.012), (0.176, -0.004), (0.0, -0.010)], 22, |u, t, _, n| (if t < 0.34 || (0.60..0.90).contains(&t) { Paint::Iron } else if (u * 8.0) as i32 % 2 == 0 { Paint::Crimson } else { Paint::Timber }, lit(0.25, 1.0, n)));
            arm.add(&shield, Transform::from_xyz(-0.035, -0.20, 0.085).with_rotation(Quat::from_rotation_y(-0.35) * Quat::from_rotation_x(PI / 2.0)));
        }
        parts.push((arm, Limb::Arm(side), at(side * 0.175, 0.725, 0.0)));
        let mut leg = Shape::default();
        stick(&mut leg, v(0.0, 0.0, 0.0), v(side * 0.01, -0.165, 0.025), 0.021);
        stick(&mut leg, v(side * 0.01, -0.165, 0.025), v(0.0, -0.325, -0.01), 0.017);
        leg.ball(v(0.0, -0.345, 0.045), v(0.038, 0.022, 0.085), STILL, 6, Paint::Bone, (0.05, 0.9));
        parts.push((leg, Limb::Leg(side), at(side * 0.075, 0.355, 0.0)));
    }
    parts
}

/// A wing of skin between fingers of bone, spread to the side at the origin. `side` is where it goes.
pub fn wing(side: f32, long: f32, fingers: usize, paint: Paint, skin: Paint) -> Shape {
    let mut s = Shape::default();
    let wrist = v(side * 0.42, 0.20, -0.02) * long;
    let tip = |k: usize| {
        let a = 0.30 - 1.85 * k as f32 / (fingers - 1) as f32;
        let far = 0.70 - 0.16 * (k as f32 / (fingers - 1) as f32);
        wrist + v(side * a.cos() * far, 0.10 * a.sin() - 0.03 * k as f32, a.sin() * far) * long
    };
    let heel = v(side * 0.02, -0.03, -0.44) * long;
    s.tube(&[(Vec3::ZERO, 0.055 * long), (wrist * 0.55 + v(0.0, 0.05, 0.02) * long, 0.042 * long), (wrist, 0.036 * long)], 9, even, |_, _, _, n| (paint, lit(0.1, 1.0, n)));
    s.spike(wrist, wrist + v(side * 0.03, 0.10, 0.09) * long, 0.022 * long, Paint::Horn, (0.2, 1.0));
    for k in 0..fingers {
        s.rod(wrist, tip(k), (0.024 * long, 0.007 * long), 6, paint, (0.1, 1.0));
    }
    // The skin hangs between them, with an edge that is cut out. It can be seen from both sides.
    let mut ends: Vec<Vec3> = (0..fingers).map(tip).collect();
    ends.push(heel);
    for pair in ends.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        for flip in [false, true] {
            s.sheet(26, 20, |u, t| {
                let u = if flip == (side > 0.0) { u } else { 1.0 - u };
                let edge = a.lerp(b, u);
                let cut = 1.0 - 0.24 * (u * PI).sin();
                let root = if b == heel { wrist.lerp(Vec3::ZERO, u) } else { wrist };
                root.lerp(edge, t * cut) - Vec3::Y * 0.05 * long * (u * PI).sin() * t + Vec3::Y * if flip { 0.002 } else { -0.002 }
            }, |u, t, _, n| {
                // Darker at the root and at the edge, with veins that branch.
                let vein = ((u * 5.0 + 0.6 * (t * 9.0).sin() * u).fract() - 0.5).abs() < 0.07 || ((t * 4.0 + 1.4 * (u - 0.5).powi(2)).fract() - 0.5).abs() < 0.05;
                (skin, (lit(0.10, 0.72, n) + 0.22 * (t * PI).sin() * (u * PI).sin() - 0.10 * t.powi(6) - if vein { 0.20 } else { 0.0 }).clamp(0.0, 1.0))
            });
        }
    }
    s
}

/// Hatched not long ago, and already spits fire.
pub fn whelp() -> Parts {
    let hide = |n: Vec3| (Paint::Whelp, lit(0.05, 1.0, n));
    let mut body = Shape::default();
    body.tube(&[(v(0.0, 0.0, -0.22), 0.0), (v(0.0, 0.0, -0.20), 0.06), (v(0.0, 0.0, -0.08), 0.125), (v(0.0, 0.02, 0.06), 0.140), (v(0.0, 0.07, 0.17), 0.095), (v(0.0, 0.15, 0.24), 0.070), (v(0.0, 0.18, 0.26), 0.0)], 18, |a, _| 1.0 + 0.05 * (a * 2.0).cos(), |u, t, _, n| if (0.62..0.88).contains(&u) { (Paint::Belly, lit(0.2, 0.95, n) - 0.12 * ((t * 40.0).sin() > 0.3) as u8 as f32) } else { hide(n) });
    for k in 0..6 {
        let t = k as f32 / 5.0;
        let from = v(0.0, 0.10 + 0.08 * (t * 2.0).sin(), -0.16 + 0.34 * t);
        body.spike(from, from + v(0.0, 0.085, -0.045), 0.026, Paint::Horn, (0.2, 1.0));
    }
    for side in [-1.0, 1.0] {
        // Its feet hang down.
        for (x, z, long) in [(0.09, 0.08, 0.13), (0.09, -0.10, 0.16)] {
            body.tube(&[(v(side * x, -0.05, z), 0.045), (v(side * (x + 0.03), -0.05 - long * 0.6, z + 0.02), 0.030), (v(side * (x + 0.03), -0.05 - long, z + 0.01), 0.024)], 8, even, |_, _, _, n| hide(n));
            for c in 0..3 {
                let from = v(side * (x + 0.03) + (c as f32 - 1.0) * 0.022, -0.055 - long, z + 0.02);
                body.spike(from, from + v(0.0, -0.045, 0.030), 0.011, Paint::Horn, (0.2, 1.0));
            }
        }
    }
    let mut head = Shape::default();
    head.sheet(22, 14, |u, t| {
        let d = on_ball(u, t);
        let snout = d.z.max(0.0);
        d * v(0.118 * (1.0 - 0.35 * snout), 0.105 * (1.0 - 0.35 * snout), 0.115 + 0.10 * snout) + v(0.0, 0.05, 0.05)
    }, |_, _, _, n| hide(n));
    head.ball(v(0.0, -0.028, 0.13), v(0.060, 0.022, 0.100), STILL, 8, Paint::Belly, (0.1, 0.9));
    head.ball(v(0.0, 0.0, 0.17), v(0.055, 0.016, 0.070), STILL, 6, Paint::Maw, (0.2, 0.9));
    for side in [-1.0, 1.0] {
        head.tube(&[(v(side * 0.065, 0.12, 0.0), 0.028), (v(side * 0.105, 0.20, -0.06), 0.020), (v(side * 0.100, 0.27, -0.13), 0.0)], 7, even, |_, _, _, n| (Paint::Horn, lit(0.1, 1.0, n)));
        head.leaf(v(side * 0.10, 0.06, 0.0), v(side * 0.13, 0.02, -0.08), 0.085, Vec3::Y, Paint::Membrane, (0.3, 1.0));
        head.ball(v(side * 0.030, 0.075, 0.245), v(0.012, 0.010, 0.012), STILL, 4, Paint::Hollow, (0.0, 0.3));
        for k in 0..3 {
            let from = v(side * (0.052 - 0.006 * k as f32), 0.012, 0.13 + 0.035 * k as f32);
            head.spike(from, from - Vec3::Y * 0.034, 0.009, Paint::Fang, (0.3, 1.0));
        }
    }
    let mut tail = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=14).map(|k| k as f32 / 14.0).map(|t| (v(0.05 * (t * 5.0).sin(), 0.09 * (t * 4.0).sin(), -0.48 * t), 0.058 * (1.0 - t).powf(0.7) + 0.006)).collect();
    tail.tube(&path, 8, even, |_, _, _, n| hide(n));
    let end = path[14].0;
    for turn in [-0.9, 0.0, 0.9] {
        tail.spike(end, end + v(0.10 * f32::sin(turn), 0.02, -0.11 * f32::cos(turn)), 0.026, Paint::Horn, (0.2, 1.0));
    }
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.62, 0.0)), (head, Limb::Head, at(0.0, 0.79, 0.24)), (tail, Limb::Tail, at(0.0, 0.62, -0.17))];
    for side in [-1.0, 1.0] {
        parts.push((wing(side, 0.62, 4, Paint::Whelp, Paint::Membrane), Limb::Arm(side), at(side * 0.07, 0.72, 0.02)));
    }
    parts
}
pub const WHELP_EYES: super::invaders::Eyes = &[(0.062, 0.085, 0.140, 0.020)];
pub const BONES_EYES: super::invaders::Eyes = &[(0.062, 0.123, 0.165, 0.019)];

/// What each of the players wears there, on top of everything else: see [`super::people`].
pub fn helmet() -> Shape {
    let mut s = Shape::default();
    s.sheet(28, 12, |u, t| on_ball(u, 0.40 + 0.60 * t) * v(0.270, 0.262, 0.262) + v(0.0, 0.02, -0.005), |_, _, _, n| (Paint::Chrome, lit(0.0, 0.95, n)));
    // A band around it, one over it, and cheeks.
    let ring: Vec<(Vec3, f32)> = (0..=26).map(|k| if k == 26 { 0.0 } else { k as f32 * TAU / 26.0 }).map(|a| (v(0.268 * a.cos(), 0.045, 0.262 * a.sin() - 0.005), 0.020)).collect();
    s.tube(&ring, 6, even, |_, _, _, n| (Paint::Brass, lit(0.2, 1.0, n)));
    let crest: Vec<(Vec3, f32)> = (0..=14).map(|k| 0.10 + 2.94 * k as f32 / 14.0).map(|a| (v(0.0, 0.265 * a.sin() + 0.02, 0.265 * a.cos() - 0.005), 0.022)).collect();
    s.tube(&crest, 6, even, |_, _, _, n| (Paint::Brass, lit(0.2, 1.0, n)));
    s.brick(v(0.0, 0.0, 0.262), v(0.016, 0.070, 0.012), 0.006, STILL, Paint::Brass, (0.2, 1.0));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.268, 0.045, -0.005), v(0.022, 0.045, 0.045), STILL, 7, Paint::Brass, (0.2, 1.0));
    }
    s
}
/// A crest of feathers, to be painted in the colour of whoever wears it.
pub fn plume() -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=16).map(|k| k as f32 / 16.0).map(|t| {
        let a = 1.15 + 2.1 * t;
        (v(0.0, 0.325 * a.sin() + 0.02, 0.345 * a.cos() - 0.02), 0.052 * (t * PI).sin().max(0.0).powf(0.5) + 0.004)
    }).collect();
    s.tube(&path, 9, |a, t| 1.0 + 0.16 * (t * 70.0 + a).sin(), |_, _, _, n| (Paint::Canvas, lit(0.35, 1.0, n)));
    s
}

/// What somebody is doing, for [`pose`].
#[derive(Clone, Copy, Default)]
pub struct Doing {
    /// How they walk: from -1 to 1, and how much.
    pub swing: f32,
    pub moving: f32,
    pub t: f32,
    pub hurt: f32,
    /// How much of a blow is left, from 1 to 0, and whether it is the turn of the right hand.
    pub strike: f32,
    pub is_right: bool,
    /// How far they have aimed, from 0 to 1.
    pub aims: f32,
    /// How much of the recoil is left.
    pub recoil: f32,
    /// Whether they fall apart, from 0 to 1.
    pub apart: f32,
    /// How far through a leap they are, or 0.
    pub hop: f32,
}

/// Where a part of somebody goes, from where it is at rest.
pub fn pose(kind: NpcKind, limb: Limb, home: Transform, d: &Doing) -> Transform {
    if matches!(kind, NpcKind::Raptor | NpcKind::Spitter) {
        return super::saurs::pose(kind, limb, home, d);
    }
    if kind == NpcKind::Mouse {
        return super::playthings::pose_mouse(limb, home, d);
    }
    if matches!(kind, NpcKind::Sawbot | NpcKind::Drone) {
        return super::machines::pose_robot(kind == NpcKind::Drone, limb, home, d);
    }
    if matches!(kind, NpcKind::Crab | NpcKind::Jelly) {
        return super::depths::pose_swimmer(kind, limb, home, d);
    }
    if matches!(kind, NpcKind::Gremlin | NpcKind::Buzzard) {
        return super::aloft::pose_flier(kind, limb, home, d);
    }
    if matches!(kind, NpcKind::Clown | NpcKind::Hound | NpcKind::Rabbit) {
        return super::showfolk::pose_showfolk(kind, limb, home, d);
    }
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    let Doing { swing, moving, t, hurt, strike, is_right, aims, recoil, apart, .. } = *d;
    let still = 1.0 - moving;
    // Up at first, and then down on whoever is there.
    let blow = if strike > 0.55 { (1.0 - strike) / 0.45 } else { strike / 0.55 };
    let bend = 0.10 * moving + 0.26 * blow - hurt * 0.25 - 0.10 * recoil;
    let turn = match (kind, limb) {
        (NpcKind::Whelp, Limb::Body) => x(-0.10 - 0.30 * aims + 0.45 * recoil + 0.06 * (t * 2.0).sin()),
        (NpcKind::Whelp, Limb::Head) => x(0.12 - 0.60 * aims + 0.55 * recoil - hurt * 0.4) * y(0.18 * (t * 1.3).sin() * (1.0 - aims)),
        (NpcKind::Whelp, Limb::Tail) => y(0.45 * (t * 2.6).sin()) * x(0.18 * (t * 1.9).sin()),
        (NpcKind::Whelp, Limb::Arm(s)) => z(s * (0.30 + 0.62 * (t * 11.0).sin())) * y(s * 0.16 * (t * 11.0).cos()),
        (_, Limb::Body) => x(bend) * y(-swing * 0.12 + if is_right { 0.5 } else { -0.5 } * blow) * z(swing * 0.05),
        (_, Limb::Head) => x(0.06 + 0.03 * (t * 1.9).sin() - hurt * 0.4 + 0.10 * aims) * y(0.25 * (t * 0.8).sin() * still * (1.0 - aims)),
        // Both hands go to the gun, and it kicks.
        // It marches with stiff legs, and its gun is at its shoulder until it aims.
        (NpcKind::Soldier, Limb::Leg(s)) => x(swing * s * 0.95),
        (NpcKind::Soldier, Limb::Arm(s)) if s < 0.0 => x(-swing * s * 0.9 * (1.0 - aims) - 1.25 * aims) * z(0.10 * (1.0 - aims) + 0.45 * aims),
        (NpcKind::Gunner | NpcKind::Bandit | NpcKind::Soldier, Limb::Arm(s)) => {
            let ready = if s > 0.0 { 0.62 } else { 0.35 };
            let raised = ready.lerp(PI / 2.0 - bend, aims.max(recoil)) + 0.55 * recoil * recoil;
            let inwards = if s > 0.0 { 0.0 } else { 0.50 * aims.max(recoil) };
            x(-raised - swing * s * 0.12 * (1.0 - aims)) * z(s * 0.05 + inwards)
        }
        // One fist after the other.
        (NpcKind::Outlaw, Limb::Arm(s)) => {
            let hits = if is_right == (s > 0.0) { blow } else { 0.0 };
            x(-0.95 - swing * s * 0.35 - 0.75 * hits + 0.05 * (t * 5.0 + s).sin()) * z(-s * (0.28 - 0.35 * hits))
        }
        // The right arm goes up with the blade, and comes down.
        (_, Limb::Arm(s)) if s > 0.0 => x(-0.35 - swing * 0.25 - 2.2 * if strike > 0.55 { blow } else { blow * 0.45 }) * z(0.10 - 0.55 * if strike > 0.55 { 0.0 } else { blow }),
        (NpcKind::Skeleton, Limb::Arm(_)) => x(-0.55 + swing * 0.15) * y(-0.35),
        (_, Limb::Arm(s)) => x(-swing * s * 0.6 - 0.15) * z(s * 0.12),
        (_, Limb::Leg(s)) => x(swing * s * 0.72),
        _ => STILL,
    };
    let mut to = home.with_rotation(turn);
    if matches!(limb, Limb::Head | Limb::Arm(_)) && kind != NpcKind::Whelp {
        // They sit on a body that bends.
        to.translation += Vec3::new(0.0, -0.04, 0.38) * bend;
    }
    if apart > 0.0 {
        // Every part lies somewhere else, and rolls there.
        let (spot, lies) = match limb {
            Limb::Body => (v(0.02, 0.10, -0.06), x(-PI / 2.0) * z(0.5)),
            Limb::Head => (v(0.12, 0.02, 0.30), z(-0.5) * x(0.3)),
            Limb::Arm(s) => (v(s * 0.36, 0.05, 0.06 * s), z(s * PI / 2.0) * x(-0.3)),
            Limb::Leg(s) => (v(s * 0.22, 0.05, -0.22 + 0.10 * s), x(PI / 2.0) * z(s * 0.8)),
            Limb::Tail | Limb::Frill => (Vec3::ZERO, STILL),
        };
        let share = apart * apart;
        to.translation = to.translation.lerp(spot, share) + Vec3::Y * 0.10 * (share * PI).sin();
        to.rotation = to.rotation.slerp(lies, share);
    }
    to
}
/// How large they are.
pub fn size(kind: NpcKind) -> f32 {
    match kind {
        NpcKind::Outlaw => 1.12,
        NpcKind::Whelp => 1.20,
        NpcKind::Raptor => 1.22,
        NpcKind::Spitter => 1.30,
        NpcKind::Mouse => 1.45,
        NpcKind::Sawbot | NpcKind::Drone => 1.80,
        NpcKind::Crab => 1.62,
        NpcKind::Jelly => 1.40,
        NpcKind::Clown => 1.28,
        NpcKind::Hound => 1.45,
        NpcKind::Rabbit => 1.90,
        _ => 1.08,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_all_their_parts() {
        for (name, parts, legs) in [("pirate", pirate(), 2), ("gunner", gunner(), 2), ("outlaw", outlaw(), 2), ("bandit", bandit(), 2), ("captain", captain(), 2), ("soldier", soldier(), 2), ("skeleton", skeleton(), 2), ("whelp", whelp(), 0)] {
            parts.iter().for_each(|(shape, limb, _)| shape.check_faces(&format!("{name}, {limb:?}"), 20_000));
            assert_eq!(parts.iter().filter(|p| matches!(p.1, Limb::Arm(_))).count(), 2, "{name}");
            assert_eq!(parts.iter().filter(|p| matches!(p.1, Limb::Leg(_))).count(), legs, "{name}");
        }
        for (name, shape) in [("cannon", hand_cannon()), ("hammer", storm_hammer()), ("runes", hammer_light()), ("revolver", revolver()), ("helmet", helmet()), ("plume", plume())] {
            shape.check(name);
        }
    }
}
