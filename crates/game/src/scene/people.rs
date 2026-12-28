//! The old men, built from separate solid parts that move against each other.

use super::{
    creatures,
    fx::{EMBER, FROST, Fx, PORTAL},
    kit::{Kit, Metal, turn_along},
    playthings,
    stage::{REACH, Stage, is_anew, solid, turn_between},
};
use crate::round::Round;
use bevy::{light::NotShadowCaster, prelude::*};
use super::perils::relic_look;
use boomboom_rules::{HUG_MS, ItemKind, Level, SLAM_MS, Undead};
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
    /// What is left of the fire of their torch, from 1 to 0.
    torch: f32,
    /// Whether it is about to go out.
    sputters: bool,
    /// Something else is shown instead: a werewolf, or a ghost.
    hidden: bool,
    is_undead: bool,
    ghostly: bool,
    /// When their shell was last hit, and when that was looked at.
    clanked: (i64, i64),
    /// When their relic can be used again, and how much is left of the blow or the recoil.
    ready: i64,
    kick: f32,
    /// Seconds since they have used it, for the hammer.
    swung: f32,
    /// Which one that is.
    relic: Option<usize>,
    /// Whether there is a power cell in both hands.
    carries: bool,
    /// Where they were last seen before they fell into a hole.
    edge: Vec3,
}

/// The light of a torch, less red than that of the big fires, in lumens.
const TORCH: Vec3 = Vec3::new(1.0, 0.47, 0.15);
const TORCHLIGHT: f32 = 15_000.0;
/// How much of it is left when the werewolf comes.
const GLOWS: f32 = 0.11;
/// From the hand to the fire.
const TORCH_LENGTH: f32 = 0.34;
/// How it is held, on the side of the hand that has no cane.
const TILT: Vec2 = Vec2::new(0.10, -0.30);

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
    /// A torch, and its burning end.
    Torch,
    Ember,
    /// The eyes of somebody who is dead.
    Dead,
    /// On the back.
    Shell,
    /// On the face.
    Hugger,
    /// There as well, after a pie.
    Cream,
    /// What there is only one of, in the hand: see [`super::perils::relic_look`].
    Relic(usize),
    /// What somebody carries with both hands.
    Cell,
    /// Ordinary eyes, which the others take the place of.
    Eyes,
}

#[derive(Component)]
pub struct Skin;

/// What a part is made of otherwise, while its owner is half a ghost.
#[derive(Component)]
pub struct Was(Metal);

fn spawn(commands: &mut Commands, stage: &Stage, kit: &Kit, index: usize, slot: usize, spot: Vec2, level: Level, has_ideas: bool) -> Entity {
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
        torch: 1.0,
        sputters: false,
        hidden: false,
        is_undead: false,
        ghostly: false,
        clanked: (-1_000, 0),
        ready: 0,
        kick: 0.0,
        swung: 9.0,
        relic: None,
        carries: false,
        edge: stage.place(spot),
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
            if has_ideas {
                for s in [-1.0, 1.0] {
                    b.spawn((Extra::Dead, Visibility::Hidden, NotShadowCaster, ball(&kit.ideas.dead_eyes, [s * 0.09, 0.72, 0.190], [0.030, 0.026, 0.024])));
                }
                // The dome of it points backwards.
                let place = Transform::from_xyz(0.0, 0.36, -0.17).with_rotation(Quat::from_rotation_x(-PI / 2.0 + 0.12));
                b.spawn((Extra::Shell, Visibility::Hidden, solid(&kit.ideas.shell, &kit.ideas.painted, place)));
                // Its belly is on the face, and its tail hangs down.
                let place = Transform::from_xyz(0.0, 0.70, 0.25).with_rotation(Quat::from_rotation_x(PI / 2.0 - 0.25)).with_scale(Vec3::splat(0.95));
                b.spawn((Extra::Hugger, Visibility::Hidden, place)).with_children(|h| creatures::hug(h, kit));
            }
            wear(b, kit, clothes, level);
            if level == Level::Snow {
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
                } else {
                    for (look, (mesh, light)) in kit.ideas.perils.relics.iter().enumerate() {
                        // The hammer points up, and the others ahead.
                        let turn = if look == HAMMER { Quat::from_rotation_x(PI - 0.35) } else { Quat::from_rotation_x(-PI / 2.0) };
                        let place = Transform::from_rotation(turn).with_scale(Vec3::splat(match look { HAMMER => 1.25, 5 => 1.75, 6 => 1.70, _ => 1.45 }));
                        h.spawn((Extra::Relic(look), solid(mesh, &kit.ideas.painted, place), Visibility::Hidden)).with_children(|r| {
                            light.iter().for_each(|light| _ = r.spawn((solid(light, &kit.ideas.perils.runes, Transform::default()), NotShadowCaster)));
                        });
                    }
                }
                if s > 0.0 && stage.mood.torches {
                    let part = |y: f32, r: f32, high: f32| Transform::from_xyz(0.0, y, 0.0).with_scale(Vec3::new(r, high, r));
                    h.spawn((Extra::Torch, solid(&kit.rod, &kit.wood, part(-0.12, 0.024, TORCH_LENGTH + 0.06))));
                    // Rags around the end, right below the light, where they would darken everything.
                    h.spawn((Extra::Torch, NotShadowCaster, solid(&kit.rod, &kit.dark, part(TORCH_LENGTH - 0.11, 0.042, 0.10))));
                    h.spawn((NotShadowCaster, Extra::Ember, solid(&kit.ball, &kit.ember, part(TORCH_LENGTH, 0.034, 0.045))));
                }
            });
        }
    });
    whole.id()
}

/// What belongs to a level, in the colour of whoever wears it.
fn wear(b: &mut ChildSpawnerCommands, kit: &Kit, clothes: &super::kit::Clothes, level: Level) {
    let (props, painted) = (&kit.ideas.perils, &kit.ideas.painted);
    // Hats are made for a head that is smaller, with its middle at 0.15.
    let hat = |size: f32, y: f32| Transform::from_xyz(0.0, 0.68 - 0.15 * size + y, -0.01).with_scale(Vec3::splat(size));
    match level.origin().map_or(level, |(level, _)| level) {
        Level::PirateCoop => {
            b.spawn(solid(&props.bandana, &clothes.trim, hat(1.36, 0.03)));
            // On top of that, as nobody can have too many hats.
            b.spawn(solid(&props.tricorn, &clothes.hat, hat(1.30, 0.03)));
        }
        Level::DragonCoop => {
            let at = Transform::from_xyz(0.0, 0.72, -0.01).with_scale(Vec3::splat(0.98));
            b.spawn(solid(&props.helmet, painted, at));
            b.spawn(solid(&props.plume, &clothes.hat, at));
        }
        Level::TrainCoop => {
            b.spawn(solid(&props.stetson, &clothes.hat, hat(1.38, 0.0)));
            // A scarf around the neck.
            b.spawn(solid(&kit.ring, &clothes.trim, Transform::from_xyz(0.0, 0.50, 0.01).with_scale(Vec3::new(1.25, 2.4, 1.2))));
        }
        Level::ValleyCoop => {
            b.spawn(solid(&props.pith, &clothes.hat, hat(1.42, -0.01)));
            b.spawn(solid(&kit.ring, &clothes.trim, Transform::from_xyz(0.0, 0.50, 0.01).with_scale(Vec3::new(1.25, 2.4, 1.2))));
        }
        Level::ToyCoop => {
            // Straight out of bed.
            b.spawn(solid(&props.nightcap, &clothes.hat, hat(1.42, -0.03)));
            b.spawn(solid(&props.pompon, &kit.fur, hat(1.42, -0.03)));
        }
        Level::FactoryCoop => {
            b.spawn(solid(&props.hard_hat, &clothes.hat, hat(1.40, -0.02)));
            b.spawn(solid(&props.hat_lamp, painted, hat(1.40, -0.02)));
            // A light on what they carry.
            let place = Transform::from_xyz(0.0, 0.16, 0.38).with_scale(Vec3::splat(0.86));
            b.spawn((Extra::Cell, Visibility::Hidden, solid(&props.machines.cell[0], painted, place)));
            b.spawn((Extra::Cell, Visibility::Hidden, solid(&props.machines.cell[1], &props.machines.blue, place), NotShadowCaster));
        }
        Level::TempleCoop => {
            b.spawn(solid(&props.diving_helmet, painted, hat(1.0, 0.0)));
            b.spawn(solid(&props.helmet_rings, &clothes.hat, hat(1.0, 0.0)));
        }
        Level::SkyCoop => {
            b.spawn(solid(&props.cap, painted, hat(1.36, 0.0)));
            b.spawn(solid(&props.scarf, &clothes.hat, hat(1.36, 0.0)));
        }
        Level::CarnivalCoop => {
            b.spawn(solid(&props.showfolk.wig, &clothes.hat, hat(1.0, 0.0)));
            b.spawn(solid(&props.showfolk.face, painted, hat(1.0, 0.0)));
            let place = Transform::from_xyz(0.0, 0.68, 0.20).with_scale(Vec3::splat(1.2));
            b.spawn((Extra::Cream, Visibility::Hidden, solid(&props.showfolk.cream, painted, place)));
        }
        _ => {}
    }
}

/// Whoever has won jumps for joy. On a co-op level that is everybody who is still there.
fn cheers(rules: &boomboom_rules::World, i: usize) -> bool {
    match &rules.coop {
        Some(coop) => coop.outcome.is_some_and(|o| o.is_won) && rules.players[i].is_alive(),
        None => rules.winner() == Some(i),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    kit: Res<Kit>,
    mut people: Query<(Entity, &mut Person, &mut Transform, &mut Visibility)>,
    mut extras: Query<(&Extra, &mut Visibility), Without<Person>>,
    mut skins: Query<(&mut MeshMaterial3d<StandardMaterial>, Option<&Was>, Has<Skin>)>,
    below: Query<&Children>,
    mut shown: Local<Option<(u32, Entity)>>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let spots = round.spots();
    let this = (round.number, root);
    if *shown != Some(this) {
        // Those of the round before went with its root.
        *shown = Some(this);
        // See [`super::invaders`] for the boss.
        for (i, spot) in spots.players.iter().enumerate().filter(|(i, _)| !rules.players[*i].is_boss()) {
            let has_ideas = rules.experiments.count() > 0 || rules.level.is_coop() || rules.level.is_arena() || matches!(rules.level, Level::Graveyard | Level::Planet);
            spawn(&mut commands, &stage, &kit, i, round.slot(i).unwrap_or(0), *spot, rules.level, has_ideas);
        }
        return;
    }

    let mut angels = vec![];
    for (entity, mut p, mut place, mut visibility) in &mut people {
        let Some(player) = rules.players.get(p.index) else { continue };
        let target = spots.players[p.index];
        // Time may have stopped for all but one.
        let dt = if rules.stopwatch.as_ref().is_some_and(|w| w.owner == p.index) { stage.own_dt } else { stage.dt };
        // See [`super::beast`] and [`super::creatures`].
        p.hidden = player.is_werewolf() || (rules.feast.is_some() && player.is_alive()) || (player.is_rabbit(rules.now) && player.is_alive()) || rules.is_left_behind(p.index);
        visibility.set_if_neq(if p.hidden { Visibility::Hidden } else { Visibility::Inherited });
        if p.hidden {
            (p.spot, p.health, p.torch) = (target, player.health, 0.0);
            place.translation = stage.place(target);
            continue;
        }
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
        let strides = |walk: f32| (walk / PI - 0.5).floor();
        let stride = strides(p.walk);
        p.walk += went * TAU;
        // Each foot comes down where the other one is furthest back.
        if strides(p.walk) != stride && player.is_alive() && player.slipping.is_none() {
            let side = if strides(p.walk) as i32 % 2 == 0 { 1.0 } else { -1.0 };
            let at = stage.place(p.spot) + Quat::from_rotation_y(p.facing) * Vec3::new(side * 0.13, 0.0, 0.10);
            stage.tread(at, p.facing);
        }
        let speed = if dt > 0.0 { (went / dt).min(4.0) } else { 0.0 };
        p.moving += (speed.min(1.0) - p.moving) * (dt * 14.0).min(1.0);
        let way = if went > 0.0 { p.spot - before } else { Vec2::ZERO };
        p.facing += turn_between(p.facing, turn_along(player.facing, way)) * (dt * 18.0).min(1.0);

        // --- What happens to them ---
        if player.health < p.health && p.health > 0 {
            p.hurt = 0.45;
            fx.burst(place.translation + Vec3::Y * 0.6, 8, 3.0, Vec3::new(24.0, 3.0, 2.0));
        }
        p.health = player.health;
        p.hurt = (p.hurt - dt).max(0.0);
        if player.relic_ready > p.ready {
            p.kick = 1.0;
        }
        (p.ready, p.kick, p.relic) = (player.relic_ready, (p.kick - dt * 3.2).max(0.0), relic_look(player.item.kind).filter(|_| player.is_alive()));
        p.swung = if p.relic == Some(HAMMER) { player.since_relic(rules.now) as f32 / 1000.0 } else { 9.0 };
        p.carries = player.carries && player.is_alive();
        if p.carries {
            stage.shine_little(place.translation + Vec3::Y * 0.9, Vec3::new(0.20, 0.72, 1.0), 16_000.0, 3.2);
        }
        // Whoever comes back as a zombie lies there for a moment first.
        let rests = player.undead.is_some_and(|u| rules.now < u.since + Undead::RISE_MS * 2 / 3);
        let down = !player.is_alive() || rests || (player.slipping.is_some() && frozen);
        p.fallen = (p.fallen + if down { dt * 6.0 } else { -dt * 8.0 }).clamp(0.0, 1.0);

        // It lies on the ground for a moment and goes out.
        // When the werewolf comes, only a little glow is left of it, until it catches fire again.
        let lags = p.index as f32 * 0.17;
        let burns = rules.torches_burn();
        let has_torch = player.is_human();
        p.sputters = has_torch && !burns && p.torch > GLOWS;
        let before = p.torch;
        p.torch = if !has_torch {
            (p.torch - dt / 2.5).max(0.0)
        } else if burns {
            (p.torch + dt / (0.35 + lags)).min(1.0)
        } else {
            (p.torch - dt / (1.1 + lags)).max(GLOWS)
        };
        if stage.mood.torches && has_torch {
            let tip = place.transform_point(Vec3::new(0.46, 0.98, 0.14));
            if p.sputters && fx.chance.unit() < dt * 16.0 {
                fx.puff(tip, Vec3::Y * 0.7, 0.07, 0.9, 0.45);
            }
            if before < 0.4 && p.torch >= 0.4 {
                fx.burst(tip, 14, 2.4, EMBER);
            }
        }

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
        } else if player.is_bubbled(rules.now) {
            // Turns slowly in there, see [`playthings`].
            let id = playthings::floater(p.index);
            turn = Quat::from_euler(EulerRot::YXZ, stage.clock * 1.3 + p.index as f32, 0.5 * (stage.clock * 1.7).sin(), 0.4 * (stage.clock * 1.1).cos());
            at.y += playthings::rises(stage.clock, id);
        } else if cheers(rules, p.index) {
            at.y += (stage.clock * 7.0).sin().abs() * 0.4;
            turn = Quat::from_rotation_y((stage.clock * 3.5).sin() * 0.6);
        }
        // Everybody leans back a little, so that more than their heads can be seen from up here.
        let lean = Quat::from_rotation_x(-0.30 * (1.0 - p.fallen));
        let mut size = 1.12;
        if let Some((fell, hole)) = player.fell.filter(|_| !player.is_alive() || player.is_falling(rules.now)) {
            // Down, turning, and smaller and smaller.
            let since = (rules.now - fell) as f32 / 1000.0;
            at = p.edge.lerp(stage.middle(hole), (since * 7.0).min(1.0)) - Vec3::Y * 6.0 * since * since;
            size *= (1.0 - since * 0.9).max(0.02);
            turn = Quat::from_rotation_y(since * 5.0) * Quat::from_rotation_x(-0.7 * since);
        } else {
            p.edge = at;
        }
        let since = player.alien.map_or(0, |since| rules.now - since);
        if since > HUG_MS && player.is_alive() {
            // Something moves in there, more and more.
            let pain = ((since - HUG_MS) as f32 / HUG_MS as f32).min(1.5);
            at.x += 0.022 * pain * (stage.clock * 43.0).sin();
            if fx.chance.unit() < dt * 5.0 * pain {
                fx.dust(at + Vec3::Y * 0.7, Vec3::Y * 0.4, 0.07, 0.8, 0.45, Vec3::new(0.4, 0.95, 0.2));
            }
        }
        *place = Transform::from_translation(at).with_rotation(lean * turn).with_scale(Vec3::splat(size));
        if is_anew(p.clanked, player.clanked, rules.now) {
            fx.burst(at + Vec3::Y * 0.5 - Quat::from_rotation_y(p.facing) * Vec3::Z * 0.4, 12, 4.0, Vec3::new(10.0, 18.0, 6.0));
        }
        p.clanked = (player.clanked, rules.now);

        if player.has_angel && player.is_alive() {
            angels.push(at + Vec3::Y * 1.6);
        }
        if !player.is_alive() && player.fell.is_none() && fx.chance.unit() < dt * 3.0 {
            fx.puff(at + Vec3::Y * 0.1, Vec3::Y * 0.5, 0.10, 1.1, 0.25);
        }
        if iced && fx.chance.unit() < dt * 14.0 {
            let off = fx.chance.direction() * 0.45;
            fx.spark(at + off + Vec3::Y * 0.6, off * 0.4 + Vec3::Y, 0.5, 0.012, FROST);
        }

        // --- What they wear ---
        let specs = player.item.kind == ItemKind::Laser && player.item.charges > 0;
        // This has no charges. It works for as long as it is there.
        let shell = player.item.kind == ItemKind::TurtleShell;
        let is_undead = player.undead.is_some();
        let hugged = player.is_alive() && player.alien.is_some_and(|since| rules.now < since + HUG_MS);
        for part in below.iter_descendants(entity) {
            if let Ok((extra, mut visibility)) = extras.get_mut(part) {
                let on = match extra {
                    Extra::Angel => player.has_angel,
                    Extra::Specs => specs,
                    Extra::Ice => iced,
                    Extra::Torch => !is_undead,
                    Extra::Ember => p.torch > 0.0 && !is_undead,
                    Extra::Dead => is_undead,
                    Extra::Shell => shell,
                    Extra::Hugger => hugged,
                    Extra::Cream => player.is_alive() && rules.now < player.creamed_until,
                    Extra::Relic(look) => player.is_alive() && relic_look(player.item.kind) == Some(*look),
                    Extra::Cell => player.is_alive() && player.carries,
                    Extra::Eyes => !specs && !player.has_angel && !is_undead,
                };
                visibility.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
        // Flashes, as in the classic look.
        let sick = player.is_sick() && rules.now % 400 > 200;
        let ghostly = player.is_ghostly(rules.now) && player.is_alive();
        if (sick, is_undead, ghostly) != (p.sick, p.is_undead, p.ghostly) {
            (p.sick, p.is_undead, p.ghostly) = (sick, is_undead, ghostly);
            let skin = if is_undead { &kit.ideas.rotten } else if sick { &kit.sick_skin } else { &kit.skin };
            for part in below.iter_descendants(entity) {
                let Ok((mut material, was, is_skin)) = skins.get_mut(part) else { continue };
                let own = if is_skin { skin } else { was.map_or(&material.0, |w| &w.0) }.clone();
                if ghostly {
                    if material.0 != kit.ideas.spectre {
                        material.0 = kit.ideas.spectre.clone();
                    }
                    commands.entity(part).insert(Was(own));
                } else {
                    material.0 = own;
                    if was.is_some() {
                        commands.entity(part).remove::<Was>();
                    }
                }
            }
        }
        if ghostly && fx.chance.unit() < dt * 12.0 {
            let off = fx.chance.direction() * 0.4;
            fx.spark(at + off + Vec3::Y * 0.6, Vec3::Y * 0.8, 0.7, 0.010, FROST);
        }
        if player.is_sick() && player.is_alive() && fx.chance.unit() < dt * 5.0 {
            fx.puff(at + Vec3::Y * 0.9, Vec3::Y * 0.4, 0.07, 0.9, 0.3);
        }
    }
    for at in angels {
        stage.shine(at, Vec3::new(1.0, 0.85, 0.45), 9000.0);
    }
}

/// Which relic the big hammer is, and where it is held while nothing happens.
const HAMMER: usize = 1;
const OVER_SHOULDER: Vec3 = Vec3::new(0.34, 0.52, 0.10);

/// A blow with the hammer: up over the head with both hands and a hop, down on the ground with all their weight, where
/// it stays for a moment, and then slowly back over the shoulder.
struct Slam {
    /// Of the hands, and how far the hammer is turned from over the shoulder to the ground in front of them.
    at: Vec3,
    turn: f32,
    /// How much larger the hammer looks, so that everybody sees it.
    large: f32,
    hop: f32,
    lean: f32,
    squash: f32,
    /// How much the other hand holds it as well.
    both: f32,
}
impl Slam {
    fn at(seconds: f32) -> Option<Self> {
        const FALLS: f32 = SLAM_MS as f32 / 1000.0;
        // When, and then as below: where the hands are, the turn, the size, the hop, the lean, the squash, and both hands.
        const KEYS: [(f32, [f32; 9]); 6] = [
            (0.0, [0.34, 0.52, 0.10, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]),
            (FALLS * 0.62, [0.07, 0.92, -0.10, -0.85, 1.35, 0.26, -0.34, -0.10, 1.0]),
            (FALLS * 0.78, [0.07, 0.95, 0.02, -0.45, 1.45, 0.24, -0.20, -0.08, 1.0]),
            (FALLS, [0.05, 0.27, 0.44, 2.02, 1.55, 0.0, 0.52, 0.20, 1.0]),
            (FALLS + 0.24, [0.05, 0.27, 0.42, 2.00, 1.50, 0.0, 0.44, 0.05, 1.0]),
            (FALLS + 0.62, [0.34, 0.52, 0.10, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]),
        ];
        let next = KEYS.iter().position(|k| seconds < k.0).filter(|k| *k > 0)?;
        let ((from, a), (to, b)) = (KEYS[next - 1], KEYS[next]);
        let share = (seconds - from) / (to - from);
        // It gets faster and faster on its way down, and everything else is smooth.
        let share = if next == 3 { share * share } else { share * share * (3.0 - 2.0 * share) };
        let [x, y, z, turn, large, hop, lean, squash, both] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * share);
        Some(Slam { at: Vec3::new(x, y, z), turn, large, hop, lean, squash, both })
    }
    fn hand(&self, side: f32) -> Transform {
        if side > 0.0 {
            return Transform::from_translation(self.at + Vec3::Y * self.hop).with_rotation(Quat::from_rotation_x(self.turn) * Quat::from_rotation_z(-0.30 * (1.0 - self.both))).with_scale(Vec3::splat(self.large));
        }
        // Right behind the other one, on the handle.
        let free = Vec3::new(-0.32, 0.30, 0.04);
        Transform::from_translation(free.lerp(self.at + Vec3::new(-0.11, 0.02, -0.03), self.both) + Vec3::Y * self.hop)
    }
}

pub fn pose(
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    people: Query<(&Person, &Transform, &Children)>,
    mut parts: Query<(&Part, &mut Transform), Without<Person>>,
) {
    let Some(rules) = &round.rules else { return };
    for (p, body, children) in &people {
        let swing = p.walk.sin() * p.moving;
        if p.hidden {
            continue;
        }
        let t = stage.clock + p.index as f32 * 1.7;
        // They hold their arms out in front, and cannot keep upright.
        let undead = if p.is_undead { 1.0 - p.fallen } else { 0.0 };
        let hurt = p.hurt / 0.45;
        let cheer = if cheers(rules, p.index) { 1.0 } else { 0.0 };
        let slam = Slam::at(p.swung).filter(|_| p.relic.is_some() && !p.is_undead);
        let mut children = parts.iter_many_mut(children);
        while let Some(Ok((part, mut place))) = children.fetch_next() {
            if let (Some(slam), Part::Body | Part::Hand(_)) = (&slam, part) {
                *place = match *part {
                    Part::Hand(s) => slam.hand(s),
                    _ => Transform::from_xyz(0.0, slam.hop, 0.0).with_rotation(Quat::from_rotation_x(slam.lean)).with_scale(Vec3::new(1.0 + 0.5 * slam.squash, 1.0 - slam.squash, 1.0 + 0.5 * slam.squash)),
                };
                continue;
            }
            match *part {
                Part::Body => {
                    place.scale = Vec3::ONE;
                    let breath = (stage.clock * 2.2 + p.index as f32).sin() * 0.008;
                    place.translation.y = p.walk.cos().abs() * 0.03 * p.moving + breath * (1.0 - p.moving);
                    place.rotation = Quat::from_rotation_z(swing * 0.07 + undead * (0.10 * (t * 1.1).sin() + swing * 0.08)) * Quat::from_rotation_x(0.10 * p.moving + 0.10 * undead);
                }
                Part::Foot(s) => {
                    place.translation = Vec3::new(s * 0.12, 0.06 + (swing * s).max(0.0) * 0.07, 0.14 + swing * s * 0.15);
                }
                Part::Hand(s) => {
                    place.scale = Vec3::ONE;
                    let up = (hurt * 0.35).max(p.fallen * 0.1).max(cheer * 0.5);
                    place.translation = Vec3::new(s * (0.32 + p.fallen * 0.08), 0.30 + up, 0.04 - swing * s * 0.15);
                    place.translation = place.translation.lerp(Vec3::new(s * 0.20, 0.50 + 0.04 * (t * 1.7 + s).sin(), 0.36), undead);
                    if p.carries && !p.is_undead {
                        // Around it, one on each side.
                        place.translation = Vec3::new(s * 0.20, 0.40 + up, 0.38);
                        place.rotation = Quat::IDENTITY;
                        continue;
                    }
                    if let Some(look) = p.relic.filter(|_| s > 0.0 && !p.is_undead) {
                        let kick = p.kick * p.kick;
                        let (at, turn) = if look == HAMMER {
                            (OVER_SHOULDER, Quat::from_rotation_z(-0.30))
                        } else {
                            (Vec3::new(0.30, 0.44 + 0.05 * kick, 0.20 - 0.12 * kick), Quat::from_rotation_x(-0.55 * kick))
                        };
                        (place.translation, place.rotation) = (at + Vec3::Y * up, turn);
                        continue;
                    }
                    if s < 0.0 || !stage.mood.torches || p.is_undead {
                        place.rotation = Quat::IDENTITY;
                        continue;
                    }
                    // Held up, and steadier than an empty hand.
                    place.translation = Vec3::new(0.36 + p.fallen * 0.05, 0.62 + up, 0.10 - swing * 0.04);
                    place.rotation = Quat::from_rotation_z(TILT.y - swing * 0.04) * Quat::from_rotation_x(TILT.x);
                    if p.torch > 0.0 {
                        let t = stage.clock;
                        let k = p.index as f32 * 2.3;
                        let flicker = 0.92 + 0.06 * (t * 11.0 + k).sin() * (t * 6.1 + k).cos() + 0.04 * (t * 27.0 + k * 3.0).sin();
                        // It flares up again and again before it is gone.
                        let flicker = if p.sputters { flicker * (0.35 + 0.75 * ((t * 23.0 + k).sin() * (t * 9.0 + k).cos()).abs()) } else { flicker };
                        let tip = body.transform_point(place.transform_point(Vec3::Y * (TORCH_LENGTH + 0.02)));
                        let dance = Vec3::new((t * 9.0 + k).sin(), 0.0, (t * 7.3 + k).cos()) * 0.012;
                        // Never lower than this, or it would only light the ground it lies on.
                        let from = Vec3::new(tip.x, (tip.y + 0.30).max(0.3), tip.z);
                        stage.shine_first(from + dance, TORCH, TORCHLIGHT * flicker * p.torch, REACH);
                        let dt = stage.dt * p.torch;
                        fx.flame(tip, Vec3::Y * 0.7, 0.085, dt * 1.3);
                    }
                }
            }
        }
    }
}
