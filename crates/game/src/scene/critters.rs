//! Small things with a light of their own: faeries around the ice, and glowbugs in the forest.

use super::{
    Chance,
    fx::Fx,
    kit::{Kit, Metal},
    stage::{Stage, solid, turn_between},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};

/// Which of them live in a level.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Critters {
    Glowbugs,
    Faeries,
}

/// The colours of faeries: rose, gold, mint, sky and violet.
pub const FAERIES: [Vec3; 5] = [
    Vec3::new(1.0, 0.30, 0.52),
    Vec3::new(1.0, 0.62, 0.18),
    Vec3::new(0.22, 1.0, 0.48),
    Vec3::new(0.25, 0.62, 1.0),
    Vec3::new(0.66, 0.30, 1.0),
];
pub const GLOWBUG: Vec3 = Vec3::new(0.62, 1.0, 0.12);

/// Flies around by itself.
#[derive(Component)]
pub struct Flyer {
    kind: Critters,
    colour: Vec3,
    at: Vec3,
    velocity: Vec3,
    /// The tile it circles or wants to sit on, if any.
    home: Option<usize>,
    goal: Vec3,
    /// When to look for something else, by the clock of the stage.
    until: f32,
    /// Sits there with folded wings.
    landed: bool,
    facing: f32,
    /// Makes each of them different.
    phase: f32,
}

/// What moves on one: a wing on that side, or the part of a glowbug that glows.
#[derive(Component, Clone, Copy)]
pub enum Limb {
    Wing(f32),
    Lantern,
}

/// How many of them there are on a board with this many tiles.
fn count(kind: Critters, tiles: f32) -> usize {
    match kind {
        Critters::Glowbugs => (tiles * 0.075).clamp(5.0, 44.0) as usize,
        Critters::Faeries => (tiles * 0.028).clamp(3.0, 14.0) as usize,
    }
}

pub fn spawn(commands: &mut Commands, stage: &Stage, kit: &Kit, root: Entity, kind: Critters) {
    let half = stage.half();
    let mut c = Chance::new(stage.seed.wrapping_add(77));
    for k in 0..count(kind, half.x * half.y * 4.0) {
        let at = Vec3::new(c.range(-half.x, half.x), 0.9, c.range(-half.y, half.y));
        let colour = if kind == Critters::Faeries { FAERIES[k % FAERIES.len()] } else { GLOWBUG };
        let phase = c.range(0.0, TAU);
        let flyer = Flyer { kind, colour, at, velocity: Vec3::ZERO, home: None, goal: at, until: 0.0, landed: false, facing: phase, phase };
        let ball = |material: &Metal, at: Vec3, size: Vec3| {
            (solid(&kit.ball, material, Transform::from_translation(at).with_scale(size)), NotShadowCaster)
        };
        commands.spawn((flyer, Transform::from_translation(at), Visibility::Inherited, ChildOf(root))).with_children(|b| {
            if kind == Critters::Faeries {
                // Only a dot of light. It is a solid thing, so that it can be seen through the ice.
                b.spawn(ball(&kit.faeries[k % kit.faeries.len()], Vec3::ZERO, Vec3::splat(0.014)));
                return;
            }
            b.spawn(ball(&kit.dark, Vec3::new(0.0, 0.0, 0.018), Vec3::new(0.017, 0.013, 0.026)));
            b.spawn(ball(&kit.dark, Vec3::new(0.0, 0.002, 0.048), Vec3::splat(0.010)));
            b.spawn((Limb::Lantern, ball(&kit.lantern, Vec3::new(0.0, -0.002, -0.018), Vec3::splat(0.017))));
            let size = Vec3::new(0.030, 0.002, 0.014);
            for side in [-1.0, 1.0] {
                b.spawn((Limb::Wing(side), Transform::from_xyz(0.0, 0.012, 0.0), Visibility::Inherited))
                    .with_children(|w| _ = w.spawn(ball(&kit.gauze, Vec3::X * side * size.x, size)));
            }
        });
    }
}

pub fn fly(
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    mut flyers: Query<(&mut Flyer, &mut Transform, &Children)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Flyer>>,
) {
    let (dt, t, half) = (stage.dt, stage.clock, stage.half());
    for (mut f, mut place, children) in &mut flyers {
        let f = &mut *f;
        let gone = f.home.is_some_and(|home| !stage.is_home(home, f.kind));
        let in_danger = stage.burns_at(f.at);
        if in_danger && f.landed || gone || t >= f.until {
            look_for_something(f, &stage, &mut fx.chance, half);
        }
        let k = f.phase;
        let (goal, haste) = match (f.kind, f.home) {
            (Critters::Faeries, Some(home)) => {
                // Round and round, close to the ice. Low behind it and higher in front, or from up here
                // they would be seen above it instead of through it.
                let centre = stage.middle_of(home);
                let a = k + t * 1.5 * if k > PI { 1.0 } else { -1.0 };
                let near = Vec2::new(f.at.x - centre.x, f.at.z - centre.z).length() < 1.1;
                let r = 0.34 + 0.04 * (t * 0.9 + k * 2.0).sin();
                let y = 0.36 + 0.19 * a.sin() + 0.04 * (t * 2.3 + k * 3.0).sin();
                // Over whatever is in between.
                (centre + Vec3::new(a.cos() * r, if near { y } else { 1.15 }, a.sin() * r * 0.9), 5.0)
            }
            _ => {
                let sway = if f.home.is_some() { 0.0 } else { 0.35 };
                (f.goal + Vec3::new((t * 1.3 + k).sin(), (t * 1.9 + k).sin() * 0.4, (t * 1.1 + k * 2.0).cos()) * sway, 2.2)
            }
        };
        let goal = if in_danger { goal.with_y(1.7) } else { goal };

        if f.kind == Critters::Glowbugs && f.home.is_some() && !f.landed && f.at.distance(goal) < 0.03 {
            f.landed = true;
            f.until = t + fx.chance.range(3.5, 10.0);
        }
        if f.landed {
            (f.at, f.velocity) = (goal, Vec3::ZERO);
        } else {
            // Drawn to where they want to be, but never faster than this.
            let most = if f.kind == Critters::Faeries { 1.9 } else { 0.95 };
            let wanted = ((goal - f.at) * haste).clamp_length_max(most);
            let ease = 1.0 - (-dt * 4.0).exp();
            f.velocity += (wanted - f.velocity) * ease;
            f.at += f.velocity * dt;
            if f.velocity.xz().length() > 0.05 {
                let wanted = f.velocity.x.atan2(f.velocity.z);
                f.facing += turn_between(f.facing, wanted) * (dt * 6.0).min(1.0);
            }
        }

        // Their light, which is not quite steady.
        let (glow, bob) = match f.kind {
            Critters::Faeries => (0.86 + 0.14 * (t * 5.0 + k * 4.0).sin() * (t * 3.1 + k).cos(), (t * 9.0 + k).sin() * 0.012),
            // Slow and long while they sit.
            _ if f.landed => (0.12 + 0.88 * (0.5 + 0.5 * (t * 1.5 + k * 3.0).sin()).powf(1.5), 0.0),
            _ => (0.06 + 0.94 * (t * 2.3 + k * 3.0 + (t * 0.37 + k).sin()).sin().max(0.0).powf(1.3), (t * 7.0 + k).sin() * 0.008),
        };
        let at = f.at + Vec3::Y * bob;
        let tilt = Quat::from_rotation_x(if f.landed { 0.0 } else { -0.35 });
        // Larger than life, or nobody would see them.
        *place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(f.facing) * tilt).with_scale(Vec3::splat(1.35));
        let mut children = limbs.iter_many_mut(children);
        while let Some(Ok((limb, mut part))) = children.fetch_next() {
            match *limb {
                Limb::Wing(side) => {
                    let beat = if f.landed { -0.12 } else { 0.25 + 0.75 * (t * 55.0 + k).sin() };
                    let back = if f.landed { 1.25 } else { 0.25 };
                    part.rotation = Quat::from_rotation_y(side * back) * Quat::from_rotation_z(side * beat);
                }
                Limb::Lantern => part.scale = Vec3::splat(0.017 * (0.55 + 0.45 * glow)),
            }
        }
        // By day it takes more to be noticed.
        let day = 1.0 + 1.6 * stage.mood.daylight.min(1.0);
        let (strength, reach, halo) = if f.kind == Critters::Faeries { (1000.0, 3.0, 0.05) } else { (420.0, 2.4, 0.06 + 0.02 * day) };
        // From a little higher, or the ground right below would be too bright.
        let high = if f.kind == Critters::Faeries { 0.28 } else { 0.05 };
        stage.shine_little(at + Vec3::Y * high, f.colour, strength * glow, reach);
        fx.glints.push((at, halo, f.colour * if f.kind == Critters::Faeries { 1.1 } else { 2.4 * day } * glow));
    }
}

/// Another piece of ice not far away, a bush to sit on, or just somewhere else.
fn look_for_something(f: &mut Flyer, stage: &Stage, c: &mut Chance, half: Vec2) {
    let from = f.at;
    let reach = if f.kind == Critters::Faeries { 4.6 } else { 5.0 };
    let was = f.home.take();
    f.landed = false;
    f.until = stage.clock + c.range(8.0, 16.0);
    if f.kind == Critters::Faeries || (was.is_none() && c.unit() < 0.6) {
        let near: Vec<usize> = stage.homes(f.kind).filter(|i| Some(*i) != was && stage.middle_of(*i).with_y(from.y).distance(from) < reach).collect();
        f.home = near.get((c.unit() * near.len() as f32) as usize).copied().or(if f.kind == Critters::Faeries { was.filter(|i| stage.is_home(*i, f.kind)) } else { None });
        if let Some(home) = f.home {
            if f.kind == Critters::Glowbugs {
                // On the side of the bush that can be seen.
                let (a, r) = (c.range(-0.5, PI + 0.5), c.range(0.05, 0.27));
                let high = 0.33 + 0.37 * (1.0 - (r / 0.40) * (r / 0.40)).sqrt() + 0.035;
                f.goal = stage.middle_of(home) + Vec3::new(a.cos() * r, high, a.sin() * r);
                f.until = stage.clock + 14.0;
            }
            return;
        }
    }
    let there = from + Vec3::new(c.range(-7.0, 7.0), 0.0, c.range(-5.0, 5.0));
    f.goal = Vec3::new(there.x.clamp(-half.x, half.x), c.range(0.75, 1.25), there.z.clamp(-half.y, half.y));
    if f.kind == Critters::Glowbugs {
        f.until = stage.clock + c.range(3.0, 8.0);
    }
}
