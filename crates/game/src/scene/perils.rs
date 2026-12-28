//! What strikes the board on the co-op levels: guns and tentacles, falling rocks, the breath of a dragon, and gantries
//! over a train. Also what flies, lightning, and the targets that have to be hit.

use super::{
    Chance, dragon, foes,
    fx::{EMBER, FROST, Fx},
    invaders::Block,
    kit::{Kit, Metal, turn_to},
    aloft, depths, machines, showfolk,
    models::{STILL, boulder, polar, v},
    pirates, playthings, raiders, saurs,
    shape::{Paint, Shape, lit, on_ball},
    stage::{Stage, heading, solid},
    valley,
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{Dir, ItemKind, LOADS_MS, Level, Pos, STORM_LASTS_MS, SWINGS_MS, ShotKind, Strike, StrikeKind, TILE, Thing, ThingKind, Threat, World as Rules};
use std::{collections::{HashMap, HashSet}, f32::consts::{PI, TAU}};

/// Whatever is moved here, and not in [`dragon`].
#[derive(Component)]
pub struct Moved;

const ACID: Vec3 = Vec3::new(7.0, 18.0, 1.5);

fn even(_: f32, _: f32) -> f32 {
    1.0
}

// --- Models --------------------------------------------------------------------------------------

/// Lies on a tile that is about to be hit: the corners of a frame, and a cross.
fn mark() -> Shape {
    let mut s = Shape::default();
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        // Its corners.
        s.brick(v(x * 0.33, 0.02, z * 0.42), v(0.11, 0.008, 0.022), 0.0, STILL, Paint::Mould, (1.0, 1.0));
        s.brick(v(x * 0.42, 0.02, z * 0.33), v(0.022, 0.008, 0.11), 0.0, STILL, Paint::Mould, (1.0, 1.0));
    }
    for (x, z) in [(1.0, 1.0), (1.0, -1.0)] {
        let (along, side) = (v(x, 0.0, z) * 0.15, v(-z, 0.0, x) * 0.028);
        for corners in [[along - side, along + side, -along + side, -along - side], [-along - side, -along + side, along + side, along - side]] {
            s.flat(&corners.map(|p| p + Vec3::Y * 0.02), Paint::Mould, 1.0);
        }
    }
    s
}
/// The part of an arm that stands in the water, up to where it bends over the rail.
fn arm_root() -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = [(-4.2, 0.62), (-2.0, 0.60), (-0.8, 0.55), (-0.2, 0.51), (0.16, 0.42), (0.38, 0.24), (0.44, 0.0)].into_iter().map(|(y, r)| (v(0.0, y, 0.0), r)).collect();
    s.tube(&path, 18, |_, t| 1.0 + 0.05 * (t * 60.0).sin(), |u, t, _, n| (Paint::Kraken, lit(0.05, 0.95, n) - if (u * 23.0).sin() * (t * 31.0).sin() > 0.6 { 0.3 } else { 0.0 }));
    s
}
/// A tile of rope, straight up.
fn rope() -> Shape {
    let mut s = Shape::default();
    s.tube(&[(Vec3::ZERO, 0.045), (Vec3::Y, 0.045)], 8, even, |u, t, _, n| (Paint::Canvas, lit(0.1, 0.9, n) - 0.3 * ((u * 1.0 + t * 7.0).fract() < 0.35) as u8 as f32));
    s
}
/// A thin ring with a radius of one tile, that runs over the ground from below the hammer.
fn shock() -> Shape {
    let mut s = Shape::default();
    let path: Vec<(Vec3, f32)> = (0..=48).map(|k| (polar(TAU * k as f32 / 48.0, 1.0, 0.0), 0.030)).collect();
    s.tube(&path, 6, even, |_, _, _, _| (Paint::Facet, 1.0));
    s
}
/// Where the captain is while he swings on a rope, and where that hangs.
pub fn swinging(stage: &Stage, rules: &Rules) -> Option<[Vec3; 2]> {
    let (to, since) = rules.captain()?.swing?;
    let from = stage.middle(rules.boss()?.pos);
    let to = stage.middle(to);
    let t = ((rules.now - since) as f32 / SWINGS_MS as f32).clamp(0.0, 1.0);
    // Down and up again would take him through what stands there, so he lets himself be pulled up first.
    let share = t * t * (3.0 - 2.0 * t);
    let top = from.lerp(to, 0.5) + Vec3::Y * 9.0;
    Some([from.lerp(to, share) + Vec3::Y * (2.3 * (t * PI).sin()), top])
}

/// Turns on the ground below a relic that waits for somebody: a ring with rays around it.
fn halo() -> Shape {
    let mut s = Shape::default();
    let ring = |a: f32, r: f32| polar(a, r, 0.03);
    for k in 0..32 {
        let (a, b) = (k as f32 * TAU / 32.0, (k + 1) as f32 * TAU / 32.0);
        s.flat(&[ring(a, 0.36), ring(b, 0.36), ring(b, 0.40), ring(a, 0.40)], Paint::Mould, 1.0);
    }
    for k in 0..12 {
        let (a, long) = (k as f32 * TAU / 12.0, if k % 3 == 0 { 0.64 } else { 0.52 });
        s.flat(&[ring(a - 0.07, 0.43), ring(a + 0.07, 0.43), ring(a, long)], Paint::Mould, 1.0);
    }
    s
}
/// A stalactite, with its point at the origin and pointing down.
fn stalactite() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1300));
    for k in 0..5 {
        let a = k as f32 * TAU / 4.0;
        let (off, long, wide) = if k == 4 { (Vec3::ZERO, 1.7, 0.40) } else { (polar(a, 0.26, 0.35), c.range(0.7, 1.1), 0.22) };
        s.tube(&[(off, 0.0), (off + Vec3::Y * long * 0.35, wide * 0.42), (off + Vec3::Y * long * 0.8, wide), (off + Vec3::Y * long, wide * 0.8), (off + Vec3::Y * long, 0.0)], 9, |a, t| 1.0 + 0.10 * (a * 3.0 + t * 6.0).sin(), |u, _, _, n| (if k % 2 == 0 { Paint::Coal } else { Paint::Plum }, lit(0.05, 1.0, n) - 0.1 * ((u * 9.0) as i32 % 2) as f32));
    }
    s
}
/// A bridge for signals over the track, with its arm along +z from the origin, `long` tiles, and lamps.
fn gantry(long: f32) -> [Shape; 2] {
    let (mut s, mut light) = (Shape::default(), Shape::default());
    for x in [-0.28, 0.28] {
        for y in [0.70, 1.15] {
            s.brick(v(x, y, long / 2.0), v(0.05, 0.05, long / 2.0), 0.012, STILL, Paint::Iron, (0.2, 1.0));
        }
        let steps = (long / 0.9) as i32;
        for k in 0..steps {
            let (a, b) = (k as f32 * long / steps as f32, (k + 1) as f32 * long / steps as f32);
            let (low, high) = if k % 2 == 0 { (0.70, 1.15) } else { (1.15, 0.70) };
            s.rod(v(x, low, a), v(x, high, b), (0.032, 0.032), 6, Paint::Iron, (0.2, 1.0));
        }
        s.brick(v(x, -1.0, -0.12), v(0.07, 2.2, 0.07), 0.015, STILL, Paint::Iron, (0.1, 0.9));
    }
    // Painted so that it can be seen.
    for k in 0..(long * 1.6) as i32 {
        let z = 0.3 + k as f32 / 1.6;
        s.brick(v(0.0, 0.62, z), v(0.36, 0.045, 0.16), 0.01, STILL, if k % 2 == 0 { Paint::Canvas } else { Paint::Crimson }, (0.3, 1.0));
    }
    for z in [long * 0.3, long * 0.75] {
        s.rod(v(0.0, 0.60, z), v(0.0, 0.42, z), (0.06, 0.10), 10, Paint::Iron, (0.2, 0.9));
        light.ball(v(0.0, 0.40, z), v(0.08, 0.07, 0.08), STILL, 7, Paint::Mould, (1.0, 1.0));
    }
    [s, light]
}
/// Lightning from the origin to one tile above it.
fn bolt(look: usize) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1310 + look as u32));
    let path: Vec<Vec3> = (0..=9).map(|k| if k == 0 || k == 9 { Vec3::Y * (k as f32 / 9.0) } else { v(c.range(-0.075, 0.075), k as f32 / 9.0 + c.range(-0.03, 0.03), c.range(-0.075, 0.075)) }).collect();
    for pair in path.windows(2) {
        s.rod(pair[0], pair[1], (0.013, 0.013), 5, Paint::Facet, (1.0, 1.0));
    }
    for k in [3, 6] {
        let end = path[k] + v(c.range(-0.2, 0.2), 0.16, c.range(-0.2, 0.2));
        s.rod(path[k], end, (0.008, 0.002), 4, Paint::Facet, (1.0, 1.0));
    }
    s
}
/// Floats above whatever has to be hit.
fn pointer() -> Shape {
    let mut s = Shape::default();
    s.crystal(v(0.0, 0.05, 0.0), v(0.0, -0.20, 0.0), 0.13, Paint::Amber, (0.7, 1.0));
    s.crystal(v(0.0, 0.05, 0.0), v(0.0, 0.14, 0.0), 0.13, Paint::Amber, (0.7, 1.0));
    s
}

/// Wood in an iron basket, for a fire that can be seen from the sea. And what is left of it.
fn beacon(is_hit: bool) -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1320));
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0 + 0.5;
        let to = if is_hit { polar(a + 0.9, 0.12, 0.30) } else { polar(a + 0.3, 0.14, 0.85) };
        s.rod(polar(a, 0.40, 0.0), to, (0.050, 0.040), 7, Paint::Timber, (0.1, 0.95));
    }
    if is_hit {
        for k in 0..12 {
            let at = polar(c.range(0.0, TAU), c.range(0.05, 0.36), 0.08);
            s.rod(at, at + (c.direction() * v(1.0, 0.2, 1.0)) * 0.22, (0.042, 0.030), 6, if k % 3 == 0 { Paint::Bark } else { Paint::Coal }, (0.0, 0.7));
        }
        return s;
    }
    for (y, r) in [(0.70, 0.18), (0.86, 0.26), (1.02, 0.31)] {
        let hoop: Vec<(Vec3, f32)> = (0..=18).map(|k| if k == 18 { 0.0 } else { k as f32 * TAU / 18.0 }).map(|a| (polar(a, r, y), 0.020)).collect();
        s.tube(&hoop, 6, even, |_, _, _, n| (Paint::Iron, lit(0.2, 1.0, n)));
    }
    for k in 0..9 {
        let a = k as f32 * TAU / 9.0;
        s.tube(&[(polar(a, 0.05, 0.62), 0.018), (polar(a, 0.18, 0.70), 0.018), (polar(a, 0.31, 1.03), 0.018), (polar(a, 0.34, 1.12), 0.0)], 6, even, |_, _, _, n| (Paint::Iron, lit(0.2, 1.0, n)));
    }
    for k in 0..8 {
        let a = k as f32 * 2.4;
        s.rod(polar(a, 0.20, 0.80), polar(a + 2.7, 0.18, 1.10), (0.045, 0.040), 6, Paint::Bark, (0.1, 0.9));
    }
    s
}
/// A gun of the other ship, which points at the players, and what is left of it.
fn silenced() -> Shape {
    let mut s = Shape::default();
    s.add(&pirates::gun(), Transform::from_xyz(0.05, 0.12, 0.0).with_rotation(Quat::from_rotation_z(0.75) * Quat::from_rotation_y(0.5)));
    let mut c = Chance::new(1330);
    for _ in 0..9 {
        let at = polar(c.range(0.0, TAU), c.range(0.1, 0.42), 0.04);
        s.brick(at, v(0.12, 0.022, 0.030), 0.008, Quat::from_rotation_y(c.range(0.0, PI)), Paint::Timber, (0.1, 0.9));
    }
    s
}
/// What the chain of the drawbridge is on.
fn winch(is_hit: bool) -> Shape {
    let mut s = Shape::default();
    for x in [-0.30, 0.30] {
        if is_hit && x > 0.0 {
            s.brick(v(x, 0.12, 0.10), v(0.05, 0.34, 0.16), 0.02, Quat::from_rotation_z(1.25), Paint::Timber, (0.1, 0.9));
            continue;
        }
        s.brick(v(x, 0.36, 0.0), v(0.05, 0.36, 0.16), 0.02, STILL, Paint::Timber, (0.1, 0.95));
        s.brick(v(x, 0.05, 0.0), v(0.07, 0.05, 0.38), 0.02, STILL, Paint::Timber, (0.1, 0.85));
    }
    let y = if is_hit { 0.26 } else { 0.56 };
    let turn = if is_hit { Quat::from_rotation_z(-0.55) } else { STILL };
    let mut drum = Shape::default();
    drum.rod(v(-0.38, 0.0, 0.0), v(0.38, 0.0, 0.0), (0.045, 0.045), 8, Paint::Iron, (0.2, 1.0));
    drum.rod(v(-0.22, 0.0, 0.0), v(0.22, 0.0, 0.0), (0.15, 0.15), 14, Paint::Timber, (0.1, 0.9));
    for k in 0..if is_hit { 2 } else { 6 } {
        // The chain around it.
        let hoop: Vec<(Vec3, f32)> = (0..=16).map(|j| if j == 16 { 0.0 } else { j as f32 * TAU / 16.0 }).map(|a| (v(-0.17 + 0.07 * k as f32, 0.170 * a.sin(), 0.170 * a.cos()), 0.028 + 0.010 * (a * 8.0).sin())).collect();
        drum.tube(&hoop, 6, even, |_, _, _, n| (Paint::Iron, lit(0.1, 1.0, n)));
    }
    // A wheel with handles.
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0;
        drum.rod(v(0.40, 0.0, 0.0), v(0.40, 0.33 * a.sin(), 0.33 * a.cos()), (0.022, 0.024), 6, Paint::Straw, (0.2, 1.0));
    }
    let rim: Vec<(Vec3, f32)> = (0..=20).map(|k| if k == 20 { 0.0 } else { k as f32 * TAU / 20.0 }).map(|a| (v(0.40, 0.24 * a.sin(), 0.24 * a.cos()), 0.026)).collect();
    drum.tube(&rim, 6, even, |_, _, _, n| (Paint::Brass, lit(0.2, 1.0, n)));
    s.add(&drum, Transform::from_xyz(0.0, y, 0.0).with_rotation(turn));
    s
}
/// A bow as wide as the tile, which points at the dragon.
fn ballista() -> Shape {
    let mut s = Shape::default();
    for (x, z) in [(-0.32, 0.30), (0.32, 0.30), (0.0, -0.34)] {
        s.rod(v(x, 0.0, z), v(x * 0.2, 0.52, z * 0.2), (0.050, 0.055), 7, Paint::Timber, (0.1, 0.95));
    }
    let turn = Quat::from_rotation_x(0.38);
    let mut top = Shape::default();
    top.brick(v(0.0, 0.0, 0.0), v(0.075, 0.050, 0.52), 0.02, STILL, Paint::Timber, (0.15, 1.0));
    for side in [-1.0, 1.0] {
        top.tube(&[(v(side * 0.05, 0.03, -0.42), 0.055), (v(side * 0.26, 0.05, -0.44), 0.048), (v(side * 0.46, 0.05, -0.30), 0.034), (v(side * 0.54, 0.05, -0.18), 0.0)], 8, even, |_, _, _, n| (Paint::Iron, lit(0.2, 1.0, n)));
        top.rod(v(side * 0.52, 0.055, -0.20), v(0.0, 0.065, 0.30), (0.012, 0.012), 5, Paint::Canvas, (0.4, 1.0));
        top.brick(v(side * 0.085, 0.05, 0.40), v(0.03, 0.03, 0.09), 0.01, STILL, Paint::Brass, (0.2, 1.0));
    }
    s.add(&top, Transform::from_xyz(0.0, 0.58, 0.0).with_rotation(turn));
    s
}
/// What it shoots, along −z.
fn spear() -> Shape {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.0, 0.36), v(0.0, 0.0, -0.55), (0.026, 0.026), 7, Paint::Straw, (0.2, 1.0));
    s.crystal(v(0.0, 0.0, -0.52), v(0.0, 0.0, -0.80), 0.060, Paint::Chrome, (0.2, 1.0));
    for k in 0..3 {
        let a = PI / 2.0 + k as f32 * TAU / 3.0;
        s.leaf(v(0.0, 0.0, 0.22), v(0.12 * a.cos(), 0.12 * a.sin(), 0.16), 0.11, Vec3::Y, Paint::Crimson, (0.4, 1.0));
    }
    s
}
/// The valve of a brake: a pipe out of the floor, a gauge, and a wheel, which is another model.
fn valve() -> Shape {
    let mut s = Shape::default();
    s.brick(v(0.0, 0.05, 0.0), v(0.34, 0.05, 0.34), 0.02, STILL, Paint::Iron, (0.1, 0.9));
    s.turned(&[(0.17, 0.10), (0.17, 0.16), (0.11, 0.18), (0.11, 0.56), (0.16, 0.58), (0.16, 0.66), (0.07, 0.70), (0.05, 0.86), (0.0, 0.88)], 16, |_, _, _, n| (Paint::Copper, lit(0.1, 1.0, n)));
    s.tube(&[(v(0.0, 0.40, 0.0), 0.065), (v(-0.28, 0.40, 0.0), 0.065), (v(-0.34, 0.34, 0.0), 0.065), (v(-0.34, 0.05, 0.0), 0.065)], 9, even, |_, _, _, n| (Paint::Copper, lit(0.1, 1.0, n)));
    let turn = Quat::from_rotation_x(PI / 2.0 - 0.6);
    s.rod(v(0.17, 0.44, 0.14), v(0.17, 0.44, 0.14) + turn * Vec3::Y * 0.05, (0.11, 0.11), 14, Paint::Brass, (0.2, 1.0));
    s.rod(v(0.17, 0.44, 0.14) + turn * Vec3::Y * 0.045, v(0.17, 0.44, 0.14) + turn * Vec3::Y * 0.056, (0.09, 0.09), 14, Paint::Canvas, (0.5, 1.0));
    s
}
fn valve_wheel() -> Shape {
    let mut s = Shape::default();
    let rim: Vec<(Vec3, f32)> = (0..=24).map(|k| if k == 24 { 0.0 } else { k as f32 * TAU / 24.0 }).map(|a| (polar(a, 0.29, 0.0), 0.040)).collect();
    s.tube(&rim, 8, even, |_, _, _, n| (Paint::Crimson, lit(0.2, 1.0, n)));
    for k in 0..5 {
        s.rod(Vec3::ZERO, polar(k as f32 * TAU / 5.0, 0.28, 0.0), (0.040, 0.028), 6, Paint::Crimson, (0.2, 1.0));
    }
    s.ball(Vec3::ZERO, v(0.07, 0.05, 0.07), STILL, 7, Paint::Brass, (0.2, 1.0));
    s
}
/// Rubble, where something has come down.
fn rubble() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1340));
    for _ in 0..9 {
        let size = c.range(0.07, 0.17);
        let at = polar(c.range(0.0, TAU), c.range(0.0, 0.36), size * 0.4);
        boulder(&mut s, &mut c, at, v(size, size * 0.8, size), 8, 5, Paint::Coal);
    }
    s
}
fn lava_bomb() -> Shape {
    let (mut s, mut c) = (Shape::default(), Chance::new(1350));
    boulder(&mut s, &mut c, Vec3::ZERO, Vec3::splat(0.40), 12, 9, Paint::Garnet);
    boulder(&mut s, &mut c, v(0.0, 0.05, 0.0), Vec3::splat(0.42), 16, 9, Paint::Slate);
    s
}
fn shot_ball() -> Shape {
    let mut s = Shape::default();
    s.sheet(12, 8, |u, t| on_ball(u, t), |_, _, _, n| (Paint::Iron, lit(0.0, 0.9, n)));
    s
}

/// How long the arm of a kraken is.
const ARM: f32 = 8.6;

pub struct Props {
    pub dragon: dragon::Looks,
    pub raiders: raiders::Looks,
    pub tyrant: saurs::Looks,
    pub toys: playthings::Looks,
    pub machines: machines::Looks,
    pub depths: depths::Looks,
    pub aloft: aloft::Looks,
    pub showfolk: showfolk::Looks,
    /// By [`relic_look`]: as it lies there or is held, and what glows on it.
    pub relics: [(Handle<Mesh>, Option<Handle<Mesh>>); 9],
    pub runes: Metal,
    halo: Handle<Mesh>,
    /// What the players wear, by level, see [`super::people`].
    pub tricorn: Handle<Mesh>,
    pub bandana: Handle<Mesh>,
    pub helmet: Handle<Mesh>,
    pub plume: Handle<Mesh>,
    pub stetson: Handle<Mesh>,
    pub pith: Handle<Mesh>,
    pub nightcap: Handle<Mesh>,
    pub pompon: Handle<Mesh>,
    pub hard_hat: Handle<Mesh>,
    pub hat_lamp: Handle<Mesh>,
    pub diving_helmet: Handle<Mesh>,
    pub helmet_rings: Handle<Mesh>,
    pub cap: Handle<Mesh>,
    pub scarf: Handle<Mesh>,
    mark: Handle<Mesh>,
    /// From faint to bright.
    alarm: [Metal; 5],
    arm: Handle<Mesh>,
    arm_root: Handle<Mesh>,
    rope: Handle<Mesh>,
    shock: Handle<Mesh>,
    stalactite: Handle<Mesh>,
    rubble: Handle<Mesh>,
    gantry: [Handle<Mesh>; 2],
    lamp: Metal,
    bolts: [Handle<Mesh>; 4],
    lightning: Metal,
    pointer: Handle<Mesh>,
    gold: Metal,
    /// While it waits, and once it has been hit.
    beacon: [Handle<Mesh>; 2],
    gun: [Handle<Mesh>; 2],
    winch: [Handle<Mesh>; 2],
    ballista: Handle<Mesh>,
    spear: Handle<Mesh>,
    valve: Handle<Mesh>,
    wheel: Handle<Mesh>,
    shot: Handle<Mesh>,
    /// A stone out of a volcano, and spit.
    bomb: Handle<Mesh>,
    acid: Metal,
    tracer: Metal,
    lead: Metal,
}
impl Props {
    pub fn new(meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, painted: &Metal) -> Self {
        // Hardly there, but for what shines on it.
        let paints = mats.get(painted).expect("the paint is there").base_color_texture.clone();
        let bubble = mats.add(StandardMaterial {
            base_color_texture: paints.clone(),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        });
        // Light in water: a ray of it that has edges, what that lights up, and shafts from far above that fade out.
        let shafts = mats.add(StandardMaterial { base_color_texture: paints.clone(), base_color: Color::linear_rgb(1.5, 2.7, 2.6), unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() });
        let water = mats.add(StandardMaterial {
            base_color_texture: paints.clone(),
            emissive: LinearRgba::rgb(7.0, 7.0, 7.0),
            emissive_texture: paints.clone(),
            emissive_exposure_weight: 1.0,
            perceptual_roughness: 0.12,
            reflectance: 0.6,
            ..default()
        });
        let wind = mats.add(StandardMaterial { base_color_texture: paints.clone(), base_color: Color::linear_rgb(0.62, 0.70, 0.80), unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() });
        let spotlight = mats.add(StandardMaterial { base_color_texture: paints.clone(), base_color: Color::linear_rgb(1.0, 0.86, 0.56), unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() });
        let air = [[0.34, 0.29, 0.15], [0.085, 0.080, 0.050]].map(|[r, g, b]| {
            mats.add(StandardMaterial { base_color: Color::linear_rgb(r, g, b), unlit: true, alpha_mode: AlphaMode::Add, ..default() })
        });
        let mut glow = |[r, g, b]: [f32; 3], base: f32, strength: f32| {
            mats.add(StandardMaterial {
                base_color: Color::linear_rgb(r * base, g * base, b * base),
                emissive: LinearRgba::rgb(r, g, b) * strength,
                emissive_exposure_weight: 1.0,
                perceptual_roughness: 0.5,
                ..default()
            })
        };
        let mut mesh = |shape: Shape| meshes.add(shape.finish());
        Props {
            dragon: dragon::Looks::new(&mut mesh, &mut glow),
            raiders: raiders::Looks::new(&mut mesh),
            tyrant: saurs::Looks::new(&mut mesh, &mut glow),
            toys: playthings::Looks::new(&mut mesh, &mut glow, bubble),
            machines: machines::Looks::new(&mut mesh, &mut glow),
            depths: depths::Looks::new(&mut mesh, &mut glow, air, shafts, water),
            aloft: aloft::Looks::new(&mut mesh, &mut glow, wind),
            showfolk: showfolk::Looks::new(&mut mesh, &mut glow, spotlight),
            relics: [(mesh(foes::hand_cannon()), None), (mesh(foes::storm_hammer()), Some(mesh(foes::hammer_light()))), (mesh(foes::revolver()), None), (mesh(valley::boomerang()), None), (mesh(playthings::blaster()), None), (mesh(machines::rail_gun()), Some(mesh(machines::rail_light()))), (mesh(depths::trident()), Some(mesh(depths::trident_light()))), (mesh(aloft::grapnel_and_hook()), None), (mesh(showfolk::wand()), Some(mesh(showfolk::wand_light())))],
            runes: glow([0.25, 0.70, 1.0], 0.5, 900.0),
            halo: mesh(halo()),
            tricorn: mesh(foes::tricorn(Paint::Canvas, Paint::Brass, true)),
            bandana: mesh(foes::bandana(Paint::Canvas)),
            helmet: mesh(foes::helmet()),
            plume: mesh(foes::plume()),
            stetson: mesh(foes::stetson(Paint::Canvas, Paint::Canvas)),
            pith: mesh(valley::pith()),
            nightcap: mesh(playthings::nightcap()),
            pompon: mesh(playthings::pompon()),
            hard_hat: mesh(machines::hard_hat()),
            hat_lamp: mesh(machines::hat_lamp()),
            diving_helmet: mesh(depths::diving_helmet()),
            helmet_rings: mesh(depths::helmet_rings()),
            cap: mesh(aloft::cap()),
            scarf: mesh(aloft::scarf()),
            mark: mesh(mark()),
            alarm: [30.0, 90.0, 220.0, 480.0, 900.0].map(|strength| glow([1.0, 0.09, 0.03], 0.35, strength)),
            arm: mesh(pirates::tentacle(ARM, 0.75, 0.46)),
            arm_root: mesh(arm_root()),
            rope: mesh(rope()),
            shock: mesh(shock()),
            stalactite: mesh(stalactite()),
            rubble: mesh(rubble()),
            gantry: gantry(5.2).map(&mut mesh),
            lamp: glow([1.0, 0.10, 0.05], 0.5, 2600.0),
            bolts: [0, 1, 2, 3].map(|look| mesh(bolt(look))),
            lightning: glow([0.55, 0.78, 1.0], 1.0, 9000.0),
            pointer: mesh(pointer()),
            gold: glow([1.0, 0.62, 0.10], 0.6, 260.0),
            beacon: [mesh(beacon(false)), mesh(beacon(true))],
            gun: [mesh(pirates::gun()), mesh(silenced())],
            winch: [mesh(winch(false)), mesh(winch(true))],
            ballista: mesh(ballista()),
            spear: mesh(spear()),
            valve: mesh(valve()),
            wheel: mesh(valve_wheel()),
            shot: mesh(shot_ball()),
            bomb: mesh(lava_bomb()),
            acid: glow([0.45, 1.0, 0.08], 0.5, 420.0),
            tracer: glow([1.0, 0.85, 0.40], 1.0, 4200.0),
            lead: glow([1.0, 0.35, 0.10], 1.0, 1500.0),
        }
    }
    /// So that they can be made ready behind the menu.
    pub fn samples(&self) -> Vec<(Handle<Mesh>, Metal)> {
        vec![(self.mark.clone(), self.alarm[0].clone())]
    }
}
/// Which of [`Props::relics`] this is.
pub fn relic_look(kind: ItemKind) -> Option<usize> {
    [ItemKind::HandCannon, ItemKind::StormHammer, ItemKind::Revolver, ItemKind::Boomerang, ItemKind::BubbleBlaster, ItemKind::RailGun, ItemKind::Trident, ItemKind::Grapnel, ItemKind::MagicWand].iter().position(|k| *k == kind)
}

// --- Showing them --------------------------------------------------------------------------------

/// What there is of a target.
struct Target {
    /// Before it is hit, afterwards, and whatever moves on it.
    whole: Entity,
    broken: Option<Entity>,
    moving: Option<Entity>,
    pointer: Entity,
    was_hit: Option<i64>,
    turned: f32,
}

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    marks: HashMap<(u32, Pos), Entity>,
    /// Arms, rocks, and gantries.
    bodies: HashMap<u32, Vec<Entity>>,
    landed: HashSet<u32>,
    shots: HashMap<u32, Entity>,
    /// Those that are no fire.
    /// Those that no fire comes with.
    spits: HashMap<u32, ShotKind>,
    bolts: HashMap<(i64, usize), Entity>,
    targets: HashMap<u32, Target>,
    /// Those that lie there, and the halos below them.
    relics: HashMap<Pos, [Entity; 2]>,
    dragon: Option<dragon::Pose>,
    raiders: Option<raiders::Gang>,
    rope: Option<Entity>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    kit: Res<Kit>,
    mut known: Local<Known>,
    mut places: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), (With<Moved>, Without<Block>)>,
    mut parts: Query<(&dragon::Part, &mut Transform, &mut MeshMaterial3d<StandardMaterial>), Without<Moved>>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    if known.root != Some(root) {
        *known = Known { root: Some(root), ..default() };
    }
    if rules.coop.is_none() && !rules.level.is_arena() {
        return;
    }
    let known = &mut *known;
    let props = &kit.ideas.perils;
    let paint = &kit.ideas.painted;
    let now = rules.now;
    let mut put = |mesh: &Handle<Mesh>, material: &Metal, place: Transform| commands.spawn((Moved, solid(mesh, material, place), ChildOf(root))).id();
    let mut to = |entity: Entity, place: Transform| {
        if let Ok((mut old, ..)) = places.get_mut(entity) {
            *old = place;
        }
    };

    // --- Strikes ---
    let mut wanted = HashSet::new();
    let mut brightness = vec![];
    for strike in &rules.strikes {
        for pos in rules.tiles_of(strike) {
            let at = strike.hits_at(pos);
            if now >= at {
                continue;
            }
            wanted.insert((strike.id, pos));
            let share = ((now - strike.since) as f32 / (at - strike.since) as f32).clamp(0.0, 1.0);
            let middle = stage.middle(pos);
            let mark = *known.marks.entry((strike.id, pos)).or_insert_with(|| put(&props.mark, &props.alarm[0], Transform::from_translation(middle).with_scale(Vec3::ZERO)));
            let beat = 0.5 + 0.5 * (stage.clock * (7.0 + 16.0 * share * share)).sin();
            let size = (share * 9.0).min(1.0) * (1.0 - 0.07 * beat);
            to(mark, Transform::from_translation(middle).with_scale(v(size, 1.0, size)));
            brightness.push((mark, ((1.4 + 3.4 * share * (0.45 + 0.55 * beat)) as usize).min(4)));
        }
        show_strike(&mut stage, &mut fx, rules, props, paint, known, strike, &mut put, &mut to);
    }
    // Where the captain is about to land, and what he hangs on.
    if let Some((at, since)) = rules.captain().and_then(|c| c.swing) {
        let share = ((now - since) as f32 / SWINGS_MS as f32).clamp(0.0, 1.0);
        for pos in std::iter::once(at).chain([Dir::Up, Dir::Down, Dir::Left, Dir::Right].map(|d| at + d)).filter(|p| rules.is_walkable(*p)) {
            wanted.insert((u32::MAX, pos));
            let middle = stage.middle(pos);
            let mark = *known.marks.entry((u32::MAX, pos)).or_insert_with(|| put(&props.mark, &props.alarm[0], Transform::from_translation(middle).with_scale(Vec3::ZERO)));
            let size = (share * 6.0).min(1.0);
            to(mark, Transform::from_translation(middle).with_scale(v(size, 1.0, size)));
            brightness.push((mark, 1 + (share * 3.9) as usize));
        }
    }
    let hangs = swinging(&stage, rules);
    if hangs.is_some() || known.rope.is_some() {
        let rope = *known.rope.get_or_insert_with(|| put(&props.rope, paint, Transform::from_scale(Vec3::ZERO)));
        to(rope, hangs.map_or(Transform::from_scale(Vec3::ZERO), |[at, top]| {
            let hand = at + Vec3::Y * 1.75;
            Transform::from_translation(hand).with_rotation(Quat::from_rotation_arc(Vec3::Y, (top - hand).normalize_or(Vec3::Y))).with_scale(v(1.0, top.distance(hand), 1.0))
        }));
    }
    // Those on the other track.
    if rules.coop.as_ref().is_some_and(|c| c.threat() == Threat::Raid) {
        let gang = known.raiders.get_or_insert_with(|| raiders::Gang::new(&kit, &mut put));
        raiders::follow(gang, &mut stage, &mut fx, rules, &mut to);
    }
    known.marks.retain(|key, entity| wanted.contains(key) || { commands.entity(*entity).despawn(); false });
    known.bodies.retain(|id, all| rules.strikes.iter().any(|s| s.id == *id) || { all.iter().for_each(|e| commands.entity(*e).despawn()); false });
    known.landed.retain(|id| rules.strikes.iter().any(|s| s.id == *id));
    for (mark, level) in brightness {
        if let Ok((_, _, mut material)) = places.get_mut(mark) && material.0 != props.alarm[level] {
            material.0 = props.alarm[level].clone();
        }
    }

    // --- What flies ---
    known.shots.retain(|id, entity| rules.shots.iter().any(|s| s.id == *id) || {
        if let Ok((place, ..)) = places.get(*entity) {
            match known.spits.get(id) {
                Some(ShotKind::Bubble) => (0..12).for_each(|_| { let away = fx.chance.direction(); fx.water(place.translation + away * 0.25, away * 1.5, 0.030) }),
                Some(ShotKind::Cork) => (0..5).for_each(|_| { let away = fx.chance.direction(); fx.puff(place.translation, away * 0.9, 0.09, 0.4, 0.4) }),
                Some(ShotKind::Pie) => (0..16).for_each(|_| { let away = fx.chance.direction(); fx.dust(place.translation + away * 0.1, away * 1.9 + Vec3::Y, 0.10, 0.7, 0.9, Vec3::new(1.0, 0.96, 0.90)) }),
                Some(ShotKind::Acid) => fx.burst(place.translation, 7, 3.2, ACID),
                Some(ShotKind::Zap) => fx.burst(place.translation, 22, 4.4, Vec3::new(7.0, 15.0, 26.0)),
                _ => fx.burst(place.translation, 7, 3.2, EMBER),
            }
        }
        commands.entity(*entity).despawn();
        false
    });
    for shot in &rules.shots {
        let way = heading(shot.dir);
        let spot = Vec2::new(shot.pos.x as f32 + shot.offset.x as f32 / TILE as f32, shot.pos.y as f32 + shot.offset.y as f32 / TILE as f32);
        // Sparks from above fly over the blocks.
        let at = stage.place(spot) + Vec3::Y * if shot.kind == ShotKind::Zap { 1.12 } else { 0.46 };
        let turn = Quat::from_rotation_y(turn_to(shot.dir));
        let mesh = match shot.kind {
            ShotKind::Boomerang => &props.relics[3].0,
            ShotKind::Bubble => &props.toys.sphere,
            ShotKind::Cork => &props.toys.cork,
            ShotKind::Pie => &props.showfolk.pie,
            _ => &props.shot,
        };
        let turn = if shot.kind == ShotKind::Boomerang { Quat::from_rotation_y(stage.clock * 26.0) * Quat::from_rotation_z(PI / 2.0) } else { turn };
        let (material, size) = match shot.kind {
            ShotKind::Cannonball => (paint, Vec3::splat(0.15)),
            ShotKind::Bullet => (&props.tracer, v(0.030, 0.030, 0.26)),
            ShotKind::Lead => (&props.lead, v(0.055, 0.055, 0.12)),
            ShotKind::Boomerang => (paint, Vec3::splat(2.1)),
            ShotKind::Bubble => (&props.toys.bubble, v(0.30 + 0.03 * (stage.clock * 17.0).sin(), 0.30 - 0.03 * (stage.clock * 17.0).sin(), 0.32)),
            ShotKind::Cork => (paint, Vec3::splat(1.3)),
            ShotKind::Pie => (paint, Vec3::splat(0.21)),
            ShotKind::Zap => (&props.machines.spark, v(0.10, 0.10, 0.10) * (1.0 + 0.45 * (stage.clock * 70.0).sin())),
            ShotKind::Acid => (&props.acid, Vec3::splat(0.115 + 0.02 * (stage.clock * 23.0).sin())),
        };
        let place = Transform::from_translation(at).with_rotation(turn).with_scale(size);
        let entity = *known.shots.entry(shot.id).or_insert_with(|| {
            if matches!(shot.kind, ShotKind::Boomerang | ShotKind::Acid | ShotKind::Bubble | ShotKind::Cork | ShotKind::Zap | ShotKind::Pie) {
                known.spits.insert(shot.id, shot.kind);
                if shot.kind == ShotKind::Cork {
                    (0..5).for_each(|_| { let off = fx.chance.direction() * 0.3; fx.puff(at, way * 1.2 + off, 0.09, 0.6, 0.5) });
                }
                return commands.spawn((Moved, solid(mesh, material, place), ChildOf(root))).id();
            }
            // Fire and smoke out of the barrel.
            let (count, force) = if shot.kind == ShotKind::Cannonball { (16, 1.0) } else { (6, 0.55) };
            for _ in 0..count {
                let off = fx.chance.direction() * 0.35;
                fx.puff(at + way * 0.1, (way * 1.8 + off) * force, 0.13 * force, 0.9, 0.45);
            }
            fx.explosion(at + way * 0.05, 0.22 * force, 0.02, false);
            commands.spawn((Moved, solid(&props.shot, material, place), NotShadowCaster, ChildOf(root))).id()
        });
        if let Ok((mut old, ..)) = places.get_mut(entity) {
            *old = place;
        }
        if shot.kind == ShotKind::Boomerang {
            let a = stage.clock * 26.0;
            fx.puff(at + v(a.cos(), 0.0, a.sin()) * 0.3, Vec3::ZERO, 0.05, 0.25, 0.30);
        } else if shot.kind == ShotKind::Bubble {
            if fx.chance.unit() < stage.dt * 30.0 {
                let off = fx.chance.direction() * 0.25;
                fx.water(at + off, off + Vec3::Y * 0.4, 0.018);
            }
            stage.shine_little(at, Vec3::new(0.5, 0.85, 1.0), 2_500.0, 2.0);
        } else if shot.kind == ShotKind::Cork {
            fx.puff(at - way * 0.15, Vec3::ZERO, 0.035, 0.35, 0.30);
        } else if shot.kind == ShotKind::Pie {
            if fx.chance.unit() < stage.dt * 26.0 {
                let off = fx.chance.direction() * 0.4;
                fx.dust(at - way * 0.1, off + Vec3::Y * 0.3, 0.045, 0.5, 0.9, Vec3::new(1.0, 0.96, 0.90));
            }
        } else if shot.kind == ShotKind::Acid {
            if fx.chance.unit() < stage.dt * 40.0 {
                let off = fx.chance.direction() * 0.5;
                fx.spark(at, off - way * 0.8, 0.45, 0.026, ACID);
            }
            stage.shine_little(at, Vec3::new(0.45, 1.0, 0.15), 2_500.0, 2.0);
        } else if shot.kind == ShotKind::Cannonball {
            fx.puff(at - way * 0.1, -way * 0.4, 0.07, 0.7, 0.4);
            stage.shine(at, Vec3::new(1.0, 0.5, 0.2), 5_000.0);
        } else {
            stage.shine_little(at, Vec3::new(1.0, 0.65, 0.25), 2_500.0, 2.2);
        }
    }

    // --- Lightning ---
    known.bolts.retain(|(since, _), entity| rules.storms.iter().any(|s| s.since == *since) || { commands.entity(*entity).despawn(); false });
    for storm in &rules.storms {
        let share = (now - storm.since) as f32 / STORM_LASTS_MS as f32;
        // The hammer is in front of whoever has it.
        let holder = rules.players.iter().find(|p| p.pos == storm.from && p.item.kind == ItemKind::StormHammer);
        let ahead = holder.map_or(Vec3::ZERO, |p| { let (x, y) = p.facing.delta(); v(x as f32, 0.0, -y as f32) * 0.80 });
        let from = stage.middle(storm.from) + ahead + Vec3::Y * 0.12;
        // The ground heaves in a ring that runs out from there.
        for (k, delay) in [0.0, 0.10].into_iter().enumerate() {
            let entity = *known.bolts.entry((storm.since, 100 + k)).or_insert_with(|| commands.spawn((Moved, solid(&props.shock, &props.lightning, Transform::from_scale(Vec3::ZERO)), NotShadowCaster, ChildOf(root))).id());
            let on = ((share - delay) / 0.55).clamp(0.0, 1.0);
            let wide = (1.0 - (1.0 - on).powi(3)) * (2.3 - 0.7 * k as f32);
            let high = if on >= 1.0 { 0.0 } else { 2.6 * (1.0 - on) };
            if let Ok((mut old, ..)) = places.get_mut(entity) {
                *old = Transform::from_translation(from - Vec3::Y * 0.04).with_scale(if high > 0.0 { v(wide, high, wide) } else { Vec3::ZERO });
            }
        }
        if !known.bolts.contains_key(&(storm.since, 0)) {
            for k in 0..54 {
                let way = Quat::from_rotation_y(TAU * k as f32 / 54.0) * Vec3::X;
                let fast = fx.chance.range(2.6, 6.5);
                fx.puff(from + way * 0.25, way * fast + Vec3::Y * 0.5, 0.26, 1.1, 0.5);
                // Clods and chips fly up and come down again.
                fx.spark(from + way * 0.2, way * fast * 0.45 + Vec3::Y * (2.0 + 0.6 * fast), 1.0, 0.045, Vec3::new(0.30, 0.26, 0.22));
            }
            fx.burst(from + Vec3::Y * 0.1, 40, 7.5, FROST);
        }
        // One comes down on the hammer, and goes on from there.
        let ends = std::iter::once((from + v(0.6, 9.0, -1.5), from)).chain(storm.hits.iter().map(|hit| (from, stage.middle(*hit) + Vec3::Y * 0.5)));
        let ends: Vec<(Vec3, Vec3)> = ends.collect();
        for (k, (a, b)) in ends.into_iter().enumerate() {
            let along = b - a;
            let entity = *known.bolts.entry((storm.since, k)).or_insert_with(|| {
                fx.burst(b, 18, 5.0, FROST);
                commands.spawn((Moved, solid(&props.bolts[k % 4], &props.lightning, Transform::from_scale(Vec3::ZERO)), NotShadowCaster, ChildOf(root))).id()
            });
            // Flickers, and gets thinner.
            let step = now / 55;
            let twist = Quat::from_axis_angle(Vec3::Y, (step * 7 + k as i64 * 3) as f32 * 1.9);
            let wide = if step % 3 == 2 { 0.4 } else { 1.0 } * (1.0 - share).max(0.0) * (1.6 + 0.10 * along.length());
            if let Ok((mut old, ..)) = places.get_mut(entity) {
                *old = Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y)) * twist).with_scale(v(wide, along.length(), wide));
            }
            stage.shine(b + Vec3::Y * 0.7, Vec3::new(0.55, 0.75, 1.0), 60_000.0 * (1.0 - share).max(0.0).powi(2));
        }
        if share < 0.22 {
            stage.thump(1.0);
        }
    }

    // --- Targets ---
    known.targets.retain(|id, target| rules.things.iter().any(|t| t.id == *id) || {
        [Some(target.whole), target.broken, target.moving, Some(target.pointer)].into_iter().flatten().for_each(|e| commands.entity(e).despawn());
        false
    });
    for thing in rules.things.iter().filter(|t| t.kind == ThingKind::Target) {
        show_target(&mut commands, &mut stage, &mut fx, rules, props, paint, known, thing, root, &mut places);
    }

    // --- Relics that lie there ---
    known.relics.retain(|pos, both| rules.square(*pos).is_some_and(|s| s.item.kind.is_relic()) || {
        both.iter().for_each(|e| commands.entity(*e).despawn());
        false
    });
    let lying: Vec<(Pos, ItemKind)> = rules.squares().filter(|(_, s)| s.item.kind.is_relic()).map(|(pos, s)| (pos, s.item.kind)).collect();
    for (pos, kind) in lying {
        let Some(look) = relic_look(kind) else { continue };
        let at = stage.middle(pos);
        let [entity, halo] = *known.relics.entry(pos).or_insert_with(|| {
            let whole = commands.spawn((Moved, solid(&props.relics[look].0, paint, Transform::default()), ChildOf(root))).id();
            if let Some(light) = &props.relics[look].1 {
                commands.entity(whole).with_child((solid(light, &props.runes, Transform::default()), NotShadowCaster));
            }
            let halo = commands.spawn((Moved, solid(&props.halo, &props.gold, Transform::default()), NotShadowCaster, ChildOf(root))).id();
            [whole, halo]
        });
        if let Ok((mut old, ..)) = places.get_mut(halo) {
            *old = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(stage.clock * -0.7)).with_scale(Vec3::splat(1.0 + 0.06 * (stage.clock * 3.1).sin()));
        }
        // The smallest of them would be easy to miss.
        let size = if kind == ItemKind::Revolver { 2.6 } else { 1.75 };
        let turn = Quat::from_rotation_y(stage.clock * 1.6) * Quat::from_rotation_x(PI * 0.62);
        if let Ok((mut old, ..)) = places.get_mut(entity) {
            *old = Transform::from_translation(at + Vec3::Y * (0.72 + 0.06 * (stage.clock * 2.4).sin())).with_rotation(turn).with_scale(Vec3::splat(size));
        }
        stage.shine_little(at + Vec3::Y * 1.5, Vec3::new(1.0, 0.82, 0.42), 9_000.0, 3.2);
        if fx.chance.unit() < stage.dt * 14.0 {
            let away = polar(fx.chance.range(0.0, TAU), 0.42, 0.05);
            fx.spark(at + away, Vec3::Y * 3.6, 0.7, 0.030, Vec3::new(16.0, 12.0, 4.0));
        }
    }

    // --- The dragon ---
    if rules.coop.as_ref().is_some_and(|c| c.dragon.is_some()) {
        if known.dragon.is_none() {
            known.dragon = Some(dragon::spawn(&mut commands, &stage, &kit, root));
        }
        if let Some(pose) = &mut known.dragon {
            dragon::pose(&mut stage, &mut fx, rules, &kit, pose, &mut parts);
        }
    }
}

/// What comes down on the board, or over it.
#[allow(clippy::too_many_arguments)]
fn show_strike(
    stage: &mut Stage,
    fx: &mut Fx,
    rules: &Rules,
    props: &Props,
    paint: &Metal,
    known: &mut Known,
    strike: &Strike,
    put: &mut impl FnMut(&Handle<Mesh>, &Metal, Transform) -> Entity,
    to: &mut impl FnMut(Entity, Transform),
) {
    let now = rules.now;
    // Seconds until it hits, or since then.
    let left = (strike.at - now) as f32 / 1000.0;
    let area = strike.area;
    let middle = stage.place(Vec2::new((area.from.x + area.to.x) as f32, (area.from.y + area.to.y) as f32) / 2.0);
    let has_landed = left <= 0.0 && known.landed.insert(strike.id);
    match strike.kind {
        StrikeKind::Cannonball => {
            let body = known.bodies.entry(strike.id).or_insert_with(|| vec![put(&props.shot, paint, Transform::from_scale(Vec3::ZERO))]);
            // From far behind the board, in a high arc.
            let t = (left / 1.1).clamp(0.0, 1.0);
            let at = middle + v(1.5 * t, 0.3 + 11.0 * t, -9.0 * t);
            let is_there = left > 0.0 && left < 1.1;
            to(body[0], Transform::from_translation(at).with_scale(Vec3::splat(if is_there { 0.20 } else { 0.0 })));
            if is_there {
                fx.puff(at, Vec3::Y * 0.2, 0.09, 0.8, 0.35);
            }
        }
        StrikeKind::Tentacle => {
            let (dx, dy) = strike.way.delta();
            let way = v(dx as f32, 0.0, -dy as f32);
            let first = Pos::new(if dx < 0 { area.to.x } else { area.from.x }, if dy < 0 { area.to.y } else { area.from.y });
            let long = (area.to.x - area.from.x + area.to.y - area.from.y) as f32;
            let edge = stage.middle(first) - way * 1.45;
            let body = known.bodies.entry(strike.id).or_insert_with(|| vec![put(&props.arm, paint, Transform::from_scale(Vec3::ZERO)), put(&props.arm_root, paint, Transform::from_scale(Vec3::ZERO))]);
            // Comes out of the water, leans back, and falls onto the board. Then it is drawn back.
            let warns = (strike.at - strike.since) as f32 / 1000.0;
            let since = warns - left;
            let up = (since / 0.8).clamp(0.0, 1.0);
            let up = up * up * (3.0 - 2.0 * up);
            let falls = (1.0 - (left / 0.26).clamp(0.0, 1.0)).powi(2);
            let gone = ((-left - 0.45) / 0.45).clamp(0.0, 1.0);
            let sway = 0.07 * (stage.clock * 3.1).sin() * (1.0 - falls);
            let back = 0.38 * (since / warns).clamp(0.0, 1.0) * (1.0 - falls);
            // It bends above the rail, and not through it.
            let lean = (PI / 2.0 + 0.045) * falls * (1.0 - gone) - back - sway;
            let turn = Quat::from_rotation_y(f32::atan2(-way.z, way.x)) * Quat::from_rotation_z(-lean);
            let stands = edge + Vec3::Y * (0.62 - (ARM + 1.0) * (1.0 - up) - 5.0 * gone * gone);
            to(body[0], Transform::from_translation(stands).with_rotation(turn).with_scale(v(1.0, (long + 2.4) / ARM, 1.0)));
            to(body[1], Transform::from_translation(stands).with_rotation(turn * Quat::from_rotation_z(lean * 0.92)));
            if up < 1.0 || gone > 0.2 {
                for _ in 0..2 {
                    let away = fx.chance.direction() * v(1.0, 0.0, 1.0);
                    let up = fx.chance.range(2.0, 4.5);
                    fx.water(edge + away * 0.5 - Vec3::Y * 0.6, away * 1.5 + Vec3::Y * up, 0.05);
                }
            }
            if has_landed {
                stage.thump(0.9);
                for pos in area.tiles() {
                    let at = stage.middle(pos);
                    for _ in 0..7 {
                        let away = fx.chance.direction() * v(1.0, 0.3, 1.0);
                        fx.water(at + Vec3::Y * 0.2, away * 2.6 + Vec3::Y * 2.0, 0.045);
                        fx.puff(at + away * 0.3 + Vec3::Y * 0.1, away * 1.5, 0.14, 0.7, 0.35);
                    }
                }
            }
        }
        StrikeKind::Stalactite => {
            let tiles: Vec<Pos> = rules.tiles_of(strike);
            let body = known.bodies.entry(strike.id).or_insert_with(|| tiles.iter().flat_map(|_| [put(&props.stalactite, paint, Transform::from_scale(Vec3::ZERO)), put(&props.rubble, paint, Transform::from_scale(Vec3::ZERO))]).collect());
            for (k, (pos, pair)) in tiles.iter().zip(body.chunks(2)).enumerate() {
                let at = stage.middle(*pos);
                let turn = Quat::from_rotation_y(k as f32 * 2.3);
                // As things fall.
                let high = if left > 0.0 { 4.9 * ((left + 0.04 * k as f32) * 1.7).powi(2) * 2.0 } else { 0.0 };
                let is_there = left > 0.0 && left < 0.75;
                to(pair[0], Transform::from_translation(at + Vec3::Y * high).with_rotation(turn).with_scale(Vec3::splat(if is_there { 1.0 } else { 0.0 })));
                let sinks = ((-left - 0.5) / 0.4).clamp(0.0, 1.0);
                to(pair[1], Transform::from_translation(at - Vec3::Y * 0.3 * sinks).with_rotation(turn).with_scale(Vec3::splat(if left <= 0.0 { 1.15 } else { 0.0 })));
                if left > 0.0 && fx.chance.unit() < stage.dt * 9.0 {
                    // Grit that comes down before.
                    let off = fx.chance.direction() * v(0.4, 0.0, 0.4);
                    fx.dust(at + off + Vec3::Y * 2.6, Vec3::Y * -2.4, 0.05, 0.9, 0.5, Vec3::new(0.62, 0.52, 0.48));
                }
                if has_landed {
                    for _ in 0..9 {
                        let away = fx.chance.direction() * v(1.0, 0.25, 1.0);
                        fx.dust(at + away * 0.2 + Vec3::Y * 0.15, away * 2.3, 0.20, 1.0, 0.55, Vec3::new(0.62, 0.52, 0.48));
                    }
                    fx.burst(at + Vec3::Y * 0.2, 6, 4.0, EMBER);
                }
            }
            if has_landed {
                stage.thump(0.75);
            }
        }
        // See [`dragon`], [`saurs`], [`playthings`], [`machines`] and those after them.
        StrikeKind::Breath | StrikeKind::Bite | StrikeKind::Charge | StrikeKind::Paw | StrikeKind::Pop | StrikeKind::Rattle | StrikeKind::Punch | StrikeKind::ToyBall | StrikeKind::Ram | StrikeKind::Slag | StrikeKind::Weld | StrikeKind::Rush | StrikeKind::Gulp | StrikeKind::Flop | StrikeKind::Dive | StrikeKind::Bolt | StrikeKind::Tumble | StrikeKind::Hoop | StrikeKind::Cards | StrikeKind::Juggled | StrikeKind::Claw | StrikeKind::Tail | StrikeKind::Gust => {}
        StrikeKind::Volley => raiders::show_volley(stage, fx, rules, strike),
        StrikeKind::Dynamite => {
            let body = known.bodies.entry(strike.id).or_insert_with(|| vec![put(&props.raiders.dynamite, paint, Transform::from_scale(Vec3::ZERO))]);
            to(body[0], raiders::throw(stage, fx, rules, strike, left));
        }
        StrikeKind::LavaBomb => {
            let body = known.bodies.entry(strike.id).or_insert_with(|| vec![put(&props.bomb, paint, Transform::from_scale(Vec3::ZERO))]);
            // Out of the mountain behind the board, and almost straight down.
            let t = (left / 1.3).clamp(0.0, 1.0);
            let at = if rules.coop.as_ref().is_some_and(|c| c.dragon.is_some()) {
                // Spat by the dragon, in a high arc.
                dragon::mouth(stage).lerp(middle, 1.0 - t) + Vec3::Y * (0.3 + 5.5 * (t * PI).sin())
            } else {
                middle + v(2.0 * t, 0.3 + 11.0 * t, -5.0 * t)
            };
            let is_there = left > 0.0 && left < 1.3;
            to(body[0], Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::XYZ, t * 7.0, t * 5.0, 0.0)).with_scale(Vec3::splat(if is_there { 1.0 } else { 0.0 })));
            if is_there {
                fx.flame(at, v(0.5, 2.0, -1.5), 0.34, stage.dt * 2.0);
                let off = fx.chance.direction() * 1.2;
                fx.spark(at, off + Vec3::Y, 0.7, 0.03, EMBER);
                stage.shine(at + Vec3::Y * 0.4, Vec3::new(1.0, 0.40, 0.10), 26_000.0);
            }
            if has_landed {
                stage.thump(0.7);
                fx.burst(middle + Vec3::Y * 0.3, 40, 6.5, EMBER);
            }
        }
        StrikeKind::Gantry => {
            let is_back = area.from.y > 0;
            let body = known.bodies.entry(strike.id).or_insert_with(|| vec![put(&props.gantry[0], paint, Transform::from_scale(Vec3::ZERO)), put(&props.gantry[1], &props.lamp, Transform::from_scale(Vec3::ZERO))]);
            // Where it would hit just now, also before and after the board.
            let (first, last) = (strike.hits_at(Pos::new(area.to.x, area.from.y)), strike.hits_at(Pos::new(area.from.x, area.from.y)));
            let pace = (last - first) as f32 / (area.to.x - area.from.x).max(1) as f32;
            let x = area.to.x as f32 - (now - first) as f32 / pace.max(1.0);
            // Its post stands beside the train.
            let y = if is_back { rules.height as f32 + 0.35 } else { -1.35 };
            let turn = if is_back { STILL } else { Quat::from_rotation_y(PI) };
            let is_there = x > -40.0 && x < rules.width as f32 + 45.0;
            let place = Transform::from_translation(stage.place(Vec2::new(x, y))).with_rotation(turn).with_scale(Vec3::splat(if is_there { 1.0 } else { 0.0 }));
            body.iter().for_each(|e| to(*e, place));
            if (-1.0..rules.width as f32 + 1.0).contains(&x) {
                stage.thump(0.25);
                stage.shine(place.translation + v(0.0, 1.1, if is_back { 2.0 } else { -2.0 }), Vec3::new(1.0, 0.18, 0.10), 16_000.0);
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn show_target(
    commands: &mut Commands,
    stage: &mut Stage,
    fx: &mut Fx,
    rules: &Rules,
    props: &Props,
    paint: &Metal,
    known: &mut Known,
    thing: &Thing,
    root: Entity,
    places: &mut Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), (With<Moved>, Without<Block>)>,
) {
    let (now, clock, dt) = (rules.now, stage.clock, stage.dt);
    let at = stage.middle(thing.pos);
    let number = rules.coop.as_ref().map_or(0, |c| c.stage);
    // What it looks like, whole and broken, and what moves on it.
    let (whole, broken, moving) = match (rules.level, number) {
        (Level::PirateCoop, 0) => (&props.beacon[0], Some(&props.beacon[1]), None),
        (Level::PirateCoop, _) => (&props.gun[0], Some(&props.gun[1]), None),
        (Level::DragonCoop, 0) => (&props.winch[0], Some(&props.winch[1]), None),
        (Level::DragonCoop, _) => (&props.ballista, None, Some(&props.spear)),
        _ => (&props.valve, None, Some(&props.wheel)),
    };
    let target = known.targets.entry(thing.id).or_insert_with(|| {
        let mut put = |mesh: &Handle<Mesh>, material: &Metal| commands.spawn((Moved, solid(mesh, material, Transform::from_translation(at).with_scale(Vec3::splat(1.12))), ChildOf(root))).id();
        Target { whole: put(whole, paint), broken: broken.map(|m| put(m, paint)), moving: moving.map(|m| put(m, paint)), pointer: put(&props.pointer, &props.gold), was_hit: None, turned: 0.0 }
    });
    let is_waiting = thing.hit_at.is_none();
    if thing.hit_at.is_some() && target.was_hit != thing.hit_at {
        fx.explosion(at + Vec3::Y * 0.5, 0.45, 0.05, false);
        fx.burst(at + Vec3::Y * 0.6, 40, 5.5, EMBER);
        for _ in 0..16 {
            let away = fx.chance.direction() * v(1.0, 0.6, 1.0);
            fx.puff(at + away * 0.3 + Vec3::Y * 0.4, away * 1.6 + Vec3::Y * 0.6, 0.20, 1.3, 0.5);
        }
        stage.thump(0.6);
    }
    target.was_hit = thing.hit_at;
    let mut show = |entity: Entity, is_there: bool| {
        if let Ok((_, mut visibility, _)) = places.get_mut(entity) {
            visibility.set_if_neq(if is_there { Visibility::Inherited } else { Visibility::Hidden });
        }
    };
    show(target.whole, is_waiting || target.broken.is_none());
    target.broken.into_iter().for_each(|e| show(e, !is_waiting));
    show(target.pointer, is_waiting);
    let mut to = |entity: Entity, place: Transform| {
        if let Ok((mut old, ..)) = places.get_mut(entity) {
            *old = place;
        }
    };
    let bob = 1.72 + 0.09 * (clock * 3.4 + at.x).sin();
    to(target.pointer, Transform::from_translation(at + Vec3::Y * bob).with_rotation(Quat::from_rotation_y(clock * 2.2)).with_scale(Vec3::splat(1.15)));
    let since = thing.hit_at.map_or(0.0, |hit| (now - hit) as f32 / 1000.0);
    match (rules.level, number) {
        (Level::PirateCoop, 0) => {
            if is_waiting {
                let top = at + Vec3::Y * 1.22;
                fx.flame(top, Vec3::Y * 1.1, 0.24, dt * 2.0);
                stage.shine(top + v(0.0, 0.5, 0.3), Vec3::new(1.0, 0.50, 0.16), 16_000.0 * (0.9 + 0.1 * (clock * 13.0 + at.x).sin()));
                if fx.chance.unit() < dt * 7.0 {
                    fx.puff(top + Vec3::Y * 0.5, v(0.5, 1.6, 0.0), 0.16, 2.2, 0.35);
                }
            } else if fx.chance.unit() < dt * 4.0 {
                fx.puff(at + Vec3::Y * 0.3, v(0.3, 0.8, 0.0), 0.12, 1.6, 0.3);
            }
        }
        (Level::PirateCoop, _) => {
            if !is_waiting && fx.chance.unit() < dt * 6.0 {
                fx.puff(at + Vec3::Y * 0.4, v(0.3, 1.0, 0.0), 0.14, 1.8, 0.4);
            }
        }
        (Level::DragonCoop, 0) => {}
        (Level::DragonCoop, _) => {
            // The spear flies at the dragon, and later another one lies there.
            let chest = dragon::heart(stage);
            let rest = at + v(0.0, 0.76, 0.0);
            // It is turned to where the dragon is.
            let round = Quat::from_rotation_y(f32::atan2(rest.x - chest.x, rest.z - chest.z));
            let aim = round * Quat::from_rotation_x(0.38);
            to(target.whole, Transform::from_translation(at).with_rotation(round).with_scale(Vec3::splat(1.12)));
            let loads = LOADS_MS as f32 / 1000.0;
            let place = if is_waiting {
                Transform::from_translation(rest).with_rotation(aim)
            } else if since < 0.38 {
                let t = since / 0.38;
                let way = (chest - rest).normalize_or(Vec3::NEG_Z);
                let on = rest.lerp(chest, t) + Vec3::Y * 1.2 * (t * PI).sin();
                fx.spark(on, -way, 0.4, 0.02, EMBER);
                Transform::from_translation(on).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, way))
            } else {
                // Slides in from behind while it is loaded.
                let t = ((since - loads + 1.4) / 1.4).clamp(0.0, 1.0);
                Transform::from_translation(rest + aim * Vec3::Z * 0.7 * (1.0 - t)).with_rotation(aim).with_scale(Vec3::splat(t))
            };
            if (0.38..0.38 + 0.05).contains(&since) {
                fx.burst(chest, 50, 7.0, Vec3::new(24.0, 5.0, 1.5));
                fx.explosion(chest, 0.7, 0.10, false);
            }
            target.moving.into_iter().for_each(|e| to(e, place));
            if is_waiting {
                stage.shine_little(at + v(0.0, 1.8, 0.9), Vec3::new(1.0, 0.80, 0.5), 4_500.0, 2.8);
            }
        }
        _ => {
            // The wheel spins, and steam comes out.
            target.turned += dt * if is_waiting { 0.0 } else { 14.0 * (-since * 0.9).exp() };
            let place = Transform::from_translation(at + v(0.0, 1.0, 0.0)).with_rotation(Quat::from_rotation_x(0.35) * Quat::from_rotation_y(target.turned)).with_scale(Vec3::splat(1.12));
            target.moving.into_iter().for_each(|e| to(e, place));
            if !is_waiting && fx.chance.unit() < dt * 34.0 * (-since * 0.25).exp().max(0.15) {
                let off = fx.chance.direction() * 0.4;
                fx.puff(at + v(-0.3, 0.35, 0.1), v(-1.4, 1.3, 0.5) + off, 0.13, 1.1, 0.5);
            }
            if is_waiting {
                stage.shine_little(at + v(0.0, 1.8, 0.9), Vec3::new(1.0, 0.55, 0.40), 3_000.0, 2.4);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        let [frame, lamps] = gantry(5.0);
        let mut all = vec![("mark", mark()), ("halo", halo()), ("stalactite", stalactite()), ("gantry", frame), ("lamps", lamps), ("pointer", pointer()), ("silenced", silenced()), ("ballista", ballista()), ("spear", spear()), ("valve", valve()), ("wheel", valve_wheel()), ("rubble", rubble()), ("ball", shot_ball()), ("bomb", lava_bomb()), ("arm root", arm_root()), ("rope", rope()), ("shock", shock())];
        all.extend((0..4).map(|look| ("bolt", bolt(look))));
        for is_hit in [false, true] {
            all.extend([("beacon", beacon(is_hit)), ("winch", winch(is_hit))]);
        }
        all.iter().for_each(|(name, shape)| shape.check(name));
    }
}
