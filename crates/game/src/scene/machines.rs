//! What moves in the robot factory: belts, rams, the lift, cells and where they belong, gates made of light, and the
//! machine that runs all of it. Then its robots, and what there is to take. For what only stands there see
//! [`super::factory`].

use super::{
    creatures::{Limb, Parts},
    factory::{cog, hazard},
    foes::Doing,
    fx::{EMBER, Fx},
    kit::{Kit, Metal, turn_to},
    models::{STILL, polar, v},
    saurs::flow,
    shape::{Paint, Shape, lit, on_ball},
    stage::{Stage, heading, solid},
    toys::{even, glossy, hoop, on, spun},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{BELT_MS, Coop, Dir, GATE_WARNS_MS, GLOWS_MS, ItemKind, Level, Line, Overseer, Pos, SLUG_LASTS_MS, StrikeKind, Task, World as Rules, ray};
use std::{collections::{HashMap, HashSet}, f32::consts::{PI, TAU}};

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// --- Models --------------------------------------------------------------------------------------

/// A tile of a belt that runs along x.
fn belt() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.012, 0.0), v(0.50, 0.012, 0.37), 0.002, STILL, Paint::Rubber, (0.1, 0.8));
    for z in [-0.43, 0.43] {
        s.brick(v(0.0, 0.040, z), v(0.50, 0.040, 0.050), 0.012, STILL, Paint::Iron, (0.1, 1.0));
        for x in [-0.25, 0.25] {
            s.ball(v(x, 0.080, z), v(0.026, 0.014, 0.026), STILL, 6, Paint::Safety, (0.3, 1.0));
        }
    }
    s
}
/// It lies on the belt, and points along +x.
fn chevron() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.brick(v(0.0, 0.0, side * 0.115), v(0.170, 0.007, 0.048), 0.003, Quat::from_rotation_y(side * 0.80), Paint::Mould, (0.8, 1.0));
    }
    s
}
/// Three tiles wide, and what it hits with looks along +x, where the origin is.
fn ram_head() -> Shape {
    let mut s = Shape::default();
    s.brick(v(-0.42, 0.60, 0.0), v(0.40, 0.52, 1.44), 0.10, STILL, Paint::Iron, (0.05, 1.0));
    s.brick(v(-0.42, 1.10, 0.0), v(0.33, 0.05, 1.32), 0.03, STILL, Paint::Safety, (0.1, 1.0));
    for k in 0..5 {
        s.brick(v(-0.42, 1.155, -1.08 + 0.54 * k as f32), v(0.34, 0.008, 0.10), 0.003, Quat::from_rotation_y(0.45), Paint::Coal, (0.2, 0.9));
    }
    // Studs in front.
    for y in [0.36, 0.84] {
        for k in 0..6 {
            let z = -1.20 + 0.48 * k as f32;
            s.spike(v(-0.04, y, z), v(0.10, y, z), 0.13, Paint::Chrome, (0.1, 1.0));
        }
    }
    s
}
/// What pushes it, one unit long, along −x.
fn ram_rods() -> Shape {
    let mut s = Shape::default();
    for z in [-0.75, 0.75] {
        s.rod(v(-1.0, 0.62, z), v(0.0, 0.62, z), (0.19, 0.19), 18, Paint::Chrome, (0.05, 1.0));
    }
    s
}
/// Along the edges of where it goes, one unit long.
fn lane() -> Shape {
    let mut s = Shape::default();
    hazard(&mut s, v(0.5, 0.004, 0.0), v(0.5, 0.004, 0.045), STILL);
    s
}
/// Five by five, flush with the floor.
fn platform() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.014, 0.0), v(2.46, 0.014, 2.46), 0.004, STILL, Paint::Iron, (0.1, 0.8));
    for side in [-1.0, 1.0] {
        hazard(&mut s, v(0.0, 0.026, side * 2.36), v(2.46, 0.010, 0.085), STILL);
        hazard(&mut s, v(side * 2.36, 0.026, 0.0), v(2.28, 0.010, 0.085), Quat::from_rotation_y(PI / 2.0));
    }
    // An arrow that says where it goes.
    for z in [-0.55, 0.10, 0.75] {
        for side in [-1.0, 1.0] {
            s.brick(v(side * 0.52, 0.030, z), v(0.70, 0.006, 0.13), 0.003, Quat::from_rotation_y(-side * 0.60), Paint::Safety, (0.4, 1.0));
        }
    }
    s
}
/// What stands at each corner of it.
fn lift_post() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (0.20, 0.0), (0.20, 0.06), (0.12, 0.10), (0.11, 0.80), (0.15, 0.84), (0.15, 0.90), (0.0, 0.92)], 18, glossy(Paint::Machine));
    s
}
fn lamp() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.040, 0.0), v(0.17, 0.022, 0.085), 0.014, STILL, Paint::Mould, (1.0, 1.0));
    s
}
/// A cell: the frame around its light, about as high as a player's chest. It stands on its foot.
fn cell_frame() -> Shape {
    let mut s = Shape::default();
    for (y, turn) in [(0.0, 1.0), (0.46, -1.0)] {
        let place = if turn > 0.0 { on(0.0, y, 0.0) } else { on(0.0, y + 0.10, 0.0).with_rotation(Quat::from_rotation_x(PI)) };
        spun(&mut s, place, &[(0.0, 0.0), (0.150, 0.0), (0.170, 0.025), (0.170, 0.070), (0.135, 0.100), (0.0, 0.100)], 20, Paint::Iron);
        hoop(&mut s, v(0.0, y + 0.050, 0.0), STILL, 0.165, 0.020, Paint::Safety);
    }
    for k in 0..4 {
        let a = PI / 4.0 + k as f32 * PI / 2.0;
        s.rod(polar(a, 0.142, 0.07), polar(a, 0.142, 0.50), (0.018, 0.018), 7, Paint::Chrome, (0.1, 1.0));
    }
    s.tube(&flow(&[(v(-0.09, 0.55, 0.0), 0.020), (v(-0.07, 0.66, 0.0), 0.020), (v(0.07, 0.66, 0.0), 0.020), (v(0.09, 0.55, 0.0), 0.020)], 5), 7, even, glossy(Paint::Rubber));
    s
}
fn cell_light() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.09, 0.0), v(0.0, 0.47, 0.0), (0.105, 0.105), 18, Paint::Mould, (1.0, 1.0));
    s
}
/// Where one of them belongs.
fn socket() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.200, 0.0), (0.200, 0.020), (0.240, 0.045), (0.400, 0.045), (0.440, 0.015), (0.440, 0.0)], 30, glossy(Paint::Iron));
    s.turned(&[(0.0, 0.006), (0.205, 0.006), (0.205, 0.0)], 20, |_, _, _, _| (Paint::Hollow, 0.6));
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0;
        s.brick(polar(a, 0.33, 0.047), v(0.052, 0.006, 0.026), 0.003, Quat::from_rotation_y(-a), Paint::Safety, (0.4, 1.0));
    }
    s
}
fn socket_light() -> Shape {
    let mut s = Shape::default();
    hoop(&mut s, v(0.0, 0.050, 0.0), STILL, 0.250, 0.018, Paint::Mould);
    s
}
/// It stands at the end of a gate, and looks along −z.
fn emitter() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.08, 0.05), v(0.36, 0.08, 0.30), 0.03, STILL, Paint::Iron, (0.1, 0.9));
    s.brick(v(0.0, 0.58, 0.08), v(0.24, 0.46, 0.20), 0.05, STILL, Paint::Machine, (0.05, 1.0));
    hazard(&mut s, v(0.0, 1.06, 0.08), v(0.25, 0.05, 0.21), STILL);
    for y in GATE_AT {
        s.rod(v(0.0, y, -0.10), v(0.0, y, -0.21), (0.105, 0.085), 16, Paint::Iron, (0.1, 1.0));
        s.rod(v(0.0, y, -0.20), v(0.0, y, -0.225), (0.060, 0.058), 12, Paint::Facet, (0.5, 1.0));
    }
    s
}
/// How high the rays of a gate are.
const GATE_AT: [f32; 3] = [0.24, 0.52, 0.80];
/// What lies below a gate, a tile long.
fn threshold() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.006, 0.0), v(0.30, 0.006, 0.50), 0.002, STILL, Paint::Coal, (0.1, 0.7));
    for side in [-1.0, 1.0] {
        hazard(&mut s, v(side * 0.34, 0.010, 0.0), v(0.50, 0.008, 0.045), Quat::from_rotation_y(PI / 2.0));
    }
    s
}
/// Light, one unit long and wide, along z.
fn beam() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), (1.0, 1.0), 12, Paint::Mould, (1.0, 1.0));
    s
}

/// The overseer: its armour, with a mouth on each side.
fn hull() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.66, 0.0), v(1.62, 0.50, 1.62), 0.16, STILL, Paint::Boiler, (0.05, 0.95));
    s.turned(&[(1.62, 0.95), (1.58, 1.18), (1.30, 1.34), (1.22, 1.44), (1.05, 1.46), (1.05, 1.30), (0.0, 1.30)], 44, glossy(Paint::Iron));
    for k in 0..4 {
        let turn = Quat::from_rotation_y(k as f32 * PI / 2.0);
        let at = |x: f32, y: f32, z: f32| turn * v(x, y, z);
        // A frame of thick steel around a hole that everything ends in.
        for x in [-0.70, 0.70] {
            s.brick(at(x, 0.56, 1.98), v(0.20, 0.52, 0.46), 0.06, turn, Paint::Machine, (0.05, 1.0));
        }
        s.brick(at(0.0, 1.04, 1.98), v(0.92, 0.15, 0.48), 0.06, turn, Paint::Machine, (0.1, 1.0));
        hazard(&mut s, at(0.0, 1.04, 2.465), v(0.88, 0.085, 0.012), turn);
        s.brick(at(0.0, 0.45, 1.64), v(0.52, 0.44, 0.02), 0.004, turn, Paint::Hollow, (0.0, 0.5));
        s.brick(at(0.0, 0.03, 2.05), v(0.50, 0.03, 0.42), 0.01, turn, Paint::Rubber, (0.1, 0.8));
        // Between them, at the corners: fins that keep it cool, and pipes.
        let corner = Quat::from_rotation_y(k as f32 * PI / 2.0 + PI / 4.0);
        for i in 0..6 {
            s.brick(corner * v(-0.50 + 0.20 * i as f32, 0.62, 2.12), v(0.045, 0.48, 0.42), 0.015, corner, Paint::Iron, (0.05, 1.0));
        }
        s.tube(&flow(&[(corner * v(-0.75, 0.20, 2.10), 0.10), (corner * v(-0.78, 1.15, 2.0), 0.10), (corner * v(-0.45, 1.38, 1.55), 0.10), (corner * v(0.0, 1.35, 1.25), 0.10)], 7), 10, even, glossy(Paint::ToyRed));
        s.tube(&flow(&[(corner * v(0.75, 0.20, 2.10), 0.10), (corner * v(0.78, 1.15, 2.0), 0.10), (corner * v(0.45, 1.38, 1.55), 0.10), (corner * v(0.0, 1.35, 1.25), 0.10)], 7), 10, even, glossy(Paint::Copper));
    }
    for k in 0..16 {
        s.ball(polar((k as f32 + 0.5) * TAU / 16.0, 1.46, 1.27), Vec3::splat(0.055), STILL, 6, Paint::Chrome, (0.1, 1.0));
    }
    s
}
/// What glows in its mouths, in all of them.
fn throats() -> Shape {
    let mut s = Shape::default();
    for k in 0..4 {
        let turn = Quat::from_rotation_y(k as f32 * PI / 2.0);
        s.brick(turn * v(0.0, 0.42, 1.68), v(0.44, 0.34, 0.012), 0.004, turn, Paint::Mould, (1.0, 1.0));
    }
    s
}
/// Half of a door in front of a mouth that looks along +z: the upper one, with teeth. The origin is where they meet.
fn shutter() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.25, 0.0), v(0.50, 0.25, 0.07), 0.02, STILL, Paint::Iron, (0.05, 1.0));
    hazard(&mut s, v(0.0, 0.36, 0.075), v(0.48, 0.070, 0.010), STILL);
    for k in 0..5 {
        let x = -0.40 + 0.20 * k as f32;
        s.spike(v(x, 0.03, 0.0), v(x, -0.14, 0.0), 0.12, Paint::Chrome, (0.1, 1.0));
    }
    s
}
/// How large its eye is, and how far above its neck.
const EYE: f32 = 0.80;
const EYE_AT: f32 = 0.34;
/// Where its beams come out, in front and at the back, seen from its neck.
const MUZZLE: Vec3 = Vec3::new(0.0, 0.20, 1.34);

/// The ring around its eye, which turns with the beams.
fn turret() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.80, 0.0), (1.10, 0.0), (1.13, 0.05), (1.13, 0.26), (1.06, 0.36), (0.90, 0.40), (0.84, 0.34), (0.84, 0.0)], 46, |a, _, _, n| {
        (if (a * 24.0).fract() < 0.5 { Paint::Safety } else { Paint::Coal }, lit(0.1, 1.0, n))
    });
    for turn in [STILL, Quat::from_rotation_y(PI)] {
        let at = |x: f32, y: f32, z: f32| turn * v(x, y, z);
        s.brick(at(0.0, 0.20, 1.12), v(0.30, 0.17, 0.14), 0.05, turn, Paint::Machine, (0.1, 1.0));
        s.rod(at(0.0, 0.20, 1.18), at(0.0, 0.20, 1.40), (0.17, 0.13), 20, Paint::Iron, (0.1, 1.0));
        s.rod(at(0.0, 0.20, 1.39), at(0.0, 0.20, 1.41), (0.095, 0.090), 14, Paint::Facet, (0.6, 1.0));
        for x in [-0.36, 0.36] {
            s.ball(at(x, 0.22, 1.06), Vec3::splat(0.075), STILL, 9, Paint::Chrome, (0.1, 1.0));
        }
    }
    s
}
/// Its eye without what looks out of it. It never turns, so that everybody can see where it looks.
fn eyeball() -> Shape {
    let mut s = Shape::default();
    s.sheet(48, 26, |u, t| on_ball(u, t) * EYE, |u, t, _, n| {
        // Red veins that come up from below.
        let vein = (u * TAU * 9.0 + 0.9 * (t * 23.0).sin() + 0.5 * (t * 41.0 + u * 30.0).sin()).sin().abs();
        (if vein < 0.055 && t < 0.72 { Paint::Crimson } else { Paint::Hull }, lit(0.15, 1.0, n))
    });
    s
}
/// What lies on it, around +z: a ring, and the light in that.
fn iris() -> [Shape; 2] {
    let cap = |from: f32, to: f32, out: f32, paint: Paint| {
        let mut s = Shape::default();
        s.sheet(34, 6, |u, t| {
            let (a, wide) = (if u >= 1.0 { 0.0 } else { -u * TAU }, to + (from - to) * t);
            v(a.cos() * wide.sin(), a.sin() * wide.sin(), wide.cos()) * (EYE + out)
        }, |u, t, _, _| (paint, if (u * 17.0).fract() < 0.25 { 0.55 } else { 1.0 - 0.35 * t }));
        s
    };
    [cap(0.44, 0.56, 0.014, Paint::Coal), cap(0.0, 0.46, 0.010, Paint::Mould)]
}
/// In the middle of the iris.
fn slit() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, 0.0, EYE), v(0.135, 0.135, 0.035), STILL, 12, Paint::Hollow, (0.0, 0.2));
    s.ball(v(0.10, 0.13, EYE + 0.012), v(0.045, 0.045, 0.020), STILL, 8, Paint::Hull, (1.0, 1.0));
    s
}
/// A quarter of a ball that covers its eye from straight ahead, along +z, up to the top. It turns around x.
fn lid() -> Shape {
    let mut s = Shape::default();
    for is_inside in [false, true] {
        let r = EYE + if is_inside { 0.035 } else { 0.085 };
        s.sheet(30, 14, |u, t| {
            let (a, b) = ((if is_inside { 1.0 - u } else { u }) * PI, t * PI / 2.0);
            v(-a.cos(), a.sin() * b.sin(), a.sin() * b.cos()) * r
        }, |u, t, _, n| (if t > 0.90 { Paint::Safety } else { Paint::Machine }, lit(0.05, if (u * 8.0).fract() < 0.05 { 0.5 } else { 1.0 }, n)));
    }
    s
}
/// It comes down from the ceiling, and its tip is at the origin.
fn welder() -> Shape {
    let mut s = Shape::default();
    let (tip, wrist, elbow, top) = (v(0.0, 0.0, 0.0), v(0.0, 0.85, -0.12), v(0.0, 2.35, -1.15), v(0.0, 6.5, -1.35));
    s.rod(tip, v(0.0, 0.32, -0.05), (0.020, 0.075), 12, Paint::Copper, (0.1, 1.0));
    s.rod(v(0.0, 0.30, -0.05), wrist, (0.13, 0.15), 16, Paint::Iron, (0.1, 1.0));
    s.tube(&[(wrist, 0.11), (wrist.lerp(elbow, 0.5), 0.13), (elbow, 0.15)], 14, even, glossy(Paint::Safety));
    s.tube(&[(elbow, 0.15), (elbow.lerp(top, 0.4), 0.14), (top, 0.14)], 14, even, glossy(Paint::Safety));
    for (at, r) in [(wrist, 0.17), (elbow, 0.22)] {
        s.rod(at - Vec3::X * 0.26, at + Vec3::X * 0.26, (r, r), 20, Paint::Iron, (0.1, 1.0));
        for side in [-1.0, 1.0] {
            s.rod(at + Vec3::X * side * 0.25, at + Vec3::X * side * 0.30, (r * 0.6, r * 0.5), 14, Paint::Chrome, (0.1, 1.0));
        }
    }
    s.tube(&flow(&[(v(0.16, 0.45, -0.10), 0.035), (v(0.30, 1.2, -0.75), 0.035), (v(0.24, 2.5, -1.5), 0.035), (v(0.20, 4.5, -1.5), 0.035)], 7), 8, even, glossy(Paint::ToyRed));
    s
}
/// Molten slag on a tile.
fn puddle() -> Shape {
    let mut s = Shape::default();
    s.sheet(30, 3, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let r = (1.0 - t) * 0.46 * (1.0 + 0.09 * (a * 3.0).sin() + 0.05 * (a * 7.0).cos());
        polar(-a, r, 0.075 * (1.0 - (1.0 - t).powi(2))) * v(1.0, 1.0, -1.0)
    }, |_, t, _, _| (Paint::Mould, 0.55 + 0.45 * t));
    s
}

// --- Robots --------------------------------------------------------------------------------------

pub const SAW_EYES: super::invaders::Eyes = &[(0.085, 0.105, 0.160, 0.036)];
pub const DRONE_EYES: super::invaders::Eyes = &[(0.0, 0.0, 0.215, 0.062), (0.090, 0.055, 0.180, 0.022)];

/// A saw blade that lies flat, with its middle at the origin.
fn blade(radius: f32) -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, -0.012), (radius * 0.88, -0.012), (radius * 0.90, 0.0), (radius * 0.88, 0.012), (radius * 0.40, 0.012), (radius * 0.36, 0.030), (0.0, 0.034)], 28, glossy(Paint::Chrome));
    for k in 0..14 {
        let a = k as f32 * TAU / 14.0;
        s.spike(polar(a, radius * 0.86, 0.0), polar(a + 0.24, radius * 1.10, 0.0), radius * 0.17, Paint::Chrome, (0.1, 1.0));
    }
    s
}
/// It rolls on two tracks, and has a saw in front and one on each side.
pub fn sawbot() -> Parts {
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y, z);
    let mut body = Shape::default();
    body.brick(v(0.0, 0.0, 0.0), v(0.21, 0.13, 0.25), 0.05, STILL, Paint::ToyOrange, (0.05, 1.0));
    body.brick(v(0.0, 0.135, -0.03), v(0.17, 0.03, 0.19), 0.02, STILL, Paint::Iron, (0.1, 1.0));
    hazard(&mut body, v(0.0, -0.01, 0.255), v(0.19, 0.035, 0.010), STILL);
    // What holds the saws, and an exhaust.
    for side in [-1.0, 1.0] {
        body.rod(v(side * 0.12, -0.04, 0.12), v(side * 0.33, -0.04, 0.22), (0.045, 0.040), 9, Paint::Iron, (0.1, 1.0));
        body.rod(v(side * 0.12, 0.10, -0.22), v(side * 0.14, 0.30, -0.27), (0.032, 0.038), 9, Paint::Chrome, (0.1, 1.0));
    }
    body.rod(v(0.0, -0.04, 0.20), v(0.0, -0.04, 0.37), (0.050, 0.045), 9, Paint::Iron, (0.1, 1.0));
    let track = |side: f32| {
        let mut s = Shape::default();
        let path: Vec<(Vec3, f32)> = (0..=24).map(|k| if k == 24 { 0.0 } else { k as f32 * TAU / 24.0 }).map(|a| {
            let (y, z) = (0.075 * a.sin(), 0.075 * a.cos() + 0.20 * a.cos().signum() * (a.cos().abs() > 0.02) as u8 as f32);
            (v(0.0, y, z), 0.034)
        }).collect();
        s.tube(&path, 8, |a, t| 1.0 + 0.10 * (t * 150.0).sin() * a.cos().abs(), glossy(Paint::Rubber));
        s.brick(v(0.0, 0.0, 0.0), v(0.050, 0.060, 0.24), 0.02, STILL, Paint::Iron, (0.1, 0.9));
        for z in [-0.19, 0.0, 0.19] {
            s.rod(v(side * 0.03, 0.0, z), v(side * 0.068, 0.0, z), (0.052, 0.046), 12, Paint::Safety, (0.1, 1.0));
        }
        s
    };
    let mut head = Shape::default();
    head.brick(v(0.0, 0.10, 0.02), v(0.165, 0.105, 0.135), 0.045, STILL, Paint::Hull, (0.05, 1.0));
    head.brick(v(0.0, 0.105, 0.150), v(0.140, 0.052, 0.016), 0.012, STILL, Paint::Hollow, (0.0, 0.7));
    head.rod(v(0.0, -0.02, 0.0), v(0.0, 0.02, 0.0), (0.075, 0.075), 12, Paint::Iron, (0.1, 1.0));
    // A grille for a mouth, and lids that look angry.
    for k in 0..5 {
        head.brick(v(-0.072 + 0.036 * k as f32, 0.020, 0.152), v(0.010, 0.018, 0.008), 0.003, STILL, Paint::Coal, (0.1, 0.8));
    }
    for side in [-1.0, 1.0] {
        head.brick(v(side * 0.085, 0.155, 0.165), v(0.065, 0.016, 0.022), 0.006, Quat::from_rotation_z(side * 0.35), Paint::ToyOrange, (0.1, 1.0));
    }
    head.rod(v(0.10, 0.20, -0.04), v(0.13, 0.36, -0.08), (0.010, 0.006), 6, Paint::Chrome, (0.1, 1.0));
    head.ball(v(0.13, 0.37, -0.08), Vec3::splat(0.026), STILL, 7, Paint::ToyRed, (0.3, 1.0));
    vec![
        (body, Limb::Body, at(0.0, 0.25, 0.0)),
        (head, Limb::Head, at(0.0, 0.41, 0.0)),
        (track(-1.0), Limb::Leg(-1.0), at(-0.235, 0.11, -0.02)),
        (track(1.0), Limb::Leg(1.0), at(0.235, 0.11, -0.02)),
        (blade(0.145), Limb::Arm(-1.0), at(-0.36, 0.21, 0.24)),
        (blade(0.145), Limb::Arm(1.0), at(0.36, 0.21, 0.24)),
        (blade(0.190), Limb::Frill, at(0.0, 0.21, 0.44)),
    ]
}
/// A ball with one eye that hangs between two rotors, and shoots sparks.
pub fn drone() -> Parts {
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y, z);
    let mut head = Shape::default();
    head.sheet(30, 20, |u, t| on_ball(u, t) * v(0.205, 0.185, 0.205), |_, t, p, n| {
        (if (0.47..0.53).contains(&t) { Paint::Coal } else if p.y > 0.0 { Paint::Hull } else { Paint::Iron }, lit(0.05, 1.0, n))
    });
    let look = Quat::from_rotation_x(PI / 2.0);
    spun(&mut head, on(0.0, 0.0, 0.165).with_rotation(look), &[(0.070, 0.0), (0.108, 0.010), (0.108, 0.045), (0.078, 0.055), (0.070, 0.030), (0.0, 0.030)], 22, Paint::Iron);
    for side in [-1.0, 1.0] {
        head.rod(v(side * 0.10, -0.13, 0.05), v(side * 0.10, -0.15, 0.27), (0.028, 0.020), 9, Paint::Chrome, (0.1, 1.0));
        head.rod(v(side * 0.17, 0.05, 0.0), v(side * 0.40, 0.12, 0.0), (0.030, 0.024), 8, Paint::ToyOrange, (0.1, 1.0));
        hoop(&mut head, v(side * 0.42, 0.13, 0.0), STILL, 0.185, 0.020, Paint::Safety);
        head.rod(v(side * 0.42, 0.06, 0.0), v(side * 0.42, 0.14, 0.0), (0.036, 0.030), 9, Paint::Iron, (0.1, 1.0));
    }
    head.rod(v(0.0, 0.17, -0.04), v(0.0, 0.31, -0.08), (0.010, 0.006), 6, Paint::Chrome, (0.1, 1.0));
    head.ball(v(0.0, 0.32, -0.08), Vec3::splat(0.026), STILL, 7, Paint::ToyRed, (0.3, 1.0));
    let mut rotor = Shape::default();
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0;
        rotor.brick(polar(a, 0.085, 0.0), v(0.080, 0.005, 0.022), 0.002, Quat::from_rotation_y(-a) * Quat::from_rotation_x(0.25), Paint::Coal, (0.2, 1.0));
    }
    rotor.ball(Vec3::ZERO, v(0.026, 0.020, 0.026), STILL, 7, Paint::Chrome, (0.1, 1.0));
    vec![(head, Limb::Head, at(0.0, 0.56, 0.0)), (rotor.clone(), Limb::Arm(-1.0), at(-0.42, 0.715, 0.0)), (rotor, Limb::Arm(1.0), at(0.42, 0.715, 0.0))]
}
/// How their parts move.
pub fn pose_robot(is_drone: bool, limb: Limb, home: Transform, d: &Doing) -> Transform {
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    let mut to = home;
    if is_drone {
        let lean = 0.22 * d.moving - 0.30 * d.recoil + 0.10 * d.aims - 0.4 * d.hurt;
        let hangs = x(lean) * z(0.07 * (d.t * 2.1).sin() + 0.5 * d.hurt * (d.t * 40.0).sin());
        let high = v(0.0, 0.05 * (d.t * 2.7).sin(), -0.08 * d.recoil);
        // The rotors belong to the head, and lean with it.
        let middle = v(0.0, 0.56, 0.0);
        to.translation = middle + high + hangs * (home.translation - middle);
        to.rotation = match limb {
            Limb::Arm(s) => hangs * y(s * d.t * 34.0),
            _ => hangs * y(0.28 * (d.t * 0.9).sin() * (1.0 - d.aims)),
        };
        return to;
    }
    let shakes = 0.006 * (d.t * 47.0).sin() * (0.4 + d.moving);
    to.rotation = match limb {
        Limb::Body => x(-0.05 * d.moving + 0.16 * d.strike - 0.2 * d.hurt) * z(shakes * 2.0),
        Limb::Head => y(0.45 * (d.t * 1.7).sin() * (1.0 - d.strike)) * x(0.14 * d.strike - 0.3 * d.hurt),
        Limb::Arm(s) => y(s * d.t * 21.0),
        Limb::Frill => y(d.t * 26.0),
        _ => STILL,
    };
    if !matches!(limb, Limb::Leg(_)) {
        to.translation += v(0.0, shakes, 0.06 * d.strike);
    }
    to
}

// --- What there is to take, and to wear ----------------------------------------------------------

/// The relic of the factory, along −y as all of them: two rails with coils around them.
pub fn rail_gun() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.015, 0.0), v(0.022, 0.034, 0.050), 0.010, STILL, Paint::Rubber, (0.1, 1.0));
    s.brick(v(0.0, -0.030, 0.068), v(0.032, 0.085, 0.036), 0.012, STILL, Paint::Machine, (0.1, 1.0));
    for side in [-1.0, 1.0] {
        s.brick(v(side * 0.022, -0.205, 0.068), v(0.009, 0.115, 0.020), 0.004, STILL, Paint::Chrome, (0.1, 1.0));
    }
    for k in 0..3 {
        let place = v(0.0, -0.135 - 0.060 * k as f32, 0.068);
        hoop(&mut s, place, STILL, 0.040, 0.013, Paint::Copper);
    }
    s.brick(v(0.0, -0.015, 0.120), v(0.012, 0.050, 0.014), 0.005, STILL, Paint::Safety, (0.2, 1.0));
    s
}
/// What glows between its rails.
pub fn rail_light() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, -0.11, 0.068), v(0.0, -0.315, 0.068), (0.011, 0.008), 8, Paint::Mould, (1.0, 1.0));
    s.rod(v(-0.034, -0.01, 0.068), v(0.034, -0.01, 0.068), (0.020, 0.020), 10, Paint::Mould, (1.0, 1.0));
    s
}
/// Everybody wears a hard hat here.
pub fn hard_hat() -> Shape {
    let mut s = Shape::default();
    s.sheet(34, 12, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let r = 0.190 * if t >= 1.0 { 0.0 } else { (1.0 - t.powf(2.4)).sqrt() };
        polar(-a, r, 0.185 + 0.180 * t) * v(1.0, 1.0, -1.0)
    }, |_, _, _, n| (Paint::Canvas, lit(0.25, 1.0, n)));
    // Its brim, wider in front.
    for under in [false, true] {
        s.sheet(34, 2, |u, t| {
            let u = if under { 1.0 - u } else { u };
            let a = if u >= 1.0 || u <= 0.0 { 0.0 } else { u * TAU };
            let out = 0.022 + 0.062 * a.sin().max(0.0).powi(2);
            polar(a, 0.186 + out * t, 0.192 - 0.016 * t - if under { 0.012 } else { 0.0 })
        }, |_, _, _, n| (Paint::Canvas, if under { lit(0.0, 0.5, n) } else { lit(0.35, 1.0, n) }));
    }
    // Ridges along the top.
    for x in [-0.055, 0.0, 0.055] {
        let path: Vec<(Vec3, f32)> = (0..=12).map(|k| k as f32 / 12.0 * PI).map(|a| (v(x, 0.190 + (0.182 - x.abs() * 0.12) * a.sin(), -0.186 * a.cos()), if (0.2..2.95).contains(&a) { 0.013 } else { 0.004 })).collect();
        s.tube(&path, 7, even, |_, _, _, n| (Paint::Canvas, lit(0.35, 1.0, n)));
    }
    s
}
/// The lamp on it.
pub fn hat_lamp() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.262, 0.150), v(0.0, 0.262, 0.212), (0.048, 0.055), 16, Paint::Iron, (0.1, 1.0));
    s.rod(v(0.0, 0.262, 0.210), v(0.0, 0.262, 0.216), (0.043, 0.042), 14, Paint::Facet, (0.7, 1.0));
    s
}

// --- Showing them --------------------------------------------------------------------------------

pub struct Looks {
    belt: Handle<Mesh>,
    chevron: Handle<Mesh>,
    ram: Handle<Mesh>,
    rods: Handle<Mesh>,
    lane: Handle<Mesh>,
    platform: Handle<Mesh>,
    post: Handle<Mesh>,
    lamp: Handle<Mesh>,
    pub cell: [Handle<Mesh>; 2],
    socket: [Handle<Mesh>; 2],
    emitter: Handle<Mesh>,
    threshold: Handle<Mesh>,
    beam: Handle<Mesh>,
    hull: Handle<Mesh>,
    throats: Handle<Mesh>,
    shutter: Handle<Mesh>,
    turret: Handle<Mesh>,
    eyeball: Handle<Mesh>,
    iris: [Handle<Mesh>; 2],
    slit: Handle<Mesh>,
    lid: Handle<Mesh>,
    welder: Handle<Mesh>,
    puddle: Handle<Mesh>,
    cog: Handle<Mesh>,
    /// Not in use, nearly there, and on.
    off: Metal,
    amber: Metal,
    green: Metal,
    red: Metal,
    pub blue: Metal,
    /// Rays of light, and what is so hot that it is nearly white.
    ray: Metal,
    hot: Metal,
    slag: Metal,
    pub spark: Metal,
}
impl Looks {
    pub fn new(mesh: &mut impl FnMut(Shape) -> Handle<Mesh>, glow: &mut impl FnMut([f32; 3], f32, f32) -> Metal) -> Self {
        Looks {
            belt: mesh(belt()),
            chevron: mesh(chevron()),
            ram: mesh(ram_head()),
            rods: mesh(ram_rods()),
            lane: mesh(lane()),
            platform: mesh(platform()),
            post: mesh(lift_post()),
            lamp: mesh(lamp()),
            cell: [mesh(cell_frame()), mesh(cell_light())],
            socket: [mesh(socket()), mesh(socket_light())],
            emitter: mesh(emitter()),
            threshold: mesh(threshold()),
            beam: mesh(beam()),
            hull: mesh(hull()),
            throats: mesh(throats()),
            shutter: mesh(shutter()),
            turret: mesh(turret()),
            eyeball: mesh(eyeball()),
            iris: iris().map(&mut *mesh),
            slit: mesh(slit()),
            lid: mesh(lid()),
            welder: mesh(welder()),
            puddle: mesh(puddle()),
            cog: mesh(cog(0.62, 0.05, 16, Paint::Brass)),
            off: glow([0.10, 0.12, 0.14], 0.4, 6.0),
            amber: glow([1.0, 0.56, 0.06], 0.7, 300.0),
            green: glow([0.16, 1.0, 0.34], 0.6, 420.0),
            red: glow([1.0, 0.08, 0.03], 0.6, 620.0),
            blue: glow([0.16, 0.72, 1.0], 0.6, 700.0),
            ray: glow([1.0, 0.12, 0.05], 0.8, 1500.0),
            hot: glow([1.0, 0.62, 0.42], 1.0, 3600.0),
            slag: glow([1.0, 0.34, 0.05], 0.9, 800.0),
            spark: glow([0.45, 0.80, 1.0], 1.0, 2200.0),
        }
    }
}

#[derive(Component)]
pub struct Machine;

/// A straight piece of belt: where it begins, which way it runs, how long it is, and what moves on it.
struct Run {
    from: Pos,
    way: Dir,
    long: i32,
    arrows: Vec<Entity>,
}
struct Ram {
    /// Head and rods.
    parts: [Entity; 2],
    out: f32,
    /// Whether it has already hit something.
    has_hit: bool,
}
struct Boss {
    hull: Entity,
    throats: Entity,
    turret: Entity,
    eyeball: Entity,
    /// The ring around its iris, that itself, and what is in the middle.
    iris: [Entity; 3],
    lids: [Entity; 2],
    /// How far they are closed.
    sleepy: f32,
    /// Where it looks.
    look: Vec3,
    cog: Entity,
    /// The upper and the lower half of the door of each mouth.
    shutters: [[Entity; 2]; 4],
    /// Each beam, and what is in the middle of it.
    beams: [[Entity; 2]; 2],
    yaw: f32,
    open: f32,
    up: f32,
    hurt: f32,
    seen: i64,
}

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    stage: Option<u8>,
    runs: Vec<Run>,
    /// How far everything on the belts has gone.
    gone: f32,
    rams: Vec<Ram>,
    lamps: Vec<Entity>,
    is_lit: bool,
    /// Frame and light of those that lie there.
    cells: HashMap<Pos, [Entity; 2]>,
    /// The light around each socket, and the cell in it.
    sockets: Vec<(Entity, [Entity; 2], bool)>,
    gates: Vec<[Entity; 3]>,
    slugs: HashMap<i64, [Entity; 2]>,
    boss: Option<Boss>,
    welders: HashMap<u32, [Entity; 2]>,
    puddles: HashMap<(u32, Pos), Entity>,
    landed: HashSet<u32>,
}

type Places<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut MeshMaterial3d<StandardMaterial>), With<Machine>>;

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
        self.commands.spawn((Machine, solid(mesh(&kit.ideas.perils.machines), &kit.ideas.painted, place), ChildOf(self.root))).id()
    }
    fn put_light(&mut self, mesh: impl Fn(&Looks) -> &Handle<Mesh>, metal: impl Fn(&Looks) -> &Metal, place: Transform) -> Entity {
        let looks = &self.kit.ideas.perils.machines;
        self.commands.spawn((Machine, solid(mesh(looks), metal(looks), place), NotShadowCaster, ChildOf(self.root))).id()
    }
    fn chance(&mut self, per_second: f32) -> bool {
        self.fx.chance.unit() < self.stage.dt * per_second
    }
}
/// A ray from one place to another, as thick as this.
fn along(from: Vec3, to: Vec3, thick: f32) -> Transform {
    let way = to - from;
    Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z))).with_scale(v(thick, thick, way.length()))
}

pub fn follow(commands: Commands, mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, round: Res<Round>, kit: Res<Kit>, mut known: Local<Known>, places: Places) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let (level, stage_now) = rules.place();
    if level != Level::FactoryCoop {
        return;
    }
    let is_new = known.root != Some(root) || known.stage != Some(stage_now);
    if is_new {
        *known = Known { root: Some(root), stage: Some(stage_now), ..default() };
    }
    let known = &mut *known;
    let mut show = Show { commands, stage: &mut stage, fx: &mut fx, kit: &kit, root, places };
    if is_new {
        lay_belts(&mut show, rules, known);
    }
    run_belts(&mut show, rules, known);
    if let Some(coop) = &rules.coop {
        push(&mut show, rules, coop, known);
        charge(&mut show, coop, known);
    }
    carry(&mut show, rules, known);
    if let Some(line) = &rules.hazards.line {
        burn(&mut show, rules, line, known);
    }
    shoot(&mut show, rules, known);
    if let Some(boss) = rules.coop.as_ref().and_then(|c| c.overseer.as_ref()) {
        watch(&mut show, rules, boss, known);
    }
    weld(&mut show, rules, known);
    pour(&mut show, rules, known);
}

// --- Belts ---------------------------------------------------------------------------------------

fn lay_belts(show: &mut Show, rules: &Rules, known: &mut Known) {
    let way = |p: Pos| rules.square(p).and_then(|s| s.belt);
    for (from, way_there) in rules.squares().filter_map(|(p, s)| Some((p, s.belt?))) {
        let turn = Quat::from_rotation_y(turn_to(way_there) - PI / 2.0);
        let at = Transform::from_translation(show.stage.middle(from)).with_rotation(turn);
        show.put(|l| &l.belt, at);
        if way(from + way_there.opposite()) == Some(way_there) {
            continue;
        }
        let long = std::iter::successors(Some(from), |p| Some(*p + way_there)).take_while(|p| way(*p) == Some(way_there)).count() as i32;
        let arrows = (0..2 * long).map(|_| show.put_light(|l| &l.chevron, |l| &l.amber, NOWHERE)).collect();
        known.runs.push(Run { from, way: way_there, long, arrows });
    }
}
fn run_belts(show: &mut Show, rules: &Rules, known: &mut Known) {
    let Some(first) = known.runs.first() else { return };
    let is_turned = rules.belt(first.from) != Some(first.way);
    let pace = show.stage.dt * 1000.0 / BELT_MS as f32 * if is_turned { -1.0 } else { 1.0 };
    known.gone = (known.gone + pace).rem_euclid(1000.0);
    for run in &known.runs {
        let (start, way) = (show.stage.middle(run.from) - heading(run.way) * 0.5, heading(run.way));
        let turn = Quat::from_rotation_y(turn_to(run.way) - PI / 2.0 + if is_turned { PI } else { 0.0 });
        let long = run.long as f32;
        for (k, arrow) in run.arrows.iter().enumerate() {
            let at = (k as f32 * 0.5 + known.gone).rem_euclid(long);
            let size = (at.min(long - at) / 0.22).clamp(0.0, 1.0);
            set(&mut show.places, *arrow, Transform::from_translation(start + way * at + Vec3::Y * 0.030).with_rotation(turn).with_scale(v(size, 1.0, size)));
            let metal = if is_turned { &show.kit.ideas.perils.machines.red } else { &show.kit.ideas.perils.machines.amber };
            tint(&mut show.places, *arrow, metal);
        }
    }
}

// --- The loading bay -----------------------------------------------------------------------------

/// How far a ram comes out, and where it waits: a little outside of the board.
const REACH: f32 = 8.10;
const WAITS: f32 = 0.62;

fn push(show: &mut Show, rules: &Rules, coop: &Coop, known: &mut Known) {
    for (k, (area, way)) in coop.rams().enumerate() {
        let turn = Quat::from_rotation_y(turn_to(way) - PI / 2.0);
        let ahead = heading(way);
        let edge = if way == Dir::Right { area.from.x as f32 - 0.5 } else { area.to.x as f32 + 0.5 };
        let base = show.stage.place(vec2(edge, area.middle().y as f32));
        if known.rams.len() <= k {
            for side in [-1.5, 1.5] {
                show.put(|l| &l.lane, Transform::from_translation(base + v(0.0, 0.004, side)).with_rotation(turn).with_scale(v(8.0, 1.0, 1.0)));
            }
            let parts = [show.put(|l| &l.ram, NOWHERE), show.put(|l| &l.rods, NOWHERE)];
            known.rams.push(Ram { parts, out: 0.0, has_hit: false });
        }
        let ram = &mut known.rams[k];
        let strike = rules.strikes.iter().find(|s| s.kind == StrikeKind::Ram && s.area == area);
        let (mut shakes, was_out) = (Vec3::ZERO, ram.out);
        match strike {
            Some(s) if rules.now >= s.at => {
                ram.out = ((rules.now - s.at) as f32 / (s.ends() - s.at).max(1) as f32).min(1.0);
                if !std::mem::replace(&mut ram.has_hit, true) {
                    show.stage.thump(0.8);
                }
                if was_out < 1.0 && ram.out >= 1.0 {
                    show.stage.thump(0.9);
                    let front = base + ahead * 7.9;
                    show.fx.burst(front + Vec3::Y * 0.5, 40, 6.0, EMBER);
                    for _ in 0..18 {
                        let off = v(0.0, show.fx.chance.range(0.1, 0.9), show.fx.chance.range(-1.4, 1.4));
                        let away = show.fx.chance.direction();
                        show.fx.puff(front + off, ahead * 1.6 + away * 0.8, 0.20, 1.0, 0.5);
                    }
                }
            }
            Some(s) => {
                // It draws back, trembles, and lets off steam.
                let share = (rules.now - s.since) as f32 / (s.at - s.since) as f32;
                ram.has_hit = false;
                ram.out = -0.055 * smooth(share * 1.6);
                shakes = v(0.0, 0.012, 0.012) * (show.stage.clock * 71.0).sin() * share;
                let lamp = base - ahead * 0.4 + Vec3::Y * 1.5;
                show.stage.shine_little(lamp + ahead * 1.2, Vec3::new(1.0, 0.12, 0.05), 16_000.0 * (0.4 + 0.6 * (show.stage.clock * 16.0).sin().abs()), 4.0);
                if show.chance(70.0 * share) {
                    let side = if show.fx.chance.unit() < 0.5 { -1.0 } else { 1.0 };
                    let up = show.fx.chance.range(0.6, 1.8);
                    show.fx.puff(base - ahead * 0.9 + v(0.0, 0.9, side * 1.4), v(0.0, up, side * 1.1) + ahead * 0.8, 0.17, 0.9, 0.55);
                }
            }
            None => ram.out = ram.out.signum() * (ram.out.abs() - show.stage.dt * 0.62).max(0.0),
        }
        let front = base + ahead * (REACH * ram.out - WAITS) + shakes;
        let parts = ram.parts;
        set(&mut show.places, parts[0], Transform::from_translation(front).with_rotation(turn));
        set(&mut show.places, parts[1], Transform::from_translation(front - ahead * 0.8).with_rotation(turn).with_scale(v((REACH * ram.out).max(0.0) + 1.5, 1.0, 1.0)));
    }
}

/// How many lamps there are on each side of the lift.
const PER_SIDE: usize = 9;

fn charge(show: &mut Show, coop: &Coop, known: &mut Known) {
    let Some(lift) = &coop.lift else { return };
    let middle = show.stage.middle(lift.area.middle());
    // Clockwise, from the corner at the back on the left.
    let around = |t: f32| {
        let (side, share) = ((t * 4.0).floor(), (t * 4.0).fract() - 0.5);
        Quat::from_rotation_y(-side * PI / 2.0) * v(share * 4.5, 0.0, -2.10)
    };
    if known.lamps.is_empty() {
        show.put(|l| &l.platform, Transform::from_translation(middle));
        for (x, z) in [(-2.5, -2.5), (2.5, -2.5), (2.5, 2.5), (-2.5, 2.5)] {
            show.put(|l| &l.post, Transform::from_translation(middle + v(x, 0.0, z)));
        }
        known.lamps = (0..4 * PER_SIDE)
            .map(|k| {
                let t = (k as f32 + 0.5) / (4 * PER_SIDE) as f32;
                let turn = Quat::from_rotation_y(-(t * 4.0).floor() * PI / 2.0);
                show.put_light(|l| &l.lamp, |l| &l.off, Transform::from_translation(middle + around(t)).with_rotation(turn))
            })
            .collect();
    }
    let (share, is_full) = (lift.charged(), lift.is_full());
    let beat = (show.stage.clock * 4.0).fract();
    let charges = lift.crew > 0 && !lift.is_blocked && !is_full;
    let looks = &show.kit.ideas.perils.machines;
    let count = known.lamps.len() as f32;
    for (k, lamp) in known.lamps.iter().enumerate() {
        let is_on = (k as f32) < share * count;
        let is_next = (k as f32) < share * count + 1.0;
        let metal = if is_full {
            &looks.green
        } else if lift.is_blocked && beat < 0.5 {
            &looks.red
        } else if is_on || is_next && charges && beat < 0.5 {
            if charges { &looks.green } else { &looks.amber }
        } else {
            &looks.off
        };
        tint(&mut show.places, *lamp, metal);
    }
    let colour = if lift.is_blocked { Vec3::new(1.0, 0.15, 0.06) } else if charges || is_full { Vec3::new(0.25, 1.0, 0.42) } else { Vec3::new(1.0, 0.66, 0.20) };
    let strong = if is_full { 60_000.0 } else { 9_000.0 + 22_000.0 * share };
    for (x, z) in [(-1.7, -1.7), (1.7, 1.7)] {
        show.stage.shine_little(middle + v(x, 1.4, z), colour, strong * 0.5, 4.5);
    }
    let rate = if is_full { 260.0 } else if charges { 26.0 + 60.0 * share } else { 0.0 };
    if show.chance(rate) {
        let at = show.fx.chance.unit();
        let up = show.fx.chance.range(1.6, 3.4) * if is_full { 2.2 } else { 1.0 };
        show.fx.spark(middle + around(at) + Vec3::Y * 0.1, Vec3::Y * up, 0.8, 0.030, colour * 15.0);
    }
    if is_full && !std::mem::replace(&mut known.is_lit, true) {
        show.stage.thump(0.7);
        (0..70).for_each(|k| {
            let away = around(k as f32 / 70.0);
            show.fx.burst(middle + away + Vec3::Y * 0.2, 1, 5.0, colour * 14.0);
        });
    }
}

// --- Cells and gates -----------------------------------------------------------------------------

/// Those that lie there.
fn carry(show: &mut Show, rules: &Rules, known: &mut Known) {
    let is_cell = |p: Pos| rules.square(p).is_some_and(|s| s.item.kind == ItemKind::PowerCell);
    known.cells.retain(|pos, both| is_cell(*pos) || { both.iter().for_each(|e| show.commands.entity(*e).despawn()); false });
    let lying: Vec<Pos> = rules.squares().map(|(p, _)| p).filter(|p| is_cell(*p)).collect();
    for pos in lying {
        let at = show.stage.middle(pos);
        if !known.cells.contains_key(&pos) {
            let both = [show.put(|l| &l.cell[0], NOWHERE), show.put_light(|l| &l.cell[1], |l| &l.blue, NOWHERE)];
            known.cells.insert(pos, both);
        }
        let t = show.stage.clock * 2.2 + (pos.x * 3 + pos.y) as f32;
        let place = Transform::from_translation(at + Vec3::Y * (0.20 + 0.06 * t.sin())).with_rotation(Quat::from_rotation_y(t * 0.6) * Quat::from_rotation_z(0.16)).with_scale(Vec3::splat(1.35));
        for part in known.cells[&pos] {
            set(&mut show.places, part, place);
        }
        show.stage.shine_little(at + Vec3::Y * 1.1, Vec3::new(0.20, 0.72, 1.0), 15_000.0, 3.2);
        if show.chance(16.0) {
            let a = show.fx.chance.range(0.0, TAU);
            show.fx.spark(at + polar(a, 0.40, 0.05), Vec3::Y * 2.4, 0.8, 0.028, Vec3::new(3.0, 12.0, 18.0));
        }
    }
}

fn burn(show: &mut Show, rules: &Rules, line: &Line, known: &mut Known) {
    // Not every line has sockets.
    if known.gates.is_empty() {
        for (pos, since) in &line.sockets {
            let at = Transform::from_translation(show.stage.middle(*pos));
            show.put(|l| &l.socket[0], at);
            let ring = show.put_light(|l| &l.socket[1], |l| &l.amber, at);
            let cell = [show.put(|l| &l.cell[0], NOWHERE), show.put_light(|l| &l.cell[1], |l| &l.blue, NOWHERE)];
            known.sockets.push((ring, cell, since.is_some()));
        }
        for gate in &line.gates {
            for pos in gate.tiles() {
                show.put(|l| &l.threshold, Transform::from_translation(show.stage.middle(pos)));
            }
            let (low, high) = (show.stage.middle(gate.from), show.stage.middle(gate.to));
            show.put(|l| &l.emitter, Transform::from_translation(low + Vec3::Z * 0.80));
            show.put(|l| &l.emitter, Transform::from_translation(high - Vec3::Z * 0.80).with_rotation(Quat::from_rotation_y(PI)));
            known.gates.push(GATE_AT.map(|_| show.put_light(|l| &l.beam, |l| &l.ray, NOWHERE)));
        }
    }
    let is_awaited = rules.players.iter().any(|p| p.carries);
    let beat = 0.5 + 0.5 * (show.stage.clock * 6.0).sin();
    for ((pos, since), (ring, cell, was_full)) in line.sockets.iter().zip(&mut known.sockets) {
        let at = show.stage.middle(*pos);
        let grown = if since.is_none() && is_awaited { 1.0 + 0.16 * beat } else { 1.0 };
        set(&mut show.places, *ring, Transform::from_translation(at).with_scale(v(grown, 1.0, grown)));
        let looks = &show.kit.ideas.perils.machines;
        tint(&mut show.places, *ring, if since.is_some() { &looks.green } else { &looks.amber });
        let Some(since) = since else {
            show.stage.shine_little(at + Vec3::Y * 0.9, Vec3::new(1.0, 0.62, 0.16), if is_awaited { 8_000.0 + 14_000.0 * beat } else { 5_000.0 }, 2.6);
            if is_awaited && show.chance(20.0) {
                let a = show.fx.chance.range(0.0, TAU);
                show.fx.spark(at + polar(a, 0.30, 0.05), Vec3::Y * 3.4, 0.7, 0.030, Vec3::new(18.0, 11.0, 2.5));
            }
            continue;
        };
        // It sinks in and turns until it locks.
        let t = ((rules.now - since) as f32 / 550.0).clamp(0.0, 1.0);
        let place = Transform::from_translation(at + Vec3::Y * (0.55 * (1.0 - smooth(t)) - 0.16)).with_rotation(Quat::from_rotation_y(3.0 * (1.0 - t))).with_scale(Vec3::splat(1.25));
        let both = *cell;
        both.into_iter().for_each(|e| set(&mut show.places, e, place));
        show.stage.shine_little(at + Vec3::Y * 1.0, Vec3::new(0.20, 0.80, 1.0), 14_000.0, 3.2);
        if !std::mem::replace(was_full, true) {
            show.fx.burst(at + Vec3::Y * 0.4, 46, 5.0, Vec3::new(4.0, 16.0, 24.0));
            show.stage.thump(0.35);
        }
    }

    // --- The gates ---
    let time = rules.now - rules.hazards.since;
    for (k, (gate, rays)) in line.gates.iter().zip(&known.gates).enumerate() {
        let (from, to) = (show.stage.middle(gate.from) + Vec3::Z * 0.58, show.stage.middle(gate.to) - Vec3::Z * 0.58);
        let (burns, left) = (line.burns(k, time), line.burns_in(k, time));
        let warns = !burns && left < GATE_WARNS_MS;
        let flicker = (show.stage.clock * 60.0).sin();
        let thick = if burns { 0.040 + 0.006 * flicker } else if warns && flicker > 0.0 { 0.009 } else { 0.0 };
        for (ray, y) in rays.iter().zip(GATE_AT) {
            let up = Vec3::Y * y;
            set(&mut show.places, *ray, if thick > 0.0 { along(from + up, to + up, thick) } else { NOWHERE });
        }
        if thick == 0.0 {
            continue;
        }
        let strong = if burns { 17_000.0 } else { 3_500.0 };
        for i in 0..4 {
            let at = from.lerp(to, (i as f32 + 0.5) / 4.0);
            show.stage.shine_little(at + Vec3::Y * 0.7, Vec3::new(1.0, 0.15, 0.06), strong, 4.0);
        }
        if burns && show.chance(26.0) {
            let at = from.lerp(to, show.fx.chance.unit());
            let away = show.fx.chance.direction() * 1.2;
            show.fx.spark(at + Vec3::Y * 0.3, away + Vec3::Y, 0.4, 0.020, EMBER);
        }
    }
}

/// What the rail gun leaves behind.
fn shoot(show: &mut Show, rules: &Rules, known: &mut Known) {
    known.slugs.retain(|since, both| rules.slugs.iter().any(|s| s.since == *since) || { both.iter().for_each(|e| show.commands.entity(*e).despawn()); false });
    for slug in &rules.slugs {
        let way = heading(slug.dir);
        let from = show.stage.middle(slug.from) + way * 0.45 + Vec3::Y * 0.50;
        let to = show.stage.middle(slug.to) + way * 0.45 + Vec3::Y * 0.50;
        let share = ((rules.now - slug.since) as f32 / SLUG_LASTS_MS as f32).clamp(0.0, 1.0);
        if !known.slugs.contains_key(&slug.since) {
            let both = [show.put_light(|l| &l.beam, |l| &l.blue, NOWHERE), show.put_light(|l| &l.beam, |l| &l.hot, NOWHERE)];
            known.slugs.insert(slug.since, both);
            show.stage.thump(0.5);
            show.fx.burst(to, 40, 6.0, Vec3::new(6.0, 16.0, 26.0));
            // Rings around the way that it took.
            let steps = ((to - from).length() * 9.0) as usize;
            for k in 0..steps {
                let a = k as f32 * 0.8;
                let across = Quat::from_rotation_arc(Vec3::Z, way) * v(a.cos(), a.sin(), 0.0);
                show.fx.spark(from.lerp(to, k as f32 / steps.max(1) as f32) + across * 0.12, across * 0.7, 0.6, 0.022, Vec3::new(3.0, 12.0, 20.0));
            }
        }
        let [outer, inner] = known.slugs[&slug.since];
        let thin = (1.0 - share).powi(2);
        set(&mut show.places, outer, along(from, to, 0.090 * thin));
        set(&mut show.places, inner, along(from, to, 0.036 * thin));
        for i in 0..3 {
            show.stage.shine_little(from.lerp(to, i as f32 / 2.0) + Vec3::Y * 0.4, Vec3::new(0.35, 0.75, 1.0), 32_000.0 * thin, 4.0);
        }
    }
}

// --- The overseer --------------------------------------------------------------------------------

fn watch(show: &mut Show, rules: &Rules, o: &Overseer, known: &mut Known) {
    let middle = show.stage.middle(o.body.middle());
    let (now, clock) = (rules.now, if rules.are_foes_held() { show.stage.foes_clock } else { show.stage.clock });
    if known.boss.is_none() {
        let hull = show.put(|l| &l.hull, Transform::from_translation(middle));
        known.boss = Some(Boss {
            hull,
            throats: show.put_light(|l| &l.throats, |l| &l.slag, NOWHERE),
            turret: show.put(|l| &l.turret, NOWHERE),
            eyeball: show.put(|l| &l.eyeball, NOWHERE),
            iris: [show.put(|l| &l.iris[0], NOWHERE), show.put_light(|l| &l.iris[1], |l| &l.off, NOWHERE), show.put(|l| &l.slit, NOWHERE)],
            lids: [(); 2].map(|_| show.put(|l| &l.lid, NOWHERE)),
            sleepy: 1.0,
            look: Vec3::Y,
            cog: show.put(|l| &l.cog, NOWHERE),
            shutters: [(); 4].map(|_| [(); 2].map(|_| show.put(|l| &l.shutter, NOWHERE))),
            beams: [(); 2].map(|_| [show.put_light(|l| &l.beam, |l| &l.ray, NOWHERE), show.put_light(|l| &l.beam, |l| &l.hot, NOWHERE)]),
            yaw: 0.0,
            open: 0.0,
            up: 0.0,
            hurt: 0.0,
            seen: o.hurt_at,
        });
    }
    let Some(boss) = &mut known.boss else { return };
    let dt = show.stage.dt;
    let is_dead = o.health <= 0;
    let died = rules.coop.as_ref().and_then(|c| c.outcome).filter(|e| e.is_won).map(|e| (now - e.at) as f32 / 1000.0);

    // --- What it feels ---
    if o.hurt_at != boss.seen {
        let is_later = o.hurt_at > boss.seen && now - o.hurt_at < 400;
        boss.seen = o.hurt_at;
        if is_later {
            boss.hurt = 1.0;
            show.stage.thump(0.7);
            show.fx.burst(middle + Vec3::Y * 1.6, 60, 7.0, EMBER);
            for way in Dir::ALL {
                // It cannot keep all of that inside.
                let mouth = middle + heading(way) * 2.4 + Vec3::Y * 0.45;
                show.fx.explosion(mouth, 0.34, 0.05, false);
                for _ in 0..7 {
                    let off = show.fx.chance.direction() * 0.5;
                    show.fx.puff(mouth, heading(way) * 1.8 + off, 0.22, 1.2, 0.5);
                }
            }
        }
    }
    boss.hurt = (boss.hurt - show.stage.dt * 2.4).max(0.0);
    let glides = |from: f32, to: f32, pace: f32| from + (to - from) * (1.0 - (-dt * pace).exp());
    boss.open = glides(boss.open, f32::from(u8::from(!is_dead && matches!(o.task, Task::Eats | Task::Spits))), 9.0);
    boss.up = glides(boss.up, if is_dead { 0.25 } else { f32::from(u8::from(o.task != Task::Chews)) }, 5.0);
    let bulge = 1.0 + 0.045 * boss.hurt * (show.stage.clock * 50.0).sin();
    let shudder = v((show.stage.clock * 83.0).sin(), 0.0, (show.stage.clock * 71.0).cos()) * 0.05 * boss.hurt;
    set(&mut show.places, boss.hull, Transform::from_translation(middle + shudder).with_scale(v(bulge, 2.0 - bulge, bulge)));
    set(&mut show.places, boss.throats, Transform::from_translation(middle).with_scale(if is_dead { Vec3::ZERO } else { Vec3::ONE }));
    let is_spitting = o.has_turned_belts();
    let hot = if is_spitting { 1.0 } else if o.task == Task::Chews { 0.7 } else { 0.35 };
    let looks = &show.kit.ideas.perils.machines;
    tint(&mut show.places, boss.throats, if is_spitting || o.task == Task::Chews { &looks.slag } else { &looks.red });
    for (way, pair) in Dir::ALL.into_iter().zip(boss.shutters) {
        let turn = Quat::from_rotation_y(turn_to(way));
        // The lower half is the upper one upside down.
        for (half, sign) in pair.into_iter().zip([1.0f32, -1.0]) {
            let flip = if sign > 0.0 { STILL } else { Quat::from_rotation_z(PI) };
            let y = 0.46 + sign * 0.52 * boss.open;
            let place = Transform::from_translation(middle + shudder + turn * v(0.0, y, 2.30 - 0.12 * boss.open)).with_rotation(turn * flip).with_scale(v(1.0, 1.0 - 0.55 * boss.open, 1.0));
            set(&mut show.places, half, place);
        }
        if !is_dead {
            show.stage.shine_little(middle + heading(way) * 3.1 + Vec3::Y * 0.7, Vec3::new(1.0, 0.32, 0.08), 26_000.0 * hot, 3.6);
        }
    }

    // --- Where it looks ---
    let ways: Vec<Vec3> = o.beams().map(|a| { let (x, y) = ray(a); v(x as f32, 0.0, -y as f32).normalize_or(Vec3::X) }).collect();
    let yaw = if o.task == Task::Wakes || is_dead { boss.yaw + dt * if is_dead { 0.0 } else { 1.5 } } else { ways[0].x.atan2(ways[0].z) };
    boss.yaw = yaw;
    let sinks = 0.62 * (1.0 - boss.up);
    let falls = died.map_or(0.0, |s| smooth(s / 0.7));
    let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.32 * falls + 0.22 * boss.hurt * (show.stage.clock * 37.0).sin()) * Quat::from_rotation_z(0.24 * falls);
    let neck = middle + shudder + v(0.0, 1.32 - sinks, 0.0);
    set(&mut show.places, boss.turret, Transform::from_translation(neck).with_rotation(turn));
    set(&mut show.places, boss.cog, Transform::from_translation(middle + Vec3::Y * 1.42).with_rotation(Quat::from_rotation_y(yaw * 2.0)).with_scale(v(1.95, 1.0, 1.95)));
    let glows = o.is_open() && !is_dead;
    let burns = o.burns(now) && !is_dead;
    let share = ((now - o.since) as f32 / GLOWS_MS as f32).clamp(0.0, 1.0);
    let looks = &show.kit.ideas.perils.machines;
    let hot = if is_dead { &looks.off } else if burns { &looks.hot } else if o.is_angry() { &looks.red } else { &looks.amber };
    // It looks where its first beam goes, but never so far down that nobody could see it from above.
    let aim = if is_dead { v(0.25, 0.6, 0.6) } else if o.task == Task::Eats { ways[0] * 0.95 + v(0.0, 0.75, 0.42) } else { v(0.55 * (clock * 1.3).sin(), 0.9, 0.55 + 0.3 * (clock * 0.9).cos()) };
    boss.look = boss.look.lerp(aim.normalize(), 1.0 - (-dt * 7.0).exp()).normalize_or(Vec3::Y);
    let blinks = f32::from(u8::from((clock * 0.37).fract() < 0.035));
    let closed = if is_dead { 0.62 } else { match o.task { Task::Wakes => 1.0 - share, Task::Chews => 1.0, _ if boss.hurt > 0.0 => 0.8, _ if o.is_angry() => 0.36, _ => blinks } };
    boss.sleepy = glides(boss.sleepy, closed, 14.0);
    let eye = neck + turn * v(0.0, EYE_AT, 0.0);
    let looking = Quat::from_rotation_arc(Vec3::Z, boss.look);
    set(&mut show.places, boss.eyeball, Transform::from_translation(eye));
    let grown = if glows && !burns { 0.94 + 0.10 * share } else { 1.0 };
    for (part, size) in boss.iris.into_iter().zip([1.0, 1.0, grown]) {
        set(&mut show.places, part, Transform::from_translation(eye).with_rotation(looking).with_scale(v(size, size, 1.0)));
    }
    tint(&mut show.places, boss.iris[1], hot);
    for (lid, side) in boss.lids.into_iter().zip([0.0, PI]) {
        // Both go down behind the ring when they open, and meet on top.
        let open = Quat::from_rotation_y(side) * Quat::from_rotation_x(1.45 * (1.0 - boss.sleepy));
        set(&mut show.places, lid, Transform::from_translation(eye).with_rotation(open));
    }
    if !is_dead {
        let colour = if o.is_angry() || burns { Vec3::new(1.0, 0.16, 0.06) } else { Vec3::new(1.0, 0.55, 0.14) };
        show.stage.shine_little(eye + boss.look * 1.5, colour, 16_000.0 * (1.0 - boss.sleepy), 3.4);
    }

    // --- Its beams ---
    for (k, pair) in boss.beams.into_iter().enumerate() {
        let Some(way) = ways.get(k).copied().filter(|_| glows) else {
            pair.into_iter().for_each(|e| set(&mut show.places, e, NOWHERE));
            continue;
        };
        let angle = o.beams().nth(k).unwrap_or(0);
        let reach = rules.beam(o.body, angle).last().map_or(2.9, |last| (show.stage.middle(*last) - middle).dot(way) + 0.42).max(2.9);
        let from = neck + way * MUZZLE.z + Vec3::Y * MUZZLE.y;
        let to = middle + way * reach + Vec3::Y * 0.34;
        let flicker = 0.85 + 0.15 * (clock * 90.0).sin();
        let thick = if burns { 0.11 * flicker } else { 0.018 * share * if (clock * 24.0).sin() > -0.3 { 1.0 } else { 0.0 } };
        set(&mut show.places, pair[0], along(from, to, thick));
        set(&mut show.places, pair[1], if burns { along(from, to, thick * 0.45) } else { NOWHERE });
        if burns {
            let steps = 5;
            for i in 1..=steps {
                show.stage.shine_little(from.lerp(to, i as f32 / steps as f32) + Vec3::Y * 0.35, Vec3::new(1.0, 0.22, 0.08), 26_000.0, 3.8);
            }
            if show.chance(110.0) {
                let off = show.fx.chance.direction() * v(2.2, 1.0, 2.2);
                show.fx.spark(to, off + Vec3::Y * 2.0, 0.5, 0.026, EMBER);
            }
            if show.chance(34.0) {
                show.fx.puff(to, Vec3::Y * 0.9, 0.13, 0.9, 0.45);
            }
        }
    }

    // --- What is left of it ---
    if (is_dead || o.is_angry()) && show.chance(if is_dead { 26.0 } else { 9.0 }) {
        let a = show.fx.chance.range(0.0, TAU);
        show.fx.puff(middle + polar(a, 1.4, 1.2), Vec3::Y * 1.3, 0.24, 2.0, 0.45);
    }
    if died.is_some_and(|s| s < 2.6) && show.chance(9.0) {
        let a = show.fx.chance.range(0.0, TAU);
        let (out, high) = (show.fx.chance.range(0.3, 2.3), show.fx.chance.range(0.5, 1.9));
        let at = middle + polar(a, out, high);
        show.fx.explosion(at, 0.75, 0.06, false);
        show.fx.burst(at, 34, 7.0, EMBER);
        show.stage.thump(0.8);
    }
}

/// Arms that come down from the ceiling.
fn weld(show: &mut Show, rules: &Rules, known: &mut Known) {
    known.welders.retain(|id, both| rules.strikes.iter().any(|s| s.id == *id) || { both.iter().for_each(|e| show.commands.entity(*e).despawn()); false });
    known.landed.retain(|id| rules.strikes.iter().any(|s| s.id == *id));
    for strike in rules.strikes.iter().filter(|s| s.kind == StrikeKind::Weld) {
        if !known.welders.contains_key(&strike.id) {
            let both = [show.put(|l| &l.welder, NOWHERE), show.put_light(|l| &l.beam, |l| &l.spark, NOWHERE)];
            known.welders.insert(strike.id, both);
        }
        let area = strike.area;
        let at = show.stage.place(vec2((area.from.x + area.to.x) as f32, (area.from.y + area.to.y) as f32) / 2.0);
        let left = (strike.at - rules.now) as f32 / 1000.0;
        // Down in the last half of a second, and up again soon after.
        let high = 16.0 * if left > 0.0 { smooth(left / 0.62) } else { smooth((-left - 0.30) / 0.60) };
        let [arm, light] = known.welders[&strike.id];
        set(&mut show.places, arm, Transform::from_translation(at + Vec3::Y * (high + 0.10)).with_rotation(Quat::from_rotation_y(0.25 * (strike.id as f32 * 2.1).sin())));
        let aims = left > 0.0 && (show.stage.clock * 30.0).sin() > -0.4;
        set(&mut show.places, light, if aims { along(at + Vec3::Y * 0.05, at + Vec3::Y * (high + 0.12), 0.012) } else { NOWHERE });
        if left <= 0.0 && left > -0.35 {
            let blinks = 0.5 + 0.5 * (show.stage.clock * 97.0).sin();
            show.stage.shine(at + Vec3::Y * 0.5, Vec3::new(0.62, 0.82, 1.0), 90_000.0 * blinks);
            for _ in 0..4 {
                let away = show.fx.chance.direction() * v(4.2, 2.0, 4.2);
                show.fx.spark(at + Vec3::Y * 0.12, away + Vec3::Y * 3.2, 0.6, 0.026, Vec3::new(16.0, 20.0, 26.0));
            }
            if known.landed.insert(strike.id) {
                show.stage.thump(0.55);
                show.fx.burst(at + Vec3::Y * 0.2, 50, 6.5, Vec3::new(12.0, 18.0, 26.0));
            }
        }
    }
}

/// Slag along the belts.
fn pour(show: &mut Show, rules: &Rules, known: &mut Known) {
    known.puddles.retain(|(id, _), entity| rules.strikes.iter().any(|s| s.id == *id) || { show.commands.entity(*entity).despawn(); false });
    for strike in rules.strikes.iter().filter(|s| s.kind == StrikeKind::Slag) {
        if rules.now < strike.at && show.chance(40.0) {
            // It boils over.
            let first = strike.area.tiles().min_by_key(|p| strike.hits_at(*p)).unwrap_or(strike.area.from);
            let mouth = show.stage.middle(first) - heading(strike.way) * 0.6 + Vec3::Y * 0.4;
            let off = show.fx.chance.direction() * 0.8;
            show.fx.spark(mouth, heading(strike.way) * 2.0 + off + Vec3::Y * 1.5, 0.6, 0.032, EMBER);
        }
        for pos in strike.area.tiles() {
            let since = (rules.now - strike.hits_at(pos)) as f32 / 1000.0;
            if since < 0.0 {
                continue;
            }
            let at = show.stage.middle(pos);
            if !known.puddles.contains_key(&(strike.id, pos)) {
                let entity = show.put_light(|l| &l.puddle, |l| &l.slag, NOWHERE);
                known.puddles.insert((strike.id, pos), entity);
                show.fx.burst(at + Vec3::Y * 0.2, 10, 3.2, EMBER);
            }
            let size = smooth(since / 0.12) * (1.0 - smooth((since - 0.55) / 0.6));
            let place = Transform::from_translation(at + Vec3::Y * 0.03).with_rotation(Quat::from_rotation_y((pos.x * 5 + pos.y * 3) as f32)).with_scale(v(1.15 * size, 1.0 + 0.5 * size, 1.15 * size));
            set(&mut show.places, known.puddles[&(strike.id, pos)], place);
            show.stage.shine_little(at + Vec3::Y * 0.7, Vec3::new(1.0, 0.40, 0.10), 16_000.0 * size, 2.8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for (name, shape) in [
            ("belt", belt()), ("chevron", chevron()), ("ram", ram_head()), ("rods", ram_rods()), ("lane", lane()), ("platform", platform()), ("post", lift_post()), ("lamp", lamp()), ("cell", cell_frame()), ("its light", cell_light()),
            ("socket", socket()), ("ring", socket_light()), ("emitter", emitter()), ("threshold", threshold()), ("beam", beam()), ("hull", hull()), ("throats", throats()), ("shutter", shutter()), ("turret", turret()), ("eyeball", eyeball()), ("lid", lid()),
            ("slit", slit()), ("welder", welder()), ("puddle", puddle()), ("rail gun", rail_gun()), ("rails", rail_light()), ("hat", hard_hat()), ("hat lamp", hat_lamp()),
        ] {
            shape.check_faces(name, 40_000);
        }
        for (name, parts) in [("sawbot", sawbot()), ("drone", drone())] {
            parts.iter().for_each(|(shape, limb, _)| shape.check_faces(&format!("{name}, {limb:?}"), 20_000));
        }
    }
}
