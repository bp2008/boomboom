use crate::{Bots, Brain, Config, Experiments, Level, Skill, Standing, World};

/// A round between bots, or `None` for a person who never does anything.
fn round(level: Level, who: &[Option<Skill>], experiments: Experiments, seed: u64) -> World {
    let bots = who.iter().enumerate().fold(Bots::default(), |all, (i, s)| s.map_or(all, |s| all.with(i, s)));
    World::new(Config { level, players: who.len(), smooth: true, experiments, bots, ..Config::default() }, seed)
}

/// Until it is over, or for so many seconds at most.
fn play(world: &mut World, seed: u64, seconds: i64) {
    let mut brains: Vec<Option<Brain>> = (0..world.players.len()).map(|i| world.bots.skill(i).map(|s| Brain::bot(seed * 10 + i as u64, s))).collect();
    while !world.is_over() && world.now < seconds * 1000 {
        let inputs: Vec<_> = brains.iter_mut().enumerate().map(|(i, b)| b.as_mut().map(|b| b.play(world, i)).unwrap_or_default()).collect();
        world.step(&inputs);
    }
}

#[test]
fn which_players_are_bots() {
    let bots = Bots::default().with(1, Skill::Easy).with(7, Skill::Hard).with(1, Skill::Medium);
    let all: Vec<_> = (0..8).map(|i| bots.skill(i)).collect();
    assert_eq!(all, [None, Some(Skill::Medium), None, None, None, None, None, Some(Skill::Hard)]);
    assert_eq!(Bots::from_bits(bots.bits()), bots);
}

#[test]
fn a_round_ends_when_only_bots_are_left() {
    use Skill::{Easy, Hard};
    use Standing::{Lost, Tied, Won};
    let mut world = round(Level::Temple, &[None, Some(Easy), None, Some(Hard)], Experiments::NONE, 1);
    world.die(0);
    assert!(!world.is_over());
    world.die(2);
    assert!(world.is_over() && world.winner().is_none());
    assert_eq!([0, 1, 2, 3].map(|i| world.standing(i)), [Lost, Tied, Lost, Tied]);
    // A moment later, one of them may still get the other.
    world.die(1);
    assert_eq!(world.winner(), Some(3));
    assert_eq!([0, 1, 2, 3].map(|i| world.standing(i)), [Lost, Lost, Lost, Won]);

    // Whoever is a person can win against them.
    let mut world = round(Level::Temple, &[None, Some(Easy), Some(Hard)], Experiments::NONE, 1);
    [1, 2].into_iter().for_each(|i| world.die(i));
    assert_eq!(world.winner(), Some(0));

    // Where nobody is a person, they play until the end.
    let mut world = round(Level::Temple, &[Some(Easy), Some(Easy), Some(Hard)], Experiments::NONE, 1);
    world.die(0);
    assert!(!world.is_over());

    // Zombies in the graveyard still play.
    let mut world = round(Level::Graveyard, &[None, Some(Easy), Some(Hard)], Experiments::NONE, 1);
    world.die(0);
    assert!(!world.is_over());
    world.die(0);
    assert!(world.is_over());
}

/// How often the first kind wins and loses against the second one.
fn duels(one: Skill, other: Skill, rounds: u64) -> (u32, u32) {
    let (mut wins, mut losses) = (0, 0);
    for seed in 0..rounds {
        let who = if seed % 2 == 0 { [one, other] } else { [other, one] };
        let mut world = round(Level::Temple, &who.map(Some), Experiments::NONE, seed);
        play(&mut world, seed, 300);
        match world.winner() {
            Some(i) if (i == 0) == (seed % 2 == 0) => wins += 1,
            Some(_) => losses += 1,
            None => {}
        }
    }
    (wins, losses)
}

#[test]
fn better_bots_win_more_often() {
    for (one, other) in [(Skill::Medium, Skill::Easy), (Skill::Hard, Skill::Medium), (Skill::Hard, Skill::Easy)] {
        let (wins, losses) = duels(one, other, 24);
        println!("{one:?} against {other:?}: {wins} to {losses}");
        assert!(wins > losses * 3 / 2 && wins + losses > 16, "{one:?} against {other:?}: {wins} to {losses}");
    }
}

/// Everything there is, on all levels. Whoever does nothing is no match for them.
#[test]
fn bots_get_along_everywhere() {
    for (k, level) in Level::ALL.into_iter().filter(|l| !l.is_coop()).enumerate() {
        for (experiments, seed) in [(Experiments::NONE, 1), (Experiments::ALL, 2), (Experiments::NONE, 3), (Experiments::ALL, 4)] {
            let who = [None, Some(Skill::Medium), Some(Skill::Easy), Some(Skill::Hard)];
            let mut world = round(level, &who, experiments, seed + 10 * k as u64);
            play(&mut world, seed, 400);
            assert!(world.is_over(), "{level:?} with {experiments:?}: {:?}", world.players.iter().map(|p| (p.is_alive(), p.pos, p.undead.is_some(), p.alien.is_some(), p.item.kind)).collect::<Vec<_>>());
        }
    }
}

#[test]
fn a_bot_revives_the_dead() {
    let mut world = World::new(Config { level: Level::PlanetCoop, players: 2, smooth: true, bots: Bots::default().with(1, Skill::Medium), ..Config::default() }, 4);
    world.die(0);
    assert!(!world.is_over(), "the bot goes on");
    play(&mut world, 4, 90);
    assert!(world.players[0].is_alive() || world.players[0].safe_until > 0, "{:?}", world.players[1].pos);
}

#[test]
#[ignore = "measures how long bots think"]
fn thinking_is_quick() {
    for (width, height) in [(21, 11), (99, 99)] {
        let who = [Some(Skill::Hard); 8];
        let bots = (0..8).fold(Bots::default(), |all, i| all.with(i, Skill::Hard));
        let mut world = World::new(Config { level: Level::Temple, players: who.len(), width, height, smooth: true, bots, ..Config::default() }, 1);
        let mut brains: Vec<_> = (0..8).map(|i| Brain::bot(i, Skill::Hard)).collect();
        let (mut longest, mut all) = (0, 0);
        let steps = 6000;
        for _ in 0..steps {
            let start = std::time::Instant::now();
            let inputs: Vec<_> = brains.iter_mut().enumerate().map(|(i, b)| b.play(&world, i)).collect();
            let took = start.elapsed().as_micros();
            (longest, all) = (took.max(longest), all + took);
            world.step(&inputs);
        }
        println!("{width} x {height}: {} us per step, at most {longest}", all / steps);
    }
}

#[test]
#[ignore = "prints what bots do"]
fn watch() {
    for (one, other) in [(Skill::Easy, Skill::Easy), (Skill::Medium, Skill::Medium), (Skill::Hard, Skill::Hard)] {
        for seed in 0..3 {
            let mut world = round(Level::Temple, &[Some(one), Some(other)], Experiments::NONE, seed);
            let mut brains = [Brain::bot(seed * 2, one), Brain::bot(seed * 2 + 1, other)];
            let (mut bombs, mut near, mut still, mut steps, mut last) = ([0; 2], 0, [0; 2], 0, 0);
            while !world.is_over() && world.now < 300_000 {
                let inputs = [brains[0].play(&world, 0), brains[1].play(&world, 1)];
                world.step(&inputs);
                steps += 1;
                (0..2).for_each(|i| bombs[i] += u32::from(inputs[i].bomb));
                (0..2).for_each(|i| still[i] += u32::from(!inputs[i].held.contains(&true)));
                near += u32::from(world.players[0].pos.distance(world.players[1].pos) <= 4);
                if world.now / 30_000 != last {
                    last = world.now / 30_000;
                    let p = |i: usize| { let p = &world.players[i]; format!("{:?} hp {}/{} bombs {} power {} {:?}", p.pos, p.health, p.max_health, p.max_bombs, p.power, p.item.kind) };
                    println!("   {} s: {} | {}", world.now / 1000, p(0), p(1));
                }
            }
            println!("{one:?} {other:?} {seed}: {} s, winner {:?}, bombs {bombs:?}, near {}%, still {:?}%", world.now / 1000, world.winner(), near * 100 / steps, still.map(|s| s * 100 / steps));
        }
    }
}
