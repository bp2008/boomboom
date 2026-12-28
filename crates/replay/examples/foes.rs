//! `cargo run --release -p boomboom-replay --example foes -- FILE...`: what the enemies on each stage of recorded co-op
//! rounds got done. Of each kind: how many came, how long they lived, how often they attacked, how far they walked, how
//! long the laziest one stood still, and what they took from the players. Then what else hurt those.
//!
//! With `-- bots LEVEL PLAYERS ROUNDS` instead of files, "Hard" bots play as many rounds, and it is all of them together.

use boomboom_replay::{Place, Replay};
use boomboom_rules::{Bots, Brain, Config, Level, NpcKind, Offset, PlayerInput, Pos, Skill, TICK_MS, World};
use std::collections::BTreeMap;

#[derive(Default)]
struct Kind {
    came: u32,
    lived: i64,
    walked: u32,
    attacks: u32,
    idle: i64,
    hits: u32,
    damage: i32,
}

/// One of them, while it is there.
struct Life {
    kind: NpcKind,
    at: (Pos, Offset),
    moved: i64,
    attacks: u32,
}

#[derive(Default)]
struct Stage {
    kinds: BTreeMap<String, Kind>,
    others: BTreeMap<String, (u32, i32)>,
    lasted: i64,
    deaths: u32,
}

fn is_beside(a: Pos, b: Pos) -> bool {
    (a.x - b.x).abs().max((a.y - b.y).abs()) <= 1
}

/// What it most likely was that hurt somebody there in the last step.
fn cause(before: &World, world: &World, at: Pos) -> Result<String, String> {
    let has_struck = |n: &&boomboom_rules::Npc| before.npcs.iter().any(|b| b.id == n.id && b.attacks < n.attacks) && is_beside(n.pos, at);
    if let Some(shot) = before.shots.iter().find(|s| s.is_hostile() && is_beside(s.pos, at) && !world.shots.iter().any(|t| t.id == s.id)) {
        return Err(format!("{:?}", shot.kind));
    }
    if let Some(n) = world.npcs.iter().find(has_struck) {
        return Ok(format!("{:?}", n.kind));
    }
    let has_landed = |n: &&boomboom_rules::Npc| n.kind == NpcKind::Buzzard && n.is_leaping(before.now) && world.npcs.iter().any(|m| m.id == n.id && !m.is_leaping(world.now));
    if let Some(n) = before.npcs.iter().filter(|n| is_beside(n.pos, at)).find(has_landed) {
        return Ok(format!("{:?}", n.kind));
    }
    if let Some(n) = before.npcs.iter().find(|n| n.kind == NpcKind::Hound && is_beside(n.pos, at) && !world.npcs.iter().any(|m| m.id == n.id)) {
        return Ok(format!("{:?}", n.kind));
    }
    if let Some(s) = world.strikes.iter().find(|s| world.now >= s.at && s.area.has(at)) {
        return Err(format!("{:?}", s.kind));
    }
    Err(if world.square(at).is_some_and(|s| s.is_burning()) { "Flames" } else { "Anything else" }.into())
}

/// What happened until now, stage by stage.
#[derive(Default)]
struct Report {
    stages: Vec<Stage>,
    lives: BTreeMap<u32, Life>,
}

impl Report {
    fn add_step(&mut self, before: &World, world: &World) {
        let Some(coop) = &world.coop else { return };
        let number = usize::from(coop.stage);
        self.stages.resize_with(self.stages.len().max(number + 1), Stage::default);
        if before.coop.as_ref().is_none_or(|c| c.stage != coop.stage) {
            self.lives.clear();
        }
        let stage = &mut self.stages[number];
        stage.lasted += TICK_MS;
        for n in &world.npcs {
            let life = self.lives.entry(n.id).or_insert_with(|| {
                stage.kinds.entry(format!("{:?}", n.kind)).or_default().came += 1;
                Life { kind: n.kind, at: (n.pos, n.offset), moved: world.now, attacks: n.attacks }
            });
            let kind = stage.kinds.entry(format!("{:?}", life.kind)).or_default();
            if n.is_entering(world.now) || n.is_iced(world.now) || n.fallen.is_some() {
                life.moved = world.now;
            }
            if life.at != (n.pos, n.offset) {
                kind.walked += u32::from(life.at.0 != n.pos);
                (life.at, life.moved) = ((n.pos, n.offset), world.now);
            }
            kind.idle = kind.idle.max(world.now - life.moved);
            kind.attacks += n.attacks - life.attacks.min(n.attacks);
            kind.lived += TICK_MS;
            life.attacks = n.attacks;
        }
        for (i, p) in world.players.iter().enumerate().filter(|(_, p)| !p.is_boss()) {
            let lost = before.players.get(i).map_or(0, |b| b.health - p.health);
            if lost <= 0 {
                continue;
            }
            stage.deaths += u32::from(!p.is_alive());
            match cause(before, world, p.pos) {
                Ok(kind) => {
                    let kind = stage.kinds.entry(kind).or_default();
                    (kind.hits, kind.damage) = (kind.hits + 1, kind.damage + lost);
                }
                Err(what) => {
                    let other = stage.others.entry(what).or_default();
                    *other = (other.0 + 1, other.1 + lost);
                }
            }
        }
    }

    fn print(&self) {
        for (k, stage) in self.stages.iter().enumerate() {
            println!("  Stage {}: {} s, {} deaths", k + 1, stage.lasted / 1000, stage.deaths);
            for (name, n) in &stage.kinds {
                let each = |x: f32| x / n.came.max(1) as f32;
                println!(
                    "    {name:<10} {:>3} came, {:>5.1} s, {:>5.1} tiles and {:>4.1} attacks each, idle up to {:>4.1} s; {:>3} hits, {:>4} damage",
                    n.came, each(n.lived as f32 / 1000.0), each(n.walked as f32), each(n.attacks as f32), n.idle as f32 / 1000.0, n.hits, n.damage
                );
            }
            for (name, (hits, damage)) in &stage.others {
                println!("    by {name:<16} {hits:>4} hits, {damage:>4} damage");
            }
        }
    }
}

fn read(path: &str) {
    println!("{path}");
    let Ok(replay) = Replay::read(std::path::Path::new(path)) else { return println!("  damaged") };
    let (mut world, mut place) = (World::new(replay.info.meta.config, replay.info.meta.seed), Place::default());
    let mut report = Report::default();
    loop {
        let before = world.clone();
        if !replay.step(&mut world, &mut place) {
            break;
        }
        report.add_step(&before, &world);
    }
    report.print();
}

fn play(level: Level, players: usize, seed: u64, report: &mut Report) {
    let bots = (1..players).fold(Bots::default(), |b, i| b.with(i, Skill::Hard));
    let mut world = World::new(Config { level, players, smooth: true, bots, ..Config::default() }, seed);
    let mut brains: Vec<Brain> = (0..players).map(|i| Brain::bot(seed * 100 + i as u64, Skill::Hard)).collect();
    report.lives.clear();
    while !world.is_over() && world.now < 900_000 {
        let inputs: Vec<PlayerInput> = brains.iter_mut().enumerate().map(|(i, b)| b.play(&world, i)).collect();
        let before = world.clone();
        world.step(&inputs);
        report.add_step(&before, &world);
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [first, level, players, rounds] = &words[..] else { return words.iter().for_each(|path| read(path)) };
    if first != "bots" {
        return words.iter().for_each(|path| read(path));
    }
    let Some(level) = Level::ALL.into_iter().find(|l| format!("{l:?}") == *level) else { return println!("There is no level {level}") };
    let mut report = Report::default();
    (0..rounds.parse().unwrap_or(1)).for_each(|seed| play(level, players.parse().unwrap_or(2), seed, &mut report));
    println!("{level:?}, {players} players, {rounds} rounds");
    report.print();
}
