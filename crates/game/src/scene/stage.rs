//! Follows the round: what stands on the tiles, what burns, and what is around the board.

use super::{
    Belongs, Chance, banquet,
    critters::{self, Critters},
    feast,
    expedition,
    flames::{self, Jet},
    flood::{self, Flood},
    fx::{EMBER, FROST, Fx, LASER},
    is_paused,
    kit::{Kit, Metal},
    land::{self, Relief},
    scenery::{self, LARGE},
    sky::{self, Mood},
    theme::{self, Model, Placed, Theme},
    tracks::{self, Tracks, Trail},
};
use crate::{conditions::Weather, eye::Eye, round::{Round, Spots}, settings::{Quality, Settings}};
use bevy::{camera::visibility::NoFrustumCulling, light::{NotShadowCaster, PointLightShadowMap}, prelude::*};
use boomboom_rules::{FADE_MS, Dir, ExplosionKind, Floor, ItemKind, Level, Morsel, Pos, Shape, Terrain, Tile, WolfPhase, World as Rules};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

/// Lights that fires, bombs and torches share. The strongest ones get them.
const LIGHTS: [usize; 2] = [12, 72];
/// So many of them are for fire at most. More of it than that shines as one, or lights would jump from one end of a
/// large blaze to the other, and torches would go out while it burns.
const FIRES: [usize; 2] = [6, 36];
/// Flames next to each other share a light, up to this many tiles apart.
const FLAMES_SHARE: f32 = 1.6;
/// Seconds that it takes a shadow to come or go. If it was there at once, everybody would see it jump.
const SHADOW_COMES: f32 = 0.22;
/// Whatever has a shadow only loses it to something that is so much brighter.
const SHADOW_STICKS: f32 = 3.0;
/// How far a light may have moved since the last frame to be the same one, in tiles.
const SAME_LIGHT: f32 = 0.7;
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

/// Whether it lies there as a picture. Everything else is there as itself, see [`super::perils`] and
/// [`super::machines`].
fn has_card(kind: ItemKind) -> bool {
    !matches!(kind, ItemKind::None | ItemKind::PowerCell) && !kind.is_relic()
}

/// An item that lies on a tile.
struct ShownItem {
    kind: ItemKind,
    /// When it appeared, and when that was last looked at.
    since: i64,
    seen: i64,
    entity: Entity,
}

/// Whether something has happened again since it was last looked at, and not just been moved along with the clock, as
/// everything is while time stands still. Only then is it less long ago than it was. `last` is when it had happened,
/// and when that was looked at.
pub fn is_anew(last: (i64, i64), since: i64, now: i64) -> bool {
    since != last.0 && now - since < last.1 - last.0
}

impl ShownItem {
    /// Whether this is still the same one.
    fn still_shows(&mut self, item: boomboom_rules::Item, now: i64) -> bool {
        let is_same = item.kind == self.kind && !is_anew((self.since, self.seen), item.since, now);
        (self.since, self.seen) = (item.since, now);
        is_same
    }
}

struct Spot {
    ground: Ground,
    /// What stands there, if anything.
    built: Option<Entity>,
    /// What looks out of it.
    eyes: Option<Entity>,
    item: Option<ShownItem>,
    peel: Option<Entity>,
    /// A hole, or cracks.
    floor: Option<(Floor, Entity)>,
    morsel: Option<(Morsel, Entity)>,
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
    /// The same without any flicker, to tell who comes first. If that changed all the time, lights and
    /// shadows would jump from one to the other.
    rank: f32,
    /// Lights up at once and then dies down over this many seconds. `None` shines for one frame.
    fades: Option<f32>,
    /// How far it reaches.
    reach: f32,
    shadows: Shadows,
    /// Whether it is new, so that nobody can have seen it without a shadow.
    is_new: bool,
}

/// One of the lights with shadows, and whom it is for.
#[derive(Clone, Copy, Default)]
struct Claim {
    /// Where that was last, or `None` if it is free.
    at: Option<Vec3>,
    /// How much of the light comes from here, from 0 to 1. Another one without shadows gives the rest.
    share: f32,
}

/// Who gets the lights with shadows. There are only a few.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Shadows {
    /// Before all others.
    First,
    /// A lamp that always has them.
    Lamp,
    IfStrong,
    Never,
}

/// How far most lights reach.
pub const REACH: f32 = 9.0;

/// The 3D look's own memory of the round. Empty while the classic look is on.
#[derive(Resource, Default)]
pub struct Stage {
    /// Which round it shows, if any.
    pub round: Option<u32>,
    /// Decides about everything around the board that is there by chance.
    pub seed: u32,
    pub root: Option<Entity>,
    /// Seconds that have passed in this frame and overall. They stand still while the game is paused.
    pub dt: f32,
    pub clock: f32,
    /// The same as `dt` for whoever has stopped the time for everybody else.
    pub own_dt: f32,
    /// How much for the enemies of all players, whom a stopwatch holds on a co-op level.
    pub foes_dt: f32,
    /// What the clock says for them.
    pub foes_clock: f32,
    /// The same for a train, which goes slower and slower once somebody has pulled all of its brakes.
    pub ride: f32,
    /// How much colour has gone out of the world because of that, from 0 to 1.
    pub still: f32,
    /// When the round began on that clock.
    began: f32,
    /// Index into [`boomboom_rules::Level::ALL`].
    pub level: usize,
    /// And into the themes of the kit, as every stage of a co-op level looks different.
    pub look: usize,
    pub mood: Mood,
    /// How many of the lights have shadows, and how many of the lamps do.
    shadows: usize,
    lamps: usize,
    claims: Vec<Claim>,
    size: (i32, i32),
    /// Whether it shows a feast, which looks the same on every level.
    is_feast: bool,
    spots: Vec<Spot>,
    /// Which tiles are no part of the board, on those that are no rectangle.
    outside: Vec<bool>,
    terrain: Vec<Terrain>,
    /// A map of the water around it, and half of how much of the world that shows. See land.rs.
    pub shore: Option<(Handle<Image>, Vec2)>,
    /// The grass on each tile, if there is any. It cannot grow over holes.
    pub carpet: HashMap<usize, Entity>,
    shuffled: bool,
    glows: Vec<Glow>,
    pub torches: Vec<Vec3>,
    /// Flames that go on, and what they and everybody else leave on the ground.
    pub jets: Vec<Jet>,
    pub flood: Option<Flood>,
    pub tracks: Tracks,
    debris: usize,
    /// How hard the ground shakes, from an earthquake and from explosions.
    quake: f32,
    blast: f32,
    /// How much thicker the fog is than usual, from 0 to 1, because of the werewolf.
    pub murk: f32,
    /// How much more of the surroundings the camera shows, while it comes from there.
    pub wide: f32,
    /// What the weather lets be heard, until [`crate::sound`] takes it.
    pub noises: Vec<Noise>,
}

/// Lightning and what follows it. The rules know nothing of the weather, so it does not come with their events.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Noise {
    /// The bang of a flash nearby.
    Crack { force: f32 },
    /// What rolls on after the last one of them.
    Thunder { force: f32 },
    /// From so far away that there is nothing else.
    Distant { force: f32 },
}

impl Stage {
    /// Whether everything on the tiles is as the rules have it.
    #[cfg(test)]
    pub fn matches(&self, rules: &Rules) -> bool {
        self.spots.len() == rules.squares().count()
            && rules.squares().zip(&self.spots).all(|((pos, square), spot)| {
                let burns = rules.explosions.iter().filter(|e| e.pos == pos).map(|e| e.strength).max().unwrap_or(0);
                spot.ground == ground_of(square, rules.feast.is_some())
                    && spot.built.is_some() == (spot.ground != Ground::Floor)
                    && spot.eyes.is_some() == looks_out(square)
                    && spot.item.as_ref().map(|i| i.kind) == Some(square.item.kind).filter(|k| has_card(*k))
                    && spot.peel.is_some() == (square.banana_peel && square.tile == Tile::Empty)
                    && spot.floor.map_or(Floor::Whole, |f| f.0) == square.floor
                    && spot.morsel.map(|p| p.0) == square.morsel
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
    pub fn size(&self) -> (i32, i32) {
        self.size
    }
    /// Whether that is a place where somebody could be.
    pub fn is_part(&self, pos: Pos) -> bool {
        (0..self.size.0).contains(&pos.x) && (0..self.size.1).contains(&pos.y) && !self.outside.get((pos.x * self.size.1 + pos.y) as usize).copied().unwrap_or(false)
    }
    pub fn terrain(&self, pos: Pos) -> Terrain {
        if !self.is_part(pos) {
            return Terrain::Land;
        }
        self.terrain.get((pos.x * self.size.1 + pos.y) as usize).copied().unwrap_or_default()
    }
    /// Half the size of the board.
    pub fn half(&self) -> Vec2 {
        Vec2::new(self.size.0 as f32, self.size.1 as f32) / 2.0
    }
    pub fn middle(&self, pos: Pos) -> Vec3 {
        self.place(Vec2::new(pos.x as f32, pos.y as f32))
    }
    /// Of a tile by its number.
    pub fn middle_of(&self, tile: usize) -> Vec3 {
        let (tile, height) = (tile as i32, self.size.1.max(1));
        self.middle(Pos::new(tile / height, tile % height))
    }
    /// Whether these like to be there: on bushes, or around ice.
    pub fn is_home(&self, tile: usize, of: Critters) -> bool {
        self.spots.get(tile).is_some_and(|spot| match of {
            Critters::Glowbugs => matches!(spot.ground, Ground::Block(_)),
            Critters::Faeries => matches!(spot.ground, Ground::Barrier(_)),
        })
    }
    pub fn homes(&self, of: Critters) -> impl Iterator<Item = usize> {
        (0..self.spots.len()).filter(move |tile| self.is_home(*tile, of))
    }
    /// The number of the tile at a place, if it is on the board.
    pub fn tile_at(&self, at: Vec3) -> Option<usize> {
        let (x, y) = ((at.x + self.half().x).floor() as i32, (self.half().y - at.z).floor() as i32);
        ((0..self.size.0).contains(&x) && (0..self.size.1).contains(&y)).then(|| (x * self.size.1 + y) as usize)
    }
    /// Whether nothing stands there.
    pub fn is_free(&self, tile: usize) -> bool {
        self.spots[tile].ground == Ground::Floor
    }
    /// The barriers of the temple are full of water.
    pub fn has_wells(&self) -> bool {
        self.is_shown() && Level::ALL[self.level] == Level::Temple
    }
    fn has_snow(&self) -> bool {
        Level::ALL[self.level] == Level::Snow || self.mood.weather.is_snowy()
    }
    /// Somebody puts a foot down.
    pub fn tread(&mut self, at: Vec3, facing: f32) {
        if !self.has_snow() || self.tile_at(at).is_none() {
            return;
        }
        let depth = if Level::ALL[self.level] == Level::Snow { 1.0 } else { tracks::cover(at.xz(), self.snow()) };
        if depth > 0.2 {
            self.tracks.add(at.with_y(0.012), facing, self.clock, depth);
        }
    }
    pub fn burns_at(&self, at: Vec3) -> bool {
        self.tile_at(at).is_some_and(|tile| self.spots[tile].fire > 0)
    }
    /// Shines for this frame.
    pub fn shine(&mut self, at: Vec3, colour: Vec3, strength: f32) {
        self.glows.push(Glow { at, colour, strength, rank: strength, fades: None, reach: REACH, shadows: Shadows::IfStrong, is_new: false });
    }
    /// Lights up at once and then dies down. What burns close to each other shines together.
    fn flare(&mut self, at: Vec3, colour: Vec3, strength: f32, seconds: f32, quality: usize) {
        let fires = self.glows.iter().filter(|g| g.fades.is_some()).count();
        let is_full = fires >= FIRES[quality];
        let gap = |g: &Glow| g.at.distance(at);
        let near = self.glows.iter_mut().filter(|g| g.fades.is_some() && g.colour == colour && (is_full || g.is_new && gap(g) < FLAMES_SHARE));
        if let Some(g) = near.min_by(|a, b| gap(a).total_cmp(&gap(b))) {
            let all = g.strength + strength;
            g.at = g.at.lerp(at, strength / all);
            // Two lights in the same place would be too much.
            g.strength = all.min(g.strength.max(strength) * 1.9);
            (g.rank, g.fades) = (g.strength, g.fades.map(|s| s.max(seconds)));
            return;
        }
        self.glows.push(Glow { at, colour, strength, rank: strength, fades: Some(seconds), reach: REACH, shadows: Shadows::IfStrong, is_new: true });
    }
    /// The same for something tiny, never with shadows.
    pub fn shine_little(&mut self, at: Vec3, colour: Vec3, strength: f32, reach: f32) {
        self.glows.push(Glow { at, colour, strength, rank: strength, fades: None, reach, shadows: Shadows::Never, is_new: false });
    }
    /// The same, always with shadows if anything has them.
    pub fn shine_first(&mut self, at: Vec3, colour: Vec3, strength: f32, reach: f32) {
        self.glows.push(Glow { at, colour, strength, rank: strength, fades: None, reach, shadows: Shadows::First, is_new: false });
    }
    /// Seconds since the round began, without pauses.
    pub fn age(&self) -> f32 {
        self.clock - self.began
    }
    /// How much of the ground is under snow that has fallen here. Goes up in small steps.
    pub fn snow(&self) -> f32 {
        let (first, slowly) = match self.mood.weather {
            Weather::Snow => (0.38, 110.0),
            Weather::Blizzard => (0.50, 60.0),
            _ => return 0.0,
        };
        ((first + self.age() / slowly).min(0.85) * 100.0).round() / 100.0
    }
    /// Something heavy comes down.
    pub fn thump(&mut self, force: f32) {
        self.blast = self.blast.max(force);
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
    stage.own_dt = if is_paused(&round) { 0.0 } else { time.delta_secs().min(0.1) * (1.0 + round.haste) };
    let is_stopped = round.rules.as_ref().is_some_and(Rules::is_time_stopped);
    stage.dt = if is_stopped { 0.0 } else { stage.own_dt };
    stage.clock += stage.dt;
    let are_foes_held = round.rules.as_ref().is_some_and(Rules::are_foes_held);
    stage.foes_dt = if are_foes_held { 0.0 } else { stage.dt };
    stage.foes_clock += stage.foes_dt;
    let brakes = round.rules.as_ref().and_then(|r| Some((r.now - r.coop.as_ref()?.outcome.filter(|o| o.is_won)?.at) as f32 / 1000.0));
    stage.ride += stage.dt * brakes.map_or(1.0, |seconds| (1.0 - seconds / 3.5).max(0.0).powf(0.7));
    // Those who go on should see well what they do.
    let still = if are_foes_held { 0.35 } else { f32::from(is_stopped) };
    stage.still += (still - stage.still) * (stage.own_dt * 9.0).min(1.0);
    let wolf = round.rules.as_ref().and_then(|r| r.wolf.as_ref().map(|w| (w.phase, r.torches_burn())));
    let (dt, small) = (stage.dt, |x: f32| if x < 1e-3 { 0.0 } else { x });
    let murk = match wolf {
        Some((WolfPhase::Dead, _)) | None => 0.0,
        Some((_, true)) => 0.3,
        _ => 1.0,
    };
    let wide = matches!(wolf, Some((WolfPhase::Howling | WolfPhase::Stalking | WolfPhase::Lurking | WolfPhase::Leaping, _)));
    stage.murk = small(stage.murk + (murk - stage.murk) * (dt * 1.2).min(1.0));
    let speed = if wide { 6.0 } else { 1.6 };
    stage.wide = small(stage.wide + (f32::from(wide) - stage.wide) * (dt * speed).min(1.0));
}

/// Clears away everything when the classic look takes over or the round ends.
pub fn leave(mut commands: Commands, mut stage: ResMut<Stage>, mut fx: ResMut<Fx>) {
    if stage.round.is_none() && stage.root.is_none() {
        return;
    }
    if let Some(root) = stage.root.take() {
        commands.entity(root).despawn();
    }
    let (clock, foes_clock) = (stage.clock, stage.foes_clock);
    *stage = Stage { clock, foes_clock, ..default() };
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

/// The sign on a cursed stone.
#[derive(Component)]
pub struct Curse;

/// Something to eat for the glutton of a feast.
#[derive(Component)]
pub struct Food(Morsel);

/// Eyes in a bush.
#[derive(Component)]
pub struct Glares {
    /// How far up they look.
    tilt: f32,
}

/// Floats over the floor.
#[derive(Component)]
pub struct Hovers {
    /// In seconds. Goes on while time stands still, or what appears just then would stay too small to be seen.
    age: f32,
}

#[derive(Component)]
pub struct Debris {
    velocity: Vec3,
    spin: Vec3,
    age: f32,
    size: Vec3,
}

/// One of the lights that take turns, and whether it has shadows.
#[derive(Component)]
pub struct Lamp(bool);

/// Whether there are eyes in this block, and it still stands.
fn looks_out(square: &boomboom_rules::Square) -> bool {
    square.has_eyes && matches!(ground_of(square, false), Ground::Block(_))
}

fn ground_of(square: &boomboom_rules::Square, is_feast: bool) -> Ground {
    match square.tile {
        // There is no water then, nor anything else that has to be told apart.
        Tile::Barrier if is_feast && !square.is_outside => Ground::Barrier(0),
        // What stands there belongs to the surroundings.
        _ if square.is_outside || matches!(square.terrain, Terrain::Deep | Terrain::Rock) => Ground::Floor,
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
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(rules) = &round.rules else { return };
    let stage = &mut *stage;
    let size = (rules.width, rules.height);
    let plenty = if settings.quality == Quality::High { 1.0 } else { 0.55 };
    let look = theme::look_of(rules);
    if stage.round != Some(round.number) || stage.size != size || stage.look != look {
        if let Some(root) = stage.root.take() {
            commands.entity(root).despawn();
        }
        fx.clear();
        // The round itself goes on afterwards, so the snow has not melted.
        let is_feast = rules.feast.is_some();
        let is_swapped = stage.round == Some(round.number) && stage.size == size && is_feast != stage.is_feast;
        let began = if is_swapped { stage.began } else { stage.clock };
        // Whatever is only there on some levels is not there now.
        let level = if is_feast { banquet::PLACE } else { rules.level } as usize;
        let mood = sky::mood_of(&kit.themes[look], rules, round.conditions);
        let shadows = mood.shadows(settings.quality, rules.people());
        let lamps = mood.lamps_with_shadows(shadows, rules.people());
        let outside = rules.squares().map(|(_, s)| s.is_outside).collect();
        let terrain = rules.squares().map(|(_, s)| if is_feast { Terrain::Land } else { s.terrain }).collect();
        *stage = Stage { round: Some(round.number), seed: round.seed(), level, look, outside, terrain, mood, shadows, lamps, size, is_feast, clock: stage.clock, began, dt: stage.dt, foes_clock: stage.foes_clock, ride: stage.ride, ..default() };
        surround(&mut commands, stage, &kit, rules, settings.quality, &mut meshes);
        let kit = &*kit;
        let empty = |_| Spot { ground: Ground::Floor, built: None, eyes: None, item: None, peel: None, floor: None, morsel: None, fire: 0, beam: None };
        stage.spots = (0..size.0 * size.1).map(empty).collect();
        stage.shuffled = rules.quake.as_ref().is_some_and(|q| q.shuffled);
        follow_tiles(&mut commands, stage, &mut fx, rules, kit, Arrival::Standing);
        follow_fire(&mut commands, stage, &mut fx, rules, kit, &round.spots(), plenty);
        if is_swapped {
            // Everybody becomes somebody else at that moment.
            for (_, spot) in rules.players.iter().zip(&round.spots().players).filter(|(p, _)| p.is_alive()) {
                let at = stage.place(*spot);
                for _ in 0..12 {
                    let away = fx.chance.direction();
                    fx.puff(at + Vec3::Y * 0.4 + away * 0.2, away * 1.2, 0.15, 0.6, 0.5);
                }
            }
        }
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
    follow_fire(&mut commands, stage, &mut fx, rules, &kit, &round.spots(), plenty);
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
    let theme = &kit.themes[stage.look];
    let moves = stage.spots.len() <= LARGE;
    for (i, (pos, square)) in rules.squares().enumerate() {
        let at = stage.middle(pos);
        let ground = ground_of(square, rules.feast.is_some());
        if ground != stage.spots[i].ground {
            let old = stage.spots[i].ground;
            if let Some(built) = stage.spots[i].built.take() {
                commands.entity(built).despawn();
                let burning = square.is_burning();
                if arrival == Arrival::Built {
                    // Claws are as good as fire.
                    let clawed = rules.wolf.as_ref().is_some_and(|w| w.is_on_board()) || rules.players.iter().any(|p| p.is_werewolf()) || rules.coop.is_some();
                    shatter(commands, stage, fx, kit, old, at, if burning || clawed { 1.0 } else { 0.4 });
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

        if looks_out(square) != stage.spots[i].eyes.is_some() {
            if let Some(old) = stage.spots[i].eyes.take() {
                commands.entity(old).despawn();
            }
            let curse = Some(square.block_look as usize % 3).filter(|_| rules.level == Level::Graveyard);
            stage.spots[i].eyes = looks_out(square).then(|| {
                if let Some(look) = curse {
                    let sign = solid(&kit.ideas.curses[look], &kit.ideas.cursed, Transform::from_translation(at));
                    return commands.spawn((Curse, sign, NotShadowCaster, ChildOf(root))).id();
                }
                // The trunk of a tree in front would hide them, so there they look over it.
                let is_hidden = rules.square(Pos::new(pos.x, pos.y - 1)).is_some_and(|s| s.tile == Tile::Barrier);
                let (from, tilt) = if is_hidden { (Vec3::new(0.0, 0.70, 0.16), -0.95) } else { (Vec3::new(0.0, 0.42, 0.40), -0.55) };
                let place = Transform::from_translation(at + from);
                commands.spawn((Glares { tilt }, solid(&kit.glare, &kit.glaring, place), NotShadowCaster, ChildOf(root))).id()
            });
        }

        // See [`super::perils`] for relics.
        let item = Some(square.item).filter(|item| has_card(item.kind));
        let is_same = match (item, &mut stage.spots[i].item) {
            (Some(item), Some(shown)) => shown.still_shows(item, rules.now),
            (item, shown) => item.is_none() && shown.is_none(),
        };
        if !is_same {
            if let Some(ShownItem { entity: old, .. }) = stage.spots[i].item.take() {
                commands.entity(old).despawn();
                if arrival != Arrival::Shuffled {
                    fx.burst(at + Vec3::Y * 0.4, 10, 2.5, if square.is_burning() { EMBER } else { Vec3::new(14.0, 14.0, 9.0) });
                }
            }
            stage.spots[i].item = item.map(|item| {
                let age = if arrival == Arrival::Built { 0.0 } else { 10.0 };
                let place = Transform::from_translation(at).with_scale(Vec3::ZERO);
                let mut entity = commands.spawn((Hovers { age }, place, Visibility::Inherited, ChildOf(root)));
                if item.kind == ItemKind::WerewolfHead {
                    entity.with_children(|parent| kit.pelt.trophy(parent));
                } else {
                    entity.insert((Mesh3d(kit.item(item.kind)), MeshMaterial3d(kit.art_lit.clone())));
                }
                ShownItem { kind: item.kind, since: item.since, seen: rules.now, entity: entity.id() }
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

        if Some(square.floor).filter(|f| *f != Floor::Whole) != stage.spots[i].floor.map(|f| f.0) {
            if let Some((_, old)) = stage.spots[i].floor.take() {
                commands.entity(old).despawn();
            }
            let look = (pos.x * 5 + pos.y * 3) as usize % 3;
            let shape = match square.floor {
                Floor::Whole => None,
                Floor::Cracked => Some(&kit.ideas.cracks[look]),
                Floor::Hole => Some(&kit.ideas.pits[look]),
            };
            stage.spots[i].floor = shape.map(|shape| {
                let entity = commands.spawn((solid(shape, &kit.ideas.dull, Transform::from_translation(at)), NotShadowCaster, ChildOf(root))).id();
                (square.floor, entity)
            });
            if let Some(grass) = stage.carpet.get(&i) {
                commands.entity(*grass).insert(if square.floor == Floor::Hole { Visibility::Hidden } else { Visibility::Inherited });
            }
            if arrival == Arrival::Built && square.floor == Floor::Hole {
                shatter(commands, stage, fx, kit, Ground::Barrier(0), at - Vec3::Y * 0.1, 0.5);
                stage.thump(0.5);
                for _ in 0..10 {
                    let away = fx.chance.direction() * Vec3::new(1.0, 0.3, 1.0);
                    fx.puff(at + away * 0.3 + Vec3::Y * 0.1, away * 0.7 + Vec3::Y * 0.7, 0.18, 0.9, 0.5);
                }
            }
        }
        // It crumbles under somebody's feet.
        if square.gives_way > 0 && fx.chance.unit() < stage.dt * 30.0 {
            let away = fx.chance.direction() * Vec3::new(1.0, 0.2, 1.0);
            fx.puff(at + away * 0.35 + Vec3::Y * 0.05, away * 0.5 + Vec3::Y * 0.6, 0.07, 0.6, 0.5);
        }

        if square.morsel != stage.spots[i].morsel.map(|p| p.0) {
            if let Some((_, old)) = stage.spots[i].morsel.take() {
                commands.entity(old).despawn();
                if rules.feast.is_some() {
                    fx.burst(at + Vec3::Y * 0.4, 5, 2.0, Vec3::new(16.0, 11.0, 4.0));
                }
            }
            stage.spots[i].morsel = square.morsel.map(|morsel| {
                let (mesh, material, place) = feast::serve(&kit.ideas, morsel == Morsel::Chili, at);
                (morsel, commands.spawn((Food(morsel), solid(&mesh, &material, place), NotShadowCaster, ChildOf(root))).id())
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
    let built = scenery::put(commands, root, model, Transform::from_translation(at).with_rotation(turn), moves, moves || ground == Ground::Hammered);
    let to = model.parts[0].at.translation.y;
    if arrival != Arrival::Standing {
        commands.entity(built).insert(Rises { from: Some(to - DEPTH), to, speed: if arrival == Arrival::Built { 9.0 } else { 3.0 } });
    }
    Some(built)
}

fn shatter(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, kit: &Kit, what: Ground, at: Vec3, force: f32) {
    let Some(root) = stage.root else { return };
    let rubble = &kit.themes[stage.look].rubble[match what {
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

#[allow(clippy::too_many_arguments)]
fn follow_fire(commands: &mut Commands, stage: &mut Stage, fx: &mut Fx, rules: &Rules, kit: &Kit, spots: &Spots, plenty: f32) {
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
        let holy = flames::is_holy(e.kind);
        // The fire itself comes from the middle, or from wherever it starts. See below.
        let size = flames::size(strength as f32);
        match e.shape {
            Shape::Cross => fx.explosion(at - Vec3::Y * 0.2 * (1.0 - size), 0.5 * size, seconds, holy),
            Shape::Horizontal => fx.aftermath(at, Vec3::X * 0.5, 0.40 * size, seconds, holy),
            Shape::Vertical => fx.aftermath(at, Vec3::Z * 0.5, 0.40 * size, seconds, holy),
        }
        if stage.has_wells() {
            flood::splash(stage, fx, i, plenty);
        }
        // Snow melts, and footprints with it.
        stage.tracks.melt(|print| (print - at).xz().abs().max_element() < 0.5);
        if e.kind == ExplosionKind::Angel {
            fx.burst(at, 6, 12.0, FROST);
        }
        stage.blast = (stage.blast + 0.12).min(1.0).max(if e.shape == Shape::Cross { 0.8 * size } else { 0.0 });
        let colour = if holy { HOLY } else { FIRE };
        // Eyes that are used to the dark need less of it.
        let strength = if e.shape == Shape::Cross { 105_000.0 } else { 30_000.0 } * if stage.mood.is_dark { 0.55 } else { 1.0 } * size;
        // From above the flames, or the ground right below would be nothing but white.
        let at = at + Vec3::Y * 0.5;
        stage.flare(at, colour, strength, seconds + 0.25, usize::from(plenty >= 1.0));
    }
    // The middle of a bomb keeps burning, too.
    for e in rules.explosions.iter().filter(|e| e.shape == Shape::Cross && e.strength > 0) {
        if fx.chance.unit() < 30.0 * stage.dt * plenty {
            let size = flames::size(e.strength as f32);
            let at = stage.middle(e.pos) + Vec3::Y * (0.2 + 0.2 * size);
            let away = fx.chance.direction();
            fx.lick(at, away, 1.5, 0.3 * size, 0.46 * size, flames::is_holy(e.kind));
        }
    }
    flames::burn(stage, fx, rules, spots, plenty);
}

/// The signs on the cursed stones swell and fade, and something rises from them. What there is to eat moves a little.
pub fn haunt(mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, mut signs: Query<&mut Transform, With<Curse>>, mut food: Query<(&Food, &mut Transform), Without<Curse>>) {
    let (t, dt) = (stage.clock, stage.dt);
    for mut place in &mut signs {
        let phase = place.translation.x * 1.3 + place.translation.z * 2.1;
        let beat = 0.5 + 0.5 * (t * 1.9 + phase).sin();
        // Stands out from the stone only while it is bright.
        place.scale = Vec3::new(1.0, 1.0, 1.0) + Vec3::new(0.0, 0.0, 0.012) * beat;
        let at = place.translation + Vec3::new(0.0, 0.55, 0.30);
        stage.shine_little(at, Vec3::new(0.10, 1.0, 0.25), 500.0 + 900.0 * beat, 1.9);
        if fx.chance.unit() < dt * 7.0 {
            let from = at + fx.chance.direction() * Vec3::new(0.30, 0.25, 0.12) - Vec3::Z * 0.12;
            fx.spark(from, Vec3::new(0.0, 0.9, 0.0), 1.1, 0.010, Vec3::new(1.2, 11.0, 2.6));
        }
    }
    for (food, mut place) in &mut food {
        if food.0 == Morsel::Candy {
            place.scale = Vec3::splat(feast::CANDY + 0.08 * (t * 3.0 + place.translation.x + place.translation.z).sin());
            continue;
        }
        place.rotation = Quat::from_rotation_x(-0.35) * Quat::from_rotation_y(t * 2.2);
        place.scale = Vec3::splat(1.45 + 0.12 * (t * 6.0).sin());
        stage.shine_little(place.translation + Vec3::new(0.0, 0.5, 0.5), Vec3::new(1.0, 0.45, 0.20), 3_500.0, 2.8);
        if fx.chance.unit() < dt * 14.0 {
            let off = fx.chance.direction() * 0.16;
            fx.spark(place.translation + off, off * 0.5 + Vec3::Y * 1.1, 0.6, 0.014, Vec3::new(20.0, 6.0, 1.0));
        }
    }
}

/// The eyes in the bushes blink now and then, and shine a little.
pub fn stare(mut stage: ResMut<Stage>, mut eyes: Query<(&Glares, &mut Transform)>) {
    let t = stage.clock;
    for (glares, mut place) in &mut eyes {
        let phase = place.translation.x * 1.7 + place.translation.z * 2.9;
        // Twice in a row every few seconds.
        let at = (t * 0.31 + phase).fract() / 0.31;
        let shut = |from: f32| 1.0 - ((at - from - 0.09).abs() / 0.09).min(1.0);
        let open = 1.0 - shut(0.0).max(shut(0.32));
        place.scale = Vec3::new(1.0, open.max(0.05), 1.0);
        // Looks around.
        let side = (t * 0.6 + phase * 3.0).sin() * 0.25;
        place.rotation = Quat::from_rotation_y(side) * Quat::from_rotation_x(glares.tilt);
        stage.shine_little(place.translation + Vec3::new(0.0, 0.05, 0.16), Vec3::new(1.0, 0.05, 0.02), 100.0 * open, 1.1);
    }
}

/// New blocks and pools come up, and items float.
pub fn move_blocks(
    stage: Res<Stage>,
    mut rising: Query<(&mut Rises, &mut Transform), Without<Hovers>>,
    mut hovering: Query<(&mut Hovers, &mut Transform), Without<Rises>>,
) {
    for (mut rises, mut place) in &mut rising {
        if let Some(from) = rises.from.take() {
            place.translation.y = from;
        }
        if place.translation.y < rises.to {
            place.translation.y = (place.translation.y + stage.dt * rises.speed).min(rises.to);
        }
    }
    for (mut hovers, mut place) in &mut hovering {
        hovers.age += stage.own_dt;
        let phase = place.translation.x * 0.9 + place.translation.z * 0.7;
        // Pops up a little too large, then settles.
        let grown = (hovers.age / 0.3).clamp(0.0, 1.0);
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
    round: Res<Round>,
    eye: Res<Eye>,
    mut lamps: Query<(&Lamp, &mut PointLight, &mut Transform)>,
) {
    let stage = &mut *stage;
    let (dt, t) = (stage.dt, stage.clock);
    // Those far outside the picture would take the lights away from the others.
    let near = round.rules.as_ref().map(|rules| eye.on_floor(rules));
    let is_far = |at: Vec3| near.is_some_and(|(middle, half)| ((at.xz() - middle).abs() - half).max_element() > 7.0);
    let lamp = kit.themes[stage.look].scenery.as_ref().and_then(|s| s.lamp.as_ref());
    let (colour, strength, is_flame) = lamp.map_or((FIRE, 60_000.0, true), |l| (l.colour, l.strength, l.flame));
    let rank = strength * stage.mood.lamps;
    for (i, at) in std::mem::take(&mut stage.torches).into_iter().enumerate() {
        stage.torches.push(at);
        if is_far(at) {
            continue;
        }
        let (mut at, mut strength) = (at, rank);
        if is_flame {
            let k = i as f32 * 1.7;
            fx.flame(at, Vec3::Y * 0.9, 0.2, dt);
            at.y += 0.6;
            // Only a little. Many of them together light up everything.
            strength *= 0.95 + 0.05 * (t * 7.0 + k).sin() * (t * 4.3 + k * 2.0).cos() + 0.02 * (t * 17.0 + k).sin();
        }
        let shadows = if i < stage.lamps { Shadows::Lamp } else { Shadows::Never };
        stage.glows.push(Glow { at, colour, strength, rank, fades: None, reach: REACH, shadows, is_new: false });
    }
    let mut claims = std::mem::take(&mut stage.claims);
    claims.resize(stage.shadows, Claim::default());
    let is_first = stage.age() < 0.1;
    let shares = share_shadows(&mut claims, &mut stage.glows, dt, is_first);
    stage.claims = claims;
    // Those with shadows, and what is left of them for the others.
    let part = |glow: &Glow, share: f32| (glow.at, glow.colour, glow.strength * share, glow.reach, glow.fades.is_some());
    let mut with_shadows = shares.iter().map(|found| found.map(|(i, share)| part(&stage.glows[i], share)));
    let left = |i: usize| 1.0 - shares.iter().flatten().find(|(other, _)| *other == i).map_or(0.0, |(_, share)| *share);
    let mut without = stage.glows.iter().enumerate().map(|(i, g)| (left(i), g)).filter(|(left, _)| *left > 0.0).map(|(left, g)| part(g, left));
    for (lamp, mut light, mut place) in &mut lamps {
        let Some((at, colour, strength, reach, is_fire)) = (if lamp.0 { with_shadows.next().flatten() } else { without.next() }) else {
            // Far from everything, so that there are no shadows to be drawn.
            (light.intensity, light.range, place.translation) = (0.0, 0.1, Vec3::NEG_Y * 50.0);
            continue;
        };
        (light.intensity, light.range) = (strength, reach);
        // Large flames are no points when they are mirrored in a wet floor.
        light.radius = if is_fire { 0.35 } else { 0.0 };
        light.color = Color::linear_rgb(colour.x, colour.y, colour.z);
        place.translation = at;
    }
    fx.lights.clear();
    // The last few count less and less, or smoke would flicker as they change.
    let weight = |i: usize| ((32 - i) as f32 / 8.0).min(1.0);
    fx.lights.extend(stage.glows.iter().take(32).enumerate().map(|(i, g)| (g.at, g.colour * (g.strength * weight(i) / 9000.0))));
    stage.glows.retain_mut(|glow| {
        let Some(seconds) = glow.fades else { return false };
        glow.is_new = false;
        glow.strength *= (-dt * 2.5 / seconds).exp();
        glow.rank = glow.strength;
        // So weak that nobody sees it go.
        glow.strength > 250.0
    });
}

/// Sorts all lights by how much they matter, and decides which of them have shadows. Whoever has one keeps it for as
/// long as possible, and they come and go gradually. For every claim, this gives which light it is for and its share.
fn share_shadows(claims: &mut [Claim], glows: &mut [Glow], dt: f32, is_first: bool) -> Vec<Option<(usize, f32)>> {
    // Those who are equal keep their order.
    let class = |g: &Glow| (g.shadows as u8).min(Shadows::IfStrong as u8);
    glows.sort_by(|a, b| class(a).cmp(&class(b)).then(b.rank.total_cmp(&a.rank)));

    let mut owner: Vec<Option<usize>> = vec![None; glows.len()];
    let mut found = vec![None; claims.len()];
    for (k, claim) in claims.iter_mut().enumerate() {
        let Some(last) = claim.at else { continue };
        let is_there = |i: &usize| owner[*i].is_none() && glows[*i].shadows != Shadows::Never && glows[*i].at.distance(last) < SAME_LIGHT;
        let near = (0..glows.len()).filter(is_there).min_by(|a, b| glows[*a].at.distance(last).total_cmp(&glows[*b].at.distance(last)));
        match near {
            Some(i) => (owner[i], found[k], claim.at) = (Some(k), Some(i), Some(glows[i].at)),
            None => *claim = Claim::default(),
        }
    }
    let mut wanted: Vec<usize> = (0..glows.len()).filter(|i| glows[*i].shadows != Shadows::Never).collect();
    let value = |i: usize| glows[i].rank * if owner[i].is_some() { SHADOW_STICKS } else { 1.0 };
    wanted.sort_by(|a, b| class(&glows[*a]).cmp(&class(&glows[*b])).then(value(*b).total_cmp(&value(*a))));
    wanted.truncate(claims.len());

    let step = dt / SHADOW_COMES;
    for (claim, found) in claims.iter_mut().zip(&mut found) {
        let Some(i) = *found else { continue };
        claim.share = (claim.share + if wanted.contains(&i) { step } else { -step }).clamp(0.0, 1.0);
        if claim.share == 0.0 && !wanted.contains(&i) {
            (*claim, *found) = (Claim::default(), None);
        }
    }
    for i in wanted.into_iter().filter(|i| owner[*i].is_none()) {
        let Some(k) = claims.iter().position(|c| c.at.is_none()) else { break };
        let share = if is_first || glows[i].is_new { 1.0 } else { step.min(1.0) };
        (claims[k], found[k]) = (Claim { at: Some(glows[i].at), share }, Some(i));
    }
    found.into_iter().zip(claims).map(|(i, claim)| i.map(|i| (i, claim.share))).collect()
}

/// Everything around the board, and the ground.
fn surround(commands: &mut Commands, stage: &mut Stage, kit: &Kit, rules: &Rules, quality: Quality, meshes: &mut Assets<Mesh>) {
    let root = commands.spawn((Belongs, Transform::default())).id();
    stage.root = Some(root);
    let theme = &kit.themes[stage.look];
    // Each of its areas, where the board is no rectangle.
    let land = theme.scenery.as_ref().and_then(|s| s.land.as_ref());
    let mut fitted = theme.scenery.as_ref().and_then(|s| s.fit).map(|fit| fit(rules)).unwrap_or_default();
    let made: Vec<Placed> = std::mem::take(&mut fitted.pieces).into_iter().map(|p| p.with_own(|m| kit.model(m, meshes))).collect();
    let relief = land.map(|land| Relief::new(rules, land, &fitted));
    let shore = relief.as_ref().filter(|_| (4.0..6.0).contains(&kit.grounds[stage.look][1].look.x)).map(Relief::shore);
    let areas = relief.as_ref().map(Relief::meshes).or_else(|| rules.coop.as_ref().map(|c| {
        let all = [Some(c.field()), Some(c.start()), c.exit()].into_iter().flatten();
        let rects: Vec<Rect> = all.map(|a| Rect::new(a.from.x as f32, a.from.y as f32, a.to.x as f32 + 1.0, a.to.y as f32 + 1.0)).collect();
        expedition::floors(stage, &rects, theme.scenery.as_ref().map_or(0.2, |s| s.gap))
    }));
    // The temple stands in water.
    let (floor, drop) = theme.scenery.as_ref().map_or((stage.half() + 0.16, 0.34), |s| (stage.half() + s.gap, s.drop));
    let (on, off) = (theme.floor.clone(), theme.ground.clone());
    let trail = stage.has_snow().then(|| kit.track.clone());
    commands.queue(move |world: &mut World| {
        // Of the size of the board, so made for each round.
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let near: Vec<_> = areas.unwrap_or_else(|| vec![super::make::ground(floor, 4.0)]).into_iter().map(|mesh| meshes.add(mesh)).collect();
        let far = meshes.add(super::make::ground(floor * 4.0 + 40.0, 4.0));
        for near in near {
            world.spawn((Mesh3d(near), MeshMaterial3d(on.clone()), Transform::default(), ChildOf(root)));
        }
        if let Some((map, half)) = shore {
            let map = world.resource_mut::<Assets<Image>>().add(map);
            world.resource_mut::<Stage>().shore = Some((map, half));
        }
        let trail = trail.map(|material| (world.resource_mut::<Assets<Mesh>>().add(tracks::mesh(&[])), material));
        world.spawn((Mesh3d(far), MeshMaterial3d(off), Transform::from_xyz(0.0, -drop, 0.0), ChildOf(root)));
        if let Some((mesh, material)) = trail {
            world.spawn((Trail, Mesh3d(mesh), MeshMaterial3d(material), NoFrustumCulling, NotShadowCaster, ChildOf(root)));
        }
    });
    match &theme.scenery {
        Some(s) if rules.coop.is_some() || land.is_some() => {
            if let Some(land) = land {
                land::furnish(commands, stage, root, rules, land);
            }
            let pieces: Vec<Placed<&Model>> = s.pieces.iter().chain(&made).map(|p| p.with(&p.model)).chain(theme::apart(&fitted.spots).into_iter().map(|p| p.with(&s.stock[p.model]))).collect();
            expedition::surround(commands, stage, root, s, &pieces, relief.as_ref(), stage.seed, quality);
        }
        Some(s) => scenery::surround(commands, stage, root, s, stage.seed, quality),
        None => terrace(commands, stage, kit, root, floor),
    }
    // Those in the middle of the board first, as they reach the most of it.
    stage.torches.sort_by(|a, b| a.x.abs().total_cmp(&b.x.abs()));
    if let Some(critters) = theme.critters {
        critters::spawn(commands, stage, kit, root, critters);
    }
    commands.insert_resource(PointLightShadowMap { size: if quality == Quality::High { 1024 } else { 512 } });
    for k in 0..stage.shadows + LIGHTS[quality as usize] {
        let has_shadows = k < stage.shadows;
        let light = PointLight { intensity: 0.0, range: 0.1, radius: 0.0, shadow_maps_enabled: has_shadows, ..default() };
        commands.spawn((Lamp(has_shadows), light, Transform::from_xyz(0.0, -50.0, 0.0), ChildOf(root)));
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
    fn items_stay_the_same_while_time_stands_still() {
        use boomboom_rules::Item;
        let item = |kind, since| Item { since, ..Item::new(kind, 0) };
        let mut shown = ShownItem { kind: ItemKind::Bomb, since: 1_000, seen: 1_500, entity: Entity::PLACEHOLDER };
        assert!(shown.still_shows(item(ItemKind::Bomb, 1_000), 1_520));
        // Everything that has happened moves along with the clock.
        assert!((1..300).all(|k| shown.still_shows(item(ItemKind::Bomb, 1_000 + 15 * k), 1_520 + 15 * k)));
        assert!(!shown.still_shows(item(ItemKind::Bomb, 6_010), 6_020), "another one of the same kind");
        assert!(!shown.still_shows(item(ItemKind::Power, 6_010), 6_025));
    }

    fn glow(x: f32, strength: f32, shadows: Shadows) -> Glow {
        Glow { at: Vec3::X * x, colour: FIRE, strength, rank: strength, fades: None, reach: REACH, shadows, is_new: false }
    }

    #[test]
    fn shadows_come_and_go_gradually() {
        let mut claims = [Claim::default(); 2];
        let mut last: Vec<(f32, f32)> = vec![];
        // Four bombs whose fuses get brighter one after the other, and one that goes off.
        for frame in 0..600 {
            let t = frame as f32 / 60.0;
            let mut glows: Vec<Glow> = (0..4).map(|k| glow(k as f32 * 3.0, 2500.0 + 5000.0 * ((t - k as f32) / 3.0).fract().max(0.0), Shadows::IfStrong)).collect();
            if (300..330).contains(&frame) {
                glows.push(glow(20.0, 100_000.0, Shadows::IfStrong));
            }
            let shares = share_shadows(&mut claims, &mut glows, 1.0 / 60.0, frame == 0);
            assert!(shares.len() == 2 && shares.iter().flatten().all(|(i, share)| *i < glows.len() && (0.0..=1.0).contains(share)));
            let now: Vec<(f32, f32)> = shares.iter().flatten().map(|(i, share)| (glows[*i].at.x, *share)).collect();
            for (x, share) in now.iter().filter(|_| frame > 0) {
                let before = last.iter().find(|l| l.0 == *x).map_or(0.0, |l| l.1);
                assert!((share - before).abs() < 0.09, "frame {frame}: {before} to {share}");
            }
            if (320..330).contains(&frame) {
                assert!(now.iter().any(|(x, share)| *x == 20.0 && *share > 0.3), "the explosion has one: {now:?}");
            }
            last = now;
        }
    }

    #[test]
    fn a_large_blaze_leaves_lights_for_the_torches() {
        let mut stage = Stage::default();
        for quality in 0..2 {
            stage.glows.clear();
            for k in 0..500 {
                stage.flare(Vec3::new((k % 21) as f32, 0.5, (k / 21) as f32), FIRE, 30_000.0, 0.5, quality);
            }
            assert!(stage.glows.len() <= FIRES[quality] && stage.glows.len() > FIRES[quality] / 2, "{}", stage.glows.len());
            // A small one is not all in one place.
            stage.glows.clear();
            (0..9).for_each(|k| stage.flare(Vec3::X * k as f32, FIRE, 30_000.0, 0.5, quality));
            assert!((3..=6).contains(&stage.glows.len()), "{}", stage.glows.len());
        }
    }

    #[test]
    fn turns_the_short_way() {
        assert!((turn_between(PI * 0.9, -PI * 0.9) - PI * 0.2).abs() < 1e-5);
        assert!((turn_between(0.0, -PI / 2.0) + PI / 2.0).abs() < 1e-5);
    }
}
