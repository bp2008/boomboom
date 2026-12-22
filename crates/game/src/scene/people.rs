//! The old men, built from separate solid parts that move against each other.

use super::{
    fx::{FROST, Fx, PORTAL},
    kit::{Kit, Metal, turn_to},
    stage::{Stage, solid, turn_between},
};
use crate::round::Round;
use bevy::prelude::*;
use boomboom_rules::{ItemKind, Level};
use std::f32::consts::{PI, TAU};

#[derive(Component)]
pub struct Person {
    index: usize,
    spot: Vec2,
    /// Goes up by half a turn per stride.
    walk: f32,
    moving: f32,
    facing: f32,
    health: i32,
    /// Seconds left of being thrown about.
    hurt: f32,
    /// How far they have fallen over, from 0 to 1.
    fallen: f32,
    sick: bool,
}

/// Parts that move by themselves.
#[derive(Component, Clone, Copy)]
pub enum Part {
    Body,
    Foot(f32),
    Hand(f32),
}

/// Parts that are only there at times.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Extra {
    Angel,
    Specs,
    Ice,
    /// Ordinary eyes, which the others take the place of.
    Eyes,
}

#[derive(Component)]
pub struct Skin;

fn spawn(commands: &mut Commands, stage: &Stage, kit: &Kit, index: usize, slot: usize, spot: Vec2, winter: bool) -> Entity {
    let clothes = &kit.clothes[slot];
    let ball = |material: &Metal, at: [f32; 3], size: [f32; 3]| {
        solid(&kit.ball, material, Transform::from_translation(at.into()).with_scale(size.into()))
    };
    let person = Person {
        index,
        spot,
        walk: 0.0,
        moving: 0.0,
        facing: 0.0,
        health: 100,
        hurt: 0.0,
        fallen: 0.0,
        sick: false,
    };
    let root = stage.root.expect("a stage to stand on");
    let mut whole = commands.spawn((person, Transform::from_translation(stage.place(spot)), Visibility::Inherited, ChildOf(root)));
    whole.with_children(|p| {
        p.spawn((Part::Body, Transform::default(), Visibility::Inherited)).with_children(|b| {
            b.spawn(solid(&kit.torso, &clothes.coat, Transform::from_xyz(0.0, 0.09, 0.0).with_scale(Vec3::new(1.12, 1.0, 1.08))));
            b.spawn(solid(&kit.belt, &clothes.trim, Transform::from_xyz(0.0, 0.40, 0.0)));
            b.spawn(solid(&kit.ring, &clothes.trim, Transform::from_xyz(0.0, 0.125, 0.0).with_scale(Vec3::new(1.88, 1.7, 1.82))));
            for y in [0.20, 0.29, 0.38] {
                let out = 0.285 - (y - 0.16) * 0.30;
                b.spawn(ball(&kit.gold, [0.0, y, out], [0.02, 0.02, 0.014]));
            }
            // A head wider than the rest of him.
            b.spawn((Skin, ball(&kit.skin, [0.0, 0.68, 0.0], [0.245, 0.21, 0.215])));
            b.spawn((Skin, ball(&kit.skin, [0.0, 0.665, 0.22], [0.045, 0.04, 0.045])));
            b.spawn(ball(&kit.hair, [0.0, 0.68, -0.075], [0.234, 0.152, 0.166]));
            b.spawn(ball(&kit.dark, [0.0, 0.555, 0.155], [0.095, 0.055, 0.065]));
            b.spawn(ball(&kit.teeth, [0.0, 0.592, 0.198], [0.062, 0.018, 0.025]));
            for s in [-1.0, 1.0] {
                // Sleeves.
                b.spawn(ball(&clothes.coat, [s * 0.26, 0.36, 0.02], [0.10, 0.12, 0.11]));
                b.spawn(ball(&kit.hair, [s * 0.21, 0.68, -0.02], [0.058, 0.09, 0.105]));
                b.spawn((Skin, ball(&kit.skin, [s * 0.245, 0.655, 0.03], [0.032, 0.05, 0.036])));
                // Smiling eyes: a small arch each.
                for side in [-1.0, 1.0] {
                    let at = Vec3::new(s * 0.094 + side * 0.021, 0.72, 0.189);
                    let place = Transform::from_translation(at)
                        .with_rotation(Quat::from_rotation_y(s * 0.4) * Quat::from_rotation_z(-side * 0.6))
                        .with_scale(Vec3::new(0.033, 0.011, 0.018));
                    b.spawn((Extra::Eyes, solid(&kit.ball, &kit.dark, place)));
                }
                b.spawn((Extra::Angel, Visibility::Hidden, ball(&kit.eyes, [s * 0.09, 0.72, 0.184], [0.036, 0.040, 0.03])));
                b.spawn((Extra::Specs, Visibility::Hidden, ball(&kit.eyes, [s * 0.09, 0.72, 0.195], [0.070, 0.054, 0.024])));
                b.spawn((Extra::Specs, Visibility::Hidden, ball(&kit.dark, [s * 0.09, 0.72, 0.188], [0.083, 0.066, 0.022])));
            }
            b.spawn((Extra::Angel, Visibility::Hidden, solid(&kit.ring, &kit.halo_gold, Transform::from_xyz(0.0, 1.02, 0.0))));
            if winter {
                b.spawn(solid(&kit.hat, &clothes.hat, Transform::from_xyz(0.0, 0.77, -0.02).with_scale(Vec3::splat(0.9))));
                b.spawn(solid(&kit.ring, &kit.fur, Transform::from_xyz(0.0, 0.79, -0.02).with_scale(Vec3::new(1.24, 1.8, 1.24))));
                b.spawn(ball(&kit.fur, [0.0, 1.09, -0.02], [0.055, 0.055, 0.055]));
            }
            b.spawn((Extra::Ice, Visibility::Hidden, solid(&kit.chunk, &kit.ice, Transform::from_xyz(0.0, 0.48, 0.0).with_scale(Vec3::new(0.85, 1.05, 0.8)))));
        });
        for s in [-1.0, 1.0] {
            p.spawn((Part::Foot(s), ball(&kit.leather, [s * 0.13, 0.06, 0.14], [0.10, 0.065, 0.14])));
            let mut hand = p.spawn((Part::Hand(s), Transform::from_xyz(s * 0.32, 0.30, 0.04), Visibility::Inherited));
            hand.with_children(|h| {
                h.spawn(ball(&kit.leather, [0.0, 0.0, 0.0], [0.07, 0.07, 0.07]));
                h.spawn(ball(&clothes.trim, [-s * 0.02, 0.045, -0.015], [0.078, 0.042, 0.078]));
                if s < 0.0 {
                    let stick = Transform::from_xyz(0.0, -0.29, 0.05).with_scale(Vec3::new(0.022, 0.36, 0.022));
                    h.spawn(solid(&kit.rod, &kit.wood, stick));
                    let crook = Transform::from_xyz(0.0, 0.07, 0.0).with_rotation(Quat::from_rotation_z(PI / 2.0));
                    h.spawn(solid(&kit.crook, &kit.wood, crook));
                }
            });
        }
    });
    whole.id()
}

#[allow(clippy::too_many_arguments)]
pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    kit: Res<Kit>,
    mut people: Query<(Entity, &mut Person, &mut Transform)>,
    mut extras: Query<(&Extra, &mut Visibility)>,
    mut skins: Query<&mut MeshMaterial3d<StandardMaterial>, With<Skin>>,
    below: Query<&Children>,
    mut shown: Local<Option<(u32, Entity)>>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let spots = round.spots();
    let this = (round.number, root);
    if *shown != Some(this) {
        // Those of the round before went with its root.
        *shown = Some(this);
        for (i, spot) in spots.players.iter().enumerate() {
            spawn(&mut commands, &stage, &kit, i, round.slots[i], *spot, rules.level == Level::Snow);
        }
        return;
    }

    let dt = stage.dt;
    let mut angels = vec![];
    for (entity, mut p, mut place) in &mut people {
        let Some(player) = rules.players.get(p.index) else { continue };
        let target = spots.players[p.index];
        let frozen = player.is_frozen(rules.now);
        let iced = player.iced && frozen;

        // --- Moving ---
        let before = p.spot;
        let gap = target - p.spot;
        if gap.length() > 1.6 {
            // A portal, a teleporter or an earthquake.
            for at in [p.spot, target].map(|s| stage.place(s) + Vec3::Y * 0.5) {
                fx.burst(at, 24, 5.0, PORTAL);
            }
            p.spot = target;
        } else if rules.is_smooth() {
            p.spot = target;
        } else {
            // Glides after somebody who moves in steps.
            p.spot += gap * (1.0 - (-dt * 22.0).exp());
        }
        let went = if gap.length() > 1.6 { 0.0 } else { p.spot.distance(before) };
        p.walk += went * TAU;
        let speed = if dt > 0.0 { (went / dt).min(4.0) } else { 0.0 };
        p.moving += (speed.min(1.0) - p.moving) * (dt * 14.0).min(1.0);
        p.facing += turn_between(p.facing, turn_to(player.facing)) * (dt * 18.0).min(1.0);

        // --- What happens to them ---
        if player.health < p.health && p.health > 0 {
            p.hurt = 0.45;
            fx.burst(place.translation + Vec3::Y * 0.6, 8, 3.0, Vec3::new(24.0, 3.0, 2.0));
        }
        p.health = player.health;
        p.hurt = (p.hurt - dt).max(0.0);
        let down = !player.is_alive() || (player.slipping.is_some() && frozen);
        p.fallen = (p.fallen + if down { dt * 6.0 } else { -dt * 8.0 }).clamp(0.0, 1.0);

        // --- Putting them there ---
        let hurt = p.hurt / 0.45;
        let mut at = stage.place(p.spot);
        at.y = (hurt * PI).sin() * 0.25;
        let mut turn = Quat::from_rotation_y(p.facing);
        if player.slipping.is_some() && frozen {
            // On his back and spinning.
            turn = Quat::from_rotation_y(stage.clock * 9.0) * Quat::from_rotation_x(-PI / 2.0 * p.fallen);
            at.y += 0.24 * p.fallen;
        } else if p.fallen > 0.0 {
            turn = Quat::from_rotation_y(0.35) * Quat::from_rotation_x(-PI / 2.0 * p.fallen);
            // Laid out in the middle of the tile, head at the far side.
            at += Vec3::new(0.0, 0.24, 0.42) * p.fallen;
        } else if rules.winner() == Some(p.index) {
            at.y += (stage.clock * 7.0).sin().abs() * 0.4;
            turn = Quat::from_rotation_y((stage.clock * 3.5).sin() * 0.6);
        }
        // Everybody leans back a little, so that more than their heads can be seen from up here.
        let lean = Quat::from_rotation_x(-0.30 * (1.0 - p.fallen));
        *place = Transform::from_translation(at).with_rotation(lean * turn).with_scale(Vec3::splat(1.12));

        if player.has_angel && player.is_alive() {
            angels.push(at + Vec3::Y * 1.6);
        }
        if !player.is_alive() && fx.chance.unit() < dt * 3.0 {
            fx.puff(at + Vec3::Y * 0.1, Vec3::Y * 0.5, 0.10, 1.1, 0.25);
        }
        if iced && fx.chance.unit() < dt * 14.0 {
            let off = fx.chance.direction() * 0.45;
            fx.spark(at + off + Vec3::Y * 0.6, off * 0.4 + Vec3::Y, 0.5, 0.012, FROST);
        }

        // --- What they wear ---
        let specs = player.item.kind == ItemKind::Laser && player.item.charges > 0;
        for part in below.iter_descendants(entity) {
            if let Ok((extra, mut visibility)) = extras.get_mut(part) {
                let on = match extra {
                    Extra::Angel => player.has_angel,
                    Extra::Specs => specs,
                    Extra::Ice => iced,
                    Extra::Eyes => !specs && !player.has_angel,
                };
                visibility.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
        // Flashes, as in the classic look.
        let sick = player.is_sick() && rules.now % 400 > 200;
        if sick != p.sick {
            p.sick = sick;
            for part in below.iter_descendants(entity) {
                if let Ok(mut material) = skins.get_mut(part) {
                    material.0 = if sick { kit.sick_skin.clone() } else { kit.skin.clone() };
                }
            }
        }
        if player.is_sick() && player.is_alive() && fx.chance.unit() < dt * 5.0 {
            fx.puff(at + Vec3::Y * 0.9, Vec3::Y * 0.4, 0.07, 0.9, 0.3);
        }
    }
    for at in angels {
        stage.shine(at, Vec3::new(1.0, 0.85, 0.45), 9000.0);
    }
}

pub fn pose(
    stage: Res<Stage>,
    round: Res<Round>,
    people: Query<(&Person, &Children)>,
    mut parts: Query<(&Part, &mut Transform), Without<Person>>,
) {
    let Some(rules) = &round.rules else { return };
    for (p, children) in &people {
        let swing = p.walk.sin() * p.moving;
        let hurt = p.hurt / 0.45;
        let cheer = if rules.winner() == Some(p.index) { 1.0 } else { 0.0 };
        let mut children = parts.iter_many_mut(children);
        while let Some(Ok((part, mut place))) = children.fetch_next() {
            match *part {
                Part::Body => {
                    let breath = (stage.clock * 2.2 + p.index as f32).sin() * 0.008;
                    place.translation.y = p.walk.cos().abs() * 0.03 * p.moving + breath * (1.0 - p.moving);
                    place.rotation = Quat::from_rotation_z(swing * 0.07) * Quat::from_rotation_x(0.10 * p.moving);
                }
                Part::Foot(s) => {
                    place.translation = Vec3::new(s * 0.12, 0.06 + (swing * s).max(0.0) * 0.07, 0.14 + swing * s * 0.15);
                }
                Part::Hand(s) => {
                    let up = (hurt * 0.35).max(p.fallen * 0.1).max(cheer * 0.5);
                    place.translation = Vec3::new(s * (0.32 + p.fallen * 0.08), 0.30 + up, 0.04 - swing * s * 0.15);
                }
            }
        }
    }
}
