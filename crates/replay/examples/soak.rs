//! `cargo run --release -p boomboom-replay --example soak -- [ROUNDS] [LEVEL]`: lets "Hard" bots play co-op levels and arenas, and looks
//! for whatever should not happen after every step: enemies inside of something, or that stand around and do nothing, people
//! who are stuck, items that nobody can get to, and stages that never end.

use boomboom_rules::{Bots, Brain, Config, ItemKind, Level, Offset, PlayerInput, Pos, Skill, Terrain, Tile, World};
use std::collections::BTreeMap;

/// How often it happened, and an example of it: players, seed, second and place.
type Oddities = BTreeMap<String, (u32, String)>;

const IDLE_MS: i64 = 9_000;
const STUCK_MS: i64 = 20_000;
const LONG_MS: i64 = 400_000;

/// Since when something has been in the same place, and how often it had attacked then.
type Watch = BTreeMap<u32, (Pos, Offset, i64, u32)>;

struct Round {
    level: Level,
    players: usize,
    size: (i32, i32),
    seed: u64,
    found: Oddities,
}

struct End {
    level: Level,
    is_won: bool,
    seconds: i64,
    /// How often the weapon of the level was used.
    shots: u32,
}

impl Round {
    fn note(&mut self, world: &World, what: String, at: Pos) {
        let stage = world.coop.as_ref().map_or(1, |c| c.stage + 1);
        let example = format!("{} players, {}x{}, seed {}, {} s, at {},{}", self.players, world.width, world.height, self.seed, world.now / 1000, at.x, at.y);
        self.found.entry(format!("{:?} {stage}: {what}", self.level)).or_insert((0, example)).0 += 1;
    }

    fn look(&mut self, world: &World, watch: &mut Watch, people: &mut [(Pos, i64)]) {
        let now = world.now;
        for n in &world.npcs {
            let Some(sq) = world.square(n.pos) else { return self.note(world, format!("{:?} beyond the board", n.kind), n.pos) };
            let is_held = n.is_entering(now) || n.is_iced(now) || n.is_slipping(now) || n.fallen.is_some() || n.bubbled.is_some();
            let seen = watch.entry(n.id).or_insert((n.pos, n.offset, now, n.attacks));
            if (seen.0, seen.1, seen.3) != (n.pos, n.offset, n.attacks) || is_held {
                *seen = (n.pos, n.offset, now, n.attacks);
            }
            if now - seen.2 == IDLE_MS {
                self.note(world, format!("{:?} does nothing", n.kind), n.pos);
            }
            // Whatever flies may be anywhere.
            let is_inside = !n.kind.flies() && (sq.is_outside || sq.tile != Tile::Empty);
            if is_inside && !n.is_entering(now) && n.offset == Offset::default() && now % 1_000 == 0 {
                self.note(world, format!("{:?} inside of {:?} {:?}{}", n.kind, sq.tile, sq.terrain, if sq.is_outside { ", outside" } else { "" }), n.pos);
            }
        }
        for (i, p) in world.players.iter().enumerate().filter(|(_, p)| p.is_alive()) {
            if (p.pos, true) != (people[i].0, true) || p.is_boss() {
                people[i] = (p.pos, now);
            }
            if now - people[i].1 == STUCK_MS {
                self.note(world, format!("Player stands still, health {}", if p.health > 0 { "left" } else { "gone" }), p.pos);
            }
            if world.square(p.pos).is_none_or(|s| s.is_outside || s.tile == Tile::Barrier) && now % 1_000 == 0 {
                self.note(world, "Player inside of something".into(), p.pos);
            }
        }
        if now % 1_000 == 0 {
            for (p, s) in world.squares().filter(|(_, s)| s.item.kind != ItemKind::None && (s.is_outside || s.tile == Tile::Barrier || s.terrain == Terrain::Deep)) {
                self.note(world, format!("{:?} where nobody gets", s.item.kind), p);
            }
            for s in world.shots.iter().filter(|s| now - s.since > 12_000) {
                self.note(world, format!("{:?} flies on and on", s.kind), s.pos);
            }
        }
    }

    fn play(mut self) -> (Oddities, End) {
        let bots = (1..self.players).fold(Bots::default(), |b, i| b.with(i, Skill::Hard));
        let mut world = World::new(Config { level: self.level, players: self.players, width: self.size.0, height: self.size.1, smooth: true, bots, ..Config::default() }, self.seed);
        let mut brains: Vec<Brain> = (0..self.players).map(|i| Brain::bot(self.seed * 100 + i as u64, Skill::Hard)).collect();
        let (mut watch, mut people, mut stage, mut since) = (Watch::new(), vec![(Pos::new(0, 0), 0); 16], 0, 0);
        while !world.is_over() && world.now < 1_200_000 {
            let inputs: Vec<PlayerInput> = brains.iter_mut().enumerate().map(|(i, b)| b.play(&world, i)).collect();
            world.step(&inputs);
            let at = world.coop.as_ref().map_or(0, |c| c.stage);
            if at != stage {
                (stage, since) = (at, world.now);
                watch.clear();
                people.iter_mut().for_each(|p| p.1 = world.now);
            }
            if world.now - since == LONG_MS {
                self.note(&world, "takes very long".into(), Pos::new(0, 0));
            }
            // Everything stands still while a stopwatch runs, or somebody has a feast.
            if world.feast.is_some() || world.stopwatch.is_some() {
                watch.values_mut().for_each(|w| w.2 = world.now);
                people.iter_mut().for_each(|p| p.1 = world.now);
                continue;
            }
            self.look(&world, &mut watch, &mut people);
        }
        let is_won = world.coop.as_ref().map_or(world.winner().is_some(), |c| c.outcome.is_some_and(|o| o.is_won));
        (self.found, End { level: self.level, is_won, seconds: world.now / 1000, shots: world.level.relic().map_or(0, |r| world.tally.players.iter().map(|p| u32::from(p.used[r as usize])).sum()) })
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let rounds: u64 = words.first().and_then(|w| w.parse().ok()).unwrap_or(2);
    let is_wanted = |l: &Level| (l.is_coop() || l.is_arena()) && words.get(1).is_none_or(|w| format!("{l:?}") == *w);
    let list: Vec<(Level, usize, u64)> = Level::ALL.into_iter().filter(is_wanted).flat_map(|l| [2, 4, 8].into_iter().flat_map(move |p| (0..rounds).map(move |s| (l, p, s + 700)))).collect();
    let sizes = [(21, 11), (13, 13), (31, 15), (15, 23)];
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mine = std::iter::from_fn(|| list.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        mine.map(|(level, players, seed)| Round { level: *level, players: *players, size: sizes[*seed as usize % sizes.len()], seed: *seed, found: Oddities::new() }.play()).collect::<Vec<_>>()
    };
    let done: Vec<(Oddities, End)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..12).map(|_| s.spawn(work)).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    let mut all = Oddities::new();
    for (what, (count, example)) in done.iter().flat_map(|(found, _)| found) {
        all.entry(what.clone()).or_insert((0, example.clone())).0 += count;
    }
    for level in Level::ALL {
        let mut ends: Vec<&End> = done.iter().map(|(_, end)| end).filter(|e| e.level == level).collect();
        if !ends.is_empty() {
            ends.sort_by_key(|e| e.seconds);
            let (won, shots) = (ends.iter().filter(|e| e.is_won).count(), ends.iter().map(|e| e.shots).sum::<u32>() / ends.len() as u32);
            println!("{level:?}: {won} of {} won, {} s, at most {} s, weapon used {shots} times", ends.len(), ends[ends.len() / 2].seconds, ends[ends.len() - 1].seconds);
        }
    }
    all.iter().for_each(|(what, (count, example))| println!("{count:>5}  {what}   ({example})"));
}
