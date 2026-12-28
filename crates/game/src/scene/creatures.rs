//! Those who walk by themselves, but for the werewolf: zombies, facehuggers, aliens and firefighters. And what else
//! only the experiments have: eggs, mommets and foam.

use super::{
    Chance, foes,
    fx::{FROST, Fx},
    invaders,
    kit::{Kit, Metal, turn_to},
    aloft, depths, machines, showfolk,
    models::{STILL, polar, v},
    playthings,
    saurs,
    shape::{Paint, Shape, lit},
    stage::{Stage, heading, solid, turn_between},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{CROUCHES_MS, LEAPS_FOR_MS, LIES_AS_BONES_MS as BONES_LIE_MS, Npc, NpcKind, Spray, ThingKind, Undead, WINDS_MS};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

/// Parts that move against each other.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Limb {
    Body,
    Head,
    Arm(f32),
    Leg(f32),
    Tail,
    /// Skin around a neck that can be spread.
    Frill,
}

pub type Parts = Vec<(Shape, Limb, Transform)>;

const KINDS: [NpcKind; 25] = [
    NpcKind::Zombie, NpcKind::Facehugger, NpcKind::Alien, NpcKind::Firefighter, NpcKind::Raider, NpcKind::Brute,
    NpcKind::Pirate, NpcKind::Gunner, NpcKind::Skeleton, NpcKind::Whelp, NpcKind::Outlaw, NpcKind::Bandit,
    NpcKind::Raptor, NpcKind::Spitter, NpcKind::Soldier, NpcKind::Mouse, NpcKind::Sawbot, NpcKind::Drone,
    NpcKind::Crab, NpcKind::Jelly, NpcKind::Gremlin, NpcKind::Buzzard,
    NpcKind::Clown, NpcKind::Hound, NpcKind::Rabbit,
];

/// What each of [`NpcKind`] is made of. They stand at the origin and look at the viewer.
pub fn bodies() -> Vec<Parts> {
    KINDS.map(|kind| match kind {
        NpcKind::Zombie => zombie(),
        NpcKind::Facehugger => hugger(),
        NpcKind::Alien => alien(),
        NpcKind::Firefighter => firefighter(),
        NpcKind::Raider => invaders::raider(),
        NpcKind::Brute => invaders::brute(),
        NpcKind::Pirate => foes::pirate(),
        NpcKind::Gunner => foes::gunner(),
        NpcKind::Skeleton => foes::skeleton(),
        NpcKind::Whelp => foes::whelp(),
        NpcKind::Outlaw => foes::outlaw(),
        NpcKind::Bandit => foes::bandit(),
        NpcKind::Raptor => saurs::raptor(),
        NpcKind::Spitter => saurs::spitter(),
        NpcKind::Soldier => foes::soldier(),
        NpcKind::Mouse => playthings::mouse(),
        NpcKind::Sawbot => machines::sawbot(),
        NpcKind::Drone => machines::drone(),
        NpcKind::Crab => depths::crab(),
        NpcKind::Jelly => depths::jelly(),
        NpcKind::Gremlin => aloft::gremlin(),
        NpcKind::Buzzard => aloft::buzzard(),
        NpcKind::Clown => showfolk::clown(),
        NpcKind::Hound => showfolk::hound(),
        NpcKind::Rabbit => showfolk::rabbit(),
    })
    .into()
}

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}

/// Somebody in what is left of their best suit.
fn zombie() -> Parts {
    let mut c = Chance::new(900);
    let skin = (0.05, 0.85);
    let cloth = |u: f32, t: f32, n: Vec3| (Paint::Cabinet, lit(0.0, 0.62, n) + 0.10 * (u * 40.0 + t * 7.0).sin());
    let mut body = Shape::default();
    body.tube(
        &[(v(0.0, 0.0, 0.0), 0.0), (v(0.0, 0.0, 0.0), 0.155), (v(0.0, 0.10, 0.0), 0.165), (v(0.0, 0.24, 0.02), 0.185), (v(0.0, 0.32, 0.03), 0.13), (v(0.0, 0.36, 0.04), 0.07), (v(0.0, 0.40, 0.05), 0.065)],
        26,
        |a, t| (1.0 + 0.16 * (2.0 * a).cos().max(0.0)) * (1.0 + 0.05 * (a * 9.0 + t * 5.0).sin()),
        |u, t, _, n| if t > 0.80 { (Paint::Rot, lit(skin.0, skin.1, n)) } else { cloth(u, t, n) },
    );
    // The ribs show through a hole.
    for k in 0..4 {
        let y = 0.115 + 0.040 * k as f32;
        body.tube(&[(v(-0.02, y, 0.178), 0.012), (v(0.05, y + 0.012, 0.186), 0.013), (v(0.11, y, 0.160), 0.010)], 6, |_, _| 1.0, |_, _, _, n| (Paint::Bone, lit(0.1, 0.9, n)));
    }
    body.ball(v(0.045, 0.18, 0.155), v(0.085, 0.10, 0.025), STILL, 7, Paint::Maw, (0.0, 0.5));
    // Rags.
    for k in 0..16 {
        let a = k as f32 / 16.0 * TAU;
        body.leaf(polar(a, 0.155, 0.015) * v(1.1, 1.0, 1.0), v(0.0, -c.range(0.06, 0.13), 0.0) + polar(a, 0.02, 0.0), 0.075, polar(a, 1.0, 0.2), Paint::Cabinet, (0.5, 0.05));
    }
    let mut head = Shape::default();
    head.sheet(
        28,
        16,
        |u, t| {
            let d = super::shape::on_ball(u, t);
            // Sunken cheeks.
            let thin = if d.y < 0.1 { 1.0 - 0.16 * (d.x.abs() * d.z.max(0.0) * 2.0) } else { 1.0 };
            v(0.0, 0.17, 0.02) + d * v(0.195 * thin, 0.185, 0.185)
        },
        |u, t, _, n| (Paint::Rot, lit(skin.0, skin.1, n) - if (u * 37.0).sin() * (t * 29.0).sin() > 0.72 { 0.35 } else { 0.0 }),
    );
    for side in [-1.0, 1.0] {
        head.ball(v(side * 0.078, 0.195, 0.168), v(0.052, 0.050, 0.028), STILL, 7, Paint::Hollow, (0.0, 0.8));
        head.ball(v(side * 0.195, 0.16, 0.02), v(0.025, 0.045, 0.03), STILL, 6, Paint::Rot, skin);
    }
    head.ball(v(0.0, 0.145, 0.205), v(0.022, 0.028, 0.02), STILL, 5, Paint::Hollow, (0.0, 0.8));
    // The mouth hangs open.
    head.ball(v(0.01, 0.055, 0.165), v(0.080, 0.050, 0.045), STILL, 7, Paint::Maw, (0.0, 0.4));
    for k in 0..5 {
        if k != 3 {
            head.cuboid(v(-0.048 + 0.024 * k as f32, 0.088, 0.203), v(0.009, 0.013, 0.006), STILL, Paint::Fang, (0.0, 0.7));
        }
    }
    // There is not much hair left, and none at the front.
    for _ in 0..42 {
        let a = PI * 1.5 + c.range(-1.75, 1.75);
        let from = v(0.0, 0.17, 0.02) + polar(a, 1.0, c.range(-0.1, 0.75)).normalize() * 0.188;
        head.leaf(from, (from - v(0.0, 0.17, 0.0)).normalize() * 0.03 + (c.direction() + Vec3::NEG_Y) * 0.045, 0.020, Vec3::Y, Paint::Tomb, (0.2, 1.0));
    }
    let arm = |side: f32| {
        let mut s = Shape::default();
        // Straight ahead, as they do.
        s.tube(&[(v(0.0, 0.0, -0.02), 0.0), (v(0.0, 0.0, 0.0), 0.062), (v(side * 0.01, -0.01, 0.13), 0.054), (v(side * 0.015, -0.015, 0.16), 0.060)], 12, |a, _| 1.0 + 0.08 * (a * 5.0).sin(), |u, t, _, n| cloth(u, t, n));
        s.tube(&[(v(side * 0.01, -0.01, 0.12), 0.036), (v(0.0, -0.02, 0.26), 0.032), (v(-side * 0.01, -0.02, 0.30), 0.040), (v(-side * 0.01, -0.025, 0.33), 0.0)], 10, |_, _| 1.0, |_, _, _, n| (Paint::Rot, lit(skin.0, skin.1, n)));
        for k in 0..4 {
            let x = (k as f32 - 1.5) * 0.020;
            s.tube(&[(v(x, -0.02, 0.31), 0.013), (v(x * 1.4, -0.015, 0.36), 0.011), (v(x * 1.5, -0.05, 0.385), 0.004)], 6, |_, _| 1.0, |_, _, _, n| (Paint::Rot, lit(skin.0, skin.1, n)));
        }
        s
    };
    let leg = |side: f32| {
        let mut s = Shape::default();
        s.tube(&[(v(0.0, 0.03, 0.0), 0.0), (v(0.0, 0.02, 0.0), 0.080), (v(0.0, -0.14, 0.015), 0.066), (v(0.0, -0.25, 0.0), 0.074)], 12, |a, t| 1.0 + 0.10 * t * (a * 6.0 + side).sin(), |u, t, _, n| (Paint::Coal, cloth(u, t, n).1));
        s.tube(&[(v(0.0, -0.22, 0.0), 0.038), (v(0.0, -0.31, 0.0), 0.034)], 9, |_, _| 1.0, |_, _, _, n| (Paint::Rot, lit(skin.0, skin.1, n)));
        // One shoe is lost.
        let foot = if side > 0.0 { Paint::Cabinet } else { Paint::Rot };
        s.ball(v(0.0, -0.33, 0.045), v(0.058, 0.038, 0.095), STILL, 7, foot, (0.0, 0.7));
        s
    };
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.36, 0.0)), (head, Limb::Head, at(0.0, 0.70, 0.06))];
    for side in [-1.0, 1.0] {
        parts.push((arm(side), Limb::Arm(side), at(side * 0.175, 0.62, 0.04)));
        parts.push((leg(side), Limb::Leg(side), at(side * 0.09, 0.36, 0.0)));
    }
    parts
}

/// Mostly fingers, and a tail.
fn hugger() -> Parts {
    let flesh = (0.05, 0.95);
    let mut body = Shape::default();
    body.sheet(
        24,
        14,
        |u, t| super::shape::on_ball(u, t) * v(0.135, 0.075, 0.18) * (1.0 + 0.06 * (t * 20.0).sin()),
        |_, t, p, n| (Paint::Flesh, lit(flesh.0, flesh.1, n) - 0.25 * ((p.z * 60.0).sin() * 0.5 + 0.5) * (t - 0.4).max(0.0)),
    );
    for side in [-1.0, 1.0] {
        body.ball(v(side * 0.085, 0.01, -0.12), v(0.065, 0.05, 0.085), STILL, 7, Paint::Flesh, flesh);
    }
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.14, 0.0))];
    for side in [-1.0, 1.0] {
        let mut legs = Shape::default();
        for k in 0..4 {
            let z = 0.13 - 0.085 * k as f32;
            let out = |r: f32, y: f32| v(side * r, y, z + (0.16 - 0.12 * k as f32) * r);
            legs.tube(&[(out(0.05, 0.0), 0.026), (out(0.17, 0.10), 0.023), (out(0.27, 0.05), 0.019), (out(0.33, -0.13), 0.006)], 8, |_, t| 1.0 + 0.18 * (t * 18.0).cos(), |_, _, _, n| (Paint::Flesh, lit(flesh.0, flesh.1, n)));
        }
        parts.push((legs, Limb::Leg(side), at(0.0, 0.14, 0.0)));
    }
    let mut tail = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=14).map(|k| { let t = k as f32 / 14.0; (v(0.13 * (t * 5.0).sin() * t, 0.05 * (t * PI).sin(), -0.45 * t), 0.030 * (1.0 - 0.8 * t)) }).collect();
    tail.tube(&path, 8, |_, t| 1.0 + 0.12 * (t * 60.0).sin(), |_, _, _, n| (Paint::Flesh, lit(flesh.0, flesh.1, n)));
    parts.push((tail, Limb::Tail, at(0.0, 0.14, -0.15)));
    parts
}

/// Tall, black and without eyes.
fn alien() -> Parts {
    let hull = (0.0, 0.85);
    let black = move |n: Vec3| (Paint::Carapace, lit(hull.0, hull.1, n));
    let mut body = Shape::default();
    body.tube(
        &[(v(0.0, -0.05, -0.12), 0.0), (v(0.0, -0.02, -0.10), 0.09), (v(0.0, 0.08, -0.06), 0.075), (v(0.0, 0.20, 0.0), 0.10), (v(0.0, 0.34, 0.06), 0.155), (v(0.0, 0.44, 0.09), 0.12), (v(0.0, 0.52, 0.13), 0.055), (v(0.0, 0.56, 0.16), 0.05)],
        22,
        |a, t| (1.0 + 0.20 * (2.0 * a).cos()) * (1.0 + 0.05 * (t * 46.0).sin()),
        |_, t, _, n| (Paint::Carapace, lit(hull.0, hull.1, n) + 0.12 * (t * 46.0).sin()),
    );
    // Ribs outside, and pipes on its back.
    for k in 0..5 {
        for side in [-1.0, 1.0] {
            let y = 0.18 + 0.052 * k as f32;
            body.tube(&[(v(0.0, y - 0.02, 0.13 + 0.02 * k as f32), 0.010), (v(side * 0.10, y, 0.13 + 0.015 * k as f32), 0.014), (v(side * 0.17, y + 0.02, 0.03), 0.010)], 6, |_, _| 1.0, |_, _, _, n| (Paint::Hide, lit(0.1, 1.0, n)));
        }
    }
    for (x, y) in [(-0.10, 0.36), (0.10, 0.36), (-0.09, 0.24), (0.09, 0.24)] {
        body.tube(&[(v(x, y, -0.05), 0.032), (v(x * 1.3, y + 0.10, -0.20), 0.028), (v(x * 1.4, y + 0.15, -0.27), 0.020), (v(x * 1.4, y + 0.155, -0.275), 0.0)], 9, |_, t| 1.0 + 0.10 * (t * 30.0).sin(), |_, _, _, n| black(n));
    }
    let mut head = Shape::default();
    // Long, and smooth on top.
    head.tube(
        &[(v(0.0, 0.10, -0.46), 0.0), (v(0.0, 0.10, -0.44), 0.055), (v(0.0, 0.12, -0.32), 0.105), (v(0.0, 0.12, -0.12), 0.130), (v(0.0, 0.08, 0.06), 0.118), (v(0.0, 0.035, 0.17), 0.085), (v(0.0, 0.01, 0.225), 0.055), (v(0.0, 0.005, 0.235), 0.0)],
        26,
        |_, _| 1.0,
        |_, _, _, n| (Paint::Carapace, lit(0.0, 1.0, n)),
    );
    head.ball(v(0.0, -0.035, 0.165), v(0.062, 0.045, 0.070), STILL, 8, Paint::Maw, (0.0, 0.6));
    head.tube(&[(v(0.0, -0.075, 0.02), 0.05), (v(0.0, -0.085, 0.14), 0.045), (v(0.0, -0.08, 0.215), 0.030), (v(0.0, -0.08, 0.225), 0.0)], 12, |_, _| 1.0, |_, _, _, n| black(n));
    for k in 0..7 {
        let a = (k as f32 / 6.0 - 0.5) * 2.0;
        let place = v(a * 0.055, 0.0, 0.215 - 0.045 * a * a);
        head.crystal(place - Vec3::Y * 0.005, place - Vec3::Y * 0.045, 0.009, Paint::Fang, (0.3, 1.0));
        head.crystal(place - Vec3::Y * 0.080, place - Vec3::Y * 0.045, 0.008, Paint::Fang, (0.2, 0.9));
    }
    for (x, long) in [(-0.02, 0.05), (0.03, 0.07)] {
        head.rod(v(x, -0.045, 0.215), v(x, -0.045 - long, 0.222), (0.007, 0.003), 5, Paint::Slime, (0.4, 1.0));
    }
    let arm = |side: f32| {
        let mut s = Shape::default();
        s.ball(Vec3::ZERO, Vec3::splat(0.062), STILL, 7, Paint::Carapace, hull);
        let elbow = v(side * 0.15, -0.14, 0.06);
        let wrist = v(side * 0.11, -0.17, 0.27);
        s.tube(&[(Vec3::ZERO, 0.045), (elbow * 0.5, 0.036), (elbow, 0.044), (elbow.lerp(wrist, 0.5), 0.034), (wrist, 0.030)], 10, |_, t| 1.0 + 0.07 * (t * 40.0).sin(), |_, _, _, n| black(n));
        s.crystal(elbow, elbow + v(side * 0.05, -0.02, -0.12), 0.022, Paint::Carapace, (0.2, 1.0));
        for k in 0..4 {
            let x = (k as f32 - 1.5) * 0.030;
            s.tube(&[(wrist, 0.020), (wrist + v(x, 0.012, 0.055), 0.013), (wrist + v(x * 1.7, -0.005, 0.10), 0.011), (wrist + v(x * 1.8, -0.05, 0.135), 0.002)], 6, |_, _| 1.0, |_, t, _, n| if t > 0.7 { (Paint::Fang, lit(0.1, 0.8, n)) } else { black(n) });
        }
        s
    };
    let leg = |side: f32| {
        let mut s = Shape::default();
        let (knee, heel, toe) = (v(side * 0.07, -0.20, 0.15), v(side * 0.06, -0.36, -0.06), v(side * 0.07, -0.545, 0.04));
        s.tube(&[(Vec3::ZERO, 0.075), (knee * 0.5, 0.070), (knee, 0.048), (knee.lerp(heel, 0.5), 0.036), (heel, 0.034), (heel.lerp(toe, 0.5), 0.026), (toe, 0.036)], 11, |_, t| 1.0 + 0.05 * (t * 44.0).sin(), |_, _, _, n| black(n));
        for k in 0..3 {
            let x = (k as f32 - 1.0) * 0.055;
            s.tube(&[(toe, 0.028), (toe + v(x, -0.005, 0.08), 0.020), (toe + v(x * 1.4, -0.025, 0.14), 0.002)], 6, |_, _| 1.0, |_, _, _, n| black(n));
        }
        s
    };
    let mut tail = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=22).map(|k| { let t = k as f32 / 22.0; (v(0.20 * (t * 4.4).sin() * t, -0.36 * (t * PI * 0.62).sin() + 0.62 * t * t, -0.85 * t + 0.20 * t * t), 0.060 * (1.0 - 0.75 * t)) }).collect();
    tail.tube(&path, 9, |_, t| 1.0 + 0.16 * (t * 110.0).sin(), |_, _, _, n| black(n));
    let tip = path[22].0;
    tail.crystal(tip, tip + v(0.02, 0.17, -0.10), 0.036, Paint::Hide, (0.2, 1.0));
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.58, 0.0)), (head, Limb::Head, at(0.0, 1.13, 0.20)), (tail, Limb::Tail, at(0.0, 0.56, -0.12))];
    for side in [-1.0, 1.0] {
        parts.push((arm(side), Limb::Arm(side), at(side * 0.19, 0.95, 0.08)));
        parts.push((leg(side), Limb::Leg(side), at(side * 0.10, 0.56, -0.06)));
    }
    parts
}

/// With a coat, a helmet and an extinguisher.
fn firefighter() -> Parts {
    let coat = |t: f32, n: Vec3| if (0.18..0.27).contains(&t) || (0.52..0.60).contains(&t) { (Paint::White8, lit(0.5, 1.0, n)) } else { (Paint::Jacket, lit(0.1, 0.9, n)) };
    let mut body = Shape::default();
    body.turned(&[(0.0, 0.0), (0.21, 0.0), (0.22, 0.05), (0.213, 0.10), (0.205, 0.15), (0.195, 0.20), (0.18, 0.26), (0.15, 0.31), (0.09, 0.345), (0.0, 0.35)], 28, |_, t, _, n| coat(t, n));
    // The bottle on the back.
    body.turned_at(v(0.0, 0.05, -0.20), &[(0.0, 0.0), (0.07, 0.0), (0.075, 0.03), (0.075, 0.20), (0.05, 0.25), (0.0, 0.26)]);
    let mut head = Shape::default();
    head.ball(v(0.0, 0.13, 0.0), v(0.165, 0.150, 0.155), STILL, 9, Paint::Flesh, (0.3, 1.0));
    for side in [-1.0, 1.0] {
        head.ball(v(side * 0.060, 0.135, 0.145), v(0.017, 0.024, 0.012), STILL, 5, Paint::Hollow, (0.0, 0.5));
    }
    head.ball(v(0.0, 0.085, 0.145), v(0.072, 0.025, 0.030), STILL, 6, Paint::Cabinet, (0.0, 0.9));
    // Wider at the back, so that no water runs down the neck.
    head.sheet(
        36,
        9,
        |u, t| {
            const PROFILE: [(f32, f32); 10] = [(0.0, 0.17), (0.17, 0.17), (0.245, 0.150), (0.248, 0.165), (0.185, 0.195), (0.180, 0.245), (0.160, 0.300), (0.110, 0.345), (0.05, 0.365), (0.0, 0.370)];
            let (r, y) = PROFILE[(t * 9.0).round() as usize];
            let p = polar(if u >= 1.0 { 0.0 } else { u * TAU }, r, y);
            if r > 0.2 && p.z < 0.0 { v(p.x, p.y - 0.02, p.z * 1.28) } else { p }
        },
        |_, _, _, n| (Paint::Red8, lit(0.0, 0.95, n)),
    );
    head.brick(v(0.0, 0.265, 0.170), v(0.045, 0.055, 0.012), 0.006, Quat::from_rotation_x(-0.25), Paint::Gold, (0.4, 1.0));
    head.tube(&[(v(0.0, 0.31, 0.16), 0.014), (v(0.0, 0.38, 0.05), 0.018), (v(0.0, 0.37, -0.08), 0.016), (v(0.0, 0.26, -0.18), 0.012)], 7, |_, _| 1.0, |_, _, _, n| (Paint::Red8, lit(0.2, 1.0, n)));
    let arm = |side: f32| {
        let mut s = Shape::default();
        s.tube(&[(v(0.0, 0.02, 0.0), 0.0), (Vec3::ZERO, 0.066), (v(side * 0.05, -0.09, 0.05), 0.058), (v(side * 0.01, -0.13, 0.17), 0.055), (v(side * 0.01, -0.13, 0.175), 0.0)], 12, |_, _| 1.0, |_, t, _, n| coat(t * 0.8, n));
        s.ball(v(0.0, -0.13, 0.20), Vec3::splat(0.050), STILL, 7, Paint::Coal, (0.1, 0.9));
        if side > 0.0 {
            // The extinguisher, and its hose.
            s.turned(&[(0.0, -0.30), (0.062, -0.30), (0.070, -0.27), (0.070, -0.10), (0.045, -0.06), (0.022, -0.05), (0.022, -0.01), (0.0, 0.0)], 18, |_, _, _, n| (Paint::Red8, lit(0.1, 1.0, n)));
            let mut moved = Shape::default();
            moved.add(&s, STILL_HERE);
            let from = v(0.0, -0.03, 0.0);
            moved.tube(&[(from, 0.013), (v(0.07, 0.02, 0.10), 0.014), (v(0.02, -0.08, 0.26), 0.014), (v(-0.01, -0.11, 0.34), 0.026), (v(-0.01, -0.115, 0.37), 0.034), (v(-0.01, -0.115, 0.36), 0.0)], 9, |_, _| 1.0, |_, _, _, n| (Paint::Coal, lit(0.0, 0.8, n)));
            return moved;
        }
        s
    };
    let leg = |_: f32| {
        let mut s = Shape::default();
        s.tube(&[(v(0.0, 0.02, 0.0), 0.0), (Vec3::ZERO, 0.078), (v(0.0, -0.16, 0.0), 0.072), (v(0.0, -0.165, 0.0), 0.0)], 12, |_, _| 1.0, |_, t, _, n| coat(t * 0.6, n));
        s.ball(v(0.0, -0.20, 0.03), v(0.075, 0.055, 0.115), STILL, 7, Paint::Coal, (0.0, 0.8));
        s
    };
    let mut parts = vec![(body, Limb::Body, at(0.0, 0.24, 0.0)), (head, Limb::Head, at(0.0, 0.56, 0.02))];
    for side in [-1.0, 1.0] {
        parts.push((arm(side), Limb::Arm(side), at(side * 0.20, 0.48, 0.02)));
        parts.push((leg(side), Limb::Leg(side), at(side * 0.10, 0.24, 0.0)));
    }
    parts
}

const STILL_HERE: Transform = Transform::IDENTITY;

/// Where a part is at rest.
#[derive(Component)]
pub struct Home(Transform);

impl Home {
    pub fn at(place: Transform) -> Self {
        Home(place)
    }
    pub fn rest(&self) -> Transform {
        self.0
    }
}

/// The ice around somebody who is frozen.
#[derive(Component)]
pub struct Frozen;

struct Walker {
    entity: Entity,
    kind: NpcKind,
    spot: Vec2,
    walk: f32,
    moving: f32,
    facing: f32,
    health: i32,
    hurt: f32,
}

struct Standing {
    entity: Entity,
    kind: ThingKind,
    health: i32,
    shaken: f32,
    at: Vec3,
}

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    walkers: HashMap<u32, Walker>,
    things: HashMap<u32, Standing>,
    was_feast: bool,
}

/// What shines through the skin of an egg.
const WOMB: Vec3 = Vec3::new(1.0, 0.30, 0.22);
const SLIME: Vec3 = Vec3::new(0.35, 0.95, 0.12);
const EARTH: Vec3 = Vec3::new(0.62, 0.50, 0.38);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    kit: Res<Kit>,
    mut known: Local<Known>,
    mut places: Query<&mut Transform, Without<Limb>>,
    mut limbs: Query<(&Limb, &Home, &mut Transform)>,
    mut ice: Query<&mut Visibility, With<Frozen>>,
    below: Query<&Children>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    if known.root != Some(root) {
        *known = Known { root: Some(root), ..default() };
    }
    let known = &mut *known;
    let spots = round.spots();
    let (dt, clock, now) = (stage.dt, stage.clock, rules.now);
    // Everything goes and comes back at once.
    let swapped = std::mem::replace(&mut known.was_feast, rules.feast.is_some()) != rules.feast.is_some();

    // --- Walkers ---
    let walkers = spots.walkers(rules);
    known.walkers.retain(|id, w| {
        // Magic can make something else of them.
        let keep = walkers.iter().any(|(n, _)| n.id == *id && n.kind == w.kind);
        if !keep {
            commands.entity(w.entity).despawn();
            let at = stage.place(w.spot);
            if !swapped && w.kind != NpcKind::Firefighter {
                let (tint, count) = match w.kind { NpcKind::Zombie => (EARTH, 9), NpcKind::Alien | NpcKind::Brute => (SLIME, 22), NpcKind::Raider => (SLIME, 13), NpcKind::Facehugger => (SLIME, 7), NpcKind::Skeleton => (BONES, 14), NpcKind::Whelp | NpcKind::Spitter => (Vec3::new(0.30, 0.75, 0.70), 14), NpcKind::Raptor => (Vec3::new(0.95, 0.45, 0.20), 14), NpcKind::Soldier => (Vec3::new(1.0, 0.30, 0.25), 14), NpcKind::Mouse => (Vec3::new(0.55, 0.85, 1.0), 9), _ => (SMOKE, 12) };
                for _ in 0..count {
                    let away = fx.chance.direction() * Vec3::new(1.0, 0.7, 1.0);
                    fx.dust(at + away * 0.2 + Vec3::Y * 0.4, away * 1.4 + Vec3::Y * 0.4, 0.16, 0.9, 0.6, tint);
                }
                if matches!(w.kind, NpcKind::Sawbot | NpcKind::Drone) {
                    fx.explosion(at + Vec3::Y * 0.4, 0.42, 0.04, false);
                    fx.burst(at + Vec3::Y * 0.4, 34, 6.0, super::fx::EMBER);
                }
            } else {
                (0..8).for_each(|_| { let away = fx.chance.direction(); fx.puff(at + Vec3::Y * 0.4, away * 0.9, 0.16, 0.6, 0.4) });
            }
        }
        keep
    });
    for (npc, spot) in &walkers {
        let id = &npc.id;
        let is_held = rules.are_foes_held() && npc.kind != NpcKind::Firefighter;
        let (dt, clock) = if is_held { (0.0, stage.foes_clock) } else { (dt, clock) };
        if is_held {
            tick_around(&mut fx, stage.place(*spot) + Vec3::Y * 0.7, stage.dt);
        }
        let walker = known.walkers.entry(*id).or_insert_with(|| Walker {
            entity: spawn(&mut commands, &kit, root, npc.kind, stage.place(*spot), sign_of(npc, rules).and_then(|i| round.slot(i))),
            kind: npc.kind,
            spot: *spot,
            walk: 0.0,
            moving: 0.0,
            facing: turn_to(npc.facing),
            health: npc.health,
            hurt: 0.0,
        });
        let went = walker.spot.distance(*spot);
        let went = if went > 1.6 { 0.0 } else { went };
        walker.spot = *spot;
        let speed = if dt > 0.0 { went / dt } else { 0.0 };
        walker.moving += (speed.min(1.0) - walker.moving) * (dt * 12.0).min(1.0);
        walker.walk += went * match npc.kind { NpcKind::Facehugger => 16.0, NpcKind::Alien => 5.0, NpcKind::Raider => 7.0, NpcKind::Brute => 5.6, _ => TAU };
        walker.facing += turn_between(walker.facing, turn_to(npc.facing)) * (dt * 14.0).min(1.0);
        if npc.health < walker.health {
            walker.hurt = 0.3;
            let colour = match npc.kind {
                NpcKind::Zombie => Vec3::new(6.0, 5.0, 1.0),
                NpcKind::Skeleton => Vec3::new(12.0, 11.0, 9.0),
                NpcKind::Pirate | NpcKind::Gunner | NpcKind::Outlaw | NpcKind::Bandit => Vec3::new(20.0, 9.0, 2.0),
                _ => Vec3::new(5.0, 16.0, 1.5),
            };
            fx.burst(stage.place(*spot) + Vec3::Y * 0.6, 6, 2.6, colour);
        }
        walker.health = npc.health;
        // Held or not, it shows that it was hit.
        walker.hurt = (walker.hurt - stage.dt).max(0.0);
        let since = (now - npc.last) as f32 / 1000.0;
        // Hits out for a moment.
        let strike = if npc.kind.is_foe() && npc.attacks > 0 { (1.0 - since / 0.35).max(0.0) } else { 0.0 };
        let sprays = npc.kind == NpcKind::Firefighter && npc.attacks % 2 == 1;
        let is_new = is_of_foes(npc.kind);
        let mut ground = stage.place(*spot);
        let mut lean = Quat::from_rotation_x(match npc.kind { NpcKind::Facehugger => 0.0, NpcKind::Alien | NpcKind::Raider => -0.18, _ if is_new => -0.26, _ => -0.30 });
        let hop = if npc.is_leaping(now) { 1.0 - (npc.leaps_until - now) as f32 / LEAPS_FOR_MS as f32 } else { 0.0 };
        let (is_iced, slips) = (npc.is_iced(now), npc.is_slipping(now));
        if is_new || matches!(npc.kind, NpcKind::Raider | NpcKind::Brute) {
            // The later they come, the larger they are.
            let grade = npc.grade.clamp(0, 12) as f32;
            let size = 0.018 * grade + match npc.kind { NpcKind::Raider => 1.22, NpcKind::Brute => 1.36, kind => foes::size(kind) };
            let mut turn = lean * Quat::from_rotation_y(walker.facing);
            if let Some(share) = npc.entered(now) {
                // Over the edge of the board from outside, and down on it.
                let ahead = heading(npc.facing);
                let (left, high) = ((1.0 - share).powf(1.3) * 1.75, 1.05 * (share * PI).sin().powf(0.7));
                ground += Vec3::Y * high - ahead * left;
                turn *= Quat::from_rotation_x(0.75 * (share * PI * 2.0).cos() * (share * PI).sin());
                if share > 0.93 && fx.chance.unit() < dt * 60.0 {
                    let away = fx.chance.direction() * Vec3::new(1.0, 0.2, 1.0);
                    fx.puff(ground.with_y(0.05) + away * 0.25, away * 0.9, 0.13, 0.6, 0.45);
                }
            } else if npc.bubbled.is_some() {
                // Turns slowly in there, see [`playthings`].
                turn = Quat::from_euler(EulerRot::YXZ, stage.clock * 1.3 + *id as f32, 0.5 * (stage.clock * 1.7).sin(), 0.4 * (stage.clock * 1.1).cos());
                ground.y += playthings::rises(stage.clock, *id);
            } else if slips {
                turn = Quat::from_rotation_y(clock * 8.0) * Quat::from_rotation_x(-PI / 2.0);
                ground.y += 0.22;
            } else if hop > 0.0 {
                ground.y += 1.05 * (hop * PI).sin();
                if hop > 0.92 && fx.chance.unit() < dt * 60.0 {
                    let away = fx.chance.direction() * Vec3::new(1.0, 0.2, 1.0);
                    fx.puff(ground.with_y(0.05) + away * 0.25, away * 0.9, 0.13, 0.6, 0.45);
                }
            } else if npc.kind == NpcKind::Whelp {
                ground.y += 0.24 + 0.09 * (clock * 3.1 + *id as f32).sin();
            } else {
                ground.y += walker.walk.sin().abs() * 0.04 * walker.moving;
            }
            set(&mut places, walker.entity, ground, turn, size);
            let glow = match npc.kind { NpcKind::Raider => Vec3::new(1.0, 0.80, 0.45), NpcKind::Brute => Vec3::new(1.0, 0.55, 0.42), NpcKind::Skeleton => Vec3::new(0.80, 0.90, 1.0), _ => Vec3::new(1.0, 0.86, 0.68) };
            if npc.kind == NpcKind::Whelp && npc.aims_until.is_some() && dt > 0.0 {
                // Smoke and sparks before it spits.
                let mouth = ground + turn * Vec3::new(0.0, 1.0, 0.62);
                fx.flame(mouth, heading(npc.facing) * 0.8, 0.06, dt);
                stage.shine_little(mouth, Vec3::new(1.0, 0.45, 0.12), 5_000.0, 2.4);
            }
            stage.shine_little(ground + Vec3::new(0.0, 1.7, 0.9), glow, 3_200.0, 2.8);
            if is_iced && fx.chance.unit() < dt * 10.0 {
                let off = fx.chance.direction() * 0.45;
                fx.spark(ground + off + Vec3::Y * 0.6, off * 0.4 + Vec3::Y, 0.5, 0.012, FROST);
            }
        } else
        if npc.kind == NpcKind::Zombie {
            // Climbs out of the ground.
            let up = ((now - npc.since) as f32 / Undead::RISE_MS as f32).clamp(0.0, 1.0);
            if up < 1.0 {
                ground.y = -1.05 * (1.0 - up).powf(1.4);
                ground.x += (clock * 31.0).sin() * 0.02;
                if fx.chance.unit() < dt * 26.0 {
                    let away = fx.chance.direction() * Vec3::new(1.0, 0.0, 1.0);
                    fx.dust(stage.place(*spot) + away * 0.28 + Vec3::Y * 0.06, away * 0.7 + Vec3::Y * 0.9, 0.10, 0.7, 0.6, EARTH);
                }
            }
            // They have some of the light of the stones about them.
            stage.shine_little(ground + Vec3::new(0.0, 1.35, 0.75), Vec3::new(0.62, 1.0, 0.58), 1500.0 * up, 2.2);
            lean *= Quat::from_rotation_z((walker.walk * 0.5).sin() * 0.13 * walker.moving);
        }
        if npc.kind == NpcKind::Alien {
            // Grows at first.
            let grown = ((now - npc.since) as f32 / 700.0).clamp(0.15, 1.0);
            ground.y += walker.walk.sin().abs() * 0.05 * walker.moving;
            set(&mut places, walker.entity, ground, lean * Quat::from_rotation_y(walker.facing), 1.12 * grown);
            stage.shine_little(ground + Vec3::new(0.0, 1.5, 0.7), Vec3::new(0.45, 0.9, 0.55), 900.0, 2.6);
            if fx.chance.unit() < dt * 5.0 {
                let from = ground + Quat::from_rotation_y(walker.facing) * Vec3::new(0.0, 0.95, 0.45);
                fx.water(from, Vec3::new(0.0, -0.2, 0.1), 0.014);
            }
        } else {
            set(&mut places, walker.entity, ground, lean * Quat::from_rotation_y(walker.facing), if npc.kind == NpcKind::Facehugger { 1.05 } else { 1.14 });
        }
        if sprays {
            let ahead = Quat::from_rotation_y(walker.facing) * Vec3::Z;
            let from = ground + ahead * 0.42 + Vec3::Y * 0.42;
            for _ in 0..usize::from(fx.chance.unit() < dt * 60.0) {
                let off = fx.chance.direction() * 0.5;
                fx.dust(from, ahead * 2.2 + off - Vec3::Y * 0.5, 0.10, 0.6, 0.8, FOAM);
            }
        }
        for child in below.get(walker.entity).into_iter().flatten() {
            if let Ok(mut visibility) = ice.get_mut(*child) {
                visibility.set_if_neq(if is_iced && npc.bubbled.is_none() { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
        let (swing, still, t) = (walker.walk.sin() * walker.moving, 1.0 - walker.moving, if is_iced { 0.0 } else { clock } + *id as f32 * 1.7);
        let hurt = walker.hurt / 0.3;
        let fallen = npc.fallen.map_or(0.0, |fell| {
            let (since, left) = ((now - fell) as f32 / 1000.0, (fell + BONES_LIE_MS - now) as f32 / 1000.0);
            (since / 0.35).min(left / 0.6).clamp(0.0, 1.0)
        });
        let doing = foes::Doing {
            swing,
            moving: walker.moving,
            t,
            hurt,
            strike: if npc.kind.has_gun() || matches!(npc.kind, NpcKind::Whelp | NpcKind::Spitter) { 0.0 } else { strike },
            is_right: npc.attacks % 2 == 0,
            aims: npc.aims_until.map_or(0.0, |until| {
                let left = (until - now) as f32;
                if npc.kind == NpcKind::Mouse { (left / 200.0).min((WINDS_MS as f32 - left) / 200.0).clamp(0.0, 1.0) } else if npc.kind == NpcKind::Raptor { (2.0 * (1.0 - left / CROUCHES_MS as f32)).clamp(0.0, 1.0) } else { (1.0 - (left / npc.kind.aims_ms() as f32 - 0.7) / 0.3).clamp(0.0, 1.0) }
            }),
            hop,
            recoil: if npc.attacks > 0 { (1.0 - since / 0.3).max(0.0) } else { 0.0 },
            apart: fallen,
        };
        let Ok(children) = below.get(walker.entity) else { continue };
        let mut parts = limbs.iter_many_mut(children);
        while let Some(Ok((limb, home, mut place))) = parts.fetch_next() {
            if is_new {
                *place = foes::pose(npc.kind, *limb, home.0, &doing);
                continue;
            }
            let turn = match (npc.kind, *limb) {
                (NpcKind::Zombie, Limb::Body) => Quat::from_rotation_z(swing * 0.08) * Quat::from_rotation_x(0.10 - hurt * 0.4),
                (NpcKind::Zombie, Limb::Head) => Quat::from_rotation_z(0.22 * (t * 0.9).sin() + swing * 0.1) * Quat::from_rotation_x(0.12 * (t * 1.3).sin() - hurt * 0.5),
                (NpcKind::Zombie, Limb::Arm(s)) => Quat::from_rotation_x(-0.10 + 0.16 * (t * 1.9 + s * 1.3).sin()) * Quat::from_rotation_y(-s * 0.12 + 0.08 * (t * 1.1 + s).sin()),
                (NpcKind::Zombie, Limb::Leg(s)) => Quat::from_rotation_x(-swing * s * if s > 0.0 { 0.55 } else { 0.32 }),
                (NpcKind::Facehugger, Limb::Leg(s)) => Quat::from_rotation_z(s * (0.10 * (t * 3.0).sin() * still + 0.32 * (walker.walk + s).sin() * walker.moving)) * Quat::from_rotation_y(0.22 * (walker.walk * 1.0 + s).cos() * walker.moving),
                (NpcKind::Facehugger, Limb::Tail) => Quat::from_rotation_y(0.5 * (t * 7.0).sin()),
                (NpcKind::Facehugger, _) => Quat::from_rotation_z(0.10 * walker.walk.sin()),
                (NpcKind::Alien, Limb::Body) => Quat::from_rotation_x(0.16 * walker.moving + 0.35 * strike - hurt * 0.25) * Quat::from_rotation_z(swing * 0.05),
                (NpcKind::Alien, Limb::Head) => Quat::from_rotation_x(0.10 + 0.05 * (t * 1.7).sin() + 0.35 * strike - hurt * 0.4) * Quat::from_rotation_y(0.22 * (t * 0.8).sin() * still),
                (NpcKind::Alien, Limb::Arm(s)) => Quat::from_rotation_x(-swing * s * 0.35 - 1.3 * strike * (1.0 - strike) * 4.0 * if (npc.attacks % 2 == 0) == (s > 0.0) { 1.0 } else { 0.35 }) * Quat::from_rotation_z(s * 0.06 * (t * 2.0).sin()),
                (NpcKind::Alien, Limb::Leg(s)) => Quat::from_rotation_x(swing * s * 0.65),
                (NpcKind::Alien, Limb::Tail) => Quat::from_rotation_y(0.45 * (t * 2.1).sin()) * Quat::from_rotation_x(0.10 * (t * 1.4).sin()),
                (NpcKind::Raider | NpcKind::Brute, Limb::Body) => Quat::from_rotation_x(0.14 * walker.moving + 0.30 * strike - hurt * 0.25) * Quat::from_rotation_y(-swing * 0.12) * Quat::from_rotation_z(swing * 0.06),
                (NpcKind::Raider | NpcKind::Brute, Limb::Head) => Quat::from_rotation_x(0.10 + 0.04 * (t * 1.9).sin() - hurt * 0.4 - 0.25 * strike) * Quat::from_rotation_y(0.28 * (t * 0.9).sin() * still),
                // One after the other, from above.
                (NpcKind::Raider | NpcKind::Brute, Limb::Arm(s)) => {
                    let hits = if (npc.attacks % 2 == 0) == (s > 0.0) { 1.0 } else { 0.3 };
                    Quat::from_rotation_x(-swing * s * 0.55 - 2.1 * strike * (1.0 - strike) * 4.0 * hits) * Quat::from_rotation_z(s * (0.05 * (t * 2.0).sin() * still + 0.25 * strike * hits))
                }
                (NpcKind::Raider | NpcKind::Brute, Limb::Leg(s)) => Quat::from_rotation_x(swing * s * 0.75),
                (NpcKind::Raider | NpcKind::Brute, Limb::Tail) => Quat::from_rotation_y(0.40 * (t * 3.1).sin()) * Quat::from_rotation_x(0.12 * (t * 1.7).sin()),
                (NpcKind::Firefighter, Limb::Body) => Quat::from_rotation_x(0.22 * walker.moving) * Quat::from_rotation_z(swing * 0.06),
                (NpcKind::Firefighter, Limb::Head) => Quat::from_rotation_x(0.10 * walker.moving),
                (NpcKind::Firefighter, Limb::Arm(s)) => Quat::from_rotation_x(if sprays { -0.25 + 0.06 * (t * 23.0).sin() } else { swing * s * 0.7 }),
                (NpcKind::Firefighter, Limb::Leg(s)) => Quat::from_rotation_x(-swing * s * 0.9),
                _ => STILL,
            };
            let mut to = home.0;
            to.rotation = turn;
            if !is_new && npc.kind.is_foe() && matches!(limb, Limb::Head | Limb::Arm(_)) {
                // They sit on a body that bends.
                let bend = 0.16 * walker.moving + 0.35 * strike;
                to.translation += Vec3::new(0.0, -0.06, 0.45) * bend;
            }
            *place = to;
        }
    }

    // --- Eggs and mommets ---
    known.things.retain(|id, thing| {
        let keep = rules.things.iter().any(|t| t.id == *id);
        if !keep {
            commands.entity(thing.entity).despawn();
            for _ in 0..if swapped { 3 } else { 14 } {
                let away = fx.chance.direction() * Vec3::new(1.0, 0.8, 1.0);
                let tint = if thing.kind == ThingKind::Egg { SLIME } else { Vec3::new(1.0, 0.85, 0.55) };
                fx.dust(thing.at + Vec3::Y * 0.35 + away * 0.15, away * 1.6 + Vec3::Y * 0.5, 0.13, 0.8, 0.6, tint);
            }
        }
        keep
    });
    // See [`super::perils`] for targets, and [`super::depths`] for what stands in the temple.
    for thing in rules.things.iter().filter(|t| matches!(t.kind, ThingKind::Egg | ThingKind::Mommet)) {
        let ground = stage.middle(thing.pos);
        let known = known.things.entry(thing.id).or_insert_with(|| {
            let mesh = if thing.kind == ThingKind::Egg { &kit.ideas.egg } else { &kit.ideas.mommet };
            let entity = commands.spawn((solid(mesh, &kit.ideas.painted, Transform::from_translation(ground).with_scale(Vec3::ZERO)), ChildOf(root))).id();
            Standing { entity, kind: thing.kind, health: thing.health, shaken: 0.0, at: ground }
        });
        if thing.health < known.health {
            known.shaken = 0.35;
            if thing.kind == ThingKind::Mommet {
                fx.burst(ground + Vec3::Y * 0.6, 5, 2.4, Vec3::new(10.0, 2.0, 14.0));
            }
        }
        known.health = thing.health;
        known.shaken = (known.shaken - dt).max(0.0);
        let shaken = known.shaken / 0.35;
        let age = (now - thing.since) as f32 / 1000.0;
        let grown = (age / 0.25).min(1.0);
        let size = grown * (1.0 + 0.4 * (grown * PI).sin());
        let (turn, scale) = match thing.kind {
            ThingKind::Egg => {
                // Something in it wants to get out.
                let ripe = thing.age(now).powi(3);
                let beat = (clock * (2.0 + 9.0 * ripe)).sin();
                let turn = Quat::from_rotation_z((ripe * 0.10 + shaken * 0.16) * (clock * 24.0).sin()) * Quat::from_rotation_x(-0.22);
                stage.shine_little(ground + Vec3::new(0.0, 0.7, 0.45), WOMB, 300.0 + 900.0 * ripe * (0.6 + 0.4 * beat), 1.7);
                (turn, Vec3::new(1.0 + 0.04 * beat, 1.0 - 0.03 * beat, 1.0 + 0.04 * beat))
            }
            ThingKind::Mommet => {
                let sway = 0.05 * (clock * 2.1 + ground.x).sin() + 0.32 * shaken * (clock * 38.0).sin();
                stage.shine_little(ground + Vec3::new(0.0, 0.9, 0.6), Vec3::new(0.75, 0.25, 1.0), 500.0 + 1500.0 * shaken, 1.9);
                (Quat::from_rotation_x(-0.34) * Quat::from_rotation_z(sway), Vec3::splat(1.05))
            }
            _ => continue,
        };
        if let Ok(mut place) = places.get_mut(known.entity) {
            *place = Transform::from_translation(ground).with_rotation(turn).with_scale(scale * size);
        }
    }

    // --- Foam ---
    for spray in &rules.sprays {
        let share = (now - spray.since) as f32 / Spray::LASTS_MS as f32;
        if share >= 1.0 || dt == 0.0 {
            continue;
        }
        let along = heading(spray.dir);
        let from = stage.middle(spray.pos) + along * 0.35 + Vec3::Y * 0.45;
        let far = spray.reach as f32 + 0.2;
        for _ in 0..(1 + (dt * 130.0) as usize).min(6) {
            let c = &mut fx.chance;
            let off = c.direction() * Vec3::new(0.35, 0.25, 0.35);
            let (speed, life) = (far * c.range(2.6, 4.4), c.range(0.45, 0.9));
            fx.dust(from + off * 0.15, along * speed + off * 1.3, 0.13, life, 0.85, FOAM);
        }
    }
}

/// Those of [`foes`].
fn is_of_foes(kind: NpcKind) -> bool {
    matches!(kind, NpcKind::Pirate | NpcKind::Gunner | NpcKind::Skeleton | NpcKind::Whelp | NpcKind::Outlaw | NpcKind::Bandit | NpcKind::Raptor | NpcKind::Spitter | NpcKind::Soldier | NpcKind::Mouse | NpcKind::Sawbot | NpcKind::Drone | NpcKind::Crab | NpcKind::Jelly)
}

const BONES: Vec3 = Vec3::new(1.1, 1.0, 0.85);
const SMOKE: Vec3 = Vec3::new(0.85, 0.80, 0.75);
const FOAM: Vec3 = Vec3::new(1.9, 2.0, 2.1);

fn set(places: &mut Query<&mut Transform, Without<Limb>>, entity: Entity, at: Vec3, turn: Quat, size: f32) {
    if let Ok(mut place) = places.get_mut(entity) {
        *place = Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(size));
    }
}

/// What is about somebody whom a stopwatch holds.
pub(super) fn tick_around(fx: &mut Fx, middle: Vec3, dt: f32) {
    if fx.chance.unit() < dt * 9.0 {
        let away = fx.chance.direction();
        fx.spark(middle + away * 0.5, away * 0.08, 0.7, 0.016, Vec3::new(9.0, 9.5, 11.0));
    }
}

/// `prey` is the slot of whoever a zombie is after. It wears a scarf in their colour.
/// The player whose colour it wears: a zombie that of its prey, and somebody who is a rabbit their own.
fn sign_of(npc: &Npc, rules: &boomboom_rules::World) -> Option<usize> {
    match npc.kind {
        NpcKind::Zombie => npc.goal.map(|goal| goal as usize),
        NpcKind::Rabbit => (0..rules.players.len()).find(|i| Npc::as_rabbit(&rules.players[*i], *i).id == npc.id),
        _ => None,
    }
}

fn spawn(commands: &mut Commands, kit: &Kit, root: Entity, kind: NpcKind, ground: Vec3, sign: Option<usize>) -> Entity {
    let looks = &kit.ideas;
    let mut whole = commands.spawn((Transform::from_translation(ground - Vec3::Y * if kind == NpcKind::Zombie { 1.1 } else { 0.0 }), Visibility::Inherited, ChildOf(root)));
    whole.with_children(|p| {
        for (mesh, limb, home) in &looks.bodies[kind as usize] {
            let mut part = p.spawn((*limb, Home(*home), solid(mesh, &looks.painted, *home)));
            let eyes = match kind { NpcKind::Raider => Some(invaders::RAIDER_EYES), NpcKind::Brute => Some(invaders::BRUTE_EYES), NpcKind::Skeleton => Some(foes::BONES_EYES), NpcKind::Whelp => Some(foes::WHELP_EYES), NpcKind::Sawbot => Some(machines::SAW_EYES), NpcKind::Drone => Some(machines::DRONE_EYES), _ => None };
            if let Some(eyes) = eyes.filter(|_| *limb == Limb::Head) {
                part.with_children(|h| invaders::put_eyes(h, kit, eyes));
            }
            if (kind, *limb) == (NpcKind::Zombie, Limb::Head) {
                part.with_children(|h| {
                    for side in [-1.0, 1.0] {
                        let eye = Transform::from_xyz(side * 0.078, 0.195, 0.190).with_scale(Vec3::splat(0.017));
                        h.spawn((solid(&kit.ball, &looks.dead_eyes, eye), NotShadowCaster));
                    }
                });
            }
        }
        if is_of_foes(kind) || matches!(kind, NpcKind::Raider | NpcKind::Brute) {
            p.spawn((Frozen, Visibility::Hidden, solid(&kit.chunk, &kit.ice, Transform::from_xyz(0.0, 0.50, 0.03).with_scale(Vec3::new(0.80, 1.08, 0.76)))));
        }
        if let Some(slot) = sign.filter(|_| kind == NpcKind::Rabbit) {
            // Their own hat, a collar, and a tail.
            let hat = Transform::from_xyz(0.0, 0.42, 0.16).with_rotation(Quat::from_rotation_x(0.12)).with_scale(Vec3::splat(0.42));
            p.spawn(solid(&kit.hat, &looks.sheets[slot], hat));
            let collar = Transform::from_xyz(0.0, 0.255, 0.125).with_rotation(Quat::from_rotation_x(0.7)).with_scale(Vec3::new(0.60, 1.5, 0.60));
            p.spawn(solid(&kit.ring, &looks.sheets[slot], collar));
            p.spawn(solid(&kit.ball, &looks.sheets[slot], Transform::from_xyz(0.0, 0.23, -0.25).with_scale(Vec3::splat(0.075))));
        } else if let Some(slot) = sign {
            let scarf = Transform::from_xyz(0.0, 0.715, 0.045).with_scale(Vec3::new(0.62, 1.5, 0.62));
            p.spawn(solid(&kit.ring, &looks.sheets[slot], scarf));
            let end = Transform::from_xyz(0.07, 0.62, 0.21).with_rotation(Quat::from_rotation_z(0.2)).with_scale(Vec3::new(0.055, 0.17, 0.02));
            p.spawn(solid(&kit.chunk, &looks.sheets[slot], end));
        }
    });
    whole.id()
}

/// A facehugger that holds on to a head, as a part of its player.
pub fn hug(parent: &mut ChildSpawnerCommands, kit: &Kit) {
    let looks = &kit.ideas;
    for (mesh, _, home) in &looks.bodies[NpcKind::Facehugger as usize] {
        parent.spawn(solid(mesh, &looks.painted, Transform::from_translation(home.translation - Vec3::Y * 0.14)));
    }
}

/// So that they can be made ready behind the menu.
pub fn samples(kit: &Kit) -> Vec<(Handle<Mesh>, Metal)> {
    let looks = &kit.ideas;
    let mut all = looks.dishes.samples(&looks.painted);
    all.extend(looks.perils.samples());
    all.extend([
        (looks.pits[0].clone(), looks.painted.clone()),
        (looks.curses[0].clone(), looks.cursed.clone()),
        (kit.ball.clone(), looks.spectre.clone()),
        (kit.ball.clone(), looks.rotten.clone()),
    ]);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_all_their_parts() {
        let bodies = bodies();
        assert_eq!(bodies.len(), KINDS.len());
        for (kind, parts) in KINDS.into_iter().zip(&bodies) {
            assert_eq!(kind as usize, KINDS.iter().position(|k| *k == kind).unwrap());
            for (shape, limb, _) in parts {
                shape.check_faces(&format!("{kind:?} {limb:?}"), 20_000);
            }
            assert_eq!(parts.iter().filter(|p| matches!(p.1, Limb::Leg(_))).count(), if kind == NpcKind::Jelly { 6 } else if matches!(kind, NpcKind::Whelp | NpcKind::Drone | NpcKind::Buzzard) { 0 } else { 2 }, "{kind:?}");
        }
    }
}
