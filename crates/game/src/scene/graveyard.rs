//! The things of the graveyard, modelled like those in [`super::models`]. The camera looks down steeply, so
//! gravestones lean back, or one would only see their edges.

use super::{
    Chance,
    models::{STILL, polar, v},
    shape::{Paint, Shape, lit},
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// How far gravestones lean back, and a little to one side.
fn lean(look: usize) -> Quat {
    Quat::from_rotation_z([0.05, -0.07, 0.02][look % 3]) * Quat::from_rotation_x([-0.34, -0.36, -0.12][look % 3])
}

/// Where gravestones stand on their tile, behind the mound.
const BEHIND: Vec3 = Vec3::new(0.0, 0.0, -0.14);

/// A flat piece with this outline, which goes round counterclockwise as seen from the front.
fn cut_out(s: &mut Shape, outline: &[(f32, f32)], thick: f32, place: impl Fn(Vec3) -> Vec3, paint: Paint, shades: (f32, f32)) {
    let at = |(x, y): (f32, f32), z: f32| place(v(x, y, z));
    let front: Vec<Vec3> = outline.iter().map(|p| at(*p, thick)).collect();
    let back: Vec<Vec3> = outline.iter().rev().map(|p| at(*p, -thick)).collect();
    s.flat(&front, paint, shades.0.lerp(shades.1, 0.55));
    s.flat(&back, paint, shades.0);
    for (i, from) in outline.iter().enumerate() {
        let to = outline[(i + 1) % outline.len()];
        // Lighter on top, like everything.
        let up = (from.0 - to.0) / Vec2::new(from.0 - to.0, from.1 - to.1).length().max(1e-4);
        s.flat(&[at(*from, thick), at(*from, -thick), at(to, -thick), at(to, thick)], paint, shades.0.lerp(shades.1, up * 0.5 + 0.5));
    }
}

/// With a round top.
fn arch(wide: f32, high: f32) -> Vec<(f32, f32)> {
    let bow = (0..=10).map(|k| (k as f32 / 10.0 * PI).sin_cos()).map(|(sin, cos)| (wide * cos, high - wide * 0.75 + wide * 0.75 * sin));
    std::iter::once((wide, 0.0)).chain(bow).chain([(-wide, 0.0)]).collect()
}

/// The earth over somebody, with some grass on it.
fn mound(s: &mut Shape, c: &mut Chance) {
    s.ball(v(0.0, 0.0, 0.17), v(0.30, 0.15, 0.29), STILL, 9, Paint::Gloom, (0.0, 0.75));
    for _ in 0..70 {
        let (angle, r) = (c.range(0.0, TAU), c.unit().sqrt());
        let at = v(0.0, 0.0, 0.17) + polar(angle, 0.31 * r, 0.14 * (1.0 - r * r).max(0.0).sqrt());
        let along = v(c.range(-0.7, 0.7), 1.0, c.range(-0.5, 0.7)) * c.range(0.04, 0.11);
        s.leaf(at, along, 0.022, (Vec3::Y * 2.0 + along).normalize(), if c.unit() < 0.6 { Paint::Yew } else { Paint::Dead }, (0.1, c.range(0.4, 0.95)));
    }
}

/// What bombs can break here: a grave with its stone.
pub fn gravestone(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(700 + look as u32));
    mound(&mut s, &mut c);
    let turn = lean(look);
    let place = |p: Vec3| BEHIND + turn * p;
    let stone = (0.25, 1.0);
    match look {
        // A slab with a round top, a rim and some lines that nobody can read any more.
        0 => {
            cut_out(&mut s, &arch(0.33, 0.78), 0.075, place, Paint::Tomb, stone);
            cut_out(&mut s, &arch(0.27, 0.71), 0.004, |p| place(p + v(0.0, 0.015, 0.076)), Paint::Tomb, (0.05, 0.6));
            for (y, wide) in [(0.25, 0.15), (0.18, 0.18), (0.11, 0.12)] {
                s.cuboid(place(v(0.0, y, 0.082)), v(wide, 0.014, 0.003), turn, Paint::Hollow, (0.0, 0.6));
            }
        }
        // A cross with a ring, on a foot.
        1 => {
            s.brick(place(v(0.0, 0.07, 0.0)), v(0.24, 0.09, 0.12), 0.02, turn, Paint::Tomb, stone);
            s.brick(place(v(0.0, 0.45, 0.0)), v(0.085, 0.38, 0.065), 0.016, turn, Paint::Tomb, stone);
            s.brick(place(v(0.0, 0.53, 0.0)), v(0.31, 0.080, 0.062), 0.016, turn, Paint::Tomb, stone);
            let ring: Vec<(Vec3, f32)> = (0..=24).map(|k| (k as f32 / 24.0 * TAU).sin_cos()).map(|(sin, cos)| (place(v(0.20 * cos, 0.53 + 0.20 * sin, 0.0)), 0.036)).collect();
            s.tube(&ring, 7, |_, _| 1.0, |_, _, _, n| (Paint::Tomb, lit(stone.0, 0.9, n)));
        }
        // An obelisk, for somebody who had money.
        _ => {
            s.brick(place(v(0.0, 0.06, 0.0)), v(0.27, 0.08, 0.20), 0.02, turn, Paint::Tomb, stone);
            s.brick(place(v(0.0, 0.19, 0.0)), v(0.21, 0.06, 0.16), 0.02, turn, Paint::Tomb, stone);
            let ring = |y: f32, r: f32| [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].map(|(x, z)| place(v(x * r, y, z * r * 0.8)));
            let rings = [ring(0.24, 0.15), ring(0.74, 0.105), ring(0.88, 0.0)];
            for pair in rings.windows(2) {
                for i in 0..4 {
                    let k = (i + 1) % 4;
                    s.flat(&[pair[0][i], pair[0][k], pair[1][k], pair[1][i]], Paint::Tomb, [0.55, 0.15, 0.35, 0.85][i]);
                }
            }
        }
    }
    // Moss has got hold of them.
    for _ in 0..34 {
        let at = place(v(c.range(-0.26, 0.26), c.range(0.0, 0.20), 0.085));
        s.leaf(at, (Vec3::Y + c.direction()) * 0.045, 0.042, v(0.0, 0.8, 0.6), Paint::Moss, (0.05, c.range(0.3, 0.8)));
    }
    s
}

/// A sign on a cursed stone, which glows.
pub fn curse(look: usize) -> Shape {
    let mut s = Shape::default();
    let turn = lean(look);
    let (middle, size) = [(v(0.0, 0.50, 0.092), 0.165), (v(0.0, 0.53, 0.082), 0.145), (v(0.0, 0.43, 0.135), 0.085)][look % 3];
    let at = |angle: f32, r: f32| BEHIND + turn * (middle + v(angle.sin() * r, angle.cos() * r, 0.0) * size);
    let ring: Vec<(Vec3, f32)> = (0..=28).map(|k| (at(k as f32 / 28.0 * TAU, 1.0), 0.011)).collect();
    s.tube(&ring, 5, |_, _| 1.0, |_, _, _, _| (Paint::Mould, 1.0));
    for k in 0..5 {
        let (from, to) = (k as f32 * TAU / 5.0 + PI, (k + 2) as f32 * TAU / 5.0 + PI);
        s.rod(at(from, 1.0), at(to, 1.0), (0.009, 0.009), 5, Paint::Mould, (1.0, 1.0));
    }
    s
}

/// A stone house for the dead, that no bomb will ever break.
pub fn crypt(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(720 + look as u32));
    let stone = |s: &mut Shape, at: Vec3, half: Vec3, bevel: f32| s.brick(at, half, bevel, STILL, Paint::Stone, (0.0, 0.62));
    stone(&mut s, v(0.0, 0.05, 0.0), v(0.48, 0.05, 0.48), 0.015);
    // Courses of stones.
    for k in 0..4 {
        let inset = if k % 2 == 0 { 0.0 } else { 0.008 };
        stone(&mut s, v(0.0, 0.155 + 0.11 * k as f32, -0.03), v(0.40 - inset, 0.055, 0.38 - inset), 0.012);
    }
    // The door, and what holds the roof over it.
    s.cuboid(v(0.0, 0.29, 0.352), v(0.13, 0.19, 0.004), STILL, Paint::Hollow, (0.0, 1.0));
    for x in [-0.075, -0.025, 0.025, 0.075] {
        s.rod(v(x, 0.10, 0.37), v(x, 0.46, 0.37), (0.010, 0.010), 5, Paint::Coal, (0.1, 1.0));
    }
    for y in [0.18, 0.40] {
        s.rod(v(-0.12, y, 0.37), v(0.12, y, 0.37), (0.010, 0.010), 5, Paint::Coal, (0.1, 1.0));
    }
    for x in [-0.30, 0.30] {
        s.turned_at(v(x, 0.10, 0.38), &[(0.0, 0.0), (0.075, 0.0), (0.075, 0.04), (0.052, 0.06), (0.046, 0.40), (0.072, 0.43), (0.072, 0.46), (0.0, 0.46)]);
    }
    stone(&mut s, v(0.0, 0.59, 0.0), v(0.47, 0.035, 0.47), 0.012);
    match look {
        // A gable that faces the viewer.
        0 => {
            cut_out(&mut s, &[(0.47, 0.62), (0.0, 0.92), (-0.47, 0.62)], 0.46, |p| p, Paint::Stone, (0.05, 0.75));
            for k in 0..5 {
                // Slabs on the roof.
                let z = -0.37 + 0.185 * k as f32;
                for side in [-1.0f32, 1.0] {
                    let turn = Quat::from_rotation_z(-side * 0.569);
                    s.brick(v(side * 0.235, 0.785, z), v(0.275, 0.016, 0.086), 0.006, turn, Paint::Coal, (0.2, 0.95));
                }
            }
            s.brick(v(0.0, 0.70, 0.466), v(0.022, 0.10, 0.012), 0.004, STILL, Paint::Bone, (0.2, 0.8));
            s.brick(v(0.0, 0.73, 0.466), v(0.065, 0.022, 0.012), 0.004, STILL, Paint::Bone, (0.2, 0.8));
        }
        // Steps up to an urn.
        1 => {
            for (k, half) in [0.40, 0.30, 0.20].into_iter().enumerate() {
                s.brick(v(0.0, 0.66 + 0.07 * k as f32, 0.0), v(half, 0.036, half), 0.012, STILL, Paint::Stone, (0.1, 0.72));
            }
            s.turned_at(v(0.0, 0.83, 0.0), &[(0.0, 0.0), (0.07, 0.0), (0.035, 0.04), (0.10, 0.12), (0.095, 0.18), (0.055, 0.21), (0.075, 0.24), (0.0, 0.27)]);
        }
        // A tiled hat with a ball on it.
        _ => {
            let slate = |s: &mut Shape, low: f32, high: f32, wide: f32, top: f32| {
                let ring = |y: f32, r: f32| [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].map(|(x, z)| v(x * r, y, z * r));
                let (a, b) = (ring(low, wide), ring(high, top));
                for i in 0..4 {
                    let k = (i + 1) % 4;
                    s.flat(&[a[i], a[k], b[k], b[i]], Paint::Coal, [0.45, 0.25, 0.60, 0.85][i]);
                }
                s.flat(&[b[0], b[1], b[2], b[3]], Paint::Coal, 0.9);
            };
            slate(&mut s, 0.62, 0.72, 0.45, 0.35);
            slate(&mut s, 0.71, 0.81, 0.33, 0.22);
            slate(&mut s, 0.80, 0.93, 0.20, 0.04);
            s.ball(Vec3::Y * 0.96, Vec3::splat(0.06), STILL, 7, Paint::Stone, (0.1, 0.9));
        }
    }
    // Ivy climbs up one corner.
    let corner = if look == 1 { 1.0 } else { -1.0 };
    for _ in 0..110 {
        let high = c.unit() * c.range(0.3, 1.0);
        let at = v(corner * (0.42 - c.unit() * 0.28 * (1.0 - high)), 0.06 + 0.52 * high, c.range(0.355, 0.40));
        s.leaf(at, (Vec3::NEG_Y * 0.5 + c.direction()) * 0.055, 0.055, v(corner * 0.4, 0.5, 0.8), Paint::Ivy, (0.1, c.range(0.35, 0.95)));
    }
    s
}

/// What a hammer makes here. Nobody has moved in yet.
pub fn coffin() -> Shape {
    let mut s = Shape::default();
    // Its foot is on the ground, and its head on a stone.
    let turn = Quat::from_rotation_x(-0.92);
    let place = |p: Vec3| v(0.0, 0.24, 0.02) + turn * (p - Vec3::Y * 0.03);
    let outline = |by: f32| [(0.19, -0.47), (0.335, 0.20), (0.20, 0.47), (-0.20, 0.47), (-0.335, 0.20), (-0.19, -0.47)].map(|(x, y): (f32, f32)| (x - x.signum() * by, y - y.signum() * by));
    cut_out(&mut s, &outline(0.0), 0.13, |p| place(p - Vec3::Z * 0.03), Paint::Brown8, (0.0, 0.55));
    cut_out(&mut s, &outline(-0.025), 0.022, |p| place(p + Vec3::Z * 0.12), Paint::Brown8, (0.1, 0.8));
    cut_out(&mut s, &outline(0.05), 0.016, |p| place(p + Vec3::Z * 0.152), Paint::Brown8, (0.25, 1.0));
    for (at, half) in [(v(0.0, 0.10, 0.175), v(0.026, 0.23, 0.010)), (v(0.0, 0.18, 0.175), v(0.12, 0.026, 0.010))] {
        s.brick(place(at), half, 0.005, turn, Paint::Gold, (0.2, 1.0));
    }
    for (x, y) in [(0.24, 0.20), (-0.24, 0.20), (0.135, -0.38), (-0.135, -0.38), (0.14, 0.40), (-0.14, 0.40)] {
        s.ball(place(v(x, y, 0.170)), Vec3::splat(0.020), STILL, 4, Paint::Gold, (0.2, 1.0));
    }
    s.brick(v(0.0, 0.14, -0.30), v(0.30, 0.15, 0.12), 0.03, STILL, Paint::Tomb, (0.1, 0.8));
    s
}

/// Wrought iron, some of it bent.
pub fn fence(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(740 + look as u32));
    let iron = (0.05, 0.85);
    for y in [0.10, 0.38] {
        s.rod(v(-0.5, y, 0.0), v(0.5, y, 0.0), (0.014, 0.014), 5, Paint::Coal, iron);
    }
    for k in 0..6 {
        let x = -0.417 + k as f32 / 6.0;
        if look == 2 && k == 3 {
            continue; // somebody got out
        }
        let bend = c.range(-0.03, 0.03) + if look == 2 && k == 2 { -0.07 } else { 0.0 };
        let top = v(x + bend, 0.47, c.range(-0.02, 0.02));
        s.rod(v(x, 0.0, 0.0), top, (0.012, 0.012), 5, Paint::Coal, iron);
        s.crystal(top - Vec3::Y * 0.01, top + Vec3::Y * 0.10, 0.026, Paint::Coal, iron);
    }
    s.brick(v(-0.5, 0.27, 0.0), v(0.055, 0.27, 0.055), 0.012, STILL, Paint::Stone, (0.0, 0.6));
    s.ball(v(-0.5, 0.58, 0.0), Vec3::splat(0.05), STILL, 6, Paint::Stone, (0.0, 0.7));
    s
}

/// Grass that nobody cuts, for one tile. Half of the tiles have paler grass, so that they can be told apart.
pub fn turf(look: usize, light: bool) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(760 + look as u32 + if light { 10 } else { 0 }));
    for _ in 0..if light { 120 } else { 95 } {
        let at = v(c.range(-0.5, 0.5), 0.0, c.range(-0.5, 0.5));
        let along = v(c.range(-0.7, 0.7), 1.0, c.range(-0.7, 0.7)) * c.range(0.03, 0.09);
        let paint = if c.unit() < 0.22 { Paint::Dead } else if light { Paint::Moss } else { Paint::Yew };
        let top = if light { c.range(0.45, 0.85) } else { c.range(0.25, 0.65) };
        s.leaf(at, along, 0.024, (Vec3::Y * 2.0 + along).normalize(), paint, (0.05, top));
    }
    for _ in 0..12 {
        let at = v(c.range(-0.5, 0.5), c.range(0.006, 0.02), c.range(-0.5, 0.5));
        let along = polar(c.range(0.0, TAU), 1.0, c.range(0.0, 0.3)) * c.range(0.05, 0.09);
        s.leaf(at, along, 0.045, Vec3::Y, Paint::Dead, (0.2, c.range(0.4, 0.9)));
    }
    if light && look % 2 == 0 {
        // A bone that somebody dug up.
        let (from, along) = (v(c.range(-0.3, 0.3), 0.02, c.range(-0.3, 0.3)), polar(c.range(0.0, TAU), 0.15, 0.0));
        s.rod(from, from + along, (0.013, 0.013), 6, Paint::Bone, (0.1, 0.7));
        for end in [from, from + along] {
            for side in [-1.0, 1.0] {
                s.ball(end + along.cross(Vec3::Y).normalize() * side * 0.013, Vec3::splat(0.018), STILL, 4, Paint::Bone, (0.1, 0.7));
            }
        }
    }
    s
}

/// A pumpkin with a face, and the light in it.
pub fn pumpkin(light: bool) -> Shape {
    let mut s = Shape::default();
    if light {
        // Eyes and a grin, just in front of the skin.
        let at = |x: f32, y: f32| v(x, y, 0.0) + Vec3::Z * (0.215 * (1.0 - (x / 0.22).powi(2)).max(0.0).sqrt() * (1.0 - ((y - 0.15) / 0.17).powi(2)).max(0.0).sqrt() + 0.006);
        for side in [-1.0, 1.0] {
            s.flat(&[at(side * 0.08 - 0.035, 0.17), at(side * 0.08 + 0.035, 0.17), at(side * 0.08 - side * 0.01, 0.235)], Paint::Yellow, 1.0);
        }
        for k in 0..6 {
            let x = -0.105 + 0.035 * k as f32;
            let y = |x: f32| 0.085 + 2.6 * x * x;
            let high = if k % 2 == 0 { 0.040 } else { 0.022 };
            s.flat(&[at(x, y(x)), at(x + 0.035, y(x + 0.035)), at(x + 0.035, y(x + 0.035) + high), at(x, y(x) + high)], Paint::Yellow, 1.0);
        }
        return s;
    }
    s.sheet(
        40,
        10,
        |u, t| {
            let ribs = 1.0 - 0.10 * (u * TAU * 5.0).cos().abs().powi(6);
            let p = super::shape::on_ball(u, t);
            v(p.x * 0.22 * ribs, 0.15 + p.y * 0.15 * (1.0 - 0.12 * (1.0 - p.x * p.x - p.z * p.z).max(0.0)), p.z * 0.22 * ribs)
        },
        |u, _, _, n| (Paint::Carrot, lit(0.0, 0.8, n) - 0.35 * (u * TAU * 5.0).cos().abs().powi(6)),
    );
    s.tube(&[(v(0.0, 0.27, 0.0), 0.035), (v(0.01, 0.33, 0.0), 0.022), (v(0.05, 0.37, 0.0), 0.018), (v(0.055, 0.375, 0.0), 0.0)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Yew, lit(0.2, 1.0, n)));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..3 {
            for (name, shape) in [("stone", gravestone(look)), ("curse", curse(look)), ("crypt", crypt(look)), ("fence", fence(look)), ("turf", turf(look, look == 0))] {
                shape.check(name);
            }
        }
        for (name, shape) in [("coffin", coffin()), ("pumpkin", pumpkin(false)), ("its light", pumpkin(true))] {
            shape.check(name);
        }
    }
}
