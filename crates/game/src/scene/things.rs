//! Bombs, missiles and the angel.

use super::{
    fx::Fx,
    kit::{Kit, turn_to},
    stage::{Stage, heading, solid, turn_between},
};
use crate::round::Round;
use bevy::prelude::*;
use boomboom_rules::{Angel, AngelPhase, Bomb, ItemKind, Rocket};
use std::{collections::HashMap, f32::consts::PI};

const ORANGE: Vec3 = Vec3::new(1.0, 0.5, 0.15);

#[derive(Default)]
pub struct Known {
    root: Option<Entity>,
    /// With whether it is a remote one, which can change.
    bombs: HashMap<u32, (Entity, bool, Vec3, Quat)>,
    /// The armor around some of them.
    armor: HashMap<u32, Entity>,
    rockets: HashMap<u32, (Entity, f32)>,
    angel: Option<Entity>,
}

/// The angel's wings, left and right.
#[derive(Component)]
pub struct Wing(f32);

/// The little light of a remote bomb.
#[derive(Component)]
pub struct Blinks;

#[allow(clippy::too_many_arguments)]
pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    kit: Res<Kit>,
    mut known: Local<Known>,
    mut places: Query<&mut Transform, Without<Wing>>,
    mut wings: Query<(&Wing, &mut Transform)>,
    mut blinking: Query<&mut Visibility, With<Blinks>>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    if known.root != Some(root) {
        // What there was went with the old stage.
        *known = Known { root: Some(root), ..default() };
    }
    let spots = round.spots();
    let dt = stage.dt;

    // --- Bombs ---
    known.bombs.retain(|id, (entity, remote, at, _)| {
        let keep = rules.bombs.iter().any(|b| b.id == *id && *remote == is_remote(b));
        if !keep {
            commands.entity(*entity).despawn();
            // Unless it went off, somebody has made it disappear.
            let went_off = rules.explosions.iter().any(|e| (stage.place(Vec2::new(e.pos.x as f32, e.pos.y as f32)) - *at).length() < 0.6);
            for _ in 0..if went_off { 0 } else { 9 } {
                let away = fx.chance.direction() * Vec3::new(1.0, 0.4, 1.0);
                // White, as steam is.
                fx.dust(*at + away * 0.18 + Vec3::Y * 0.3, away * 0.8 + Vec3::Y * 0.6, 0.17, 0.6, 0.45, Vec3::splat(1.8));
            }
        }
        keep
    });
    known.armor.retain(|id, entity| {
        let keep = rules.bombs.iter().any(|b| b.id == *id);
        if !keep {
            commands.entity(*entity).despawn();
        }
        keep
    });
    for (bomb, (id, spot)) in rules.bombs.iter().zip(&spots.bombs) {
        let ground = stage.place(*spot);
        let remote = is_remote(bomb);
        let (entity, _, last, roll) = known.bombs.entry(*id).or_insert_with(|| {
            let spawn = match bomb {
                Bomb { digs: true, .. } => spawn_buster,
                _ if remote => spawn_remote,
                _ => spawn_bomb,
            };
            let entity = spawn(&mut commands, &kit, root, ground);
            (entity, remote, ground, Quat::IDENTITY)
        });
        let moved = ground - *last;
        *last = ground;
        let age = (rules.now - bomb.placed_at) as f32 / 1000.0;
        // Lands with a little squash.
        let landing = 1.0 - 0.35 * (1.0 - (age / 0.18).min(1.0));
        if remote {
            if let Ok(mut place) = places.get_mut(*entity) {
                *place = Transform::from_translation(ground).with_scale(Vec3::new(1.0, landing, 1.0));
            }
            stage.shine(ground + Vec3::new(0.2, 0.5, 0.2), Vec3::new(1.0, 0.05, 0.03), 700.0);
            continue;
        }
        if bomb.digs {
            // It works its way into the ground until only the fins are left, which tells how long it takes.
            let left = bomb.explodes_at.map_or(1.0, |t| ((t - rules.now) as f32 / 3000.0).clamp(0.0, 1.0));
            let shakes = Vec3::new((age * 71.0).sin(), 0.0, (age * 57.0).cos()) * 0.012;
            let lean = Quat::from_rotation_x(-0.42);
            // The faster, the closer it is.
            let turn = Quat::from_rotation_y(age * 5.0 + 9.0 * (1.0 - left).powi(2));
            let deep = 0.30 - 0.72 * (1.0 - left);
            if let Ok(mut place) = places.get_mut(*entity) {
                *place = Transform::from_translation(ground + shakes + lean * (Vec3::Y * deep)).with_rotation(lean * turn).with_scale(Vec3::splat(landing));
            }
            for _ in 0..2 {
                if fx.chance.unit() < dt * 22.0 {
                    let away = fx.chance.direction() * Vec3::new(1.0, 0.0, 1.0);
                    fx.puff(ground + away * 0.22 + Vec3::Y * 0.05, away * 1.0 + Vec3::Y * 0.7, 0.08, 0.7, 0.6);
                }
            }
            if fx.chance.unit() < dt * 26.0 {
                let away = fx.chance.direction() * Vec3::new(1.0, 0.0, 1.0);
                fx.spark(ground + away * 0.2 + Vec3::Y * 0.06, away * 2.4 + Vec3::Y * 2.2, 0.35, 0.014, Vec3::new(26.0, 13.0, 3.0));
            }
            let is_lit = rules.now % 260 < 130;
            stage.shine(ground + Vec3::new(0.0, 0.8, 0.3), if is_lit { Vec3::new(1.0, 0.10, 0.04) } else { ORANGE }, if is_lit { 3200.0 } else { 900.0 });
            continue;
        }
        let hurry = bomb.explodes_at.map_or(0.0, |t| 1.0 - ((t - rules.now) as f32 / 3000.0).clamp(0.0, 1.0));
        let swell = 1.0 + (age * (6.0 + 10.0 * hurry)).sin() * (0.03 + 0.05 * hurry);
        if moved.length() < 0.5 && moved.length() > 0.0 {
            // Rolls over the ground as far as it goes.
            *roll = Quat::from_axis_angle(Vec3::Y.cross(moved.normalize()), moved.length() / 0.34) * *roll;
        } else if dt > 0.0 {
            // And comes to rest standing up.
            *roll = roll.slerp(Quat::IDENTITY, (dt * 10.0).min(1.0));
        }
        let size = Vec3::new(swell, swell * landing, swell);
        let place = Transform::from_translation(ground + Vec3::Y * (0.34 * size.y)).with_rotation(*roll).with_scale(size);
        let tip = place.transform_point(Vec3::new(0.05, 0.50, 0.0));
        if let Ok(mut old) = places.get_mut(*entity) {
            *old = place;
        }
        if bomb.shelled {
            // It rolls along.
            let armor = *known.armor.entry(*id).or_insert_with(|| commands.spawn((solid(&kit.ideas.armor, &kit.ideas.painted, place), ChildOf(root))).id());
            if let Ok(mut old) = places.get_mut(armor) {
                *old = place;
            }
        }
        fx.fuse(tip, dt);
        stage.shine(tip, ORANGE, 2500.0 + 5000.0 * hurry);
    }
    let on = rules.now % 500 < 180;
    for mut visibility in &mut blinking {
        visibility.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }

    // --- Missiles ---
    known.rockets.retain(|id, (entity, _)| {
        let keep = rules.rockets.iter().any(|r| r.id == *id);
        if !keep {
            commands.entity(*entity).despawn();
        }
        keep
    });
    for (rocket, (id, spot)) in rules.rockets.iter().zip(&spots.rockets) {
        let at = stage.place(*spot) + Vec3::Y * 0.48;
        let wanted = turn_to(rocket.heading);
        let (entity, turn) =
            known.rockets.entry(*id).or_insert_with(|| (spawn_rocket(&mut commands, &kit, root, rocket, at), wanted));
        *turn += turn_between(*turn, wanted) * (dt * 14.0).min(1.0);
        if let Ok(mut place) = places.get_mut(*entity) {
            // The hull stands upright, so first lay it down towards the viewer.
            place.rotation = Quat::from_rotation_y(*turn) * Quat::from_rotation_x(PI / 2.0);
            place.translation = at + Vec3::Y * (stage.clock * 9.0).sin() * 0.02;
        }
        let back = -(Quat::from_rotation_y(*turn) * Vec3::Z);
        let tail = at + back * 0.32;
        // The faster it is, the longer.
        let hurry = rocket.pace as f32 / 1000.0;
        fx.flame(tail, back * (1.6 + 2.4 * (hurry - 1.0)), 0.09, dt * 1.6 * hurry);
        if fx.chance.unit() < dt * 22.0 {
            fx.puff(tail, back * 0.6, 0.07, 0.8, 0.4);
        }
        stage.shine(tail, ORANGE, 14_000.0 * hurry);
    }

    // --- The angel ---
    if let (Some(entity), None) = (known.angel, &rules.angel) {
        commands.entity(entity).despawn();
        known.angel = None;
    }
    if let Some(angel) = &rules.angel {
        let at = angel_place(&stage, angel, rules.now, rules.height);
        let entity = *known.angel.get_or_insert_with(|| spawn_angel(&mut commands, &kit, root, at));
        let striking = angel.phase == AngelPhase::Fired;
        if let Ok(mut place) = places.get_mut(entity) {
            place.translation = at + Vec3::Y * (stage.clock * 2.0).sin() * 0.08;
            // Leaning back, to be seen from above.
            place.rotation = Quat::from_rotation_x(-0.45);
        }
        for (wing, mut place) in &mut wings {
            let beat = (stage.clock * if striking { 16.0 } else { 5.0 }).sin();
            place.rotation = Quat::from_rotation_y(wing.0 * (0.35 + 0.30 * beat));
        }
        stage.shine(at + Vec3::new(0.0, 1.0, 0.8), Vec3::new(0.7, 0.85, 1.0), if striking { 90_000.0 } else { 25_000.0 });
        if fx.chance.unit() < dt * 30.0 {
            let off = fx.chance.direction() * 0.9;
            fx.spark(at + off + Vec3::Y, Vec3::Y * 0.6, 0.8, 0.014, Vec3::new(18.0, 17.0, 11.0));
        }
    }
}

fn is_remote(bomb: &Bomb) -> bool {
    bomb.kind == ItemKind::Detonator && !bomb.digs
}

/// Comes from the side of the viewer and leaves over the far edge, as in the classic look.
fn angel_place(stage: &Stage, angel: &Angel, now: i64, height: i32) -> Vec3 {
    let along = |length: i64| ((now - angel.since) as f32 / length as f32).clamp(0.0, 1.0);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (target, top) = (angel.target.y as f32, height as f32 + 6.0);
    let y = match angel.phase {
        AngelPhase::Arriving => -4.0 + (target + 4.0) * ease(along(Angel::ARRIVE_MS)),
        AngelPhase::Waiting | AngelPhase::Fired => target,
        AngelPhase::Leaving => target + (top - target) * along(Angel::LEAVE_MS).powi(2),
    };
    stage.place(Vec2::new(angel.target.x as f32, y)) + Vec3::Y * 1.0
}

fn spawn_bomb(commands: &mut Commands, kit: &Kit, root: Entity, at: Vec3) -> Entity {
    let cap = solid(&kit.cap, &kit.gold, Transform::from_xyz(0.0, 0.31, 0.0));
    let wick = Transform::from_xyz(0.0, 0.40, 0.0).with_rotation(Quat::from_rotation_z(-0.4)).with_scale(Vec3::new(0.018, 0.12, 0.018));
    let wick = solid(&kit.rod, &kit.wood, wick);
    // The ball everything round is made of has radius one, so its size is not on the parent.
    let body = solid(&kit.ball, &kit.iron, Transform::from_scale(Vec3::splat(0.34)));
    commands.spawn((Transform::from_translation(at + Vec3::Y * 0.34), Visibility::Inherited, ChildOf(root), children![body, cap, wick])).id()
}

/// A machine on a drill, with a light on top.
fn spawn_buster(commands: &mut Commands, kit: &Kit, root: Entity, at: Vec3) -> Entity {
    let light = (Blinks, solid(&kit.ball, &kit.blink, Transform::from_xyz(0.0, 0.82, 0.0).with_scale(Vec3::splat(0.055))));
    let body = solid(&kit.ideas.buster, &kit.ideas.painted, Transform::default());
    commands.spawn((Transform::from_translation(at), Visibility::Inherited, ChildOf(root), children![body, light])).id()
}

/// A brick of putty with an aerial.
fn spawn_remote(commands: &mut Commands, kit: &Kit, root: Entity, at: Vec3) -> Entity {
    let part = |x: f32, y: f32, z: f32, size: Vec3| Transform::from_xyz(x, y, z).with_scale(size);
    commands
        .spawn((
            Transform::from_translation(at),
            Visibility::Inherited,
            ChildOf(root),
            children![
                solid(&kit.chunk, &kit.putty, part(0.0, 0.15, 0.0, Vec3::new(0.78, 0.30, 0.46))),
                solid(&kit.chunk, &kit.red, part(-0.17, 0.16, 0.0, Vec3::new(0.09, 0.31, 0.48))),
                solid(&kit.chunk, &kit.steel, part(0.18, 0.30, 0.03, Vec3::new(0.27, 0.10, 0.30))),
                solid(&kit.chunk, &kit.screen, part(0.18, 0.345, 0.07, Vec3::new(0.19, 0.03, 0.13))),
                solid(&kit.rod, &kit.dark, part(0.27, 0.32, -0.09, Vec3::new(0.012, 0.42, 0.012))),
                (Blinks, solid(&kit.ball, &kit.blink, part(0.27, 0.76, -0.09, Vec3::splat(0.04)))),
            ],
        ))
        .id()
}

fn spawn_rocket(commands: &mut Commands, kit: &Kit, root: Entity, rocket: &Rocket, at: Vec3) -> Entity {
    let fin = |turn: f32| {
        solid(&kit.fin, &kit.red, Transform::from_xyz(0.0, -0.17, 0.0).with_rotation(Quat::from_rotation_y(turn)))
    };
    let place = Transform::from_translation(at + heading(rocket.heading) * 0.01);
    let nose = solid(&kit.ball, &kit.red, Transform::from_xyz(0.0, 0.25, 0.0).with_scale(Vec3::new(0.085, 0.12, 0.085)));
    commands
        .spawn((place, Visibility::Inherited, ChildOf(root), children![solid(&kit.hull, &kit.steel, Transform::default()), nose, fin(0.0), fin(PI / 2.0)]))
        .id()
}

fn spawn_angel(commands: &mut Commands, kit: &Kit, root: Entity, at: Vec3) -> Entity {
    let mut angel = commands.spawn((Transform::from_translation(at).with_scale(Vec3::splat(1.25)), Visibility::Inherited, ChildOf(root)));
    angel.with_children(|a| {
        a.spawn(solid(&kit.robe, &kit.white, Transform::default()));
        // Nothing to see under the hood but the eyes.
        a.spawn(solid(&kit.ball, &kit.white, Transform::from_xyz(0.0, 1.27, -0.02).with_scale(Vec3::new(0.235, 0.26, 0.235))));
        a.spawn(solid(&kit.ball, &kit.dark, Transform::from_xyz(0.0, 1.26, 0.07).with_scale(Vec3::new(0.175, 0.20, 0.175))));
        for s in [-1.0, 1.0] {
            a.spawn(solid(&kit.ball, &kit.eyes, Transform::from_xyz(s * 0.07, 1.29, 0.235).with_scale(Vec3::splat(0.032))));
            let sleeve = Transform::from_xyz(s * 0.22, 0.86, 0.14)
                .with_rotation(Quat::from_rotation_x(0.9) * Quat::from_rotation_z(s * 0.35))
                .with_scale(Vec3::new(0.10, 0.27, 0.10));
            a.spawn(solid(&kit.ball, &kit.white, sleeve));
            // Feathers fan out from the shoulder, the longest on top.
            a.spawn((Wing(s), Transform::from_xyz(s * 0.10, 0.95, -0.16), Visibility::Inherited)).with_children(|w| {
                for k in 0..7 {
                    let (k, length) = (k as f32, 1.15 - 0.11 * k as f32);
                    let lift = 0.65 - 0.27 * k;
                    let turn = Quat::from_rotation_z(s * lift);
                    let middle = turn * Vec3::new(s * length * 0.5, 0.0, -0.012 * k);
                    let feather = Transform::from_translation(middle).with_rotation(turn).with_scale(Vec3::new(length, 0.20, 0.05));
                    w.spawn(solid(&kit.wing, &kit.white, feather));
                }
            });
        }
        a.spawn(solid(&kit.ring, &kit.halo_gold, Transform::from_xyz(0.0, 1.66, -0.02).with_scale(Vec3::splat(1.25))));
    });
    angel.id()
}
