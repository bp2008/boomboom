//! A factory where robots build robots: the bay where everything arrives, the assembly line with a river of molten steel
//! at its end, and the hall of the machine that runs it all. For whatever moves there see [`super::machines`].

use super::{
    arenas::{self, row, thing},
    bulwarks,
    Chance,
    models::{STILL, polar, v},
    pirates::CORNER,
    saurs::flow,
    shape::{Paint, Shape, lit},
    theme::{Air, Draft, Drift, Facing, Fitted, Gate, Ground, HERE, Land, Motion, Placed, Skin, Theme, day, dry, painted, placed, rgb, rubble, scenery},
    toys::{deck, even, furniture, glossy, hoop, letter, on, spun},
};
use bevy::prelude::*;
use boomboom_rules::World as Rules;
use std::f32::consts::{PI, TAU};

pub fn overview(stage: u8) -> Option<Rect> {
    Some(match stage {
        0 => Rect::new(-4.4, -2.4, 28.4, 18.4),
        1 => Rect::new(-2.6, -2.4, 32.6, 18.4),
        _ => Rect::new(-3.4, -2.8, 25.4, 19.6),
    })
}

/// A bar along x with stripes that say: keep away.
pub fn hazard(s: &mut Shape, at: Vec3, half: Vec3, turn: Quat) {
    let count = (half.x / half.y.max(half.z) * 1.1).round().max(2.0) as usize;
    let wide = half.x / count as f32;
    for k in 0..count {
        let x = -half.x + (2 * k + 1) as f32 * wide;
        s.brick(at + turn * v(x, 0.0, 0.0), v(wide, half.y, half.z), 0.008, turn, if k % 2 == 0 { Paint::Safety } else { Paint::Coal }, (0.2, 1.0));
    }
}
fn bolts(s: &mut Shape, spots: &[Vec3], size: f32) {
    spots.iter().for_each(|at| s.ball(*at, Vec3::splat(size), STILL, 5, Paint::Chrome, (0.1, 1.0)));
}
/// A toothed wheel that lies flat, its middle at the origin.
pub fn cog(radius: f32, thick: f32, teeth: usize, paint: Paint) -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, -thick), (radius * 0.86, -thick), (radius * 0.88, 0.0), (radius * 0.86, thick), (radius * 0.62, thick), (radius * 0.58, thick * 0.5), (radius * 0.34, thick * 0.5), (radius * 0.30, thick * 1.4), (radius * 0.12, thick * 1.4), (radius * 0.12, 0.0), (0.0, 0.0)], 36, glossy(paint));
    for k in 0..teeth {
        let a = k as f32 * TAU / teeth as f32;
        s.brick(polar(a, radius * 0.93, 0.0), v(radius * 0.10, thick * 0.95, radius * 1.45 / teeth as f32), radius * 0.02, Quat::from_rotation_y(-a), paint, (0.1, 1.0));
    }
    s
}

// --- On the tiles --------------------------------------------------------------------------------

/// Boards with something in between that must not break.
fn crate_box() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.36, 0.0), v(0.34, 0.33, 0.34), 0.01, STILL, Paint::Timber, (0.1, 0.7));
    for side in [-1.0, 1.0] {
        for (x, z) in [(1.0, 0.0), (0.0, 1.0)] {
            for y in [0.07, 0.65] {
                s.brick(v(side * 0.36 * z, y, side * 0.36 * x), v(0.39 * x + 0.025 * z, 0.055, 0.39 * z + 0.025 * x), 0.010, STILL, Paint::Beech, (0.1, 0.9));
            }
        }
        for z in [-1.0, 1.0] {
            s.brick(v(side * 0.355, 0.36, z * 0.355), v(0.045, 0.25, 0.045), 0.010, STILL, Paint::Beech, (0.1, 0.85));
        }
    }
    s.brick(v(0.0, 0.36, 0.365), v(0.030, 0.36, 0.018), 0.006, Quat::from_rotation_z(0.80), Paint::Beech, (0.1, 0.9));
    for x in [-0.22, 0.0, 0.22] {
        s.brick(v(x, 0.705, 0.0), v(0.10, 0.018, 0.39), 0.008, STILL, Paint::Beech, (0.2, 1.0));
    }
    // This side up.
    for x in [-0.22, 0.22] {
        s.brick(v(x, 0.728, 0.05), v(0.022, 0.004, 0.13), 0.001, STILL, Paint::Crimson, (0.4, 0.8));
        s.brick(v(x - 0.04, 0.728, -0.06), v(0.060, 0.004, 0.018), 0.001, Quat::from_rotation_y(0.8), Paint::Crimson, (0.4, 0.8));
        s.brick(v(x + 0.04, 0.728, -0.06), v(0.060, 0.004, 0.018), 0.001, Quat::from_rotation_y(-0.8), Paint::Crimson, (0.4, 0.8));
    }
    s
}
/// Two of them stand, and one lies on top.
fn drums() -> Shape {
    let drum = |paint: Paint| {
        let mut s = Shape::default();
        s.turned(&[(0.0, 0.0), (0.185, 0.0), (0.195, 0.015), (0.185, 0.03), (0.182, 0.16), (0.197, 0.175), (0.182, 0.19), (0.182, 0.32), (0.197, 0.335), (0.182, 0.35), (0.185, 0.47), (0.195, 0.485), (0.185, 0.50), (0.165, 0.50), (0.160, 0.482), (0.0, 0.482)], 24, glossy(paint));
        s.rod(v(0.09, 0.48, 0.04), v(0.09, 0.51, 0.04), (0.032, 0.030), 10, Paint::Chrome, (0.2, 1.0));
        s
    };
    let mut s = Shape::default();
    s.add(&drum(Paint::ToyBlue), Transform::from_xyz(-0.20, 0.0, 0.17));
    s.add(&drum(Paint::ToyRed), Transform::from_xyz(0.20, 0.0, 0.14));
    s.add(&drum(Paint::Safety), Transform::from_xyz(0.0, 0.0, -0.20));
    s.add(&drum(Paint::ToyBlue), Transform::from_xyz(-0.24, 0.69, 0.02).with_rotation(Quat::from_rotation_z(-PI / 2.0)));
    s
}
/// What a robot is made of, before it is one: a head and an arm in a tray.
fn parts_bin() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.04, 0.0), v(0.39, 0.03, 0.34), 0.01, STILL, Paint::Iron, (0.1, 0.8));
    for side in [-1.0, 1.0] {
        s.brick(v(0.0, 0.18, side * 0.34), v(0.40, 0.16, 0.025), 0.01, STILL, Paint::Machine, (0.1, 1.0));
        s.brick(v(side * 0.385, 0.18, 0.0), v(0.025, 0.16, 0.34), 0.01, STILL, Paint::Machine, (0.1, 1.0));
    }
    let turn = Quat::from_euler(EulerRot::YXZ, 0.35, -0.45, 0.10);
    let head = |x: f32, y: f32, z: f32| v(-0.13, 0.42, 0.04) + turn * v(x, y, z);
    s.brick(head(0.0, 0.0, 0.0), v(0.19, 0.17, 0.17), 0.05, turn, Paint::Hull, (0.1, 1.0));
    s.brick(head(0.0, 0.02, 0.165), v(0.145, 0.060, 0.02), 0.015, turn, Paint::Hollow, (0.0, 0.7));
    for side in [-1.0, 1.0] {
        s.ball(head(side * 0.07, 0.02, 0.175), v(0.035, 0.035, 0.02), turn, 7, Paint::Facet, (0.4, 0.9));
        s.rod(head(side * 0.18, 0.0, 0.0), head(side * 0.24, 0.0, 0.0), (0.06, 0.05), 10, Paint::ToyOrange, (0.1, 1.0));
    }
    s.rod(head(0.0, 0.16, 0.0), head(0.0, 0.29, 0.0), (0.014, 0.010), 6, Paint::Chrome, (0.1, 1.0));
    s.ball(head(0.0, 0.31, 0.0), Vec3::splat(0.032), STILL, 7, Paint::ToyRed, (0.2, 1.0));
    // Its arm, with a claw.
    let (a, b, c) = (v(0.20, 0.30, -0.20), v(0.26, 0.60, 0.02), v(0.16, 0.44, 0.27));
    s.rod(a, b, (0.055, 0.050), 10, Paint::Hull, (0.1, 1.0));
    s.rod(b, c, (0.045, 0.040), 10, Paint::Hull, (0.1, 1.0));
    [a, b, c].into_iter().for_each(|at| s.ball(at, Vec3::splat(0.068), STILL, 8, Paint::ToyOrange, (0.1, 1.0)));
    for side in [-1.0, 1.0] {
        s.tube(&[(c, 0.028), (c + v(side * 0.10, 0.0, 0.07), 0.026), (c + v(side * 0.06, 0.0, 0.17), 0.010)], 7, even, glossy(Paint::Chrome));
    }
    s
}
/// Wire on a large reel that lies on its side.
fn reel() -> Shape {
    let mut s = Shape::default();
    let turn = Quat::from_rotation_y(0.5) * Quat::from_rotation_x(PI / 2.0);
    let at = |y: f32| Transform::from_translation(v(0.0, 0.40, 0.0)).with_rotation(turn) * on(0.0, y, 0.0);
    for y in [-0.26, 0.20] {
        spun(&mut s, at(y), &[(0.0, 0.0), (0.39, 0.0), (0.40, 0.03), (0.39, 0.06), (0.0, 0.06)], 26, Paint::Beech);
    }
    for k in 0..7 {
        let place = at(-0.17 + 0.055 * k as f32);
        hoop(&mut s, place.translation, turn, 0.27 + 0.012 * (k % 2) as f32, 0.034, if k > 4 { Paint::ToyRed } else { Paint::Copper });
    }
    let hub = at(0.28);
    spun(&mut s, hub, &[(0.0, -0.04), (0.10, -0.04), (0.10, 0.02), (0.05, 0.02), (0.05, -0.02), (0.0, -0.02)], 16, Paint::Iron);
    s
}
/// Wheels of all sizes.
fn cogs() -> Shape {
    let mut s = Shape::default();
    for (at, turn, radius, thick, teeth, paint) in [
        (v(-0.06, 0.07, 0.03), Quat::from_rotation_y(0.1), 0.37, 0.065, 14, Paint::Iron),
        (v(0.07, 0.20, -0.06), Quat::from_rotation_y(0.6), 0.30, 0.060, 12, Paint::Brass),
        (v(-0.08, 0.32, 0.05), Quat::from_euler(EulerRot::YXZ, 0.3, 0.10, 0.12), 0.23, 0.055, 10, Paint::Chrome),
        (v(0.27, 0.27, 0.22), Quat::from_euler(EulerRot::YXZ, 0.5, 1.15, 0.0), 0.21, 0.045, 10, Paint::Copper),
    ] {
        s.add(&cog(radius, thick, teeth, paint), Transform::from_translation(at).with_rotation(turn));
    }
    s
}
/// Boards full of chips, in a rack.
fn boards() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.05, 0.0), v(0.37, 0.05, 0.37), 0.02, STILL, Paint::Iron, (0.1, 0.8));
    for k in 0..5 {
        let x = -0.28 + 0.14 * k as f32;
        s.brick(v(x, 0.36, 0.0), v(0.018, 0.28, 0.33), 0.004, STILL, Paint::ToyGreen, (0.1, 0.8));
        for (y, z, size) in [(0.55, 0.18, 0.05), (0.52, -0.05, 0.07), (0.40, 0.22, 0.04), (0.36, -0.20, 0.06), (0.25, 0.08, 0.05)] {
            s.brick(v(x + 0.022, y, z), v(0.014, size * 0.7, size), 0.004, STILL, Paint::Coal, (0.1, 0.8));
        }
        s.brick(v(x, 0.645, 0.0), v(0.020, 0.012, 0.30), 0.003, STILL, Paint::Brass, (0.3, 1.0));
    }
    for z in [-0.35, 0.35] {
        s.brick(v(0.0, 0.33, z), v(0.37, 0.03, 0.025), 0.01, STILL, Paint::Chrome, (0.1, 1.0));
        for x in [-0.35, 0.35] {
            s.brick(v(x, 0.35, z), v(0.028, 0.32, 0.028), 0.01, STILL, Paint::Iron, (0.1, 1.0));
        }
    }
    s
}
/// Four cells of a battery.
fn battery() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.06, 0.0), v(0.39, 0.06, 0.39), 0.02, STILL, Paint::Coal, (0.1, 0.8));
    for (k, (x, z)) in [(-0.19, -0.19), (0.19, -0.19), (-0.19, 0.19), (0.19, 0.19)].into_iter().enumerate() {
        spun(&mut s, on(x, 0.10, z), &[(0.0, 0.0), (0.165, 0.0), (0.170, 0.02), (0.170, 0.50), (0.14, 0.54), (0.06, 0.54), (0.06, 0.60), (0.0, 0.60)], 22, Paint::Hull);
        let ring = if k % 3 == 0 { Paint::ToyRed } else { Paint::ToyBlue };
        for y in [0.24, 0.50] {
            hoop(&mut s, v(x, y, z), STILL, 0.166, 0.022, ring);
        }
        s.rod(v(x, 0.62, z), v(x, 0.72, z), (0.050, 0.045), 12, Paint::Brass, (0.2, 1.0));
    }
    for (a, b) in [(v(-0.19, 0.72, -0.19), v(0.19, 0.72, 0.19)), (v(0.19, 0.72, -0.19), v(-0.19, 0.72, 0.19))] {
        s.tube(&flow(&[(a, 0.022), (a.lerp(b, 0.5) + Vec3::Y * 0.12, 0.022), (b, 0.022)], 6), 7, even, glossy(Paint::ToyRed));
    }
    s
}
/// What is under a hammered block here: a safe box.
fn steel_box() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.33, 0.0), v(0.37, 0.33, 0.37), 0.04, STILL, Paint::Hull, (0.05, 0.95));
    hazard(&mut s, v(0.0, 0.33, 0.372), v(0.36, 0.055, 0.012), STILL);
    hazard(&mut s, v(0.0, 0.668, 0.0), v(0.36, 0.010, 0.055), STILL);
    let spots: Vec<Vec3> = [-0.29, 0.29].into_iter().flat_map(|x| [v(x, 0.66, -0.29), v(x, 0.66, 0.29), v(x, 0.58, 0.37), v(x, 0.10, 0.37)]).collect();
    bolts(&mut s, &spots, 0.032);
    s
}

// What does not give way.

// --- Large things on the board -------------------------------------------------------------------

/// Two tiles by three: what ships carry, with ribs on its sides.
fn container(paint: Paint) -> Shape {
    let mut s = Shape::default();
    let (x, y, z) = (0.92, 0.72, 1.42);
    s.brick(v(0.0, y, 0.0), v(x - 0.05, y - 0.05, z - 0.05), 0.01, STILL, paint, (0.05, 0.75));
    for side in [-1.0, 1.0] {
        for end in [-1.0, 1.0] {
            s.brick(v(side * (x - 0.04), y, end * (z - 0.04)), v(0.05, y, 0.05), 0.01, STILL, paint, (0.1, 1.0));
            s.brick(v(side * (x - 0.04), y + end * (y - 0.05), 0.0), v(0.05, 0.05, z - 0.05), 0.01, STILL, paint, (0.1, 1.0));
            s.brick(v(0.0, y + side * (y - 0.05), end * (z - 0.04)), v(x - 0.05, 0.05, 0.05), 0.01, STILL, paint, (0.1, 1.0));
        }
        for k in 0..11 {
            s.brick(v(side * (x - 0.045), y, -1.22 + 0.244 * k as f32), v(0.030, y - 0.09, 0.065), 0.015, STILL, paint, (0.05, 0.95));
        }
        // Doors with bars.
        for k in 0..2 {
            let at = side * (0.20 + 0.36 * k as f32);
            s.rod(v(at, 0.12, z + 0.015), v(at, 1.32, z + 0.015), (0.022, 0.022), 7, Paint::Chrome, (0.1, 1.0));
            s.brick(v(at, 0.55, z + 0.03), v(0.055, 0.02, 0.015), 0.005, STILL, Paint::Chrome, (0.2, 1.0));
        }
    }
    for k in 0..9 {
        s.brick(v(0.0, 2.0 * y - 0.045, -1.20 + 0.30 * k as f32), v(x - 0.10, 0.030, 0.085), 0.015, STILL, paint, (0.2, 1.0));
    }
    // Whose it is: a robot's face on its roof.
    s.brick(v(0.0, 2.0 * y - 0.005, 0.10), v(0.42, 0.008, 0.36), 0.003, STILL, Paint::Bone, (0.4, 1.0));
    for side in [-1.0, 1.0] {
        s.rod(v(side * 0.17, 2.0 * y, 0.02), v(side * 0.17, 2.0 * y + 0.012, 0.02), (0.085, 0.085), 14, paint, (0.2, 0.8));
    }
    s.brick(v(0.0, 2.0 * y + 0.006, 0.28), v(0.22, 0.006, 0.035), 0.002, STILL, paint, (0.2, 0.8));
    s
}
/// Three by three: it stamps whatever is put into it. The part that comes down is another model.
fn stamping_press() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.26, 0.0), v(1.40, 0.26, 1.34), 0.05, STILL, Paint::Machine, (0.05, 0.85));
    hazard(&mut s, v(0.0, 0.50, 1.30), v(1.38, 0.055, 0.055), STILL);
    s.brick(v(0.0, 0.58, 0.10), v(0.86, 0.09, 0.80), 0.02, STILL, Paint::Iron, (0.2, 1.0));
    for x in [-1.12, 1.12] {
        for z in [-0.95, 0.95] {
            s.rod(v(x, 0.45, z), v(x, 1.55, z), (0.15, 0.15), 16, Paint::Chrome, (0.05, 1.0));
            s.rod(v(x, 0.50, z), v(x, 0.62, z), (0.22, 0.20), 16, Paint::Safety, (0.1, 1.0));
        }
    }
    s.brick(v(0.0, 1.70, 0.0), v(1.40, 0.20, 1.24), 0.05, STILL, Paint::Machine, (0.1, 1.0));
    for x in [-0.55, 0.55] {
        s.rod(v(x, 1.88, 0.0), v(x, 2.12, 0.0), (0.30, 0.28), 22, Paint::Iron, (0.1, 1.0));
        s.rod(v(x, 2.12, 0.0), v(x, 2.18, 0.0), (0.20, 0.18), 18, Paint::ToyRed, (0.2, 1.0));
    }
    for (a, b) in [(v(-1.2, 1.90, -0.8), v(-0.55, 2.05, -0.28)), (v(1.2, 1.90, -0.8), v(0.55, 2.05, -0.28))] {
        s.tube(&flow(&[(a, 0.055), (a.lerp(b, 0.5) + Vec3::Y * 0.22, 0.055), (b, 0.055)], 6), 9, even, glossy(Paint::Rubber));
    }
    let spots: Vec<Vec3> = (0..5).flat_map(|k| [v(-1.2 + 0.6 * k as f32, 1.90, 1.08), v(-1.2 + 0.6 * k as f32, 1.90, -1.08)]).collect();
    bolts(&mut s, &spots, 0.055);
    s
}
fn stamp() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 1.26, 0.10), v(0.84, 0.15, 0.78), 0.02, STILL, Paint::Iron, (0.1, 1.0));
    hazard(&mut s, v(0.0, 1.26, 0.885), v(0.82, 0.10, 0.015), STILL);
    for x in [-0.45, 0.45] {
        s.rod(v(x, 1.35, 0.0), v(x, 1.85, 0.0), (0.16, 0.16), 16, Paint::Chrome, (0.1, 1.0));
    }
    s
}
/// Two by two: what turns the belts.
fn motor() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.10, 0.0), v(0.92, 0.10, 0.86), 0.03, STILL, Paint::Iron, (0.1, 0.8));
    let along = Quat::from_rotation_z(-PI / 2.0);
    spun(&mut s, Transform::from_xyz(-0.72, 0.74, -0.05).with_rotation(along), &[(0.0, 0.0), (0.44, 0.0), (0.54, 0.08), (0.54, 1.02), (0.44, 1.12), (0.20, 1.14), (0.20, 1.24), (0.0, 1.24)], 30, Paint::ToyOrange);
    for k in 0..16 {
        let a = k as f32 * TAU / 16.0;
        s.brick(v(-0.15, 0.74, -0.05) + v(0.0, a.sin(), a.cos()) * 0.56, v(0.42, 0.045, 0.018), 0.008, Quat::from_rotation_x(PI / 2.0 - a), Paint::ToyOrange, (0.1, 1.0));
    }
    s.add(&cog(0.34, 0.07, 12, Paint::Chrome), Transform::from_xyz(0.66, 0.74, -0.05).with_rotation(along));
    s.brick(v(-0.15, 1.36, -0.05), v(0.24, 0.10, 0.20), 0.03, STILL, Paint::Iron, (0.1, 1.0));
    s.brick(v(-0.30, 0.42, 0.62), v(0.34, 0.30, 0.16), 0.03, STILL, Paint::Machine, (0.1, 1.0));
    for (k, paint) in [Paint::ToyRed, Paint::Safety, Paint::ToyGreen].into_iter().enumerate() {
        s.rod(v(-0.50 + 0.20 * k as f32, 0.52, 0.77), v(-0.50 + 0.20 * k as f32, 0.52, 0.82), (0.055, 0.05), 10, paint, (0.3, 1.0));
    }
    s.tube(&flow(&[(v(-0.08, 1.40, 0.10), 0.05), (v(0.05, 1.30, 0.55), 0.05), (v(-0.12, 0.70, 0.72), 0.05)], 7), 9, even, glossy(Paint::Rubber));
    s
}
/// Two by two: a transformer with three horns.
fn transformer() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.45, 0.0), v(0.80, 0.45, 0.62), 0.05, STILL, Paint::Boiler, (0.05, 0.95));
    for side in [-1.0, 1.0] {
        for k in 0..7 {
            s.brick(v(-0.66 + 0.22 * k as f32, 0.42, side * 0.74), v(0.045, 0.36, 0.13), 0.015, STILL, Paint::Iron, (0.05, 1.0));
        }
    }
    for x in [-0.5, 0.0, 0.5] {
        for k in 0..4 {
            spun(&mut s, on(x, 0.90 + 0.125 * k as f32, 0.0), &[(0.0, 0.0), (0.10, 0.0), (0.19 - 0.015 * k as f32, 0.03), (0.10, 0.10), (0.0, 0.10)], 18, Paint::Wagon);
        }
        s.rod(v(x, 1.38, 0.0), v(x, 1.55, 0.0), (0.035, 0.03), 8, Paint::Copper, (0.2, 1.0));
        s.ball(v(x, 1.60, 0.0), Vec3::splat(0.085), STILL, 10, Paint::Chrome, (0.1, 1.0));
    }
    hazard(&mut s, v(0.0, 0.10, 0.88), v(0.78, 0.05, 0.02), STILL);
    s
}
/// Five by five: what the machine stands on. For the rest of it see [`super::machines`].
fn pedestal() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.08, 0.0), v(2.49, 0.08, 2.49), 0.03, STILL, Paint::Iron, (0.05, 0.75));
    for side in [-1.0, 1.0] {
        hazard(&mut s, v(0.0, 0.12, side * 2.42), v(2.44, 0.06, 0.07), STILL);
        hazard(&mut s, v(side * 2.42, 0.12, 0.0), v(2.34, 0.06, 0.07), Quat::from_rotation_y(PI / 2.0));
    }
    s
}

// --- Around the bay ------------------------------------------------------------------------------

/// A rail that keeps people off machines.
fn guard_rail(look: usize) -> Shape {
    let mut s = Shape::default();
    for x in [-0.42, 0.42] {
        s.rod(v(x, 0.0, 0.0), v(x, 0.34, 0.0), (0.045, 0.045), 9, Paint::Coal, (0.1, 0.9));
    }
    hazard(&mut s, v(0.0, 0.28, 0.02), v(0.50, 0.065, 0.035), STILL);
    if look == 1 {
        s.ball(v(0.42, 0.39, 0.0), Vec3::splat(0.055), STILL, 8, Paint::ToyOrange, (0.3, 1.0));
    }
    s
}
/// How wide one of the doors is, with what is between them.
const BAY: f32 = 7.4;
/// A door that rolls up, with its number above. The one that is half open has light behind it.
fn bay_door(number: char, open: f32) -> Shape {
    let mut s = Shape::default();
    let (half, high) = (2.55, 2.75);
    for side in [-1.0, 1.0] {
        s.brick(v(side * (half + 0.55), 1.9, -0.20), v(0.62, 1.9, 0.42), 0.04, STILL, Paint::Concrete, (0.05, 0.75));
        hazard(&mut s, v(side * (half + 0.06), high / 2.0, 0.25), v(high / 2.0, 0.09, 0.05), Quat::from_rotation_z(PI / 2.0));
        // A bumper for those who park badly.
        s.brick(v(side * (half + 0.55), 0.35, 0.32), v(0.34, 0.26, 0.12), 0.05, STILL, Paint::Rubber, (0.1, 1.0));
    }
    s.brick(v(0.0, 3.30, -0.20), v(half + 0.05, 0.52, 0.42), 0.04, STILL, Paint::Concrete, (0.1, 0.8));
    s.brick(v(0.0, 3.30, 0.23), v(0.46, 0.42, 0.03), 0.02, STILL, Paint::Safety, (0.2, 1.0));
    s.add(&letter(number, Paint::Coal), Transform::from_xyz(0.0, 3.30, 0.27).with_scale(v(0.72, 0.62, 0.5)));
    s.rod(v(-half, high + 0.10, 0.12), v(half, high + 0.10, 0.12), (0.20, 0.20), 18, Paint::Machine, (0.1, 1.0));
    let slats = 13;
    for k in 0..slats {
        let y = high * open + (k as f32 + 0.5) * high / slats as f32;
        if y < high {
            s.brick(v(0.0, y, 0.05), v(half - 0.02, high / slats as f32 / 2.0 - 0.008, 0.05), 0.03, STILL, Paint::Machine, (0.05, 1.0));
        }
    }
    hazard(&mut s, v(0.0, high * open + 0.06, 0.09), v(half - 0.04, 0.07, 0.05), STILL);
    s.brick(v(0.0, 1.4, -0.9), v(half + 0.2, 1.4, 0.04), 0.01, STILL, Paint::Coal, (0.0, 0.5));
    s
}
fn bay_lamps() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.ball(v(side * 3.1, 3.05, 0.30), v(0.20, 0.10, 0.14), STILL, 9, Paint::Mould, (1.0, 1.0));
    }
    s
}
fn truck_lights() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.ball(v(side * 1.0, 0.72, 0.02), v(0.24, 0.20, 0.06), STILL, 11, Paint::Mould, (1.0, 1.0));
    }
    s
}
/// Its nose looks out below the door.
fn truck_nose() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.95, -0.55), v(1.55, 0.62, 0.50), 0.14, STILL, Paint::ToyBlue, (0.05, 0.95));
    s.brick(v(0.0, 0.38, -0.15), v(1.62, 0.16, 0.16), 0.05, STILL, Paint::Chrome, (0.05, 1.0));
    for k in 0..6 {
        s.brick(v(0.0, 0.62 + 0.10 * k as f32, -0.04), v(0.62, 0.028, 0.02), 0.01, STILL, Paint::Chrome, (0.1, 1.0));
    }
    s
}
/// It lifts things that nobody else can: a robot arm on a round foot, as tall as three people. `bend` is how far it leans.
fn robot_arm(paint: Paint, bend: f32) -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (0.92, 0.0), (0.95, 0.06), (0.92, 0.16), (0.66, 0.20), (0.62, 0.42), (0.56, 0.48), (0.0, 0.48)], 34, glossy(Paint::Iron));
    for k in 0..8 {
        s.ball(polar(k as f32 * TAU / 8.0, 0.80, 0.17), Vec3::splat(0.05), STILL, 6, Paint::Chrome, (0.1, 1.0));
    }
    s.brick(v(0.0, 0.78, -0.05), v(0.48, 0.34, 0.46), 0.12, STILL, paint, (0.05, 1.0));
    let joint = |s: &mut Shape, at: Vec3, r: f32, wide: f32| {
        s.rod(at - Vec3::X * wide, at + Vec3::X * wide, (r, r), 24, Paint::Iron, (0.1, 1.0));
        s.rod(at - Vec3::X * (wide + 0.04), at - Vec3::X * wide, (r * 0.6, r * 0.7), 18, Paint::Chrome, (0.1, 1.0));
        s.rod(at + Vec3::X * wide, at + Vec3::X * (wide + 0.04), (r * 0.7, r * 0.6), 18, Paint::Chrome, (0.1, 1.0));
    };
    let shoulder = v(0.0, 1.10, 0.0);
    let elbow = shoulder + v(0.0, 1.55 - 0.35 * bend, -0.55 + 0.45 * bend);
    let wrist = elbow + v(0.0, 0.10 - 0.35 * bend, 1.45);
    joint(&mut s, shoulder, 0.34, 0.44);
    for x in [-0.26, 0.26] {
        s.tube(&[(shoulder + Vec3::X * x, 0.16), (shoulder.lerp(elbow, 0.5) + Vec3::X * x, 0.13), (elbow + Vec3::X * x, 0.15)], 12, even, glossy(paint));
    }
    joint(&mut s, elbow, 0.28, 0.40);
    s.tube(&[(elbow, 0.24), (elbow.lerp(wrist, 0.35), 0.24), (elbow.lerp(wrist, 0.9), 0.13), (wrist, 0.13)], 16, even, glossy(paint));
    joint(&mut s, wrist, 0.17, 0.20);
    // Hoses, and its hand.
    let hose = [(shoulder + v(0.36, 0.2, -0.36), 0.045), (elbow + v(0.30, -0.35, -0.45), 0.045), (elbow + v(0.18, 0.32, 0.0), 0.045), (wrist + v(0.10, 0.22, -0.2), 0.04)];
    s.tube(&flow(&hose, 7), 8, even, glossy(Paint::Rubber));
    let hand = wrist - Vec3::Y * 0.36;
    s.rod(wrist, hand, (0.10, 0.14), 14, Paint::Chrome, (0.1, 1.0));
    for side in [-1.0, 1.0] {
        s.tube(&[(hand + v(side * 0.08, 0.0, 0.0), 0.055), (hand + v(side * 0.24, -0.14, 0.0), 0.055), (hand + v(side * 0.16, -0.38, 0.0), 0.022)], 8, even, glossy(Paint::Iron));
    }
    s
}
fn forklift() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.62, -0.35), v(0.62, 0.34, 0.72), 0.14, STILL, Paint::Safety, (0.05, 1.0));
    s.brick(v(0.0, 0.86, -0.88), v(0.58, 0.28, 0.24), 0.12, STILL, Paint::Iron, (0.05, 0.9));
    s.brick(v(0.0, 1.05, -0.35), v(0.28, 0.07, 0.24), 0.03, STILL, Paint::Rubber, (0.1, 0.9));
    s.brick(v(0.0, 1.30, -0.62), v(0.28, 0.24, 0.05), 0.03, Quat::from_rotation_x(-0.12), Paint::Rubber, (0.1, 0.9));
    for x in [-0.55, 0.55] {
        for (from, to) in [(v(x, 0.85, 0.30), v(x, 2.05, 0.12)), (v(x, 0.95, -0.98), v(x, 2.05, -0.80))] {
            s.rod(from, to, (0.045, 0.045), 8, Paint::Coal, (0.1, 1.0));
        }
        s.brick(v(x * 0.75, 1.35, 0.52), v(0.05, 1.15, 0.06), 0.015, STILL, Paint::Iron, (0.1, 1.0));
        s.brick(v(x * 0.55, 0.36, 1.05), v(0.085, 0.030, 0.52), 0.012, STILL, Paint::Chrome, (0.1, 1.0));
        for (z, r) in [(0.18, 0.31), (-0.80, 0.25)] {
            let turn = Quat::from_rotation_z(-x.signum() * PI / 2.0);
            spun(&mut s, Transform::from_xyz(x * 1.05, r, z).with_rotation(turn), &[(0.0, -0.10), (r * 0.92, -0.10), (r, -0.05), (r, 0.06), (r * 0.92, 0.11), (r * 0.55, 0.11), (r * 0.5, 0.06), (0.0, 0.09)], 20, Paint::Rubber);
        }
    }
    s.brick(v(0.0, 2.07, -0.34), v(0.62, 0.035, 0.56), 0.02, STILL, Paint::Coal, (0.2, 1.0));
    s.brick(v(0.0, 0.62, 0.60), v(0.46, 0.20, 0.03), 0.01, STILL, Paint::Iron, (0.1, 1.0));
    // What it has fetched.
    s.add(&crate_box(), Transform::from_xyz(0.0, 0.40, 1.10).with_scale(Vec3::splat(1.18)));
    s
}
/// Containers on top of each other.
fn stack(seed: usize) -> Shape {
    let mut s = Shape::default();
    let paints = [[Paint::ToyBlue, Paint::ToyOrange], [Paint::ToyGreen, Paint::Wagon]][seed % 2];
    s.add(&container(paints[0]), HERE);
    s.add(&container(paints[1]), Transform::from_xyz(0.10, 1.45, -0.06).with_rotation(Quat::from_rotation_y(0.07)));
    s
}
/// Tanks full of gas, side by side.
fn tanks() -> Shape {
    let mut s = Shape::default();
    for x in [-0.95, 0.95] {
        spun(&mut s, on(x, 0.0, 0.0), &[(0.0, 0.0), (0.80, 0.0), (0.82, 0.05), (0.82, 0.18), (0.78, 0.20), (0.78, 1.55), (0.62, 1.86), (0.30, 2.00), (0.0, 2.02)], 32, Paint::Hull);
        for y in [0.55, 1.15] {
            hoop(&mut s, v(x, y, 0.0), STILL, 0.785, 0.045, Paint::Safety);
        }
        s.rod(v(x, 1.98, 0.0), v(x, 2.20, 0.0), (0.11, 0.11), 12, Paint::ToyRed, (0.1, 1.0));
    }
    s.tube(&flow(&[(v(-0.95, 2.15, 0.0), 0.075), (v(-0.5, 2.42, 0.10), 0.075), (v(0.5, 2.42, 0.10), 0.075), (v(0.95, 2.15, 0.0), 0.075)], 7), 10, even, glossy(Paint::ToyRed));
    spun(&mut s, Transform::from_xyz(0.0, 2.46, 0.10), &[(0.0, 0.0), (0.05, 0.0), (0.05, 0.10), (0.24, 0.11), (0.24, 0.16), (0.0, 0.17)], 18, Paint::ToyYellow);
    s
}
/// Where the rams come from: a housing with pipes, as deep as they are long. It opens towards +x.
fn ram_housing() -> Shape {
    let mut s = Shape::default();
    for z in [-1.68, 1.68] {
        s.brick(v(-2.2, 0.62, z), v(2.05, 0.62, 0.17), 0.04, STILL, Paint::Machine, (0.05, 0.9));
        hazard(&mut s, v(-2.2, 1.26, z), v(2.05, 0.05, 0.17), STILL);
        s.tube(&flow(&[(v(-4.0, 0.95, z * 0.6), 0.10), (v(-3.0, 1.55, z * 0.75), 0.10), (v(-1.6, 1.46, z * 0.95), 0.10), (v(-0.9, 1.20, z), 0.10)], 7), 10, even, glossy(Paint::ToyRed));
    }
    s.brick(v(-4.1, 0.85, 0.0), v(0.42, 0.85, 1.80), 0.08, STILL, Paint::Iron, (0.05, 0.9));
    for z in [-0.75, 0.75] {
        s.rod(v(-3.75, 0.62, z), v(-2.35, 0.62, z), (0.30, 0.30), 20, Paint::Iron, (0.05, 1.0));
        s.rod(v(-2.35, 0.62, z), v(-2.25, 0.62, z), (0.34, 0.34), 20, Paint::Safety, (0.1, 1.0));
    }
    s.brick(v(-2.9, 1.42, 0.0), v(0.55, 0.12, 1.80), 0.05, STILL, Paint::Machine, (0.1, 1.0));
    s
}

/// Concrete under a grey roof, late in the evening, with lamps that hum.
pub fn bay() -> Draft {
    let air = Air {
        sun: Vec3::new(-4.0, 9.0, 4.0),
        sunlight: rgb(0.86, 0.92, 1.0),
        lux: 560.0,
        above: rgb(0.42, 0.52, 0.72),
        around: rgb(0.50, 0.50, 0.56),
        below: rgb(0.22, 0.18, 0.16),
        strength: 82.0,
        smoke: rgb(0.30, 0.31, 0.34),
        exposure: 1.06,
        saturation: 1.06,
        vignette: 0.50,
    };
    let mut around = scenery((0..2).map(guard_rail).collect());
    around.gap = 0.24;
    around.fullness = 0.0;
    let door = |number: char, open: f32| painted(bay_door(number, open)).and(bay_lamps().finish(), Skin::Lamp, HERE, None).shining(v(-3.1, 2.8, 1.2), rgb(1.0, 0.70, 0.36), 26_000.0, 7.0).shining(v(3.1, 2.8, 1.2), rgb(1.0, 0.70, 0.36), 26_000.0, 7.0);
    let truck = painted(truck_nose()).and(truck_lights().finish(), Skin::Lamp, HERE, None).shining(v(0.0, 0.9, 1.6), rgb(1.0, 0.90, 0.72), 46_000.0, 8.0);
    around.pieces = vec![
        placed(door('1', 0.0), vec2(12.0 - BAY, 16.9), 3.6),
        placed(door('2', 0.62), vec2(12.0, 16.9), 3.6),
        placed(door('3', 0.0), vec2(12.0 + BAY, 16.9), 3.6),
        placed(truck, vec2(12.0, 17.15), 0.0),
        Placed { turn: 0.55, ..placed(painted(robot_arm(Paint::ToyOrange, 0.2)), vec2(-2.4, 15.6), 1.6) },
        Placed { turn: -0.55, ..placed(painted(robot_arm(Paint::ToyOrange, 0.6)), vec2(26.4, 15.6), 1.6) },
        Placed { turn: 0.12, ..placed(painted(stack(0)), vec2(-2.7, 7.0), 1.6) },
        Placed { turn: -0.08, ..placed(painted(stack(1)), vec2(26.8, 7.0), 1.6) },
        Placed { turn: 0.9, ..placed(painted(forklift()), vec2(-2.2, -1.0), 1.3) },
        Placed { size: 0.72, ..placed(painted(tanks()), vec2(26.6, -0.9), 1.4) },
    ];
    for y in [3.0, 11.0] {
        around.pieces.push(Placed { opens: Some(Rect::new(-6.0, y - 1.6, 0.0, y + 2.6)), ..placed(painted(ram_housing()), vec2(-0.55, y), 1.9) });
        around.pieces.push(Placed { turn: PI, opens: Some(Rect::new(25.0, y - 1.6, 31.0, y + 2.6)), ..placed(painted(ram_housing()), vec2(24.55, y), 1.9) });
    }
    let boxes = vec![((2, 3), painted(container(Paint::ToyBlue))), ((2, 3), painted(container(Paint::ToyOrange)))];
    around.land = Some(furniture(vec![deck(vec2(-12.0, -8.0), vec2(36.0, 24.0))], boxes));
    around.drop = 3.0;
    Theme {
        blocks: [painted(crate_box()), painted(drums()), painted(reel())],
        barriers: bulwarks::concrete_block(),
        hammered: painted(steel_box()),
        facing: Facing::Viewer,
        rubble: [rubble(&[3], 0.4), rubble(&[24, 23], 0.6), rubble(&[3, 7], 0.3), rubble(&[13], 0.5), rubble(&[8, 13], 0.4)],
        floor: Ground { shine: 0.60, ..dry(16, Vec3::ONE) },
        ground: dry(16, rgb(0.3, 0.3, 0.3)),
        sky: day(&air),
        air,
        drift: Drift::Dust,
        critters: None,
        scenery: Some(around),
    }
}

// --- Around the assembly line --------------------------------------------------------------------

/// Where the steel flows, in tiles from the corner of the board.
const RIVER: Vec2 = Vec2::new(26.0, 28.0);

fn foundry_height(p: Vec2) -> f32 {
    if (RIVER.x..RIVER.y).contains(&p.x) { -1.05 } else { 0.0 }
}
fn in_river(p: Vec2) -> bool {
    (RIVER.x..RIVER.y).contains(&p.x)
}
/// Two tiles of steel that come down over the river, along -z.
fn steel_bridge(long: f32, wide: f32) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.0, -long / 2.0), v(wide / 2.0, 0.06, long / 2.0), 0.02, STILL, Paint::Iron, (0.2, 1.0));
    for k in 0..(long * 4.0) as usize {
        s.brick(v(0.0, 0.065, -(k as f32 + 0.5) / 4.0), v(wide / 2.0 - 0.16, 0.012, 0.035), 0.006, STILL, Paint::Chrome, (0.2, 0.9));
    }
    for side in [-1.0, 1.0] {
        hazard(&mut s, v(side * (wide / 2.0 - 0.06), 0.07, -long / 2.0), v(long / 2.0, 0.05, 0.07), Quat::from_rotation_y(PI / 2.0));
    }
    s
}
/// How far apart those that hang there are.
const APART: f32 = 2.4;
/// A row of robots that hang from a rail, without legs and without anybody at home yet.
fn unfinished(count: usize) -> Shape {
    let mut one = Shape::default();
    one.rod(v(0.0, 2.75, 0.0), v(0.0, 2.05, 0.0), (0.035, 0.035), 7, Paint::Chrome, (0.1, 1.0));
    one.brick(v(0.0, 2.80, 0.0), v(0.20, 0.10, 0.13), 0.03, STILL, Paint::Safety, (0.1, 1.0));
    one.brick(v(0.0, 1.72, 0.0), v(0.30, 0.25, 0.26), 0.07, STILL, Paint::Hull, (0.05, 1.0));
    one.brick(v(0.0, 1.74, 0.25), v(0.23, 0.09, 0.03), 0.02, STILL, Paint::Hollow, (0.0, 0.7));
    one.brick(v(0.0, 1.05, 0.0), v(0.40, 0.36, 0.28), 0.09, STILL, Paint::Hull, (0.05, 1.0));
    one.rod(v(0.0, 1.40, 0.0), v(0.0, 1.50, 0.0), (0.12, 0.12), 12, Paint::Iron, (0.1, 1.0));
    one.brick(v(0.0, 1.10, 0.275), v(0.22, 0.17, 0.02), 0.012, STILL, Paint::Iron, (0.1, 0.9));
    one.rod(v(0.0, 1.12, 0.28), v(0.0, 1.12, 0.32), (0.09, 0.08), 14, Paint::Facet, (0.2, 0.9));
    for side in [-1.0, 1.0] {
        one.ball(v(side * 0.47, 1.28, 0.0), Vec3::splat(0.14), STILL, 10, Paint::ToyOrange, (0.1, 1.0));
        one.rod(v(side * 0.50, 1.20, 0.0), v(side * 0.52, 0.80, 0.04), (0.075, 0.065), 10, Paint::Iron, (0.1, 1.0));
        one.rod(v(side * 0.52, 0.80, 0.04), v(side * 0.50, 0.50, 0.12), (0.085, 0.095), 10, Paint::Hull, (0.1, 1.0));
        // Cables where its legs will be.
        one.tube(&flow(&[(v(side * 0.15, 0.72, 0.0), 0.032), (v(side * 0.19, 0.52, 0.05), 0.030), (v(side * 0.12, 0.34, 0.0), 0.012)], 5), 7, even, glossy(if side > 0.0 { Paint::ToyRed } else { Paint::ToyBlue }));
    }
    let mut s = Shape::default();
    for k in 0..count {
        s.add(&one, on((k as f32 - (count - 1) as f32 / 2.0) * APART, 0.0, 0.0));
    }
    s
}
fn overhead_rail(long: f32) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 2.96, 0.0), v(long / 2.0, 0.07, 0.20), 0.02, STILL, Paint::Safety, (0.1, 1.0));
    s.brick(v(0.0, 3.10, 0.0), v(long / 2.0, 0.07, 0.05), 0.02, STILL, Paint::Coal, (0.1, 1.0));
    let posts = (long / 5.6).round() as usize;
    for k in 0..=posts {
        let x = -long / 2.0 + 0.3 + k as f32 * (long - 0.6) / posts as f32;
        s.brick(v(x, 1.55, -0.62), v(0.13, 1.55, 0.13), 0.03, STILL, Paint::Coal, (0.05, 0.9));
        s.rod(v(x, 2.55, -0.60), v(x, 2.98, -0.05), (0.06, 0.06), 8, Paint::Coal, (0.1, 1.0));
        hazard(&mut s, v(x, 0.42, -0.62), v(0.42, 0.14, 0.14), Quat::from_rotation_z(PI / 2.0));
    }
    s
}
/// Where the steel comes from: a huge ladle that hangs between two posts and tips over, towards +z.
fn ladle() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.brick(v(side * 2.05, 1.65, -0.4), v(0.30, 1.65, 0.46), 0.06, STILL, Paint::Coal, (0.05, 0.9));
        hazard(&mut s, v(side * 2.05, 0.35, 0.08), v(0.32, 0.30, 0.03), STILL);
        s.rod(v(side * 1.25, 2.45, -0.4), v(side * 2.42, 2.45, -0.4), (0.20, 0.20), 16, Paint::Iron, (0.1, 1.0));
        s.add(&cog(0.52, 0.09, 14, Paint::Brass), Transform::from_xyz(side * 2.45, 2.45, -0.4).with_rotation(Quat::from_rotation_z(PI / 2.0)));
    }
    let mut pot = Shape::default();
    pot.turned(&[(0.0, -1.10), (0.70, -1.05), (0.95, -0.85), (1.22, 0.62), (1.30, 0.70), (1.22, 0.76), (1.08, 0.70), (0.98, 0.30), (0.0, 0.30)], 34, |_, t, _, n| (if t > 0.82 { Paint::Coal } else { Paint::Iron }, lit(0.05, 0.95, n)));
    for y in [-0.35, 0.25] {
        hoop(&mut pot, v(0.0, y, 0.0), STILL, 1.10 + 0.15 * y, 0.07, Paint::Rust);
    }
    pot.brick(v(0.0, 0.62, 1.28), v(0.36, 0.09, 0.26), 0.04, Quat::from_rotation_x(-0.25), Paint::Coal, (0.05, 0.8));
    s.add(&pot, Transform::from_xyz(0.0, 2.45, -0.4).with_rotation(Quat::from_rotation_x(0.62)));
    s
}
/// What pours out of it, down to where it flows.
fn stream() -> Shape {
    let mut s = Shape::default();
    let lip = v(0.0, 2.05, 1.05);
    s.tube(&flow(&[(lip - v(0.0, -0.18, 0.7), 0.40), (lip, 0.34), (lip + v(0.0, -0.55, 0.36), 0.27), (lip + v(0.0, -1.6, 0.52), 0.25), (lip + v(0.0, -3.1, 0.56), 0.33)], 7), 16, |a, t| 1.0 + 0.07 * (a * 3.0 + t * 24.0).sin(), |_, _, _, _| (Paint::Mould, 1.0));
    s.sheet(26, 1, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let turn = Quat::from_rotation_x(0.62);
        v(0.0, 2.45, -0.4) + turn * polar(-a, 1.04 * t, 0.52)
    }, |_, _, _, _| (Paint::Mould, 1.0));
    s
}
/// It melts whatever goes in: a round tower with pipes round it, and fire behind its doors.
fn furnace() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (1.55, 0.0), (1.60, 0.12), (1.45, 0.25), (1.40, 1.25), (1.18, 2.05), (0.72, 2.65), (0.62, 3.20), (0.72, 3.25), (0.72, 3.36), (0.52, 3.36), (0.50, 3.1), (0.0, 3.1)], 40, |u, t, p, n| {
        let is_seam = (p.y * 2.2).fract() < 0.05 || (u * 16.0 + (p.y * 2.2).floor() * 0.5).fract() < 0.03;
        (if t > 0.90 { Paint::Coal } else { Paint::Rust }, lit(0.05, if is_seam { 0.45 } else { 0.95 }, n))
    });
    for (y, r) in [(0.42, 1.44), (1.28, 1.41), (2.06, 1.19)] {
        hoop(&mut s, v(0.0, y, 0.0), STILL, r, 0.085, Paint::Iron);
    }
    let ring: Vec<(Vec3, f32)> = (0..=36).map(|k| if k == 36 { 0.0 } else { k as f32 * TAU / 36.0 }).map(|a| (polar(a, 1.72, 1.62), 0.15)).collect();
    s.tube(&ring, 12, even, glossy(Paint::Machine));
    for k in 0..7 {
        let a = 0.2 + k as f32 * TAU / 7.0;
        s.rod(polar(a, 1.72, 1.62), polar(a, 1.40, 1.02), (0.075, 0.075), 9, Paint::Machine, (0.1, 1.0));
    }
    s.brick(v(0.0, 0.62, 1.38), v(0.52, 0.42, 0.14), 0.05, STILL, Paint::Iron, (0.1, 0.9));
    s
}
fn furnace_light() -> Shape {
    let mut s = Shape::default();
    for k in 0..5 {
        s.brick(v(-0.34 + 0.17 * k as f32, 0.62, 1.53), v(0.055, 0.30, 0.01), 0.004, STILL, Paint::Mould, (1.0, 1.0));
    }
    s.turned(&[(0.0, 3.16), (0.49, 3.16), (0.49, 3.12), (0.0, 3.12)], 18, |_, _, _, _| (Paint::Mould, 1.0));
    s
}
/// Where people once sat and looked after all of this.
fn control_desk() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.42, 0.0), v(1.55, 0.42, 0.42), 0.05, STILL, Paint::Machine, (0.05, 0.9));
    let turn = Quat::from_rotation_x(0.55);
    s.brick(v(0.0, 0.92, 0.12), v(1.55, 0.05, 0.42), 0.02, turn, Paint::Iron, (0.2, 1.0));
    let mut c = Chance::new(3431);
    for k in 0..22 {
        let at = v(-1.40 + 0.40 * (k / 3) as f32, 0.92, 0.12) + turn * v(c.range(-0.05, 0.05), 0.06, -0.24 + 0.24 * (k % 3) as f32);
        let paint = [Paint::ToyRed, Paint::Safety, Paint::ToyGreen, Paint::ToyBlue, Paint::Bone][(c.unit() * 5.0) as usize % 5];
        if k % 4 == 1 {
            s.rod(at, at + turn * v(0.0, 0.16, 0.05), (0.022, 0.018), 7, Paint::Chrome, (0.1, 1.0));
            s.ball(at + turn * v(0.0, 0.18, 0.05), Vec3::splat(0.045), STILL, 7, paint, (0.2, 1.0));
        } else {
            s.rod(at, at + turn * v(0.0, 0.05, 0.0), (0.065, 0.055), 10, paint, (0.2, 1.0));
        }
    }
    for x in [-0.95, 0.0, 0.95] {
        s.brick(v(x, 1.55, -0.30), v(0.42, 0.32, 0.10), 0.05, Quat::from_rotation_x(-0.15), Paint::Coal, (0.1, 0.9));
        s.rod(v(x, 0.8, -0.32), v(x, 1.3, -0.32), (0.06, 0.06), 8, Paint::Iron, (0.1, 1.0));
    }
    s
}
fn screens(which: usize) -> Shape {
    let mut s = Shape::default();
    let turn = Quat::from_rotation_x(-0.15);
    let x = -0.95 + 0.95 * which as f32;
    let at = |dx: f32, dy: f32| v(x, 1.55, -0.30) + turn * v(dx, dy, 0.115);
    match which {
        0 => (0..6).for_each(|k| { let high = 0.06 + 0.07 * ((k * 5) % 4) as f32; s.brick(at(-0.27 + 0.108 * k as f32, -0.20 + high), v(0.036, high, 0.004), 0.002, turn, Paint::Mould, (1.0, 1.0)) }),
        1 => {
            for side in [-1.0, 1.0] {
                s.brick(at(side * 0.14, 0.06), v(0.05, 0.07, 0.004), 0.002, turn, Paint::Mould, (1.0, 1.0));
            }
            s.brick(at(0.0, -0.13), v(0.16, 0.022, 0.004), 0.002, turn, Paint::Mould, (1.0, 1.0));
        }
        _ => (0..5).for_each(|k| s.brick(at(-0.06 + 0.05 * (k % 2) as f32, 0.18 - 0.09 * k as f32), v(0.24 - 0.05 * (k % 3) as f32, 0.018, 0.004), 0.002, turn, Paint::Mould, (1.0, 1.0))),
    }
    s
}
/// Trays with a robot's heads, that somebody has forgotten.
fn shelf_of_heads() -> Shape {
    let mut s = Shape::default();
    for y in [0.28, 1.12] {
        s.brick(v(0.0, y, 0.0), v(1.5, 0.045, 0.42), 0.012, STILL, Paint::Iron, (0.1, 1.0));
        for k in 0..4 {
            let at = v(-1.08 + 0.72 * k as f32, y + 0.29, 0.05);
            let turn = Quat::from_rotation_y(0.5 * ((k as f32 + y * 7.0) * 2.3).sin());
            s.brick(at, v(0.24, 0.22, 0.21), 0.06, turn, if (k + y as usize) % 3 == 0 { Paint::ToyOrange } else { Paint::Hull }, (0.05, 1.0));
            s.brick(at + turn * v(0.0, 0.02, 0.20), v(0.18, 0.075, 0.025), 0.02, turn, Paint::Hollow, (0.0, 0.7));
            for side in [-1.0, 1.0] {
                s.ball(at + turn * v(side * 0.085, 0.02, 0.215), v(0.042, 0.042, 0.02), turn, 7, Paint::Facet, (0.3, 0.8));
            }
        }
    }
    for x in [-1.48, 1.48] {
        for z in [-0.38, 0.38] {
            s.brick(v(x, 0.88, z), v(0.045, 0.88, 0.045), 0.01, STILL, Paint::Safety, (0.1, 1.0));
        }
    }
    s
}

/// Orange light from the steel, and blue dusk through the roof.
fn line() -> Draft {
    let air = Air {
        sun: Vec3::new(6.0, 8.0, 3.5),
        sunlight: rgb(1.0, 0.78, 0.56),
        lux: 430.0,
        above: rgb(0.32, 0.40, 0.70),
        around: rgb(0.58, 0.40, 0.34),
        below: rgb(0.30, 0.15, 0.07),
        strength: 74.0,
        smoke: rgb(0.28, 0.23, 0.21),
        exposure: 1.08,
        saturation: 1.08,
        vignette: 0.55,
    };
    let mut around = scenery((0..2).map(guard_rail).collect());
    around.gap = 0.22;
    around.fullness = 0.0;
    let row = overhead_rail(26.6);
    let robots = painted(row).and(unfinished(12).finish(), Skin::Painted, HERE, Some(Motion::Scroll { speed: 0.55, period: APART }));
    let pour = painted(ladle()).and(stream().finish(), Skin::Ember, HERE, None).shining(v(0.0, 1.6, 2.4), rgb(1.0, 0.46, 0.12), 130_000.0, 10.0);
    let tower = painted(furnace()).and(furnace_light().finish(), Skin::Ember, HERE, None).shining(v(0.0, 0.9, 2.3), rgb(1.0, 0.42, 0.10), 40_000.0, 7.0);
    let mut desk = painted(control_desk()).shining(v(0.0, 1.7, 0.7), rgb(0.35, 0.85, 1.0), 9_000.0, 3.5);
    for (k, neon) in [3, 1, 3].into_iter().enumerate() {
        desk = desk.and(screens(k).finish(), Skin::Neon(neon), HERE, None);
    }
    around.pieces = vec![
        placed(robots, vec2(11.2, 16.5), 0.0),
        placed(pour, vec2(26.5, 16.5), 2.4),
        Placed { size: 0.95, ..placed(tower, vec2(30.6, 13.6), 2.0) },
        Placed { turn: -PI / 2.0, ..placed(painted(robot_arm(Paint::ToyOrange, 0.9)), vec2(30.8, 3.4), 1.4) },
        Placed { turn: 0.2, size: 0.95, ..placed(desk, vec2(5.0, -2.0), 1.8) },
        Placed { size: 0.95, turn: -0.1, ..placed(painted(shelf_of_heads()), vec2(14.5, -2.1), 1.8) },
        Placed { size: 0.8, turn: 2.6, ..placed(painted(robot_arm(Paint::Safety, 1.1)), vec2(21.2, -2.2), 1.2) },
        Placed { size: 0.95, turn: 1.0, ..placed(painted(robot_arm(Paint::Safety, 0.5)), vec2(-1.9, 13.4), 1.5) },
        Placed { size: 0.9, turn: 0.5, ..placed(painted(motor()), vec2(-1.8, 1.4), 1.2) },
    ];
    let gate = Gate { model: painted(steel_bridge(2.45, 2.94)).raised(0.0), at: vec2(RIVER.y - 0.28, 7.0), turn: PI / 2.0, lifted: 0.95, covers: Rect::new(26.0, 6.0, 28.0, 9.0) };
    let press = painted(stamping_press()).and(stamp().finish(), Skin::Painted, HERE, Some(Motion::Bob(0.16)));
    around.land = Some(Land {
        beyond: Some(foundry_height),
        level: -0.42,
        depth: 1.05,
        bank: 0.10,
        flows: Some(in_river),
        decks: vec![],
        rocks: vec![((3, 3), press), ((2, 2), painted(motor()))],
        bridge: None,
        gate: Some(gate),
        speed: 0.0,
    });
    around.drop = 0.42;
    Theme {
        blocks: [painted(parts_bin()), painted(cogs()), painted(reel())],
        barriers: bulwarks::concrete_block(),
        hammered: painted(steel_box()),
        facing: Facing::Viewer,
        rubble: [rubble(&[13, 4], 0.4), rubble(&[4, 13], 0.6), rubble(&[3, 7], 0.3), rubble(&[13], 0.5), rubble(&[8, 13], 0.4)],
        floor: Ground { shine: 0.72, ..dry(17, Vec3::ONE) },
        ground: Ground { texture: None, tint: Vec3::ONE, shine: 0.4, params: Vec4::ZERO, look: Vec4::new(5.0, 330.0, 0.0, 0.0) },
        sky: day(&air),
        air,
        drift: Drift::Embers,
        critters: None,
        scenery: Some(around),
    }
}

// --- Around the core -----------------------------------------------------------------------------

/// The floor of the hall: at some places from left to right, from where to where it goes towards the back, in tiles from
/// the corner of the board.
const HALL: [[Vec2; 2]; 4] = [
    [Vec2::new(-1.9, 3.1), Vec2::new(-1.9, 13.9)],
    [Vec2::new(4.1, -1.7), Vec2::new(4.1, 18.7)],
    [Vec2::new(18.9, -1.7), Vec2::new(18.9, 18.7)],
    [Vec2::new(24.9, 3.1), Vec2::new(24.9, 13.9)],
];
/// The corners of it, once around.
fn hall_corners() -> Vec<Vec3> {
    let flat = |p: Vec2| v(p.x, 0.0, -p.y);
    HALL.iter().map(|[low, _]| flat(*low)).chain(HALL.iter().rev().map(|[_, high]| flat(*high))).collect()
}
/// What is below its edge: girders, and a curb with stripes.
fn hall_rim() -> Shape {
    let mut s = Shape::default();
    let corners = hall_corners();
    for (k, a) in corners.iter().enumerate() {
        let b = corners[(k + 1) % corners.len()];
        let (middle, way) = ((*a + b) / 2.0, b - *a);
        let turn = Quat::from_rotation_y((-way.z).atan2(way.x));
        let half = way.length() / 2.0;
        s.brick(middle - Vec3::Y * 0.36, v(half, 0.32, 0.12), 0.03, turn, Paint::Iron, (0.05, 0.9));
        s.brick(middle - Vec3::Y * 1.45, v(half, 0.16, 0.10), 0.03, turn, Paint::Iron, (0.0, 0.7));
        hazard(&mut s, middle + Vec3::Y * 0.02, v(half, 0.07, 0.10), turn);
        let struts = (half * 1.2).round() as usize;
        for i in 0..struts {
            let at = |t: f32, y: f32| *a + way * ((i as f32 + t) / struts as f32) + Vec3::Y * y;
            s.rod(at(0.0, -0.6), at(0.5, -1.35), (0.06, 0.06), 6, Paint::Rust, (0.0, 0.9));
            s.rod(at(0.5, -1.35), at(1.0, -0.6), (0.06, 0.06), 6, Paint::Rust, (0.0, 0.9));
        }
    }
    s
}
/// A tower of cabinets that rises out of the depth beside the floor.
fn tower_of_thought(seed: u32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    s.brick(v(0.0, -2.0, 0.0), v(1.30, 3.6, 0.95), 0.10, STILL, Paint::Boiler, (0.0, 0.9));
    for y in [-1.0, 0.25, 1.50] {
        s.brick(v(0.0, y, 0.0), v(1.38, 0.09, 1.02), 0.03, STILL, Paint::Iron, (0.1, 1.0));
    }
    for k in 0..14 {
        let y = -0.80 + 0.17 * k as f32;
        s.brick(v(0.0, y, 0.955), v(1.10, 0.055, 0.03), 0.012, STILL, Paint::Iron, (0.05, 0.8));
    }
    for side in [-1.0, 1.0] {
        let from = v(side * c.range(0.4, 1.0), 1.55, 0.2);
        s.tube(&flow(&[(from, 0.11), (from + v(side * 0.2, 0.6, 0.0), 0.11), (from + v(side * 0.95, 0.35, 0.15), 0.11), (from + v(side * 1.05, -1.8, 0.2), 0.11), (from + v(side * 1.05, -4.2, 0.2), 0.11)], 7), 10, even, glossy(if side > 0.0 { Paint::ToyRed } else { Paint::Rubber }));
    }
    spun(&mut s, on(0.0, 1.55, 0.0), &[(0.0, 0.0), (0.52, 0.0), (0.52, 0.12), (0.34, 0.22), (0.30, 0.55), (0.0, 0.58)], 24, Paint::Chrome);
    s
}
fn tower_light(seed: u32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    for k in 0..14 {
        for i in 0..10 {
            if c.unit() < 0.45 {
                s.brick(v(-0.95 + 0.21 * i as f32, -0.80 + 0.17 * k as f32, 0.992), v(0.062, 0.020, 0.006), 0.003, STILL, Paint::Mould, (1.0, 1.0));
            }
        }
    }
    hoop(&mut s, v(0.0, 1.90, 0.0), STILL, 0.35, 0.040, Paint::Mould);
    s
}
/// Its wall of glass eyes at the back: a gate as wide as the machine, with a ring that turns.
fn reactor() -> Shape {
    let mut s = Shape::default();
    let look = Quat::from_rotation_x(PI / 2.0);
    s.brick(v(0.0, -0.6, -0.65), v(3.2, 2.9, 0.50), 0.14, STILL, Paint::Boiler, (0.0, 0.85));
    let place = Transform::from_xyz(0.0, 1.05, -0.10).with_rotation(look);
    let mut frame = Shape::default();
    frame.turned(&[(1.18, -0.05), (1.62, -0.05), (1.66, 0.10), (1.52, 0.28), (1.26, 0.28), (1.18, 0.12)], 48, glossy(Paint::Iron));
    s.add(&frame, place);
    for k in 0..12 {
        let a = k as f32 * TAU / 12.0;
        s.ball(place * polar(a, 1.40, 0.28), Vec3::splat(0.075), STILL, 7, Paint::Chrome, (0.1, 1.0));
    }
    for side in [-1.0, 1.0] {
        for y in [-0.4, 0.6, 1.6] {
            s.tube(&flow(&[(v(side * 1.5, y, -0.1), 0.13), (v(side * 2.2, y + 0.12, 0.12), 0.13), (v(side * 2.9, y - 0.2, 0.05), 0.13), (v(side * 3.15, y - 1.4, -0.2), 0.13)], 6), 10, even, glossy(if y > 1.0 { Paint::Copper } else { Paint::Machine }));
        }
    }
    s
}
fn reactor_glow() -> Shape {
    let mut s = Shape::default();
    let place = Transform::from_xyz(0.0, 1.05, -0.12).with_rotation(Quat::from_rotation_x(PI / 2.0));
    let mut disc = Shape::default();
    disc.turned(&[(0.30, 0.06), (1.16, 0.0), (1.16, -0.04)], 40, |_, t, _, _| (Paint::Mould, 1.0 - 0.45 * t));
    s.add(&disc, place);
    s
}
/// The blades in front of it, like those of a turbine.
fn turbine() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.02), (0.36, 0.02), (0.34, 0.20), (0.18, 0.34), (0.0, 0.36)], 24, glossy(Paint::Chrome));
    for k in 0..9 {
        let a = k as f32 * TAU / 9.0;
        s.brick(polar(a, 0.74, 0.12), v(0.42, 0.018, 0.10), 0.008, Quat::from_rotation_y(-a) * Quat::from_rotation_x(0.6), Paint::Iron, (0.1, 1.0));
    }
    s
}
/// Glass with a robot in it that sleeps.
fn pod() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, -3.0), (0.72, -3.0), (0.72, 0.05), (0.82, 0.10), (0.82, 0.26), (0.66, 0.32), (0.0, 0.32)], 28, glossy(Paint::Iron));
    spun(&mut s, on(0.0, 2.05, 0.0), &[(0.0, 0.0), (0.66, 0.0), (0.82, 0.06), (0.82, 0.20), (0.50, 0.40), (0.0, 0.46)], 28, Paint::Iron);
    for k in 0..4 {
        let a = PI / 4.0 + k as f32 * PI / 2.0;
        s.rod(polar(a, 0.70, 0.25), polar(a, 0.70, 2.08), (0.045, 0.045), 8, Paint::Chrome, (0.1, 1.0));
    }
    s.brick(v(0.0, 1.55, 0.0), v(0.25, 0.21, 0.22), 0.06, STILL, Paint::Hull, (0.1, 1.0));
    s.brick(v(0.0, 1.57, 0.21), v(0.19, 0.07, 0.03), 0.02, STILL, Paint::Hollow, (0.0, 0.6));
    s.brick(v(0.0, 0.95, 0.0), v(0.32, 0.34, 0.22), 0.08, STILL, Paint::Hull, (0.1, 1.0));
    for side in [-1.0, 1.0] {
        s.rod(v(side * 0.38, 1.18, 0.0), v(side * 0.40, 0.62, 0.05), (0.09, 0.075), 10, Paint::Iron, (0.1, 1.0));
        s.rod(v(side * 0.15, 0.62, 0.0), v(side * 0.15, 0.32, 0.0), (0.09, 0.10), 10, Paint::Iron, (0.1, 1.0));
    }
    s
}
fn pod_light() -> Shape {
    let mut s = Shape::default();
    for y in [0.36, 2.02] {
        hoop(&mut s, v(0.0, y, 0.0), STILL, 0.60, 0.035, Paint::Mould);
    }
    for side in [-1.0, 1.0] {
        s.brick(v(side * 0.085, 1.57, 0.245), v(0.045, 0.022, 0.006), 0.004, STILL, Paint::Mould, (1.0, 1.0));
    }
    s
}
/// Pipes as thick as trees that come up from below, and end under the floor.
fn trunk(paint: Paint) -> Shape {
    let mut s = Shape::default();
    s.tube(&flow(&[(v(0.0, -6.5, 0.6), 0.52), (v(0.0, -2.0, 0.6), 0.52), (v(0.0, -0.75, 0.45), 0.52), (v(0.0, -0.45, -0.6), 0.52), (v(0.0, -0.45, -1.4), 0.52)], 8), 22, even, glossy(paint));
    for (y, z) in [(-3.4, 0.6), (-1.75, 0.6)] {
        hoop(&mut s, v(0.0, y, z), STILL, 0.55, 0.10, Paint::Iron);
    }
    s
}

/// Dark, red and blue, over a shaft that glows.
fn core() -> Draft {
    let air = Air {
        sun: Vec3::new(3.0, 9.0, 4.0),
        sunlight: rgb(0.66, 0.78, 1.0),
        lux: 420.0,
        above: rgb(0.26, 0.36, 0.74),
        around: rgb(0.44, 0.30, 0.50),
        below: rgb(0.34, 0.12, 0.05),
        strength: 66.0,
        smoke: rgb(0.20, 0.19, 0.25),
        exposure: 1.08,
        saturation: 1.12,
        vignette: 0.62,
    };
    let mut around = scenery((0..2).map(guard_rail).collect());
    around.gap = 0.24;
    around.fullness = 0.0;
    let tower = |seed: u32, neon: usize| {
        let colour = super::theme::NEON[neon];
        painted(tower_of_thought(seed)).and(tower_light(seed).finish(), Skin::Neon(neon), HERE, None).shining(v(0.0, 0.6, 2.0), colour, 16_000.0, 5.0)
    };
    let capsule = || painted(pod()).and(pod_light().finish(), Skin::Neon(1), HERE, None).shining(v(0.0, 1.2, 1.1), rgb(0.25, 0.65, 1.0), 12_000.0, 4.0);
    let gate = painted(reactor())
        .and(reactor_glow().finish(), Skin::Ember, HERE, None)
        .and(turbine().finish(), Skin::Painted, Transform::from_xyz(0.0, 1.05, -0.10).with_rotation(Quat::from_rotation_x(PI / 2.0)), Some(Motion::Spin(0.22)))
        .shining(v(0.0, 1.1, 1.9), rgb(1.0, 0.40, 0.10), 70_000.0, 9.0);
    around.pieces = vec![
        placed(painted(hall_rim()), CORNER, 0.0),
        placed(gate, vec2(11.0, 19.3), 0.0),
        placed(tower(3441, 1), vec2(5.6, 19.6), 0.0),
        placed(tower(3442, 2), vec2(16.4, 19.6), 0.0),
        Placed { turn: 0.6, ..placed(tower(3443, 2), vec2(-0.4, 17.6), 0.0) },
        Placed { turn: -0.6, ..placed(tower(3444, 1), vec2(22.4, 17.6), 0.0) },
        Placed { turn: 0.4, ..placed(capsule(), vec2(-3.4, 11.4), 0.0) },
        Placed { turn: 0.5, ..placed(capsule(), vec2(-3.4, 8.4), 0.0) },
        Placed { turn: 0.6, ..placed(capsule(), vec2(-3.4, 5.4), 0.0) },
        Placed { turn: -0.4, ..placed(capsule(), vec2(25.4, 11.4), 0.0) },
        Placed { turn: -0.5, ..placed(capsule(), vec2(25.4, 8.4), 0.0) },
        Placed { turn: -0.6, ..placed(capsule(), vec2(25.4, 5.4), 0.0) },
        placed(painted(trunk(Paint::ToyRed)), vec2(8.0, -2.9), 0.0),
        placed(painted(trunk(Paint::Machine)), vec2(11.0, -2.9), 0.0),
        placed(painted(trunk(Paint::ToyRed)), vec2(14.0, -2.9), 0.0),
        Placed { turn: -0.66, ..placed(painted(trunk(Paint::Machine)), vec2(0.0, -0.4), 0.0) },
        Placed { turn: 0.66, ..placed(painted(trunk(Paint::Machine)), vec2(22.0, -0.4), 0.0) },
    ];
    around.land = Some(furniture(vec![HALL.to_vec()], vec![((5, 5), painted(pedestal())), ((2, 2), painted(transformer()))]));
    around.drop = 6.5;
    Theme {
        blocks: [painted(boards()), painted(battery()), painted(parts_bin())],
        barriers: bulwarks::concrete_block(),
        hammered: painted(steel_box()),
        facing: Facing::Viewer,
        rubble: [rubble(&[2, 4], 0.8), rubble(&[13, 24], 0.4), rubble(&[13, 4], 0.4), rubble(&[13], 0.5), rubble(&[8, 13], 0.4)],
        floor: Ground { shine: 0.85, ..dry(18, Vec3::ONE) },
        ground: Ground { texture: None, tint: Vec3::ONE, shine: 0.4, params: Vec4::ZERO, look: Vec4::new(5.0, 70.0, 0.0, 0.0) },
        sky: day(&air),
        air,
        drift: Drift::Embers,
        critters: None,
        scenery: Some(around),
    }
}

/// Those after the first one.
pub fn drafts() -> Vec<Draft> {
    vec![line(), core()]
}

// --- Robot Works, for everybody against everybody ------------------------------------------------

/// How far behind the board the steel flows, from where to where.
const STEEL: [f32; 2] = [3.0, 4.7];

fn beside_the_line(rules: &Rules) -> Fitted {
    let size = arenas::size(rules);
    let count = ((size.x + 3.0) / APART).ceil() as usize;
    let rail = painted(overhead_rail(count as f32 * APART)).and(unfinished(count).finish(), Skin::Painted, HERE, Some(Motion::Scroll { speed: 0.55, period: APART }));
    let pieces = vec![placed(rail, vec2(size.x / 2.0 - 0.5, size.y + 1.1), 0.0)];
    let behind = size.y + STEEL[1] + 1.6;
    let mut spots = row(&[thing(0, 2.6), thing(1, 2.0).scaled(0.95), thing(3, 2.2)], vec2(-3.0, behind), vec2(size.x + 3.0, behind));
    let arm = |model: usize, turn: f32| thing(model, 1.4).scaled(0.95).turned(turn);
    spots.extend(row(&[arm(4, PI / 2.0), thing(6, 1.2).scaled(0.9).turned(0.5), arm(5, 1.0)], vec2(-2.4, 0.0), vec2(-2.4, size.y + 0.4)));
    spots.extend(row(&[arm(5, -PI / 2.0), thing(7, 1.2).scaled(0.9), arm(4, -1.0)], vec2(size.x + 2.4, 0.0), vec2(size.x + 2.4, size.y + 0.4)));
    spots.extend(row(&[thing(2, 1.8).scaled(0.95).turned(0.2), thing(8, 1.8).scaled(0.95).turned(-0.1), thing(6, 1.2).scaled(0.8).turned(2.0), arm(5, 2.6).scaled(0.8)], vec2(-1.0, -1.9), vec2(size.x + 1.0, -1.9)));
    spots.extend(arenas::aside(size, 6.4, 4.6, &[thing(3, 2.4), thing(8, 2.0), thing(7, 1.8), thing(2, 2.4).turned(0.3), thing(6, 1.6).turned(0.7), arm(5, 0.4)]));
    let beyond = move |p: Vec2| if (STEEL[0]..STEEL[1]).contains(&(p.y - size.y)) { -1.05 } else { 0.0 };
    Fitted { spots, pieces, beyond: Some(Box::new(beyond)), ..default() }
}

/// The assembly line.
pub fn arena() -> Draft {
    let mut desk = painted(control_desk()).shining(v(0.0, 1.7, 0.7), rgb(0.35, 0.85, 1.0), 9_000.0, 3.5);
    for (k, neon) in [3, 1, 3].into_iter().enumerate() {
        desk = desk.and(screens(k).finish(), Skin::Neon(neon), HERE, None);
    }
    let stock = vec![
        painted(ladle()).and(stream().finish(), Skin::Ember, HERE, None).shining(v(0.0, 1.6, 2.4), rgb(1.0, 0.46, 0.12), 130_000.0, 10.0),
        painted(furnace()).and(furnace_light().finish(), Skin::Ember, HERE, None).shining(v(0.0, 0.9, 2.3), rgb(1.0, 0.42, 0.10), 40_000.0, 7.0),
        desk,
        painted(stamping_press()).and(stamp().finish(), Skin::Painted, HERE, Some(Motion::Bob(0.16))),
        painted(robot_arm(Paint::ToyOrange, 0.9)),
        painted(robot_arm(Paint::Safety, 0.7)),
        painted(motor()),
        painted(transformer()),
        painted(shelf_of_heads()),
    ];
    let mut own = arenas::fitted(line(), stock, beside_the_line);
    own.scenery.as_mut().and_then(|s| s.land.as_mut()).expect("it has some").flows = Some(|_| true);
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for (name, shape) in [
            ("crate", crate_box()), ("drums", drums()), ("bin", parts_bin()), ("reel", reel()), ("cogs", cogs()), ("boards", boards()), ("battery", battery()), ("box", steel_box()),
            ("rail", guard_rail(1)),
        ] {
            shape.check_faces(name, 16_000);
        }
        for (name, shape) in [
            ("container", container(Paint::ToyBlue)), ("large press", stamping_press()), ("stamp", stamp()), ("motor", motor()), ("transformer", transformer()), ("pedestal", pedestal()), ("door", bay_door('2', 0.6)), ("its lamps", bay_lamps()),
            ("truck", truck_nose()), ("headlights", truck_lights()), ("arm", robot_arm(Paint::ToyOrange, 0.5)), ("forklift", forklift()), ("stack", stack(0)), ("tanks", tanks()), ("housing", ram_housing()), ("bridge", steel_bridge(2.4, 3.0)),
            ("robots", unfinished(12)), ("overhead", overhead_rail(26.0)), ("ladle", ladle()), ("stream", stream()), ("furnace", furnace()), ("fire", furnace_light()), ("desk", control_desk()), ("heads", shelf_of_heads()), ("rim", hall_rim()),
            ("tower", tower_of_thought(1)), ("lights", tower_light(1)), ("reactor", reactor()), ("glow", reactor_glow()), ("turbine", turbine()), ("pod", pod()), ("pod light", pod_light()), ("trunk", trunk(Paint::ToyRed)),
        ] {
            shape.check_faces(name, 60_000);
        }
        (0..3).for_each(|k| screens(k).check("screens"));
    }
}
