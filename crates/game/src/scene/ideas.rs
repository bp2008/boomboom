//! What the experiments and the graveyard bring along, modelled with [`Shape`]: holes, turtle shells,
//! eggs and mommets. Those that walk are in [`super::creatures`], and what belongs to a feast in [`super::feast`].

use super::{
    Chance,
    creatures::{self, Limb},
    feast, foes,
    graveyard,
    kit::Metal,
    perils,
    models::{STILL, boulder, polar, v},
    shape::{Paint, Shape, lit, on_ball},
};
use crate::hud;
use bevy::prelude::*;
use boomboom_rules::MAX_PLAYERS;
use std::f32::consts::{PI, TAU};

/// How much further towards the viewer something appears for every unit that it is below the ground, as the camera
/// looks down at 60 degrees.
const SLANT: f32 = 0.577;
/// Just above the ground.
pub const SKIN_DEEP: f32 = 0.014;

/// The torn edge of a hole, by angle.
fn edge(look: usize) -> impl Fn(f32) -> f32 {
    let phase = look as f32 * 1.9;
    move |a: f32| 0.435 + 0.020 * (a * 3.0 + phase).sin() + 0.014 * (a * 7.0 + phase * 2.0).sin() + 0.012 * (a * 13.0 + phase).cos()
}

/// A hole in the ground. There can be nothing below that, so it is a picture of a hole, painted as the camera sees
/// it: at each place, how far down one would look at the wall on the far side.
pub fn pit(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(800 + look as u32));
    let edge = edge(look);
    let depth = |p: Vec3| {
        let mut deep = 0.0;
        while deep < 1.6 {
            // The place that is so far down, and seen here.
            let z = p.z - deep * SLANT;
            if Vec2::new(p.x, z).length() > edge(z.atan2(p.x)) {
                break;
            }
            deep += 0.02;
        }
        deep
    };
    s.sheet(
        44,
        22,
        |u, t| {
            let a = if u >= 1.0 { 0.0 } else { u * TAU };
            polar(a, edge(a) * (1.0 - t), SKIN_DEEP)
        },
        |_, _, p, _| {
            let deep = depth(p);
            let layers = 0.10 * (deep * 30.0 + (p.x * 9.0).sin()).sin() + 0.06 * (p.x * 37.0).sin();
            (Paint::Bark, ((0.95 - deep * 1.35 + layers) * (1.0 - deep / 1.0).max(0.0)).max(0.0))
        },
    );
    // Nothing at all at the bottom.
    let centre = v(0.0, SKIN_DEEP + 0.003, 0.17);
    s.sheet(24, 1, |u, t| centre + polar(if u >= 1.0 { 0.0 } else { u * TAU }, 1.0 - t, 0.0) * v(0.27, 1.0, 0.20), |_, _, _, _| (Paint::Hollow, 0.0));
    // What is left of the ground around it.
    for k in 0..15 {
        let a = k as f32 / 15.0 * TAU + c.range(-0.15, 0.15);
        let size = c.range(0.030, 0.062);
        boulder(&mut s, &mut c, polar(a, edge(a) + 0.012, size * 0.25), v(size * 1.3, size * 0.7, size), 7, 4, Paint::Stone);
    }
    s
}

/// The ground is about to break.
pub fn cracks(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(820 + look as u32));
    let mut crack = |s: &mut Shape, from: Vec3, angle: f32, long: f32, wide: f32| {
        let (mut at, mut angle) = (from, angle);
        let mut places = vec![];
        for k in 0..5 {
            let wide = wide * (1.0 - k as f32 / 5.0);
            let side = polar(angle + PI / 2.0, wide, 0.0);
            places.push((at, side));
            at += polar(angle, long / 5.0, 0.0);
            angle += c.range(-0.75, 0.75);
        }
        places.push((at, Vec3::ZERO));
        for pair in places.windows(2) {
            let [(a, x), (b, y)] = [pair[0], pair[1]];
            s.flat(&[a - x, a + x, b + y, b - y], Paint::Hollow, 0.0);
        }
        places[2].0
    };
    for k in 0..6 {
        let angle = k as f32 * TAU / 6.0 + look as f32 * 0.7;
        let from = polar(angle, 0.03, SKIN_DEEP);
        let fork = crack(&mut s, from, angle, 0.47, 0.024);
        crack(&mut s, fork, angle + if k % 2 == 0 { 0.9 } else { -0.9 }, 0.24, 0.012);
    }
    s
}

/// Half of a turtle's shell, or a little more, with the plates it is made of.
pub fn shell(radii: Vec3) -> Shape {
    let mut s = Shape::default();
    let plates: Vec<Vec3> = std::iter::once(Vec3::Y)
        .chain((0..6).map(|k| polar(k as f32 * TAU / 6.0, 0.78, 0.62).normalize()))
        .chain((0..12).map(|k| polar((k as f32 + 0.5) * TAU / 12.0, 1.0, 0.08).normalize()))
        .collect();
    s.sheet(
        60,
        16,
        |u, t| on_ball(u, 0.48 + 0.52 * t) * radii,
        |u, t, _, _| {
            let d = on_ball(u, 0.48 + 0.52 * t);
            let mut near: Vec<f32> = plates.iter().map(|p| p.dot(d)).collect();
            near.sort_by(|a, b| b.total_cmp(a));
            // How far it is from the next plate, and from the middle of its own.
            let (gap, off) = (near[0] - near[1], 1.0 - near[0]);
            (Paint::Green8, if gap < 0.030 { 0.0 } else { 0.95 - off * 3.0 })
        },
    );
    let rim: Vec<(Vec3, f32)> = (0..=36).map(|k| (polar(k as f32 / 36.0 * TAU, 1.0, 0.0) * v(radii.x, 1.0, radii.z), 0.12 * radii.y.min(radii.x))).collect();
    s.tube(&rim, 7, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.2, 1.0, n)));
    s
}

/// What makes a bomb an armored one: thick plates of polished metal all around it, held by rivets. As large as the
/// bomb is, with its middle at the origin and a hole for the fuse.
pub fn armor() -> Shape {
    const OUTSIDE: f32 = 0.385;
    let mut s = Shape::default();
    // The seams between the plates are dark.
    s.ball(Vec3::ZERO, Vec3::splat(0.352), STILL, 14, Paint::Coal, (0.0, 0.25));
    let mut plate = |around: (f32, f32), up: (f32, f32), fine: (usize, usize), rivets: bool| {
        // Straight up from the seam, a slanted edge, and then flat.
        let inset = |t: f32, n: usize, wide: f32| {
            let k = (t * n as f32).round() as usize;
            let edge = 0.026 / wide;
            match k {
                0 | 1 => 0.25 * edge * k as f32,
                _ if k + 1 >= n => 1.0 - 0.25 * edge * (n - k) as f32,
                _ => edge + (1.0 - 2.0 * edge) * (k - 2) as f32 / (n - 4) as f32,
            }
        };
        let middle = std::f32::consts::PI * (up.0 + up.1) / 2.0;
        let wide = ((around.1 - around.0) * TAU * middle.sin(), (up.1 - up.0) * std::f32::consts::PI);
        let is_edge = |t: f32, n: usize| { let k = (t * n as f32).round() as usize; (k == 0 || k == n, k == 1 || k + 1 == n) };
        s.sheet(
            fine.0,
            fine.1,
            |u, t| {
                let ((a, b), (c, d)) = (is_edge(u, fine.0), is_edge(t, fine.1));
                let r = if a || c { 0.345 } else if b || d { OUTSIDE - 0.010 } else { OUTSIDE };
                on_ball(around.0.lerp(around.1, inset(u, fine.0, wide.0)).fract(), up.0.lerp(up.1, inset(t, fine.1, wide.1))) * r
            },
            |_, _, _, n| (Paint::Silver, lit(0.35, 1.0, n)),
        );
        if rivets {
            for (u, t) in [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
                let off = |t: f32, wide: f32| if t == 0.0 { 0.15 / wide } else { 1.0 - 0.15 / wide };
                let at = on_ball(around.0.lerp(around.1, off(u, wide.0)).fract(), up.0.lerp(up.1, off(t, wide.1)));
                s.ball(at * OUTSIDE, v(0.022, 0.013, 0.022), Quat::from_rotation_arc(Vec3::Y, at), 4, Paint::Silver, (0.2, 1.0));
            }
        }
    };
    for (low, high, count, turned) in [(0.05, 0.34, 5, 0.0), (0.34, 0.64, 7, 0.25), (0.64, 0.91, 5, 0.6)] {
        for k in 0..count {
            let at = |k: f32| (k + turned) / count as f32;
            plate((at(k as f32), at(k as f32 + 1.0)), (low, high), (10, 9), true);
        }
    }
    // A collar around the cap.
    let ring: Vec<(Vec3, f32)> = (0..=24).map(|k| (polar(round_turn(k as f32 / 24.0), 0.118, 0.362), 0.024)).collect();
    s.tube(&ring, 8, |_, _| 1.0, |_, _, _, n| (Paint::Silver, lit(0.2, 1.0, n)));
    s
}

/// As an angle that is exactly the same at both ends.
fn round_turn(u: f32) -> f32 {
    if u >= 1.0 { 0.0 } else { u * TAU }
}

/// A bunker buster: no ball, but a machine that stands on its drill, with its fins up. The ground is where the drill
/// ends and its body begins.
pub fn buster() -> Shape {
    let mut s = Shape::default();
    let round = |u: f32| if u >= 1.0 { 0.0 } else { u * TAU };
    s.sheet(
        36,
        18,
        |u, t| {
            let r = 0.185 * t.powf(0.8) * (1.0 + 0.16 * (round(u) - t * 17.0).sin());
            polar(round(u), r, 0.36 * t - 0.36)
        },
        |u, t, _, n| (Paint::Chrome, lit(0.1, 0.75, n) + 0.3 * (u * TAU - t * 17.0).sin()),
    );
    // The motor, with bolts.
    s.turned(&[(0.0, -0.01), (0.225, -0.01), (0.24, 0.02), (0.24, 0.10), (0.215, 0.13), (0.0, 0.13)], 32, |_, _, _, n| (Paint::Coal, lit(0.2, 0.9, n)));
    for k in 0..8 {
        s.ball(polar(k as f32 / 8.0 * TAU, 0.238, 0.06), Vec3::splat(0.026), STILL, 5, Paint::Chrome, (0.2, 1.0));
    }
    // Its body, striped like everything that people should keep away from.
    let body = |t: f32| (0.185 - 0.075 * ((t - 0.72) / 0.28).max(0.0).powi(2), 0.12 + 0.58 * t);
    s.sheet(48, 12, |u, t| polar(round(u), body(t).0, body(t).1), |_, _, _, n| (Paint::Yellow, lit(0.2, 1.0, n)));
    // Slanted bands right on top of it.
    for k in 0..5 {
        let start = k as f32 / 5.0;
        s.sheet(
            5,
            10,
            |u, t| {
                let (r, y) = body(0.04 + 0.62 * t);
                polar((start + 0.10 * u + 0.17 * t) * TAU, r + 0.004, y)
            },
            |_, _, _, n| (Paint::Hollow, lit(0.0, 0.9, n)),
        );
    }
    s.turned(&[(0.0, 0.69), (0.120, 0.69), (0.128, 0.71), (0.110, 0.77), (0.06, 0.80), (0.0, 0.80)], 24, |_, _, _, n| (Paint::Red8, lit(0.1, 1.0, n)));
    // Four fins, which stick out far enough to be seen from above.
    for k in 0..4 {
        let a = (k as f32 + 0.5) * PI / 2.0;
        let (out, side) = (polar(a, 1.0, 0.0), polar(a + PI / 2.0, 0.016, 0.0));
        let outline = [(0.13, 0.38), (0.36, 0.66), (0.36, 0.86), (0.13, 0.70)].map(|(r, y)| out * r + Vec3::Y * y);
        for (flip, along) in [(false, side), (true, -side)] {
            let mut face = outline.map(|p| p + along);
            if flip {
                face.reverse();
            }
            s.flat(&face, Paint::Red8, 0.75);
        }
        for i in 0..4 {
            let (p, q) = (outline[i], outline[(i + 1) % 4]);
            s.flat(&[p - side, q - side, q + side, p + side], Paint::Red8, 1.0);
        }
    }
    s
}

/// Something waits in there. Wet leather over ribs, open at the top like a mouth with four lips, and the fingers of
/// what is inside already hold on to them. It is no plant, so nothing about it is green, and it grows out of black
/// tubes instead of the ground.
pub fn egg() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(840));
    let round = |u: f32| if u >= 1.0 { 0.0 } else { u * TAU };
    // How wide it is at this height, from 0 to 1. Widest far below the middle.
    let wide = |t: f32| 0.29 * (1.0 - (1.0 - (t / 0.30).min(1.0)).powi(2) * 0.42) * (1.0 - 0.52 * ((t - 0.30) / 0.70).max(0.0).powf(1.7));
    const TALL: f32 = 0.74;
    s.sheet(
        44,
        18,
        |u, t| {
            let a = round(u);
            let ribs = 0.045 * (a * 9.0 + 0.7 * (t * 7.0).sin()).sin().powi(3) + 0.02 * (a * 4.0 + t * 9.0).sin();
            polar(a, wide(t) * (1.0 + ribs), 0.02 + TALL * t)
        },
        |u, t, _, n| {
            let a = u * TAU;
            // Dark veins that branch their way up, and a red shine through thin skin.
            let vein = (a * 5.0 + 1.6 * (t * 8.0 + a).sin()).sin().abs().min((a * 3.0 - 2.1 * (t * 6.0).sin() + 1.0).sin().abs());
            let skin = lit(0.08, 0.66, n);
            (Paint::Leather, if vein < 0.13 { 0.05 } else { skin })
        },
    );
    // Its throat, as deep as one can look into it.
    let top = 0.02 + TALL;
    s.sheet(
        32,
        4,
        |u, t| polar(round(u), wide(1.0) * (1.0 - t * 0.85), top - 0.13 * t),
        |_, t, _, _| (Paint::Gut, 0.55 - 0.55 * t),
    );
    s.sheet(16, 1, |u, t| polar(round(u), wide(1.0) * 0.16 * (1.0 - t), top - 0.128), |_, _, _, _| (Paint::Hollow, 0.0));
    // Four thick lips, folded back, with a slit in the form of a cross between them.
    for k in 0..4 {
        let middle = (k as f32 + 0.5) * PI / 2.0 + 0.25;
        s.sheet(
            14,
            12,
            |u, t| {
                // Round in both directions: a cushion that bends over the rim.
                let across = (0.5 - u) * 1.34;
                let edge = (1.0 - (2.0 * u - 1.0).powi(4)).max(0.0).sqrt();
                let around = t * TAU;
                let thick = 0.052 * edge + 0.004;
                let (r, y) = (wide(1.0) + 0.028 + (thick * 1.25) * around.cos(), top + 0.035 * edge + thick * around.sin());
                polar(middle + across, r, y)
            },
            // Only its inside is raw. From outside it is the same skin, or it would look like the petals of a flower.
            |_, _, p, n| if Vec2::new(p.x, p.z).length() < wide(1.0) + 0.012 { (Paint::Gut, lit(0.0, 0.55, n)) } else { (Paint::Leather, lit(0.05, 0.7, n)) },
        );
    }
    // Eight long fingers with knuckles come out between them.
    for k in 0..8 {
        let a = (k as f32 / 8.0) * TAU + 0.25 + if k % 2 == 0 { 0.13 } else { -0.13 };
        let long = c.range(0.85, 1.15);
        let bend = c.range(-0.14, 0.14);
        let joints = [(0.05, -0.08), (0.10, 0.075), (0.175, 0.105 * long), (0.235, 0.02), (0.262, -0.10 * long)];
        let path: Vec<Vec3> = joints.iter().enumerate().map(|(i, (r, y))| polar(a + bend * i as f32 / 4.0, *r, top + y)).collect();
        for (i, pair) in path.windows(2).enumerate() {
            let thick = 0.021 - 0.003 * i as f32;
            s.rod(pair[0], pair[1], (thick, thick * 0.8), 7, Paint::Flesh, (0.15, 0.95));
            s.ball(pair[1], Vec3::splat(thick * 1.25), STILL, 5, Paint::Flesh, (0.2, 1.0));
        }
    }
    // Black tubes with rings, which it grows out of.
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU + c.range(-0.18, 0.18);
        let (far, high, twist) = (c.range(0.38, 0.46), c.range(0.16, 0.34), c.range(-0.5, 0.5));
        let path: Vec<(Vec3, f32)> = (0..=14)
            .map(|j| {
                let t = j as f32 / 14.0;
                let r = far + (wide(high / TALL) - far) * t.powf(0.6);
                (polar(a + twist * t, r, 0.02 + high * t * t), 0.040 * (1.0 - 0.55 * t) * (1.0 + 0.24 * (j % 2) as f32))
            })
            .collect();
        s.tube(&path, 7, |_, _| 1.0, |_, _, _, n| (Paint::Carapace, lit(0.05, 0.95, n)));
    }
    s
}

/// A doll made of sacking, on a stick, with pins in it.
pub fn mommet() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(860));
    let cloth = |u: f32, t: f32, n: Vec3| (Paint::Straw, lit(0.15, 0.9, n) + 0.09 * (u * 90.0).sin() * (t * 60.0).sin());
    s.rod(v(0.0, 0.0, -0.05), v(0.0, 0.9, -0.05), (0.030, 0.026), 7, Paint::Bark, (0.1, 0.9));
    s.rod(v(-0.40, 0.55, -0.05), v(0.40, 0.55, -0.05), (0.024, 0.024), 7, Paint::Bark, (0.1, 0.9));
    s.tube(&[(v(0.0, 0.16, 0.0), 0.0), (v(0.0, 0.18, 0.0), 0.17), (v(0.0, 0.34, 0.0), 0.185), (v(0.0, 0.50, 0.0), 0.15), (v(0.0, 0.60, 0.0), 0.07), (v(0.0, 0.62, 0.0), 0.0)], 24, |a, _| 1.0 + 0.04 * (a * 4.0).sin(), |u, t, _, n| cloth(u, t, n));
    for side in [-1.0, 1.0] {
        s.tube(&[(v(side * 0.10, 0.52, 0.0), 0.075), (v(side * 0.24, 0.56, 0.0), 0.068), (v(side * 0.37, 0.55, 0.0), 0.075), (v(side * 0.38, 0.55, 0.0), 0.0)], 14, |_, _| 1.0, |u, t, _, n| cloth(u, t, n));
        s.tube(&[(v(side * 0.09, 0.24, 0.0), 0.085), (v(side * 0.12, 0.08, 0.03), 0.075), (v(side * 0.12, 0.02, 0.04), 0.080), (v(side * 0.12, 0.01, 0.04), 0.0)], 14, |_, _| 1.0, |u, t, _, n| cloth(u, t, n));
        // Straw comes out of it.
        for _ in 0..9 {
            let along = (Vec3::X * side + c.direction() * 0.7) * c.range(0.05, 0.10);
            s.leaf(v(side * 0.37, 0.55, 0.0), along, 0.012, Vec3::Y, Paint::Yellow, (0.2, c.range(0.5, 1.0)));
        }
        // Eyes: a cross of thread, and a button.
        for turn in [-0.8, 0.8] {
            if side < 0.0 {
                s.brick(v(side * 0.075, 0.76, 0.170), v(0.040, 0.009, 0.008), 0.002, Quat::from_rotation_z(turn), Paint::Hollow, (0.0, 0.6));
            }
        }
        if side > 0.0 {
            s.ball(v(side * 0.075, 0.76, 0.165), v(0.040, 0.040, 0.018), STILL, 6, Paint::Berry, (0.1, 1.0));
        }
    }
    s.sheet(28, 14, |u, t| v(0.0, 0.74, 0.0) + on_ball(u, t) * v(0.19, 0.175, 0.175), |u, t, _, n| cloth(u, t, n));
    s.brick(v(0.0, 0.665, 0.165), v(0.075, 0.007, 0.008), 0.002, STILL, Paint::Hollow, (0.0, 0.6));
    for k in 0..4 {
        s.brick(v(-0.055 + 0.037 * k as f32, 0.665, 0.170), v(0.005, 0.022, 0.006), 0.002, STILL, Paint::Hollow, (0.0, 0.6));
    }
    // The heart is where it hurts.
    s.ball(v(0.045, 0.45, 0.145), v(0.045, 0.045, 0.02), STILL, 6, Paint::Berry, (0.2, 1.0));
    for (at, from, paint) in [
        (v(0.045, 0.45, 0.15), v(0.13, 0.56, 0.36), Paint::Berry),
        (v(-0.06, 0.32, 0.17), v(-0.20, 0.40, 0.36), Paint::Violet),
        (v(-0.05, 0.86, 0.08), v(-0.16, 1.06, 0.20), Paint::Yellow),
    ] {
        s.rod(at, from, (0.006, 0.006), 5, Paint::Chrome, (0.4, 1.0));
        s.ball(from, Vec3::splat(0.026), STILL, 6, paint, (0.3, 1.0));
    }
    s
}

/// Ready to be used.
pub struct Looks {
    /// The chart of paints, as it is indoors: neither rain nor snow stay on it.
    pub painted: Metal,
    /// The same without a shine, since a hole that shines is none.
    pub dull: Metal,
    pub pits: Vec<Handle<Mesh>>,
    pub cracks: Vec<Handle<Mesh>>,
    /// The signs on the cursed stones, and what makes them glow.
    pub curses: Vec<Handle<Mesh>>,
    pub cursed: Metal,
    /// For the back of a player.
    pub shell: Handle<Mesh>,
    /// Goes around a bomb.
    pub armor: Handle<Mesh>,
    pub buster: Handle<Mesh>,
    pub egg: Handle<Mesh>,
    pub mommet: Handle<Mesh>,
    /// What belongs to a feast.
    pub dishes: feast::Dishes,
    /// In the colours of the players, by slot.
    pub sheets: Vec<Metal>,
    /// Somebody who is half a ghost, and the skin and the eyes of somebody who is dead.
    pub spectre: Metal,
    pub rotten: Metal,
    pub dead_eyes: Metal,
    /// By [`boomboom_rules::NpcKind`]: the parts, and where they are at rest.
    pub bodies: Vec<Vec<(Handle<Mesh>, Limb, Transform)>>,
    pub boss: Vec<(Handle<Mesh>, Limb, Transform)>,
    /// The one that leads the pirates.
    pub captain: Vec<(Handle<Mesh>, Limb, Transform)>,
    pub perils: perils::Props,
}

impl Looks {
    pub fn new(meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, painted: &Metal) -> Self {
        let mut glow = |r: f32, g: f32, b: f32, base: f32, strength: f32| {
            mats.add(StandardMaterial {
                base_color: Color::linear_rgb(r * base, g * base, b * base),
                emissive: LinearRgba::rgb(r, g, b) * strength,
                emissive_exposure_weight: 1.0,
                perceptual_roughness: 0.6,
                ..default()
            })
        };
        let cursed = glow(0.10, 1.0, 0.22, 0.0, 520.0);
        let sheets = (0..MAX_PLAYERS)
            .map(|slot| {
                let c = Color::srgb(hud::COLOURS[slot][0], hud::COLOURS[slot][1], hud::COLOURS[slot][2]).to_linear();
                glow(c.red, c.green, c.blue, 0.8, 34.0)
            })
            .collect();
        let dead_eyes = glow(0.85, 1.0, 0.45, 0.2, 170.0);
        let spectre = mats.add(StandardMaterial {
            base_color: Color::linear_rgba(0.55, 0.75, 1.0, 0.26),
            emissive: LinearRgba::rgb(0.30, 0.50, 1.0) * 26.0,
            emissive_exposure_weight: 1.0,
            perceptual_roughness: 0.5,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        let rotten = mats.add(StandardMaterial { base_color: Color::srgb(0.40, 0.55, 0.33), perceptual_roughness: 0.75, ..default() });
        let dishes = feast::Dishes::new(meshes, mats, painted);
        let perils = perils::Props::new(meshes, mats, painted);
        let mut mesh = |shape: Shape| meshes.add(shape.finish());
        let mut dull = mats.get(painted).expect("the paint is there").clone();
        dull.reflectance = 0.0;
        let dull = mats.add(dull);
        Looks {
            painted: painted.clone(),
            dull,
            pits: (0..3).map(|k| mesh(pit(k))).collect(),
            cracks: (0..3).map(|k| mesh(cracks(k))).collect(),
            curses: (0..3).map(|k| mesh(graveyard::curse(k))).collect(),
            cursed,
            shell: mesh(shell(v(0.31, 0.24, 0.35))),
            armor: mesh(armor()),
            buster: mesh(buster()),
            egg: mesh(egg()),
            mommet: mesh(mommet()),
            dishes,
            sheets,
            spectre,
            rotten,
            dead_eyes,
            captain: foes::captain().into_iter().map(|(shape, limb, at)| (mesh(shape), limb, at)).collect(),
            perils,
            boss: super::invaders::boss().into_iter().map(|(shape, limb, at)| (mesh(shape), limb, at)).collect(),
            bodies: creatures::bodies().into_iter().map(|parts| parts.into_iter().map(|(shape, limb, at)| (mesh(shape), limb, at)).collect()).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for look in 0..3 {
            pit(look).check("pit");
            cracks(look).check("cracks");
        }
        for (name, shape) in [("shell", shell(Vec3::splat(0.4))), ("armor", armor()), ("buster", buster()), ("egg", egg()), ("mommet", mommet())] {
            shape.check(name);
        }
    }

    /// Or there would be nothing to see.
    #[test]
    fn holes_face_up() {
        for look in 0..3 {
            assert!(cracks(look).faces_up() > 0.99 && pit(look).faces_up() > 0.7, "{} {}", cracks(look).faces_up(), pit(look).faces_up());
        }
    }
}
