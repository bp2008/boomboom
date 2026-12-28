//! A carnival at night: the midway between its booths, a carousel with a board on it, and the ring below the big top.
//! For whatever moves there see [`super::showfolk`].

use super::{
    arenas::{self, row, thing},
    bulwarks,
    Chance,
    models::{self as m, STILL, polar, v},
    pirates::CORNER,
    saurs::flow,
    shape::{Paint, Shape, lit, on_ball},
    theme::{Air, BULBS, Draft, Drift, Facing, Fitted, Gate, Ground, HERE, Land, Motion, Placed, RawModel, Skin, Theme, day, dry, painted, placed, rgb, rubble, scenery},
    toys::{deck, even, furniture, glossy, hoop, on, spun},
};
use bevy::prelude::*;
use boomboom_rules::World as Rules;
use std::f32::consts::{PI, TAU};

pub fn overview(stage: u8) -> Option<Rect> {
    Some(match stage {
        0 => Rect::new(-1.6, -2.0, 28.6, 20.6),
        1 => Rect::new(-2.6, -2.2, 29.0, 21.6),
        _ => Rect::new(-3.0, -2.2, 28.0, 22.2),
    })
}

/// Where the middle of the ferris wheel is on the ground, for the first two stages, how high its hub is, and how far
/// away from that its cabins hang.
pub const WHEEL: [Vec2; 2] = [Vec2::new(4.6, 18.6), Vec2::new(26.0, 18.8)];
pub const HUB: f32 = 2.75;
pub const RIM: f32 = 2.35;
/// The middle of the roller coaster, by stage.
pub const COASTER: [Vec2; 2] = [Vec2::new(20.6, 18.8), Vec2::new(3.4, 19.2)];
/// Its track, as a way round from 0 to 1.
pub fn track(t: f32) -> Vec3 {
    let a = t * TAU;
    v(5.6 * a.cos(), 1.55 + 0.85 * (2.0 * a + 0.6).sin() + 0.45 * (3.0 * a).cos(), 1.75 * a.sin())
}
/// Where those on the trapeze hang, above the ring.
pub const TRAPEZE: Vec3 = Vec3::new(12.0, 5.2, 18.6);

const RED_AND_WHITE: [Paint; 2] = [Paint::Crimson, Paint::Petal];

// --- Lights --------------------------------------------------------------------------------------

/// A model with bulbs of four colours, one after the other, at these places.
fn with_bulbs(model: RawModel, places: &[Vec3], size: f32) -> RawModel {
    (0..BULBS.len()).fold(model, |model, k| {
        let mut s = Shape::default();
        for at in places.iter().skip(k).step_by(BULBS.len()) {
            s.ball(*at, Vec3::splat(size), STILL, 7, Paint::Mould, (1.0, 1.0));
        }
        model.and(s.finish(), Skin::Bulb(k), HERE, None)
    })
}
/// A wire between two places, with bulbs below it.
fn garland(from: Vec3, to: Vec3, sags: f32, count: usize) -> RawModel {
    let at = |t: f32| from.lerp(to, t) - Vec3::Y * sags * (PI * t).sin().max(0.0);
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=24).map(|k| (at(k as f32 / 24.0), 0.016)).collect();
    s.tube(&path, 6, even, glossy(Paint::Rubber));
    let bulbs: Vec<Vec3> = (0..count).map(|k| at((k as f32 + 0.5) / count as f32) - Vec3::Y * 0.09).collect();
    with_bulbs(painted(s), &bulbs, 0.072)
}
/// A globe on a pole with stripes, as high as this.
fn lamp_post(high: f32) -> RawModel {
    let mut s = Shape::default();
    spun(&mut s, HERE, &[(0.0, 0.0), (0.30, 0.0), (0.30, 0.08), (0.18, 0.14), (0.13, 0.22), (0.0, 0.22)], 24, Paint::Brass);
    s.sheet(26, 30, |u, t| polar(if u >= 1.0 { 0.0 } else { u * TAU }, 0.075, 0.2 + (high - 0.2) * t), |u, t, _, n| (RED_AND_WHITE[((u + t * high * 2.2) * 2.0).floor() as usize % 2], lit(0.1, 1.0, n)));
    spun(&mut s, on(0.0, high, 0.0), &[(0.0, -0.02), (0.12, 0.0), (0.16, 0.06), (0.10, 0.09), (0.0, 0.09)], 20, Paint::Brass);
    let mut globe = Shape::default();
    globe.ball(v(0.0, high + 0.24, 0.0), Vec3::splat(0.19), STILL, 14, Paint::Mould, (1.0, 1.0));
    painted(s).and(globe.finish(), Skin::Lamp, HERE, None)
}

// --- On the tiles --------------------------------------------------------------------------------

/// A striped bucket that is much too full.
fn popcorn(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(7000 + look as u32));
    let stripe = [Paint::ToyRed, Paint::ToyBlue][look % 2];
    s.turned(&[(0.0, 0.0), (0.25, 0.0), (0.35, 0.56), (0.32, 0.56), (0.0, 0.50)], 40, |u, _, _, n| (if (u * 20.0) as usize % 2 == 0 { stripe } else { Paint::Petal }, lit(0.1, 1.0, n)));
    for k in 0..46 {
        let (a, r) = (k as f32 * 2.4, 0.30 * (k as f32 / 46.0).sqrt());
        let at = polar(a, r, 0.58 + 0.16 * (1.0 - (r / 0.30).powi(2)) + c.range(-0.02, 0.03));
        let size = c.range(0.050, 0.075);
        s.ball(at, v(size, size * 0.85, size), STILL, 6, if k % 5 == 0 { Paint::Yellow } else { Paint::Canvas }, (0.35, 1.0));
    }
    s
}
/// Round boxes for hats, one on top of the other, with a ribbon.
fn hat_boxes() -> Shape {
    let mut s = Shape::default();
    for (y, r, high, paint, lid) in [(0.0, 0.36, 0.28, Paint::ToyPurple, Paint::Violet), (0.33, 0.30, 0.24, Paint::ToyYellow, Paint::Yellow), (0.62, 0.22, 0.15, Paint::ToyRed, Paint::Pink)] {
        let turn = v(0.03 * (y * 20.0_f32).sin(), y, 0.02);
        s.add(&{
            let mut one = Shape::default();
            one.turned(&[(0.0, 0.0), (r, 0.0), (r, high), (0.0, high)], 32, |u, _, _, n| (if (u * 16.0) as usize % 2 == 0 { paint } else { Paint::Canvas }, lit(0.1, 1.0, n)));
            spun(&mut one, on(0.0, high - 0.03, 0.0), &[(r + 0.02, 0.0), (r + 0.02, 0.07), (r - 0.02, 0.085), (0.0, 0.085)], 32, lid);
            one
        }, Transform::from_translation(turn));
    }
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.09, 0.87, 0.02), v(0.085, 0.05, 0.05), Quat::from_rotation_z(side * 0.35), 9, Paint::Gold, (0.2, 1.0));
    }
    s
}
/// Whatever one can win: a bear, sitting on a crate.
fn prize() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.16, 0.0), v(0.36, 0.16, 0.32), 0.03, STILL, Paint::Beech, (0.05, 0.9));
    for x in [-0.24, 0.0, 0.24] {
        s.brick(v(x, 0.16, 0.325), v(0.09, 0.13, 0.012), 0.008, STILL, if x == 0.0 { Paint::ToyRed } else { Paint::ToyYellow }, (0.1, 1.0));
    }
    s.ball(v(0.0, 0.48, 0.0), v(0.20, 0.20, 0.17), STILL, 14, Paint::Pink, (0.1, 1.0));
    s.ball(v(0.0, 0.46, 0.10), v(0.12, 0.13, 0.09), STILL, 11, Paint::Petal, (0.2, 1.0));
    s.ball(v(0.0, 0.76, 0.02), v(0.17, 0.155, 0.15), STILL, 14, Paint::Pink, (0.1, 1.0));
    s.ball(v(0.0, 0.725, 0.15), v(0.075, 0.055, 0.05), STILL, 9, Paint::Petal, (0.2, 1.0));
    s.ball(v(0.0, 0.75, 0.195), v(0.028, 0.020, 0.018), STILL, 7, Paint::Hollow, (0.0, 0.8));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.125, 0.89, 0.0), v(0.060, 0.060, 0.035), STILL, 9, Paint::Pink, (0.1, 1.0));
        s.ball(v(side * 0.065, 0.79, 0.152), Vec3::splat(0.020), STILL, 6, Paint::Hollow, (0.0, 0.8));
        s.ball(v(side * 0.21, 0.52, 0.07), v(0.065, 0.12, 0.07), Quat::from_rotation_z(side * 0.6), 9, Paint::Pink, (0.1, 1.0));
        s.ball(v(side * 0.13, 0.37, 0.20), v(0.075, 0.075, 0.12), STILL, 9, Paint::Pink, (0.1, 1.0));
        s.ball(v(side * 0.13, 0.38, 0.31), v(0.050, 0.055, 0.020), STILL, 8, Paint::Petal, (0.2, 1.0));
    }
    s
}
/// Under a hammered block.
fn strongbox() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.32, 0.0), v(0.36, 0.32, 0.34), 0.03, STILL, Paint::ToyRed, (0.05, 1.0));
    for x in [-0.30, 0.30] {
        s.brick(v(x, 0.32, 0.0), v(0.05, 0.335, 0.355), 0.012, STILL, Paint::Brass, (0.1, 1.0));
    }
    s.brick(v(0.0, 0.655, 0.0), v(0.24, 0.015, 0.22), 0.01, STILL, Paint::Iron, (0.2, 1.0));
    spun(&mut s, Transform::from_xyz(0.0, 0.34, 0.34).with_rotation(Quat::from_rotation_x(PI / 2.0)), &[(0.13, 0.0), (0.13, 0.03), (0.08, 0.045), (0.0, 0.045)], 20, Paint::Brass);
    s
}
/// A low fence, painted in two colours.
fn fence(look: usize) -> Shape {
    let mut s = Shape::default();
    for k in 0..4 {
        let x = -0.375 + 0.25 * k as f32;
        let paint = RED_AND_WHITE[(k + look) % 2];
        s.brick(v(x, 0.13, 0.0), v(0.080, 0.13, 0.020), 0.012, STILL, paint, (0.1, 1.0));
        s.ball(v(x, 0.265, 0.0), v(0.080, 0.055, 0.022), STILL, 8, paint, (0.2, 1.0));
    }
    s.brick(v(0.0, 0.10, -0.03), v(0.50, 0.020, 0.012), 0.006, STILL, Paint::Timber, (0.1, 1.0));
    s
}

/// A low rail of brass around a carousel.
fn rail() -> Shape {
    let mut s = Shape::default();
    for x in [-0.5, 0.0] {
        s.rod(v(x, 0.0, 0.0), v(x, 0.24, 0.0), (0.026, 0.022), 8, Paint::Gold, (0.0, 1.0));
        s.ball(v(x, 0.265, 0.0), Vec3::splat(0.042), STILL, 8, Paint::Gold, (0.3, 1.0));
    }
    s.rod(v(-0.5, 0.20, 0.0), v(0.5, 0.20, 0.0), (0.017, 0.017), 6, Paint::Brass, (0.2, 1.0));
    s
}

// --- The midway ----------------------------------------------------------------------------------

/// Two by three: a booth that ducks come out of, or go into. Its opening is to the right.
fn duck_booth(look: usize) -> RawModel {
    let mut s = Shape::default();
    let paint = [Paint::ToyBlue, Paint::ToyPurple, Paint::Verdigris][look % 3];
    // Walls behind and to both sides of an opening, and a dark inside.
    s.brick(v(-0.10, 0.60, -1.25), v(0.86, 0.60, 0.14), 0.04, STILL, paint, (0.05, 1.0));
    s.brick(v(-0.10, 0.60, 1.25), v(0.86, 0.60, 0.14), 0.04, STILL, paint, (0.05, 1.0));
    s.brick(v(-0.84, 0.60, 0.0), v(0.10, 0.60, 1.20), 0.04, STILL, paint, (0.05, 1.0));
    s.brick(v(-0.70, 0.60, 0.0), v(0.03, 0.55, 1.10), 0.01, STILL, Paint::Hollow, (0.0, 0.6));
    s.brick(v(0.66, 0.20, -0.85), v(0.10, 0.20, 0.30), 0.03, STILL, paint, (0.05, 1.0));
    s.brick(v(0.66, 0.20, 0.85), v(0.10, 0.20, 0.30), 0.03, STILL, paint, (0.05, 1.0));
    // Rubber flaps hang in front of it.
    for k in 0..6 {
        s.brick(v(0.60, 0.86, -0.42 + 0.17 * k as f32), v(0.012, 0.22, 0.078), 0.006, Quat::from_rotation_z(0.05 * (k as f32 * 2.0).sin()), if k % 2 == 0 { Paint::Rubber } else { Paint::Iron }, (0.2, 1.0));
    }
    // A roof of cloth that hangs over at the front and on the sides.
    for back in [false, true] {
        s.sheet(28, 8, |u, t| {
            let u = if back { 1.0 - u } else { u };
            v(-0.98 + 2.10 * t, 1.62 - 0.46 * t * t + if back { -0.012 } else { 0.0 }, 1.52 * (1.0 - 2.0 * u))
        }, |_, _, p, n| (RED_AND_WHITE[((p.z + 3.0) * 2.6) as usize % 2], 0.40 + 0.60 * n.y.abs()));
    }
    for k in 0..12 {
        let z = -1.38 + 0.251 * k as f32;
        s.ball(v(1.11, 1.12, z), v(0.025, 0.11, 0.125), STILL, 9, RED_AND_WHITE[k % 2], (0.2, 1.0));
    }
    // What one can win hangs below it.
    for (k, z) in [-0.85, 0.85].into_iter().enumerate() {
        s.ball(v(0.35, 0.86, z), v(0.13, 0.15, 0.13), STILL, 10, [Paint::Pink, Paint::ToyYellow][k], (0.1, 1.0));
        s.ball(v(0.35, 1.06, z), v(0.11, 0.10, 0.10), STILL, 10, [Paint::Pink, Paint::ToyYellow][k], (0.1, 1.0));
    }
    let bulbs: Vec<Vec3> = (0..13).map(|k| v(1.13, 1.25, -1.45 + 0.242 * k as f32)).collect();
    with_bulbs(painted(s), &bulbs, 0.055).shining(v(1.5, 0.9, 0.0), rgb(1.0, 0.72, 0.36), 9_000.0, 3.2)
}
/// Three by one: a cart on two wheels, full of popcorn.
fn popcorn_cart() -> RawModel {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.40, 0.0), v(1.12, 0.18, 0.36), 0.05, STILL, Paint::ToyRed, (0.05, 1.0));
    s.brick(v(0.0, 0.42, 0.365), v(0.95, 0.10, 0.012), 0.008, STILL, Paint::Gold, (0.2, 1.0));
    for x in [-0.72, 0.72] {
        hoop(&mut s, v(x, 0.30, 0.42), Quat::from_rotation_x(PI / 2.0), 0.27, 0.035, Paint::Gold);
        for k in 0..6 {
            let a = k as f32 * PI / 3.0;
            s.rod(v(x, 0.30, 0.42), v(x + 0.26 * a.cos(), 0.30 + 0.26 * a.sin(), 0.42), (0.018, 0.014), 5, Paint::Gold, (0.1, 1.0));
        }
    }
    let mut c = Chance::new(7100);
    for k in 0..70 {
        let at = v(c.range(-0.90, 0.90), 0.60 + c.range(0.0, 0.10), c.range(-0.26, 0.26));
        s.ball(at, Vec3::splat(c.range(0.055, 0.085)), STILL, 5, if k % 5 == 0 { Paint::Yellow } else { Paint::Canvas }, (0.4, 1.0));
    }
    for (x, z) in [(-1.02, -0.30), (1.02, -0.30), (-1.02, 0.30), (1.02, 0.30)] {
        s.rod(v(x, 0.55, z), v(x, 1.12, z), (0.026, 0.026), 8, Paint::Brass, (0.1, 1.0));
    }
    for back in [false, true] {
        s.sheet(28, 8, |u, t| {
            let (x, a) = ((if back { 1.0 - u } else { u }) * 2.0 - 1.0, PI * t);
            v(x * 1.20, 1.10 + 0.24 * a.sin() - if back { 0.012 } else { 0.0 }, 0.46 * a.cos())
        }, |_, _, p, n| (RED_AND_WHITE[((p.x + 3.0) * 4.0) as usize % 2], 0.40 + 0.60 * n.y.abs()));
    }
    let mut light = Shape::default();
    light.ball(v(0.0, 1.02, 0.0), v(0.10, 0.12, 0.10), STILL, 9, Paint::Mould, (1.0, 1.0));
    painted(s).and(light.finish(), Skin::Lamp, HERE, None).shining(v(0.0, 0.95, 0.5), rgb(1.0, 0.80, 0.46), 9_000.0, 3.0)
}
/// A tent with stripes, its flaps open to the viewer. As wide and as high as this.
fn tent(wide: f32, high: f32, paints: [Paint; 2]) -> Shape {
    let mut s = Shape::default();
    let wall = high * 0.42;
    s.sheet(72, 4, |u, t| polar(if u >= 1.0 { 0.0 } else { u * TAU }, wide * (1.0 + 0.012 * (u * TAU * 24.0).cos()), wall * t), move |u, _, _, n| {
        (if (u - 0.25).abs() < 0.045 { Paint::Hollow } else { paints[(u * 24.0) as usize % 2] }, lit(0.0, 0.9, n))
    });
    s.sheet(72, 14, |u, t| {
        // It hangs down between the edge and its top.
        let r = wide * 1.07 * (1.0 - t).max(0.0);
        polar(if u >= 1.0 { 0.0 } else { u * TAU }, r, wall + (high - wall) * (0.45 * t + 0.55 * t.powf(2.4)) - 0.03 * (u * TAU * 12.0).cos().abs() * (1.0 - t))
    }, move |u, _, _, n| (paints[(u * 24.0) as usize % 2], lit(0.15, 1.0, n)));
    for k in 0..24 {
        let a = (k as f32 + 0.5) * TAU / 24.0;
        s.ball(polar(a, wide * 1.06, wall - 0.05), v(0.13 * wide, 0.10 * high.min(2.0), 0.13 * wide) * 0.9, STILL, 7, if k % 2 == 0 { Paint::Gold } else { paints[0] }, (0.1, 1.0));
    }
    s.rod(v(0.0, high * 0.96, 0.0), v(0.0, high + 0.55, 0.0), (0.035, 0.025), 7, Paint::Brass, (0.1, 1.0));
    s.ball(v(0.0, high + 0.56, 0.0), Vec3::splat(0.055), STILL, 8, Paint::Gold, (0.3, 1.0));
    s
}
fn pennant(paint: Paint) -> Shape {
    let mut s = Shape::default();
    for back in [false, true] {
        s.sheet(10, 3, |u, t| {
            let x = if back { 1.0 - u } else { u };
            v(x * 0.60, (t - 0.5) * 0.26 * (1.0 - x), 0.05 * (x * 7.0).sin())
        }, |_, _, _, n| (paint, lit(0.3, 1.0, n)));
    }
    s
}
fn flying(tent: Shape, high: f32, flag: Paint) -> RawModel {
    painted(tent).and(pennant(flag).finish(), Skin::Painted, on(0.0, high + 0.42, 0.0), Some(Motion::Sway(0.12)))
}
/// Hit it hard, and the bell rings.
fn high_striker() -> RawModel {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.08, 0.0), v(0.52, 0.08, 0.40), 0.03, STILL, Paint::Timber, (0.05, 1.0));
    s.brick(v(0.0, 1.45, -0.12), v(0.24, 1.32, 0.06), 0.03, STILL, Paint::Petal, (0.1, 1.0));
    for k in 0..9 {
        let y = 0.36 + 0.26 * k as f32;
        s.brick(v(0.0, y, -0.052), v(0.20, 0.045, 0.012), 0.006, STILL, [Paint::ToyGreen, Paint::ToyYellow, Paint::ToyRed][k / 3], (0.2, 1.0));
    }
    s.brick(v(0.0, 1.45, -0.04), v(0.030, 1.25, 0.014), 0.006, STILL, Paint::Iron, (0.2, 1.0));
    s.ball(v(0.0, 2.90, -0.08), v(0.24, 0.22, 0.12), STILL, 14, Paint::Gold, (0.2, 1.0));
    spun(&mut s, on(0.0, 0.16, 0.24), &[(0.0, 0.0), (0.15, 0.0), (0.15, 0.08), (0.0, 0.10)], 18, Paint::ToyRed);
    let bulbs: Vec<Vec3> = [-0.28, 0.28].into_iter().flat_map(|x| (0..12).map(move |k| v(x, 0.35 + 0.215 * k as f32, -0.09))).collect();
    with_bulbs(painted(s), &bulbs, 0.045)
}
/// The legs of the ferris wheel, its middle at the origin.
fn wheel_stand() -> Shape {
    let mut s = Shape::default();
    for z in [-0.62, 0.62] {
        for x in [-1.35, 1.35] {
            s.rod(v(x, 0.0, z * 1.2), v(0.0, HUB, z * 0.8), (0.090, 0.065), 9, Paint::Petal, (0.1, 1.0));
        }
        s.rod(v(-0.72, HUB * 0.47, z), v(0.72, HUB * 0.47, z), (0.050, 0.050), 8, Paint::ToyRed, (0.1, 1.0));
    }
    s.rod(v(0.0, HUB, -0.62), v(0.0, HUB, 0.62), (0.10, 0.10), 12, Paint::Brass, (0.1, 1.0));
    s.brick(v(0.0, 0.08, 0.2), v(1.7, 0.08, 1.05), 0.03, STILL, Paint::Timber, (0.05, 1.0));
    s.brick(v(1.15, 0.55, 0.85), v(0.28, 0.48, 0.24), 0.04, STILL, Paint::ToyBlue, (0.05, 1.0));
    s.brick(v(1.15, 1.06, 0.85), v(0.36, 0.05, 0.32), 0.02, STILL, Paint::ToyYellow, (0.1, 1.0));
    s
}
/// Two rails and what they rest on.
fn coaster() -> RawModel {
    const COUNT: usize = 120;
    let mut s = Shape::default();
    let side = |t: f32| {
        let along = (track(t + 0.004) - track(t - 0.004)).normalize();
        v(-along.z, 0.0, along.x).normalize()
    };
    for k in [-1.0, 1.0] {
        let rail: Vec<(Vec3, f32)> = (0..=COUNT).map(|i| if i == COUNT { 0.0 } else { i as f32 / COUNT as f32 }).map(|t| (track(t) + side(t) * 0.17 * k, 0.034)).collect();
        s.tube(&rail, 7, even, glossy(Paint::ToyRed));
    }
    for i in 0..COUNT {
        let t = i as f32 / COUNT as f32;
        let (at, out) = (track(t), side(t));
        if i % 2 == 0 {
            s.rod(at - out * 0.20 - Vec3::Y * 0.03, at + out * 0.20 - Vec3::Y * 0.03, (0.020, 0.020), 5, Paint::Canvas, (0.1, 1.0));
        }
        if i % 6 == 0 {
            for k in [-1.0, 1.0] {
                s.rod(v(at.x, 0.0, at.z) + out * 0.32 * k, at + out * 0.14 * k - Vec3::Y * 0.05, (0.040, 0.032), 6, Paint::Petal, (0.1, 0.9));
            }
            s.rod(v(at.x, at.y * 0.5, at.z) - out * 0.24, v(at.x, at.y * 0.5, at.z) + out * 0.24, (0.022, 0.022), 5, Paint::Petal, (0.1, 0.9));
        }
    }
    let bulbs: Vec<Vec3> = (0..COUNT / 3).map(|i| i as f32 * 3.0 / COUNT as f32).map(|t| track(t) + side(t) * 0.25).collect();
    with_bulbs(painted(s), &bulbs, 0.048)
}
/// To sit in, while it goes along the canal.
fn swan() -> Shape {
    let mut s = Shape::default();
    s.sheet(30, 14, |u, t| on_ball(u, t) * v(0.50, 0.32, 0.92) + v(0.0, 0.10, 0.0), |_, _, p, n| (if p.y > 0.30 && p.z.abs() < 0.45 && p.x.abs() < 0.30 { Paint::ToyRed } else { Paint::Petal }, lit(0.1, 1.0, n)));
    s.tube(&flow(&[(v(0.0, 0.20, 0.70), 0.20), (v(0.0, 0.62, 1.05), 0.115), (v(0.0, 1.05, 0.86), 0.090), (v(0.0, 1.26, 1.00), 0.13), (v(0.0, 1.20, 1.18), 0.06)], 6), 14, even, glossy(Paint::Petal));
    s.tube(&flow(&[(v(0.0, 1.22, 1.13), 0.060), (v(0.0, 1.15, 1.32), 0.035), (v(0.0, 1.11, 1.38), 0.0)], 4), 9, even, glossy(Paint::ToyOrange));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.088, 1.30, 1.06), Vec3::splat(0.028), STILL, 6, Paint::Hollow, (0.0, 0.8));
        for k in 0..4 {
            let k = k as f32;
            s.ball(v(side * (0.44 + 0.02 * k), 0.34 + 0.06 * k, 0.05 - 0.22 * k), v(0.10, 0.20, 0.42 - 0.04 * k), Quat::from_rotation_x(-0.45), 11, Paint::Petal, (0.2, 1.0));
        }
    }
    s
}
/// A bridge across the canal that lies there from the start, half as long as it should be. The rest comes down.
fn drawbridge(long: f32, wide: f32) -> Shape {
    let mut s = Shape::default();
    let count = (long / 0.2) as usize;
    for k in 0..count {
        s.brick(v(0.0, -0.03, -0.1 - 0.2 * k as f32), v(wide / 2.0, 0.035, 0.09), 0.012, STILL, if k % 2 == 0 { Paint::Beech } else { Paint::Timber }, (0.1, 1.0));
    }
    for side in [-1.0, 1.0] {
        let x = side * wide / 2.0;
        let rail: Vec<(Vec3, f32)> = (0..=12).map(|k| k as f32 / 12.0).map(|t| (v(x, 0.32 + 0.22 * (PI * t).sin(), -long * t), 0.035)).collect();
        s.tube(&rail, 8, even, glossy(Paint::Gold));
        for k in 0..=6 {
            let t = k as f32 / 6.0;
            s.rod(v(x, -0.03, -long * t), v(x, 0.32 + 0.22 * (PI * t).sin(), -long * t), (0.026, 0.026), 7, RED_AND_WHITE[k % 2], (0.1, 1.0));
        }
    }
    s
}

/// A box with a bush that somebody has cut into a cone, or into two balls.
fn planter(look: usize) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.20, 0.0), v(0.34, 0.20, 0.34), 0.03, STILL, Paint::Walnut, (0.1, 0.9));
    for y in [0.05, 0.36] {
        s.brick(v(0.0, y, 0.0), v(0.37, 0.04, 0.37), 0.02, STILL, Paint::Gold, (0.2, 1.0));
    }
    let leaves = |u: f32, t: f32, _: Vec3, n: Vec3| (Paint::Yew, lit(0.15, 1.0, n) - if (u * 57.0).sin() * (t * 43.0).sin() > 0.3 { 0.22 } else { 0.0 });
    let bumps = |a: f32, t: f32| 1.0 + 0.05 * (a * 9.0).sin() * (t * 31.0).sin();
    if look == 0 {
        s.tube(&[(v(0.0, 0.38, 0.0), 0.30), (v(0.0, 0.46, 0.0), 0.34), (v(0.0, 0.80, 0.0), 0.24), (v(0.0, 1.15, 0.0), 0.12), (v(0.0, 1.40, 0.0), 0.0)], 22, bumps, leaves);
    } else {
        for (y, r) in [(0.60, 0.33), (1.10, 0.22)] {
            let round: Vec<(Vec3, f32)> = (0..=10).map(|k| PI * k as f32 / 10.0).map(|a| (v(0.0, y - r * a.cos(), 0.0), (r * a.sin()).max(0.0))).collect();
            s.tube(&round, 22, bumps, leaves);
        }
    }
    s
}
/// The way to the next part of the fair, `wide` between its pillars, with a star above it.
fn archway(wide: f32) -> RawModel {
    let mut s = Shape::default();
    let half = wide / 2.0;
    for side in [-1.0, 1.0] {
        let x = side * half;
        s.brick(v(x, 0.16, 0.0), v(0.30, 0.16, 0.30), 0.04, STILL, Paint::Gold, (0.1, 1.0));
        for k in 0..6 {
            s.brick(v(x, 0.47 + 0.30 * k as f32, 0.0), v(0.21, 0.15, 0.21), 0.02, STILL, RED_AND_WHITE[k % 2], (0.1, 1.0));
        }
        s.brick(v(x, 2.17, 0.0), v(0.28, 0.07, 0.28), 0.03, STILL, Paint::Gold, (0.2, 1.0));
        s.ball(v(x, 2.42, 0.0), Vec3::splat(0.20), STILL, 14, Paint::Gold, (0.2, 1.0));
    }
    let arc = |t: f32, r: f32| v(-(half - 0.05) * (PI * t).cos(), 2.15 + r * (PI * t).sin(), 0.0);
    for (r, thick, paint) in [(1.05, 0.10, Paint::ToyRed), (0.78, 0.07, Paint::Gold)] {
        s.tube(&(0..=30).map(|k| (arc(k as f32 / 30.0, r), thick)).collect::<Vec<_>>(), 10, even, glossy(paint));
    }
    s.add(&star(0.42, Paint::Gold), Transform::from_xyz(0.0, 3.35, 0.0));
    let bulbs: Vec<Vec3> = (1..20).map(|k| arc(k as f32 / 20.0, 1.05) + v(0.0, 0.06, 0.11)).collect();
    with_bulbs(painted(s), &bulbs, 0.062).shining(v(0.0, 1.9, 0.8), rgb(1.0, 0.76, 0.42), 26_000.0, 6.0)
}

/// The canal goes on beyond the board. Everything else is flat.
fn midway_height(p: Vec2) -> f32 {
    if (21.05..23.95).contains(&p.x) { -0.95 } else { 0.0 }
}
fn in_canal(p: Vec2) -> bool {
    (20.6..24.4).contains(&p.x)
}
fn by_night() -> Air {
    Air {
        sun: v(-5.0, 9.0, 4.5),
        sunlight: rgb(0.62, 0.66, 1.0),
        lux: 360.0,
        above: rgb(0.16, 0.16, 0.46),
        around: rgb(0.52, 0.28, 0.42),
        below: rgb(0.18, 0.11, 0.12),
        strength: 78.0,
        smoke: rgb(0.20, 0.17, 0.25),
        exposure: 1.10,
        saturation: 1.16,
        vignette: 0.55,
    }
}

pub fn first() -> Draft {
    let air = by_night();
    let mut around = scenery((0..2).map(fence).collect());
    around.gap = 0.16;
    around.fullness = 0.0;
    around.pieces = vec![
        placed(painted(wheel_stand()), WHEEL[0], 1.9),
        placed(coaster(), COASTER[0], 0.0),
        placed(flying(tent(2.0, 2.9, RED_AND_WHITE), 2.9, Paint::ToyYellow), vec2(11.6, 18.5), 2.2),
        Placed { size: 0.62, ..placed(flying(tent(2.0, 2.7, [Paint::ToyBlue, Paint::ToyYellow]), 2.7, Paint::ToyRed), vec2(0.2, 17.4), 1.4) },
        Placed { size: 0.78, ..placed(high_striker(), vec2(8.5, 16.3), 0.8) },
        Placed { size: 0.66, turn: 0.3, ..placed(painted(swan()).raised(-0.32).moving(Motion::Bob(0.10)), vec2(22.0, 12.6), 0.0) },
        Placed { size: 0.66, turn: 2.8, ..placed(painted(swan()).raised(-0.32).moving(Motion::Bob(0.10)), vec2(22.1, 2.6), 0.0) },
        Placed { size: 0.9, ..placed(flying(tent(1.5, 2.2, [Paint::ToyPurple, Paint::ToyYellow]), 2.2, Paint::ToyRed), vec2(26.6, 12.4), 1.6) },
        Placed { size: 0.9, turn: 0.2, ..placed(flying(tent(1.4, 2.0, RED_AND_WHITE), 2.0, Paint::ToyBlue), vec2(26.6, 2.0), 1.6) },
    ];
    for (k, x) in [2.2, 7.4, 13.8, 19.0].into_iter().enumerate() {
        around.pieces.push(placed(lamp_post(1.7).shining(v(0.0, 2.0, 0.7), rgb(1.0, 0.80, 0.52), 20_000.0, 5.5), vec2(x, 15.6), 0.5));
        if k > 0 {
            let from = [2.2, 7.4, 13.8][k - 1];
            around.pieces.push(placed(garland(v(0.0, 1.88, 0.0), v(x - from, 1.88, 0.0), 0.42, 15), vec2(from, 15.6), 0.0));
        }
    }
    // Along the far bank of the canal, on both sides of the bridge.
    for (from, to) in [(-0.6, 4.4), (9.6, 14.6)] {
        for y in [from, to] {
            around.pieces.push(placed(lamp_post(1.7).shining(v(-0.3, 2.0, 0.5), rgb(1.0, 0.80, 0.52), 14_000.0, 5.0), vec2(24.6, y), 0.5));
        }
        around.pieces.push(placed(garland(v(0.0, 1.88, 0.0), v(0.0, 1.88, from - to), 0.42, 15), vec2(24.6, from), 0.0));
        around.pieces.push(placed(painted(planter(1)), vec2(24.6, (from + to) / 2.0), 0.5));
    }
    around.pieces.push(Placed { turn: -PI / 2.0, ..placed(archway(3.2), vec2(27.5, 7.0), 0.5) });
    // Between the lamps behind the field.
    for (k, x) in [3.9, 5.7, 10.6, 15.5, 17.3].into_iter().enumerate() {
        around.pieces.push(placed(painted(planter(k % 2)), vec2(x, 15.6), 0.5));
    }
    // What is left of the way to the booths.
    for y in [1.0, 5.0, 9.0, 14.0] {
        around.pieces.push(placed(painted(planter(0)), vec2(-1.5, y), 0.5));
    }
    around.land = Some(Land {
        beyond: Some(midway_height),
        level: -0.36,
        depth: 0.95,
        bank: 0.14,
        flows: Some(in_canal),
        decks: vec![],
        rocks: vec![((2, 3), duck_booth(0)), ((2, 3), duck_booth(1)), ((2, 3), duck_booth(2)), ((3, 1), popcorn_cart())],
        bridge: Some(painted(m::sandstone_border(0))),
        gate: Some(Gate { model: painted(drawbridge(3.1, 2.8)).raised(0.05), at: vec2(23.55, 7.0), turn: PI / 2.0, lifted: 1.25, covers: Rect::new(21.0, 6.0, 24.0, 9.0) }),
        speed: 0.0,
    });
    around.drop = 0.36;
    Theme {
        blocks: [painted(popcorn(0)), painted(prize()), painted(hat_boxes())],
        barriers: bulwarks::red_foot(),
        hammered: painted(strongbox()),
        facing: Facing::Viewer,
        rubble: [rubble(&[23, 10], 0.25), rubble(&[19, 3], 0.4), rubble(&[24, 25], 0.2), rubble(&[23, 4], 0.4), rubble(&[23, 24, 25], 0.4)],
        floor: dry(9, rgb(1.16, 0.98, 0.94)),
        ground: Ground { texture: None, tint: rgb(0.006, 0.020, 0.060), shine: 0.6, params: Vec4::new(0.0, 0.05, 0.13, 0.22), look: Vec4::new(4.0, 0.35, 0.0, 0.0) },
        sky: day(&air),
        air,
        drift: Drift::Nothing,
        critters: None,
        scenery: Some(around),
    }
}

// --- The carousel --------------------------------------------------------------------------------

/// The middle of the disk, from the lower left corner of the board, and how far its floor reaches.
const DISK: Vec2 = Vec2::new(10.5, 8.5);
const REACH: Vec2 = Vec2::new(11.45, 9.45);

/// An ellipse in bands, for its floor.
fn round_deck(middle: Vec2, reach: Vec2) -> Vec<[Vec2; 2]> {
    (0..=40).map(|k| (k as f32 / 40.0 * PI).cos()).map(|x| {
        let y = (1.0 - x * x).max(0.0).sqrt().max(0.02) * reach.y;
        [middle + vec2(-x * reach.x, -y), middle + vec2(-x * reach.x, y)]
    }).collect()
}
/// What is below its edge: panels with mirrors, and a golden rim.
fn skirt(reach: Vec2, deep: f32) -> RawModel {
    let mut s = Shape::default();
    let at = |u: f32, out: f32, y: f32| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        v(a.cos() * (reach.x + out), y, a.sin() * (reach.y + out))
    };
    s.sheet(192, 6, |u, t| at(u, -0.25 + 0.25 * t, -deep * (1.0 - t)), |u, t, _, n| {
        let k = (u * 48.0).fract();
        (if t > 0.82 || t < 0.14 || !(0.08..0.92).contains(&k) { Paint::Gold } else if (u * 48.0) as usize % 2 == 0 { Paint::Crimson } else { Paint::Tin }, lit(0.1, 1.0, n))
    });
    let rim: Vec<(Vec3, f32)> = (0..=120).map(|k| (at(k as f32 / 120.0, 0.0, -0.03), 0.075)).collect();
    s.tube(&rim, 9, even, glossy(Paint::Gold));
    let bulbs: Vec<Vec3> = (0..76).map(|k| at((k as f32 + 0.5) / 76.0, 0.07, -0.02)).collect();
    with_bulbs(painted(s), &bulbs, 0.075)
}
/// Three by three: the column in the middle, with mirrors, an organ, and a crown of lights.
fn column() -> RawModel {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (1.42, 0.0), (1.42, 0.16), (1.24, 0.22), (1.12, 0.26), (1.12, 1.50), (1.24, 1.56), (1.46, 1.66), (1.46, 1.84), (1.20, 1.92), (0.0, 1.92)], 64, |u, _, p, n| {
        let k = (u * 16.0).fract();
        let is_frame = !(0.10..0.90).contains(&k);
        (if !(0.24..1.52).contains(&p.y) { if (u * 32.0) as usize % 2 == 0 { Paint::ToyRed } else { Paint::Gold } } else if is_frame { Paint::Gold } else if (u * 16.0) as usize % 2 == 0 { Paint::Tin } else { Paint::Crimson }, lit(0.1, 1.0, n))
    });
    // A roof like a small tent.
    s.sheet(64, 10, |u, t| polar(if u >= 1.0 { 0.0 } else { u * TAU }, 1.40 * (1.0 - t).max(0.0), 1.86 + 0.95 * (0.5 * t + 0.5 * t.powf(2.2))), |u, _, _, n| (RED_AND_WHITE[(u * 16.0) as usize % 2], lit(0.15, 1.0, n)));
    s.ball(v(0.0, 2.86, 0.0), Vec3::splat(0.12), STILL, 11, Paint::Gold, (0.3, 1.0));
    // The pipes of an organ look at the viewer.
    for k in 0..9 {
        let x = -0.44 + 0.11 * k as f32;
        let high = 0.55 + 0.06 * (k as f32 - 4.0).abs();
        s.rod(v(x, 0.40, 1.16), v(x, 0.40 + high, 1.16), (0.046, 0.046), 10, Paint::Brass, (0.2, 1.0));
        s.brick(v(x, 0.54, 1.205), v(0.026, 0.020, 0.008), 0.004, STILL, Paint::Hollow, (0.0, 0.8));
    }
    s.brick(v(0.0, 0.34, 1.18), v(0.60, 0.07, 0.14), 0.03, STILL, Paint::Walnut, (0.1, 1.0));
    let bulbs: Vec<Vec3> = (0..32).map(|k| polar(k as f32 * TAU / 32.0, 1.49, 1.75)).chain((0..24).map(|k| polar(k as f32 * TAU / 24.0, 1.44, 0.12))).collect();
    with_bulbs(painted(s), &bulbs, 0.060).shining(v(0.0, 1.5, 2.3), rgb(1.0, 0.78, 0.48), 42_000.0, 6.5)
}
fn carousel() -> Draft {
    let air = by_night();
    let mut around = scenery(vec![rail()]);
    around.fullness = 0.0;
    around.pieces = vec![
        placed(skirt(REACH, 1.15), CORNER + DISK, 0.0),
        placed(painted(wheel_stand()).raised(-1.1), WHEEL[1], 0.0),
        placed(coaster().lowered(1.1), COASTER[1], 0.0),
        placed(flying(tent(2.2, 3.0, RED_AND_WHITE), 3.0, Paint::ToyBlue).lowered(1.1), vec2(14.6, 20.4), 0.0),
        Placed { size: 0.8, ..placed(flying(tent(1.9, 2.6, [Paint::ToyPurple, Paint::ToyYellow]), 2.6, Paint::ToyRed).lowered(1.4), vec2(-1.0, 1.0), 0.0) },
        Placed { size: 0.85, ..placed(flying(tent(1.9, 2.4, [Paint::ToyBlue, Paint::Petal]), 2.4, Paint::ToyYellow).lowered(1.3), vec2(25.6, 0.6), 0.0) },
        Placed { size: 0.9, turn: -0.2, ..placed(popcorn_cart().lowered(1.2), vec2(21.8, 0.2), 0.0) },
        Placed { size: 0.9, turn: 0.2, ..placed(high_striker().lowered(1.2), vec2(-1.3, 15.2), 0.0) },
        Placed { size: 0.9, ..placed(high_striker(), vec2(26.9, 11.2), 0.0) },
    ];
    for (x, y) in [(20.4, 15.6), (0.4, 16.4), (0.9, -0.6), (20.2, -0.9)] {
        around.pieces.push(placed(lamp_post(1.9).lowered(1.1).shining(v(0.0, 1.2, 0.7), rgb(1.0, 0.80, 0.52), 24_000.0, 5.5), vec2(x, y), 0.0));
    }
    for y in [5.6, 10.4] {
        around.pieces.push(placed(lamp_post(1.2).shining(v(0.0, 1.5, 0.5), rgb(1.0, 0.80, 0.52), 14_000.0, 4.0), vec2(24.0, y), 0.0));
    }
    // Between the lamps and the crown.
    around.pieces.push(placed(garland(v(0.0, 1.0, 0.0), v(20.0, 1.0, 0.8), 0.9, 44), vec2(0.4, 16.4), 0.0));
    around.land = Some(Land {
        gate: Some(Gate { model: painted(drawbridge(2.8, 2.8)).raised(0.05), at: vec2(23.4, 8.0), turn: PI / 2.0, lifted: 1.25, covers: Rect::new(21.0, 7.0, 24.0, 10.0) }),
        ..furniture(vec![round_deck(DISK, REACH), deck(vec2(23.88, 5.6), vec2(28.4, 11.8))], vec![((3, 3), column())])
    });
    around.pieces.push(placed(painted(platform(4.52, 6.2, 1.15)), vec2(25.64, 8.2), 0.0));
    around.drop = 1.12;
    Theme {
        blocks: [painted(hat_boxes()), painted(popcorn(1)), painted(prize())],
        barriers: bulwarks::blue_foot(),
        hammered: painted(strongbox()),
        facing: Facing::Viewer,
        rubble: [rubble(&[24, 25], 0.2), rubble(&[24, 10], 0.25), rubble(&[19, 3], 0.4), rubble(&[23, 4], 0.4), rubble(&[4, 23], 0.5)],
        floor: Ground { shine: 0.8, ..dry(8, rgb(1.25, 0.98, 0.82)) },
        ground: dry(9, rgb(0.52, 0.42, 0.50)),
        sky: day(&air),
        air,
        drift: Drift::Nothing,
        critters: None,
        scenery: Some(around),
    }
}
/// What is below a floor with four corners. The middle of its top is the origin.
fn platform(wide: f32, long: f32, deep: f32) -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, -deep / 2.0 - 0.01, 0.0), v(wide / 2.0, deep / 2.0, long / 2.0), 0.02, STILL, Paint::Walnut, (0.05, 0.9));
    for (x, z, half) in [(0.0, long / 2.0, v(wide / 2.0, 0.06, 0.05)), (0.0, -long / 2.0, v(wide / 2.0, 0.06, 0.05)), (wide / 2.0, 0.0, v(0.05, 0.06, long / 2.0)), (-wide / 2.0, 0.0, v(0.05, 0.06, long / 2.0))] {
        s.brick(v(x, -0.05, z), half, 0.02, STILL, Paint::Gold, (0.1, 1.0));
    }
    s
}

// --- The big top ---------------------------------------------------------------------------------

/// The middle of the ring, from the lower left corner, and how far it reaches.
const RING: Vec2 = Vec2::new(12.5, 8.5);
const EDGE: Vec2 = Vec2::new(13.7, 9.7);

/// What jugglers throw, in a crate.
fn clubs() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.18, 0.0), v(0.35, 0.18, 0.28), 0.03, STILL, Paint::ToyBlue, (0.05, 1.0));
    s.brick(v(0.0, 0.19, 0.285), v(0.26, 0.09, 0.012), 0.008, STILL, Paint::Gold, (0.2, 1.0));
    for (k, (x, z, lean)) in [(-0.20, 0.06, 0.25), (0.02, -0.08, -0.05), (0.21, 0.05, -0.30), (-0.06, 0.13, 0.05), (0.12, -0.14, -0.18)].into_iter().enumerate() {
        let place = Transform::from_xyz(x, 0.28, z).with_rotation(Quat::from_rotation_z(lean));
        spun(&mut s, place, &[(0.0, 0.0), (0.045, 0.02), (0.090, 0.22), (0.075, 0.34), (0.030, 0.46), (0.026, 0.58), (0.040, 0.61), (0.0, 0.64)], 14, [Paint::ToyRed, Paint::Petal, Paint::ToyYellow][k % 3]);
        hoop(&mut s, place * v(0.0, 0.30, 0.0), Quat::from_rotation_z(lean), 0.082, 0.014, Paint::Gold);
    }
    s
}
/// The low wall around the ring, in pieces of two colours.
fn curb(reach: Vec2) -> RawModel {
    let mut s = Shape::default();
    for k in 0..64 {
        let a = (k as f32 + 0.5) * TAU / 64.0;
        let at = v(a.cos() * reach.x, 0.17, a.sin() * reach.y);
        let way = v(-a.sin() * reach.x, 0.0, a.cos() * reach.y);
        let turn = Quat::from_rotation_y(-way.z.atan2(way.x));
        s.brick(at, v(way.length() * TAU / 128.0 * 0.97, 0.17, 0.26), 0.05, turn, if k % 2 == 0 { Paint::Crimson } else { Paint::Petal }, (0.05, 1.0));
        s.brick(at + Vec3::Y * 0.19, v(way.length() * TAU / 128.0, 0.03, 0.30), 0.02, turn, Paint::Gold, (0.1, 1.0));
    }
    let bulbs: Vec<Vec3> = (0..64).map(|k| k as f32 * TAU / 64.0).map(|a| v(a.cos() * (reach.x - 0.27), 0.20, a.sin() * (reach.y - 0.27))).collect();
    with_bulbs(painted(s), &bulbs, 0.050)
}
/// Rows of benches in a part of a circle. Everything is measured from the middle of the ring.
struct Stand {
    from: f32,
    to: f32,
    rows: usize,
}
impl Stand {
    fn row(k: usize) -> (Vec2, f32) {
        (EDGE + Vec2::splat(1.25 + 0.92 * k as f32), 0.42 + 0.44 * k as f32)
    }
    fn at(reach: Vec2, a: f32, y: f32) -> Vec3 {
        v(a.cos() * reach.x, y, a.sin() * reach.y)
    }
    fn benches(&self) -> Shape {
        let mut s = Shape::default();
        for k in 0..self.rows {
            let (reach, y) = Self::row(k);
            let count = 26;
            for i in 0..count {
                let a = self.from + (self.to - self.from) * (i as f32 + 0.5) / count as f32;
                let way = Self::at(reach, a + 0.01, 0.0) - Self::at(reach, a - 0.01, 0.0);
                let turn = Quat::from_rotation_y(-way.z.atan2(way.x));
                let half = way.length() / 0.02 * (self.to - self.from).abs() / count as f32 / 2.0;
                s.brick(Self::at(reach, a, y / 2.0 - 0.06), v(half * 1.03, y / 2.0, 0.46), 0.02, turn, if k % 2 == 0 { Paint::Navy } else { Paint::ToyPurple }, (0.0, 0.65));
                s.brick(Self::at(reach, a, y - 0.03), v(half * 1.03, 0.035, 0.36), 0.015, turn, Paint::Beech, (0.05, 0.8));
            }
        }
        s
    }
    /// Every third of those who have come, so that they can move by turns.
    fn crowd(&self, part: usize, seed: u32) -> Shape {
        let (mut s, mut c) = (Shape::default(), Chance::new(seed));
        let coats = [Paint::ToyRed, Paint::ToyBlue, Paint::ToyYellow, Paint::ToyGreen, Paint::ToyPurple, Paint::ToyOrange, Paint::Teddy, Paint::Tin, Paint::Pink];
        let hairs = [Paint::Walnut, Paint::Coal, Paint::Ginger, Paint::Straw, Paint::Bark, Paint::Canvas];
        for k in 0..self.rows {
            let (reach, y) = Self::row(k);
            let count = ((self.to - self.from).abs() * reach.x / 0.52) as usize;
            for i in 0..count {
                let (skip, coat, hair, tall) = (c.unit() < 0.10, coats[(c.unit() * 9.0) as usize % 9], hairs[(c.unit() * 6.0) as usize % 6], c.range(0.90, 1.12));
                if skip || (i + k) % 3 != part {
                    continue;
                }
                let a = self.from + (self.to - self.from) * (i as f32 + 0.5) / count as f32;
                let at = Self::at(reach, a, y);
                let inwards = v(-a.cos(), 0.0, -a.sin());
                s.ball(at + Vec3::Y * 0.17 * tall, v(0.165, 0.20 * tall, 0.13), STILL, 8, coat, (0.0, 0.85));
                let head = at + Vec3::Y * 0.46 * tall;
                s.ball(head, Vec3::splat(0.115), STILL, 9, if i % 4 == 1 { Paint::Teddy } else { Paint::Flesh }, (0.05, 0.9));
                s.ball(head - inwards * 0.035 + Vec3::Y * 0.035, v(0.122, 0.105, 0.122), STILL, 8, hair, (0.0, 0.8));
                if i % 5 == 0 {
                    // Up with the hands.
                    for side in [-1.0, 1.0] {
                        let out = v(-inwards.z, 0.0, inwards.x) * side;
                        s.rod(at + out * 0.14 + Vec3::Y * 0.28, at + out * 0.24 + Vec3::Y * 0.66 * tall, (0.045, 0.040), 6, coat, (0.0, 0.85));
                        s.ball(at + out * 0.24 + Vec3::Y * 0.69 * tall, Vec3::splat(0.05), STILL, 6, Paint::Flesh, (0.1, 0.9));
                    }
                }
            }
        }
        s
    }
}
const STANDS: [Stand; 2] = [Stand { from: PI + 0.42, to: 1.5 * PI - 0.22, rows: 4 }, Stand { from: 1.5 * PI + 0.22, to: TAU - 0.42, rows: 4 }];

/// For whatever flashes in the audience: somewhere on one of the benches, in tiles and how high.
pub fn somebody(which: f32, along: f32, row: f32) -> Vec3 {
    let stand = &STANDS[(which * 2.0) as usize % 2];
    let (reach, y) = Stand::row((row * stand.rows as f32) as usize % stand.rows);
    let at = Stand::at(reach, stand.from + (stand.to - stand.from) * along, y + 0.45);
    v(RING.x - 0.5 + at.x, at.y, RING.y - 0.5 - at.z)
}
/// The inside of the tent, behind everybody.
fn canvas_wall() -> Shape {
    let mut s = Shape::default();
    let (reach, _) = Stand::row(4);
    let reach = reach + Vec2::splat(0.4);
    for back in [false, true] {
        s.sheet(120, 12, |u, t| {
            let u = if back { 1.0 - u } else { u };
            let a = PI + 0.10 + (PI - 0.20) * u;
            let folds = 0.07 * (u * 240.0).sin() * (1.0 - t);
            v(a.cos() * (reach.x + folds) * (1.0 - 0.16 * t * t), 6.4 * t, a.sin() * (reach.y + folds) * (1.0 - 0.16 * t * t))
        }, |u, t, _, _| ([Paint::Crimson, Paint::Canvas][(u * 40.0) as usize % 2], 0.60 - 0.42 * t));
    }
    s
}
/// Where everybody comes in: a curtain with a golden frame and a star.
fn curtain() -> RawModel {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.rod(v(side * 1.75, 0.0, 0.1), v(side * 1.75, 2.9, 0.1), (0.13, 0.12), 14, Paint::Gold, (0.1, 1.0));
        s.ball(v(side * 1.75, 3.02, 0.1), Vec3::splat(0.19), STILL, 12, Paint::Gold, (0.2, 1.0));
        for k in 0..9 {
            let x = side * (0.10 + 0.185 * k as f32);
            let pulled = 1.0 - 0.10 * (k as f32 / 8.0);
            s.tube(&[(v(x, 0.02, 0.0), 0.0), (v(x, 0.02, 0.0), 0.125), (v(x + side * 0.10 * (1.0 - pulled), 1.0, 0.0), 0.105), (v(x, 2.7, 0.0), 0.12), (v(x, 2.7, 0.0), 0.0)], 10, even, |_, t, _, n| (if t < 0.12 { Paint::Gold } else { Paint::Wagon }, lit(0.0, 0.95, n)));
        }
    }
    s.brick(v(0.0, 2.82, 0.12), v(1.85, 0.22, 0.12), 0.05, STILL, Paint::Crimson, (0.1, 1.0));
    for k in 0..12 {
        s.ball(v(-1.54 + 0.28 * k as f32, 2.60, 0.16), v(0.14, 0.14, 0.05), STILL, 9, Paint::Gold, (0.2, 1.0));
    }
    s.add(&star(0.52, Paint::Gold), on(0.0, 3.12, 0.22));
    let bulbs: Vec<Vec3> = (0..17).map(|k| v(-1.6 + 0.2 * k as f32, 2.96, 0.27)).collect();
    with_bulbs(painted(s), &bulbs, 0.055)
}
/// With five points, upright, as large as this.
pub fn star(size: f32, paint: Paint) -> Shape {
    let mut s = Shape::default();
    let corner = |k: usize| {
        let a = PI / 2.0 + k as f32 * PI / 5.0;
        v(a.cos(), a.sin(), 0.0) * size * if k % 2 == 0 { 1.0 } else { 0.45 }
    };
    for k in 0..10 {
        let (a, b) = (corner(k), corner((k + 1) % 10));
        s.flat(&[Vec3::Z * size * 0.16, a, b], paint, 0.75 + 0.25 * (k % 2) as f32);
        s.flat(&[-Vec3::Z * size * 0.16, b, a], paint, 0.75 + 0.25 * (k % 2) as f32);
    }
    s
}
/// It stands on a drum, on three legs, and waves with the fourth.
fn elephant() -> RawModel {
    let hide = |_: f32, t: f32, p: Vec3, n: Vec3| (Paint::Slate, (lit(0.05, 1.0, n) * (0.90 + 0.10 * (t * 60.0 + p.x * 9.0).sin())).clamp(0.0, 1.0));
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (1.30, 0.0), (1.30, 0.10), (1.22, 0.14), (1.06, 0.62), (1.14, 0.66), (1.14, 0.78), (0.0, 0.78)], 48, |u, _, p, n| (if !(0.12..0.64).contains(&p.y) { Paint::Gold } else { [Paint::ToyBlue, Paint::ToyYellow][(u * 16.0) as usize % 2] }, lit(0.1, 1.0, n)));
    let y = 0.78;
    s.tube(&flow(&[(v(0.0, y + 1.22, -0.98), 0.05), (v(0.0, y + 1.20, -0.78), 0.55), (v(0.0, y + 1.16, -0.20), 0.76), (v(0.0, y + 1.26, 0.36), 0.62), (v(0.0, y + 1.32, 0.60), 0.20)], 7), 26, even, hide);
    for (x, z, lifted) in [(-0.40, -0.52, false), (0.40, -0.52, false), (-0.38, 0.28, false), (0.42, 0.34, true)] {
        if lifted {
            s.tube(&flow(&[(v(x, y + 0.95, z), 0.27), (v(x + 0.06, y + 0.78, z + 0.48), 0.22), (v(x + 0.08, y + 0.48, z + 0.56), 0.21), (v(x + 0.08, y + 0.42, z + 0.57), 0.0)], 5), 16, even, hide);
        } else {
            s.tube(&flow(&[(v(x, y + 0.95, z), 0.29), (v(x, y + 0.45, z), 0.23), (v(x, y + 0.06, z), 0.25), (v(x, y, z), 0.0)], 5), 16, even, hide);
            for k in 0..4 {
                s.ball(v(x - 0.15 + 0.10 * k as f32, y + 0.06, z + 0.215), v(0.045, 0.050, 0.030), STILL, 7, Paint::Bone, (0.2, 1.0));
            }
        }
    }
    // A blanket with a golden edge.
    s.sheet(26, 10, |u, t| {
        let a = PI * (0.10 + 0.80 * u);
        v(a.cos() * 0.82, y + 1.20 + a.sin() * 0.80, 0.24 - 0.74 * t)
    }, |u, t, _, n| (if !(0.09..0.91).contains(&t) || !(0.07..0.93).contains(&u) { Paint::Gold } else { Paint::Crimson }, lit(0.2, 1.0, n)));
    s.tube(&flow(&[(v(0.0, y + 1.30, -0.96), 0.06), (v(0.05, y + 1.05, -1.18), 0.04), (v(0.10, y + 0.72, -1.14), 0.05), (v(0.10, y + 0.66, -1.14), 0.0)], 5), 9, even, hide);
    // Its head, with the ears spread.
    let head = v(0.0, y + 1.66, 0.82);
    s.sheet(32, 18, |u, t| head + on_ball(u, t) * v(0.47, 0.52, 0.45), hide);
    s.tube(&flow(&[(head + v(0.0, -0.10, 0.32), 0.24), (head + v(0.0, -0.34, 0.68), 0.17), (head + v(0.04, -0.10, 1.05), 0.12), (head + v(0.08, 0.40, 1.08), 0.095), (head + v(0.08, 0.66, 0.96), 0.080), (head + v(0.08, 0.68, 0.95), 0.0)], 7), 15, |_, t| 1.0 + 0.04 * (t * 90.0).sin(), hide);
    for side in [-1.0, 1.0] {
        s.ball(head + v(side * 0.30, 0.12, 0.33), v(0.058, 0.065, 0.050), STILL, 9, Paint::Petal, (0.3, 1.0));
        s.ball(head + v(side * 0.31, 0.12, 0.375), Vec3::splat(0.032), STILL, 7, Paint::Hollow, (0.0, 0.9));
        s.tube(&flow(&[(head + v(side * 0.21, -0.26, 0.30), 0.075), (head + v(side * 0.27, -0.46, 0.60), 0.060), (head + v(side * 0.26, -0.36, 0.88), 0.0)], 5), 10, even, glossy(Paint::Fang));
    }
    // A cap with a feather.
    spun(&mut s, Transform::from_translation(head + v(0.0, 0.46, 0.05)).with_rotation(Quat::from_rotation_x(0.12)), &[(0.40, 0.0), (0.36, 0.06), (0.26, 0.13), (0.0, 0.18)], 28, Paint::Crimson);
    hoop(&mut s, head + v(0.0, 0.47, 0.05), Quat::from_rotation_x(0.12), 0.39, 0.035, Paint::Gold);
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.22;
        s.leaf(head + v(0.0, 0.62, 0.10), v(a.sin() * 0.55, a.cos() * 0.62, -0.06), 0.17, Vec3::Z, [Paint::ToyBlue, Paint::ToyYellow, Paint::Petal][k % 3], (1.0, 0.4));
    }
    let ear = |side: f32| {
        let mut e = Shape::default();
        for back in [false, true] {
            e.sheet(16, 8, |u, t| {
                let u = if back != (side < 0.0) { 1.0 - u } else { u };
                let a = -0.45 * PI + 0.98 * PI * u;
                let r = t * (0.66 + 0.10 * (a * 2.0).sin());
                v(side * a.cos() * r, a.sin() * r, -0.16 * t * t + if back { -0.02 } else { 0.0 })
            }, move |_, t, _, n| (if back || t > 0.86 { Paint::Slate } else { Paint::Sucker }, 0.25 + 0.6 * n.z.abs()));
        }
        e.finish()
    };
    painted(s)
        .and(ear(-1.0), Skin::Painted, Transform::from_translation(head + v(-0.36, 0.06, -0.02)), Some(Motion::Sway(0.05)))
        .and(ear(1.0), Skin::Painted, Transform::from_translation(head + v(0.36, 0.06, -0.02)), Some(Motion::Sway(0.05)))
}
/// Loud, and large enough for a person.
fn cannon() -> Shape {
    let mut s = Shape::default();
    let turn = Quat::from_rotation_z(0.62);
    let at = |x: f32, y: f32| v(0.0, 0.95, 0.0) + turn * v(x, y, 0.0);
    s.tube(&[(at(-0.95, 0.0), 0.0), (at(-0.93, 0.0), 0.20), (at(-0.75, 0.0), 0.44), (at(-0.3, 0.0), 0.47), (at(1.25, 0.0), 0.37), (at(1.27, 0.0), 0.47), (at(1.45, 0.0), 0.47), (at(1.45, 0.0), 0.33), (at(1.0, 0.0), 0.31), (at(1.0, 0.0), 0.0)], 32, even, |_, t, p, n| {
        let along = (turn.inverse() * (p - v(0.0, 0.95, 0.0))).x;
        (if t > 0.80 { Paint::Hollow } else if along > 1.2 || (along + 0.3).abs() < 0.10 { Paint::Gold } else { [Paint::ToyRed, Paint::Petal][((along + 3.0) * 2.6) as usize % 2] }, lit(0.05, 1.0, n))
    });
    for z in [-0.56, 0.56] {
        hoop(&mut s, v(-0.10, 0.62, z), Quat::from_rotation_x(PI / 2.0), 0.56, 0.075, Paint::ToyBlue);
        for k in 0..8 {
            let a = k as f32 * TAU / 8.0;
            s.rod(v(-0.10, 0.62, z), v(-0.10 + 0.54 * a.cos(), 0.62 + 0.54 * a.sin(), z), (0.040, 0.032), 7, Paint::Gold, (0.1, 1.0));
        }
        s.ball(v(-0.10, 0.62, z * 1.12), v(0.12, 0.12, 0.06), STILL, 10, Paint::Gold, (0.2, 1.0));
    }
    s
}
/// One of the poles that everything hangs on, with a lamp that looks down into the ring.
fn pole(side: f32) -> RawModel {
    let mut s = Shape::default();
    s.sheet(28, 60, |u, t| polar(if u >= 1.0 { 0.0 } else { u * TAU }, 0.17, 6.4 * t), |u, t, _, n| (RED_AND_WHITE[((u + t * 7.0) * 2.0).floor() as usize % 2], lit(0.05, 0.95, n)));
    spun(&mut s, HERE, &[(0.0, 0.0), (0.42, 0.0), (0.42, 0.12), (0.26, 0.22), (0.0, 0.22)], 26, Paint::Gold);
    let turn = Quat::from_rotation_z(side * 0.7) * Quat::from_rotation_x(-0.5);
    spun(&mut s, Transform::from_xyz(side * 0.34, 3.5, 0.2).with_rotation(turn), &[(0.26, -0.26), (0.20, 0.0), (0.14, 0.24), (0.0, 0.26)], 22, Paint::Iron);
    let mut light = Shape::default();
    light.ball(v(side * 0.34, 3.5, 0.2) + turn * v(0.0, -0.24, 0.0), v(0.22, 0.08, 0.22), turn, 12, Paint::Mould, (1.0, 1.0));
    painted(s).and(light.finish(), Skin::Lamp, HERE, None).shining(v(side * 1.0, 3.0, 0.9), rgb(1.0, 0.88, 0.70), 24_000.0, 8.0)
}

fn big_top() -> Draft {
    let air = Air {
        sun: v(-3.0, 10.0, 4.0),
        sunlight: rgb(1.0, 0.86, 0.66),
        lux: 380.0,
        above: rgb(0.46, 0.26, 0.32),
        around: rgb(0.62, 0.36, 0.34),
        below: rgb(0.26, 0.15, 0.10),
        strength: 58.0,
        smoke: rgb(0.30, 0.22, 0.22),
        exposure: 1.02,
        saturation: 1.14,
        vignette: 0.60,
    };
    let mut around = scenery((0..2).map(fence).collect());
    around.fullness = 0.0;
    let middle = CORNER + RING;
    around.pieces = vec![placed(curb(EDGE), middle, 0.0), placed(painted(canvas_wall()), middle, 0.0), placed(curtain(), vec2(12.0, 19.3), 0.0)];
    for (k, stand) in STANDS.iter().enumerate() {
        around.pieces.push(placed(painted(stand.benches()), middle, 0.0));
        for part in 0..3 {
            around.pieces.push(placed(painted(stand.crowd(part, 7200 + k as u32)).moving(Motion::Bob(0.05 + 0.02 * part as f32)), middle, 0.0));
        }
    }
    around.pieces.extend([
        Placed { size: 0.92, turn: 0.75, ..placed(elephant(), vec2(-1.2, 1.2), 0.0) },
        Placed { size: 0.95, turn: PI + 0.35, ..placed(painted(cannon()), vec2(25.6, 1.0), 0.0) },
        placed(pole(1.0), vec2(1.2, 17.3), 0.0),
        placed(pole(-1.0), vec2(22.8, 17.3), 0.0),
    ]);
    around.land = Some(furniture(vec![round_deck(RING, EDGE)], vec![]));
    around.drop = 0.03;
    Theme {
        blocks: [painted(clubs()), painted(popcorn(0)), painted(hat_boxes())],
        barriers: bulwarks::blue_foot(),
        hammered: painted(strongbox()),
        facing: Facing::Viewer,
        rubble: [rubble(&[24, 23], 0.5), rubble(&[23, 10], 0.25), rubble(&[24, 25], 0.2), rubble(&[23, 4], 0.4), rubble(&[23, 24, 25], 0.5)],
        floor: Ground { shine: 0.15, ..dry(2, rgb(0.92, 0.70, 0.52)) },
        ground: dry(3, rgb(0.44, 0.24, 0.24)),
        sky: day(&air),
        air,
        drift: Drift::Dust,
        critters: None,
        scenery: Some(around),
    }
}

/// Those after the first one.
pub fn drafts() -> Vec<Draft> {
    vec![carousel(), big_top()]
}

trait Lowered {
    fn lowered(self, by: f32) -> Self;
}
impl Lowered for RawModel {
    /// All parts of it, and its lights, for ground that lies deeper than the board.
    fn lowered(mut self, by: f32) -> Self {
        // The others hang on the first one.
        self.parts[0].at.translation.y -= by;
        self
    }
}

// --- Crooked Carnival, for everybody against everybody -------------------------------------------

/// How deep the ground is below the stage that the board is on, and how far that goes on around it.
const LOW: f32 = 1.1;
const AROUND: f32 = 1.15;

/// Where the middle of the ferris wheel is on such a board, and that of the roller coaster.
pub fn rides(width: i32, height: i32) -> [Vec2; 2] {
    let (middle, far) = (width as f32 / 2.0 - 0.5, height as f32 + 3.3);
    let aside = (width as f32 * 0.28).max(4.8);
    [vec2(middle + aside, far), vec2(middle - aside, far + 0.4)]
}

/// The edge of the stage: panels, a golden rim, and bulbs all along it. The middle of its top is the origin.
fn edge(wide: f32, long: f32) -> RawModel {
    let mut s = platform(wide, long, LOW);
    let ways = [(0.0, long / 2.0, wide, 0.0), (0.0, -long / 2.0, wide, PI), (wide / 2.0, 0.0, long, PI / 2.0), (-wide / 2.0, 0.0, long, -PI / 2.0)];
    let mut bulbs = vec![];
    for (x, z, side, turn) in ways {
        let turn = Quat::from_rotation_y(turn);
        let count = (side / 0.95).round().max(1.0) as usize;
        for k in 0..count {
            let along = ((k as f32 + 0.5) / count as f32 - 0.5) * side;
            let at = v(x, 0.0, z) + turn * v(along, 0.0, 0.0);
            let half = side / count as f32 / 2.0 - 0.06;
            s.brick(at + turn * v(0.0, -LOW / 2.0 - 0.05, 0.02), v(half, LOW / 2.0 - 0.14, 0.03), 0.02, turn, if k % 2 == 0 { Paint::Crimson } else { Paint::Tin }, (0.1, 1.0));
            bulbs.extend([-0.25, 0.25].map(|off| at + turn * v(off * side / count as f32 * 2.0, -0.02, 0.09)));
        }
    }
    with_bulbs(painted(s), &bulbs, 0.065)
}

fn on_the_midway(rules: &Rules) -> Fitted {
    let size = arenas::size(rules);
    let all = size + 2.0 * AROUND;
    let deck = deck(Vec2::splat(-AROUND), size + AROUND);
    let mut pieces = vec![placed(edge(all.x, all.y), size / 2.0 - 0.5, 0.0)];
    let [wheel, coaster] = rides(rules.width, rules.height);
    let mut spots = vec![thing(0, 0.0), thing(1, 0.0)];
    (spots[0].at, spots[1].at) = (wheel, coaster);
    let behind = size.y + 7.0;
    let tents = [thing(2, 2.4), thing(3, 2.1), thing(4, 2.1)];
    spots.extend(row(&tents, vec2(-4.0, behind), vec2(size.x + 4.0, behind)));
    for x in [-3.9, size.x + 3.9] {
        spots.extend(row(&[thing(3, 2.1).scaled(0.9), thing(6, 0.9).scaled(0.9), thing(5, 1.4).scaled(0.9).turned(if x < 0.0 { 0.3 } else { -0.3 }), thing(4, 2.1).scaled(0.9)], vec2(x, -1.6), vec2(x, size.y + 0.8)));
    }
    spots.extend(row(&[thing(5, 1.5).scaled(0.85), thing(6, 1.0).scaled(0.8), thing(8, 1.2)], vec2(-1.0, -3.1), vec2(size.x + 1.0, -3.1)));
    spots.extend(arenas::aside(size, 9.0, 5.2, &[thing(4, 2.5), thing(5, 1.9).turned(0.3), thing(2, 2.8), thing(6, 1.4), thing(3, 2.5)]));
    // Lamps with lights on a wire between them, along the back.
    let count = (size.x / 7.0).round().max(1.0) as usize;
    let far = size.y + AROUND + 0.45;
    let post = |k: usize| -0.5 + (size.x + 1.0) * k as f32 / count as f32;
    spots.extend((0..=count).map(|k| thing(7, 0.0).at(post(k), far)));
    for k in 0..count {
        let long = post(k + 1) - post(k);
        pieces.push(placed(garland(v(0.0, 1.0, 0.0), v(long, 1.0, 0.0), 0.35 + 0.03 * long, (long * 2.2) as usize), vec2(post(k), far) - 0.5, 0.0));
    }
    spots.extend([-1.6, size.x + 1.6].map(|x| thing(7, 0.0).at(x, -0.6)));
    Fitted { spots, pieces, decks: vec![deck], beyond: None }
}

/// A stage on the midway, with carousels in its floor.
pub fn arena() -> Draft {
    let stock = vec![
        painted(wheel_stand()).raised(-LOW),
        coaster().lowered(LOW),
        flying(tent(2.2, 3.0, RED_AND_WHITE), 3.0, Paint::ToyBlue).lowered(LOW),
        flying(tent(1.9, 2.6, [Paint::ToyPurple, Paint::ToyYellow]), 2.6, Paint::ToyRed).lowered(LOW),
        flying(tent(1.9, 2.4, [Paint::ToyBlue, Paint::Petal]), 2.4, Paint::ToyYellow).lowered(LOW),
        popcorn_cart().lowered(LOW),
        high_striker().lowered(LOW),
        lamp_post(1.9).lowered(LOW).shining(v(0.0, 1.2, 0.7), rgb(1.0, 0.80, 0.52), 24_000.0, 5.5),
        painted(planter(0)).lowered(LOW),
    ];
    let mut own = arenas::fitted(carousel(), stock, on_the_midway);
    own.scenery.as_mut().expect("it has some").drop = LOW + 0.02;
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for (name, shape) in [
            ("popcorn", popcorn(0)), ("boxes", hat_boxes()), ("prize", prize()), ("strongbox", strongbox()), ("fence", fence(0)), ("pennant", pennant(Paint::ToyRed)), ("clubs", clubs()),
        ] {
            shape.check_faces(name, 16_000);
        }
        for (name, shape) in [
            ("tent", tent(2.0, 2.9, RED_AND_WHITE)), ("stand", wheel_stand()), ("swan", swan()), ("bridge", drawbridge(3.0, 2.8)), ("platform", platform(4.0, 6.0, 1.0)), ("benches", STANDS[0].benches()), ("crowd", STANDS[1].crowd(0, 1)),
            ("canvas", canvas_wall()), ("star", star(0.5, Paint::Gold)), ("planter", planter(0)), ("round planter", planter(1)), ("cannon", cannon()),
        ] {
            shape.check_faces(name, 90_000);
        }
        for (name, model) in [("lamp", lamp_post(1.7)), ("arch", archway(3.2)), ("booth", duck_booth(0)), ("cart", popcorn_cart()), ("striker", high_striker()), ("coaster", coaster()), ("skirt", skirt(REACH, 1.1)), ("column", column()), ("curb", curb(EDGE)), ("curtain", curtain()), ("elephant", elephant()), ("pole", pole(1.0))] {
            assert!(model.parts.iter().all(|p| p.mesh.count_vertices() > 0), "{name}");
        }
    }
}
