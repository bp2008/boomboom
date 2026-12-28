//! A temple at the bottom of the sea: the gate with its eye and the kings who guard it, the halls where fish live now,
//! and the abyss below, where nothing shines but what lives there. For whatever moves see [`super::depths`].

use super::{
    arenas::{self, row, thing},
    bulwarks,
    Chance,
    models::{STILL, polar, v},
    pirates::CORNER,
    saurs::flow,
    shape::{Paint, Shape, lit, on_ball},
    theme::{Air, Draft, Drift, Facing, Fitted, Gate, Ground, HERE, Land, Motion, Placed, RawModel, Skin, Theme, day, dry, painted, placed, prop, rgb, rubble, scenery},
    toys::{even, glossy, hoop, on, spun},
};
use bevy::prelude::*;
use boomboom_rules::{Dir, Pos, Terrain, World as Rules};
use std::f32::consts::{PI, TAU};

pub fn overview(stage: u8) -> Option<Rect> {
    Some(match stage {
        0 => Rect::new(-2.6, -2.2, 31.4, 18.0),
        1 => Rect::new(-1.8, -2.4, 36.8, 18.4),
        _ => Rect::new(-2.6, -2.4, 27.6, 20.8),
    })
}

// --- What grows on everything --------------------------------------------------------------------

/// Small craters of lime, scattered over whatever `at` gives the places of.
fn barnacles(s: &mut Shape, seed: u32, count: usize, at: impl Fn(&mut Chance) -> (Vec3, Vec3)) {
    let mut c = Chance::new(seed);
    for _ in 0..count {
        let (place, up) = at(&mut c);
        let size = c.range(0.018, 0.042);
        let turn = Quat::from_rotation_arc(Vec3::Y, up.normalize_or(Vec3::Y));
        spun(s, Transform::from_translation(place).with_rotation(turn), &[(size * 1.5, -size * 0.4), (size, size * 0.9), (size * 0.6, size), (size * 0.5, size * 0.4), (0.0, size * 0.4)], 8, Paint::Bone);
    }
}
/// It branches a few times, and gets thinner.
fn branch(s: &mut Shape, c: &mut Chance, from: Vec3, way: Vec3, long: f32, thick: f32, left: usize, paint: Paint) {
    let bend = (way + c.direction() * 0.25).normalize_or(Vec3::Y);
    let to = from + bend * long;
    let tip = if left == 0 { thick * 0.75 } else { thick * 0.80 };
    s.tube(&[(from, thick), (from.lerp(to, 0.5) + c.direction() * long * 0.06, thick * 0.92), (to, tip), (to + bend * tip * 0.8, 0.0)], 7, even, move |_, t, p, n| {
        (if left == 0 && t > 0.6 { Paint::Bone } else { paint }, lit(0.05, 0.55 + p.y.min(0.6) * 0.75, n))
    });
    if left > 0 {
        for k in 0..if c.unit() < 0.35 { 3 } else { 2 } {
            let a = k as f32 * 2.2 + c.range(0.0, 1.5);
            let out = (bend + polar(a, 0.75, 0.15)).normalize_or(Vec3::Y);
            let next = long * c.range(0.66, 0.88);
            branch(s, c, to - bend * thick * 0.4, out, next, tip, left - 1, paint);
        }
    }
}
fn coral(seed: u32, paint: Paint) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    s.ball(v(0.0, 0.02, 0.0), v(0.30, 0.11, 0.28), STILL, 10, Paint::Stone, (0.05, 0.7));
    for k in 0..5 {
        let a = k as f32 * TAU / 5.0 + c.range(-0.3, 0.3);
        branch(&mut s, &mut c, polar(a, 0.09, 0.06), polar(a, 0.55, 1.0).normalize(), 0.23, 0.052, 3, paint);
    }
    s
}
/// A fan like lace, as wide as a tile.
fn sea_fan(seed: u32, paint: Paint) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    let mut open = vec![(v(0.0, 0.0, 0.0), 0.0f32, 0.030f32, 0usize)];
    while let Some((from, lean, thick, depth)) = open.pop() {
        let long = 0.17 * c.range(0.8, 1.15) * 0.93f32.powi(depth as i32);
        let to = from + v(lean.sin() * long, lean.cos() * long, c.range(-0.02, 0.02));
        s.tube(&[(from, thick), (to, thick * 0.78)], 5, even, move |_, _, p, n| (paint, lit(0.1, 0.55 + 0.5 * p.y, n)));
        if depth < 5 {
            for side in [-1.0, 1.0] {
                open.push((to, lean + side * c.range(0.20, 0.42), thick * 0.78, depth + 1));
            }
        }
    }
    s
}
/// Long leaves that bend in the current.
fn kelp(seed: u32, high: f32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    for _ in 0..5 {
        let (a, r, tall) = (c.range(0.0, TAU), c.range(0.03, 0.20), high * c.range(0.6, 1.0));
        let (root, turn, twist) = (polar(a, r, 0.0), c.range(0.0, TAU), c.range(1.0, 2.6));
        for back in [false, true] {
            s.sheet(1, 9, |u, t| {
                let side = (if back { 1.0 - u } else { u } - 0.5) * 0.16 * (PI * (0.06 + 0.92 * t)).sin().max(0.05) * (1.0 + 0.25 * (t * 25.0).sin());
                let facing = turn + twist * t;
                let sway = v((t * 4.0 + a).sin() * 0.11, 0.0, (t * 3.1 + a * 2.0).cos() * 0.09) * t;
                root + sway + v(facing.cos() * side, tall * t, facing.sin() * side)
            }, |_, t, _, n| (Paint::Kelp, lit(0.1, 0.35 + 0.65 * t, n)));
        }
    }
    s
}
fn starfish(at: Vec3, size: f32, turn: f32, paint: Paint) -> Shape {
    let mut s = Shape::default();
    for k in 0..5 {
        let a = turn + k as f32 * TAU / 5.0;
        s.tube(&[(at, size * 0.30), (at + polar(a, size * 0.5, size * 0.04), size * 0.20), (at + polar(a, size, 0.0), size * 0.05), (at + polar(a, size * 1.04, 0.0), 0.0)], 7, even, move |u, _, _, n| {
            (if (u - 0.25).abs() < 0.08 { Paint::Bone } else { paint }, lit(0.1, 1.0, n))
        });
    }
    s
}
/// One that lies in the sand, with grooves.
fn scallop(at: Vec3, size: f32, turn: f32, paint: Paint) -> Shape {
    let mut one = Shape::default();
    one.sheet(26, 6, |u, t| {
        let a = PI * (0.08 + 0.84 * u);
        let groove = 1.0 + 0.055 * (a * 22.0).cos() * t;
        v(-a.cos() * t * groove, 0.30 * (1.0 - t * t) * groove, a.sin() * t * groove)
    }, |u, t, _, n| (if ((t * 4.0) as i32) % 2 == 0 { paint } else { Paint::Bone }, lit(0.15, 0.7 + 0.3 * (u * 80.0).cos(), n)));
    let mut s = Shape::default();
    s.add(&one, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size)));
    s
}
fn urn(paint: Paint) -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (0.075, 0.0), (0.080, 0.03), (0.13, 0.12), (0.185, 0.28), (0.18, 0.40), (0.12, 0.50), (0.065, 0.55), (0.060, 0.62), (0.095, 0.66), (0.090, 0.69), (0.055, 0.66), (0.045, 0.52), (0.0, 0.50)], 24, move |_, t, p, n| {
        let is_band = (0.30..0.34).contains(&p.y) || (0.40..0.425).contains(&p.y) && t < 0.6;
        (if is_band { Paint::Coal } else { paint }, lit(0.05, 0.95, n))
    });
    for side in [-1.0, 1.0] {
        s.tube(&flow(&[(v(side * 0.065, 0.61, 0.0), 0.017), (v(side * 0.17, 0.60, 0.0), 0.017), (v(side * 0.145, 0.43, 0.0), 0.017)], 5), 7, even, glossy(paint));
    }
    s
}

// --- On the tiles --------------------------------------------------------------------------------

/// Three jars that somebody has left here for two thousand years.
fn urns() -> Shape {
    let mut s = Shape::default();
    s.add(&urn(Paint::Terracotta), on(-0.19, 0.0, 0.06).with_scale(Vec3::splat(1.12)));
    s.add(&urn(Paint::Sandstone), on(0.18, 0.0, -0.14).with_rotation(Quat::from_rotation_y(0.9)).with_scale(Vec3::splat(0.98)));
    s.add(&urn(Paint::Terracotta), Transform::from_xyz(0.05, 0.17, 0.26).with_rotation(Quat::from_rotation_y(0.2) * Quat::from_rotation_z(-PI / 2.0 + 0.10)).with_scale(Vec3::splat(0.80)));
    barnacles(&mut s, 5101, 16, |c| {
        let a = c.range(0.0, TAU);
        (v(-0.19, c.range(0.15, 0.40), 0.06) + polar(a, 0.205, 0.0), polar(a, 1.0, 0.2))
    });
    s.add(&starfish(v(0.24, 0.02, 0.30), 0.11, 0.4, Paint::ToyOrange), HERE);
    s
}
/// Once full of gold, and some of it is still there.
fn chest() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.20, 0.0), v(0.36, 0.20, 0.25), 0.02, STILL, Paint::Timber, (0.05, 0.75));
    for x in [-0.27, 0.27] {
        s.brick(v(x, 0.205, 0.0), v(0.045, 0.21, 0.265), 0.012, STILL, Paint::Verdigris, (0.1, 1.0));
    }
    s.brick(v(0.0, 0.385, 0.0), v(0.37, 0.025, 0.26), 0.01, STILL, Paint::Verdigris, (0.1, 1.0));
    // Its lid stands open.
    let open = Transform::from_xyz(0.0, 0.41, -0.25).with_rotation(Quat::from_rotation_x(-1.15));
    let mut lid = Shape::default();
    for back in [false, true] {
        lid.sheet(12, 1, |u, t| {
            let a = PI * if back { 1.0 - u } else { u };
            let r = if back { 0.225 } else { 0.25 };
            v((t - 0.5) * 0.72, a.sin() * r, 0.25 + a.cos() * r)
        }, |_, _, _, n| (Paint::Timber, lit(0.1, 0.9, n)));
    }
    for x in [-0.27, 0.27] {
        let ring: Vec<(Vec3, f32)> = (0..=12).map(|k| PI * k as f32 / 12.0).map(|a| (v(x, a.sin() * 0.25, 0.25 + a.cos() * 0.25), 0.030)).collect();
        lid.tube(&ring, 6, even, glossy(Paint::Verdigris));
    }
    s.add(&lid, open);
    let mut c = Chance::new(5111);
    s.ball(v(0.0, 0.36, 0.0), v(0.31, 0.10, 0.21), STILL, 12, Paint::Gold, (0.1, 0.9));
    for k in 0..46 {
        let (x, z) = (c.range(-0.29, 0.29), c.range(-0.19, 0.19));
        let is_out = k > 38;
        let at = if is_out { v(c.range(-0.36, 0.36), 0.012, c.range(0.29, 0.42)) } else { v(x, 0.36 + 0.10 * (1.0 - (x / 0.31).powi(2) - (z / 0.21).powi(2)).max(0.0).sqrt(), z) };
        let turn = Quat::from_euler(EulerRot::YXZ, c.range(0.0, TAU), if is_out { 0.0 } else { c.range(-0.7, 0.7) }, 0.0);
        let mut coin = Shape::default();
        coin.turned(&[(0.0, -0.008), (0.042, -0.008), (0.046, 0.0), (0.042, 0.008), (0.032, 0.005), (0.0, 0.005)], 12, glossy(Paint::Gold));
        s.add(&coin, Transform::from_translation(at).with_rotation(turn));
    }
    s.ball(v(0.10, 0.48, 0.05), Vec3::splat(0.055), STILL, 9, Paint::Petal, (0.4, 1.0));
    s.crystal(v(-0.12, 0.42, 0.04), v(-0.14, 0.56, 0.08), 0.045, Paint::Garnet, (0.2, 1.0));
    s
}
/// A block of what was a wall, overgrown.
fn overgrown() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.24, 0.0), v(0.37, 0.24, 0.35), 0.05, Quat::from_rotation_y(0.05), Paint::Marble, (0.05, 0.8));
    s.brick(v(-0.10, 0.56, -0.08), v(0.24, 0.10, 0.22), 0.04, Quat::from_euler(EulerRot::YXZ, 0.4, 0.05, 0.08), Paint::Marble, (0.1, 0.95));
    let mut c = Chance::new(5123);
    for _ in 0..11 {
        let (at, r) = (v(c.range(-0.34, 0.34), 0.475, c.range(-0.32, 0.32)), c.range(0.07, 0.14));
        s.ball(at, v(r, r * 0.35, r), STILL, 7, if c.unit() < 0.7 { Paint::Moss } else { Paint::Kelp }, (0.2, 1.0));
    }
    s.add(&coral(5121, Paint::Pink), on(0.17, 0.44, 0.12).with_scale(Vec3::splat(0.46)));
    s.add(&coral(5122, Paint::ToyOrange), on(-0.20, 0.62, 0.02).with_scale(Vec3::splat(0.36)));
    for (x, z, r) in [(0.30, 0.33, 0.10), (-0.32, 0.30, 0.08), (0.05, 0.36, 0.06)] {
        s.sheet(18, 9, |u, t| v(x, 0.05, z) + on_ball(u, t) * r * (1.0 + 0.10 * (u * TAU * 5.0).sin() * (t * 28.0).sin()), |_, _, _, n| (Paint::Kraken, lit(0.05, 1.0, n)));
    }
    s
}
/// Under a hammered block: stone that is held together by bronze.
fn bronze_box() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.33, 0.0), v(0.35, 0.33, 0.35), 0.04, STILL, Paint::Marble, (0.05, 0.9));
    for y in [0.08, 0.58] {
        for (x, z, turn) in [(0.0, 0.355, 0.0), (0.0, -0.355, 0.0), (0.355, 0.0, PI / 2.0), (-0.355, 0.0, PI / 2.0)] {
            s.brick(v(x, y, z), v(0.38, 0.055, 0.022), 0.01, Quat::from_rotation_y(turn), Paint::Verdigris, (0.1, 1.0));
        }
    }
    spun(&mut s, on(0.0, 0.66, 0.0), &[(0.0, 0.0), (0.24, 0.0), (0.25, 0.02), (0.21, 0.04), (0.19, 0.02), (0.08, 0.02), (0.0, 0.06)], 24, Paint::Brass);
    s
}

/// The foot of a column, with its flutes, broken off at some height.
fn stump(s: &mut Shape, at: Vec3, radius: f32, high: f32, seed: u32) {
    s.brick(at + Vec3::Y * radius * 0.22, v(radius * 1.28, radius * 0.22, radius * 1.28), radius * 0.06, STILL, Paint::Marble, (0.05, 0.75));
    spun(s, Transform::from_translation(at + Vec3::Y * radius * 0.44), &[(radius * 1.18, 0.0), (radius * 1.24, radius * 0.12), (radius * 1.16, radius * 0.24), (radius * 1.0, radius * 0.30)], 28, Paint::Marble);
    s.sheet(72, 10, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let flute = 1.0 - 0.075 * (a * 9.0).cos().abs().powf(0.6);
        let rough = 0.12 * high.min(0.9) * ((a * 2.0 + seed as f32).sin() + 0.6 * (a * 5.0 + seed as f32 * 2.0).cos());
        let (r, y) = if t > 0.9 { (0.0, high + 0.02) } else { (radius * flute * (1.0 - 0.06 * t), (high + rough) * t / 0.9) };
        at + v(a.cos() * r, radius * 0.70 + y, a.sin() * r)
    }, |u, t, _, n| {
        let is_groove = (u * 18.0).fract() > 0.35 && (u * 18.0).fract() < 0.65;
        (Paint::Marble, lit(0.05, if t > 0.88 { 0.6 } else if is_groove { 0.70 } else { 1.0 }, n))
    });
}
/// With what it carried: a capital that lies on its foot.
fn capital() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.10, 0.0), v(0.37, 0.10, 0.37), 0.03, STILL, Paint::Marble, (0.05, 0.75));
    spun(&mut s, on(0.0, 0.20, 0.0), &[(0.25, 0.0), (0.26, 0.20), (0.30, 0.34), (0.35, 0.42)], 28, Paint::Marble);
    s.brick(v(0.0, 0.70, 0.0), v(0.38, 0.07, 0.38), 0.02, Quat::from_rotation_y(0.06), Paint::Marble, (0.1, 1.0));
    // A curl on each corner.
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let out = v(x, 0.0, z).normalize();
        let curl: Vec<(Vec3, f32)> = (0..=22).map(|k| k as f32 / 22.0).map(|t| {
            let (a, r) = (t * 9.5, 0.115 * (1.0 - 0.80 * t));
            (out * (0.39 + r * a.cos()) + Vec3::Y * (0.54 + r * a.sin()), 0.032 * (1.0 - 0.45 * t))
        }).collect();
        s.tube(&curl, 7, even, glossy(Paint::Marble));
    }
    // What was on top of it has left a ring, and weeds have taken the rest.
    spun(&mut s, on(0.0, 0.765, 0.0), &[(0.27, 0.0), (0.25, 0.030), (0.21, 0.030), (0.19, 0.006), (0.0, 0.006)], 26, Paint::Marble);
    let mut c = Chance::new(5135);
    for _ in 0..9 {
        let (at, r) = (v(c.range(-0.34, 0.34), 0.765, c.range(-0.34, 0.34)), c.range(0.05, 0.11));
        s.ball(at, v(r, r * 0.30, r), STILL, 6, Paint::Moss, (0.2, 1.0));
    }
    barnacles(&mut s, 5136, 9, |c| (v(c.range(-0.33, 0.33), 0.775, c.range(-0.33, 0.33)), Vec3::Y));
    s
}

// --- Kings ---------------------------------------------------------------------------------------

/// About as large as the middle of a tile, looking along +z: a long beard, a crown of coral, and eyes that are only
/// holes, unless there is something in them.
fn king_head(has_crown: bool) -> Shape {
    let mut s = Shape::default();
    s.sheet(48, 32, |u, t| {
        let p = on_ball(u, t);
        let front = p.z.max(0.0);
        let socket = |x: f32| (-((p.x - x).powi(2) + (p.y - 0.12).powi(2)) * 28.0).exp() * front;
        let brow = (-((p.y - 0.36) * 7.0).powi(2)).exp() * front * (1.0 - p.x.abs()).max(0.0);
        let cheek = (-((p.x.abs() - 0.45).powi(2) + (p.y + 0.18).powi(2)) * 14.0).exp() * front;
        let out = 1.0 - 0.22 * (socket(0.34) + socket(-0.34)) + 0.12 * brow + 0.07 * cheek;
        v(p.x * 0.74, p.y * 0.98, p.z * 0.84) * out
    }, |_, _, _, n| (Paint::Marble, lit(0.05, 0.95, n)));
    s.tube(&[(v(0.0, 0.34, 0.80), 0.07), (v(0.0, 0.10, 0.96), 0.10), (v(0.0, -0.10, 1.03), 0.13), (v(0.0, -0.20, 0.90), 0.05)], 12, even, glossy(Paint::Marble));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.27, 0.13, 0.66), v(0.15, 0.10, 0.08), Quat::from_rotation_y(side * 0.35), 9, Paint::Hollow, (0.0, 0.7));
        s.tube(&[(v(side * 0.06, 0.36, 0.86), 0.05), (v(side * 0.30, 0.40, 0.78), 0.075), (v(side * 0.54, 0.26, 0.56), 0.03)], 9, even, glossy(Paint::Marble));
        // His moustache.
        s.tube(&flow(&[(v(0.0, -0.32, 0.94), 0.07), (v(side * 0.24, -0.40, 0.88), 0.085), (v(side * 0.46, -0.66, 0.66), 0.05), (v(side * 0.52, -0.92, 0.62), 0.012)], 5), 9, even, glossy(Paint::Marble));
    }
    s.brick(v(0.0, -0.46, 0.80), v(0.17, 0.035, 0.05), 0.012, STILL, Paint::Hollow, (0.1, 0.6));
    // Locks of his beard and hair, which float a little.
    for k in 0..11 {
        let x = -0.55 + 0.11 * k as f32;
        let (low, wave) = (-1.72 + 0.9 * x * x, 0.06 * (k as f32 * 1.7).sin());
        let from = v(x, -0.44 - 0.12 * (1.0 - x * x), 0.80 - 0.55 * x * x);
        s.tube(&flow(&[(from, 0.105), (from + v(wave, -0.45, 0.08), 0.11), (v(x * 0.8 - wave, low * 0.75, 0.74 - 0.3 * x * x), 0.08), (v(x * 0.7 + wave * 2.0, low, 0.84), 0.012)], 4), 8, even, |_, t, _, n| (Paint::Marble, lit(0.05, 0.75 + 0.25 * t, n)));
    }
    for k in 0..13 {
        let a = PI * 1.02 + k as f32 * PI * 0.96 / 12.0;
        let top = v(a.cos() * 0.66, 0.40, a.sin() * 0.72 * 1.0);
        let wave = 0.10 * (k as f32 * 2.3).sin();
        s.tube(&flow(&[(top + Vec3::Y * 0.25, 0.12), (top * v(1.18, 0.3, 1.18), 0.13), (top * v(1.30, 0.0, 1.30) + v(wave, -0.55, 0.0), 0.10), (top * v(1.25, 0.0, 1.25) + v(-wave, -1.05, 0.0), 0.015)], 4), 8, even, glossy(Paint::Marble));
    }
    if has_crown {
        hoop(&mut s, v(0.0, 0.58, -0.02), STILL, 0.70, 0.085, Paint::Gold);
        for k in 0..9 {
            let a = k as f32 * TAU / 9.0 + PI / 2.0;
            let tall = if k % 2 == 0 { 0.62 } else { 0.38 };
            s.tube(&[(polar(a, 0.70, 0.60), 0.07), (polar(a, 0.80, 0.60 + tall * 0.6), 0.05), (polar(a + 0.06, 0.84, 0.60 + tall), 0.015)], 7, even, glossy(Paint::Gold));
            s.ball(polar(a, 0.78, 0.60), Vec3::splat(0.05), STILL, 7, if k % 2 == 0 { Paint::Beryl } else { Paint::Petal }, (0.2, 1.0));
        }
    }
    s
}
/// A fork with three points, its foot at the origin, pointing up.
fn great_trident(high: f32, thick: f32, paint: Paint) -> Shape {
    let mut s = Shape::default();
    s.rod(Vec3::ZERO, v(0.0, high * 0.74, 0.0), (thick, thick * 0.9), 12, paint, (0.1, 1.0));
    let (y, w) = (high * 0.74, thick * 5.0);
    for k in 0..4 {
        hoop(&mut s, v(0.0, y - thick * (1.0 + 1.6 * k as f32), 0.0), STILL, thick * 1.05, thick * 0.40, Paint::Gold);
    }
    s.tube(&flow(&[(v(-w, y + high * 0.10, 0.0), thick * 0.75), (v(-w * 0.8, y + thick, 0.0), thick * 0.9), (v(0.0, y, 0.0), thick), (v(w * 0.8, y + thick, 0.0), thick * 0.9), (v(w, y + high * 0.10, 0.0), thick * 0.75)], 5), 10, even, glossy(paint));
    for (x, top) in [(-w, high * 0.94), (0.0, high), (w, high * 0.94)] {
        s.rod(v(x, y, 0.0), v(x, top - thick * 3.0, 0.0), (thick * 0.8, thick * 0.7), 10, paint, (0.1, 1.0));
        s.tube(&[(v(x, top - thick * 3.4, 0.0), 0.0), (v(x, top - thick * 3.1, 0.0), thick * 1.7), (v(x, top, 0.0), 0.0)], 4, even, glossy(Paint::Gold));
    }
    s
}
/// He sits at the gate since before there were ships, up to his waist in the sand.
fn king() -> Shape {
    let mut s = Shape::default();
    // Chest and shoulders, under a cloak.
    s.sheet(40, 14, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let (r, y) = (1.0 - 0.10 * t - 0.62 * ((t - 0.70) / 0.30).max(0.0).powi(2), 2.05 * t);
        let fold = 1.0 + 0.035 * (a * 11.0).sin() * (1.0 - t);
        v(a.cos() * 1.22 * r * fold, y, a.sin() * 0.74 * r * fold)
    }, |_, _, _, n| (Paint::Marble, lit(0.05, 0.9, n)));
    for side in [-1.0, 1.0] {
        let shoulder = v(side * 1.05, 1.68, 0.05);
        let (elbow, hand) = if side > 0.0 { (v(1.62, 1.05, 0.40), v(1.42, 1.30, 1.10)) } else { (v(-1.55, 0.85, 0.45), v(-0.95, 0.42, 1.10)) };
        s.ball(shoulder, v(0.42, 0.38, 0.40), STILL, 12, Paint::Marble, (0.05, 0.95));
        s.tube(&[(shoulder, 0.33), (shoulder.lerp(elbow, 0.5), 0.30), (elbow, 0.24), (elbow.lerp(hand, 0.4), 0.25), (hand, 0.17)], 14, even, glossy(Paint::Marble));
        s.ball(hand, v(0.22, 0.20, 0.24), STILL, 10, Paint::Marble, (0.05, 0.95));
        for k in 0..4 {
            let along = hand + v(-0.12 + 0.08 * k as f32, 0.02, 0.14);
            s.tube(&[(along, 0.055), (along + v(0.0, 0.02, 0.14), 0.055), (along + v(0.0, -0.12, 0.18), 0.045)], 7, even, glossy(Paint::Marble));
        }
        hoop(&mut s, elbow.lerp(hand, 0.72), Quat::from_rotation_arc(Vec3::Y, (hand - elbow).normalize()), 0.215, 0.055, Paint::Verdigris);
    }
    s.add(&king_head(true), Transform::from_xyz(0.0, 2.95, 0.22).with_rotation(Quat::from_rotation_x(-0.10)));
    s.add(&great_trident(4.3, 0.085, Paint::Verdigris), Transform::from_xyz(1.42, -0.1, 1.22).with_rotation(Quat::from_rotation_x(-0.05)));
    s.add(&coral(5141, Paint::ToyOrange), on(-1.2, 1.92, 0.0).with_scale(Vec3::splat(0.75)));
    s.add(&coral(5142, Paint::Pink), on(-0.75, 0.0, 1.5).with_scale(Vec3::splat(1.1)));
    s
}
/// What glows in his eyes.
fn king_eyes() -> Shape {
    let mut s = Shape::default();
    let head = Transform::from_xyz(0.0, 2.95, 0.22).with_rotation(Quat::from_rotation_x(-0.10));
    for side in [-1.0, 1.0] {
        s.ball(head.transform_point(v(side * 0.27, 0.13, 0.70)), v(0.10, 0.07, 0.07), STILL, 8, Paint::Mould, (1.0, 1.0));
    }
    s
}

// --- Large things on the board -------------------------------------------------------------------

/// Three by two: a column that has fallen, in pieces.
fn fallen_column() -> Shape {
    let mut s = Shape::default();
    let along = Quat::from_rotation_z(-PI / 2.0);
    for (k, (x, z, y, turn)) in [(-1.05, -0.12, 0.52, 0.10), (-0.10, 0.06, 0.52, 0.02), (0.88, -0.10, 0.52, -0.16)].into_iter().enumerate() {
        let mut drum = Shape::default();
        drum.sheet(64, 4, |u, t| {
            let a = if u >= 1.0 { 0.0 } else { u * TAU };
            let flute = 1.0 - 0.06 * (a * 10.0).cos().abs().powf(0.6);
            let (r, y) = [(0.0, -0.44), (0.52, -0.44), (0.52, 0.0), (0.52, 0.44), (0.0, 0.44)][(t * 4.0).round() as usize];
            v(a.cos() * r * flute, y, a.sin() * r * flute)
        }, |u, _, _, n| (Paint::Marble, lit(0.05, if (0.35..0.65).contains(&(u * 20.0).fract()) { 0.72 } else { 1.0 }, n)));
        s.add(&drum, Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(turn) * along * Quat::from_rotation_y(k as f32)));
    }
    s.add(&coral(5151, Paint::Pink), on(-0.45, 0.92, 0.02).with_scale(Vec3::splat(0.80)));
    s.add(&coral(5152, Paint::Violet), on(1.05, 0.90, 0.10).with_scale(Vec3::splat(0.55)));
    s.add(&starfish(v(0.25, 1.035, 0.05), 0.24, 0.2, Paint::ToyOrange), HERE);
    s.add(&sea_fan(5153, Paint::Crimson), on(0.42, 0.0, 0.78).with_scale(Vec3::splat(0.75)));
    barnacles(&mut s, 5154, 40, |c| {
        let a = c.range(0.2, 2.9);
        (v(c.range(-1.4, 1.2), 0.52 + 0.515 * a.sin(), 0.515 * a.cos()), v(0.0, a.sin(), a.cos()))
    });
    s
}
/// A stone head as large as four tiles, half in the sand, that looks up.
fn sunken_head() -> Shape {
    let mut s = Shape::default();
    s.add(&king_head(true), Transform::from_xyz(0.0, 0.52, -0.12).with_rotation(Quat::from_rotation_y(0.22) * Quat::from_rotation_x(-0.78)).with_scale(Vec3::splat(0.74)));
    s.add(&coral(5161, Paint::Violet), on(-0.70, 0.0, 0.62).with_scale(Vec3::splat(0.6)));
    s
}
/// Two by three: a clam with a pearl, wide open.
fn great_clam() -> Shape {
    let mut s = Shape::default();
    let half = |lower: bool| {
        let mut h = Shape::default();
        for inside in [false, true] {
            h.sheet(44, 9, |u, t| {
                let u = if inside { 1.0 - u } else { u };
                let a = PI * u;
                let wave = 0.10 * (a * 9.0).cos() * t * t;
                let r = t * (1.0 + 0.05 * (a * 9.0).cos().abs());
                let deep = 0.44 * (1.0 - t * t) + if inside { -0.05 } else { 0.0 };
                v(-a.cos() * 1.12 * r, -deep + wave, a.sin() * 1.02 * r)
            }, move |_, t, _, n| {
                let paint = if inside { if t > 0.80 { Paint::Violet } else { Paint::Petal } } else if (t * 9.0) as i32 % 3 == 0 { Paint::Bone } else { Paint::Sandstone };
                (paint, lit(0.10, if inside { 0.65 + 0.35 * t } else { 0.9 }, if lower { n } else { -n }))
            });
        }
        // Its lips.
        let rim: Vec<(Vec3, f32)> = (0..=60).map(|k| PI * k as f32 / 60.0).map(|a| (v(-a.cos() * 1.10, 0.10 * (a * 9.0).cos(), a.sin() * 1.00) * 0.93, 0.075)).collect();
        h.tube(&rim, 8, even, glossy(Paint::Kraken));
        h
    };
    // The lower half lies on all of its tiles.
    s.add(&half(true), Transform::from_xyz(0.0, 0.56, -1.22).with_scale(v(0.88, 1.2, 2.50)));
    s.add(&half(false), Transform::from_xyz(0.0, 0.62, -1.20).with_rotation(Quat::from_rotation_x(-1.05) * Quat::from_rotation_z(PI)).with_scale(v(0.88, 1.2, 1.60)));
    s.ball(v(0.0, 0.50, 0.05), Vec3::splat(0.36), STILL, 20, Paint::Petal, (0.35, 1.0));
    s
}
/// Three by four: a ship that never got to where it was going. Half of its planks are gone.
fn wreck() -> Shape {
    let mut s = Shape::default();
    let rib = |z: f32, side: f32, t: f32| {
        // As a boat is shaped: narrow at both ends.
        let wide = 1.28 * (1.0 - (z / 2.35).powi(2)).max(0.0).sqrt();
        v(side * wide * (t * PI / 2.0).sin().powf(0.75), 0.06 + 1.22 * (1.0 - (t * PI / 2.0).cos()) + 0.20 * (z / 2.0).powi(2), z)
    };
    for k in 0..9 {
        let z = -1.72 + 0.43 * k as f32;
        for side in [-1.0, 1.0] {
            let most = [0.95, 1.0, 0.72, 1.0, 0.98, 0.60, 1.0, 0.85, 1.0][(k + if side > 0.0 { 3 } else { 0 }) % 9];
            let path: Vec<(Vec3, f32)> = (0..=9).map(|i| i as f32 / 9.0 * most).map(|t| (rib(z, side, t), 0.062)).collect();
            s.tube(&path, 7, even, |_, _, p, n| (Paint::Tar, lit(0.05, 0.6 + 0.3 * p.y, n)));
        }
    }
    s.tube(&(0..=14).map(|k| -1.95 + 3.9 * k as f32 / 14.0).map(|z| (v(0.0, 0.10 + 0.24 * (z / 2.0).powi(2), z), 0.10)).collect::<Vec<_>>(), 8, even, glossy(Paint::Tar));
    // Planks along its sides, some of them broken off.
    for (row, t) in [0.42f32, 0.56, 0.70, 0.84, 0.97].into_iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            let (from, to) = [(-1.8, 1.7), (-1.8, 0.4), (-0.9, 1.8), (-1.8, -0.3), (-1.3, 1.8)][(row + if side > 0.0 { 2 } else { 0 }) % 5];
            for back in [false, true] {
                s.sheet(16, 1, |u, w| {
                    let z = from + (to - from) * u;
                    rib(z, side, t + (if (side > 0.0) != back { 1.0 - w } else { w } - 0.5) * 0.115) * v(1.045, 1.0, 1.0)
                }, |u, _, _, n| (if ((u * 9.0) as usize + row) % 4 == 0 { Paint::Moss } else { Paint::Timber }, lit(0.10, 0.80, n)));
            }
        }
    }
    // What is left of its deck, and the mast that lies across.
    for k in 0..5 {
        s.brick(v(-0.10, 0.80, -1.35 + 0.17 * k as f32), v(0.80 - 0.05 * k as f32, 0.022, 0.070), 0.008, Quat::from_rotation_y(0.03 * (k as f32 - 2.0)), Paint::Timber, (0.1, 0.95));
    }
    s.rod(v(-1.25, 1.42, -0.2), v(1.35, 0.55, 1.45), (0.11, 0.085), 12, Paint::Timber, (0.05, 0.9));
    let sail = |u: f32, t: f32| v(-0.7 + 1.4 * u, 1.26 - 0.55 * u - 0.75 * t - 0.08 * (u * 9.0).sin() * t, 0.12 + 0.95 * u + 0.18 * (u * 7.0 + t * 3.0).sin() * t);
    s.sheet(12, 6, |u, t| sail(u, 1.0 - t), |u, t, _, n| (Paint::Canvas, lit(0.1, 0.6 + 0.3 * (u * 20.0 + t * 5.0).sin(), n)));
    s.sheet(12, 6, |u, t| sail(1.0 - u, 1.0 - t), |_, _, _, n| (Paint::Canvas, lit(0.05, 0.6, n)));
    s.add(&coral(5171, Paint::ToyOrange), on(0.80, 0.35, -0.95).with_scale(Vec3::splat(0.85)));
    s.add(&coral(5172, Paint::Pink), on(-0.62, 0.40, 1.00).with_scale(Vec3::splat(0.75)));
    s.add(&chest(), on(0.15, 0.24, 0.35).with_rotation(Quat::from_rotation_y(0.5)).with_scale(Vec3::splat(0.80)));
    s
}
/// Three by three: the round roof of a small temple that has come down on its columns.
fn rotunda() -> Shape {
    let mut s = Shape::default();
    for (k, y) in [0.0, 0.12].into_iter().enumerate() {
        let r = 1.44 - 0.16 * k as f32;
        spun(&mut s, on(0.0, y, 0.0), &[(r, 0.0), (r, 0.10), (r - 0.03, 0.125), (0.0, 0.125)], 48, Paint::Marble);
    }
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0 + 0.2;
        let high = [0.72, 0.70, 0.34, 0.74, 0.18, 0.72, 0.70, 0.42][k];
        stump(&mut s, polar(a, 1.06, 0.24), 0.135, high, k as u32 + 11);
    }
    // The part of the roof that has stayed up, open to the viewer.
    for inside in [false, true] {
        s.sheet(34, 10, |u, t| {
            let a = PI * (1.06 + 1.04 * if inside { 1.0 - u } else { u });
            let b = t * 1.05;
            let r = if inside { 1.14 } else { 1.22 };
            v(a.cos() * r * b.cos(), 1.08 + r * 0.72 * b.sin(), a.sin() * r * b.cos())
        }, |u, t, _, n| {
            let is_rib = (u * 10.0).fract() < 0.12;
            (if t < 0.10 { Paint::Gold } else if is_rib { Paint::Marble } else { Paint::Verdigris }, lit(0.05, if inside { 0.5 } else { 1.0 }, n))
        });
    }
    // A pool with something precious.
    spun(&mut s, on(0.0, 0.24, 0.0), &[(0.46, 0.0), (0.46, 0.20), (0.40, 0.24), (0.35, 0.18), (0.34, 0.10), (0.0, 0.10)], 30, Paint::Marble);
    s.add(&great_trident(1.15, 0.030, Paint::Gold), on(0.0, 0.32, 0.0));
    s.add(&coral(5181, Paint::Pink), on(0.95, 0.22, 0.72).with_scale(Vec3::splat(0.6)));
    s
}
fn rotunda_light() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, 0.40, 0.0), v(0.30, 0.05, 0.30), STILL, 12, Paint::Mould, (1.0, 1.0));
    s
}

// --- Around the gate -----------------------------------------------------------------------------

/// The edge of the board: stones of a path, and what has settled between them.
fn curb(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(5201 + look as u32));
    for (x, half) in [(-0.27, 0.215), (0.24, 0.24)] {
        s.brick(v(x, 0.05, 0.0), v(half, 0.085, 0.13), 0.03, Quat::from_euler(EulerRot::YXZ, c.range(-0.08, 0.08), c.range(-0.06, 0.06), c.range(-0.05, 0.05)), Paint::Marble, (0.05, 0.85));
    }
    match look {
        0 => s.add(&coral(5211, Paint::ToyOrange), on(0.10, 0.02, 0.22).with_scale(Vec3::splat(0.40))),
        1 => s.add(&starfish(v(-0.22, 0.14, 0.02), 0.12, 0.5, Paint::Crimson), HERE),
        2 => s.add(&scallop(v(0.20, 0.0, 0.24), 0.13, 0.3, Paint::Pink), HERE),
        _ => barnacles(&mut s, 5212, 8, |c| (v(c.range(-0.4, 0.4), 0.13, c.range(-0.08, 0.08)), Vec3::Y)),
    }
    s
}
/// A mound of stone with everything that grows on a reef.
fn reef(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(5221 + look as u32));
    for k in 0..4 {
        let (at, r) = (polar(k as f32 * 1.9 + look as f32, 0.30, 0.0), c.range(0.32, 0.52));
        let bend = c.range(0.0, 9.0);
        s.sheet(20, 11, |u, t| at + on_ball(u, t) * v(r, r * 0.72, r) * (1.0 + 0.13 * (u * TAU * 3.0 + bend).sin() * (t * 9.0 + bend).cos()), |_, _, p, n| (if p.y > 0.24 { Paint::Moss } else { Paint::Stone }, lit(0.05, 0.75, n)));
    }
    let paints = [[Paint::Pink, Paint::ToyOrange, Paint::Violet], [Paint::Crimson, Paint::Yellow, Paint::Pink], [Paint::ToyOrange, Paint::Kraken, Paint::LeafTeal]][look % 3];
    for (k, paint) in paints.into_iter().enumerate() {
        let a = k as f32 * 2.1 + 0.5 + look as f32;
        s.add(&coral(5231 + 7 * look as u32 + k as u32, paint), Transform::from_translation(polar(a, 0.34, 0.28)).with_scale(Vec3::splat(c.range(0.75, 1.15))));
    }
    s.add(&sea_fan(5241 + look as u32, paints[1]), on(-0.15, 0.25, -0.32).with_rotation(Quat::from_rotation_y(0.4)).with_scale(Vec3::splat(1.25)));
    // Tubes of a sponge.
    for k in 0..6 {
        let (a, high) = (k as f32 * 1.05, c.range(0.25, 0.55));
        spun(&mut s, Transform::from_translation(v(0.42, 0.10, 0.34) + polar(a, 0.10, 0.0)), &[(0.045, 0.0), (0.060, high * 0.7), (0.070, high), (0.050, high), (0.040, high * 0.6), (0.0, high * 0.6)], 12, Paint::Yellow);
    }
    s
}
/// Two towers and what they carry, with a door that everybody has to go through. It looks along +z.
fn sea_gate() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        let x = side * 2.45;
        for k in 0..5 {
            let w = 0.86 - 0.05 * k as f32;
            s.brick(v(x, 0.42 + 0.80 * k as f32, 0.0), v(w, 0.395, w * 0.92), 0.05, Quat::from_rotation_y(0.012 * (k as f32 * 2.0).sin()), Paint::Marble, (0.05, 0.85));
        }
        s.brick(v(x, 4.10, 0.0), v(0.84, 0.14, 0.80), 0.04, STILL, Paint::Marble, (0.1, 1.0));
        for y in [1.15, 2.75] {
            s.brick(v(x, y, 0.02), v(0.80, 0.09, 0.80), 0.02, STILL, Paint::Gold, (0.1, 1.0));
        }
        // A sea horse on each of them.
        let mut horse = Shape::default();
        let spine = flow(&[(v(0.0, 0.0, 0.30), 0.05), (v(0.0, 0.10, 0.10), 0.08), (v(0.0, 0.40, 0.0), 0.15), (v(0.0, 0.80, 0.16), 0.20), (v(0.0, 1.10, 0.02), 0.13), (v(0.0, 1.32, 0.12), 0.15), (v(0.0, 1.24, 0.36), 0.075), (v(0.0, 1.17, 0.52), 0.05), (v(0.0, 1.16, 0.55), 0.0)], 6);
        horse.tube(&spine, 14, |_, t| 1.0 + 0.10 * (t * 75.0).sin(), glossy(Paint::Verdigris));
        for k in 0..7 {
            let at = v(0.0, 0.40 + 0.15 * k as f32, -0.14 - 0.04 * (k as f32 * 0.9).sin());
            horse.spike(at, at + v(0.0, 0.10, -0.20), 0.045, Paint::Gold, (0.1, 1.0));
        }
        s.add(&horse, on(x, 4.22, -0.10));
    }
    // The beam above the door, with waves on it.
    s.brick(v(0.0, 3.55, 0.0), v(1.75, 0.46, 0.74), 0.05, STILL, Paint::Marble, (0.05, 0.95));
    s.brick(v(0.0, 4.10, 0.0), v(1.90, 0.12, 0.82), 0.04, STILL, Paint::Marble, (0.1, 0.9));
    // Tiles of a roof, some of which have slid off.
    for k in 0..11 {
        for side in [-1.0, 1.0] {
            if (k * 5 + if side > 0.0 { 2 } else { 0 }) % 7 != 3 {
                s.brick(v(-1.65 + 0.33 * k as f32, 4.36, side * 0.38), v(0.150, 0.045, 0.44), 0.02, Quat::from_rotation_x(side * 0.42), Paint::Terracotta, (0.1, 1.0));
            }
        }
    }
    s.rod(v(-1.85, 4.55, 0.0), v(1.85, 4.55, 0.0), (0.09, 0.09), 10, Paint::Verdigris, (0.1, 1.0));
    for k in 0..9 {
        let x = -1.44 + 0.36 * k as f32;
        let curl: Vec<(Vec3, f32)> = (0..=14).map(|i| i as f32 / 14.0).map(|t| (v(x + (0.13 - 0.09 * t) * (t * 7.0).cos(), 3.55 + (0.15 - 0.10 * t) * (t * 7.0).sin(), 0.76), 0.030)).collect();
        s.tube(&curl, 6, even, glossy(Paint::Gold));
    }
    // It is dark in there.
    s.brick(v(0.0, 1.55, -0.62), v(1.70, 1.55, 0.06), 0.01, STILL, Paint::Hollow, (0.0, 0.7));
    s.add(&coral(5251, Paint::Pink), on(-2.2, 0.0, 1.15).with_scale(Vec3::splat(1.2)));
    s.add(&coral(5252, Paint::ToyOrange), on(2.75, 4.2, 0.35).with_scale(Vec3::splat(0.9)));
    s
}
/// A causeway that comes down over the chasm, along -z.
fn causeway(long: f32, wide: f32) -> Shape {
    let mut s = Shape::default();
    let rows = (long * 1.6).round() as usize;
    for k in 0..rows {
        let z = -(k as f32 + 0.5) * long / rows as f32;
        for side in [-1.0, 0.0, 1.0] {
            s.brick(v(side * wide / 3.0, -0.02, z), v(wide / 6.0 - 0.012, 0.09, long / rows as f32 / 2.0 - 0.012), 0.025, STILL, Paint::Marble, (0.1, 0.85 + 0.15 * ((k * 3) as f32 + side).sin()));
        }
    }
    for side in [-1.0, 1.0] {
        s.brick(v(side * (wide / 2.0 - 0.05), 0.09, -long / 2.0), v(0.065, 0.055, long / 2.0), 0.02, STILL, Paint::Gold, (0.1, 1.0));
    }
    s
}
/// Fish that stay together, all of them looking along +z.
fn shoal(seed: u32, count: usize, paint: Paint, spread: Vec3) -> Shape {
    let mut c = Chance::new(seed);
    let mut fish = Shape::default();
    fish.sheet(12, 9, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let r = 0.075 * (PI * t.powf(0.75)).sin().max(0.0);
        v(a.cos() * r * 0.42, a.sin() * r, 0.17 - 0.34 * t)
    }, move |u, t, _, n| (if t < 0.30 && (0.1..0.4).contains(&u) { Paint::Coal } else if (0.60..0.90).contains(&u) { Paint::Bone } else { paint }, lit(0.1, 1.0, n)));
    for side in [-1.0, 1.0] {
        fish.flat(&[v(0.0, 0.0, -0.15), v(0.0, 0.085 * side, -0.27), v(0.0, 0.02 * side, -0.22)], paint, 0.7);
        fish.flat(&[v(0.0, 0.0, -0.15), v(0.0, 0.02 * side, -0.22), v(0.0, 0.085 * side, -0.27)], paint, 0.9);
    }
    let mut s = Shape::default();
    for _ in 0..count {
        let at = c.direction() * spread * c.unit().sqrt();
        s.add(&fish, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(c.range(-0.2, 0.2))).with_scale(Vec3::splat(c.range(0.8, 1.5))));
    }
    s
}
fn school(seed: u32, count: usize, paint: Paint, high: f32, radius: f32, speed: f32) -> RawModel {
    // The first part has to stay where it is.
    let mut stone = Shape::default();
    stone.ball(v(0.0, -0.4, 0.0), Vec3::splat(0.05), STILL, 4, Paint::Stone, (0.1, 0.5));
    painted(stone).and(shoal(seed, count, paint, v(1.1, 0.35, 0.9)).finish(), Skin::Painted, Transform::from_xyz(0.0, high, 0.0), Some(Motion::Circle { radius, speed }))
}
fn weeds(seed: u32, high: f32) -> RawModel {
    painted(kelp(seed, high)).moving(Motion::Sway(0.30))
}

/// The sand around the gate, with a chasm in front of it, in tiles from the corner of the board.
const CHASM: Vec2 = Vec2::new(22.0, 24.0);
fn sea_bed(p: Vec2) -> f32 {
    if (CHASM.x..CHASM.y).contains(&p.x) { -5.5 } else { 0.0 }
}

/// Shallow water, where the sun still gets to.
fn gate() -> Draft {
    let air = Air {
        sun: Vec3::new(-4.5, 9.0, 3.5),
        sunlight: rgb(0.88, 1.0, 0.94),
        lux: 1_000.0,
        above: rgb(0.16, 0.50, 0.78),
        around: rgb(0.10, 0.36, 0.56),
        below: rgb(0.10, 0.24, 0.30),
        strength: 120.0,
        smoke: rgb(0.30, 0.52, 0.56),
        exposure: 0.96,
        saturation: 1.16,
        vignette: 0.50,
    };
    let mut around = scenery((0..4).map(curb).collect());
    around.gap = 0.20;
    around.fullness = 0.50;
    around.props = vec![
        prop(reef(0), 0.9, 0.62, 1.0),
        prop(reef(1), 0.9, 0.62, 1.0),
        prop(coral(5261, Paint::Pink), 0.6, 0.45, 1.2),
        prop(sea_fan(5262, Paint::Violet), 0.8, 0.4, 1.0),
        prop(scallop(Vec3::ZERO, 0.24, 0.0, Paint::ToyOrange), 0.1, 0.3, 0.8),
    ];
    for seed in 0..3 {
        around.props.push(super::theme::Prop { model: weeds(5270 + seed, 1.3), high: 1.2, wide: 0.35, share: 1.6 });
    }
    let guard = |turn: f32, x: f32, y: f32, size: f32| {
        let one = painted(king()).and(king_eyes().finish(), Skin::Neon(3), HERE, None).shining(v(0.0, 3.0, 1.6), rgb(0.15, 1.0, 0.72), 16_000.0, 4.0);
        Placed { turn, size, ..placed(one, vec2(x, y), 2.4) }
    };
    around.pieces = vec![
        Placed { turn: -PI / 2.0 + 0.0, opens: Some(Rect::new(24.0, 4.0, 30.0, 12.0)), ..placed(painted(sea_gate()), vec2(28.85, 8.0), 3.6) },
        guard(0.10, 3.6, 16.6, 0.80),
        guard(-0.10, 17.8, 16.6, 0.80),
        Placed { turn: 0.5, size: 1.1, ..placed(painted(great_clam()), vec2(10.4, 17.1), 1.8) },
        Placed { turn: 0.8, size: 0.9, ..placed(painted(sunken_head()), vec2(26.8, 1.2), 1.4) },
        Placed { turn: 0.3, size: 1.5, ..placed(painted(reef(0)), vec2(26.6, 14.4), 1.2) },
        placed(school(5281, 16, Paint::ToyYellow, 2.3, 2.3, 0.055), vec2(8.0, 16.4), 0.0),
        placed(school(5282, 14, Paint::ToyBlue, 1.9, 1.7, -0.07), vec2(26.3, 2.0), 0.0),
        placed(school(5283, 18, Paint::ToyOrange, 1.7, 1.9, 0.06), vec2(13.0, -2.6), 0.0),
    ];
    let door = Gate { model: painted(causeway(2.35, 2.94)), at: vec2(CHASM.y - 0.35, 8.0), turn: PI / 2.0, lifted: 1.25, covers: Rect::new(22.0, 7.0, 24.0, 10.0) };
    around.land = Some(Land {
        beyond: Some(sea_bed),
        level: -4.6,
        depth: 5.5,
        bank: 0.35,
        flows: None,
        decks: vec![],
        rocks: vec![((3, 2), painted(fallen_column())), ((2, 3), painted(great_clam())), ((2, 2), painted(sunken_head()))],
        bridge: None,
        gate: Some(door),
        speed: 0.0,
    });
    around.drop = 0.05;
    Theme {
        blocks: [painted(urns()), painted(coral(5291, Paint::ToyOrange)), painted(overgrown())],
        barriers: bulwarks::shell_block(),
        hammered: painted(bronze_box()),
        facing: Facing::Viewer,
        rubble: [rubble(&[7, 5], 0.6), rubble(&[19, 21], 0.4), rubble(&[12, 19], 0.6), rubble(&[12, 18], 0.5), rubble(&[12], 0.6)],
        floor: Ground { shine: 0.35, look: Vec4::new(6.0, 300.0, 0.0, 0.0), ..dry(2, rgb(0.34, 0.64, 1.10)) },
        ground: Ground { texture: None, tint: rgb(0.006, 0.040, 0.075), shine: 0.2, params: Vec4::ZERO, look: Vec4::ZERO },
        sky: day(&air),
        air,
        drift: Drift::Bubbles,
        critters: None,
        scenery: Some(around),
    }
}

// --- Around the halls ----------------------------------------------------------------------------

/// What carries the roof that is gone: a whole column, as tall as three people.
fn tall_column(seed: u32, high: f32) -> Shape {
    let mut s = Shape::default();
    stump(&mut s, Vec3::ZERO, 0.40, high, seed);
    if high > 2.5 {
        s.add(&capital(), on(0.0, high + 0.10, 0.0).with_scale(v(1.35, 1.2, 1.35)));
    }
    // Something winds around it.
    let vine: Vec<(Vec3, f32)> = (0..=40).map(|k| k as f32 / 40.0).map(|t| (polar(t * 11.0 + seed as f32, 0.43, 0.25 + t * high * 0.8), 0.030 * (1.1 - t))).collect();
    s.tube(&vine, 6, even, glossy(Paint::Kelp));
    for k in 0..14 {
        let t = (k as f32 + 0.5) / 14.0;
        let a = t * 11.0 + seed as f32;
        let at = polar(a, 0.45, 0.25 + t * high * 0.8);
        s.leaf(at, polar(a + 0.6, 0.22, 0.10), 0.09, polar(a, 1.0, 0.6), Paint::Kelp, (0.3, 1.0));
    }
    s
}
/// A bowl of light on a foot of bronze.
fn brazier() -> Shape {
    let mut s = Shape::default();
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0 + 0.5;
        s.tube(&flow(&[(polar(a, 0.34, 0.0), 0.035), (polar(a, 0.12, 0.45), 0.030), (polar(a, 0.26, 0.92), 0.035)], 6), 8, even, glossy(Paint::Verdigris));
    }
    spun(&mut s, on(0.0, 0.86, 0.0), &[(0.0, 0.0), (0.20, 0.02), (0.36, 0.16), (0.38, 0.22), (0.33, 0.22), (0.20, 0.10), (0.0, 0.08)], 28, Paint::Brass);
    s
}
fn brazier_light() -> Shape {
    let mut s = Shape::default();
    for (k, (x, z)) in [(0.0, 0.0), (0.12, 0.08), (-0.11, 0.10), (0.02, -0.13), (-0.12, -0.08), (0.14, -0.08)].into_iter().enumerate() {
        s.crystal(v(x, 0.94, z), v(x * 1.7, 1.24 + 0.05 * (k as f32 * 2.0).sin(), z * 1.7), 0.060, Paint::Beryl, (0.4, 1.0));
    }
    s
}
fn lamp_of_the_sea() -> RawModel {
    painted(brazier()).and(brazier_light().finish(), Skin::Neon(3), HERE, None).shining(v(0.0, 1.5, 0.6), rgb(0.20, 1.0, 0.75), 12_000.0, 5.5)
}
/// The wall at the back, one tile of it, with a picture in small stones.
fn hall_wall(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(5301 + look as u32));
    let high = [1.30, 1.05, 1.42, 0.80, 1.36, 1.18][look % 6];
    let rows = (high / 0.24) as usize;
    for row in 0..rows {
        let y = 0.12 + 0.24 * row as f32;
        for k in 0..2 {
            let x = -0.25 + 0.5 * k as f32 + if row % 2 == 0 { 0.0 } else { 0.04 };
            if row + 1 == rows && c.unit() < 0.45 {
                continue;
            }
            s.brick(v(x, y, -0.10), v(0.242, 0.115, 0.20), 0.025, STILL, Paint::Marble, (0.05, c.range(0.65, 0.95)));
        }
    }
    // Waves of blue and gold.
    for k in 0..8 {
        let x = -0.44 + 0.125 * k as f32;
        s.brick(v(x, 0.62 + 0.06 * (x * TAU).sin(), 0.112), v(0.050, 0.040, 0.012), 0.006, STILL, if k % 3 == 0 { Paint::Gold } else { Paint::Tin }, (0.2, 1.0));
        s.brick(v(x, 0.40, 0.112), v(0.050, 0.035, 0.012), 0.006, STILL, if k % 2 == 0 { Paint::Navy } else { Paint::LeafTeal }, (0.2, 1.0));
    }
    if look % 3 == 0 {
        s.add(&coral(5311 + look as u32, [Paint::Pink, Paint::ToyOrange][look / 3 % 2]), on(0.15, high - 0.12, -0.05).with_scale(Vec3::splat(0.55)));
    }
    s
}
/// It has eight arms around one of the columns, and one eye on everybody.
fn octopus() -> Shape {
    let mut s = Shape::default();
    let skin = |_: f32, _: f32, p: Vec3, n: Vec3| (if ((p.x * 7.0).sin() + (p.y * 9.0).sin() + (p.z * 8.0).cos()) > 1.5 { Paint::Sucker } else { Paint::Kraken }, lit(0.05, 1.0, n));
    s.sheet(34, 22, |u, t| {
        let p = on_ball(u, t);
        v(0.0, 1.22, -0.10) + Quat::from_rotation_x(-0.45) * (p * v(0.74, 0.98, 0.72) * (1.0 - 0.16 * (-((p.y + 0.55) * 4.0).powi(2)).exp()))
    }, skin);
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.42, 0.80, 0.52), Vec3::splat(0.21), STILL, 12, Paint::Kraken, (0.1, 1.0));
        s.ball(v(side * 0.47, 0.84, 0.64), v(0.13, 0.13, 0.09), STILL, 10, Paint::Yellow, (0.4, 1.0));
        s.brick(v(side * 0.48, 0.85, 0.725), v(0.075, 0.022, 0.012), 0.006, STILL, Paint::Hollow, (0.1, 0.8));
    }
    for k in 0..8 {
        let a = PI / 2.0 + (k as f32 - 3.5) * 0.66;
        let (long, curl) = (1.45 + 0.35 * (k as f32 * 2.1).sin(), if k % 2 == 0 { 1.0 } else { -1.0 });
        let path: Vec<(Vec3, f32)> = (0..=26).map(|i| i as f32 / 26.0).map(|t| {
            let r = 0.30 + long * (1.0 - (1.0 - t).powi(2));
            let bend = a + curl * (0.9 * t * t + 1.6 * (t - 0.75).max(0.0));
            (polar(bend, r, 0.55 * (1.0 - t).powi(2) + 0.11 + 0.16 * (t * 8.0 + k as f32).sin().max(0.0) * t), 0.20 * (1.0 - 0.88 * t))
        }).collect();
        s.tube(&path, 10, even, skin);
        for i in 3..18 {
            let (p, r) = path[i];
            s.ball(p + (path[i].0 - path[i - 1].0).cross(Vec3::Y).normalize_or(Vec3::X) * r * 0.9 * curl, Vec3::splat(r * 0.36), STILL, 5, Paint::Sucker, (0.3, 1.0));
        }
    }
    s
}
/// Where the halls end: an arch with a shell above.
fn arch() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        stump(&mut s, v(side * 2.35, 0.0, 0.0), 0.42, 2.1, if side > 0.0 { 21 } else { 22 });
        s.brick(v(side * 2.35, 2.62, 0.0), v(0.56, 0.12, 0.56), 0.03, STILL, Paint::Gold, (0.1, 1.0));
    }
    for k in 0..11 {
        let a = PI * (k as f32 + 0.5) / 11.0;
        let at = v(a.cos() * 2.35, 2.70 + a.sin() * 1.30, 0.0);
        s.brick(at, v(0.34, 0.37, 0.42), 0.04, Quat::from_rotation_z(a - PI / 2.0), if k % 2 == 0 { Paint::Marble } else { Paint::Verdigris }, (0.05, 0.95));
    }
    s.add(&scallop(Vec3::ZERO, 1.05, 0.0, Paint::Gold), Transform::from_xyz(0.0, 3.85, 0.30).with_rotation(Quat::from_rotation_x(-0.95) * Quat::from_rotation_y(PI)));
    s
}

/// Deeper down, where it gets blue, and lamps burn that need no air.
fn halls() -> Draft {
    let air = Air {
        sun: Vec3::new(3.5, 9.0, 3.0),
        sunlight: rgb(0.74, 0.92, 1.0),
        lux: 720.0,
        above: rgb(0.11, 0.34, 0.74),
        around: rgb(0.09, 0.26, 0.52),
        below: rgb(0.06, 0.15, 0.24),
        strength: 100.0,
        smoke: rgb(0.22, 0.42, 0.52),
        exposure: 0.98,
        saturation: 1.16,
        vignette: 0.55,
    };
    let mut around = scenery((0..4).map(curb).collect());
    around.gap = 0.22;
    around.wall = (0..6).map(|k| painted(hall_wall(k))).collect();
    around.fullness = 0.36;
    around.props = vec![
        prop(reef(2), 0.9, 0.62, 0.9),
        prop(coral(5321, Paint::Violet), 0.6, 0.45, 1.2),
        prop(sea_fan(5322, Paint::Crimson), 0.8, 0.4, 1.0),
    ];
    for seed in 0..3 {
        around.props.push(super::theme::Prop { model: weeds(5330 + seed, 1.2), high: 1.1, wide: 0.35, share: 1.4 });
    }
    around.pieces = vec![
        Placed { turn: -PI / 2.0, size: 0.92, opens: Some(Rect::new(33.0, 7.0, 37.0, 13.0)), ..placed(painted(arch()), vec2(35.15, 9.5), 2.6) },
        placed(painted(octopus()), vec2(18.9, 14.7), 2.4),
        placed(painted(tall_column(5, 2.7)), vec2(3.0, 16.4), 0.8),
        placed(painted(tall_column(6, 1.5)), vec2(8.0, 16.4), 0.8),
        placed(painted(tall_column(7, 2.7)), vec2(13.0, 16.4), 0.8),
        placed(painted(tall_column(8, 2.7)), vec2(24.6, 16.4), 0.8),
        placed(painted(tall_column(9, 1.1)), vec2(29.4, 16.4), 0.8),
        placed(painted(tall_column(10, 2.7)), vec2(33.8, 15.8), 0.8),
        placed(lamp_of_the_sea(), vec2(5.5, 16.2), 0.6),
        placed(lamp_of_the_sea(), vec2(27.0, 16.2), 0.6),
        placed(lamp_of_the_sea(), vec2(-1.7, 4.0), 0.6),
        placed(lamp_of_the_sea(), vec2(-1.7, 10.0), 0.6),
        placed(lamp_of_the_sea(), vec2(27.0, -0.6), 0.6),
        Placed { turn: 0.15, size: 0.95, ..placed(painted(great_clam()), vec2(11.0, 0.1), 1.8) },
        Placed { turn: -0.4, size: 1.2, ..placed(painted(sunken_head()), vec2(34.2, 1.6), 1.6) },
        placed(school(5341, 18, Paint::ToyYellow, 2.6, 2.4, 0.055), vec2(10.5, 16.6), 0.0),
        placed(school(5342, 14, Paint::ToyBlue, 1.7, 1.9, -0.06), vec2(27.0, 0.0), 0.0),
        placed(school(5343, 12, Paint::Violet, 1.8, 1.6, 0.07), vec2(1.0, -1.4), 0.0),
    ];
    let house = painted(rotunda()).and(rotunda_light().finish(), Skin::Neon(3), HERE, None).shining(v(0.0, 0.9, 0.5), rgb(0.20, 1.0, 0.75), 16_000.0, 4.0);
    around.land = Some(super::toys::furniture(vec![super::toys::deck(vec2(-3.1, -2.7), vec2(38.0, 18.6))], vec![((3, 4), painted(wreck())), ((3, 3), house), ((3, 2), painted(fallen_column()))]));
    around.drop = 1.4;
    // What the sand has not covered yet, around the hall.
    let outside = [(-5.0, 1.0), (-5.6, 7.6), (-4.9, 14.6), (2.4, 20.6), (10.0, 20.9), (18.6, 20.6), (27.4, 20.8), (35.0, 20.6), (40.2, 15.4), (40.6, 6.6), (40.0, 0.4), (30.2, -4.7), (21.4, -4.9), (13.2, -4.6), (5.4, -4.9), (-2.6, -4.7)];
    for (k, (x, y)) in outside.into_iter().enumerate() {
        around.pieces.push(Placed { turn: k as f32, size: 1.35, ..placed(painted(reef(k % 3)).raised(-1.4), vec2(x, y), 0.0) });
        around.pieces.push(Placed { turn: k as f32 * 2.0, size: 1.4, ..placed(weeds(5350 + k as u32 % 3, 1.5).raised(-1.4), vec2(x + 1.7, y + 1.1 * (k as f32 * 2.0).sin()), 0.0) });
        around.pieces.push(Placed { turn: k as f32 * 3.0, size: 1.2, ..placed(weeds(5350 + k as u32 % 3, 1.5).raised(-1.4), vec2(x - 1.6, y + 1.1 * (k as f32 * 3.0).cos()), 0.0) });
    }
    Theme {
        blocks: [painted(overgrown()), painted(urns()), painted(chest())],
        barriers: bulwarks::shell_block(),
        hammered: painted(bronze_box()),
        facing: Facing::Viewer,
        rubble: [rubble(&[12, 19], 0.6), rubble(&[7, 5], 0.6), rubble(&[3, 4], 0.4), rubble(&[12, 18], 0.5), rubble(&[12], 0.6)],
        floor: Ground { shine: 0.62, look: Vec4::new(6.0, 250.0, 0.0, 0.0), ..dry(9, rgb(0.56, 0.88, 1.0)) },
        ground: Ground { shine: 0.35, look: Vec4::new(6.0, 250.0, 0.0, 0.0), ..dry(2, rgb(0.36, 0.62, 0.80)) },
        sky: day(&air),
        air,
        drift: Drift::Bubbles,
        critters: None,
        scenery: Some(around),
    }
}

// --- Around the abyss ----------------------------------------------------------------------------

/// Worms in tubes, with red plumes.
fn tube_worms(seed: u32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(seed));
    s.ball(v(0.0, 0.0, 0.0), v(0.34, 0.10, 0.32), STILL, 10, Paint::Slate, (0.05, 0.7));
    for k in 0..11 {
        let (at, high) = (polar(k as f32 * 2.4, 0.04 + 0.024 * k as f32, 0.0), c.range(0.30, 0.66));
        let top = at + v(c.range(-0.10, 0.10), high, c.range(-0.10, 0.10));
        s.tube(&[(at, 0.050), (at.lerp(top, 0.5), 0.042), (top, 0.052)], 9, |_, t| 1.0 + 0.06 * (t * 40.0).sin(), glossy(Paint::Bone));
        for i in 0..7 {
            let out = polar(i as f32 * TAU / 7.0, 0.075, 0.13);
            s.tube(&[(top, 0.024), (top + out * 0.6, 0.026), (top + out, 0.004)], 5, even, glossy(Paint::Crimson));
        }
    }
    s
}
/// Cups that shine by themselves.
fn glow_cups(seed: u32) -> [Shape; 2] {
    let (mut s, mut light, mut c) = (Shape::default(), Shape::default(), Chance::new(seed));
    s.ball(v(0.0, 0.05, 0.0), v(0.35, 0.18, 0.33), STILL, 11, Paint::Slate, (0.05, 0.75));
    for k in 0..7 {
        let at = polar(k as f32 * 2.4, 0.05 + 0.034 * k as f32, 0.10);
        let (r, high) = (c.range(0.075, 0.125), c.range(0.18, 0.46));
        let lean = Quat::from_euler(EulerRot::YXZ, c.range(0.0, TAU), c.range(0.0, 0.35), 0.0);
        let place = Transform::from_translation(at).with_rotation(lean);
        spun(&mut s, place, &[(r * 0.35, 0.0), (r * 0.40, high * 0.6), (r, high), (r * 1.05, high + 0.03), (r * 0.85, high + 0.02), (r * 0.3, high * 0.75), (0.0, high * 0.75)], 16, Paint::Plum);
        spun(&mut light, place, &[(r * 0.78, high + 0.005), (r * 0.40, high * 0.88), (0.0, high * 0.86)], 14, Paint::Mould);
        light.ball(place.transform_point(v(0.0, high + 0.10, 0.0)), Vec3::splat(r * 0.28), STILL, 6, Paint::Mould, (1.0, 1.0));
    }
    [s, light]
}
fn cups(seed: u32, neon: usize) -> RawModel {
    let [shape, light] = glow_cups(seed);
    painted(shape).and(light.finish(), Skin::Neon(neon), HERE, None).shining(v(0.0, 0.75, 0.30), super::theme::NEON[neon], 1_500.0, 1.9)
}
/// Two by two: a chimney that breathes black smoke out of the middle of the earth.
fn smoker() -> Shape {
    let mut s = Shape::default();
    for (at, r, high, bend) in [(v(-0.18, 0.0, -0.10), 0.52, 1.75, 0.3), (v(0.52, 0.0, 0.32), 0.34, 1.05, 2.0), (v(-0.52, 0.0, 0.50), 0.30, 0.72, 4.0)] {
        s.sheet(26, 16, |u, t| {
            let a = if u >= 1.0 { 0.0 } else { u * TAU };
            let (t, inner) = if t > 0.88 { (1.0, (t - 0.88) / 0.12) } else { (t / 0.88, 0.0) };
            let bump = 1.0 + 0.16 * (a * 3.0 + t * 9.0 + bend).sin() + 0.10 * (a * 5.0 - t * 14.0).cos();
            let wide = r * (1.0 - 0.62 * t.powf(0.6)) * bump * (1.0 - 0.55 * inner);
            at + v(a.cos() * wide + 0.10 * (t * 5.0 + bend).sin(), high * t - 0.18 * inner, a.sin() * wide)
        }, |u, t, p, n| (if t > 0.90 { Paint::Hollow } else if (u * 9.0 + p.y * 4.0).sin() > 0.75 { Paint::Rust } else { Paint::Slate }, lit(0.05, 0.9, n)));
    }
    s
}
fn smoker_glow() -> Shape {
    let mut s = Shape::default();
    for (at, r) in [(v(-0.195, 1.60, -0.10), 0.12), (v(0.52, 0.92, 0.32), 0.085), (v(-0.58, 0.60, 0.50), 0.075)] {
        s.ball(at, v(r, 0.06, r), STILL, 8, Paint::Mould, (1.0, 1.0));
    }
    // Cracks at its foot.
    let mut c = Chance::new(5351);
    for k in 0..9 {
        let a = k as f32 * TAU / 9.0 + c.range(-0.2, 0.2);
        let path: Vec<(Vec3, f32)> = (0..5).map(|i| (polar(a + c.range(-0.12, 0.12), 0.42 + 0.13 * i as f32, 0.012), 0.022 * (1.0 - 0.2 * i as f32))).collect();
        s.tube(&path, 5, even, |_, _, _, _| (Paint::Mould, 1.0));
    }
    s
}
fn lit_smoker() -> RawModel {
    painted(smoker()).and(smoker_glow().finish(), Skin::Ember, HERE, None).shining(v(0.1, 1.5, 0.9), rgb(1.0, 0.36, 0.08), 26_000.0, 5.0)
}
/// A rib that is taller than anybody, and bends over towards -x if `side` is 1.
fn great_rib(side: f32, high: f32) -> Shape {
    let mut s = Shape::default();
    let path = flow(&[(v(side * 0.25, -0.3, 0.0), 0.22), (v(side * 0.50, high * 0.35, 0.0), 0.21), (v(side * 0.25, high * 0.75, 0.04), 0.17), (v(-side * 0.60, high, 0.10), 0.11), (v(-side * 1.35, high * 0.98, 0.16), 0.02)], 8);
    s.tube(&path, 13, |a, _| 1.0 + 0.14 * (a * 2.0).cos(), |_, _, p, n| (if (p.y * 5.0).sin() + (p.x * 9.0).sin() > 1.55 { Paint::Moss } else { Paint::Bone }, lit(0.05, 0.95, n)));
    s
}
/// What is left of a whale: its skull, as long as six people, that looks along +z.
fn whale_skull() -> Shape {
    let mut s = Shape::default();
    let bone = |_: f32, _: f32, p: Vec3, n: Vec3| (if (p.x * 4.0).sin() * (p.z * 5.0).cos() > 0.82 { Paint::Moss } else { Paint::Bone }, lit(0.05, 0.95, n));
    s.sheet(40, 24, |u, t| {
        let p = on_ball(u, t);
        let eye = |x: f32| (-((p.x - x).powi(2) + (p.y - 0.10).powi(2) + (p.z - 0.45).powi(2)) * 13.0).exp();
        v(p.x * 1.55, 0.95 + p.y * 0.95, p.z * 1.15 - 0.6) * (1.0 - 0.20 * (eye(0.78) + eye(-0.78)))
    }, bone);
    for side in [-1.0, 1.0] {
        // The upper and the lower jaw.
        s.tube(&flow(&[(v(side * 0.70, 1.05, 0.0), 0.50), (v(side * 0.62, 1.10, 1.1), 0.36), (v(side * 0.34, 0.96, 2.2), 0.22), (v(side * 0.10, 0.74, 3.0), 0.10), (v(side * 0.06, 0.70, 3.1), 0.0)], 7), 14, even, bone);
        s.tube(&flow(&[(v(side * 1.35, 0.60, -0.5), 0.26), (v(side * 1.60, 0.25, 0.9), 0.24), (v(side * 1.25, 0.16, 2.3), 0.20), (v(side * 0.45, 0.22, 3.35), 0.15), (v(0.0, 0.24, 3.55), 0.12)], 7), 12, even, bone);
        s.ball(v(side * 1.18, 1.10, 0.02), v(0.26, 0.24, 0.18), Quat::from_rotation_y(side * 0.7), 10, Paint::Hollow, (0.0, 0.6));
    }
    s
}
fn skull_light() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        s.ball(v(side * 1.25, 1.10, 0.12), v(0.12, 0.11, 0.10), STILL, 8, Paint::Mould, (1.0, 1.0));
    }
    s
}
/// Somebody has been here before: a diving bell on a chain that is broken.
fn diving_bell() -> Shape {
    let mut s = Shape::default();
    s.turned(&[(0.0, 0.0), (0.98, 0.0), (1.05, 0.08), (1.02, 0.18), (0.98, 0.95), (0.82, 1.45), (0.48, 1.78), (0.16, 1.88), (0.16, 2.02), (0.0, 2.02)], 40, |_, t, p, n| {
        (if (p.y * 3.0).sin() * (p.x * 5.0 + p.z * 4.0).cos() > 0.45 { Paint::Verdigris } else if t < 0.4 { Paint::Iron } else { Paint::Copper }, lit(0.05, 0.95, n))
    });
    for y in [0.22, 1.00] {
        hoop(&mut s, v(0.0, y, 0.0), STILL, 1.0 - 0.02 * y, 0.055, Paint::Verdigris);
        for k in 0..18 {
            s.ball(polar(k as f32 * TAU / 18.0, 1.05 - 0.02 * y, y), Vec3::splat(0.034), STILL, 5, Paint::Brass, (0.2, 1.0));
        }
    }
    for k in 0..5 {
        let a = PI / 2.0 + (k as f32 - 2.0) * 0.72;
        let out = Quat::from_rotation_arc(Vec3::Y, polar(a, 1.0, 0.0));
        spun(&mut s, Transform::from_translation(polar(a, 0.90, 0.62)).with_rotation(out), &[(0.24, 0.0), (0.25, 0.12), (0.20, 0.15), (0.17, 0.12)], 18, Paint::Brass);
    }
    for k in 0..12 {
        let t = k as f32 / 12.0;
        let at = v(0.10 + 1.7 * t, 2.12 - 2.0 * t + 0.35 * (t * PI).sin(), 0.25 * t);
        hoop(&mut s, at, Quat::from_euler(EulerRot::YXZ, 0.2, if k % 2 == 0 { PI / 2.0 } else { 0.2 }, 0.6), 0.10, 0.030, Paint::Rust);
    }
    s
}
fn bell_light() -> Shape {
    let mut s = Shape::default();
    for k in 0..5 {
        let a = PI / 2.0 + (k as f32 - 2.0) * 0.72;
        s.ball(polar(a, 0.96, 0.62), v(0.17, 0.17, 0.17), STILL, 10, Paint::Mould, (1.0, 1.0));
    }
    s
}

/// Rock that falls away on all sides, a little higher at the back.
const LEDGE: [[Vec2; 2]; 6] = [
    [Vec2::new(-2.2, 4.0), Vec2::new(-2.2, 12.6)],
    [Vec2::new(-0.2, 1.4), Vec2::new(0.6, 16.0)],
    [Vec2::new(5.0, -1.8), Vec2::new(5.8, 18.4)],
    [Vec2::new(20.0, -1.6), Vec2::new(19.4, 18.6)],
    [Vec2::new(25.4, 1.8), Vec2::new(24.6, 15.6)],
    [Vec2::new(27.4, 4.6), Vec2::new(27.2, 12.4)],
];
/// The cliff below its edge.
fn cliff() -> Shape {
    let mut s = Shape::default();
    let flat = |p: Vec2| v(p.x, 0.0, -p.y);
    let corners: Vec<Vec3> = LEDGE.iter().map(|[low, _]| flat(*low)).chain(LEDGE.iter().rev().map(|[_, high]| flat(*high))).collect();
    let middle = v(12.5, 0.0, -8.5);
    let count = corners.len();
    let edge = |u: f32| {
        let k = (u * count as f32).floor() as usize % count;
        corners[k].lerp(corners[(k + 1) % count], (u * count as f32).fract())
    };
    s.sheet(count * 12, 10, |u, t| {
        // From below, so that it looks outwards.
        let (p, down) = (edge(if u >= 1.0 { 0.0 } else { u }), 1.0 - t);
        let out = (p - middle).normalize();
        let rough = 0.30 * ((u * 97.0 * TAU / 6.0).sin() + (down * 11.0 + u * 60.0).cos()) * (down * (1.0 - down) * 4.0).min(1.0) * (u * (1.0 - u) * 400.0).min(1.0);
        p + out * (down * 1.7 + rough) - Vec3::Y * 6.5 * down
    }, |_, t, _, n| (Paint::Slate, lit(0.0, 0.25 + 0.75 * t * t, n)));
    s
}

/// Nothing but what shines by itself.
fn abyss() -> Draft {
    let air = Air {
        sun: Vec3::new(-3.0, 9.0, 3.5),
        sunlight: rgb(0.36, 0.60, 1.0),
        lux: 300.0,
        above: rgb(0.08, 0.20, 0.52),
        around: rgb(0.10, 0.22, 0.46),
        below: rgb(0.05, 0.06, 0.16),
        strength: 62.0,
        smoke: rgb(0.10, 0.15, 0.24),
        exposure: 1.14,
        saturation: 1.18,
        vignette: 0.72,
    };
    let mut around = scenery(vec![super::expedition::rim(0), super::expedition::rim(1), super::expedition::rim(2)]);
    around.gap = 0.20;
    around.fullness = 0.0;
    let bell = painted(diving_bell()).and(bell_light().finish(), Skin::Lamp, HERE, None).shining(v(0.0, 0.8, 2.0), rgb(1.0, 0.72, 0.34), 30_000.0, 6.0);
    let skull = painted(whale_skull()).and(skull_light().finish(), Skin::Neon(1), HERE, None).shining(v(0.0, 1.9, 1.6), rgb(0.10, 0.50, 1.0), 16_000.0, 5.0);
    around.pieces = vec![
        placed(painted(cliff()), CORNER, 0.0),
        Placed { size: 0.62, turn: -0.45, ..placed(skull, vec2(1.1, 1.0), 0.0) },
        Placed { size: 0.95, turn: 0.35, ..placed(bell, vec2(24.6, 0.9), 0.0) },
        Placed { size: 1.25, turn: 0.2, ..placed(lit_smoker(), vec2(13.4, 19.4), 0.0) },
        Placed { size: 1.15, turn: 2.2, ..placed(lit_smoker(), vec2(1.7, 16.7), 0.0) },
        Placed { size: 1.15, turn: 4.0, ..placed(lit_smoker(), vec2(22.8, 16.5), 0.0) },
    ];
    for (k, y) in [4.2, 7.0, 9.8, 12.4].into_iter().enumerate() {
        let high = 2.7 + 0.35 * (k as f32 * 1.4).sin();
        around.pieces.push(placed(painted(great_rib(-1.0, high)), vec2(-1.7, y), 0.0));
        around.pieces.push(placed(painted(great_rib(1.0, high)), vec2(25.8, y), 0.0));
    }
    for (k, (x, y)) in [(6.4, -1.2), (8.2, -1.5), (16.0, -1.5), (18.4, -1.1), (4.3, 17.6), (19.4, 17.8), (-1.0, 14.2), (25.2, 14.0), (2.6, 0.1), (21.2, 0.0)].into_iter().enumerate() {
        around.pieces.push(Placed { size: 1.25, ..placed(cups(5361 + k as u32, [2, 3, 1, 0][k % 4]), vec2(x, y), 0.0) });
    }
    around.pieces.push(Placed { size: 1.3, ..placed(painted(tube_worms(5371)), vec2(7.0, 17.9), 0.0) });
    around.pieces.push(Placed { size: 1.3, ..placed(painted(tube_worms(5372)), vec2(17.2, 18.0), 0.0) });
    around.land = Some(super::toys::furniture(vec![LEDGE.to_vec()], vec![((2, 2), lit_smoker())]));
    around.drop = 6.5;
    Theme {
        blocks: [painted(tube_worms(5381)), cups(5382, 2), cups(5383, 1)],
        barriers: bulwarks::deep_block(),
        hammered: painted(bronze_box()),
        facing: Facing::Viewer,
        rubble: [rubble(&[22, 8], 0.5), rubble(&[17, 8], 0.4), rubble(&[17, 8], 0.4), rubble(&[12, 18], 0.5), rubble(&[8, 22], 0.6)],
        floor: Ground { shine: 0.45, ..dry(10, rgb(0.72, 0.86, 1.10)) },
        ground: Ground { texture: None, tint: rgb(0.004, 0.010, 0.030), shine: 0.2, params: Vec4::ZERO, look: Vec4::ZERO },
        sky: day(&air),
        air,
        drift: Drift::Spores,
        critters: None,
        scenery: Some(around),
    }
}

pub fn first() -> Draft {
    gate()
}
/// Those after the first one.
pub fn drafts() -> Vec<Draft> {
    vec![halls(), abyss()]
}

// --- Sunken Temple, for everybody against everybody ----------------------------------------------

/// How far the floor of the hall goes on around the board, and how deep the sand is below it.
const FLOOR: Vec2 = Vec2::new(3.4, 3.4);
const SAND: f32 = 1.4;

/// Pale stones around every hole in the floor, so that nobody misses them in this light.
fn curbs(rules: &Rules) -> Shape {
    let mut s = Shape::default();
    let is_hole = |p: Pos| rules.square(p).is_some_and(|s| s.terrain == Terrain::Deep);
    for (p, _) in rules.squares().filter(|(p, _)| is_hole(*p)) {
        for dir in Dir::ALL.into_iter().filter(|d| !is_hole(p + *d)) {
            let (dx, dy) = dir.delta();
            let edge = vec2(p.x as f32 + 0.5, p.y as f32 + 0.5) + 0.47 * vec2(dx as f32, dy as f32);
            for k in [-0.33, 0.0, 0.33] {
                let half = if dx == 0 { v(0.155, 0.05, 0.05) } else { v(0.05, 0.05, 0.155) };
                let at = edge + k * vec2(dy.abs() as f32, dx.abs() as f32);
                s.brick(v(at.x, -0.005, -at.y), half, 0.02, STILL, Paint::Tin, (0.35, 1.0));
            }
        }
    }
    s
}

fn in_the_hall(rules: &Rules) -> Fitted {
    let size = arenas::size(rules);
    let behind = size.y + 1.9;
    let mut spots = row(&[thing(2, 2.2), thing(3, 0.8), thing(5, 0.7), thing(3, 0.8), thing(1, 2.0).scaled(1.2).turned(0.2), thing(4, 0.8), thing(5, 0.7), thing(0, 1.6).turned(0.15)], vec2(-2.2, behind), vec2(size.x + 2.2, behind));
    for (x, turn) in [(-1.9, 0.6), (size.x + 1.9, -0.6)] {
        spots.extend(row(&[thing(5, 0.7), thing(6, 1.0), thing(4, 0.9), thing(7, 1.0).turned(turn)], vec2(x, 0.0), vec2(x, size.y)));
    }
    spots.extend(row(&[thing(0, 1.7).scaled(0.9).turned(0.15), thing(6, 1.0), thing(5, 0.8), thing(1, 1.6).scaled(1.1).turned(-0.4), thing(7, 1.0)], vec2(0.0, -1.7), vec2(size.x, -1.7)));
    spots.extend([
        thing(8, 0.0).at(size.x * 0.3, size.y + 2.0),
        thing(9, 0.0).at(size.x * 0.8, size.y + 1.0),
        thing(10, 0.0).at(size.x + 1.0, -1.0),
        thing(10, 0.0).at(-1.0, size.y * 0.4),
    ]);
    // Weeds grow up through the holes in the floor.
    for (k, (p, _)) in rules.squares().filter(|(_, s)| s.terrain == Terrain::Deep).enumerate() {
        let shift = 0.18 * (k as f32 * 2.3).sin();
        spots.push(thing(11 + k % 2, 0.0).turned(k as f32 * 1.7).at(p.x as f32 + 0.5 + shift, p.y as f32 + 0.5 - shift));
    }
    spots.extend(arenas::aside(size, FLOOR.x + 5.4, 3.6, &[thing(13, 2.0).scaled(1.35), thing(15, 1.2).scaled(1.3), thing(14, 2.2).scaled(1.5).turned(2.0), thing(15, 1.0).scaled(1.1).turned(1.0), thing(13, 2.4).scaled(1.7).turned(0.8)]));
    let pieces = vec![placed(painted(curbs(rules)), CORNER, 0.0)];
    // What the sand has not covered yet, all around.
    let (low, high) = (-FLOOR - 2.0, size + FLOOR + 2.0);
    let outside = [thing(13, 1.5).scaled(1.35), thing(15, 0.8).scaled(1.3), thing(14, 1.5).scaled(1.35).turned(2.0), thing(15, 0.8).scaled(1.2).turned(1.0)];
    for (from, to) in [(low, vec2(high.x, low.y)), (vec2(low.x, high.y), high), (vec2(low.x, low.y + 2.0), vec2(low.x, high.y - 2.0)), (vec2(high.x, low.y + 2.0), vec2(high.x, high.y - 2.0))] {
        spots.extend(row(&outside, from, to));
    }
    let beyond = move |p: Vec2| if p.cmpgt(-FLOOR).all() && p.cmplt(size + FLOOR).all() { 0.0 } else { -SAND - 0.1 };
    Fitted { spots, pieces, beyond: Some(Box::new(beyond)), ..default() }
}

/// The drowned halls.
pub fn arena() -> Draft {
    let weed = |seed: u32, high: f32| weeds(seed, high).raised(-SAND);
    let stock = vec![
        painted(great_clam()),
        painted(sunken_head()),
        painted(octopus()),
        painted(tall_column(5, 2.7)),
        painted(tall_column(6, 1.5)),
        lamp_of_the_sea(),
        painted(reef(0)),
        painted(reef(1)),
        school(5341, 18, Paint::ToyYellow, 2.6, 2.4, 0.055),
        school(5342, 14, Paint::ToyBlue, 1.7, 1.9, -0.06),
        school(5343, 12, Paint::Violet, 1.8, 1.6, 0.07),
        weed(5360, 1.7),
        weed(5361, 1.5),
        painted(reef(0)).raised(-SAND),
        painted(reef(2)).raised(-SAND),
        weed(5350, 1.5),
    ];
    let mut own = arenas::fitted(halls(), stock, in_the_hall);
    let land = own.scenery.as_mut().and_then(|s| s.land.as_mut()).expect("it has some");
    (land.level, land.depth, land.bank) = (-SAND - 0.2, SAND + 0.1, 0.12);
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for (name, shape) in [
            ("coral", coral(1, Paint::Pink)), ("fan", sea_fan(1, Paint::Pink)), ("kelp", kelp(1, 1.2)), ("urns", urns()), ("chest", chest()), ("overgrown", overgrown()), ("box", bronze_box()),
            ("capital", capital()), ("curb", curb(0)), ("worms", tube_worms(1)), ("cups", glow_cups(1)[0].clone()), ("cup lights", glow_cups(1)[1].clone()), ("wall", hall_wall(0)),
        ] {
            shape.check_faces(name, 16_000);
        }
        for (name, shape) in [
            ("reef", reef(0)), ("king", king()), ("his eyes", king_eyes()), ("fallen", fallen_column()), ("head", sunken_head()), ("clam", great_clam()), ("wreck", wreck()), ("rotunda", rotunda()), ("its light", rotunda_light()),
            ("gate", sea_gate()), ("causeway", causeway(2.4, 3.0)), ("shoal", shoal(1, 18, Paint::ToyBlue, Vec3::ONE)), ("tall", tall_column(5, 2.7)), ("brazier", brazier()), ("brazier light", brazier_light()), ("octopus", octopus()),
            ("arch", arch()), ("smoker", smoker()), ("glow", smoker_glow()), ("rib", great_rib(1.0, 2.7)), ("skull", whale_skull()), ("skull light", skull_light()), ("bell", diving_bell()), ("bell light", bell_light()), ("cliff", cliff()),
        ] {
            shape.check_faces(name, 60_000);
        }
    }
}
