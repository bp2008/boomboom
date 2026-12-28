//! What moves at the carnival: tin ducks, rides, belts, seats in a light from above, hats, and the one below them. Then
//! those who work there, and what there is to take and to wear. For what only stands there see [`super::fairground`].

use super::{
    creatures::{Limb, Parts},
    fairground::{self, COASTER, HUB, RIM, TRAPEZE, WHEEL},
    foes::Doing,
    fx::Fx,
    kit::{Kit, Metal, turn_to},
    models::{STILL, polar, v},
    saurs::flow,
    shape::{Paint, Shape, lit, on_ball},
    stage::{Stage, heading, solid, turn_between},
    toys::{even, glossy, hoop, on, spun},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{BELT_MS, COVERS_MS, Dir, Duck, DuckKind, FALLEN_MS, Level, NpcKind, Pos, SPELL_LASTS_MS, Show as Act, Sitter, Strike, StrikeKind, TILE, Trick, World as Rules};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// --- Models: the gallery and the belts -----------------------------------------------------------

/// As flat as they are at every shooting gallery, looking to the right, with something to aim at on both sides.
fn duck(kind: DuckKind) -> Shape {
    let (coat, wing, beak) = match kind {
        DuckKind::Tin => (Paint::ToyYellow, Paint::ToyOrange, Paint::ToyRed),
        DuckKind::Gold => (Paint::Gold, Paint::Brass, Paint::Copper),
        DuckKind::Black => (Paint::Tar, Paint::Iron, Paint::ToyRed),
    };
    let mut s = Shape::default();
    s.brick(v(0.0, 0.05, 0.0), v(0.24, 0.05, 0.16), 0.02, STILL, Paint::Iron, (0.1, 1.0));
    s.rod(v(0.0, 0.08, 0.0), v(0.0, 0.26, 0.0), (0.035, 0.035), 8, Paint::Chrome, (0.1, 1.0));
    s.ball(v(-0.03, 0.44, 0.0), v(0.36, 0.22, 0.085), STILL, 18, coat, (0.1, 1.0));
    s.tube(&flow(&[(v(-0.24, 0.50, 0.0), 0.085), (v(-0.39, 0.62, 0.0), 0.060), (v(-0.47, 0.72, 0.0), 0.0)], 4), 9, even, glossy(coat));
    s.ball(v(0.22, 0.75, 0.0), v(0.165, 0.160, 0.085), STILL, 15, coat, (0.1, 1.0));
    s.ball(v(0.18, 0.60, 0.0), v(0.12, 0.12, 0.075), STILL, 11, coat, (0.1, 1.0));
    s.ball(v(0.41, 0.72, 0.0), v(0.105, 0.045, 0.060), Quat::from_rotation_z(-0.10), 10, beak, (0.2, 1.0));
    for z in [-1.0, 1.0] {
        let disk = |s: &mut Shape, r: f32, out: f32, paint: Paint| s.ball(v(-0.04, 0.44, z * out), v(r, r, 0.012), STILL, 14, paint, (0.5, 1.0));
        s.ball(v(-0.12, 0.47, z * 0.055), v(0.23, 0.135, 0.05), Quat::from_rotation_z(0.18), 11, wing, (0.1, 1.0));
        if kind == DuckKind::Black {
            // A skull.
            s.ball(v(-0.04, 0.47, z * 0.102), v(0.105, 0.100, 0.022), STILL, 11, Paint::Petal, (0.5, 1.0));
            s.brick(v(-0.04, 0.37, z * 0.102), v(0.055, 0.030, 0.018), 0.008, STILL, Paint::Petal, (0.5, 1.0));
            for x in [-0.045, 0.045] {
                s.ball(v(-0.04 + x, 0.47, z * 0.122), v(0.030, 0.034, 0.010), STILL, 7, Paint::Hollow, (0.0, 0.8));
            }
        } else {
            for (r, out, paint) in [(0.165, 0.098, Paint::Petal), (0.115, 0.104, Paint::ToyRed), (0.062, 0.110, Paint::Petal), (0.026, 0.116, Paint::ToyRed)] {
                disk(&mut s, r, out, paint);
            }
        }
        s.ball(v(0.255, 0.79, z * 0.078), v(0.040, 0.044, 0.016), STILL, 8, Paint::Petal, (0.6, 1.0));
        s.ball(v(0.265, 0.79, z * 0.092), v(0.020, 0.024, 0.010), STILL, 7, Paint::Hollow, (0.0, 0.9));
    }
    if kind == DuckKind::Black {
        s.tube(&flow(&[(v(0.17, 0.89, 0.0), 0.022), (v(0.12, 0.99, 0.0), 0.020), (v(0.03, 1.03, 0.0), 0.018)], 4), 7, even, glossy(Paint::Straw));
    } else if kind == DuckKind::Gold {
        // It knows what it is worth.
        for k in 0..5 {
            let a = k as f32 * TAU / 5.0;
            s.spike(v(0.20, 0.89, 0.0) + polar(a, 0.075, 0.0), v(0.20, 1.03, 0.0) + polar(a, 0.10, 0.0), 0.030, Paint::Gold, (0.3, 1.0));
        }
        hoop(&mut s, v(0.20, 0.90, 0.0), STILL, 0.080, 0.020, Paint::Gold);
    }
    s
}
/// Below everything that moves on a belt, along +x: at the gallery, and on a carousel.
fn bed(is_round: bool) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.008, 0.0), v(0.50, 0.008, 0.42), 0.002, STILL, if is_round { Paint::Gold } else { Paint::Rubber }, (0.05, 0.6));
    if !is_round {
        for z in [-0.45, 0.45] {
            for k in 0..4 {
                s.brick(v(-0.375 + 0.25 * k as f32, 0.045, z), v(0.120, 0.045, 0.035), 0.010, STILL, [Paint::Crimson, Paint::Petal][k % 2], (0.1, 1.0));
            }
        }
    }
    s
}
/// One slat, with an arrow or without. Its middle is at `x`.
fn slat(s: &mut Shape, x: f32, is_round: bool, has_arrow: bool) {
    s.brick(v(x, 0.022, 0.0), v(0.105, 0.010, 0.40), 0.006, STILL, if !is_round { Paint::Iron } else if has_arrow { Paint::Walnut } else { Paint::Beech }, (0.15, 1.0));
    if has_arrow {
        for side in [-1.0, 1.0] {
            s.brick(v(x, 0.034, side * 0.105), v(0.150, 0.005, 0.035), 0.003, Quat::from_rotation_y(side * 0.80), if is_round { Paint::Gold } else { Paint::ToyYellow }, (0.6, 1.0));
        }
    }
}
/// What moves on a tile in the middle of a belt: everything repeats after half a tile, and there is that much more of it at the
/// beginning, for when it has moved on.
fn slats(is_round: bool) -> Shape {
    let mut s = Shape::default();
    (0..6).for_each(|k| slat(&mut s, -0.875 + 0.25 * k as f32, is_round, k % 2 == 0));
    s
}
fn one_slat(is_round: bool, has_arrow: bool) -> Shape {
    let mut s = Shape::default();
    slat(&mut s, 0.0, is_round, has_arrow);
    s
}

// --- Models: rides -------------------------------------------------------------------------------

/// Two rims with spokes, around the origin.
fn wheel() -> Shape {
    let mut s = Shape::default();
    for z in [-0.34, 0.34] {
        for (r, thick, paint) in [(RIM, 0.050, Paint::Petal), (RIM * 0.62, 0.032, Paint::ToyRed)] {
            hoop_of(&mut s, v(0.0, 0.0, z), r, thick, paint, 60);
        }
        for k in 0..10 {
            let a = k as f32 * TAU / 10.0;
            s.rod(v(0.0, 0.0, z), v(a.cos() * RIM, a.sin() * RIM, z), (0.034, 0.028), 6, [Paint::Petal, Paint::ToyRed][k % 2], (0.1, 1.0));
        }
        s.ball(v(0.0, 0.0, z * 1.15), v(0.30, 0.30, 0.07), STILL, 16, Paint::Gold, (0.2, 1.0));
    }
    for k in 0..10 {
        let a = k as f32 * TAU / 10.0;
        s.rod(v(a.cos() * RIM, a.sin() * RIM, -0.34), v(a.cos() * RIM, a.sin() * RIM, 0.34), (0.030, 0.030), 6, Paint::Brass, (0.1, 1.0));
    }
    s
}
/// Upright, with as many corners as it takes.
fn hoop_of(s: &mut Shape, at: Vec3, radius: f32, thick: f32, paint: Paint, count: usize) {
    let ring: Vec<(Vec3, f32)> = (0..=count).map(|k| if k == count { 0.0 } else { k as f32 * TAU / count as f32 }).map(|a| (at + v(a.cos() * radius, a.sin() * radius, 0.0), thick)).collect();
    s.tube(&ring, 8, even, glossy(paint));
}
/// Every second one of its bulbs, along the spokes and the rim.
fn wheel_bulbs(part: usize) -> Shape {
    let mut s = Shape::default();
    for k in 0..40 {
        let a = (k as f32 + 0.5) * TAU / 40.0;
        if k % 2 == part {
            s.ball(v(a.cos() * RIM, a.sin() * RIM, 0.41), Vec3::splat(0.058), STILL, 7, Paint::Mould, (1.0, 1.0));
        }
    }
    for k in 0..10 {
        let a = k as f32 * TAU / 10.0;
        for i in 0..5 {
            if (i + k) % 2 == part {
                let r = RIM * (0.24 + 0.15 * i as f32);
                s.ball(v(a.cos() * r, a.sin() * r, 0.39), Vec3::splat(0.046), STILL, 6, Paint::Mould, (1.0, 1.0));
            }
        }
    }
    s
}
/// It hangs from the origin.
fn cabin(paint: Paint) -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.0, 0.0), v(0.0, -0.16, 0.0), (0.024, 0.024), 6, Paint::Brass, (0.1, 1.0));
    spun(&mut s, on(0.0, -0.32, 0.0), &[(0.34, 0.0), (0.26, 0.09), (0.0, 0.18)], 20, paint);
    for (x, z) in [(-0.23, -0.15), (0.23, -0.15), (-0.23, 0.15), (0.23, 0.15)] {
        s.rod(v(x, -0.32, z), v(x, -0.56, z), (0.016, 0.016), 5, Paint::Brass, (0.1, 1.0));
    }
    spun(&mut s, on(0.0, -0.80, 0.0), &[(0.0, 0.0), (0.24, 0.02), (0.32, 0.12), (0.33, 0.24), (0.28, 0.24), (0.0, 0.16)], 20, paint);
    s
}
fn car(is_first: bool) -> Shape {
    let mut s = Shape::default();
    let paint = if is_first { Paint::ToyRed } else { Paint::ToyBlue };
    s.brick(v(0.0, 0.17, 0.0), v(0.20, 0.11, 0.27), 0.05, STILL, paint, (0.05, 1.0));
    s.brick(v(0.0, 0.10, 0.0), v(0.17, 0.04, 0.29), 0.02, STILL, Paint::Iron, (0.05, 1.0));
    if is_first {
        s.ball(v(0.0, 0.19, 0.27), v(0.19, 0.12, 0.16), STILL, 11, Paint::ToyYellow, (0.1, 1.0));
    }
    // Two of them, with their hands up.
    for x in [-0.09, 0.09] {
        s.ball(v(x, 0.33, -0.02), v(0.075, 0.10, 0.07), STILL, 7, if x < 0.0 { Paint::ToyGreen } else { Paint::Pink }, (0.1, 1.0));
        s.ball(v(x, 0.47, -0.02), Vec3::splat(0.065), STILL, 8, Paint::Flesh, (0.1, 1.0));
        s.ball(v(x, 0.50, -0.04), v(0.069, 0.055, 0.069), STILL, 7, if x < 0.0 { Paint::Walnut } else { Paint::Ginger }, (0.1, 1.0));
        s.rod(v(x, 0.38, 0.0), v(x * 1.5, 0.60, 0.04), (0.020, 0.018), 5, Paint::Flesh, (0.1, 1.0));
    }
    s
}
/// Somebody on a trapeze, who hangs from the origin so far below it.
fn acrobat(paint: Paint) -> Shape {
    let mut s = Shape::default();
    let y = -2.3;
    for x in [-0.30, 0.30] {
        s.rod(v(x, 0.0, 0.0), v(x, y, 0.0), (0.014, 0.014), 5, Paint::Canvas, (0.2, 1.0));
    }
    s.rod(v(-0.36, y, 0.0), v(0.36, y, 0.0), (0.028, 0.028), 7, Paint::Gold, (0.2, 1.0));
    for x in [-1.0, 1.0] {
        s.rod(v(x * 0.20, y, 0.0), v(x * 0.13, y - 0.36, 0.0), (0.040, 0.045), 7, Paint::Flesh, (0.1, 1.0));
        s.tube(&flow(&[(v(x * 0.07, y - 0.80, 0.0), 0.060), (v(x * 0.10, y - 1.05, 0.12), 0.050), (v(x * 0.09, y - 1.22, -0.10), 0.038), (v(x * 0.09, y - 1.30, -0.14), 0.0)], 4), 8, even, glossy(paint));
    }
    s.tube(&flow(&[(v(0.0, y - 0.36, 0.0), 0.10), (v(0.0, y - 0.55, 0.0), 0.120), (v(0.0, y - 0.82, 0.0), 0.095), (v(0.0, y - 0.88, 0.0), 0.0)], 5), 12, even, |_, t, _, n| (if (0.42..0.56).contains(&t) { Paint::Gold } else { paint }, lit(0.1, 1.0, n)));
    s.ball(v(0.0, y - 0.24, 0.03), Vec3::splat(0.115), STILL, 11, Paint::Flesh, (0.1, 1.0));
    s.ball(v(0.0, y - 0.21, -0.01), v(0.120, 0.105, 0.120), STILL, 9, Paint::Walnut, (0.1, 1.0));
    s
}

// --- Models: the ringmaster ----------------------------------------------------------------------

/// How large he is, compared with these.
const LARGE: f32 = 1.12;
const SHOULDERS: f32 = 1.86;
const NECK: f32 = 2.04;

/// From his boots to his collar.
fn ringmaster() -> Shape {
    let mut s = Shape::default();
    for x in [-1.0, 1.0] {
        s.tube(&flow(&[(v(x * 0.22, 0.02, 0.02), 0.0), (v(x * 0.22, 0.02, 0.02), 0.15), (v(x * 0.22, 0.30, 0.0), 0.13), (v(x * 0.21, 0.66, 0.0), 0.17), (v(x * 0.20, 1.02, 0.0), 0.21), (v(x * 0.18, 1.16, 0.0), 0.10)], 5), 14, even, |_, _, p, n| (if p.y < 0.64 { Paint::Boiler } else { Paint::Petal }, lit(0.05, 1.0, n)));
        s.ball(v(x * 0.23, 0.08, 0.16), v(0.135, 0.09, 0.21), STILL, 11, Paint::Boiler, (0.1, 1.0));
        hoop(&mut s, v(x * 0.21, 0.65, 0.0), STILL, 0.172, 0.028, Paint::Gold);
    }
    // A red coat over a belly, open below, with tails.
    s.tube(&flow(&[(v(0.0, 0.98, 0.0), 0.0), (v(0.0, 0.98, 0.0), 0.42), (v(0.0, 1.24, 0.03), 0.52), (v(0.0, 1.52, 0.02), 0.47), (v(0.0, 1.82, 0.0), 0.40), (v(0.0, 1.98, 0.0), 0.22), (v(0.0, 2.06, 0.0), 0.15)], 6), 32, even, |u, _, p, n| {
        // The front is at a quarter of the way round.
        let front = (u - 0.25).abs();
        (if front < 0.075 && p.y < 1.92 { Paint::Petal } else if front < 0.105 { Paint::Gold } else { Paint::Crimson }, lit(0.05, 1.0, n))
    });
    for x in [-1.0, 1.0] {
        for back in [false, true] {
            s.sheet(8, 8, |u, t| {
                let u = if back != (x < 0.0) { 1.0 - u } else { u };
                v(x * (0.06 + 0.40 * u) * (1.0 - 0.25 * t), 1.14 - 0.78 * t, -0.34 - 0.10 * t + 0.16 * u * u + if back { -0.015 } else { 0.0 })
            }, |_, t, _, n| (if t > 0.90 { Paint::Gold } else { Paint::Crimson }, 0.25 + 0.6 * n.z.abs()));
        }
        // Golden shoulders with a fringe.
        s.ball(v(x * 0.44, SHOULDERS + 0.03, 0.0), v(0.17, 0.065, 0.16), Quat::from_rotation_z(-x * 0.25), 12, Paint::Gold, (0.2, 1.0));
        for k in 0..8 {
            let a = (k as f32 - 3.5) * 0.36;
            let from = v(x * (0.46 + 0.12 * a.cos()), SHOULDERS, 0.145 * a.sin());
            s.rod(from, from - Vec3::Y * 0.13, (0.024, 0.018), 5, Paint::Gold, (0.1, 1.0));
        }
        for y in [1.22, 1.42, 1.62] {
            s.ball(v(x * 0.20, y, 0.50 - 0.28 * (y - 1.24).max(0.0)), v(0.036, 0.036, 0.024), STILL, 8, Paint::Gold, (0.3, 1.0));
        }
    }
    // A bow below his chin.
    for x in [-1.0, 1.0] {
        s.ball(v(x * 0.10, 1.97, 0.23), v(0.105, 0.065, 0.045), Quat::from_rotation_z(x * 0.3), 9, Paint::Tar, (0.1, 1.0));
    }
    s.ball(v(0.0, 1.97, 0.25), Vec3::splat(0.045), STILL, 7, Paint::Garnet, (0.3, 1.0));
    s
}
/// His neck is the origin.
fn face() -> Shape {
    let mut s = Shape::default();
    s.sheet(34, 20, |u, t| {
        let p = on_ball(u, t);
        // A long chin.
        v(0.0, 0.30, 0.0) + p * v(0.27 * (1.0 + 0.18 * p.y), if p.y < 0.0 { 0.34 } else { 0.29 }, 0.26)
    }, |_, _, _, n| (Paint::Flesh, lit(0.15, 1.0, n)));
    s.tube(&flow(&[(v(0.0, 0.34, 0.22), 0.045), (v(0.0, 0.27, 0.38), 0.060), (v(0.0, 0.23, 0.36), 0.0)], 4), 9, even, glossy(Paint::Welt));
    for x in [-1.0, 1.0] {
        // A moustache that has never touched anybody's soup.
        s.tube(&flow(&[(v(0.0, 0.185, 0.29), 0.045), (v(x * 0.15, 0.175, 0.30), 0.052), (v(x * 0.32, 0.215, 0.22), 0.036), (v(x * 0.41, 0.335, 0.18), 0.024), (v(x * 0.33, 0.385, 0.19), 0.010)], 6), 9, even, glossy(Paint::Tar));
        s.ball(v(x * 0.105, 0.375, 0.225), v(0.062, 0.058, 0.035), STILL, 10, Paint::Petal, (0.5, 1.0));
        s.ball(v(x * 0.098, 0.370, 0.255), v(0.026, 0.032, 0.014), STILL, 8, Paint::Hollow, (0.0, 0.9));
        s.tube(&flow(&[(v(x * 0.035, 0.435, 0.25), 0.022), (v(x * 0.11, 0.490, 0.235), 0.026), (v(x * 0.20, 0.450, 0.185), 0.008)], 4), 7, even, glossy(Paint::Tar));
        s.ball(v(x * 0.262, 0.31, -0.01), v(0.038, 0.070, 0.050), STILL, 8, Paint::Flesh, (0.1, 0.9));
        s.ball(v(x * 0.17, 0.25, 0.195), v(0.055, 0.045, 0.030), STILL, 8, Paint::Welt, (0.6, 1.0));
        s.ball(v(x * 0.19, 0.36, -0.10), v(0.105, 0.19, 0.17), STILL, 11, Paint::Tar, (0.1, 1.0));
    }
    // Teeth that he likes to show, and a small beard.
    s.ball(v(0.0, 0.115, 0.215), v(0.115, 0.036, 0.040), STILL, 9, Paint::Petal, (0.5, 1.0));
    s.tube(&flow(&[(v(0.0, 0.03, 0.20), 0.050), (v(0.0, -0.05, 0.25), 0.032), (v(0.0, -0.10, 0.31), 0.0)], 4), 8, even, glossy(Paint::Tar));
    hoop(&mut s, v(0.105, 0.375, 0.262), Quat::from_rotation_x(PI / 2.0), 0.075, 0.011, Paint::Gold);
    s
}
/// Its brim is the origin. On his head, and three tiles wide on the board.
fn top_hat() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (0.98, 0.015), (1.02, 0.05), (1.00, 0.09), (0.76, 0.055), (0.68, 0.08), (0.64, 0.50), (0.66, 0.90), (0.72, 1.20), (0.70, 1.26), (0.0, 1.23)], 56, |_, _, p, n| (if (0.10..0.36).contains(&p.y) { Paint::Crimson } else { Paint::Tar }, lit(0.08, 1.0, n)));
    hoop_flat(&mut s, 0.10, 0.690, 0.022);
    hoop_flat(&mut s, 0.36, 0.665, 0.022);
    s.add(&fairground::star(0.20, Paint::Gold), on(0.0, 0.42, 0.68));
    s
}
fn hoop_flat(s: &mut Shape, y: f32, radius: f32, thick: f32) {
    let ring: Vec<(Vec3, f32)> = (0..=48).map(|k| if k == 48 { 0.0 } else { k as f32 * TAU / 48.0 }).map(|a| (polar(a, radius, y), thick)).collect();
    s.tube(&ring, 8, even, glossy(Paint::Gold));
}
/// It hangs down from the origin. The right one holds a cane.
fn sleeve(has_cane: bool) -> Shape {
    let mut s = Shape::default();
    s.tube(&flow(&[(v(0.0, 0.02, 0.0), 0.0), (v(0.0, 0.02, 0.0), 0.135), (v(0.0, -0.32, -0.03), 0.115), (v(0.0, -0.64, 0.06), 0.105), (v(0.0, -0.66, 0.06), 0.0)], 5), 14, even, |_, t, _, n| (if t > 0.84 { Paint::Gold } else { Paint::Crimson }, lit(0.05, 1.0, n)));
    s.ball(v(0.0, -0.76, 0.09), v(0.095, 0.115, 0.095), STILL, 11, Paint::Petal, (0.1, 1.0));
    if has_cane {
        s.rod(v(0.0, -0.74, -0.42), v(0.0, -0.80, 1.18), (0.038, 0.030), 10, Paint::Tar, (0.1, 1.0));
        s.ball(v(0.0, -0.74, -0.44), Vec3::splat(0.075), STILL, 11, Paint::Garnet, (0.3, 1.0));
        s.ball(v(0.0, -0.80, 1.18), Vec3::splat(0.045), STILL, 8, Paint::Gold, (0.3, 1.0));
    }
    s
}

// --- Models: what is thrown ----------------------------------------------------------------------

/// A playing card, upright, as high as one unit.
fn card(look: usize) -> Shape {
    let mut s = Shape::default();
    s.brick(Vec3::ZERO, v(0.34, 0.50, 0.012), 0.010, STILL, Paint::Petal, (0.4, 1.0));
    for z in [-1.0, 1.0] {
        let turn = if z > 0.0 { STILL } else { Quat::from_rotation_y(PI) };
        let at = |x: f32, y: f32| turn * v(x, y, 0.018);
        let paint = if look == 0 { Paint::ToyRed } else { Paint::Tar };
        s.brick(at(0.0, 0.0), v(0.13, 0.13, 0.006), 0.004, turn * Quat::from_rotation_z(PI / 4.0), paint, (0.3, 1.0));
        for k in [-1.0, 1.0] {
            s.brick(at(k * 0.24, k * 0.38), v(0.045, 0.045, 0.006), 0.003, turn * Quat::from_rotation_z(PI / 4.0), paint, (0.3, 1.0));
        }
    }
    s
}
/// In segments, with a fuse. As large as one unit.
fn juggling_ball() -> Shape {
    let mut s = Shape::default();
    s.sheet(36, 18, on_ball, |u, _, p, n| (if p.y > 0.90 { Paint::Iron } else { [Paint::ToyRed, Paint::Petal, Paint::ToyBlue, Paint::Petal][(u * 8.0) as usize % 4] }, lit(0.05, 1.0, n)));
    s.tube(&flow(&[(v(0.0, 0.95, 0.0), 0.12), (v(0.0, 1.15, 0.0), 0.10), (v(0.10, 1.40, 0.0), 0.05), (v(0.26, 1.50, 0.0), 0.04)], 4), 8, even, glossy(Paint::Straw));
    s
}
/// A pie, its cream to the front, which is +z. As large as one unit.
fn pie() -> Shape {
    let mut s = Shape::default();
    let turn = Transform::from_rotation(Quat::from_rotation_x(PI / 2.0));
    spun(&mut s, turn, &[(0.0, -0.36), (0.62, -0.36), (0.94, -0.04), (1.0, -0.04), (0.98, 0.04), (0.0, 0.04)], 26, Paint::Chrome);
    for (r, z, size, count) in [(0.62, 0.10, 0.30, 9), (0.32, 0.24, 0.28, 6), (0.0, 0.40, 0.26, 1)] {
        for k in 0..count {
            let a = k as f32 * TAU / count as f32;
            s.ball(v(a.cos() * r, a.sin() * r, z), Vec3::splat(size), STILL, 8, Paint::Petal, (0.4, 1.0));
        }
    }
    s.ball(v(0.0, 0.0, 0.68), Vec3::splat(0.14), STILL, 8, Paint::Berry, (0.3, 1.0));
    s
}
/// What is left of it in a face. The nose is the origin.
pub fn cream() -> Shape {
    let mut s = Shape::default();
    for (x, y, z, r) in [(0.0, 0.0, 0.0, 0.10), (-0.10, 0.05, -0.03, 0.085), (0.11, 0.04, -0.03, 0.080), (0.03, 0.12, -0.03, 0.075), (-0.07, -0.08, -0.03, 0.075), (0.08, -0.08, -0.03, 0.070), (-0.15, -0.02, -0.07, 0.055), (0.17, -0.02, -0.08, 0.055), (-0.04, 0.17, -0.06, 0.050), (0.02, -0.15, -0.05, 0.050)] {
        s.ball(v(x, y, z), v(r, r, r * 0.62), STILL, 9, Paint::Petal, (0.5, 1.0));
    }
    s.ball(v(0.03, 0.02, 0.07), Vec3::splat(0.028), STILL, 7, Paint::Berry, (0.3, 1.0));
    s
}
/// Light from above, one unit high: bright below, and gone at the top.
fn shaft() -> Shape {
    let mut s = Shape::default();
    for back in [false, true] {
        s.sheet(28, 8, |u, t| polar(if back { 1.0 - u } else { u } * TAU, 0.44 + 0.10 * t, t), |_, t, _, _| (Paint::Mould, 0.42 * (1.0 - t).powi(2)));
    }
    s
}
/// A cone along +z that gets as wide as one unit and as long.
fn beam() -> Shape {
    let mut s = Shape::default();
    for back in [false, true] {
        s.sheet(24, 8, |u, t| {
            let a = if back { 1.0 - u } else { u } * TAU;
            let r = 0.10 + 0.90 * t;
            v(a.cos() * r, a.sin() * r, t)
        }, |_, t, _, _| (Paint::Mould, 0.10 * (1.0 - t * 0.85)));
    }
    s
}

// --- Those who work there ------------------------------------------------------------------------

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
/// Everything about them is too large, but for their hat.
pub fn clown() -> Parts {
    let mut body = Shape::default();
    body.tube(&flow(&[(v(0.0, 0.0, 0.0), 0.0), (v(0.0, 0.02, 0.0), 0.15), (v(0.0, 0.14, 0.02), 0.215), (v(0.0, 0.30, 0.0), 0.150), (v(0.0, 0.36, 0.0), 0.07)], 5), 26, even, |u, _, p, n| (if (u - 0.25).rem_euclid(1.0) < 0.5 { Paint::ToyBlue } else { Paint::ToyYellow }, lit(0.05, 1.0, n) * if p.y < 0.02 { 0.7 } else { 1.0 }));
    for (k, y) in [0.10, 0.20].into_iter().enumerate() {
        body.ball(v(0.0, y, 0.228 - 0.03 * k as f32), v(0.040, 0.040, 0.035), STILL, 9, Paint::ToyRed, (0.2, 1.0));
    }
    // A ruff in folds.
    for (y, r) in [(0.335, 0.185), (0.365, 0.150)] {
        ruffle(&mut body, v(0.0, y, 0.0), r);
    }
    let mut head = Shape::default();
    head.sheet(30, 18, |u, t| v(0.0, 0.15, 0.0) + on_ball(u, t) * v(0.185, 0.185, 0.175), |_, _, _, n| (Paint::Petal, lit(0.15, 1.0, n)));
    head.ball(v(0.0, 0.140, 0.190), Vec3::splat(0.055), STILL, 11, Paint::ToyRed, (0.3, 1.0));
    // A grin from one ear to the other.
    head.tube(&flow(&[(v(-0.125, 0.100, 0.115), 0.010), (v(-0.075, 0.050, 0.158), 0.030), (v(0.0, 0.032, 0.170), 0.036), (v(0.075, 0.050, 0.158), 0.030), (v(0.125, 0.100, 0.115), 0.010)], 5), 9, even, glossy(Paint::ToyRed));
    head.tube(&flow(&[(v(-0.080, 0.058, 0.172), 0.006), (v(0.0, 0.040, 0.194), 0.015), (v(0.080, 0.058, 0.172), 0.006)], 5), 7, even, glossy(Paint::Petal));
    for side in [-1.0, 1.0] {
        head.ball(v(side * 0.075, 0.195, 0.145), v(0.045, 0.068, 0.028), STILL, 10, Paint::ToyBlue, (0.2, 1.0));
        head.ball(v(side * 0.075, 0.192, 0.162), v(0.030, 0.036, 0.020), STILL, 9, Paint::Petal, (0.6, 1.0));
        head.ball(v(side * 0.070, 0.188, 0.178), Vec3::splat(0.013), STILL, 7, Paint::Hollow, (0.0, 0.9));
        for (y, z, r) in [(0.18, -0.02, 0.105), (0.27, -0.03, 0.085), (0.10, -0.05, 0.080), (0.20, -0.12, 0.090)] {
            head.ball(v(side * (0.205 - (y - 0.18_f32).abs() * 0.4 - (z + 0.02_f32).abs() * 0.7), y, z), Vec3::splat(r), STILL, 9, Paint::ToyOrange, (0.1, 1.0));
        }
    }
    head.ball(v(0.0, 0.17, -0.15), v(0.12, 0.11, 0.08), STILL, 9, Paint::ToyOrange, (0.1, 1.0));
    let hat = Transform::from_xyz(0.05, 0.315, 0.01).with_rotation(Quat::from_rotation_z(-0.24));
    spun(&mut head, hat, &[(0.0, 0.0), (0.115, 0.0), (0.115, 0.014), (0.072, 0.020), (0.068, 0.110), (0.0, 0.114)], 20, Paint::ToyGreen);
    let sleeve = |paint: Paint| {
        let mut s = Shape::default();
        s.tube(&flow(&[(Vec3::ZERO, 0.055), (v(0.0, -0.11, 0.01), 0.062), (v(0.0, -0.20, 0.0), 0.072), (v(0.0, -0.21, 0.0), 0.0)], 4), 11, even, glossy(paint));
        s.ball(v(0.0, -0.245, 0.01), v(0.055, 0.060, 0.055), STILL, 9, Paint::Petal, (0.1, 1.0));
        s
    };
    let leg = |paint: Paint| {
        let mut s = Shape::default();
        s.tube(&flow(&[(Vec3::ZERO, 0.080), (v(0.0, -0.13, 0.0), 0.090), (v(0.0, -0.16, 0.0), 0.0)], 4), 11, even, glossy(paint));
        s.ball(v(0.0, -0.185, 0.095), v(0.085, 0.052, 0.180), STILL, 11, Paint::ToyRed, (0.1, 1.0));
        s
    };
    let mut armed = sleeve(Paint::ToyYellow);
    armed.add(&pie(), Transform::from_xyz(0.0, -0.30, 0.02).with_rotation(Quat::from_rotation_x(PI / 2.0)).with_scale(Vec3::splat(0.125)));
    vec![
        (body, Limb::Body, at(0.0, 0.21, 0.0)),
        (head, Limb::Head, at(0.0, 0.58, 0.0)),
        (sleeve(Paint::ToyBlue), Limb::Arm(-1.0), at(-0.165, 0.49, 0.0)),
        (armed, Limb::Arm(1.0), at(0.165, 0.49, 0.0)),
        (leg(Paint::ToyYellow), Limb::Leg(-1.0), at(-0.095, 0.24, 0.0)),
        (leg(Paint::ToyBlue), Limb::Leg(1.0), at(0.095, 0.24, 0.0)),
    ]
}
fn ruffle(s: &mut Shape, at: Vec3, radius: f32) {
    for back in [false, true] {
        s.sheet(72, 4, |u, t| {
            let a = if back { 1.0 - u } else { u } * TAU;
            at + polar(a, radius * (1.0 - 0.62 * t), 0.028 * (a * 14.0).sin() * (1.0 - t) + 0.02 * t + if back { -0.006 } else { 0.0 })
        }, |_, t, _, n| (if t < 0.14 { Paint::ToyRed } else { Paint::Petal }, 0.35 + 0.65 * n.y.abs()));
    }
}
/// A poodle, twisted out of long balloons.
pub fn hound() -> Parts {
    const COAT: Paint = Paint::Porcelain;
    let blown = |s: &mut Shape, from: Vec3, to: Vec3, r: f32| {
        let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize());
        s.ball((from + to) / 2.0, v(r, (to - from).length() / 2.0 + 0.012, r), turn, 12, COAT, (0.1, 1.0));
    };
    let mut body = Shape::default();
    blown(&mut body, v(0.0, 0.0, -0.22), v(0.0, 0.0, 0.20), 0.088);
    let mut head = Shape::default();
    blown(&mut head, v(0.0, 0.0, 0.0), v(0.0, 0.20, 0.03), 0.068);
    blown(&mut head, v(0.0, 0.23, 0.02), v(0.0, 0.20, 0.24), 0.066);
    for side in [-1.0, 1.0] {
        blown(&mut head, v(side * 0.03, 0.24, 0.0), v(side * 0.10, 0.40, -0.07), 0.058);
        head.ball(v(side * 0.040, 0.268, 0.155), Vec3::splat(0.018), STILL, 7, Paint::Hollow, (0.0, 0.9));
    }
    head.ball(v(0.0, 0.20, 0.26), Vec3::splat(0.026), STILL, 8, Paint::Hollow, (0.1, 0.9));
    let mut tail = Shape::default();
    blown(&mut tail, Vec3::ZERO, v(0.0, 0.18, -0.09), 0.036);
    tail.ball(v(0.0, 0.225, -0.115), Vec3::splat(0.068), STILL, 11, COAT, (0.1, 1.0));
    let leg = || {
        let mut s = Shape::default();
        blown(&mut s, Vec3::ZERO, v(0.0, -0.13, 0.0), 0.052);
        blown(&mut s, v(0.0, -0.13, 0.0), v(0.0, -0.26, 0.0), 0.056);
        s
    };
    vec![
        (body, Limb::Body, at(0.0, 0.33, 0.0)),
        (head, Limb::Head, at(0.0, 0.36, 0.20)),
        (tail, Limb::Tail, at(0.0, 0.37, -0.22)),
        (leg(), Limb::Arm(-1.0), at(-0.075, 0.28, 0.17)),
        (leg(), Limb::Arm(1.0), at(0.075, 0.28, 0.17)),
        (leg(), Limb::Leg(-1.0), at(-0.075, 0.28, -0.18)),
        (leg(), Limb::Leg(1.0), at(0.075, 0.28, -0.18)),
    ]
}
/// White, and rather surprised.
pub fn rabbit() -> Parts {
    let mut body = Shape::default();
    body.ball(v(0.0, 0.0, -0.04), v(0.150, 0.145, 0.195), STILL, 15, Paint::Petal, (0.1, 1.0));
    body.ball(v(0.0, 0.05, -0.24), Vec3::splat(0.062), STILL, 9, Paint::Petal, (0.3, 1.0));
    hoop(&mut body, v(0.0, 0.085, 0.125), Quat::from_rotation_x(0.7), 0.088, 0.022, Paint::ToyRed);
    let mut head = Shape::default();
    head.ball(v(0.0, 0.10, 0.05), v(0.118, 0.110, 0.125), STILL, 14, Paint::Petal, (0.1, 1.0));
    head.ball(v(0.0, 0.085, 0.172), v(0.020, 0.015, 0.014), STILL, 7, Paint::Pink, (0.2, 1.0));
    for side in [-1.0, 1.0] {
        head.ball(v(side * 0.072, 0.128, 0.128), v(0.026, 0.032, 0.020), STILL, 8, Paint::Hollow, (0.0, 0.9));
        head.ball(v(side * 0.034, 0.060, 0.155), v(0.034, 0.028, 0.028), STILL, 8, Paint::Petal, (0.3, 1.0));
        head.ball(v(side * 0.055, 0.315, -0.005), v(0.038, 0.140, 0.022), Quat::from_rotation_z(-side * 0.16), 11, Paint::Petal, (0.1, 1.0));
        head.ball(v(side * 0.055, 0.312, 0.012), v(0.022, 0.110, 0.012), Quat::from_rotation_z(-side * 0.16), 9, Paint::Pink, (0.4, 1.0));
    }
    let paw = |long: f32| {
        let mut s = Shape::default();
        s.ball(v(0.0, -0.07, long * 0.4), v(0.046, 0.040, 0.050 + long * 0.5), STILL, 9, Paint::Petal, (0.1, 1.0));
        s
    };
    vec![
        (body, Limb::Body, at(0.0, 0.17, 0.0)),
        (head, Limb::Head, at(0.0, 0.24, 0.13)),
        (paw(0.05), Limb::Arm(-1.0), at(-0.065, 0.11, 0.13)),
        (paw(0.05), Limb::Arm(1.0), at(0.065, 0.11, 0.13)),
        (paw(0.18), Limb::Leg(-1.0), at(-0.105, 0.11, -0.08)),
        (paw(0.18), Limb::Leg(1.0), at(0.105, 0.11, -0.08)),
    ]
}
/// How their parts move.
pub fn pose_showfolk(kind: NpcKind, limb: Limb, home: Transform, d: &Doing) -> Transform {
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    let mut to = home;
    match kind {
        NpcKind::Clown => {
            let step = d.t * 11.0;
            let throws = d.recoil * d.recoil;
            to.rotation = match limb {
                Limb::Body => x(0.10 * d.moving - 0.28 * d.aims + 0.55 * throws - 0.3 * d.hurt) * z(0.14 * d.moving * step.sin()),
                Limb::Head => x(-0.10 * d.aims + 0.3 * throws - 0.3 * d.hurt) * z(0.16 * (d.t * 2.2).sin() * (1.0 - d.aims) - 0.10 * d.moving * step.sin()),
                // The pie goes far back, and then away.
                Limb::Arm(s) if s > 0.0 => x(-0.9 - 0.25 * d.moving * step.sin() - 1.55 * d.aims + 1.3 * throws) * z(0.10 + 0.25 * d.aims),
                Limb::Arm(_) => x(-0.3 + 0.8 * d.moving * step.sin() - 1.2 * d.aims) * z(-0.30 - 0.35 * d.aims),
                Limb::Leg(s) => x(s * 0.75 * d.moving * step.sin()),
                _ => STILL,
            };
            to.translation.y += 0.05 * d.moving * step.sin().abs();
            to.translation += v(0.0, 0.0, -0.10 * d.aims + 0.16 * throws) * if matches!(limb, Limb::Leg(_)) { 0.0 } else { 1.0 };
        }
        NpcKind::Hound => {
            // It swells before it bursts, and cannot keep its feet still.
            let step = d.t * if d.aims > 0.0 { 34.0 } else { 19.0 };
            let run = d.moving.max(d.aims);
            to.rotation = match limb {
                Limb::Arm(s) => x(s * 0.75 * run * step.sin()),
                Limb::Leg(s) => x(-s * 0.75 * run * step.sin()),
                Limb::Head => x(0.10 * run * step.cos() - 0.35 * d.aims) * y(0.25 * (d.t * 1.9).sin() * (1.0 - d.aims)),
                Limb::Tail => y(0.7 * (d.t * 15.0).sin()),
                _ => z(0.05 * run * step.sin()),
            };
            let swells = 1.0 + 0.32 * d.aims + 0.05 * d.aims * (d.t * 50.0).sin();
            to.translation = to.translation * swells + Vec3::Y * 0.05 * run * step.sin().abs();
            to.scale = Vec3::splat(swells);
        }
        _ => {
            let hop = (d.t * 9.0).sin().max(0.0) * d.moving;
            to.rotation = match limb {
                Limb::Body => x(-0.30 * hop),
                Limb::Head => x(-0.10 * hop + 0.05 * (d.t * 13.0).sin() * (1.0 - d.moving)) * y(0.4 * (d.t * 1.3).sin() * (1.0 - d.moving)),
                Limb::Leg(_) => x(1.0 * hop),
                Limb::Arm(_) => x(-0.8 * hop),
                _ => STILL,
            };
            to.translation.y += 0.26 * hop;
        }
    }
    to
}

// --- What there is to take, and to wear ----------------------------------------------------------

/// The relic of the carnival, along −y as all of them, with a star that glows.
pub fn wand() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.17, 0.05), v(0.0, -0.34, 0.05), (0.024, 0.018), 12, Paint::Tar, (0.1, 1.0));
    s.rod(v(0.0, 0.17, 0.05), v(0.0, 0.08, 0.05), (0.029, 0.029), 12, Paint::Petal, (0.2, 1.0));
    s.rod(v(0.0, -0.28, 0.05), v(0.0, -0.36, 0.05), (0.027, 0.025), 12, Paint::Petal, (0.2, 1.0));
    for y in [0.075, -0.275] {
        hoop(&mut s, v(0.0, y, 0.05), STILL, 0.027, 0.009, Paint::Gold);
    }
    s
}
pub fn wand_light() -> Shape {
    let mut s = Shape::default();
    s.add(&fairground::star(0.115, Paint::Mould), Transform::from_xyz(0.0, -0.45, 0.05).with_rotation(Quat::from_rotation_x(PI)));
    s
}
/// Curls in the colour of whoever wears them, on a head as in [`super::depths::diving_helmet`].
pub fn wig() -> Shape {
    let mut s = Shape::default();
    let middle = v(0.0, 0.145, 0.0);
    let mut put = |a: f32, up: f32, out: f32, r: f32| {
        let at = middle + v(a.cos() * up.cos(), up.sin(), a.sin() * up.cos()) * out;
        s.ball(at, v(r, r * 0.95, r), STILL, 9, Paint::Canvas, (0.25, 1.0));
    };
    // Most of them are above the ears, and none is in front of the face.
    for (up, out, r, count) in [(-0.35, 0.235, 0.080, 12), (0.10, 0.262, 0.100, 14), (0.55, 0.262, 0.095, 13), (0.98, 0.248, 0.085, 9), (1.40, 0.240, 0.075, 4)] {
        for k in 0..count {
            let a = (k as f32 + 0.5 * (up * 10.0_f32).sin()) * TAU / count as f32;
            if a.sin() > if up > 0.8 { 2.0 } else if up > 0.4 { 0.72 } else { 0.32 } {
                continue;
            }
            put(a, up, out, r);
        }
    }
    s
}
/// A nose, and a ruff.
pub fn clown_face() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, 0.140, 0.205), Vec3::splat(0.058), STILL, 12, Paint::ToyRed, (0.3, 1.0));
    s.ball(v(-0.018, 0.162, 0.252), Vec3::splat(0.012), STILL, 6, Paint::Petal, (0.9, 1.0));
    ruffle(&mut s, v(0.0, -0.045, 0.0), 0.262);
    ruffle(&mut s, v(0.0, -0.015, 0.0), 0.215);
    s
}

// --- Showing them --------------------------------------------------------------------------------

const COLOURS: [Vec3; 5] = [Vec3::new(1.0, 0.16, 0.12), Vec3::new(1.0, 0.72, 0.10), Vec3::new(0.20, 0.55, 1.0), Vec3::new(0.25, 0.90, 0.30), Vec3::new(0.80, 0.30, 1.0)];
const CABINS: usize = 10;

pub struct Looks {
    ducks: [Handle<Mesh>; 3],
    bed: [Handle<Mesh>; 2],
    slats: [Handle<Mesh>; 2],
    /// One of them alone, with an arrow or without.
    slat: [[Handle<Mesh>; 2]; 2],
    wheel: Handle<Mesh>,
    wheel_bulbs: [Handle<Mesh>; 2],
    cabins: [Handle<Mesh>; 5],
    cars: [Handle<Mesh>; 2],
    acrobats: [Handle<Mesh>; 2],
    /// From his boots to his collar, his head, his hat, and his arms.
    ringmaster: [Handle<Mesh>; 5],
    star: Handle<Mesh>,
    shaft: Handle<Mesh>,
    beam: Handle<Mesh>,
    hoop: Handle<Mesh>,
    cards: [Handle<Mesh>; 2],
    ball: Handle<Mesh>,
    ray: Handle<Mesh>,
    pub pie: Handle<Mesh>,
    pub cream: Handle<Mesh>,
    pub wig: Handle<Mesh>,
    pub face: Handle<Mesh>,
    lamps: [Metal; 2],
    off: Metal,
    gold: Metal,
    green: Metal,
    red: Metal,
    fire: Metal,
    magic: Metal,
    air: Metal,
}
impl Looks {
    /// `air` is a light that only adds to what is behind it.
    pub fn new(mesh: &mut impl FnMut(Shape) -> Handle<Mesh>, glow: &mut impl FnMut([f32; 3], f32, f32) -> Metal, air: Metal) -> Self {
        let (mut ring, mut line) = (Shape::default(), Shape::default());
        hoop_of(&mut ring, Vec3::ZERO, HOOP, 0.062, Paint::Mould, 32);
        line.rod(Vec3::ZERO, Vec3::Z, (1.0, 1.0), 7, Paint::Mould, (1.0, 1.0));
        Looks {
            ducks: [DuckKind::Tin, DuckKind::Gold, DuckKind::Black].map(|k| mesh(duck(k))),
            bed: [false, true].map(|k| mesh(bed(k))),
            slats: [false, true].map(|k| mesh(slats(k))),
            slat: [false, true].map(|k| [true, false].map(|has_arrow| mesh(one_slat(k, has_arrow)))),
            wheel: mesh(wheel()),
            wheel_bulbs: [0, 1].map(|k| mesh(wheel_bulbs(k))),
            cabins: [Paint::ToyRed, Paint::ToyYellow, Paint::ToyBlue, Paint::ToyGreen, Paint::ToyPurple].map(|p| mesh(cabin(p))),
            cars: [true, false].map(|k| mesh(car(k))),
            acrobats: [Paint::ToyRed, Paint::ToyBlue].map(|p| mesh(acrobat(p))),
            ringmaster: [ringmaster(), face(), top_hat(), sleeve(false), sleeve(true)].map(&mut *mesh),
            star: mesh(fairground::star(0.46, Paint::Mould)),
            shaft: mesh(shaft()),
            beam: mesh(beam()),
            hoop: mesh(ring),
            cards: [0, 1].map(|k| mesh(card(k))),
            ball: mesh(juggling_ball()),
            ray: mesh(line),
            pie: mesh(pie()),
            cream: mesh(cream()),
            wig: mesh(wig()),
            face: mesh(clown_face()),
            lamps: [glow([1.0, 0.72, 0.30], 0.9, 900.0), glow([1.0, 0.25, 0.35], 0.9, 900.0)],
            off: glow([0.32, 0.20, 0.12], 0.8, 30.0),
            gold: glow([1.0, 0.74, 0.16], 0.9, 900.0),
            green: glow([0.18, 1.0, 0.30], 0.8, 700.0),
            red: glow([1.0, 0.16, 0.12], 0.8, 700.0),
            fire: glow([1.0, 0.42, 0.08], 1.0, 2_600.0),
            magic: glow([0.90, 0.55, 1.0], 1.0, 5_000.0),
            air,
        }
    }
}

/// How large the hoops are that roll across the ring.
const HOOP: f32 = 0.66;

#[derive(Component)]
pub struct Showy;

struct Master {
    parts: [Entity; 5],
    yaw: f32,
    hurt: f32,
    seen: i64,
    trick: Trick,
    gone: bool,
}
#[derive(Default)]
struct Rides {
    wheel: Vec<Entity>,
    cabins: Vec<Entity>,
    cars: Vec<Entity>,
    /// Where on the track they are, from 0 to 1.
    along: f32,
    acrobats: Vec<Entity>,
    beams: Vec<Entity>,
}

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    stage: Option<u8>,
    ducks: HashMap<u32, Entity>,
    fallen: Vec<u32>,
    belts: Vec<Slat>,
    gone: f32,
    rides: Rides,
    seats: HashMap<Pos, [Entity; 2]>,
    judged: i64,
    hats: Vec<Entity>,
    master: Option<Master>,
    strikes: HashMap<u32, Vec<Entity>>,
    landed: Vec<u32>,
    spells: HashMap<(i64, Pos), Entity>,
    next_rocket: f32,
}

type Places<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut MeshMaterial3d<StandardMaterial>), With<Showy>>;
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
        self.commands.spawn((Showy, solid(mesh(&kit.ideas.perils.showfolk), &kit.ideas.painted, place), ChildOf(self.root))).id()
    }
    fn put_light(&mut self, mesh: impl Fn(&Looks) -> &Handle<Mesh>, metal: impl Fn(&Looks) -> &Metal, place: Transform) -> Entity {
        let looks = &self.kit.ideas.perils.showfolk;
        self.commands.spawn((Showy, solid(mesh(looks), metal(looks), place), NotShadowCaster, ChildOf(self.root))).id()
    }
    fn set(&mut self, entity: Entity, to: Transform) {
        if let Ok((mut place, _)) = self.places.get_mut(entity) {
            *place = to;
        }
    }
    fn tint(&mut self, entity: Entity, metal: &Metal) {
        if let Ok((_, mut material)) = self.places.get_mut(entity) && material.0 != *metal {
            material.0 = metal.clone();
        }
    }
    fn chance(&mut self, per_second: f32) -> bool {
        self.fx.chance.unit() < self.stage.dt * per_second
    }
    fn confetti(&mut self, at: Vec3, count: usize, force: f32) {
        for k in 0..count {
            let away = self.fx.chance.direction() * v(1.0, 0.5, 1.0);
            let up = self.fx.chance.range(1.5, 4.5);
            let colour = COLOURS[(k + (self.fx.chance.unit() * 5.0) as usize) % 5];
            self.fx.dust(at + away * 0.3, (away * 3.0 + Vec3::Y * up) * force, 0.07, 1.6, 0.95, colour);
            if k % 2 == 0 {
                self.fx.spark(at + away * 0.2, (away * 3.8 + Vec3::Y * up) * force, 0.9, 0.032, colour * 7.0);
            }
        }
    }
}

pub fn follow(commands: Commands, mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, round: Res<Round>, kit: Res<Kit>, mut known: Local<Known>, places: Places) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let (level, part) = rules.place();
    let is_new = known.root != Some(root) || known.stage != Some(part);
    if is_new {
        *known = Known { root: Some(root), stage: Some(part), next_rocket: 2.0, ..default() };
    }
    let known = &mut *known;
    let mut show = Show { commands, stage: &mut stage, fx: &mut fx, kit: &kit, root, places };
    // A wand gets around.
    enchant(&mut show, rules, known);
    if level != Level::CarnivalCoop {
        return;
    }
    if is_new {
        lay_belts(&mut show, rules, known);
    }
    run_belts(&mut show, rules, known);
    ride(&mut show, rules, part, known);
    march(&mut show, rules, known);
    seat(&mut show, rules, known);
    strike(&mut show, rules, known);
    if let Some(act) = rules.show() {
        shuffle(&mut show, rules, act, known);
        perform(&mut show, rules, act, known);
    }
}

// --- Belts ---------------------------------------------------------------------------------------

/// Something that moves on a tile of a belt.
struct Slat {
    entity: Entity,
    pos: Pos,
    turn: Quat,
    /// Where on the tile it is at first, and whether the belt begins or ends there. All others move together.
    alone: Option<(f32, [bool; 2])>,
}

fn lay_belts(show: &mut Show, rules: &Rules, known: &mut Known) {
    let look = usize::from(rules.party().is_some());
    let way_at = |p: Pos| rules.square(p).and_then(|s| s.belt);
    for (pos, way) in rules.squares().filter_map(|(p, s)| Some((p, s.belt?))) {
        let turn = Quat::from_rotation_y(turn_to(way) - PI / 2.0);
        let place = Transform::from_translation(show.stage.middle(pos)).with_rotation(turn);
        show.put(|l| &l.bed[look], place);
        let ends = [pos + way.opposite(), pos + way].map(|p| way_at(p) != Some(way));
        if ends == [false, false] {
            known.belts.push(Slat { entity: show.put(|l| &l.slats[look], place), pos, turn, alone: None });
            continue;
        }
        // Where it turns or ends, each slat is on its own, so that none of them sticks out.
        for k in 0..4 {
            let entity = show.put(|l| &l.slat[look][k % 2], place);
            known.belts.push(Slat { entity, pos, turn, alone: Some((0.125 + 0.25 * k as f32, ends)) });
        }
    }
}
fn run_belts(show: &mut Show, rules: &Rules, known: &mut Known) {
    let Some(first) = known.belts.first() else { return };
    if rules.belt(first.pos).is_none() || rules.now == 0 {
        return;
    }
    known.gone = (known.gone + show.stage.dt * 1000.0 / BELT_MS as f32).fract();
    for slat in &known.belts {
        let (along, size) = match slat.alone {
            None => (known.gone % 0.5, 1.0),
            Some((from, [is_first, is_last])) => {
                let share = (from + known.gone).fract();
                // It comes up from below at the beginning, and goes down there again at the end.
                let room = if is_first { share } else { 1.0 }.min(if is_last { 1.0 - share } else { 1.0 });
                (share - 0.5, (room / 0.15).min(1.0))
            }
        };
        let place = Transform::from_translation(show.stage.middle(slat.pos) + slat.turn * v(along, 0.0, 0.0)).with_rotation(slat.turn);
        show.set(slat.entity, place.with_scale(v(size, 1.0, 1.0)));
    }
}

// --- Rides ---------------------------------------------------------------------------------------

/// How deep the ground behind the board lies, by stage.
const DEEP: [f32; 2] = [0.0, 1.1];

fn ride(show: &mut Show, rules: &Rules, stage: u8, known: &mut Known) {
    let k = usize::from(stage);
    let clock = show.stage.clock;
    if k >= DEEP.len() {
        swing(show, known);
        return;
    }
    let [wheel, coaster] = if rules.level.is_arena() { fairground::rides(rules.width, rules.height) } else { [WHEEL[k], COASTER[k]] };
    let rides = &mut known.rides;
    if rides.wheel.is_empty() {
        rides.wheel = vec![show.put(|l| &l.wheel, NOWHERE), show.put_light(|l| &l.wheel_bulbs[0], |l| &l.lamps[0], NOWHERE), show.put_light(|l| &l.wheel_bulbs[1], |l| &l.lamps[1], NOWHERE)];
        rides.cabins = (0..CABINS).map(|i| show.put(move |l| &l.cabins[i % 5], NOWHERE)).collect();
        rides.cars = (0..4).map(|i| show.put(move |l| &l.cars[usize::from(i > 0)], NOWHERE)).collect();
    }
    let hub = show.stage.place(wheel) + Vec3::Y * (HUB - DEEP[k]);
    let turned = clock * 0.16;
    for (i, e) in rides.wheel.iter().enumerate() {
        show.set(*e, Transform::from_translation(hub).with_rotation(Quat::from_rotation_z(-turned)));
        if i > 0 {
            // Its lights take turns.
            let looks = &show.kit.ideas.perils.showfolk;
            let is_on = (clock * 1.6) as usize % 4 == 3 || (clock * 1.6) as usize % 2 == i - 1;
            show.tint(*e, if is_on { &looks.lamps[i - 1] } else { &looks.off });
        }
    }
    for (i, e) in rides.cabins.iter().enumerate() {
        let a = i as f32 * TAU / CABINS as f32 - turned;
        let place = hub + v(a.cos(), a.sin(), 0.0) * RIM;
        show.set(*e, Transform::from_translation(place).with_rotation(Quat::from_rotation_z(0.10 * (clock * 1.3 + i as f32).sin())));
    }
    show.stage.shine_little(hub + v(0.0, 0.5, 2.2), v(1.0, 0.62, 0.36), 16_000.0, 5.0);
    // Slow uphill, and fast on the way down.
    let base = show.stage.place(coaster) - Vec3::Y * DEEP[k];
    let high = fairground::track(rides.along).y;
    let speed = (2.0 * 5.0 * (3.05 - high).max(0.06)).sqrt();
    let step = 0.002;
    let long = (fairground::track(rides.along + step) - fairground::track(rides.along)).length() / step;
    rides.along = (rides.along + show.stage.dt * speed / long.max(1.0)).fract();
    for (i, e) in rides.cars.iter().enumerate() {
        let t = rides.along - i as f32 * 0.62 / long.max(1.0);
        let (at, ahead) = (fairground::track(t), fairground::track(t + 0.004) - fairground::track(t - 0.004));
        show.set(*e, Transform::from_translation(base + at + Vec3::Y * 0.03).looking_to(-ahead.normalize(), Vec3::Y));
    }
    known.next_rocket -= show.stage.dt;
    if known.next_rocket < 0.0 {
        known.next_rocket = show.fx.chance.range(1.6, 5.0);
        let half = show.stage.half();
        let at = v(show.fx.chance.range(-half.x, half.x), show.fx.chance.range(2.0, 4.4) - DEEP[k], -half.y - show.fx.chance.range(5.0, 7.5));
        let colour = COLOURS[(show.fx.chance.unit() * 5.0) as usize % 5];
        for _ in 0..70 {
            let away = show.fx.chance.direction();
            show.fx.spark(at + away * 0.2, away * 4.2 + Vec3::Y * 1.2, 1.3, 0.045, colour * 26.0);
        }
        show.stage.shine_first(at + v(0.0, 0.0, 1.5), colour, 160_000.0, 9.0);
    }
}
/// Two on a trapeze, lights that look for something, and cameras.
fn swing(show: &mut Show, known: &mut Known) {
    let clock = show.stage.clock;
    let rides = &mut known.rides;
    if rides.acrobats.is_empty() {
        rides.acrobats = (0..2).map(|i| show.put(move |l| &l.acrobats[i], NOWHERE)).collect();
        rides.beams = (0..2).map(|_| show.put_light(|l| &l.beam, |l| &l.air, NOWHERE)).collect();
    }
    let from = show.stage.place(vec2(TRAPEZE.x, TRAPEZE.z)) + Vec3::Y * TRAPEZE.y;
    for (i, e) in rides.acrobats.iter().enumerate() {
        let side = [-1.0, 1.0][i];
        let a = 0.62 * (clock * 1.9).sin() * side;
        show.set(*e, Transform::from_translation(from + v(side * 3.3, 0.0, 0.3)).with_rotation(Quat::from_rotation_z(a) * Quat::from_rotation_y(-side * 0.5)));
    }
    for (i, e) in rides.beams.iter().enumerate() {
        let side = [-1.0, 1.0][i];
        let lamp = show.stage.place(vec2(TRAPEZE.x + side * 10.4, 17.2)) + Vec3::Y * 3.5;
        let aim = v(side * 3.0 + 5.5 * (clock * 0.37 + i as f32 * 2.0).sin(), 0.0, 3.6 * (clock * 0.53 + i as f32).cos());
        let way = aim - lamp;
        show.set(*e, Transform::from_translation(lamp).with_rotation(Quat::from_rotation_arc(Vec3::Z, way.normalize())).with_scale(v(1.35, 1.35, way.length())));
        show.stage.shine_little(aim + Vec3::Y * 1.3, v(1.0, 0.92, 0.74), 26_000.0, 3.4);
    }
    if show.chance(2.2) {
        let c = &mut show.fx.chance;
        let who = fairground::somebody(c.unit(), c.unit(), c.unit());
        let at = show.stage.place(vec2(who.x, who.z)) + Vec3::Y * who.y;
        show.fx.spark(at + v(0.0, 0.1, 0.2), Vec3::ZERO, 0.14, 0.26, v(60.0, 62.0, 70.0));
        show.stage.shine_little(at + v(0.0, 0.3, 0.6), v(0.9, 0.95, 1.0), 50_000.0, 3.0);
    }
}

// --- The gallery ---------------------------------------------------------------------------------

fn march(show: &mut Show, rules: &Rules, known: &mut Known) {
    let Some(gallery) = rules.gallery() else { return };
    let gone: Vec<u32> = known.ducks.keys().filter(|id| !gallery.ducks.iter().any(|d| d.id == **id)).copied().collect();
    for id in gone {
        let entity = known.ducks.remove(&id).expect("it was there");
        show.commands.entity(entity).despawn();
        known.fallen.retain(|f| *f != id);
    }
    for d in &gallery.ducks {
        let entity = *known.ducks.entry(d.id).or_insert_with(|| show.put(|l| &l.ducks[d.kind as usize], NOWHERE));
        let place = duck_place(show, rules, d);
        show.set(entity, place);
        let middle = place.translation + Vec3::Y * 0.6;
        let is_hit = d.hit_at.is_some();
        if is_hit && !known.fallen.contains(&d.id) {
            known.fallen.push(d.id);
            let colour = if d.kind == DuckKind::Gold { v(34.0, 24.0, 5.0) } else { v(26.0, 18.0, 8.0) };
            show.fx.burst(middle, 26, 4.4, colour);
            show.confetti(middle, if d.kind == DuckKind::Gold { 40 } else { 10 }, 0.9);
        }
        match d.kind {
            DuckKind::Gold if !is_hit => {
                if show.chance(9.0) {
                    let off = show.fx.chance.direction() * v(0.4, 0.4, 0.2);
                    show.fx.spark(middle + off, Vec3::Y * 0.4, 0.6, 0.028, v(30.0, 22.0, 6.0));
                }
                show.stage.shine_little(middle + v(0.0, 0.5, 0.7), v(1.0, 0.78, 0.30), 7_000.0, 2.0);
            }
            DuckKind::Black if !is_hit => {
                let side = if d.lane.dir == Dir::Left { -1.0 } else { 1.0 };
                show.fx.fuse(place.translation + v(side * 0.03, 1.06, 0.0), show.stage.dt);
            }
            _ => {}
        }
    }
}
/// It climbs out of the canal or dives into it at that end of a belt, and is behind a curtain at the other.
fn duck_place(show: &Show, rules: &Rules, d: &Duck) -> Transform {
    let (pos, offset) = d.place(rules.now);
    let tile = TILE as f32;
    let on_board = show.stage.place(vec2(pos.x as f32 + offset.x as f32 / tile, pos.y as f32 + offset.y as f32 / tile));
    let (along, last) = (d.along(rules.now), (d.lane.length - 1) as f32);
    let turn = Quat::from_rotation_y(turn_to(d.lane.dir) - PI / 2.0);
    let ahead = heading(d.lane.dir);
    let fallen = d.hit_at.map_or(0.0, |t| (rules.now - t) as f32 / FALLEN_MS as f32).clamp(0.0, 1.0);
    let (starts, ends) = (1.0 - smooth(along / 0.8), smooth((along - last + 0.8) / 0.8));
    let is_wet = |near: bool| if (d.lane.dir == Dir::Right) == near { 0.0 } else { 1.0 };
    let sinks = 1.15 * (starts * is_wet(true) + ends * is_wet(false));
    let at = on_board + ahead * (ends * 0.9 - starts * 0.9) - Vec3::Y * (sinks - 0.03) + Vec3::Y * 0.3 * (PI * ends).sin() * is_wet(false);
    let waddles = 0.07 * (along * 7.0).sin();
    let down = 1.0 - (1.0 - fallen).powi(3);
    let back = if d.lane.dir == Dir::Left { 1.0 } else { -1.0 };
    let tips = Quat::from_rotation_x(back * 1.45 * down) * Quat::from_rotation_z(waddles - 0.9 * ends * is_wet(false));
    Transform::from_translation(at).with_rotation(turn * tips).with_scale(Vec3::splat(1.10 * (1.0 - smooth((fallen - 0.75) / 0.25))))
}

// --- Seats ---------------------------------------------------------------------------------------

fn seat(show: &mut Show, rules: &Rules, known: &mut Known) {
    let Some(party) = rules.party() else { return };
    let clock = show.stage.clock;
    let gone: Vec<Pos> = known.seats.keys().filter(|p| !party.seats.iter().any(|s| s.pos == **p)).copied().collect();
    let was_good = party.last.is_some_and(|(is_good, _)| is_good);
    for pos in gone {
        let both = known.seats.remove(&pos).expect("it was there");
        both.into_iter().for_each(|e| show.commands.entity(e).despawn());
        let at = show.stage.middle(pos) + Vec3::Y * 0.4;
        if was_good { show.confetti(at, 26, 1.1) } else { (0..9).for_each(|_| { let away = show.fx.chance.direction(); show.fx.puff(at, away * 1.2, 0.16, 0.8, 0.5) }) }
    }
    if let Some((is_good, at)) = party.last && known.judged != at {
        known.judged = at;
        show.stage.thump(if is_good { 0.2 } else { 0.7 });
    }
    let left = (party.until - rules.now) as f32 / 1000.0;
    for s in &party.seats {
        let both = *known.seats.entry(s.pos).or_insert_with(|| [show.put_light(|l| &l.star, |l| &l.gold, NOWHERE), show.put_light(|l| &l.shaft, |l| &l.air, NOWHERE)]);
        let at = show.stage.middle(s.pos);
        let since = (rules.now - party.since) as f32 / 1000.0;
        let grows = smooth(since / 0.35);
        // The less time there is, the faster it beats.
        let beats = 1.0 + 0.10 * (clock * if left < 1.6 { 22.0 } else { 8.0 }).sin();
        let flat = Quat::from_rotation_y(clock * 1.2) * Quat::from_rotation_x(-PI / 2.0);
        show.set(both[0], Transform::from_translation(at + Vec3::Y * 0.075).with_rotation(flat).with_scale(Vec3::splat(1.06 * grows * beats)));
        show.set(both[1], Transform::from_translation(at + Vec3::Y * 0.02).with_scale(v(grows, 2.6 * grows, grows)));
        let looks = &show.kit.ideas.perils.showfolk;
        let (metal, colour) = match s.taken {
            None => (&looks.gold, v(1.0, 0.78, 0.30)),
            Some(Sitter::Player(_)) => (&looks.green, v(0.30, 1.0, 0.40)),
            Some(Sitter::Clown) => (&looks.red, v(1.0, 0.25, 0.20)),
        };
        show.tint(both[0], metal);
        show.stage.shine_little(at + Vec3::Y * 1.0, colour, 22_000.0 * grows, 2.6);
        if show.chance(8.0) {
            let off = polar(show.fx.chance.range(0.0, TAU), 0.42, 0.1);
            show.fx.spark(at + off, Vec3::Y * 1.6, 0.9, 0.024, colour * 18.0);
        }
    }
}

// --- What is thrown ------------------------------------------------------------------------------

fn strike(show: &mut Show, rules: &Rules, known: &mut Known) {
    let gone: Vec<u32> = known.strikes.keys().filter(|id| !rules.strikes.iter().any(|s| s.id == **id)).copied().collect();
    for id in gone {
        known.strikes.remove(&id).expect("it was there").into_iter().for_each(|e| show.commands.entity(e).despawn());
    }
    known.landed.retain(|id| rules.strikes.iter().any(|s| s.id == *id));
    for s in &rules.strikes {
        match s.kind {
            StrikeKind::Hoop => roll(show, rules, s, known),
            StrikeKind::Cards => deal(show, rules, s, known),
            StrikeKind::Juggled => drop(show, rules, s, known),
            _ => {}
        }
    }
}
/// How many tiles from the first one a wave has come, and how many there are.
fn wave(rules: &Rules, s: &Strike) -> (f32, f32, Pos) {
    let (from, to) = (s.area.from, s.area.to);
    let first = match s.way { Dir::Right => from, Dir::Left => Pos::new(to.x, from.y), Dir::Up => from, Dir::Down => Pos::new(from.x, to.y) };
    let long = if matches!(s.way, Dir::Left | Dir::Right) { to.x - from.x } else { to.y - from.y };
    ((rules.now - s.hits_at(first)) as f32 / s.kind.pace().max(1) as f32, long as f32, first)
}
fn roll(show: &mut Show, rules: &Rules, s: &Strike, known: &mut Known) {
    let (gone, long, first) = wave(rules, s);
    let entity = known.strikes.entry(s.id).or_insert_with(|| vec![show.put_light(|l| &l.hoop, |l| &l.fire, NOWHERE)])[0];
    let warns = StrikeKind::Hoop.warns() as f32 / 1000.0;
    let since = (rules.now - s.since) as f32 / 1000.0;
    // Until then it is held outside, and somebody sets fire to it.
    let along = if gone < 0.0 { -1.9 - 0.3 * smooth(since / warns) + 1.9 * smooth(1.0 + gone / 4.0) } else { gone };
    let ahead = heading(s.way);
    let bounce = if gone > 0.0 { 0.18 * (gone * 1.9).sin().abs() } else { 0.0 };
    let middle = show.stage.middle(first) + ahead * along + Vec3::Y * (HOOP + 0.07 + bounce);
    let size = smooth(since / 0.4) * (1.0 - smooth((gone - long - 1.2) / 1.0));
    let turn = Quat::from_rotation_y(turn_to(s.way) - PI / 2.0);
    show.set(entity, Transform::from_translation(middle).with_rotation(turn * Quat::from_rotation_z(-along / HOOP)).with_scale(Vec3::splat(size)));
    if size < 0.05 {
        return;
    }
    for k in 0..7 {
        let a = k as f32 * TAU / 7.0 - along / HOOP;
        let at = middle + turn * v(a.cos(), a.sin(), 0.0) * HOOP * size;
        show.fx.flame(at, Vec3::Y * 1.2 - ahead * if gone > 0.0 { 2.6 } else { 0.0 }, 0.15 * size, show.stage.dt);
    }
    if show.chance(24.0) {
        let off = show.fx.chance.direction() * HOOP;
        show.fx.spark(middle + off, Vec3::Y * 1.5 - ahead * 2.0, 0.7, 0.024, v(28.0, 12.0, 2.0));
    }
    show.stage.shine(middle + Vec3::Y * 0.6, v(1.0, 0.50, 0.16), 34_000.0 * size);
}
fn deal(show: &mut Show, rules: &Rules, s: &Strike, known: &mut Known) {
    let (gone, long, first) = wave(rules, s);
    let hand = known.strikes.entry(s.id).or_insert_with(|| (0..6).map(|k| show.put(move |l| &l.cards[k % 2], NOWHERE)).collect()).clone();
    let (ahead, turn) = (heading(s.way), Quat::from_rotation_y(turn_to(s.way)));
    let across = turn * Vec3::X;
    let is_flat = matches!(s.way, Dir::Left | Dir::Right);
    let middle = show.stage.middle(first) + if is_flat { -Vec3::Z } else { Vec3::X };
    let since = (rules.now - s.since) as f32 / 1000.0;
    for (k, e) in hand.into_iter().enumerate() {
        let lane = (k % 3) as f32 - 1.0;
        let late = 0.7 * (k / 3) as f32;
        let place = if gone < 0.0 {
            // A fan in front of him.
            let a = (k as f32 - 2.5) * 0.30;
            Transform::from_translation(middle - ahead * 0.7 + across * a.sin() * 0.75 + Vec3::Y * (0.9 + 0.35 * a.cos())).with_rotation(turn * Quat::from_rotation_z(-a)).with_scale(Vec3::splat(0.62 * smooth(since * 3.0)))
        } else {
            let along = gone - late;
            let is_there = along > -0.5 && along < long + 0.8;
            let spin = Quat::from_rotation_y(gone * 2.4 + k as f32) * Quat::from_rotation_x(PI / 2.0 - 0.25);
            Transform::from_translation(middle + ahead * along + across * lane + Vec3::Y * (0.52 + 0.08 * (k as f32 * 2.0).sin())).with_rotation(spin).with_scale(Vec3::splat(if is_there { 0.74 } else { 0.0 }))
        };
        show.set(e, place);
        if gone > 0.0 && gone < long && show.chance(16.0) {
            show.fx.spark(place.translation, -ahead * 0.6, 0.35, 0.022, v(26.0, 22.0, 16.0));
        }
    }
}
fn drop(show: &mut Show, rules: &Rules, s: &Strike, known: &mut Known) {
    let entity = known.strikes.entry(s.id).or_insert_with(|| vec![show.put(|l| &l.ball, NOWHERE)])[0];
    let left = (s.at - rules.now) as f32 / 1000.0;
    let warns = StrikeKind::Juggled.warns() as f32 / 1000.0;
    let middle = show.stage.middle(s.area.from);
    if left <= 0.0 {
        show.set(entity, NOWHERE);
        if !known.landed.contains(&s.id) {
            known.landed.push(s.id);
            show.confetti(middle + Vec3::Y * 0.4, 12, 1.0);
        }
        return;
    }
    // Up from where he is, in a high arc.
    let t = 1.0 - left / warns;
    let from = rules.show().map_or(middle, |a| show.stage.middle(a.pos) + Vec3::Y * 1.5);
    let at = from.lerp(middle + Vec3::Y * 0.3, t) + Vec3::Y * 5.2 * (PI * t).sin();
    let size = 0.33 * smooth(t / 0.12);
    show.set(entity, Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::XYZ, t * 11.0, t * 4.0, 0.0)).with_scale(Vec3::splat(size)));
    show.fx.fuse(at + Vec3::Y * 0.42, show.stage.dt);
}

// --- The magic wand ------------------------------------------------------------------------------

fn enchant(show: &mut Show, rules: &Rules, known: &mut Known) {
    let key = |s: &boomboom_rules::Spell| (s.since, s.from);
    let gone: Vec<(i64, Pos)> = known.spells.keys().filter(|k| !rules.spells.iter().any(|s| key(s) == **k)).copied().collect();
    for k in gone {
        let entity = known.spells.remove(&k).expect("it was there");
        show.commands.entity(entity).despawn();
    }
    for s in &rules.spells {
        let (from, to) = (show.stage.middle(s.from) + Vec3::Y * 0.5, show.stage.middle(s.to) + Vec3::Y * 0.45);
        let is_new = !known.spells.contains_key(&key(s));
        let entity = *known.spells.entry(key(s)).or_insert_with(|| show.put_light(|l| &l.ray, |l| &l.magic, NOWHERE));
        let age = ((rules.now - s.since) as f32 / SPELL_LASTS_MS as f32).clamp(0.0, 1.0);
        let way = to - from;
        let thick = 0.10 * (1.0 - age).powi(2);
        show.set(entity, Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z))).with_scale(v(thick, thick, way.length() * smooth(age * 9.0))));
        if is_new {
            for _ in 0..140 {
                let t = show.fx.chance.unit();
                let off = show.fx.chance.direction();
                let colour = COLOURS[(show.fx.chance.unit() * 5.0) as usize % 5] * 0.6 + Vec3::splat(0.4);
                show.fx.spark(from + way * t + off * 0.08, off * 0.9 + Vec3::Y * 0.5, 1.0, 0.030, colour * 24.0);
            }
            show.fx.burst(to, 90, 4.6, v(24.0, 14.0, 30.0));
            for _ in 0..26 {
                let away = show.fx.chance.direction();
                show.fx.dust(to + away * 0.2, away * 1.3 + Vec3::Y * 0.5, 0.24, 0.9, 0.75, v(0.92, 0.82, 1.0));
            }
        }
        show.stage.shine(to + Vec3::Y * 0.5, v(0.88, 0.60, 1.0), 140_000.0 * (1.0 - age));
    }
}

// --- The ringmaster ------------------------------------------------------------------------------

/// How large a hat has to be to stand on three by three tiles, and how large it is on his head.
const BIG: f32 = 1.42;
const SMALL: f32 = 0.42;

/// Hats come down, change places, stand there, and go up again.
fn shuffle(show: &mut Show, rules: &Rules, act: &Act, known: &mut Known) {
    let now = rules.now;
    while known.hats.len() < act.hats.len() {
        known.hats.push(show.put(|l| &l.ringmaster[2], NOWHERE));
    }
    while known.hats.len() > act.hats.len() {
        // Whichever it was: it flies away, and all of them are put where they belong anyway.
        let entity = known.hats.pop().expect("there is one");
        show.commands.entity(entity).despawn();
    }
    let since = (now - act.since) as f32 / 1000.0;
    for (k, hat) in act.hats.iter().enumerate() {
        let (from, to) = (show.stage.middle(hat.from), show.stage.middle(hat.to));
        let t = smooth(hat.along(now));
        let way = to - from;
        // The two that change places go past each other on different sides, and one of them higher.
        let aside = v(-way.z, 0.0, way.x).normalize_or_zero() * 1.7 * (PI * t).sin();
        let falls = if act.trick == Trick::Hides { 1.0 - smooth(since * 1000.0 / COVERS_MS as f32) } else { 0.0 };
        let is_first = way.x + way.z * 0.7 > 0.0;
        let high = (PI * t).sin() * if is_first { 0.55 } else { 1.65 } + 7.5 * falls * falls;
        let wobble = if act.trick == Trick::Waits { 0.022 * (show.stage.clock * 9.0 + k as f32 * 1.7).sin() * ((show.stage.clock * 0.7 + k as f32).sin() > 0.4) as i32 as f32 } else { 0.0 };
        let lean = Quat::from_rotation_z(wobble - 0.13 * way.x.signum() * (PI * t).sin() * f32::from(way.x.abs() > 0.5));
        let grown = smooth(since * 4.0).max(f32::from(act.trick != Trick::Hides));
        show.set(known.hats[k], Transform::from_translation(from.lerp(to, t) + aside + Vec3::Y * high).with_rotation(lean).with_scale(v(BIG, BIG * 1.05, BIG) * grown));
        if (0.05..0.95).contains(&t) && show.chance(26.0) {
            let off = polar(show.fx.chance.range(0.0, TAU), 1.2, 0.1);
            show.fx.dust(from.lerp(to, t) + aside + off, off * 0.4, 0.14, 0.6, 0.35, v(0.72, 0.56, 0.42));
        }
        if act.trick == Trick::Hides && known.landed.is_empty() && falls < 0.02 && k == 0 && since * 1000.0 < COVERS_MS as f32 + 40.0 {
            show.stage.thump(0.5);
        }
        if act.trick == Trick::Waits && show.chance(2.0) {
            let off = polar(show.fx.chance.range(0.0, TAU), 1.0, 1.9);
            show.fx.spark(to + off, Vec3::Y * 0.4, 0.8, 0.026, v(28.0, 20.0, 6.0));
        }
        if act.trick == Trick::Waits {
            show.stage.shine_little(to + v(0.0, 2.9, 1.7), v(1.0, 0.86, 0.60), 18_000.0, 3.6);
        }
    }
}

/// He bows, laughs, or wonders what has happened.
fn perform(show: &mut Show, rules: &Rules, act: &Act, known: &mut Known) {
    let is_held = rules.are_foes_held();
    let (now, clock) = (rules.now, if is_held { show.stage.foes_clock } else { show.stage.clock });
    if known.master.is_none() {
        let parts = [0, 1, 2, 3, 4].map(|k| show.put(move |l| &l.ringmaster[k], NOWHERE));
        known.master = Some(Master { parts, yaw: 0.0, hurt: 0.0, seen: act.hurt_at, trick: act.trick, gone: false });
    }
    let Some(mut he) = known.master.take() else { return };
    let base = show.stage.middle(act.pos);
    let since = (now - act.since) as f32 / 1000.0;
    if std::mem::replace(&mut he.trick, act.trick) != act.trick {
        match act.trick {
            // Out of a hat that flies away, or from somewhere else.
            Trick::Caught => {
                show.confetti(base + Vec3::Y * 1.2, 90, 1.3);
                show.stage.thump(0.8);
            }
            Trick::Bows | Trick::Laughs => {
                for _ in 0..26 {
                    let away = show.fx.chance.direction() * v(1.0, 0.7, 1.0);
                    show.fx.dust(base + away * 0.6 + Vec3::Y * 1.0, away * 1.8 + Vec3::Y * 0.5, 0.42, 1.1, 0.75, v(0.60, 0.26, 0.55));
                }
                show.fx.burst(base + Vec3::Y * 1.0, 40, 5.0, v(26.0, 16.0, 30.0));
            }
            _ => {}
        }
    }
    if he.seen != act.hurt_at {
        he.seen = act.hurt_at;
        he.hurt = 1.0;
        show.confetti(base + Vec3::Y * 1.6, 14, 1.0);
    }
    he.hurt = (he.hurt - show.stage.dt * 2.6).max(0.0);
    let died = rules.coop.as_ref().and_then(|c| c.outcome).filter(|o| o.is_won).map(|o| (now - o.at) as f32 / 1000.0);

    // --- How he stands ---
    let ways = rules.players.iter().filter(|p| p.is_alive()).map(|p| show.stage.middle(p.pos) - base);
    let prey = ways.min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    let yaw = if act.trick == Trick::Caught { 0.0 } else { prey.map_or(0.0, |w| w.x.atan2(w.z) * 0.6) };
    he.yaw += turn_between(he.yaw, yaw) * (1.0 - (-show.stage.dt * 4.0).exp());
    // Bent, leaning aside, nodding; how far each arm is up and out; how high his hat is above his head, and how far it
    // has gone to his right hand; and how large he is.
    let is_hidden = !act.is_out() && !(act.trick == Trick::Hides && since * 1000.0 < COVERS_MS as f32 * 0.9);
    let (mut bend, mut lean, mut nod, mut left, mut right, mut doffs, mut grown) = (0.0, 0.04 * (clock * 1.7).sin(), 0.05 * (clock * 2.1).sin(), (0.35, 0.35), (0.55, 0.25), 0.0, 1.0);
    match act.trick {
        Trick::Bows => {
            grown = smooth(since / 0.25);
            let t = (PI * ((since - 0.4) / 1.9).clamp(0.0, 1.0)).sin();
            (bend, nod, left, doffs) = (0.95 * t, 0.25 * t, (0.4 + 0.5 * t, 0.4 + 1.0 * t), t);
            right = (0.5 + 0.2 * t, 0.3 + 0.5 * t);
        }
        Trick::Hides => (left, right) = ((2.7, 0.35), (2.7, 0.35)),
        Trick::Caught => {
            // He sees stars, and then the clock.
            lean = 0.20 * (clock * 3.1).sin();
            bend = 0.12 + 0.10 * (clock * 2.3).cos();
            nod = 0.30 * (clock * 2.6).sin();
            (left, right) = ((0.9 + 0.4 * (clock * 5.0).sin(), 1.0), (0.9 + 0.4 * (clock * 5.0 + 2.0).sin(), 1.0));
            for k in 0..3 {
                let a = clock * 4.5 + k as f32 * TAU / 3.0;
                let at = base + Vec3::Y * 3.0 * LARGE + polar(a, 0.60, 0.0);
                show.fx.spark(at, Vec3::ZERO, 0.22, 0.055, v(34.0, 26.0, 6.0));
            }
        }
        Trick::Laughs => {
            grown = smooth(since / 0.25);
            let shakes = (clock * 19.0).sin();
            (bend, nod, lean) = (-0.22 + 0.05 * shakes, -0.35 + 0.08 * shakes, 0.02 * shakes);
            (left, right) = ((0.75, 0.55), (2.2 + 0.15 * shakes, 0.6));
        }
        _ => {}
    }
    bend -= 0.35 * he.hurt;
    nod -= 0.4 * he.hurt;
    if let Some(t) = died {
        // Round and round, up, and away through his own hat.
        he.yaw += show.stage.dt * 18.0 * t.min(1.5);
        grown = 1.0 - smooth((t - 0.9) / 0.9);
        (left, right) = ((2.6, 0.5), (2.6, 0.5));
        if t < 2.4 && show.chance(90.0) {
            let off = show.fx.chance.direction() * 0.6;
            show.confetti(base + off + Vec3::Y * 1.6, 2, 1.4);
        }
        if grown <= 0.02 && !he.gone {
            he.gone = true;
            show.stage.thump(1.0);
            show.fx.burst(base + Vec3::Y * 0.8, 160, 8.0, v(30.0, 20.0, 34.0));
            show.confetti(base + Vec3::Y * 0.8, 140, 1.7);
        }
    }
    if is_hidden {
        grown = 0.0;
    }
    let body = Transform::from_translation(base).with_rotation(Quat::from_rotation_y(he.yaw) * Quat::from_rotation_z(lean)).with_scale(Vec3::splat(LARGE * grown.max(0.0)));
    // He bends at his hips, and his legs stay where they are only as far as anybody can see.
    let hips = Vec3::Y * 0.95;
    let upper = body * Transform::from_translation(hips - Quat::from_rotation_x(bend) * hips).with_rotation(Quat::from_rotation_x(bend));
    let legs = body * Transform::from_translation(hips - Quat::from_rotation_x(bend * 0.6) * hips).with_rotation(Quat::from_rotation_x(bend * 0.6));
    show.set(he.parts[0], legs);
    let head = upper * Transform::from_xyz(0.0, NECK, 0.02).with_rotation(Quat::from_rotation_x(nod) * Quat::from_rotation_z(lean));
    show.set(he.parts[1], head);
    let on_head = head * Transform::from_xyz(0.0, 0.50, -0.02).with_rotation(Quat::from_rotation_x(-0.10) * Quat::from_rotation_z(-0.12)).with_scale(Vec3::splat(SMALL));
    let arm = |side: f32, (up, out): (f32, f32)| upper * Transform::from_xyz(side * 0.44, SHOULDERS, 0.0).with_rotation(Quat::from_rotation_z(side * out) * Quat::from_rotation_x(-up));
    let (left, right) = (arm(-1.0, left), arm(1.0, right));
    let in_hand = left * Transform::from_xyz(0.0, -0.92, 0.10).with_rotation(Quat::from_rotation_x(PI * 0.6)).with_scale(Vec3::splat(SMALL));
    let hat = Transform {
        translation: on_head.translation.lerp(in_hand.translation, smooth(doffs * 1.6)),
        rotation: on_head.rotation.slerp(in_hand.rotation, smooth(doffs * 1.6)),
        scale: on_head.scale,
    };
    // While he is found, his hat lies somewhere.
    show.set(he.parts[2], if act.trick == Trick::Caught { Transform::from_translation(base + v(1.05, 0.10, 0.95)).with_rotation(Quat::from_rotation_x(0.05)).with_scale(Vec3::splat(SMALL * LARGE)) } else { hat });
    show.set(he.parts[3], left);
    show.set(he.parts[4], right);
    if grown > 0.1 {
        let colour = if act.is_angry() { v(1.0, 0.55, 0.42) } else { v(1.0, 0.90, 0.72) };
        show.stage.shine_little(base + v(0.0, 4.0, 2.4), colour, 30_000.0, 5.5);
        if act.is_angry() && show.chance(8.0) {
            // It makes him hot under the collar.
            let side = if show.fx.chance.unit() < 0.5 { -1.0 } else { 1.0 };
            show.fx.puff(base + v(side * 0.3, 2.7, 0.0), v(side * 1.1, 0.9, 0.0), 0.12, 0.8, 0.5);
        }
    }
    known.master = Some(he);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for (name, shape) in [
            ("tin duck", duck(DuckKind::Tin)), ("golden duck", duck(DuckKind::Gold)), ("black duck", duck(DuckKind::Black)), ("bed", bed(false)), ("slats", slats(true)), ("wheel", wheel()), ("bulbs", wheel_bulbs(0)), ("cabin", cabin(Paint::ToyRed)),
            ("car", car(true)), ("acrobat", acrobat(Paint::ToyRed)), ("ringmaster", ringmaster()), ("face", face()), ("hat", top_hat()), ("arm", sleeve(true)), ("card", card(0)), ("ball", juggling_ball()), ("pie", pie()), ("cream", cream()),
            ("shaft", shaft()), ("beam", beam()), ("wand", wand()), ("its star", wand_light()), ("wig", wig()), ("nose", clown_face()),
        ] {
            shape.check_faces(name, 24_000);
        }
    }
    #[test]
    fn everybody_at_the_carnival_has_all_their_parts() {
        for (name, parts) in [("clown", clown()), ("hound", hound()), ("rabbit", rabbit())] {
            parts.iter().for_each(|(shape, limb, _)| shape.check_faces(&format!("{name}, {limb:?}"), 20_000));
            assert_eq!(parts.iter().filter(|p| matches!(p.1, Limb::Leg(_) | Limb::Arm(_))).count(), 4, "{name}");
        }
    }
}
