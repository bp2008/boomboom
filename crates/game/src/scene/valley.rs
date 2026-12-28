//! The valley that time has forgotten: a clearing in the jungle with a nest in it, a canyon with two rivers, and the
//! foot of a volcano.

use super::{
    arenas::{self, row, thing},
    bulwarks,
    Chance,
    castle::skull,
    fx::Fx,
    models::{STILL, boulder, foliage, pebbles, polar, undergrowth, v},
    pirates::{chest, cliff, footbridge, waterfall},
    saurs::{Skin as Hide, flow},
    shape::{Paint, Shape, lit, on_ball},
    stage::Stage,
    theme::{Air, Draft, Drift, Facing, Fitted, Gate, Ground, HERE, Lamp, Land, Motion, Placed, RawModel, Skin, Theme, day, dry, painted, placed, prop, rgb, rubble, scenery},
};
use crate::round::Round;
use bevy::prelude::*;
use boomboom_rules::{Level, World as Rules};
use std::f32::consts::{PI, TAU};

pub fn overview(stage: u8) -> Option<Rect> {
    match stage {
        0 => Some(Rect::new(-2.4, -1.8, 29.4, 21.4)),
        1 => None,
        _ => Some(Rect::new(-1.4, -1.5, 24.4, 19.9)),
    }
}

fn even(_: f32, _: f32) -> f32 {
    1.0
}

// --- What stands on the tiles --------------------------------------------------------------------

/// What an expedition has left behind, a clump of ferns, and a heap of old wood.
fn stuff(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2100 + look as u32));
    match look {
        0 => {
            s.brick(v(0.0, 0.31, 0.0), v(0.36, 0.29, 0.34), 0.03, STILL, Paint::Timber, (0.15, 0.95));
            for y in [0.10, 0.31, 0.52] {
                s.brick(v(0.0, y, 0.345), v(0.35, 0.082, 0.014), 0.010, STILL, Paint::Straw, (0.20, 0.92));
            }
            for x in [-0.30, 0.30] {
                s.brick(v(x, 0.31, 0.360), v(0.045, 0.29, 0.016), 0.008, STILL, Paint::Timber, (0.25, 1.0));
            }
            // Two straps, and the skull of something on its front.
            for x in [-0.15, 0.15] {
                s.brick(v(x, 0.605, 0.0), v(0.035, 0.012, 0.36), 0.005, STILL, Paint::Leather, (0.2, 1.0));
            }
            s.add(&skull(), Transform::from_xyz(0.0, 0.26, 0.375).with_scale(Vec3::splat(0.42)));
            s.leaf(v(0.10, 0.62, 0.05), v(0.24, 0.05, 0.16), 0.14, Vec3::Y, Paint::LeafBright, (0.3, 1.0));
            s.leaf(v(-0.10, 0.62, -0.05), v(-0.22, 0.06, 0.10), 0.12, Vec3::Y, Paint::LeafDeep, (0.3, 1.0));
        }
        1 => fern(&mut s, &mut c, Vec3::ZERO, 0.52, 13),
        _ => {
            for (k, (y, z)) in [(0.14, 0.18), (0.14, -0.18), (0.40, 0.0)].into_iter().enumerate() {
                let r = 0.165 + 0.012 * k as f32;
                s.tube(&[(v(-0.40, y, z), 0.0), (v(-0.40, y, z), r), (v(0.0, y, z), r * 1.05), (v(0.40, y, z), r * 0.96), (v(0.40, y, z), 0.0)], 14, |a, _| 1.0 + 0.05 * (a * 7.0).sin(), |_, t, _, n| if (0.05..0.95).contains(&t) && n.x.abs() < 0.8 { (if n.y > 0.55 { Paint::Moss } else { Paint::Bark }, lit(0.1, 0.9, n)) } else { (Paint::Rings, 0.6 + 0.3 * (t * 60.0).sin()) });
            }
            for k in 0..5 {
                // Mushrooms.
                let foot = v(-0.28 + 0.14 * k as f32, 0.53, 0.09 * (k as f32 * 2.0).sin());
                s.rod(foot, foot + Vec3::Y * 0.07, (0.016, 0.013), 6, Paint::Mould, (0.3, 1.0));
                s.ball(foot + Vec3::Y * 0.08, v(0.052, 0.030, 0.052), STILL, 7, Paint::Carrot, (0.2, 1.0));
            }
        }
    }
    s
}

/// Fronds that hang over on all sides, each with many small leaves.
fn fern(s: &mut Shape, c: &mut Chance, at: Vec3, reach: f32, fronds: usize) {
    for k in 0..fronds {
        let out = polar(k as f32 * 2.4 + c.range(-0.15, 0.15), 1.0, 0.0);
        let steep = (k as f32 / fronds as f32).powf(0.8);
        let (long, high) = (reach * (1.0 - 0.55 * steep), reach * (0.62 + 0.72 * steep));
        let spine = |t: f32| at + out * long * t + Vec3::Y * high * (1.75 * t - 1.05 * t * t);
        let side = out.cross(Vec3::Y);
        let paint = if k % 3 == 0 { Paint::LeafBright } else { Paint::LeafDeep };
        s.rod(spine(0.0), spine(0.5), (0.016, 0.011), 5, Paint::Moss, (0.2, 0.9));
        s.rod(spine(0.5), spine(1.0), (0.011, 0.003), 5, Paint::Moss, (0.2, 0.9));
        for j in 1..12 {
            let t = j as f32 / 12.0;
            for way in [-1.0, 1.0] {
                let along = side * way * 0.36 * reach * (t * PI * 0.92).sin().max(0.12) + out * 0.10 * reach - Vec3::Y * 0.05;
                s.leaf(spine(t), along, 0.052, (Vec3::Y + out * 0.5).normalize(), paint, (0.16 + 0.3 * steep, 0.55 + 0.45 * t));
            }
        }
    }
}


/// What is along the edge: stones and ferns.
fn hedge(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2120 + look as u32));
    for k in 0..4 {
        let size = c.range(0.07, 0.15);
        let at = v(-0.38 + 0.25 * k as f32, size * 0.4, c.range(-0.04, 0.05));
        boulder(&mut s, &mut c, at, v(size * 1.2, size, size), 9, 5, if (k + look) % 2 == 0 { Paint::Stone } else { Paint::Tomb });
    }
    fern(&mut s, &mut c, v(-0.2 + 0.2 * look as f32, 0.04, -0.12), 0.27, 7);
    s
}

// --- As large as four tiles, or more -------------------------------------------------------------

/// What is left of a tree that was here before everything else: roots like walls, and a broken top.
fn giant() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2130));
    let bark = |u: f32, p: Vec3, n: Vec3| {
        let is_mossy = n.y > 0.30 || (p.y < 0.9 && (u * 17.0 + p.y * 3.0).sin() > 0.55);
        (if is_mossy { Paint::Moss } else { Paint::Bark }, (lit(0.05, 0.95, n) - 0.20 * ((u * 60.0 + (p.y * 5.0).sin() * 1.5).sin() > 0.35) as u8 as f32).clamp(0.0, 1.0))
    };
    s.sheet(84, 26, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        // Roots stand out below.
        let flare = (1.0 - t).powi(3);
        let root = (a * 3.5).cos().abs().powf(3.0);
        let r = 0.56 + 0.05 * (a * 5.0).sin() + flare * (0.10 + 0.34 * root);
        let top = 1.75 + 0.22 * (a * 4.0).sin() + 0.16 * (a * 9.0 + 1.0).sin();
        polar(a, r, top * t)
    }, |u, _, p, n| bark(u, p, n));
    // It is hollow.
    s.sheet(40, 8, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let top = 1.75 + 0.22 * (a * 4.0).sin() + 0.16 * (a * 9.0 + 1.0).sin();
        polar(a, (0.56 + 0.05 * (a * 5.0).sin()) * (1.0 - 0.75 * t.powi(2)), top - 0.85 * t)
    }, |_, t, _, _| (Paint::Rings, 0.75 * (1.0 - t)));
    for k in 0..16 {
        // Shelves of mushrooms, and vines.
        let a = k as f32 * 2.4;
        if k % 4 == 0 {
            let y = c.range(0.5, 1.4);
            s.ball(polar(a, 0.58, y), v(0.17, 0.035, 0.17), STILL, 8, Paint::Carrot, (0.2, 1.0));
        } else if k % 4 == 1 {
            let path: Vec<(Vec3, f32)> = (0..=10).map(|j| j as f32 / 10.0).map(|t| (polar(a + 0.6 * t, 0.62 + 0.30 * (1.0 - t).powi(3), 0.05 + 1.65 * t), 0.024)).collect();
            s.tube(&path, 6, even, |_, _, _, n| (Paint::Ivy, lit(0.1, 1.0, n)));
            for (p, _) in &path {
                s.leaf(*p, polar(a, 0.16, -0.05), 0.12, polar(a, 1.0, 0.6), Paint::LeafBright, (0.3, 1.0));
            }
        }
    }
    fern(&mut s, &mut c, v(0.62, 0.10, 0.62), 0.34, 9);
    fern(&mut s, &mut c, v(-0.66, 0.08, 0.60), 0.28, 8);
    fern(&mut s, &mut c, v(0.0, 1.20, 0.0), 0.62, 11);
    s
}
/// Rocks with half of a huge skull between them.
fn fossil() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2140));
    for (x, y, z, wide, high) in [(-0.48, 0.24, -0.40, 0.56, 0.62), (0.46, 0.26, -0.44, 0.56, 0.74), (0.0, 0.10, 0.10, 0.80, 0.34), (0.62, 0.10, 0.50, 0.34, 0.30), (-0.68, 0.08, 0.48, 0.30, 0.26)] {
        boulder(&mut s, &mut c, v(x, y, z), v(wide, high, wide * 0.92), 14, 10, Paint::Stone);
    }
    s.add(&horned_skull(), Transform::from_xyz(-0.04, 0.42, 0.30).with_rotation(Quat::from_rotation_y(0.22) * Quat::from_rotation_x(-0.10)).with_scale(Vec3::splat(0.82)));
    fern(&mut s, &mut c, v(-0.52, 0.72, -0.35), 0.30, 8);
    s
}
/// Of a triceratops, about one tile wide, looking at the viewer.
fn horned_skull() -> Shape {
    let mut s = Shape::default();
    let bone = |n: Vec3| (Paint::Bone, lit(0.10, 1.0, n));
    // The shield.
    for is_back in [false, true] {
        s.sheet(40, 8, |u, t| {
            let a = PI * (if is_back { 1.0 - u } else { u } * 1.24 - 0.12);
            let r = 0.12 + (0.50 + 0.035 * (a * 12.0).cos()) * t;
            v(a.cos() * r, 0.22 + a.sin() * r * 0.95, -0.22 - 0.22 * t * t - if is_back { 0.045 } else { 0.0 })
        }, |u, t, _, n| if !is_back && (0.42..0.80).contains(&t) && ((0.18..0.40).contains(&u) || (0.60..0.82).contains(&u)) { (Paint::Hollow, 0.6) } else { bone(n) });
    }
    s.sheet(30, 20, |u, t| {
        let d = on_ball(u, t);
        let snout = d.z.max(0.0);
        v(d.x * 0.25 * (1.0 - 0.55 * snout), 0.16 + d.y * (0.24 - 0.10 * snout) - 0.10 * snout, d.z * 0.52)
    }, |_, _, _, n| bone(n));
    s.spike(v(0.0, 0.08, 0.48), v(0.0, -0.14, 0.60), 0.085, Paint::Horn, (0.2, 1.0));
    s.spike(v(0.0, 0.22, 0.36), v(0.0, 0.44, 0.44), 0.060, Paint::Horn, (0.2, 1.0));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.185, 0.24, 0.14), v(0.075, 0.075, 0.09), STILL, 8, Paint::Hollow, (0.0, 0.4));
        s.tube(&flow(&[(v(side * 0.15, 0.34, 0.02), 0.085), (v(side * 0.24, 0.56, 0.20), 0.062), (v(side * 0.27, 0.68, 0.50), 0.032), (v(side * 0.25, 0.70, 0.72), 0.0)], 5), 10, even, |_, t, _, n| (if t > 0.35 { Paint::Horn } else { Paint::Bone }, lit(0.1, 1.0, n)));
    }
    s
}
/// The car of an expedition, which will not go anywhere any more. It lies on its side, and something has bitten it.
fn wreck() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2150));
    let mut car = Shape::default();
    let stripes = |x: f32| if (x * 5.0).rem_euclid(2.0) < 1.0 { Paint::Canvas } else { Paint::Cactus };
    car.brick(v(0.0, 0.42, 0.0), v(0.86, 0.20, 0.40), 0.05, STILL, Paint::Canvas, (0.15, 0.95));
    car.brick(v(-0.52, 0.60, 0.0), v(0.34, 0.06, 0.38), 0.03, STILL, Paint::Cactus, (0.2, 1.0));
    for k in 0..8 {
        let x = -0.77 + 0.22 * k as f32;
        car.brick(v(x, 0.42, 0.405), v(0.10, 0.18, 0.006), 0.0, STILL, stripes(x), (0.3, 0.9));
        car.brick(v(x, 0.42, -0.405), v(0.10, 0.18, 0.006), 0.0, STILL, stripes(x), (0.3, 0.9));
    }
    for z in [-0.36, 0.36] {
        car.tube(&flow(&[(v(-0.14, 0.60, z), 0.026), (v(-0.02, 1.02, z), 0.026), (v(0.62, 1.04, z), 0.026), (v(0.80, 0.60, z), 0.026)], 4), 7, even, |_, _, _, n| (Paint::Iron, lit(0.2, 1.0, n)));
        car.ball(v(-0.88, 0.46, z * 0.75), v(0.05, 0.085, 0.085), STILL, 8, Paint::Facet, (0.4, 1.0));
        for x in [-0.55, 0.55] {
            let tyre: Vec<(Vec3, f32)> = (0..=18).map(|k| if k == 18 { 0.0 } else { k as f32 * TAU / 18.0 }).map(|a| (v(x + 0.19 * a.cos(), 0.24 + 0.19 * a.sin(), z * 1.12), 0.085)).collect();
            car.tube(&tyre, 9, |_, t| 1.0 + 0.05 * (t * 140.0).sin(), |_, _, _, n| (Paint::Rubber, lit(0.1, 1.0, n)));
            car.ball(v(x, 0.24, z * 1.12), v(0.12, 0.12, 0.06), STILL, 8, Paint::Chrome, (0.2, 1.0));
        }
    }
    for x in [0.05, 0.45] {
        car.brick(v(x, 0.68, 0.0), v(0.13, 0.07, 0.30), 0.03, STILL, Paint::Leather, (0.2, 1.0));
        car.brick(v(x + 0.14, 0.82, 0.0), v(0.035, 0.16, 0.30), 0.03, Quat::from_rotation_z(-0.2), Paint::Leather, (0.2, 1.0));
    }
    for k in 0..5 {
        // Where its teeth have been.
        car.ball(v(-0.70 + 0.10 * k as f32, 0.665, 0.14 * (k as f32 * 1.3).sin()), v(0.036, 0.012, 0.050), STILL, 6, Paint::Hollow, (0.0, 0.3));
    }
    s.add(&car, Transform::from_xyz(0.0, 0.48, 0.30).with_rotation(Quat::from_rotation_y(0.42) * Quat::from_rotation_x(-1.05)));
    for (x, z, size) in [(-0.62, -0.48, 0.30), (0.70, 0.42, 0.22), (0.20, -0.66, 0.26)] {
        boulder(&mut s, &mut c, v(x, size * 0.4, z), v(size, size * 0.9, size), 10, 7, Paint::Stone);
    }
    fern(&mut s, &mut c, v(-0.55, 0.05, 0.62), 0.30, 8);
    s
}
/// Columns of basalt that stand close together, over the given tiles.
fn columns(wide: f32, high: f32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2160 + wide as u32));
    let step = 0.27;
    for i in -8..=8 {
        for k in -7..=7 {
            let at = vec2(i as f32 * step * 0.87, k as f32 * step + if i % 2 == 0 { 0.0 } else { step / 2.0 });
            let out = (at / vec2(wide / 2.0 - 0.14, high / 2.0 - 0.14)).length();
            if out > 1.08 {
                continue;
            }
            let top = (1.55 * (1.0 - 0.72 * out * out) * c.range(0.72, 1.12)).max(0.18);
            let ring = |r: f32, y: f32| (0..6).map(|j| v(at.x, 0.0, at.y) + polar(j as f32 * TAU / 6.0, r, y)).collect::<Vec<_>>();
            let (low, up, lid) = (ring(0.150, -0.05), ring(0.148, top - 0.03), ring(0.120, top));
            for j in 0..6 {
                let next = (j + 1) % 6;
                let shade = 0.30 + 0.45 * (j as f32 * TAU / 6.0 + 0.5).sin().max(0.0);
                s.flat(&[low[next], low[j], up[j], up[next]], Paint::Slate, shade);
                s.flat(&[up[next], up[j], lid[j], lid[next]], Paint::Slate, shade + 0.25);
            }
            let cap: Vec<Vec3> = lid.iter().rev().copied().collect();
            s.flat(&cap, Paint::Slate, c.range(0.62, 0.92));
        }
    }
    s
}
/// What glows between them.
fn columns_light(wide: f32, high: f32) -> Shape {
    let mut s = Shape::default();
    for k in 0..14 {
        let a = k as f32 * TAU / 14.0;
        let at = v(a.cos() * (wide / 2.0 - 0.12), 0.03, a.sin() * (high / 2.0 - 0.12));
        s.ball(at, v(0.14, 0.035, 0.12), STILL, 6, Paint::Mould, (0.6, 1.0));
    }
    s
}

/// Three tiles wide: branches, moss, and what everybody wants to have.
fn nest() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2170));
    s.sheet(52, 8, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        // Up over the rim and down into the bowl.
        let r = 1.42 - 1.42 * t;
        polar(a, r, 0.42 * (1.0 - ((r - 1.05) / 0.42).powi(2)).max(0.0) + if r < 1.05 { 0.14 * (r / 1.05).min(1.0) } else { 0.0 } + 0.02)
    }, |u, t, _, n| (if (u * 40.0 + t * 9.0).sin() > 0.2 { Paint::Straw } else { Paint::Dead }, lit(0.05, 0.75, n)));
    for k in 0..190 {
        let a = k as f32 * 2.399;
        let r = 1.05 + c.range(-0.28, 0.30);
        let y = 0.44 * (1.0 - ((r - 1.05) / 0.44).powi(2)).max(0.05);
        let along = polar(a + PI / 2.0, 1.0, 0.0) * c.range(0.20, 0.42) + polar(a, c.range(-0.12, 0.14), c.range(-0.05, 0.12));
        let middle = polar(a, r, y + c.range(-0.02, 0.06));
        s.rod(middle - along, middle + along, (c.range(0.020, 0.040), 0.012), 6, [Paint::Bark, Paint::Dead, Paint::Straw, Paint::Timber][k % 4], (0.1, 0.95));
    }
    for k in 0..9 {
        let a = k as f32 * TAU / 9.0 + 0.2;
        if k % 3 == 0 {
            fern(&mut s, &mut c, polar(a, 1.30, 0.03), 0.26, 6);
        } else {
            foliage(&mut s, &mut c, polar(a, 0.86, 0.30), v(0.22, 0.08, 0.22), 26, 0.10, Paint::Moss);
        }
    }
    // Eggs, one of which is about to hatch.
    for (k, (x, z, lean)) in [(-0.40, 0.18, 0.35), (0.36, 0.26, -0.30), (0.0, -0.36, 0.05), (-0.46, -0.36, 0.25), (0.48, -0.34, -0.25)].into_iter().enumerate() {
        let turn = Quat::from_rotation_z(lean) * Quat::from_rotation_x(0.16);
        egg(&mut s, v(x, 0.20, z), turn, k);
    }
    hatchling(&mut s, v(0.0, 0.18, 0.30));
    s
}
fn egg(s: &mut Shape, at: Vec3, turn: Quat, k: usize) {
    let mut e = Shape::default();
    e.sheet(32, 22, |u, t| {
        let d = on_ball(u, t);
        d * v(0.225, 0.315, 0.225) * v(1.0 - 0.16 * d.y, 1.0, 1.0 - 0.16 * d.y) + Vec3::Y * 0.27
    }, |_, _, p, n| {
        let q = p * 21.0 + Vec3::splat(k as f32 * 3.7);
        let is_spot = (q.x + (q.y * 0.7).sin()).sin() * (q.y * 1.1 + q.z.cos()).sin() * (q.z + 0.4 * q.x.sin()).cos() > 0.34;
        if is_spot { ([Paint::Spitter, Paint::Mesa, Paint::Violet][k % 3], lit(0.25, 0.85, n)) } else { (Paint::Eggshell, lit(0.15, 1.0, n)) }
    });
    s.add(&e, Transform::from_translation(at).with_rotation(turn));
}
/// Looks out of half an egg.
fn hatchling(s: &mut Shape, at: Vec3) {
    s.sheet(28, 7, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let r = 0.225 * (1.0 - (1.0 - t).powi(3)).max(0.0).sqrt();
        at + polar(a, r, 0.27 * t + if t >= 1.0 { 0.045 * (a * 7.0).sin() } else { 0.0 })
    }, |_, _, _, n| (Paint::Eggshell, lit(0.15, 1.0, n)));
    let skin = |n: Vec3| (Paint::LeafBright, lit(0.15, 0.95, n));
    s.tube(&flow(&[(at + v(0.0, 0.05, 0.0), 0.14), (at + v(0.0, 0.26, 0.01), 0.105), (at + v(0.0, 0.38, 0.04), 0.075), (at + v(0.0, 0.42, 0.05), 0.0)], 4), 14, even, |_, _, _, n| skin(n));
    s.sheet(22, 14, |u, t| at + v(0.0, 0.46, 0.09) + on_ball(u, t) * v(0.125, 0.105, 0.145), |_, _, _, n| skin(n));
    s.ball(at + v(0.0, 0.42, 0.20), v(0.075, 0.050, 0.070), STILL, 8, Paint::Gullet, (0.4, 1.0));
    for side in [-1.0, 1.0] {
        s.ball(at + v(side * 0.080, 0.495, 0.175), v(0.042, 0.046, 0.034), STILL, 8, Paint::Snow, (0.7, 1.0));
        s.ball(at + v(side * 0.084, 0.497, 0.203), v(0.024, 0.030, 0.014), STILL, 6, Paint::Hollow, (0.0, 0.2));
    }
    // A piece of the shell is still on its head.
    s.ball(at + v(0.01, 0.555, 0.06), v(0.095, 0.045, 0.095), Quat::from_rotation_z(-0.15), 9, Paint::Eggshell, (0.3, 1.0));
}

/// The tree that falls over the ravine: flat on top once it lies there, `long` away from the origin, along −z.
fn fallen(long: f32, wide: f32) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2180));
    let half = wide / 2.0;
    s.sheet(60, 22, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let z = 0.25 - (long + 0.55) * t + if t >= 1.0 { 0.18 * (a * 7.0).sin() } else { 0.0 };
        let (sin, cos) = a.sin_cos();
        let y = if sin > 0.0 { 0.05 * sin.powf(0.5) } else { half * 0.85 * sin * (1.0 + 0.05 * (a * 9.0).sin()) };
        v(cos.signum() * cos.abs().powf(if sin > 0.0 { 0.75 } else { 1.0 }) * half * (1.0 + 0.02 * (t * 23.0).sin()), y, z)
    }, |u, t, p, n| {
        let groove = ((u * 70.0 + (t * 9.0).sin()).sin() > 0.4) as u8 as f32;
        (if n.y > 0.5 && (p.x * 3.1 + p.z * 2.3).sin() > 0.45 { Paint::Moss } else { Paint::Bark }, (lit(0.12, 0.95, n) - 0.16 * groove).clamp(0.0, 1.0))
    });
    for (z, back) in [(0.25, true), (-long - 0.30, false)] {
        // Both ends are closed.
        let ring: Vec<Vec3> = (0..24).map(|k| if back { k } else { 23 - k }).map(|k| k as f32 * TAU / 24.0).map(|a| v(a.cos() * half * 0.98, if a.sin() > 0.0 { 0.03 } else { half * 0.83 * a.sin() }, z)).collect();
        s.flat(&ring, Paint::Rings, 0.7);
    }
    // What is left of its crown, which ends up below the edge on the other side.
    for k in 0..9 {
        let a = PI + PI * (k as f32 + 0.5) / 9.0;
        foliage(&mut s, &mut c, v(a.cos() * half * 0.8, a.sin() * half * 0.7 - 0.25, -long - 0.45), v(0.55, 0.42, 0.40), 130, 0.24, if k % 3 == 0 { Paint::LeafBright } else { Paint::LeafDeep });
    }
    for k in 0..7 {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let z = -0.2 - long * k as f32 / 7.0;
        fern(&mut s, &mut c, v(side * half * 0.98, -0.12, z), 0.24, 6);
    }
    s
}

// --- What is around ------------------------------------------------------------------------------

/// Tall, with roots like walls and leaves far above. For behind the board.
fn jungle_tree(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2190 + look as u32));
    let high = [3.4, 4.3, 2.8][look];
    let lean = [0.3, -0.25, 0.1][look];
    let path: Vec<(Vec3, f32)> = (0..=12).map(|k| k as f32 / 12.0).map(|t| (v(lean * t * t, high * t, 0.0), 0.30 - 0.15 * t)).collect();
    s.tube(&path, 18, |a, t| 1.0 + (1.0 - t).powi(6) * 1.1 * (a * 2.5).cos().abs().powi(3), |u, t, _, n| (if n.y > 0.35 { Paint::Moss } else { Paint::Bark }, (lit(0.05, 0.85, n) - 0.15 * ((u * 40.0 + t * 7.0).sin() > 0.4) as u8 as f32).clamp(0.0, 1.0)));
    let top = path[12].0;
    for k in 0..6 {
        let a = k as f32 * 2.4;
        let to = top + polar(a, 0.35 + 0.16 * k as f32, 0.10 + 0.12 * (k % 3) as f32);
        s.rod(top - Vec3::Y * 0.5, to, (0.09, 0.04), 7, Paint::Bark, (0.1, 0.8));
        foliage(&mut s, &mut c, to + Vec3::Y * 0.12, v(0.72, 0.34, 0.66), 150, 0.24, if k % 3 == 0 { Paint::LeafBright } else { Paint::LeafDeep });
    }
    for k in 0..5 {
        // Lianas.
        let from = top + polar(k as f32 * 1.7 + 0.5, 0.75, 0.05);
        let long = c.range(1.0, 2.2);
        s.tube(&[(from, 0.016), (from - v(0.04, long * 0.5, 0.0), 0.016), (from - v(-0.02, long, 0.0), 0.0)], 5, even, |_, _, _, n| (Paint::Ivy, lit(0.2, 1.0, n)));
    }
    s
}
/// A tree fern, such as there were when there was nothing else.
fn tree_fern(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2200 + look as u32));
    let high = 0.85 + 0.45 * look as f32;
    s.tube(&[(v(0.0, 0.0, 0.0), 0.13), (v(0.02, high * 0.5, 0.0), 0.085), (v(0.0, high, 0.0), 0.095)], 11, |a, t| 1.0 + 0.14 * (a * 5.0 + t * 40.0).sin(), |_, _, _, n| (Paint::Bark, lit(0.05, 0.85, n)));
    fern(&mut s, &mut c, v(0.0, high - 0.05, 0.0), 0.92, 15);
    s
}

const MOTHER: Hide = Hide { back: Paint::Sauropod, belly: Paint::Gullet, stripes: 0.9, dark: 0.22 };

/// The one whose nest it is: its body with four legs like trees, looking to the right.
fn mother() -> Shape {
    let mut s = Shape::default();
    let path = [
        (v(-7.4, 0.50, 0.6), 0.0), (v(-5.8, 0.75, 0.35), 0.20), (v(-4.0, 1.75, 0.1), 0.50), (v(-2.6, 2.70, 0.0), 0.98), (v(-1.2, 3.10, 0.0), 1.50),
        (v(0.3, 3.30, 0.0), 1.72), (v(1.7, 3.70, 0.0), 1.36), (v(2.5, 4.30, 0.0), 0.92), (v(2.9, 4.90, 0.0), 0.66), (v(3.0, 5.15, 0.0), 0.0),
    ];
    s.tube(&flow(&path, 11), 72, |a, _| 1.0 + 0.04 * (a * 2.0).cos(), |u, t, p, n| MOTHER.at((u, t), v(p.z, p.y, p.x), n, (46.0, 74.0)));
    for (x, z, high) in [(-1.6, 0.85, 2.7), (-1.4, -0.85, 2.7), (1.35, 0.85, 3.1), (1.15, -0.85, 3.1)] {
        let leg = [(v(x, high + 0.3, z * 0.8), 0.0), (v(x, high, z * 0.85), 0.62), (v(x + 0.06, high * 0.55, z), 0.46), (v(x, high * 0.2, z), 0.40), (v(x, 0.05, z), 0.50), (v(x, -0.05, z), 0.0)];
        s.tube(&flow(&leg, 8), 32, even, |u, t, p, n| MOTHER.at((u, t), v(p.z, p.y, p.x), n, (24.0, 30.0)));
        for k in 0..4 {
            s.ball(v(x + 0.42, 0.12, z - 0.27 + 0.18 * k as f32), v(0.10, 0.12, 0.085), STILL, 7, Paint::Horn, (0.2, 1.0));
        }
    }
    s
}
/// From where it leaves her body, at the origin, down over the trees to her nest, with her head on it.
fn mothers_neck() -> Shape {
    let mut s = Shape::default();
    let path = [
        (v(-0.45, -0.85, 0.0), 0.0), (v(-0.30, -0.60, 0.0), 0.72), (v(0.20, -0.05, 0.10), 0.62), (v(1.20, 0.55, 0.45), 0.49), (v(2.50, 0.35, 0.95), 0.40),
        (v(3.70, -0.65, 1.45), 0.33), (v(4.70, -1.75, 1.85), 0.29), (v(5.30, -2.35, 2.10), 0.26), (v(5.45, -2.45, 2.18), 0.0),
    ];
    s.tube(&flow(&path, 10), 44, even, |u, t, p, n| MOTHER.at((u, t), v(p.z, p.y, p.x), n, (30.0, 70.0)));
    // Her head, with a dome over the nose, looks at whoever is there.
    let mut head = Shape::default();
    head.sheet(48, 30, |u, t| {
        let d = on_ball(u, t);
        let snout = d.z.max(0.0);
        v(d.x * 0.33 * (1.0 - 0.18 * snout), d.y * (0.31 - 0.08 * snout) + 0.16 * swell(d.z, 0.05, 0.45) * d.y.max(0.0), d.z * 0.62)
    }, |u, t, p, n| MOTHER.at((u, t), p, n, (22.0, 16.0)));
    head.tube(&[(v(-0.24, -0.12, 0.18), 0.0), (v(-0.20, -0.13, 0.42), 0.016), (v(0.0, -0.12, 0.61), 0.018), (v(0.20, -0.13, 0.42), 0.016), (v(0.24, -0.12, 0.18), 0.0)], 6, even, |_, _, _, _| (Paint::Hollow, 0.4));
    for side in [-1.0, 1.0] {
        head.ball(v(side * 0.27, 0.12, 0.14), v(0.070, 0.090, 0.090), STILL, 9, Paint::Snow, (0.6, 1.0));
        head.ball(v(side * 0.315, 0.130, 0.165), v(0.034, 0.062, 0.058), STILL, 7, Paint::Hollow, (0.0, 0.2));
        head.tube(&[(v(side * 0.25, 0.21, 0.00), 0.02), (v(side * 0.31, 0.225, 0.14), 0.046), (v(side * 0.25, 0.19, 0.28), 0.0)], 7, even, |_, _, _, n| (Paint::Sauropod, lit(0.0, 0.6, n)));
        head.ball(v(side * 0.09, 0.27, 0.24), v(0.035, 0.025, 0.045), STILL, 6, Paint::Hollow, (0.0, 0.3));
    }
    s.add(&head, Transform::from_xyz(5.55, -2.45, 2.30).with_rotation(Quat::from_rotation_y(0.55) * Quat::from_rotation_x(0.10)).with_scale(Vec3::splat(1.75)));
    s
}
fn swell(t: f32, middle: f32, wide: f32) -> f32 {
    (1.0 - ((t - middle) / wide).powi(2)).max(0.0)
}

/// A tent, a fire, and a flag: where the expedition has been.
fn camp() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2210));
    for (x, z, turn, paint) in [(-1.0, -0.7, 0.35, Paint::Canvas), (1.1, -0.9, -0.30, Paint::Cactus)] {
        let mut tent = Shape::default();
        let (a, b, top) = (v(-0.62, 0.0, 0.78), v(0.62, 0.0, 0.78), v(0.0, 0.95, 0.70));
        let (d, e, back) = (v(-0.62, 0.0, -0.78), v(0.62, 0.0, -0.78), v(0.0, 0.95, -0.70));
        tent.flat(&[d, a, top, back], paint, 0.92);
        tent.flat(&[b, e, back, top], paint, 0.70);
        tent.flat(&[e, d, back], paint, 0.5);
        // Its front is half open.
        tent.flat(&[a, v(-0.18, 0.0, 0.80), top], paint, 0.85);
        tent.flat(&[v(0.30, 0.0, 0.80), b, top], paint, 0.80);
        tent.flat(&[v(-0.18, 0.0, 0.60), v(0.30, 0.0, 0.60), top - Vec3::Z * 0.06], Paint::Hollow, 0.4);
        tent.rod(v(0.0, 0.95, 0.86), v(0.0, 0.95, -0.86), (0.022, 0.022), 6, Paint::Timber, (0.2, 1.0));
        s.add(&tent, Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(turn)));
    }
    for k in 0..8 {
        boulder(&mut s, &mut c, polar(k as f32 * TAU / 8.0, 0.27, 0.05) + v(0.0, 0.0, 0.75), Vec3::splat(0.075), 8, 5, Paint::Stone);
    }
    for k in 0..4 {
        s.rod(polar(k as f32 * 1.6, 0.20, 0.03) + v(0.0, 0.0, 0.75), v(0.0, 0.22, 0.75), (0.035, 0.028), 6, Paint::Coal, (0.1, 0.8));
    }
    s.rod(v(2.05, 0.0, 0.1), v(2.05, 1.75, 0.1), (0.032, 0.024), 7, Paint::Timber, (0.2, 1.0));
    s.sheet(10, 4, |u, t| v(2.07 + 0.72 * u, 1.36 + 0.36 * t - 0.05 * u, 0.1 + 0.06 * (u * 7.0).sin()), |u, _, _, _| (Paint::Carrot, 0.6 + 0.3 * (u * 7.0).cos()));
    s.sheet(10, 4, |u, t| v(2.07 + 0.72 * (1.0 - u), 1.36 + 0.36 * t - 0.05 * (1.0 - u), 0.098 + 0.06 * ((1.0 - u) * 7.0).sin()), |_, _, _, _| (Paint::Carrot, 0.4));
    s
}

/// The ribs and the spine of something as long as a train, half in the ground.
fn ribs(count: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2220));
    let long = count as f32 * 0.52;
    let bone = |n: Vec3| (Paint::Bone, lit(0.05, 1.0, n));
    let spine = |t: f32| v(-long / 2.0 + long * t, 1.55 * (t * PI).sin().max(0.0).powf(0.6) + 0.10, 0.0);
    for k in 0..=count {
        let t = k as f32 / count as f32;
        let at = spine(t);
        s.ball(at, v(0.17, 0.15, 0.17), STILL, 8, Paint::Bone, (0.1, 1.0));
        s.spike(at, at + v(-0.06, 0.36, 0.0), 0.07, Paint::Bone, (0.2, 1.0));
        if (1..count).contains(&k) {
            let r = 0.95 * (t * PI).sin().max(0.0).powf(0.7);
            for side in [-1.0, 1.0] {
                if k % 5 == 3 && side > 0.0 {
                    continue; // broken off
                }
                s.tube(&flow(&[(at, 0.060), (at + v(0.0, -0.10, side * r * 0.75), 0.075), (v(at.x, at.y * 0.50, side * r * 1.05), 0.062), (v(at.x + 0.05, 0.0, side * r * 0.72), 0.040), (v(at.x + 0.05, -0.05, side * r * 0.70), 0.0)], 5), 9, even, |_, _, _, n| bone(n));
            }
        }
    }
    for k in 0..12 {
        let size = c.range(0.10, 0.26);
        let at = v(c.range(-long / 2.0, long / 2.0), size * 0.2, c.range(-1.2, 1.2));
        boulder(&mut s, &mut c, at, Vec3::splat(size), 9, 6, if k % 2 == 0 { Paint::Mesa } else { Paint::Sandstone });
    }
    s
}
/// Its skull, as large as two tiles.
fn great_skull() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2230));
    s.add(&horned_skull(), Transform::from_xyz(0.0, 0.42, 0.0).with_scale(Vec3::splat(2.3)));
    for k in 0..9 {
        let size = c.range(0.16, 0.38);
        boulder(&mut s, &mut c, polar(k as f32 * TAU / 9.0, 1.15, size * 0.2), v(size, size * 0.8, size), 10, 7, Paint::Mesa);
    }
    s
}
/// A tower of layered rock, as wind and water leave it.
fn butte(look: usize) -> Shape {
    let c = &mut Chance::new(2240 + look as u32);
    let (a, b) = (c.range(0.0, TAU), c.range(0.0, TAU));
    let high = [3.6, 2.6, 4.4][look];
    let mut s = Shape::default();
    s.sheet(64, 40, |u, t| {
        let angle = if u >= 1.0 { 0.0 } else { u * TAU };
        let layer = (t * 9.0).fract();
        let rough = 0.10 * (angle * 3.0 + a).sin() + 0.06 * (angle * 7.0 + b).sin() + 0.03 * (angle * 17.0).sin();
        let r = if t >= 0.96 { (1.0 - t) / 0.04 * 0.72 } else { 1.05 - 0.30 * t + 0.07 * (layer - 0.5).abs() + rough };
        polar(angle, r, high * t.min(0.96) / 0.96 + 0.05 * rough)
    }, |_, t, _, n| (if ((t * 9.0) as i32 + look as i32) % 3 == 0 { Paint::Sandstone } else { Paint::Mesa }, lit(0.08, 0.92, n)));
    let mut leaves = Chance::new(2250);
    for k in 0..4 {
        fern(&mut s, &mut leaves, polar(k as f32 * 1.7, 0.45, high - 0.03), 0.32, 7);
    }
    s
}

/// One that is as large as four tiles.
fn small_butte() -> Shape {
    let mut s = Shape::default();
    s.add(&butte(1), Transform::from_scale(v(0.86, 0.62, 0.86)));
    s
}

/// The mountain itself, with its foot around the origin.
fn volcano() -> Shape {
    let mut s = Shape::default();
    s.sheet(120, 60, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        slope(a, t)
    }, |u, t, _, n| {
        (if t > 0.90 { Paint::Coal } else if (u * TAU * 9.0 + 0.7 * (u * TAU * 2.0).sin()).cos().abs() < 0.35 { Paint::Coal } else { Paint::Slate }, (lit(0.0, 0.95, n) - 0.10 * ((u * 130.0 + t * 20.0).sin() > 0.3) as u8 as f32).clamp(0.0, 1.0))
    });
    s
}
/// How high it is.
const TOP: f32 = 3.3;
/// `t` goes from its foot over the edge of the crater and down into it.
fn slope(a: f32, t: f32) -> Vec3 {
    const EDGE: f32 = 0.86;
    let ridge = (a * 9.0 + 0.7 * (a * 2.0).sin()).cos().abs().powf(0.6) * 0.42 + 0.16 * (a * 23.0).sin();
    if t < EDGE {
        let share = t / EDGE;
        let r = 1.35 + 3.9 * (1.0 - share).powf(1.7) + ridge * (1.0 - share * 0.75) * (share * 6.0).min(1.0);
        return polar(a, r, TOP * share + 0.25 * (a * 3.0 + 1.0).sin() * share);
    }
    let share = (t - EDGE) / (1.0 - EDGE);
    polar(a, 1.35 * (1.0 - share) + 0.05, TOP - 1.1 * share * share + 0.25 * (a * 3.0 + 1.0).sin() * (1.0 - share))
}
/// What runs down its side to the viewer, and what is in its crater.
fn magma() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, TOP - 0.55, 0.0), v(1.12, 0.22, 1.12), STILL, 12, Paint::Mould, (0.7, 1.0));
    for (middle, wide, end) in [(1.30, 0.050, 0.06), (1.72, 0.036, 0.30), (2.12, 0.028, 0.46), (0.86, 0.030, 0.40)] {
        s.sheet(6, 40, |u, t| {
            // From the foot up, winding between the ridges.
            let up = end + (0.86 - end) * t;
            let a = middle + 0.10 * (up * 9.0 + middle * 7.0).sin() * (1.0 - up) + (u - 0.5) * wide * (3.0 - 1.6 * up) * (1.0 + 0.4 * (up * 23.0).sin());
            slope(a, up) + v(a.cos(), 0.9, a.sin()) * 0.10 * (u * PI).sin().max(0.35)
        }, |u, _, _, _| (Paint::Mould, 0.55 + 0.45 * (u * PI).sin()));
    }
    s
}

/// With wings four tiles wide, and its beak ahead along +z: its body, and one of its wings.
fn pterosaur() -> Shape {
    let mut s = Shape::default();
    let hide = |n: Vec3| if n.y < -0.3 { (Paint::Gullet, lit(0.3, 1.0, n)) } else { (Paint::Mesa, lit(0.1, 0.9, n)) };
    s.tube(&flow(&[(v(0.0, 0.0, -0.62), 0.0), (v(0.0, 0.0, -0.40), 0.10), (v(0.0, 0.0, 0.0), 0.20), (v(0.0, 0.03, 0.35), 0.13), (v(0.0, 0.12, 0.66), 0.075), (v(0.0, 0.16, 0.80), 0.0)], 5), 16, even, |_, _, _, n| hide(n));
    s.ball(v(0.0, 0.18, 0.80), v(0.105, 0.115, 0.17), STILL, 10, Paint::Mesa, (0.1, 0.9));
    s.spike(v(0.0, 0.17, 0.85), v(0.0, 0.10, 1.55), 0.085, Paint::Horn, (0.2, 1.0));
    s.spike(v(0.0, 0.24, 0.78), v(0.0, 0.52, 0.28), 0.080, Paint::Crimson, (0.2, 1.0));
    for side in [-1.0, 1.0] {
        s.ball(v(side * 0.085, 0.215, 0.87), Vec3::splat(0.026), STILL, 6, Paint::Amber, (0.6, 1.0));
        s.tube(&[(v(side * 0.10, -0.05, -0.35), 0.045), (v(side * 0.16, -0.10, -0.75), 0.022), (v(side * 0.16, -0.08, -0.90), 0.0)], 6, even, |_, _, _, n| hide(n));
    }
    s
}
fn sail(side: f32) -> Shape {
    let mut s = Shape::default();
    let front = |t: f32| v(side * 2.05 * t, 0.10 * (t * PI).sin(), 0.22 + 0.30 * (t * 2.6).sin() * (1.0 - t) - 0.75 * t * t);
    for is_below in [false, true] {
        s.sheet(18, 5, |u, t| {
            let u = if is_below == (side > 0.0) { u } else { 1.0 - u };
            let deep = 0.72 * (1.0 - u).powf(0.8) + 0.02;
            front(u) - v(0.0, 0.05 * (t * PI).sin() + if is_below { 0.012 } else { 0.0 }, deep * t)
        }, |u, t, _, _| (Paint::Membrane, if is_below { 0.35 } else { 0.55 } + 0.3 * t + 0.10 * (u * 40.0).sin()));
    }
    let arm: Vec<(Vec3, f32)> = (0..=12).map(|k| k as f32 / 12.0).map(|t| (front(t), 0.055 * (1.0 - t) + 0.012)).collect();
    s.tube(&arm, 7, even, |_, _, _, n| (Paint::Mesa, lit(0.1, 1.0, n)));
    s
}
/// Circles over its place, so many tiles away from it.
fn flying(radius: f32, speed: f32) -> RawModel {
    let mut model = painted(pterosaur()).moving(Motion::Circle { radius, speed });
    for side in [-1.0, 1.0] {
        model = model.and(sail(side).finish(), Skin::Painted, Transform::from_xyz(side * 0.10, 0.06, 0.05), Some(Motion::Beat(side)));
    }
    model
}

// --- What only this level has for the players ----------------------------------------------------

/// What everybody wears who looks for lost worlds. Made for a head like those of [`super::foes`].
pub fn pith() -> Shape {
    let mut s = Shape::default();
    for under in [false, true] {
        s.sheet(36, 5, |u, t| {
            let u = if under { 1.0 - u } else { u };
            let a = if u >= 1.0 || u <= 0.0 { 0.0 } else { u * TAU };
            polar(a, 0.155 + (0.120 + 0.030 * a.sin().abs()) * t, 0.225 - 0.060 * t * t - if under { 0.010 } else { 0.0 })
        }, |_, _, _, n| (Paint::Canvas, if under { lit(0.0, 0.5, n) } else { lit(0.2, 1.0, n) }));
    }
    s.sheet(30, 12, |u, t| {
        let a = if u >= 1.0 { 0.0 } else { u * TAU };
        let r = 0.178 * if t >= 1.0 { 0.0 } else { (1.0 - t.powf(2.6)).sqrt() };
        polar(a, r * (1.0 + 0.012 * (a * 6.0).cos()), 0.215 + 0.200 * t)
    }, |_, t, _, n| (if (0.05..0.24).contains(&t) { Paint::Leather } else { Paint::Canvas }, lit(0.15, 1.0, n)));
    s.ball(v(0.0, 0.418, 0.0), v(0.026, 0.016, 0.026), STILL, 6, Paint::Brass, (0.3, 1.0));
    s
}
/// Held by one of its arms, which points down like the barrel of a gun.
pub fn boomerang() -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=26).map(|k| k as f32 / 26.0).map(|t| {
        // Two arms with a round corner.
        let bend = (t - 0.5) * 2.0;
        let along = 0.055 - 0.36 * (bend * bend + 0.05).sqrt();
        (v(0.0, along, 0.23 * bend + 0.05), 0.058 * (1.0 - bend.powi(8)).max(0.0).sqrt().max(0.1))
    }).collect();
    s.tube(&path, 14, |a, _| (a.cos().powi(2) * 0.16 + a.sin().powi(2)).sqrt(), |_, t, _, n| {
        let band = (t * 13.0) as i32;
        let paint = match band { 1 | 11 => Paint::Crimson, 3 | 9 => Paint::Canvas, 6 => Paint::Spitter, _ => Paint::Timber };
        (paint, lit(0.25, 1.0, v(n.x, n.y, n.z).abs().max(n)))
    });
    s
}

// --- The stages ----------------------------------------------------------------------------------

/// Where the river runs, in the first stage and in the second one.
const RAVINE: f32 = 23.0;
const RIVERS: [f32; 2] = [14.0, 30.0];

fn jungle_height(p: Vec2) -> f32 {
    let bump = super::land::bumps(p * 0.55);
    if (p.x - RAVINE).abs() < 1.05 + 0.16 * bump && p.y < 18.0 {
        return -2.2;
    }
    let side = (-p.x - 0.5).max(p.x - 27.0).max(0.0);
    let back = (p.y - 17.5).max(0.0);
    0.10 * bump.abs() + 0.10 * side.min(5.0) + 0.10 * back.min(4.0) + 0.05 * (-p.y - 1.0).max(0.0)
}
fn down_the_ravine(p: Vec2) -> bool {
    (p.x - RAVINE).abs() < 2.0
}

/// Morning in the jungle.
pub fn clearing() -> Draft {
    let air = Air {
        sun: Vec3::new(-6.5, 8.5, 4.5),
        sunlight: rgb(1.0, 0.88, 0.62),
        lux: 1050.0,
        above: rgb(0.34, 0.58, 0.72),
        around: rgb(0.52, 0.68, 0.46),
        below: rgb(0.10, 0.15, 0.06),
        strength: 88.0,
        smoke: rgb(0.40, 0.46, 0.38),
        exposure: 1.03,
        saturation: 1.10,
        vignette: 0.50,
    };
    let mut around = scenery((0..3).map(hedge).collect());
    around.gap = 0.16;
    around.fullness = 0.78;
    around.props = vec![
        prop(tree_fern(0), 1.5, 0.75, 1.5),
        prop(tree_fern(1), 1.9, 0.75, 1.2),
        prop(jungle_tree(0), 3.8, 0.8, 0.8),
        prop(jungle_tree(2), 3.2, 0.8, 0.7),
        prop(undergrowth(3), 0.35, 0.35, 2.6),
        prop(undergrowth(1), 0.30, 0.35, 1.4),
        prop(pebbles(Paint::Stone, 1), 0.12, 0.35, 0.8),
    ];
    let she = painted(mother())
        .and(mothers_neck().finish(), Skin::Painted, Transform::from_xyz(2.75, 4.65, 0.0), Some(Motion::Bob(0.30)))
        .shining(v(1.5, 6.5, 6.0), rgb(1.0, 0.92, 0.74), 60_000.0, 11.0);
    let fall = || painted(cliff()).and(waterfall().finish(), Skin::Painted, HERE, None);
    around.pieces = vec![
        // She stands behind the clearing, and comes as close as she can.
        Placed { size: 0.80, ..placed(she, vec2(2.7, 19.5), 6.0) },
        Placed { opens: Some(Rect::new(20.5, 16.6, 25.5, 19.5)), size: 0.85, ..placed(fall(), vec2(RAVINE - 0.5, 19.2), 2.2) },
        placed(painted(camp()).shining(v(0.0, 0.5, 0.9), rgb(1.0, 0.5, 0.2), 9_000.0, 4.0), vec2(27.2, 3.4), 2.2),
        placed(painted(jungle_tree(1)), vec2(-2.4, 16.6), 1.0),
        placed(painted(jungle_tree(1)), vec2(28.6, 13.6), 1.0),
        Placed { turn: 0.5, ..placed(painted(wreck()), vec2(27.4, 0.2), 1.4) },
        Placed { size: 0.65, ..placed(flying(2.4, 0.10).raised(3.4), vec2(27.4, 9.6), 0.0) },
        Placed { size: 0.6, ..placed(flying(2.2, -0.12).raised(3.2), vec2(-2.6, 8.0), 0.0) },
    ];
    around.land = Some(Land {
        beyond: Some(jungle_height),
        level: -1.55,
        depth: 2.2,
        bank: 0.42,
        flows: Some(down_the_ravine),
        decks: vec![],
        rocks: vec![((2, 2), painted(giant())), ((2, 2), painted(fossil())), ((3, 3), painted(nest()))],
        bridge: Some(painted(footbridge())),
        gate: Some(Gate { model: painted(fallen(2.1, 2.94)).raised(0.02), at: vec2(23.62, 8.0), turn: PI / 2.0, lifted: 1.40, covers: Rect::new(22.0, 7.0, 24.0, 10.0) }),
        speed: 0.0,
    });
    around.drop = 0.1;
    Theme {
        blocks: [0, 1, 2].map(|i| painted(stuff(i))),
        barriers: bulwarks::mossy_fossil(),
        hammered: painted(chest()),
        facing: Facing::Viewer,
        rubble: [rubble(&[3, 4], 0.3), rubble(&[1, 2], 0.9), rubble(&[3, 16], 0.4), rubble(&[13, 4], 0.3), rubble(&[8, 5], 0.8)],
        floor: dry(1, rgb(0.86, 0.94, 0.74)),
        ground: river(),
        sky: day(&air),
        air,
        drift: Drift::Leaves,
        critters: None,
        scenery: Some(around),
    }
}
fn river() -> Ground<usize> {
    Ground { texture: None, tint: rgb(0.010, 0.060, 0.058), shine: 0.5, params: Vec4::new(0.0, 0.030, 0.085, 0.080), look: Vec4::new(4.0, 0.25, 0.0, 0.0) }
}

/// How high the country behind the canyon is.
const PLATEAU: f32 = 1.75;
/// A tile of the wall below it, seen from along −z.
fn cliffside(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2260 + look as u32));
    for row in 0..6 {
        let y = 0.16 + 0.30 * row as f32;
        for k in 0..2 {
            let x = -0.25 + 0.5 * k as f32 + if row % 2 == 0 { 0.0 } else { 0.22 } + c.range(-0.08, 0.08);
            let deep = 0.42 - 0.045 * row as f32 + c.range(-0.08, 0.10);
            let paint = [Paint::Mesa, Paint::Mesa, Paint::Sandstone, Paint::Mesa, Paint::Rust, Paint::Sandstone][(row + look / 2) % 6];
            let radii = v(c.range(0.34, 0.44), c.range(0.19, 0.25), deep);
            boulder(&mut s, &mut c, v(x, y, 0.16), radii, 13, 7, paint);
        }
    }
    // Something grows wherever there is room for it.
    let ledge = v(c.range(-0.2, 0.2), 0.55 + 0.32 * look as f32, -0.16);
    fern(&mut s, &mut c, ledge, 0.24, 6);
    if look % 2 == 0 {
        for k in 0..3 {
            let x = -0.3 + 0.25 * k as f32;
            let long = c.range(0.5, 1.1);
            for j in 0..9 {
                let at = v(x + 0.04 * (j as f32 * 1.7).sin(), 1.72 - long * j as f32 / 9.0, -0.12 - 0.05 * (j as f32 * 0.5).sin());
                s.leaf(at, v(0.05 * (j as f32 * 2.3).sin(), -0.10, -0.06), 0.09, v(0.0, 0.5, -1.0), Paint::LeafBright, (0.25, 1.0));
            }
        }
    }
    s
}

fn canyon_height(p: Vec2) -> f32 {
    let bump = super::land::bumps(p * 0.7);
    if RIVERS.iter().any(|x| (p.x - x).abs() < 1.05 + 0.14 * bump) && p.y < 12.4 {
        return -1.0;
    }
    // High above behind the wall, and lower in front.
    let front = (-p.y - 1.4 - 0.3 * bump).max(0.0);
    let steps = |x: f32| x.floor() + ((x.fract() - 0.55) / 0.45).clamp(0.0, 1.0);
    0.06 * bump.abs() + PLATEAU * ((p.y - 11.3) / 0.4).clamp(0.0, 1.0) + 0.35 * steps((front * 0.5).min(2.0))
}
fn down_the_canyon(p: Vec2) -> bool {
    RIVERS.iter().any(|x| (p.x - x).abs() < 2.0)
}
/// Noon in the canyon, and no time to look at it.
fn canyon() -> Draft {
    let air = Air {
        sun: Vec3::new(-7.0, 7.5, 5.0),
        sunlight: rgb(1.0, 0.76, 0.46),
        lux: 1150.0,
        above: rgb(0.42, 0.56, 0.78),
        around: rgb(0.78, 0.52, 0.36),
        below: rgb(0.24, 0.12, 0.06),
        strength: 82.0,
        smoke: rgb(0.52, 0.40, 0.30),
        exposure: 1.02,
        saturation: 1.08,
        vignette: 0.55,
    };
    let mut around = scenery((0..3).map(hedge).collect());
    around.wall = (0..4).map(|k| painted(cliffside(k))).collect();
    around.gap = 0.16;
    around.fullness = 0.40;
    around.props = vec![
        prop(tree_fern(0), 1.5, 0.75, 1.0),
        prop(undergrowth(3), 0.35, 0.35, 2.0),
        prop(pebbles(Paint::Mesa, 1), 0.12, 0.35, 2.2),
        prop(super::models::dead_tree(), 1.4, 0.6, 0.6),
    ];
    let fall = || painted(cliff().all_in(Paint::Mesa)).and(waterfall().finish(), Skin::Painted, HERE, None);
    around.pieces = vec![
        Placed { opens: Some(Rect::new(12.0, 10.6, 16.0, 13.0)), size: 0.66, ..placed(fall(), vec2(RIVERS[0] - 0.5, 12.5), 1.8) },
        Placed { opens: Some(Rect::new(28.0, 10.6, 32.0, 13.0)), size: 0.66, ..placed(fall(), vec2(RIVERS[1] - 0.5, 12.5), 1.8) },
        placed(painted(ribs(13)).raised(PLATEAU), vec2(21.6, 12.9), 3.6),
        Placed { turn: 0.35, ..placed(painted(great_skull()).raised(PLATEAU), vec2(6.2, 12.7), 1.8) },
        placed(painted(butte(0)).raised(PLATEAU), vec2(1.2, 13.6), 1.4),
        placed(painted(butte(2)).raised(PLATEAU), vec2(26.2, 13.6), 1.4),
        placed(painted(butte(1)).raised(PLATEAU), vec2(35.2, 13.6), 1.4),
        placed(painted(butte(2)).raised(PLATEAU), vec2(41.0, 13.6), 1.4),
        Placed { size: 0.8, ..placed(painted(butte(1)), vec2(18.0, -3.6), 1.4) },
        Placed { size: 0.7, ..placed(painted(butte(0)), vec2(36.5, -3.8), 1.4) },
        Placed { turn: -0.4, ..placed(painted(wreck()), vec2(8.6, -2.6), 1.4) },
        Placed { size: 0.8, ..placed(flying(2.2, 0.11).raised(3.6), vec2(17.0, 13.6), 0.0) },
        Placed { size: 0.7, ..placed(flying(2.2, -0.11).raised(3.0), vec2(31.0, -3.0), 0.0) },
        // The way out is through the bones of another one.
        Placed { turn: -PI / 2.0, size: 1.5, ..placed(painted(jaws()), vec2(45.6, 5.0), 2.4) },
    ];
    around.land = Some(Land {
        beyond: Some(canyon_height),
        level: -0.45,
        depth: 1.1,
        bank: 0.22,
        flows: Some(down_the_canyon),
        decks: vec![],
        rocks: vec![((2, 2), painted(fossil().repainted(Paint::Stone, Paint::Mesa))), ((2, 2), painted(wreck())), ((2, 2), painted(small_butte()))],
        bridge: Some(painted(footbridge())),
        gate: None,
        speed: 0.0,
    });
    around.drop = 0.1;
    Theme {
        blocks: [0, 1, 2].map(|i| painted(stuff(i))),
        barriers: bulwarks::red_fossil(),
        hammered: painted(chest()),
        facing: Facing::Viewer,
        rubble: [rubble(&[3, 4], 0.3), rubble(&[1, 2], 0.9), rubble(&[3, 16], 0.4), rubble(&[13, 4], 0.3), rubble(&[7, 5], 0.8)],
        floor: dry(3, rgb(1.30, 0.86, 0.62)),
        ground: river(),
        sky: day(&air),
        air,
        drift: Drift::Dust,
        critters: None,
        scenery: Some(around),
    }
}
/// Two rows of ribs that make a gate, along +z.
fn jaws() -> Shape {
    let mut s = Shape::default();
    for k in 0..4 {
        let z = -0.9 + 0.6 * k as f32;
        let high = 1.9 - 0.12 * (k as f32 - 1.5).powi(2);
        for side in [-1.0, 1.0] {
            s.tube(&flow(&[(v(side * 1.65, -0.1, z), 0.13), (v(side * 1.95, high * 0.5, z), 0.15), (v(side * 1.35, high * 0.95, z), 0.10), (v(side * 0.35, high * 1.10, z), 0.0)], 6), 11, even, |_, _, _, n| (Paint::Bone, lit(0.05, 1.0, n)));
        }
    }
    s
}

fn foot_height(p: Vec2) -> f32 {
    let bump = super::land::bumps(p * 0.7);
    let out = (p - vec2(11.5, 7.5)) / vec2(14.2, 9.8);
    let back = (p.y - 15.4).max(0.0);
    // Lakes of lava to both sides, and the mountain behind.
    if p.y < 15.0 && out.length() > 1.0 + 0.10 * bump {
        return -1.0;
    }
    0.08 * bump.abs() + 0.16 * back.min(5.0)
}
fn all_of_it(_: Vec2) -> bool {
    true
}
/// Late in the evening, below the mountain.
fn eruption() -> Draft {
    let air = Air {
        sun: Vec3::new(4.5, 7.5, 4.5),
        sunlight: rgb(1.0, 0.80, 0.62),
        lux: 900.0,
        above: rgb(0.40, 0.32, 0.56),
        around: rgb(0.82, 0.36, 0.22),
        below: rgb(0.30, 0.09, 0.03),
        strength: 74.0,
        smoke: rgb(0.20, 0.13, 0.11),
        exposure: 1.06,
        saturation: 1.10,
        vignette: 0.60,
    };
    let mut around = scenery((0..3).map(ash).collect());
    around.gap = 0.16;
    around.fullness = 0.35;
    around.props = vec![
        prop(super::models::dead_tree(), 1.4, 0.6, 1.5),
        prop(pebbles(Paint::Slate, 1), 0.12, 0.35, 2.0),
    ];
    around.lamp = Some(Lamp { model: painted(torch()), at: 1.02, colour: rgb(1.0, 0.46, 0.13), strength: 18_000.0, flame: true });
    let mountain = painted(volcano()).and(magma().finish(), Skin::Ember, HERE, None)
        .shining(v(0.0, TOP + 0.9, 0.2), rgb(1.0, 0.30, 0.05), 30_000.0, 6.0);
    around.pieces = vec![
        Placed { size: 0.64, ..placed(mountain, vec2(11.0, 18.9), 3.6) },
        placed(painted(columns(3.0, 2.4)), vec2(0.0, 17.6), 1.8),
        placed(painted(columns(3.4, 2.4)), vec2(23.0, 17.4), 1.8),
        Placed { size: 0.62, turn: 0.5, ..placed(painted(great_skull()), vec2(-1.9, 1.0), 1.0) },
        Placed { size: 0.8, ..placed(flying(1.8, 0.12).raised(3.0), vec2(1.0, 17.5), 0.0) },
    ];
    around.land = Some(Land {
        beyond: Some(foot_height),
        level: -0.34,
        depth: 0.95,
        bank: 0.30,
        flows: Some(all_of_it),
        decks: vec![],
        rocks: vec![
            ((2, 2), painted(columns(2.0, 2.0)).and(columns_light(2.0, 2.0).finish(), Skin::Warning, HERE, None)),
            ((3, 2), painted(columns(3.0, 2.0)).and(columns_light(3.0, 2.0).finish(), Skin::Warning, HERE, None)),
        ],
        bridge: Some(painted(footbridge())),
        gate: None,
        speed: 0.0,
    });
    around.drop = 0.1;
    let heat = 210.0;
    Theme {
        blocks: [0, 1, 2].map(|i| painted(burnt(i))),
        barriers: bulwarks::track_stone(),
        hammered: painted(chest()),
        facing: Facing::Viewer,
        rubble: [rubble(&[16, 8], 0.4), rubble(&[8], 0.8), rubble(&[22], 0.4), rubble(&[13, 4], 0.3), rubble(&[8], 0.9)],
        floor: Ground { shine: 0.6, ..dry(10, rgb(1.05, 1.02, 1.20)) },
        ground: Ground { texture: None, tint: Vec3::ONE, shine: 0.4, params: Vec4::ZERO, look: Vec4::new(5.0, heat, 0.0, 0.0) },
        sky: day(&air),
        air,
        drift: Drift::Embers,
        critters: None,
        scenery: Some(around),
    }
}
/// What the fire has left: a charred stump, bones, and a heap of hot stones.
fn burnt(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2300 + look as u32));
    match look {
        0 => {
            s.sheet(26, 9, |u, t| {
                let a = if u >= 1.0 { 0.0 } else { u * TAU };
                polar(a, 0.40 - 0.13 * t.sqrt() + 0.05 * (1.0 - t) * (a * 5.0).cos(), (0.62 + 0.14 * (a * 5.0).sin()) * t)
            }, |u, _, _, n| (if (u * 57.0).sin() > 0.7 { Paint::Rust } else { Paint::Coal }, lit(0.05, 0.9, n)));
            s.ball(v(0.0, 0.42, 0.0), v(0.25, 0.08, 0.25), STILL, 9, Paint::Rust, (0.1, 0.7));
            s.rod(v(0.16, 0.35, 0.05), v(0.42, 0.62, 0.12), (0.050, 0.018), 7, Paint::Coal, (0.1, 0.9));
        }
        1 => {
            s.add(&horned_skull(), Transform::from_xyz(0.0, 0.16, 0.0).with_rotation(Quat::from_rotation_y(0.4)).with_scale(Vec3::splat(0.70)));
            for k in 0..5 {
                let a = k as f32 * 1.3;
                s.rod(polar(a, 0.36, 0.05), polar(a + 1.2, 0.34, 0.08), (0.038, 0.030), 7, Paint::Bone, (0.1, 0.9));
            }
        }
        _ => {
            for (x, y, z, r) in [(-0.17, 0.17, 0.10, 0.23), (0.19, 0.16, 0.12, 0.21), (0.0, 0.16, -0.18, 0.25), (0.02, 0.44, 0.0, 0.22)] {
                boulder(&mut s, &mut c, v(x, y, z), Vec3::splat(r), 12, 9, Paint::Slate);
            }
            s.ball(v(0.0, 0.26, 0.02), v(0.22, 0.14, 0.22), STILL, 9, Paint::Garnet, (0.4, 1.0));
        }
    }
    s
}
fn ash(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(2320 + look as u32));
    for k in 0..6 {
        let size = c.range(0.09, 0.17);
        let at = v(-0.42 + 0.17 * k as f32, size * 0.35, c.range(-0.03, 0.10));
        boulder(&mut s, &mut c, at, v(size * 1.1, size * 0.9, size), 9, 5, if (k + look) % 4 == 0 { Paint::Mesa } else { Paint::Slate });
    }
    s
}
/// A bone in the ground with something that burns on it.
fn torch() -> Shape {
    let mut s = Shape::default();
    s.tube(&[(v(0.0, 0.0, 0.0), 0.075), (v(0.0, 0.10, 0.0), 0.050), (v(0.02, 0.75, 0.0), 0.045), (v(0.0, 0.86, 0.0), 0.080), (v(0.0, 0.92, 0.0), 0.0)], 9, even, |_, _, _, n| (Paint::Bone, lit(0.1, 1.0, n)));
    s.ball(v(0.0, 0.94, 0.0), v(0.11, 0.09, 0.11), STILL, 8, Paint::Coal, (0.1, 0.9));
    s
}

/// Those after the first one.
pub fn drafts() -> Vec<Draft> {
    vec![canyon(), eruption()]
}

/// Smoke over the mountain, spray where the water comes down, and what flies about when somebody is at the nest.
pub fn breathe(mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, round: Res<Round>, mut hurt_at: Local<i64>) {
    let Some(rules) = round.rules.as_ref().filter(|r| r.place().0 == Level::ValleyCoop) else { return };
    let dt = stage.dt;
    let mist = |fx: &mut Fx, at: Vec3, wide: f32| {
        if fx.chance.unit() < dt * 16.0 {
            let off = fx.chance.direction() * v(wide, 0.1, 0.3);
            fx.puff(at + off, v(0.0, 0.5, 0.5) + off * 0.4, 0.26, 1.8, 0.20);
        }
    };
    match rules.place().1 {
        0 => {
            let foot = stage.place(vec2(RAVINE - 0.5, 18.2)) - Vec3::Y * 1.3;
            mist(&mut fx, foot, 0.9);
            if let Some(ward) = rules.coop.as_ref().and_then(|c| c.ward()) {
                let middle = stage.place(vec2(12.0, 8.0));
                stage.shine_little(middle + v(0.0, 2.2, 1.2), Vec3::new(1.0, 0.86, 0.55), 12_000.0, 3.6);
                if ward.hurt_at != *hurt_at && ward.hurt_at > 0 {
                    for _ in 0..10 {
                        let off = polar(fx.chance.range(0.0, TAU), 1.25, 0.35);
                        fx.dust(middle + off, off * 0.9 + Vec3::Y * 1.2, 0.12, 0.8, 0.7, Vec3::new(0.90, 0.72, 0.42));
                    }
                }
                *hurt_at = ward.hurt_at;
            }
        }
        1 => {
            for x in RIVERS {
                let foot = stage.place(vec2(x - 0.5, 12.4)) - Vec3::Y * 0.3;
                mist(&mut fx, foot, 0.6);
            }
        }
        _ => {
            let crater = stage.place(mountain(rules)) + Vec3::Y * (TOP * 0.64 - 0.2);
            if fx.chance.unit() < dt * 13.0 {
                let off = fx.chance.direction() * v(0.8, 0.2, 0.8);
                let up = v(0.9, 1.1, -0.9) + off * 0.3;
                fx.dust(crater + off, up, 0.70, 4.5, 0.55, Vec3::new(0.34, 0.27, 0.27));
            }
            if fx.chance.unit() < dt * 26.0 {
                let up = (fx.chance.direction() * v(0.35, 0.0, 0.35) + Vec3::Y) * fx.chance.range(2.5, 5.5);
                fx.spark(crater, up, 1.8, 0.055, super::fx::EMBER);
            }
        }
    }
}

// --- Lost Valley, for everybody against everybody ------------------------------------------------

/// Where the mountain is, as the board counts its tiles.
fn mountain(rules: &Rules) -> Vec2 {
    if rules.level.is_arena() { vec2(rules.width as f32 / 2.0 - 0.5, rules.height as f32 + 3.4) } else { vec2(11.0, 18.9) }
}

fn below_the_mountain(rules: &Rules) -> Fitted {
    let size = arenas::size(rules);
    let peak = mountain(rules);
    let mut spots = vec![thing(0, 3.4).scaled(0.64).at(peak.x + 0.5, peak.y + 0.5)];
    for (from, to) in [(-1.5, size.x / 2.0 - 3.4), (size.x / 2.0 + 3.4, size.x + 1.5)] {
        spots.extend(row(&[thing(1, 1.7), thing(4, 0.8), thing(2, 1.9), thing(5, 0.7)], vec2(from, size.y + 2.2), vec2(to, size.y + 2.2)));
    }
    let side = 1.6;
    spots.extend([
        thing(3, 1.0).scaled(0.62).turned(0.5).at(-side, 1.2),
        thing(5, 0.6).at(size.x + side, 1.0),
        thing(4, 0.6).at(size.x + side, size.y - 1.0),
        thing(6, 0.0).scaled(0.8).at(size.x * 0.12, size.y + 2.4),
        thing(6, 0.0).scaled(0.65).at(size.x * 0.88, size.y + 4.0),
    ]);
    // Rocks in the lakes around it.
    for x in [-5.6, size.x + 5.6] {
        spots.extend(row(&[thing(7, 1.6), thing(8, 1.4)], vec2(x, -1.0), vec2(x, size.y + 1.0)));
    }
    spots.extend(arenas::aside(size, 9.6, 4.6, &[thing(8, 2.4), thing(7, 2.0), thing(8, 2.0).turned(1.0)]));
    let beyond = move |p: Vec2| {
        let bump = super::land::bumps(p * 0.7);
        let out = ((p - size / 2.0) / (size / 2.0 + vec2(2.7, 2.2))).abs().powf(4.0);
        // Lakes of lava to both sides, and the mountain behind.
        if p.y < size.y && (out.x + out.y).powf(0.25) > 1.0 + 0.08 * bump {
            return -1.0;
        }
        0.08 * bump.abs() + 0.16 * (p.y - size.y - 0.4).clamp(0.0, 5.0)
    };
    Fitted { spots, beyond: Some(Box::new(beyond)), ..default() }
}

/// The foot of the volcano.
pub fn arena() -> Draft {
    let basalt = |wide: f32, deep: f32| painted(columns(wide, deep)).and(columns_light(wide, deep).finish(), Skin::Warning, HERE, None);
    let stock = vec![
        painted(volcano()).and(magma().finish(), Skin::Ember, HERE, None).shining(v(0.0, TOP + 0.9, 0.2), rgb(1.0, 0.30, 0.05), 30_000.0, 6.0),
        painted(columns(3.0, 2.4)),
        painted(columns(3.4, 2.4)),
        painted(great_skull()),
        painted(horned_skull()),
        painted(super::models::dead_tree()),
        flying(1.8, 0.12).raised(3.0),
        basalt(2.0, 2.0).raised(-0.6),
        basalt(3.0, 2.0).raised(-0.7),
    ];
    arenas::fitted(eruption(), stock, below_the_mountain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..3 {
            for (name, shape) in [("stuff", stuff(look)), ("hedge", hedge(look)), ("jungle tree", jungle_tree(look)), ("butte", butte(look)), ("burnt", burnt(look)), ("ash", ash(look))] {
                shape.check_faces(name, 16_000);
            }
        }
        for (name, shape) in [
            ("tree fern", tree_fern(0)), ("another", tree_fern(1)), ("giant", giant()), ("fossil", fossil()), ("skull", horned_skull()), ("wreck", wreck()), ("columns", columns(3.0, 2.0)), ("their light", columns_light(3.0, 2.0)), ("small butte", small_butte()), ("cliff", cliffside(0)), ("another", cliffside(1)),
            ("nest", nest()), ("fallen tree", fallen(2.1, 2.9)), ("mother", mother()), ("her neck", mothers_neck()), ("camp", camp()), ("ribs", ribs(13)), ("great skull", great_skull()), ("jaws", jaws()),
            ("volcano", volcano()), ("magma", magma()), ("pterosaur", pterosaur()), ("wing", sail(1.0)), ("other wing", sail(-1.0)), ("torch", torch()), ("hat", pith()), ("boomerang", boomerang()),
        ] {
            shape.check_faces(name, 60_000);
        }
    }

    #[test]
    fn rivers_go_on_beyond_the_board() {
        assert!(jungle_height(vec2(RAVINE, -3.0)) < -1.0 && jungle_height(vec2(12.0, 19.0)) > -0.1);
        assert!(RIVERS.iter().all(|x| canyon_height(vec2(*x, -2.0)) < -0.5));
        assert!(foot_height(vec2(-6.0, 7.0)) < -0.5 && foot_height(vec2(11.0, 17.0)) > -0.1);
    }
}
