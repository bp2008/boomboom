//! The dragon at the end of the keep, which is far too large for the board: it lies on its hoard with lava all around it,
//! and puts its head over whoever it wants to burn. Its neck bends as its head goes, and so do the arm that it strikes
//! with and the tail that it sweeps the shore with, so all of these are made of many pieces.

use super::{
    foes::wing,
    fx::{EMBER, Fx},
    kit::{Kit, Metal},
    models::{STILL, v},
    shape::{Paint, Shape, lit, on_ball},
    stage::{Stage, solid},
};
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{Area, CLAW_RESTS_MS, Dir, Strike, StrikeKind, World as Rules};
use std::f32::consts::PI;

/// How many pieces its neck has, and where that begins, from the middle of its body.
const RINGS: usize = 17;
const CHEST: Vec3 = Vec3::new(0.0, 2.15, 1.15);
/// The middle of its body, in tiles, and how much larger it is than its models.
const LAIR: Vec2 = Vec2::new(13.0, 13.0);
const SIZE: f32 = 1.16;
/// The same for the arm that it strikes with, and for its tail.
const ARM: usize = 11;
const TAIL: usize = 20;

fn even(_: f32, _: f32) -> f32 {
    1.0
}
/// Scales in rows: how high each is, from 0 at its edges to 1.
fn scale_at(u: f32, t: f32, across: f32, along: f32) -> f32 {
    let row = (t * along).floor();
    let (x, y) = ((u * across + 0.5 * (row % 2.0)).fract() - 0.5, (t * along).fract());
    (1.0 - x * x * 3.4 - (y - 0.35).powi(2) * 1.7).clamp(0.0, 1.0)
}
/// Each is darker at its edges, and some are darker than others.
fn scales(u: f32, t: f32, n: Vec3, across: f32, along: f32) -> (Paint, f32) {
    let row = (t * along).floor();
    let which = ((u * across + 0.5 * (row % 2.0)).floor() * 12.9 + row * 78.2).sin().abs();
    let high = scale_at(u, t, across, along);
    (Paint::Drake, (lit(0.06, 0.92, n) * (0.30 + 0.62 * high.powf(0.7)) + 0.12 * which * high).clamp(0.0, 1.0))
}

/// The same path with more steps in between, for finer paint.
fn fine(path: &[(Vec3, f32)], steps: usize) -> Vec<(Vec3, f32)> {
    let mut all: Vec<(Vec3, f32)> = path.windows(2).flat_map(|w| (0..steps).map(move |k| k as f32 / steps as f32).map(move |t| (w[0].0.lerp(w[1].0, t), w[0].1.lerp(w[1].1, t)))).collect();
    all.extend(path.last());
    all
}
fn scaly(s: &mut Shape, at: Vec3, radii: Vec3) {
    s.sheet(64, 40, |u, t| at + on_ball(u, t) * radii * (1.0 + 0.035 * scale_at(u, t, 12.0, 9.0)), |u, t, _, n| scales(u, t, n, 12.0, 9.0));
}

/// Where an arm begins.
fn joint(side: f32) -> Vec3 {
    v(side * 1.40, 1.90, 0.70)
}
/// An arm that it rests on, with an elbow that points outwards, and claws on the edge of its island.
fn foreleg(side: f32) -> Shape {
    let mut s = Shape::default();
    let (shoulder, elbow, wrist) = (joint(side), v(side * 2.35, 1.15, 0.95), v(side * 1.75, 0.42, 2.35));
    s.tube(&fine(&[(shoulder, 0.60), (shoulder.lerp(elbow, 0.5), 0.50), (elbow, 0.36), (elbow.lerp(wrist, 0.5), 0.36), (wrist, 0.26), (wrist + v(0.0, -0.18, 0.14), 0.0)], 10), 40, even, |u, t, _, n| scales(u, t, n, 9.0, 13.0));
    for k in 0..4 {
        let spread = (k as f32 - 1.5) * 0.36;
        let (knuckle, tip) = (wrist + v(spread * 0.9, 0.02, 0.32), wrist + v(spread * 1.5, -0.22, 0.72));
        s.tube(&[(wrist, 0.17), (knuckle, 0.145), (tip, 0.10), (tip + v(0.0, -0.02, 0.04), 0.0)], 9, even, |_, _, _, n| (Paint::Drake, lit(0.1, 1.0, n)));
        s.tube(&[(tip, 0.095), (tip + v(spread * 0.10, 0.04, 0.17), 0.070), (tip + v(spread * 0.12, -0.12, 0.34), 0.0)], 8, even, |_, _, _, n| (Paint::Horn, lit(0.2, 1.0, n)));
    }
    s
}

/// Everything but its neck, head, arms, and wings. It looks at the viewer.
fn torso() -> Shape {
    let mut s = Shape::default();
    s.sheet(168, 84, |u, t| {
        let d = on_ball(u, t) * (1.0 + 0.030 * scale_at(u, t, 28.0, 17.0));
        // Deep in the chest, and thin behind.
        let front = 0.5 + 0.5 * d.z;
        v(0.0, 1.35, -0.6) + d * v(1.35 + 0.45 * front, 1.30 + 0.25 * front, 2.3)
    }, |u, t, p, n| if p.z > 0.4 && p.x.abs() < 0.85 && p.y < 2.5 {
        (Paint::Plate, lit(0.1, 0.95, n) - 0.35 * ((p.y * 4.2).fract() < 0.16) as u8 as f32)
    } else {
        scales(u, t, n, 28.0, 17.0)
    });
    // Spikes along its back.
    for k in 0..12 {
        let t = k as f32 / 11.0;
        let a = 0.55 + 1.75 * t;
        let from = v(0.0, 1.30 + 1.42 * a.sin(), -0.6 + 2.2 * a.cos());
        let high = 0.42 + 0.34 * (t * PI).sin();
        s.spike(from, from + v(0.0, high, -high * 0.55), 0.17, Paint::Horn, (0.1, 1.0));
    }
    for side in [-1.0, 1.0] {
        // Haunches, and hind feet beside them.
        scaly(&mut s, v(side * 1.55, 0.95, -1.35), v(0.80, 1.05, 1.15));
        s.ball(v(side * 1.95, 0.20, -0.35), v(0.36, 0.24, 0.75), Quat::from_rotation_y(side * 0.3), 10, Paint::Drake, (0.0, 0.85));
        let shoulder = joint(side);
        scaly(&mut s, shoulder, v(0.66, 0.74, 0.72));
        // Plates over the shoulders.
        for k in 0..4 {
            let a = 0.4 + 0.42 * k as f32;
            let from = shoulder + v(side * 0.30 * a.cos(), 0.55 * a.sin().max(0.2), -0.45 + 0.34 * k as f32);
            s.spike(from, from + v(side * 0.30, 0.42, -0.12), 0.13, Paint::Horn, (0.1, 1.0));
        }
    }
    s
}

/// A piece of the neck, that goes along z. All are the same, but for their size.
fn ring() -> Shape {
    let mut s = Shape::default();
    s.tube(&fine(&[(v(0.0, 0.0, -0.62), 0.62), (v(0.0, 0.0, -0.40), 0.93), (v(0.0, 0.0, 0.0), 1.0), (v(0.0, 0.0, 0.40), 0.93), (v(0.0, 0.0, 0.62), 0.62)], 4), 48, |a, _| 1.0 + 0.03 * (a * 2.0).cos(), |u, t, p, n| {
        if p.y < -0.45 {
            (Paint::Plate, lit(0.15, 1.0, n) - 0.4 * ((t * 2.0).fract() < 0.14) as u8 as f32)
        } else {
            scales(u, t, n, 11.0, 3.0)
        }
    });
    s.spike(v(0.0, 0.85, 0.15), v(0.0, 1.75, -0.55), 0.27, Paint::Horn, (0.1, 1.0));
    for side in [-1.0, 1.0] {
        s.spike(v(side * 0.66, 0.62, 0.05), v(side * 1.06, 1.05, -0.40), 0.16, Paint::Horn, (0.1, 1.0));
    }
    s
}

/// The hand that it strikes with. Its wrist is at the origin, and its claws reach to the front and down.
fn hand() -> Shape {
    let mut s = Shape::default();
    scaly(&mut s, v(0.0, 0.05, 0.25), v(0.62, 0.34, 0.66));
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.42;
        let way = v(a.sin(), 0.0, a.cos());
        // The outer ones are thumbs, more or less.
        let long = if k == 0 || k == 4 { 0.72 } else { 1.0 };
        let (root, knuckle, tip) = (v(0.0, 0.05, 0.25) + way * 0.42, v(0.0, 0.34, 0.25) + way * 0.92 * long, v(0.0, 0.02, 0.25) + way * 1.32 * long);
        s.tube(&fine(&[(root, 0.24), (knuckle, 0.20), (tip, 0.13), (tip - Vec3::Y * 0.03 + way * 0.05, 0.0)], 5), 16, even, |u, t, _, n| scales(u, t, n, 6.0, 9.0));
        s.tube(&[(tip, 0.125), (tip + way * 0.24 + Vec3::Y * 0.05, 0.095), (tip + way * 0.50 - Vec3::Y * 0.20, 0.0)], 9, even, |_, _, _, n| (Paint::Horn, lit(0.2, 1.0, n)));
        s.spike(knuckle, knuckle + v(way.x * 0.1, 0.30, way.z * -0.1), 0.08, Paint::Horn, (0.1, 1.0));
    }
    s
}
/// What is at the end of its tail: blades around a club.
fn club() -> Shape {
    let mut s = Shape::default();
    scaly(&mut s, v(0.0, 0.0, 0.30), v(0.34, 0.30, 0.55));
    for k in 0..7 {
        let a = PI * 2.0 * k as f32 / 7.0;
        let out = v(a.cos(), a.sin(), 0.0);
        s.spike(v(0.0, 0.0, 0.30) + out * 0.24, v(0.0, 0.0, 0.62) + out * 0.92, 0.13, Paint::Horn, (0.2, 1.0));
    }
    s.spike(v(0.0, 0.0, 0.70), v(0.0, 0.0, 1.55), 0.17, Paint::Horn, (0.2, 1.0));
    s
}

/// From the back of its skull, which is at the origin, to its nose at the front.
fn head() -> Shape {
    let mut s = Shape::default();
    s.sheet(96, 60, |u, t| {
        let d = on_ball(u, t);
        let snout = d.z.max(0.0);
        let thin = 1.0 - 0.46 * snout.powf(0.8);
        // Flat below, where the jaw is, with a hump over the nose.
        let y = if d.y < 0.0 { d.y * 0.30 } else { d.y * (0.62 - 0.26 * snout) };
        v(d.x * 0.68 * thin, y + 0.05 * (1.0 - ((d.z - 0.88) / 0.14).powi(2)).max(0.0), d.z * if d.z > 0.0 { 1.70 } else { 0.55 })
    }, |u, t, _, n| scales(u, t, n, 16.0, 11.0));
    for side in [-1.0, 1.0] {
        // Ridges over the eyes, and from there down to the nose.
        s.tube(&[(v(side * 0.30, 0.55, -0.20), 0.05), (v(side * 0.47, 0.50, 0.22), 0.13), (v(side * 0.40, 0.40, 0.62), 0.11), (v(side * 0.24, 0.32, 1.10), 0.06), (v(side * 0.17, 0.27, 1.45), 0.0)], 10, |_, t| 1.0 + 0.14 * (t * 44.0).sin(), |_, _, _, n| (Paint::Drake, lit(0.15, 1.0, n)));
        s.ball(v(side * 0.47, 0.28, 0.40), v(0.17, 0.14, 0.20), Quat::from_rotation_y(side * 0.7), 10, Paint::Hollow, (0.1, 0.5));
        s.ball(v(side * 0.17, 0.24, 1.55), v(0.085, 0.060, 0.10), STILL, 8, Paint::Hollow, (0.0, 0.4));
        // Horns that sweep back, small ones below them, and what stands out from the cheeks.
        let horn = |s: &mut Shape, path: [Vec3; 4], r: f32| {
            let bend: Vec<(Vec3, f32)> = (0..=14).map(|k| k as f32 / 14.0).map(|t| {
                let [a, b, c, d] = path.map(|p| v(side * p.x, p.y, p.z));
                let (i, j) = (1.0 - t, t);
                (a * i * i * i + b * 3.0 * i * i * j + c * 3.0 * i * j * j + d * j * j * j, r * (1.0 - t).powf(0.8))
            }).collect();
            s.tube(&bend, 11, |_, t| 1.0 + 0.07 * (t * 60.0).sin(), |_, _, _, n| (Paint::Horn, lit(0.1, 1.0, n)));
        };
        horn(&mut s, [v(0.34, 0.42, -0.20), v(0.72, 0.85, -0.70), v(1.15, 0.80, -1.45), v(0.95, 1.45, -1.95)], 0.21);
        horn(&mut s, [v(0.50, 0.22, -0.25), v(0.85, 0.35, -0.55), v(1.05, 0.25, -0.85), v(1.15, 0.45, -1.15)], 0.13);
        horn(&mut s, [v(0.52, 0.02, -0.10), v(0.80, 0.0, -0.30), v(0.90, -0.12, -0.50), v(1.00, -0.05, -0.75)], 0.10);
        // Teeth, some of which are longer.
        for k in 0..10 {
            let z = 0.35 + 0.128 * k as f32;
            let x = side * (0.54 - 0.32 * ((z - 0.2) / 1.45).powf(1.5));
            let long = if [2, 6, 9].contains(&k) { 0.30 } else { 0.17 };
            s.spike(v(x, -0.05, z), v(x * 0.97, -0.05 - long, z + 0.03), 0.050, Paint::Fang, (0.35, 1.0));
        }
    }
    // Small spikes down its forehead.
    for k in 0..6 {
        let z = -0.35 + 0.26 * k as f32;
        let y = 0.56 - 0.055 * (k as f32).powf(1.2);
        s.spike(v(0.0, y, z), v(0.0, y + 0.26 - 0.03 * k as f32, z - 0.20), 0.075, Paint::Horn, (0.1, 1.0));
    }
    s.ball(v(0.0, -0.10, 0.60), v(0.40, 0.05, 0.85), STILL, 10, Paint::Maw, (0.2, 0.9));
    s
}
/// Hinged at the origin, and goes to the front.
fn jaw() -> Shape {
    let mut s = Shape::default();
    s.sheet(60, 30, |u, t| {
        let d = on_ball(u, t);
        let thin = 1.0 - 0.45 * d.z.max(0.0);
        v(d.x * 0.56 * thin, d.y * if d.y > 0.0 { 0.08 } else { 0.24 } - 0.08, 0.62 + d.z * 0.92)
    }, |u, t, p, n| if p.y > -0.06 { (Paint::Maw, lit(0.2, 0.9, n)) } else { scales(u, t, n, 12.0, 7.0) });
    s.tube(&[(v(0.0, 0.0, 0.10), 0.0), (v(0.0, 0.02, 0.25), 0.15), (v(0.0, 0.08, 0.80), 0.14), (v(0.0, 0.05, 1.22), 0.08), (v(0.0, 0.10, 1.40), 0.0)], 10, |a, _| 1.0 - 0.45 * a.sin().abs(), |_, _, _, n| (Paint::Berry, lit(0.2, 1.0, n)));
    for side in [-1.0, 1.0] {
        for k in 0..8 {
            let z = 0.40 + 0.135 * k as f32;
            let x = side * (0.46 - 0.26 * ((z - 0.2) / 1.35).powf(1.6));
            let long = if [1, 5, 7].contains(&k) { 0.25 } else { 0.14 };
            s.spike(v(x, -0.05, z), v(x * 0.97, -0.05 + long, z + 0.02), 0.044, Paint::Fang, (0.35, 1.0));
        }
        s.spike(v(side * 0.30, -0.18, 0.85), v(side * 0.42, -0.46, 0.65), 0.08, Paint::Horn, (0.1, 1.0));
    }
    s.spike(v(0.0, -0.22, 1.30), v(0.0, -0.58, 1.18), 0.09, Paint::Horn, (0.1, 1.0));
    s
}
/// Eyes with narrow pupils.
fn eyes() -> [Shape; 2] {
    let mut all = [Shape::default(), Shape::default()];
    for side in [-1.0, 1.0] {
        let turn = Quat::from_rotation_z(side * -0.65) * Quat::from_rotation_y(side * 0.5);
        // Far enough out to be seen from above.
        all[0].ball(v(side * 0.56, 0.41, 0.42), v(0.150, 0.110, 0.165), turn, 10, Paint::Mould, (1.0, 1.0));
        all[1].ball(v(side * 0.60, 0.46, 0.45), v(0.110, 0.098, 0.034), turn, 8, Paint::Hollow, (0.0, 0.1));
    }
    all
}
/// What can be seen down its throat before it breathes.
fn throat() -> Shape {
    let mut s = Shape::default();
    s.ball(v(0.0, -0.10, 0.25), v(0.40, 0.22, 0.40), STILL, 10, Paint::Mould, (0.8, 1.0));
    s
}

pub struct Looks {
    torso: Handle<Mesh>,
    forelegs: [Handle<Mesh>; 2],
    ring: Handle<Mesh>,
    hand: Handle<Mesh>,
    club: Handle<Mesh>,
    head: Handle<Mesh>,
    jaw: Handle<Mesh>,
    eyes: [Handle<Mesh>; 2],
    throat: Handle<Mesh>,
    wings: [Handle<Mesh>; 2],
    amber: Metal,
    /// Cold, and hotter and hotter.
    fire: [Metal; 4],
}
impl Looks {
    pub fn new(mesh: &mut impl FnMut(Shape) -> Handle<Mesh>, glow: &mut impl FnMut([f32; 3], f32, f32) -> Metal) -> Self {
        Looks {
            torso: mesh(torso()),
            forelegs: [-1.0, 1.0].map(|side| mesh(foreleg(side))),
            ring: mesh(ring()),
            hand: mesh(hand()),
            club: mesh(club()),
            head: mesh(head()),
            jaw: mesh(jaw()),
            eyes: eyes().map(&mut *mesh),
            throat: mesh(throat()),
            wings: [-1.0, 1.0].map(|side| mesh(wing(side, 5.4, 5, Paint::Drake, Paint::Membrane))),
            amber: glow([1.0, 0.62, 0.06], 0.4, 520.0),
            fire: [(0.05, 2.0), (0.2, 160.0), (0.5, 900.0), (0.8, 2600.0)].map(|(base, strength)| glow([1.0, 0.30, 0.04], base, strength)),
        }
    }
}

#[derive(Component)]
pub enum Part {
    Torso,
    /// On the left if this is below zero, and on the right if not.
    Foreleg(f32),
    Wing(f32),
    Ring(usize),
    Arm(usize),
    Hand,
    Tail(usize),
    Club,
    Head,
    Jaw,
    Throat,
    Eyes,
}

/// How it moves, from one frame to the next.
#[derive(Default)]
pub struct Pose {
    /// Where its head is, and its speed.
    head: Vec3,
    look: Vec3,
    jaw: f32,
    /// How far it has spread its wings.
    spread: f32,
    beat: f32,
    heat: f32,
    dying: f32,
    /// Where its hand is, how far it has been stretched out, and the end of its tail.
    hand: Vec3,
    reach: f32,
    tail: Vec3,
    slammed: Option<u32>,
}

pub fn spawn(commands: &mut Commands, stage: &Stage, kit: &Kit, root: Entity) -> Pose {
    let (looks, paint) = (&kit.ideas.perils.dragon, &kit.ideas.painted);
    let base = stage.place(LAIR);
    let mut put = |part: Part, mesh: &Handle<Mesh>| commands.spawn((part, solid(mesh, paint, Transform::from_translation(base)), ChildOf(root))).id();
    put(Part::Torso, &looks.torso);
    put(Part::Foreleg(-1.0), &looks.forelegs[0]);
    put(Part::Foreleg(1.0), &looks.forelegs[1]);
    put(Part::Wing(-1.0), &looks.wings[0]);
    put(Part::Wing(1.0), &looks.wings[1]);
    (0..RINGS).for_each(|k| _ = put(Part::Ring(k), &looks.ring));
    (0..ARM).for_each(|k| _ = put(Part::Arm(k), &looks.ring));
    (0..TAIL).for_each(|k| _ = put(Part::Tail(k), &looks.ring));
    put(Part::Hand, &looks.hand);
    put(Part::Club, &looks.club);
    let head = put(Part::Head, &looks.head);
    commands.entity(head).with_children(|h| {
        h.spawn((Part::Jaw, solid(&looks.jaw, paint, Transform::default())));
        h.spawn((Part::Eyes, solid(&looks.eyes[0], &looks.amber, Transform::default()), NotShadowCaster));
        h.spawn((Part::Eyes, solid(&looks.eyes[1], paint, Transform::default()), NotShadowCaster));
        h.spawn((Part::Throat, solid(&looks.throat, &looks.fire[0], Transform::default()), NotShadowCaster));
    });
    Pose { head: base + v(0.0, 3.6, 3.4), look: Vec3::Z, hand: base + SHOULDER, tail: base + REST, ..default() }
}

/// Where its arm begins, on its right, and where its tail does. Its tail rests around its side.
const SHOULDER: Vec3 = Vec3::new(1.40, 1.9, 0.75);
const RUMP: Vec3 = Vec3::new(0.0, 1.0, -2.4);
const REST: Vec3 = Vec3::new(-3.1, 0.35, 2.1);

/// Where it spits from, and where a spear hits it.
pub fn mouth(stage: &Stage) -> Vec3 {
    stage.place(LAIR) + v(0.0, 5.6, 3.4) * SIZE
}
pub fn heart(stage: &Stage) -> Vec3 {
    stage.place(LAIR) + v(0.0, 2.0, 0.6) * SIZE
}

/// The breath that is about to come, or is there already, and how much of the way to it is over: from 0 to 1 while it
/// breathes in, and then from 1 to 2 for as long as the fire goes on.
fn breath(rules: &Rules) -> Option<(&Strike, f32)> {
    let strike = rules.strikes.iter().filter(|s| s.kind == StrikeKind::Breath && rules.now < s.ends() + 500).min_by_key(|s| s.since)?;
    let (now, length) = (rules.now, strike.ends() + 500 - strike.at);
    let share = if now < strike.at { (now - strike.since) as f32 / (strike.at - strike.since) as f32 } else { 1.0 + (now - strike.at) as f32 / length as f32 };
    (share < 2.0).then_some((strike, share))
}
/// The tiles where an attack begins, right in front of it.
fn first_tiles(area: Area, way: Dir) -> Vec<Vec2> {
    match way {
        Dir::Left | Dir::Right => (area.from.y..=area.to.y).map(|y| Vec2::new(if way == Dir::Left { area.to.x } else { area.from.x } as f32, y as f32)).collect(),
        _ => (area.from.x..=area.to.x).map(|x| Vec2::new(x as f32, area.to.y as f32)).collect(),
    }
}
/// A point of a bent line between four others, and where it goes there.
fn along([a, b, c, d]: [Vec3; 4], t: f32) -> (Vec3, Vec3) {
    let i = 1.0 - t;
    (a * i * i * i + b * 3.0 * i * i * t + c * 3.0 * i * t * t + d * t * t * t, ((b - a) * i * i + (c - b) * 2.0 * i * t + (d - c) * t * t).normalize_or(Vec3::Z))
}
fn length_of(bends: [Vec3; 4], count: usize) -> f32 {
    let point = |k: usize| along(bends, k as f32 / count as f32).0;
    (0..count).map(|k| point(k).distance(point(k + 1))).sum()
}
/// One of the pieces of such a line, that get thinner from one end to the other.
fn piece(bends: [Vec3; 4], k: usize, count: usize, (thick, thin): (f32, f32)) -> Transform {
    let share = (k as f32 + 0.5) / count as f32;
    let (at, way) = along(bends, share);
    let r = thick + (thin - thick) * share.powf(0.8);
    let long = length_of(bends, count) / count as f32 * 1.05;
    Transform::from_translation(at).looking_to(-way, Vec3::Y).with_scale(v(r, r, long.max(r * 0.55)))
}

/// Where the end of its tail is while it sweeps, and how far that has got: it is lifted before that.
fn sweep(stage: &Stage, rules: &Rules) -> Option<(Vec3, f32)> {
    let s = rules.strikes.iter().filter(|s| s.kind == StrikeKind::Tail && rules.now < s.ends() + 250).min_by_key(|s| s.since)?;
    // As far out as it gets, from one end to the other.
    let is_left = (s.area.from.x + s.area.to.x) as f32 / 2.0 < LAIR.x;
    let (from, to) = match s.way {
        Dir::Down => { let x = if is_left { s.area.from.x } else { s.area.to.x } as f32; (Vec2::new(x, s.area.to.y as f32), Vec2::new(x, s.area.from.y as f32)) }
        Dir::Right => (Vec2::new(s.area.from.x as f32, s.area.from.y as f32), Vec2::new(s.area.to.x as f32, s.area.from.y as f32)),
        _ => (Vec2::new(s.area.to.x as f32, s.area.from.y as f32), Vec2::new(s.area.from.x as f32, s.area.from.y as f32)),
    };
    if rules.now < s.at {
        let up = (rules.now - s.since) as f32 / (s.at - s.since) as f32;
        return Some((stage.place(from) + Vec3::Y * (0.6 + 2.6 * (up * PI * 0.55).sin()), 0.0));
    }
    let share = ((rules.now - s.at) as f32 / (s.ends() - s.at).max(1) as f32).min(1.0);
    Some((stage.place(from.lerp(to, share)) + Vec3::Y * 0.42, 1.0))
}

#[allow(clippy::type_complexity)]
pub fn pose(stage: &mut Stage, fx: &mut Fx, rules: &Rules, kit: &Kit, pose: &mut Pose, parts: &mut Query<(&Part, &mut Transform, &mut MeshMaterial3d<StandardMaterial>), Without<super::perils::Moved>>) {
    let Some(coop) = &rules.coop else { return };
    let Some(dragon) = &coop.dragon else { return };
    let is_held = rules.are_foes_held();
    let (dt, t) = if is_held { (0.0, stage.foes_clock) } else { (stage.dt, stage.clock) };
    let base = stage.place(LAIR);
    // Everything below is thought of as if it were as large as its models.
    let grown = |p: Vec3| base + (p - base) * SIZE;
    let shrunk = |p: Vec3| base + (p - base) / SIZE;
    let since = (rules.now - coop.since) as f32 / 1000.0;
    let pain = (1.0 - (rules.now - dragon.hurt_at) as f32 / 700.0).clamp(0.0, 1.0);
    let won = coop.outcome.filter(|o| o.is_won).map(|o| (rules.now - o.at) as f32 / 1000.0);
    let is_angry = dragon.is_angry();
    // It roars at whoever comes in, and before it falls.
    let greeting = (1.0 - ((since - 1.8) / 1.3).powi(2)).max(0.0);
    let roar = greeting.max(won.map_or(0.0, |s| (1.0 - ((s - 0.8) / 0.9).powi(2)).max(0.0)));
    let gust = rules.strikes.iter().find(|s| s.kind == StrikeKind::Gust && rules.now < s.at + 700 && won.is_none());

    // --- Where its head should be, and what it looks at ---
    let idle = base + v(1.7 * (t * 0.43).sin(), 3.75 + 0.22 * (t * 0.9).sin(), 3.1 + 0.35 * (t * 0.61).cos());
    let nearest = rules.players.iter().filter(|p| p.is_alive()).map(|p| shrunk(stage.middle(p.pos))).min_by(|a, b| a.distance(pose.head).total_cmp(&b.distance(pose.head)));
    let (mut to, mut look_at, mut jaw, mut heat, mut speed) = (idle, nearest.unwrap_or(base + v(0.0, 0.0, 12.0)), 0.06 + 0.04 * (t * 1.3).sin(), 0.12, 2.2);
    // It turns to whoever is close, so that one can see whom it has in mind.
    to.x += ((look_at.x - base.x) * 0.22).clamp(-2.2, 2.2);
    let now = breath(rules).filter(|_| won.is_none());
    let spits = rules.strikes.iter().any(|s| s.kind == StrikeKind::LavaBomb && rules.now < s.at - 1_100) && now.is_none() && won.is_none();
    if let Some((strike, share)) = now {
        let tiles = first_tiles(strike.area, strike.way);
        let middle = shrunk(stage.place(tiles.iter().sum::<Vec2>() / tiles.len() as f32));
        let toward = ((middle - base) * v(1.0, 0.0, 1.0)).normalize_or(Vec3::Z);
        look_at = middle + toward * 3.0;
        speed = 4.4;
        if share < 1.0 {
            // Up and back, with more and more fire in its throat.
            to = base + toward * (1.7 - 0.9 * share) + v(0.0, 4.3 + 0.7 * share, 0.6);
            (jaw, heat) = (0.10 + 0.25 * share, 0.2 + 0.8 * share * share);
        } else {
            to = base + toward * 3.7 + v(0.0, 2.75, 0.3);
            (jaw, heat, speed) = (0.85, 1.0, 10.0);
        }
    } else if spits {
        to = base + v(0.0, 5.2, 1.9);
        (look_at, jaw, heat, speed) = (to + v(0.0, 3.0, 4.0), 0.75, 0.9, 7.0);
    } else if let Some(gust) = gust {
        let middle = shrunk(stage.middle(gust.area.middle()));
        let toward = ((middle - base) * v(1.0, 0.0, 1.0)).normalize_or(Vec3::Z);
        to = base + toward * 1.6 + v(0.0, 4.4, 0.8);
        (look_at, jaw, speed) = (middle, 0.4, 5.0);
    }
    if pain > 0.0 && won.is_none() {
        // It draws back from where that came from.
        let away = match dragon.hurt_from { Dir::Left => Vec3::X, Dir::Right => Vec3::NEG_X, _ => Vec3::NEG_Z };
        to += (away * 0.9 + Vec3::Y * 0.5) * pain;
        jaw = jaw.max(0.55 * pain);
    }
    if roar > 0.05 {
        to = to.lerp(base + v(0.0, 5.0, 2.0), roar);
        look_at = look_at.lerp(base + v(0.0, 6.0, 12.0), roar);
        (jaw, speed) = (jaw.max(0.8 * roar), 6.0);
        stage.thump(0.45 * roar);
    }
    if let Some(s) = won.filter(|s| *s > 1.6) {
        // Its neck gives way, and its head comes down on the shore.
        let fall = ((s - 1.6) / 0.9).min(1.0);
        to = base + v(1.6, 5.0 - 4.65 * fall * fall, 2.4 + 2.6 * fall);
        (look_at, jaw, heat, speed) = (to + v(0.5, -0.25, 4.0), 0.32, 0.0, 14.0);
        if pose.dying < 1.0 && fall >= 1.0 {
            pose.dying = 1.0;
            stage.thump(1.0);
            for _ in 0..60 {
                let away = fx.chance.direction() * v(1.0, 0.2, 1.0);
                fx.puff(grown(to) + away * 1.2, away * 3.4 + Vec3::Y * 0.4, 0.45, 1.6, 0.4);
            }
            fx.burst(grown(to) + Vec3::Y, 90, 7.0, EMBER);
        }
    }
    let ease = 1.0 - (-dt * speed).exp();
    pose.head = pose.head.lerp(to, ease);
    pose.look = pose.look.lerp((look_at - pose.head).normalize_or(Vec3::Z), ease).normalize_or(Vec3::Z);
    pose.jaw += (jaw - pose.jaw) * (1.0 - (-dt * 11.0).exp());
    pose.heat += (heat - pose.heat) * (1.0 - (-dt * 7.0).exp());
    let spread = if won.is_some_and(|s| s > 1.6) { 0.0 } else if gust.is_some() { 1.0 } else if roar > 0.1 { 0.9 } else if is_angry { 0.35 } else { 0.18 };
    pose.spread += (spread - pose.spread) * (1.0 - (-dt * if gust.is_some() { 7.0 } else { 3.0 }).exp());
    pose.beat += dt * (1.6 + 5.5 * roar + if gust.is_some() { 13.0 } else if is_angry { 0.9 } else { 0.0 });

    // --- The arm that it strikes with, and its tail ---
    let strike = rules.strikes.iter().filter(|s| s.kind == StrikeKind::Claw && won.is_none()).max_by_key(|s| (rules.now < s.at, s.since));
    let claw = dragon.claw.filter(|_| won.is_none()).map(|(area, until)| (area, (until - rules.now) as f32 / 1000.0));
    let aim = match (strike.filter(|s| rules.now < s.at), claw) {
        (Some(s), _) => {
            // High above it first, and then down at once.
            let left = (s.at - rules.now) as f32 / 1000.0;
            let up = 3.0 * (left / 0.16).min(1.0);
            Some((s.area, up, if left < 0.16 { 60.0 } else { 7.0 }))
        }
        (None, Some((area, _))) => Some((area, 0.0, 60.0)),
        _ => None,
    };
    let resting = claw.is_some_and(|(_, left)| left < CLAW_RESTS_MS as f32 / 1000.0);
    let (hand, reach, haste) = aim.map_or((base + SHOULDER * v(side_of(pose.hand.x - base.x), 1.0, 1.0), 0.0, 6.0), |(area, up, haste)| {
        let middle = shrunk(stage.middle(area.middle()));
        let back = ((base - middle) * v(1.0, 0.0, 1.0)).normalize_or(Vec3::Z);
        (middle + back * 0.45 + Vec3::Y * (0.42 + up), 1.0, haste)
    });
    pose.hand = pose.hand.lerp(hand, 1.0 - (-dt * haste).exp());
    pose.reach += (reach - pose.reach) * (1.0 - (-dt * 7.0).exp());
    if let Some(s) = strike.filter(|s| rules.now >= s.at && pose.slammed != Some(s.id)) {
        pose.slammed = Some(s.id);
        stage.thump(1.0);
        for pos in s.area.tiles() {
            let at = stage.middle(pos);
            for _ in 0..7 {
                let away = fx.chance.direction() * v(1.0, 0.25, 1.0);
                fx.puff(at + away * 0.3 + Vec3::Y * 0.1, away * 2.6, 0.22, 1.0, 0.45);
            }
            fx.burst(at + Vec3::Y * 0.2, 7, 5.0, EMBER);
        }
    }
    if resting {
        // It is hurt more there, so that is worth a light.
        stage.shine_little(grown(pose.hand) + Vec3::Y * 1.4, Vec3::new(1.0, 0.72, 0.42), 22_000.0, 3.6);
    }
    let sweeping = sweep(stage, rules).filter(|_| won.is_none());
    let (tail, haste) = match sweeping {
        Some((at, on)) => (shrunk(at), if on > 0.0 { 40.0 } else { 6.0 }),
        None => (base + REST + v(0.5 * (t * 0.7).sin(), 0.12 + 0.12 * (t * 1.1).sin(), 0.4 * (t * 0.5).cos()), 4.0),
    };
    pose.tail = pose.tail.lerp(tail, 1.0 - (-dt * haste).exp());
    if sweeping.is_some_and(|(_, on)| on > 0.0) {
        stage.thump(0.4);
        let at = grown(pose.tail);
        for k in 0..5 {
            let on = at.lerp(base, k as f32 * 0.13) * v(1.0, 0.0, 1.0) + Vec3::Y * 0.15;
            let away = fx.chance.direction() * v(1.0, 0.3, 1.0);
            fx.puff(on, away * 1.8, 0.20, 0.8, 0.4);
        }
        let away = fx.chance.direction() * 2.0;
        fx.spark(at, away + Vec3::Y * 2.0, 0.6, 0.03, EMBER);
    }

    // --- Its parts ---
    let breathes = 1.0 + (0.014 * (t * 1.4).sin()) + 0.05 * now.map_or(0.0, |(_, s)| if s < 1.0 { s } else { 2.0 - s });
    let chest = base + CHEST * v(1.0, breathes, 1.0);
    let nape = pose.head - pose.look * 0.55;
    let neck = [chest, chest + v(0.0, 1.7, 0.9), nape - pose.look * 1.7 + Vec3::Y * 0.9, nape];
    // On the side that it strikes at.
    let side = side_of(pose.hand.x - base.x);
    let shoulder = base + SHOULDER * v(side, 1.0, 1.0);
    let (gap, out) = (shoulder.distance(pose.hand), ((pose.hand - shoulder) * v(1.0, 0.0, 1.0)).normalize_or(Vec3::Z));
    let arm = [shoulder, shoulder + out * gap * 0.28 + Vec3::Y * (0.9 + 0.22 * gap), pose.hand - out * gap * 0.25 + Vec3::Y * (0.8 + 0.18 * gap), pose.hand + Vec3::Y * 0.12];
    let is_out = smooth(pose.reach);
    // Around its body, and not through it: what is in front of it comes from the side.
    let rump = base + RUMP;
    let round = side_of(pose.tail.x - base.x);
    let bow = pose.tail - base;
    let tail = [rump, rump + v(round * 3.4, 0.1, -0.7), base + v(round * (bow.x.abs().max(2.6) + 1.2), 0.45 + 0.5 * pose.tail.y.min(3.0), bow.z.min(2.0) * 0.5), pose.tail];
    let facing = Transform::from_translation(pose.head).looking_to(-pose.look, Vec3::Y);
    let level = ((pose.heat * 3.99) as usize).min(3);
    for (part, mut place, mut material) in parts {
        let at = match *part {
            Part::Torso => Transform::from_translation(base).with_scale(v(1.0 + (breathes - 1.0) * 0.6, breathes, 1.0)),
            // It lifts the one that it strikes with.
            Part::Foreleg(s) => {
                let size = if s == side { (1.0 - is_out).max(0.001) } else { 1.0 };
                Transform::from_translation(base + joint(s) * (1.0 - size)).with_scale(Vec3::splat(size))
            }
            Part::Wing(side) => {
                let beat = pose.beat.sin();
                // Folded they stand up along its back.
                let up = 1.05 - 0.62 * pose.spread + (0.05 + 0.34 * pose.spread) * beat;
                let turn = Quat::from_rotation_y(side * (0.95 - 0.80 * pose.spread)) * Quat::from_rotation_z(side * up) * Quat::from_rotation_x(0.35);
                Transform::from_translation(base + v(side * 0.95, 2.45, -0.35)).with_rotation(turn)
            }
            Part::Ring(k) => piece(neck, k, RINGS, (0.94, 0.44)),
            Part::Arm(k) => { let at = piece(arm, k, ARM, (0.56, 0.34)); at.with_scale(at.scale * is_out) }
            Part::Hand => Transform::from_translation(pose.hand).looking_to(-out, Vec3::Y).with_scale(Vec3::splat(1.12 * is_out)),
            Part::Tail(k) => piece(tail, k, TAIL, (0.78, 0.17)),
            Part::Club => Transform::from_translation(pose.tail).looking_to(-along(tail, 1.0).1, Vec3::Y),
            Part::Head => facing.with_scale(Vec3::splat(1.18)),
            // These hang on its head.
            Part::Jaw => { *place = Transform::from_xyz(0.0, -0.06, -0.05).with_rotation(Quat::from_rotation_x(pose.jaw)); continue }
            Part::Eyes => { *place = Transform::from_scale(Vec3::splat(if pose.dying > 0.0 { 0.001 } else { 1.0 })); continue }
            Part::Throat => {
                let wanted = &kit.ideas.perils.dragon.fire[level];
                if material.0 != *wanted {
                    material.0 = wanted.clone();
                }
                continue;
            }
        };
        *place = Transform { translation: grown(at.translation), rotation: at.rotation, scale: at.scale * SIZE };
    }

    // --- Light, smoke, and fire ---
    let mouth_of = |p: Vec3| grown(facing.transform_point(p));
    if pose.dying > 0.0 {
        if fx.chance.unit() < dt * 6.0 {
            fx.puff(grown(pose.head + pose.look * 1.8), Vec3::Y * 0.6, 0.25, 2.0, 0.35);
        }
        return;
    }
    // From above and the front, or all of it would be dark against the lava.
    stage.shine_little(base + v(-3.0, 7.5, 6.5), Vec3::new(1.0, 0.80, 0.62), 150_000.0, 15.0);
    stage.shine_little(base + v(4.5, 6.0, 2.0), Vec3::new(0.62, 0.70, 1.0), 60_000.0, 12.0);
    let mouth = mouth_of(v(0.0, -0.20, 1.1));
    stage.shine(mouth + pose.look * 0.4, Vec3::new(1.0, 0.42, 0.10), 60_000.0 * pose.heat * pose.heat);
    for side in [-1.0, 1.0] {
        if fx.chance.unit() < dt * (2.0 + 9.0 * pose.heat) {
            fx.puff(mouth_of(v(side * 0.22, 0.34, 1.95)), pose.look * 0.9 + v(side * 0.3, 0.8, 0.0), 0.12, 1.3, 0.35);
        }
    }
    if pain > 0.0 && fx.chance.unit() < dt * 60.0 * pain {
        let from = match dragon.hurt_from { Dir::Left => v(-1.9, 1.6, 0.4), Dir::Right => v(1.9, 1.6, 0.4), _ => v(0.0, 1.5, 2.1) };
        let away = fx.chance.direction() * 3.0;
        fx.spark(grown(base + from), away + Vec3::Y * 2.0, 0.6, 0.035, Vec3::new(24.0, 5.0, 1.5));
    }
    if let Some(gust) = gust {
        // The wind goes over all of that shore.
        let (dx, dy) = gust.way.delta();
        let way = v(dx as f32, 0.0, -dy as f32);
        let blows = rules.now > gust.at - 250;
        for _ in 0..if blows && dt > 0.0 { 7 } else { 0 } {
            let at = Vec2::new(fx.chance.range(gust.area.from.x as f32, gust.area.to.x as f32), fx.chance.range(gust.area.from.y as f32, gust.area.to.y as f32));
            let off = fx.chance.direction() * v(0.6, 0.2, 0.6);
            fx.puff(stage.place(at) + Vec3::Y * 0.3, way * 9.0 + off, 0.16, 0.55, 0.30);
        }
        if blows {
            stage.thump(0.35);
        }
    }
    match now {
        Some((_, share)) if share < 1.0 => {
            // Sparks are drawn into its mouth.
            for _ in 0..usize::from(fx.chance.unit() < dt * 70.0) {
                let from = mouth + pose.look * 1.2 + fx.chance.direction() * 1.5;
                fx.spark(from, (mouth - from) * 2.8 + Vec3::Y * 1.5, 0.40, 0.022, EMBER);
            }
        }
        Some((strike, _)) if rules.now < strike.ends() && dt > 0.0 => {
            // Down to the first tiles, from where the flames run on by themselves.
            let tiles = first_tiles(strike.area, strike.way);
            for tile in &tiles {
                let to = stage.place(*tile) + Vec3::Y * 0.3;
                for _ in 0..3 {
                    let share = fx.chance.unit();
                    let at = mouth.lerp(to, share);
                    fx.lick(at, (to - mouth).normalize_or(Vec3::Z), 16.0, 6.0, 0.35 + 0.65 * share, false);
                }
            }
            let middle = stage.place(tiles[tiles.len() / 2]);
            stage.shine(mouth.lerp(middle, 0.6) + Vec3::Y, Vec3::new(1.0, 0.45, 0.12), 170_000.0);
            stage.thump(0.5);
        }
        _ => {}
    }
}

fn side_of(x: f32) -> f32 {
    if x < 0.0 { -1.0 } else { 1.0 }
}

/// From 0 to 1 without a jolt at either end.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_all_its_parts() {
        let [ball, slit] = eyes();
        for (name, shape) in [("torso", torso()), ("foreleg", foreleg(1.0)), ("ring", ring()), ("hand", hand()), ("club", club()), ("head", head()), ("jaw", jaw()), ("eyes", ball), ("pupils", slit), ("throat", throat()), ("wing", wing(1.0, 5.4, 5, Paint::Drake, Paint::Membrane))] {
            shape.check_faces(name, 80_000);
        }
    }
}
