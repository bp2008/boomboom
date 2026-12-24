//! The things of the spooky woods, modelled like those in [`super::models`].

use super::{
    Chance,
    models::{STILL, boulder, foliage, polar, v},
    shape::{Paint, Shape, lit},
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// How high the trunks of the trees on the board are. They must not hide too much of what is behind.
const TRUNK: f32 = 1.18;

/// Where the trunks of the three trees lean to.
fn lean(look: usize) -> Vec3 {
    [v(0.07, TRUNK, 0.02), v(-0.08, TRUNK, 0.0), v(0.03, TRUNK, -0.05)][look]
}

/// Their branches: where each begins, bends and ends.
fn branches(look: usize) -> Vec<[Vec3; 3]> {
    let mut c = Chance::new(520 + look as u32);
    let top = lean(look);
    (0..7)
        .map(|k| {
            let angle = k as f32 / 7.0 * TAU + look as f32 + c.range(-0.3, 0.3);
            let from = top * c.range(0.72, 0.98);
            let to = top.with_y(0.0) + polar(angle, c.range(0.50, 0.74), c.range(1.18, 1.46));
            [from, from.lerp(to, 0.5) + Vec3::Y * 0.09 + c.direction() * 0.06, to]
        })
        .collect()
}

fn bark(n: Vec3, u: f32, ribs: f32) -> f32 {
    0.30 + 0.26 * n.y + 0.24 * (u * TAU * ribs).sin()
}

/// The trunk of an old tree, whose roots hold on to its tile.
pub fn trunk(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(500 + look as u32));
    let phase = look as f32 * 1.7;
    let top = lean(look);
    let path = [
        (Vec3::ZERO, 0.34),
        (v(0.0, 0.10, 0.0), 0.29),
        (v(top.x * 0.2, 0.28, top.z * 0.2), 0.245),
        (v(top.x * 0.6, 0.62, top.z * 0.6), 0.185),
        (v(top.x * 0.9, 0.95, top.z * 0.9), 0.135),
        (top, 0.06),
        (top + Vec3::Y * 0.02, 0.0),
    ];
    let shape = move |a: f32, t: f32| 1.0 + 0.07 * (a * 3.0 + phase + t * 2.0).sin() + 0.05 * (a * 13.0 + phase).sin() + 0.16 * (a * 5.0 + phase).cos() * (1.0 - t).powi(3);
    s.tube(&path, 44, shape, move |u, t, _, n| (Paint::Gloom, bark(n, u, 13.0) + 0.10 * (t * 21.0 + phase + u * 9.0).sin()));
    for [from, middle, to] in branches(look) {
        s.tube(&[(from, 0.060), (middle, 0.034), (to, 0.007)], 7, |_, _| 1.0, |u, _, _, n| (Paint::Gloom, bark(n, u, 3.0)));
    }
    // Roots.
    for k in 0..6 {
        let angle = k as f32 / 6.0 * TAU + phase + c.range(-0.25, 0.25);
        let far = c.range(0.42, 0.53);
        let bend = angle + c.range(-0.3, 0.3);
        let root = [(polar(angle, 0.17, 0.24), 0.085), (polar(angle, 0.31, 0.09), 0.07), (polar(bend, far, 0.015), 0.022), (polar(bend, far + 0.05, -0.02), 0.0)];
        s.tube(&root, 9, |_, _| 1.0, |u, _, _, n| (Paint::Gloom, bark(n, u, 4.0)));
    }
    match look {
        // A hole that something could look out of.
        0 => {
            s.ball(v(0.05, 0.56, 0.155), v(0.075, 0.12, 0.06), STILL, 7, Paint::Hollow, (0.0, 0.5));
            for (x, y, r) in [(-0.03, 0.58, 0.028), (0.13, 0.57, 0.028), (0.05, 0.70, 0.03), (0.05, 0.43, 0.026)] {
                s.ball(v(x, y, 0.185), v(r * 1.3, r * 1.5, r), STILL, 5, Paint::Gloom, (0.35, 0.8));
            }
        }
        // Shelves of mushrooms.
        1 => {
            for (angle, y, r) in [(1.2, 0.34, 0.10), (1.45, 0.46, 0.085), (1.1, 0.57, 0.07), (2.4, 0.40, 0.08)] {
                s.ball(polar(angle, 0.245 - y * 0.07, y), v(r, r * 0.30, r), STILL, 6, Paint::Mould, (0.1, 0.95));
            }
        }
        // The stump of a branch that broke off.
        _ => {
            s.tube(&[(v(0.12, 0.55, 0.06), 0.075), (v(0.29, 0.64, 0.14), 0.055), (v(0.33, 0.67, 0.16), 0.03)], 9, |a, _| 1.0 + 0.1 * (a * 4.0).sin(), |u, _, _, n| (Paint::Gloom, bark(n, u, 4.0)));
        }
    }
    // Moss on the side of the viewer.
    for _ in 0..70 {
        let (angle, y) = (PI / 2.0 + c.range(-1.3, 1.3), c.range(0.03, 0.34));
        let at = polar(angle, 0.32 - y * 0.26, y);
        s.leaf(at, (polar(angle, 1.0, 0.5) + c.direction() * 0.8) * 0.05, 0.04, polar(angle, 1.0, 0.8), Paint::Moss, (0.1, c.range(0.3, 0.7)));
    }
    s
}

/// The leaves above that. They are drawn so that one can see through them.
pub fn canopy(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(530 + look as u32));
    for [_, middle, to] in branches(look) {
        for _ in 0..30 {
            let at = middle.lerp(to, c.range(-0.25, 1.1)) + c.direction() * 0.17 * Vec3::new(1.0, 0.6, 1.0);
            let along = (c.direction() + Vec3::NEG_Y * 0.3).normalize_or(Vec3::X) * c.range(0.12, 0.21);
            s.leaf(at, along, 0.115, (Vec3::Y + c.direction() * 0.5).normalize_or(Vec3::Y), Paint::Needle, (0.35, c.range(0.7, 1.0)));
        }
    }
    s
}

/// A thorny branch in a high bow.
fn bramble(s: &mut Shape, c: &mut Chance, from: Vec3, to: Vec3, high: f32) {
    let path: Vec<(Vec3, f32)> = (0..=8)
        .map(|k| {
            let t = k as f32 / 8.0;
            let wobble = c.direction() * 0.022;
            (from.lerp(to, t) + Vec3::Y * high * (t * PI).sin() + wobble, 0.026 * (1.0 - 0.7 * t))
        })
        .collect();
    s.tube(&path, 6, |_, _| 1.0, |_, _, _, n| (Paint::Thorn, lit(0.15, 0.9, n)));
    for pair in path.windows(2) {
        let at = pair[0].0.lerp(pair[1].0, c.unit());
        let out = (c.direction() + Vec3::Y * 0.4).normalize_or(Vec3::Y);
        s.leaf(at, out * 0.075, 0.028, out, Paint::Thorn, (0.4, 1.0));
    }
}

/// Dense, dark bushes full of thorns.
pub fn thicket(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(540 + look as u32));
    let paint = [Paint::Yew, Paint::Dead, Paint::Ivy][look];
    let radii = [v(0.40, 0.34, 0.39), v(0.42, 0.31, 0.40), v(0.39, 0.38, 0.40)][look];
    foliage(&mut s, &mut c, Vec3::Y * 0.31, radii, 420, 0.15, paint);
    for k in 0..11 {
        let angle = k as f32 / 11.0 * TAU + c.range(-0.2, 0.2);
        let across = angle + PI * c.range(0.6, 1.3);
        let (from, to) = (polar(angle, 0.40, 0.02), polar(across, c.range(0.20, 0.44), c.range(0.10, 0.45)));
        let high = c.range(0.48, 0.66);
        bramble(&mut s, &mut c, from, to, high);
    }
    if look == 2 {
        for _ in 0..12 {
            let mut d = c.direction();
            d.y = d.y.abs() * 0.8 + 0.2;
            s.ball(Vec3::Y * 0.31 + d.normalize() * radii * 1.10, Vec3::splat(0.026), STILL, 4, Paint::Plum, (0.2, 1.0));
        }
    }
    s
}

/// Two eyes that look out of a bush.
pub fn eyes() -> Shape {
    let mut s = Shape::default();
    for side in [-1.0, 1.0] {
        let turn = Quat::from_rotation_z(side * 0.42);
        s.ball(v(side * 0.085, 0.0, 0.0), v(0.050, 0.026, 0.018), turn, 6, Paint::Berry, (0.0, 1.0));
    }
    s
}

/// Sharpened stakes, tied together: what a hammer makes here.
pub fn stakes() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(560));
    for i in 0..3 {
        for k in 0..3 {
            let at = v((i as f32 - 1.0) * 0.285 + c.range(-0.02, 0.02), 0.0, (k as f32 - 1.0) * 0.285 + c.range(-0.02, 0.02));
            let (high, tip) = (c.range(0.58, 0.70), c.direction() * 0.02);
            let up = |y: f32| at + Vec3::Y * y + tip * y;
            s.tube(&[(up(0.0), 0.138), (up(high * 0.5), 0.142), (up(high), 0.132)], 14, |a, _| 1.0 + 0.04 * (a * 5.0 + i as f32).sin(), |u, _, _, n| (Paint::Bark, bark(n, u, 6.0)));
            // Freshly cut.
            s.tube(&[(up(high), 0.132), (up(high + 0.10), 0.075), (up(high + 0.20), 0.004)], 14, |_, _| 1.0, |u, _, _, n| (Paint::Rings, 0.35 + 0.4 * n.y + 0.12 * (u * 44.0).sin()));
        }
    }
    // Ropes all round.
    for y in [0.20, 0.45] {
        let ring: Vec<(Vec3, f32)> = (0..=24)
            .map(|k| {
                let (sin, cos) = (k as f32 / 24.0 * TAU).sin_cos();
                let round = |x: f32| x.signum() * x.abs().powf(0.45) * 0.425;
                (v(round(cos), y + 0.012 * (k as f32 * 2.0).sin(), round(sin)), 0.026)
            })
            .collect();
        s.tube(&ring, 7, |_, _| 1.0, |u, t, _, n| (Paint::Straw, lit(0.1, 0.7, n) + 0.2 * ((t * 130.0) + u * TAU).sin()));
    }
    s
}

/// A low wall of stones that have been lying there for ages.
pub fn wall(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(580 + look as u32));
    for (y, high, count) in [(0.09, 0.115, 3), (0.27, 0.10, 3)] {
        let wide = 1.0 / count as f32;
        for k in 0..count {
            let x = -0.5 + (k as f32 + 0.5 + if y > 0.2 { 0.28 } else { 0.0 }) * wide + c.range(-0.03, 0.03);
            let at = v(x.min(0.42), y + c.range(-0.015, 0.015), c.range(-0.02, 0.02));
            let size = v(wide * c.range(0.52, 0.62), high * c.range(0.95, 1.15), c.range(0.115, 0.145));
            boulder(&mut s, &mut c, at, size, 9, 6, Paint::Tomb);
        }
    }
    for _ in 0..46 {
        let at = v(c.range(-0.5, 0.5), c.range(0.33, 0.385), c.range(-0.10, 0.12));
        s.leaf(at, (Vec3::Y * 0.4 + c.direction()) * 0.05, 0.045, Vec3::Y, Paint::Moss, (0.1, c.range(0.4, 0.9)));
    }
    s
}

/// What has fallen from the trees in many years, for one tile. Half of the tiles have more moss, so that
/// they can be told apart.
pub fn litter(look: usize, light: bool) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(600 + look as u32 + if light { 10 } else { 0 }));
    for _ in 0..if light { 64 } else { 30 } {
        let at = v(c.range(-0.5, 0.5), c.range(0.006, 0.02), c.range(-0.5, 0.5));
        let along = polar(c.range(0.0, TAU), 1.0, c.range(-0.05, 0.35)) * c.range(0.05, 0.10);
        let up = (Vec3::Y + c.direction() * 0.25).normalize();
        let shade = c.range(0.15, 0.75);
        s.leaf(at, along, 0.045, up, if c.unit() < 0.8 { Paint::Dead } else { Paint::Rust }, (shade, shade + 0.2));
    }
    for _ in 0..if light { 22 } else { 80 } {
        let at = v(c.range(-0.5, 0.5), 0.0, c.range(-0.5, 0.5));
        let along = v(c.range(-0.6, 0.6), 1.0, c.range(-0.6, 0.6)) * c.range(0.03, 0.09);
        s.leaf(at, along, 0.02, (Vec3::Y * 2.0 + along).normalize(), if light { Paint::Yew } else { Paint::Moss }, (0.05, c.range(0.3, 0.75)));
    }
    if look % 2 == 0 {
        let from = v(c.range(-0.3, 0.3), 0.012, c.range(-0.3, 0.3));
        let along = polar(c.range(0.0, TAU), 0.24, 0.01);
        s.rod(from, from + along, (0.011, 0.005), 5, Paint::Thorn, (0.2, 1.0));
        s.rod(from + along * 0.45, from + along * 0.7 + along.cross(Vec3::Y) * 0.4, (0.007, 0.003), 4, Paint::Thorn, (0.2, 1.0));
    }
    s
}

/// One of those that stand around the board, high and with a dense crown.
pub fn old_tree(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(620 + look as u32));
    let height = 2.1 + 0.4 * look as f32;
    let phase = look as f32 * 2.3;
    let path = [(Vec3::ZERO, 0.42), (v(0.0, 0.22, 0.0), 0.29), (v(0.08, height * 0.5, 0.03), 0.21), (v(-0.02, height, 0.0), 0.12)];
    s.tube(&path, 24, |a, t| 1.0 + 0.2 * (a * 5.0 + phase).cos() * (1.0 - t).powi(2) + 0.05 * (a * 11.0).sin(), |u, _, _, n| (Paint::Gloom, bark(n, u, 11.0)));
    for k in 0..6 {
        let angle = k as f32 * 1.05 + phase;
        let from = v(0.0, height * c.range(0.55, 0.95), 0.0);
        let to = polar(angle, c.range(0.7, 1.0), height + c.range(0.0, 0.3));
        s.tube(&[(from, 0.08), (from.lerp(to, 0.5) + Vec3::Y * 0.1, 0.05), (to, 0.015)], 7, |_, _| 1.0, |u, _, _, n| (Paint::Gloom, bark(n, u, 3.0)));
        let size = c.range(0.42, 0.56);
        foliage(&mut s, &mut c, to, v(size, size * 0.6, size), 210, 0.2, Paint::Yew);
    }
    foliage(&mut s, &mut c, Vec3::Y * (height + 0.4), v(0.6, 0.42, 0.6), 260, 0.2, Paint::Yew);
    s
}

/// Somebody was laid to rest here.
pub fn grave(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(640 + look as u32));
    let turn = Quat::from_rotation_z([0.10, -0.14][look % 2]) * Quat::from_rotation_x(-0.10);
    if look == 0 {
        let outline: Vec<(f32, f32)> = std::iter::once((0.19, 0.0))
            .chain((0..=8).map(|k| (k as f32 / 8.0 * PI).sin_cos()).map(|(sin, cos)| (0.19 * cos, 0.42 + 0.17 * sin)))
            .chain([(-0.19, 0.0)])
            .collect();
        let at = |(x, y): (f32, f32), z: f32| turn * v(x, y, z);
        for z in [0.05, -0.05f32] {
            let mut face: Vec<Vec3> = outline.iter().map(|p| at(*p, z)).collect();
            if z < 0.0 {
                face.reverse();
            }
            s.flat(&face, Paint::Tomb, 0.6);
        }
        for pair in outline.windows(2) {
            s.flat(&[at(pair[0], 0.05), at(pair[0], -0.05), at(pair[1], -0.05), at(pair[1], 0.05)], Paint::Tomb, 0.85);
        }
        // A cross, cut into it.
        s.cuboid(turn * v(0.0, 0.40, 0.052), v(0.012, 0.09, 0.003), turn, Paint::Hollow, (0.0, 0.6));
        s.cuboid(turn * v(0.0, 0.43, 0.052), v(0.05, 0.012, 0.003), turn, Paint::Hollow, (0.0, 0.6));
    } else {
        s.brick(turn * v(0.0, 0.30, 0.0), v(0.055, 0.32, 0.05), 0.012, turn, Paint::Tomb, (0.1, 0.9));
        s.brick(turn * v(0.0, 0.42, 0.0), v(0.19, 0.055, 0.045), 0.012, turn, Paint::Tomb, (0.1, 0.9));
    }
    for _ in 0..24 {
        let at = v(c.range(-0.25, 0.25), 0.0, c.range(-0.06, 0.2));
        let along = v(c.range(-0.5, 0.5), 1.0, c.range(-0.3, 0.6)) * c.range(0.05, 0.14);
        s.leaf(at, along, 0.022, (Vec3::Y + along).normalize(), Paint::Yew, (0.1, c.range(0.4, 0.9)));
    }
    s
}

/// The stems of a few mushrooms, and their caps, which glow.
pub fn mushrooms(caps: bool) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(660));
    for k in 0..6 {
        let at = polar(k as f32 * 1.9, 0.05 + 0.045 * k as f32, 0.0);
        let (size, bend) = (c.range(0.6, 1.25), c.direction() * 0.02);
        let top = at + v(bend.x, 0.17 * size, bend.z);
        if caps {
            let cap = [(0.0, -0.012), (0.066, -0.016), (0.060, 0.018), (0.034, 0.046), (0.0, 0.056)].map(|(r, y)| (r * size, y * size));
            let mut cap_shape = Shape::default();
            cap_shape.turned(&cap, 12, |_, _, _, n| (Paint::Mould, lit(0.3, 1.0, n)));
            s.add(&cap_shape, Transform::from_translation(top));
        } else {
            s.rod(at, top, (0.020 * size, 0.013 * size), 7, Paint::Bone, (0.1, 0.7));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..3 {
            for (name, shape) in [("trunk", trunk(look)), ("canopy", canopy(look)), ("thicket", thicket(look)), ("wall", wall(look)), ("tree", old_tree(look))] {
                shape.check(name);
            }
        }
        for (name, shape) in [
            ("eyes", eyes()), ("stakes", stakes()), ("litter", litter(0, true)), ("moss", litter(1, false)),
            ("grave", grave(0)), ("cross", grave(1)), ("stems", mushrooms(false)), ("caps", mushrooms(true)),
        ] {
            shape.check(name);
        }
    }
}
