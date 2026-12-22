//! Follows the round: what stands on the tiles, what burns, and what is around the board.

use super::{
    Belongs, Chance,
    fx::{EMBER, FROST, Fx, LASER},
    is_paused,
    kit::{Kit, Metal},
    scenery::{self, LARGE},
    theme::{self, Theme},
};
use crate::{round::Round, settings::{Quality, Settings}};
use bevy::{light::NotShadowCaster, prelude::*};
use boomboom_rules::{FADE_MS, Dir, ExplosionKind, ItemKind, Pos, Shape, Tile, World as Rules};
use std::f32::consts::{PI, TAU};

/// Lights that fires and bombs take turns using. The strongest ones get them.
const LIGHTS: [usize; 2] = [8, 40];
/// Pieces of broken blocks lying around at most.
const MOST_DEBRIS: usize = 400;

/// What a tile looks like.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ground {
    Floor,
    Block(u8),
    Hammered,
    Barrier(u8),
}

struct Spot {
    ground: Ground,
    /// What stands there, if anything.
    built: Option<Entity>,
    item: Option<(ItemKind, i64, Entity)>,
    peel: Option<Entity>,
    /// Strength of the fire last time, from 0 to 8.
    fire: i32,
    beam: Option<Entity>,
}

/// A place light comes from.
struct Glow {
    at: Vec3,
    colour: Vec3,
    /// In lumens.
    strength: f32,
    /// Lights up at once and then dies down over this many seconds. `None` shines for one frame.
    fades: Option<f32>,
}

/// The 3D look's own memory of the round. Empty while the classic look is on.
#[derive(Resource, Default)]
pub struct Stage {
    /// Which round it shows, if any.
    pub round: Option<u32>,
    pub root: Option<Entity>,
    /// Seconds that have passed in this frame and overall. They stand still while the game is paused.
    pub dt: f32,
    pub clock: f32,
    /// Index into [`boomboom_rules::Level::ALL`].
    pub level: usize,
    size: (i32, i32),
    spots: Vec<Spot>,
    shuffled: bool,
    glows: Vec<Glow>,
    pub torches: Vec<Vec3>,
    debris: usize,
    /// How hard the ground shakes, from an earthquake and from explosions.
    quake: f32,
    blast: f32,
}

impl Stage {
    /// Whether everything on the tiles is as the rules have it.
    #[cfg(test)]
    pub fn matches(&self, rules: &Rules) -> bool {
        self.spots.len() == rules.squares().count()
            && rules.squares().zip(&self.spots).all(|((pos, square), spot)| {
                let burns = rules.explosions.iter().filter(|e| e.pos == pos).map(|e| e.strength).max().unwrap_or(0);
                spot.ground == ground_of(square)
                    && spot.built.is_some() == (spot.ground != Ground::Floor)
                    && spot.item.map_or(ItemKind::None, |i| i.0) == square.item.kind
                    && spot.peel.is_some() == (square.banana_peel && square.tile == Tile::Empty)
                    && spot.fire == burns
                    && (spot.beam.is_none() || burns > 0)
            })
    }
    #[cfg(test)]
    pub fn debris(&self) -> usize {
        self.debris
    }
    pub fn is_shown(&self) -> bool {
        self.round.is_some()
    }
    pub fn place(&self, spot: Vec2) -> Vec3 {
        Vec3::new(spot.x - (self.size.0 - 1) as f32 / 2.0, 0.0, (self.size.1 - 1) as f32 / 2.0 - spot.y)
    }
    /// Half the size of the board.
    pub fn half(&self) -> Vec2 {
        Vec2::new(self.size.0 as f32, self.size.1 as f32) / 2.0
    }
    fn middle(&self, pos: Pos) -> Vec3 {
        self.place(Vec2::new(pos.x as f32, pos.y as f32))
    }
    /// Shines for this frame.
    pub fn shine(&mut self, at: Vec3, colour: Vec3, strength: f32) {
        self.glows.push(Glow { at, colour, strength, fades: None });
    }
    /// How far the camera is thrown off its place.
    pub fn shake(&self, distance: f32) -> Vec3 {
        let t = self.clock;
        let jolt = |a: f32, b: f32| Vec3::new((t * a).sin() * (t * 13.0).cos(), (t * b).cos(), (t * (a + b) * 0.4).sin());
        (jolt(41.0, 53.0) * self.quake * 0.007 + jolt(91.0, 77.0) * self.blast * 0.0012) * distance
    }
}

/// Time for everything that moves by itself.
pub fn keep_time(mut stage: ResMut<Stage>, round: Res<Round>, time: Res<Time>) {
    stage.dt = if is_paused(&round) { 0.0 } else { time.delta_secs().min(0.1) };
    stage.clock += stage.dt;
}

/// Clears away everything when the classic look takes over or the round ends.
pub fn leave(mut commands: Commands, mut stage: ResMut<Stage>, mut fx: ResMut<Fx>) {
    if stage.round.is_none() && stage.root.is_none() {
        return;
    }
    if let Some(root) = stage.root.take() {
        commands.entity(root).despawn();
    }
    let clock = stage.clock;
    *stage = Stage { clock, ..default() };
    fx.clear();
}

pub fn solid(mesh: &Handle<Mesh>, material: &Metal, place: Transform) -> impl Bundle + use<> {
    (Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), place)
}

/// Rises out of the ground.
#[derive(Component)]
pub struct Rises {
    /// Where it starts, until it has.
    from: Option<f32>,
    to: f32,
    speed: f32,
}

/// Floats over the floor.
#[derive(Component)]
pub struct Hovers {
    since: f32,
}

#[derive(Component)]
pub struct Debris {
    velocity: Vec3,
    spin: Vec3,
    age: f32,
    size: Vec3,
}

#[derive(Component)]
pub struct Lamp;

fn ground_of(square: &boomboom_rules::Square) -> Ground {
    match square.tile {
        Tile::Barrier => Ground::Barrier(square.barrier_look),
        // Blocks break as soon as fire reaches them, though the way is only free once it has gone.
        _ if square.is_burning() => Ground::Floor,
        Tile::Empty => Ground::Floor,
        Tile::Block => Ground::Block(square.block_look),
        Tile::Hammered => Ground::Hammered,
    }
}

pub fn follow(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    settings: Res<Settings>,
    kit: Res<Kit>,
) {
    let Some(rules) = &round.rules else { return };
    let stage = &mut *stage;
    let size = (rules.width, rules.height);
    if stage.round != Some(round.number) || stage.size != size {
        if let Some(root) = stage.root.take() {
            commands.entity(root).despawn();
        }
        fx.clear();
        let level = rules.level as usize;
        *stage = Stage { round: Some(round.number), level, size, clock: stage.clock, dt: stage.dt, ..default() };
        surround(&mut commands, stage, &kit, settings.quality);
        let kit = &*kit;
        let empty = |_| Spot { ground: Ground::Floor, built: None, item: None, peel: None, fire: 0, beam: None };
        stage.spots = (0..size.0 * size.1).map(empty).collect();
        stage.shuffled = rules.quake.as_ref().is_some_and(|q| q.shuffled);
        follow_tiles(&mut commands, stage, &mut fx, rules, kit, Arrival::Standing);
        follow_fire(&mut commands, stage, &mut fx, rules, kit);
        return;
    }

    let shuffled = rules.quake.as_ref().is_some_and(|q| q.shuffled);
    let arrival = if shuffled && !stage.shuffled { Arrival::Shuffled } else { Arrival::Built };
    stage.shuffled = shuffled;
    stage.quake = rules.quake.as_ref().map_or(0.0, |q| {
        let along = (rules.now - q.since) as f32 / 1000.0;
        if q.shuffled { 1.0 - along } else { along }
    });
    stage.blast *= (-stage.dt * 9.0).exp();
    if stage.quake > 0.0 && fx.chance.unit() < stage.quake * stage.dt * 60.0 {
        let half = Vec2::new(size.0 as f32, size.1 as f32) / 2.0;
        let at = Vec3::new(fx.chance.range(-half.x, half.x), 0.1, fx.chance.range(-half.y, half.y));
        fx.puff(at, Vec3::Y * 0.8, 0.3, 1.2, 0.4);
    }
    // Fire first, so that blocks it reaches break apart instead of vanishing.
    follow_fire(&mut commands, stage, &mut fx, rules, &kit);
    follow_tiles(&mut commands, stage, &mut fx, rules, &kit, arrival);
}

/// How new things come to be on the board.
#[derive(Clone, Copy, PartialEq)]
enum Arrival {
    /// They have been there all along.
    Standing,
    Built,
    /// The earthquake moved them.
    Shuffled,
}

fn follow_tiles(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, rules: &Rules, kit: &Kit, arrival: Arrival) {
    let Some(root) = stage.root else { return };
    let theme = &kit.themes[stage.level];
    let moves = stage.spots.len() <= LARGE;
    for (i, (pos, square)) in rules.squares().enumerate() {
        let at = stage.middle(pos);
        let ground = ground_of(square);
        if ground != stage.spots[i].ground {
            let old = stage.spots[i].ground;
            if let Some(built) = stage.spots[i].built.take() {
                commands.entity(built).despawn();
                let burning = square.is_burning();
                if arrival == Arrival::Built {
                    shatter(commands, stage, fx, kit, old, at, if burning { 1.0 } else { 0.4 });
                }
            }
            stage.spots[i].ground = ground;
            stage.spots[i].built = build(commands, root, theme, ground, at, pos, arrival, moves);
            if arrival == Arrival::Built && ground != Ground::Floor {
                for _ in 0..6 {
                    let away = fx.chance.direction() * Vec3::new(1.0, 0.2, 1.0);
                    fx.puff(at + away * 0.45 + Vec3::Y * 0.1, away * 0.8, 0.14, 0.5, 0.45);
                }
            }
        }

        let item = Some(square.item).filter(|item| item.kind != ItemKind::None);
        if item.map(|item| (item.kind, item.since)) != stage.spots[i].item.map(|(kind, since, _)| (kind, since)) {
            if let Some((_, _, old)) = stage.spots[i].item.take() {
                commands.entity(old).despawn();
                if arrival != Arrival::Shuffled {
                    fx.burst(at + Vec3::Y * 0.4, 10, 2.5, if square.is_burning() { EMBER } else { Vec3::new(14.0, 14.0, 9.0) });
                }
            }
            stage.spots[i].item = item.map(|item| {
                let since = if arrival == Arrival::Built { stage.clock } else { stage.clock - 10.0 };
                let tablet = solid(&kit.item(item.kind), &kit.art_lit, Transform::from_translation(at).with_scale(Vec3::ZERO));
                (item.kind, item.since, commands.spawn((tablet, Hovers { since }, ChildOf(root))).id())
            });
        }

        let peel = square.banana_peel && square.tile == Tile::Empty;
        if peel != stage.spots[i].peel.is_some() {
            if let Some(old) = stage.spots[i].peel.take() {
                commands.entity(old).despawn();
            }
            stage.spots[i].peel = peel.then(|| {
                let place = Transform::from_translation(at + Vec3::Y * 0.09)
                    .with_rotation(Quat::from_rotation_y(0.4) * Quat::from_rotation_x(-1.25))
                    .with_scale(Vec3::splat(0.95));
                commands.spawn((solid(&kit.peel, &kit.art, place), ChildOf(root))).id()
            });
        }
    }
}

/// Everything on a tile comes from this far below.
const DEPTH: f32 = 0.9;

#[allow(clippy::too_many_arguments)]
fn build(
    commands: &mut Commands,
    root: Entity,
    theme: &Theme,
    ground: Ground,
    at: Vec3,
    pos: Pos,
    arrival: Arrival,
    moves: bool,
) -> Option<Entity> {
    let model = match ground {
        Ground::Floor => return None,
        Ground::Block(look) => &theme.blocks[look as usize % 3],
        Ground::Hammered => &theme.hammered,
        Ground::Barrier(look) => &theme.barriers[look as usize % 3],
    };
    let turn = if matches!(ground, Ground::Barrier(_)) { Quat::IDENTITY } else { theme::turn(theme.facing, pos.x, pos.y) };
    let built = scenery::put(commands, root, model, Transform::from_translation(at).with_rotation(turn), moves);
    let to = model.parts[0].at.translation.y;
    if arrival != Arrival::Standing {
        commands.entity(built).insert(Rises { from: Some(to - DEPTH), to, speed: if arrival == Arrival::Built { 9.0 } else { 3.0 } });
    }
    Some(built)
}

fn shatter(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, kit: &Kit, what: Ground, at: Vec3, force: f32) {
    let Some(root) = stage.root else { return };
    let rubble = &kit.themes[stage.level].rubble[match what {
        Ground::Block(look) => look as usize % 3,
        Ground::Hammered => 3,
        _ => 4,
    }];
    let room = 1.0 - stage.debris as f32 / MOST_DEBRIS as f32;
    let c: &mut Chance = &mut fx.chance;
    for k in 0..(16.0 * room) as usize {
        let size = c.range(0.07, 0.23) * Vec3::new(1.0, rubble.flat, 0.5 + 0.5 * rubble.flat);
        let from = at + Vec3::new(c.range(-0.35, 0.35), c.range(0.1, 0.6), c.range(-0.35, 0.35));
        let velocity = (c.direction() * 2.6 + Vec3::Y * c.range(1.5, 4.5)) * force;
        let debris = Debris { velocity, spin: c.direction() * c.range(3.0, 14.0), age: 0.0, size };
        let place = Transform::from_translation(from).with_scale(size);
        let material = &rubble.skins[k % rubble.skins.len()];
        commands.spawn((debris, solid(&kit.chunk, material, place), NotShadowCaster, ChildOf(root)));
        stage.debris += 1;
    }
}

const FIRE: Vec3 = Vec3::new(1.0, 0.42, 0.11);
const HOLY: Vec3 = Vec3::new(0.25, 0.6, 1.0);

fn follow_fire(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, rules: &Rules, kit: &Kit) {
    let Some(root) = stage.root else { return };
    let index = |pos: Pos| (pos.x * rules.height + pos.y) as usize;
    let mut now = vec![(0, None); stage.spots.len()];
    for e in &rules.explosions {
        let here = &mut now[index(e.pos)];
        if e.strength > here.0 {
            *here = (e.strength, Some(e));
        }
    }
    for (i, (strength, explosion)) in now.into_iter().enumerate() {
        let before = std::mem::replace(&mut stage.spots[i].fire, strength);
        let Some(e) = explosion else {
            if let Some(beam) = stage.spots[i].beam.take() {
                commands.entity(beam).despawn();
            }
            continue;
        };
        let at = stage.middle(e.pos) + Vec3::Y * 0.4;
        let seconds = strength as f32 * FADE_MS as f32 / 1000.0;
        // It only gets weaker by itself, so this is a new one.
        let new = strength > before;
        if e.kind == ExplosionKind::Laser {
            let along = if e.shape == Shape::Vertical { Quat::from_rotation_x(PI / 2.0) } else { Quat::from_rotation_z(PI / 2.0) };
            let width = 0.02 + 0.012 * strength as f32;
            // The rod stands on its end, so the middle of a lying one is half a tile back.
            let place = Transform::from_translation(at - along * Vec3::Y * 0.5)
                .with_rotation(along)
                .with_scale(Vec3::new(width, 1.0, width));
            match stage.spots[i].beam {
                Some(beam) => _ = commands.entity(beam).insert(place),
                None => {
                    let beam = (solid(&kit.rod, &kit.beam, place), NotShadowCaster, ChildOf(root));
                    stage.spots[i].beam = Some(commands.spawn(beam).id());
                }
            }
            stage.shine(at, Vec3::new(0.1, 1.0, 0.2), 4000.0 * strength as f32);
            if new {
                fx.burst(at, 6, 4.0, LASER);
            }
            continue;
        }
        if !new {
            continue;
        }
        let holy = matches!(e.kind, ExplosionKind::Angel | ExplosionKind::Blue | ExplosionKind::Aura);
        let size = if e.shape == Shape::Cross { 0.5 } else { 0.40 };
        fx.explosion(at, size, seconds, holy);
        if e.kind == ExplosionKind::Angel {
            fx.burst(at, 6, 12.0, FROST);
        }
        stage.blast = (stage.blast + 0.12).min(1.0).max(if e.shape == Shape::Cross { 0.8 } else { 0.0 });
        let colour = if holy { HOLY } else { FIRE };
        let strength = if e.shape == Shape::Cross { 160_000.0 } else { 70_000.0 };
        stage.glows.push(Glow { at, colour, strength, fades: Some(seconds + 0.25) });
    }
}

/// New blocks and pools come up, and items float.
pub fn move_blocks(
    stage: Res<Stage>,
    mut rising: Query<(&mut Rises, &mut Transform), Without<Hovers>>,
    mut hovering: Query<(&Hovers, &mut Transform), Without<Rises>>,
) {
    for (mut rises, mut place) in &mut rising {
        if let Some(from) = rises.from.take() {
            place.translation.y = from;
        }
        if place.translation.y < rises.to {
            place.translation.y = (place.translation.y + stage.dt * rises.speed).min(rises.to);
        }
    }
    for (hovers, mut place) in &mut hovering {
        let age = stage.clock - hovers.since;
        let phase = place.translation.x * 0.9 + place.translation.z * 0.7;
        // Pops up a little too large, then settles.
        let grown = (age / 0.3).clamp(0.0, 1.0);
        place.scale = Vec3::splat(0.80 * grown * (1.0 + 0.5 * (grown * PI).sin()));
        place.translation.y = 0.42 + 0.045 * (stage.clock * 2.4 + phase).sin();
        // Leaning back, so that the picture is seen straight on.
        place.rotation = Quat::from_rotation_x(-0.85) * Quat::from_rotation_y(0.28 * (stage.clock * 1.7 + phase).sin());
    }
}

pub fn tumble(mut commands: Commands, mut stage: ResMut<Stage>, mut debris: Query<(Entity, &mut Debris, &mut Transform)>) {
    let dt = stage.dt;
    for (entity, mut d, mut place) in &mut debris {
        d.age += dt;
        d.velocity.y -= 13.0 * dt;
        place.translation += d.velocity * dt;
        place.rotate(Quat::from_scaled_axis(d.spin * dt));
        let r = d.size.y * 0.5;
        if place.translation.y < r && d.velocity.y < 0.0 {
            place.translation.y = r;
            d.velocity *= Vec3::new(0.55, -0.32, 0.55);
            d.spin *= 0.5;
        }
        // Gone soon, because it hides what lies there.
        place.scale = d.size * (1.0 - (d.age - 0.8) / 0.4).clamp(0.001, 1.0);
        if d.age > 1.2 {
            commands.entity(entity).despawn();
            stage.debris = stage.debris.saturating_sub(1);
        }
    }
}

/// Gives the strongest glows of this frame a light each.
pub fn light(
    mut stage: ResMut<Stage>,
    mut fx: ResMut<Fx>,
    kit: Res<Kit>,
    mut lamps: Query<(&mut PointLight, &mut Transform), With<Lamp>>,
) {
    let stage = &mut *stage;
    let (dt, t) = (stage.dt, stage.clock);
    let lamp = kit.themes[stage.level].scenery.as_ref().and_then(|s| s.lamp.as_ref());
    let (colour, strength, is_flame) = lamp.map_or((FIRE, 60_000.0, true), |l| (l.colour, l.strength, l.flame));
    for (i, at) in stage.torches.iter().enumerate() {
        if !is_flame {
            stage.glows.push(Glow { at: *at, colour, strength, fades: None });
            continue;
        }
        let k = i as f32 * 1.7;
        let flicker = 0.85 + 0.13 * (t * 9.0 + k).sin() * (t * 5.3 + k * 2.0).cos() + 0.07 * (t * 23.0 + k).sin();
        stage.glows.push(Glow { at: *at + Vec3::Y * 0.35, colour, strength: strength * flicker, fades: None });
        fx.flame(*at, Vec3::Y * 0.9, 0.2, dt);
    }
    stage.glows.sort_unstable_by(|a, b| b.strength.total_cmp(&a.strength));
    let mut glows = stage.glows.iter();
    for (mut light, mut place) in &mut lamps {
        let Some(glow) = glows.next() else {
            light.intensity = 0.0;
            continue;
        };
        light.intensity = glow.strength;
        light.color = Color::linear_rgb(glow.colour.x, glow.colour.y, glow.colour.z);
        place.translation = glow.at;
    }
    fx.lights.clear();
    fx.lights.extend(stage.glows.iter().take(24).map(|g| (g.at, g.strength / 9000.0)));
    stage.glows.retain_mut(|glow| {
        let Some(seconds) = glow.fades else { return false };
        glow.strength *= (-dt * 2.5 / seconds).exp();
        glow.strength > 1000.0
    });
}

/// Everything around the board, and the ground.
fn surround(commands: &mut Commands, stage: &mut Stage, kit: &Kit, quality: Quality) {
    let root = commands.spawn((Belongs, Transform::default())).id();
    stage.root = Some(root);
    let theme = &kit.themes[stage.level];
    // The temple stands in water.
    let (floor, drop) = theme.scenery.as_ref().map_or((stage.half() + 0.16, 0.34), |s| (stage.half() + s.gap, s.drop));
    let (on, off) = (theme.floor.clone(), theme.ground.clone());
    commands.queue(move |world: &mut World| {
        // Of the size of the board, so made for each round.
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let near = meshes.add(super::make::ground(floor, 4.0));
        let far = meshes.add(super::make::ground(floor * 4.0 + 40.0, 4.0));
        world.spawn((Mesh3d(near), MeshMaterial3d(on), Transform::default(), ChildOf(root)));
        world.spawn((Mesh3d(far), MeshMaterial3d(off), Transform::from_xyz(0.0, -drop, 0.0), ChildOf(root)));
    });
    match &theme.scenery {
        Some(s) => scenery::surround(commands, stage, root, s, stage.round.unwrap_or(0), quality),
        None => terrace(commands, stage, kit, root, floor),
    }
    for _ in 0..LIGHTS[quality as usize] {
        commands.spawn((Lamp, PointLight { intensity: 0.0, range: 9.0, radius: 0.0, ..default() }, ChildOf(root)));
    }
}

/// The edge of the temple: a rim of pale marble with a line of gold in it, and columns and braziers on
/// pedestals of their own in the water around it. `floor` is where the rim begins.
fn terrace(commands: &mut Commands, stage: &mut Stage, kit: &Kit, root: Entity, floor: Vec2) {
    const RIM: f32 = 0.35;
    let (width, height) = (stage.size.0 as f32, stage.size.1 as f32);
    let mut put = |mesh: &Handle<Mesh>, material: &Metal, place: Transform| {
        commands.spawn((solid(mesh, material, place), ChildOf(root)));
    };
    let rim = floor + RIM / 2.0;
    for (long, out, turn) in [(rim.x, rim.y, 0.0), (rim.y, rim.x, PI / 2.0)] {
        // Up to the corners, which are blocks of their own.
        let long = long - RIM / 2.0 - 0.06;
        let count = (long * 2.0).round();
        let stretch = Vec3::new(long * 2.0 / count, 1.0, 1.0);
        for k in 0..count as i32 {
            for side in [0.0, PI] {
                let turn = Quat::from_rotation_y(turn + side);
                let at = |y: f32| Transform::from_translation(turn * Vec3::new((k as f32 + 0.5) * stretch.x - long, y, out)).with_rotation(turn);
                put(&kit.kerb, &kit.pale, at(-0.11).with_scale(stretch));
                put(&kit.chunk, &kit.gold, at(0.135).with_scale(Vec3::new(stretch.x * 1.02, 0.05, 0.085)));
            }
        }
    }
    for corner in [Vec2::ONE, Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::NEG_ONE] {
        let at = rim * corner;
        put(&kit.chunk, &kit.pale, Transform::from_xyz(at.x, -0.05, at.y).with_scale(Vec3::new(0.48, 0.58, 0.48)));
        put(&kit.chunk, &kit.gold, Transform::from_xyz(at.x, 0.26, at.y).with_scale(Vec3::new(0.26, 0.10, 0.26)));
    }

    // Columns and braziers take turns along the back.
    let beyond = floor + RIM;
    let pairs = ((width / 5.9).round() as i32).clamp(1, 12);
    let gap = (beyond.x * 2.0) / (pairs * 2) as f32;
    let mut torches = vec![];
    for k in 0..=pairs * 2 {
        let at = Vec3::new(k as f32 * gap - beyond.x, 0.0, -beyond.y - 0.85);
        if k % 2 == 1 {
            torches.push(at);
            continue;
        }
        put(&kit.chunk, &kit.pale, Transform::from_translation(at - Vec3::Y * 0.2).with_scale(Vec3::new(1.4, 0.42, 1.4)));
        put(&kit.column[0], &kit.marble, Transform::from_translation(at));
        put(&kit.column[1], &kit.marble, Transform::from_translation(at + Vec3::Y * 0.3));
        put(&kit.column[2], &kit.gold, Transform::from_translation(at + Vec3::Y * 3.55));
    }
    let rows = ((height / 5.5).round() as i32).clamp(1, 8);
    for k in 0..rows {
        let z = ((k as f32 + 0.5) / rows as f32 - 0.5) * height;
        torches.extend([-1.0, 1.0].map(|side| Vec3::new(side * (beyond.x + 0.62), 0.0, z)));
    }
    for at in &torches {
        put(&kit.chunk, &kit.pale, Transform::from_translation(*at - Vec3::Y * 0.2).with_scale(Vec3::new(0.72, 0.42, 0.72)));
        put(&kit.bowl, &kit.gold, Transform::from_translation(*at));
    }
    stage.torches = torches.into_iter().map(|at| at + Vec3::Y * 0.9).collect();
}

/// Which way "forward" is, on the ground.
pub fn heading(dir: Dir) -> Vec3 {
    let (x, y) = dir.delta();
    Vec3::new(x as f32, 0.0, -y as f32)
}

/// The shorter way round from one angle to another.
pub fn turn_between(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_the_short_way() {
        assert!((turn_between(PI * 0.9, -PI * 0.9) - PI * 0.2).abs() < 1e-5);
        assert!((turn_between(0.0, -PI / 2.0) + PI / 2.0).abs() < 1e-5);
    }
}
