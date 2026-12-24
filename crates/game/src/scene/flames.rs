//! Fire that comes out of somewhere and runs along the board: out of a bomb to all four sides, or out
//! of a can of hairspray. The rules only know which tiles burn; here they become flames again.

use super::{
    fx::{Fx, Ribbon},
    stage::{Stage, heading},
};
use crate::round::Spots;
use bevy::prelude::*;
use boomboom_rules::{Dir, Explosion, ExplosionKind, MAX_STRENGTH, Pos, Shape, World as Rules};

/// Where a flame comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    Bomb,
    Player(usize),
    /// It just is there, from one end to the other.
    Nothing,
}

/// Burning tiles in a row, one after another.
#[derive(Clone, PartialEq, Debug)]
struct Run {
    /// The tile before the first one that burns.
    origin: Pos,
    dir: Dir,
    tiles: i32,
    /// Of the strongest of them, and of each.
    strength: i32,
    each: Vec<i32>,
    is_holy: bool,
    source: Source,
}

fn is_along(shape: Shape, dir: Dir) -> bool {
    shape == if dir.is_vertical() { Shape::Vertical } else { Shape::Horizontal }
}

pub fn is_holy(kind: ExplosionKind) -> bool {
    matches!(kind, ExplosionKind::Angel | ExplosionKind::Blue | ExplosionKind::Aura)
}

/// Collects what burns in this direction, tile by tile.
fn walk(all: &[Explosion], is_done: &mut [bool], origin: Pos, dir: Dir, most: i32, source: Source) -> Run {
    let mut run = Run { origin, dir, tiles: 0, strength: 0, each: vec![], is_holy: false, source };
    let mut at = origin + dir;
    while run.tiles < most
        && let Some(i) = (0..all.len()).find(|i| !is_done[*i] && all[*i].pos == at && is_along(all[*i].shape, dir))
    {
        is_done[i] = true;
        run.each.push(all[i].strength);
        run = Run { tiles: run.tiles + 1, strength: run.strength.max(all[i].strength), is_holy: is_holy(all[i].kind), ..run };
        at = at + dir;
    }
    run
}

/// Finds out which burning tiles belong together.
fn runs(rules: &Rules) -> Vec<Run> {
    let all = &rules.explosions;
    let mut runs = vec![];
    let mut is_done: Vec<bool> = all.iter().map(|e| e.kind == ExplosionKind::Laser || e.strength <= 0).collect();

    // Those of a bomb come right after its middle, one arm after another.
    for (i, middle) in all.iter().enumerate().filter(|(_, e)| e.shape == Shape::Cross) {
        is_done[i] = true;
        let mut arms = Dir::ALL.map(|dir| Run { origin: middle.pos, dir, tiles: 0, strength: 0, each: vec![], is_holy: is_holy(middle.kind), source: Source::Bomb });
        for (e, is_done) in all.iter().zip(&mut is_done).skip(i + 1) {
            // The blast of a bomb goes on for a while where there are no flames any more.
            if e.strength <= 0 {
                continue;
            }
            let next = |arm: &Run| (0..=arm.tiles).fold(arm.origin, |pos, _| pos + arm.dir);
            let Some(arm) = arms.iter_mut().find(|arm| e.kind == middle.kind && is_along(e.shape, arm.dir) && e.pos == next(arm)) else { break };
            (arm.tiles, arm.strength) = (arm.tiles + 1, arm.strength.max(e.strength));
            arm.each.push(e.strength);
            *is_done = true;
        }
        runs.extend(arms.into_iter().filter(|arm| arm.tiles > 0));
    }

    // Whoever sprays stands still and looks along the flame.
    if all.iter().any(|e| e.kind == ExplosionKind::Flamethrower) {
        for (i, p) in rules.players.iter().enumerate().filter(|(_, p)| p.is_frozen(rules.now)) {
            runs.push(walk(all, &mut is_done, p.pos, p.facing, 4, Source::Player(i)));
        }
    }
    // Whatever is left starts at its far or left end.
    for (i, e) in all.iter().enumerate() {
        let dir = if e.shape == Shape::Vertical { Dir::Down } else { Dir::Right };
        while !is_done[i] {
            let mut origin = e.pos + dir.opposite();
            while all.iter().zip(&is_done).any(|(other, is_done)| other.pos == origin && other.shape == e.shape && !is_done) {
                origin = origin + dir.opposite();
            }
            runs.push(walk(all, &mut is_done, origin, dir, i32::MAX, Source::Nothing));
        }
    }
    runs.retain(|run| run.tiles > 0);
    runs
}

/// A flame as it is shown. It shoots out, burns, and draws back or breaks off in the end.
pub struct Jet {
    key: (Pos, Dir, bool),
    from: Vec3,
    along: Vec3,
    /// How far it has to reach, how far it does, and where it starts by now.
    reach: f32,
    length: f32,
    tail: f32,
    /// At its narrow and at its wide end, if it is as strong as can be.
    wide: [f32; 2],
    /// How large it is at each tile, from 0 to 1.
    sizes: Vec<f32>,
    /// The first of them is this far from where it starts.
    first: f32,
    power: f32,
    is_spray: bool,
    is_holy: bool,
    seed: f32,
    burns: bool,
}

/// In tiles per second. Long ones are faster, as all of their tiles are deadly at once.
const SHOOTS: f32 = 42.0;
const LONGEST_WAY: f32 = 0.15;
const DRAWS_BACK: f32 = 20.0;

impl Jet {
    /// From 0 to 1, that far from where it starts.
    fn size(&self, at: f32) -> f32 {
        let last = self.sizes.len() - 1;
        let k = (at - self.first).clamp(0.0, last as f32);
        let i = (k as usize).min(last.saturating_sub(1));
        self.sizes[i].lerp(self.sizes[(i + 1).min(last)], k - i as f32)
    }
    fn width(&self, at: f32) -> f32 {
        self.wide[0].lerp(self.wide[1], (at / 2.4).clamp(0.0, 1.0).powf(0.7)) * self.size(at)
    }
}

/// How large flames look, compared to the largest. Weak ones hurt less, so everybody should be able to
/// tell them from strong ones.
pub fn size(strength: f32) -> f32 {
    0.14 + 0.86 * (strength / MAX_STRENGTH as f32).clamp(0.0, 1.0).powf(0.75)
}

pub fn burn(stage: &mut Stage, fx: &mut Fx, rules: &Rules, spots: &Spots, plenty: f32) {
    let dt = stage.dt;
    let mut jets = std::mem::take(&mut stage.jets);
    jets.iter_mut().for_each(|jet| jet.burns = false);
    for run in if rules.explosions.is_empty() { vec![] } else { runs(rules) } {
        let ahead = heading(run.dir);
        let is_spray = matches!(run.source, Source::Player(_));
        let from = match run.source {
            Source::Bomb => stage.middle(run.origin),
            Source::Player(i) => stage.place(spots.players[i]) + ahead * 0.36,
            Source::Nothing => stage.middle(run.origin) + ahead * 0.5,
        } + Vec3::Y * if is_spray { 0.50 } else { 0.40 };
        let to = stage.middle(run.origin) + ahead * (run.tiles as f32 + 0.44) + Vec3::Y * 0.38;
        let key = (run.origin, run.dir, is_spray);
        let index = jets.iter().position(|jet| jet.key == key).unwrap_or_else(|| {
            let wide = match run.source {
                Source::Bomb => [0.44, 0.38],
                Source::Player(_) => [0.045, 0.42],
                Source::Nothing => [0.50, 0.50],
            };
            let seed = fx.chance.range(0.0, 60.0);
            jets.push(Jet { key, from, along: ahead, reach: 0.0, length: 0.0, tail: 0.0, wide, sizes: vec![], first: 0.0, power: 1.0, is_spray, is_holy: run.is_holy, seed, burns: true });
            jets.len() - 1
        });
        let jet = &mut jets[index];
        let way = to - from;
        (jet.from, jet.along, jet.reach) = (from, way.normalize_or(ahead), way.length());
        (jet.burns, jet.tail) = (true, 0.0);
        let wanted = 0.62 + 0.38 * run.strength as f32 / 8.0;
        jet.power += (wanted - jet.power) * (1.0 - (-dt * 22.0).exp());
        jet.first = (stage.middle(run.origin) + ahead - from).dot(ahead);
        jet.sizes.resize(run.each.len(), 0.0);
        for (now, strength) in jet.sizes.iter_mut().zip(&run.each) {
            let wanted = size(*strength as f32);
            *now = if *now == 0.0 { wanted } else { *now + (wanted - *now) * (1.0 - (-dt * 22.0).exp()) };
        }
    }
    jets.retain_mut(|jet| {
        let before = jet.length;
        if jet.length < jet.reach {
            jet.length = (jet.length + SHOOTS.max(jet.reach / LONGEST_WAY) * dt).min(jet.reach);
        } else {
            jet.length = (jet.length - DRAWS_BACK * dt).max(jet.reach);
        }
        if !jet.burns {
            jet.power *= (-dt * 9.0).exp();
            // Nothing comes out of the can any more, but what has flies on.
            jet.tail += if jet.is_spray { 13.0 * dt } else { 0.0 };
        }
        if jet.power < 0.12 || jet.tail >= jet.length {
            return false;
        }
        // Many where it has just arrived, then as many as go out.
        let many = ((jet.length - before).max(0.0) * 3.5 + (jet.length - jet.tail) * 24.0 * dt * jet.power * if jet.burns { 1.0 } else { 0.0 }) * plenty;
        let many = many as usize + usize::from(fx.chance.unit() < many.fract());
        let flow = if jet.is_spray { 9.0 } else { 4.5 };
        for _ in 0..many {
            let at = fx.chance.range(jet.tail, jet.length);
            fx.lick(jet.from + jet.along * at, jet.along, flow, jet.length + 0.12 - at, jet.width(at), jet.is_holy);
        }
        fx.ribbons.push(Ribbon {
            from: jet.from + jet.along * jet.tail,
            to: jet.from + jet.along * jet.length,
            narrow: if jet.is_spray { jet.wide[0].lerp(jet.wide[1], (jet.tail / 2.4).min(1.0).powf(0.7)) / jet.wide[1] } else { 1.0 },
            wide: outline(jet),
            power: jet.power,
            seed: jet.seed,
            is_spray: jet.is_spray,
            is_holy: jet.is_holy,
        });
        true
    });
    stage.jets = jets;
}

/// Its width at the middle of each tile and at both ends, with places from 0 to 1.
fn outline(jet: &Jet) -> Vec<(f32, f32)> {
    let long = jet.length - jet.tail;
    let between = (0..jet.sizes.len()).map(|i| jet.first + i as f32).filter(|at| *at > jet.tail + 0.05 && *at < jet.length - 0.05);
    let places = std::iter::once(jet.tail).chain(between).chain([jet.length]);
    // The shader has a spray grow by itself.
    places.map(|at| ((at - jet.tail) / long, if jet.is_spray { jet.wide[1] * jet.size(at) } else { jet.width(at) })).collect()
}

/// Whether every tile that burns is part of exactly one of them.
#[cfg(test)]
pub fn has_all(rules: &Rules) -> bool {
    let burning = rules.explosions.iter().filter(|e| e.kind != ExplosionKind::Laser && e.shape != Shape::Cross && e.strength > 0).count();
    runs(rules).iter().map(|run| run.tiles as usize).sum::<usize>() == burning
}

#[cfg(test)]
mod tests {
    use super::*;
    use boomboom_rules::{Config, ItemKind, Level, PlayerInput};

    fn first_fire(change: impl Fn(&mut Rules), input: PlayerInput) -> (Rules, Vec<Run>) {
        let mut rules = Rules::new(Config { width: 13, height: 9, players: 2, level: Level::Temple, veteran: false, smooth: false, experiments: Default::default(), rates: Default::default(), bots: Default::default() }, 5);
        change(&mut rules);
        for _ in 0..2000 {
            rules.step(&[input, PlayerInput::default()]);
            if !rules.explosions.is_empty() {
                let found = runs(&rules);
                return (rules, found);
            }
        }
        panic!("nothing burns");
    }

    #[test]
    fn a_bomb_burns_from_its_middle() {
        let (rules, found) = first_fire(|r| r.players[0].power = 4, PlayerInput { bomb: true, ..default() });
        // From the corner there are only two ways.
        let mut dirs: Vec<Dir> = found.iter().map(|run| run.dir).collect();
        dirs.sort_by_key(|dir| *dir as u8);
        assert_eq!(dirs, [Dir::Down, Dir::Right]);
        assert!(found.iter().all(|run| run.origin == rules.explosions[0].pos && run.source == Source::Bomb), "{found:?}");
        assert!(has_all(&rules));
    }

    #[test]
    fn hairspray_burns_from_the_player() {
        let spray = |r: &mut Rules| {
            r.players[0].facing = Dir::Right;
            r.players[0].item.kind = ItemKind::Flamethrower;
            r.players[0].item.charges = 2;
        };
        let (rules, found) = first_fire(spray, PlayerInput { use_item: true, ..default() });
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].origin, found[0].dir, found[0].source), (rules.players[0].pos, Dir::Right, Source::Player(0)));
        assert!(has_all(&rules));
    }
}
