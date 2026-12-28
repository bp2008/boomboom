use crate::{
    Brain, Config, Dir, ENTER_MS, Event, Experiments, ItemKind, LEAVE_MS, Level, NpcKind, PlayerInput, Pos, Rates, Rng, Sound, TICK_MS, Tile, World,
    path, rates::Loot,
};

fn config(players: usize) -> Config {
    Config { level: Level::PlanetCoop, players, smooth: true, ..Config::default() }
}
fn world(players: usize, seed: u64) -> World {
    World::new(config(players), seed)
}
fn run(world: &mut World, ms: i64) -> Vec<Sound> {
    let mut sounds = vec![];
    for _ in 0..ms / TICK_MS {
        world.step(&[]);
        sounds.extend(world.events.iter().filter_map(|e| match e { Event::Sound(s) => Some(*s), _ => None }));
    }
    sounds
}
fn put(world: &mut World, i: usize, pos: Pos) {
    (world.players[i].pos, world.players[i].offset) = (pos, Default::default());
}
/// Breaks a block as fire does, and gives what was in it.
fn break_block(world: &mut World) -> ItemKind {
    let pos = world.squares().find(|(_, s)| s.tile == Tile::Block).expect("a block is left").0;
    world.smash(pos);
    world.square(pos).unwrap().item.kind
}

/// What one round came to.
struct Course {
    is_won: bool,
    stage: u8,
    seconds: i64,
    /// When each stage began.
    began: Vec<i64>,
    revived: usize,
    /// How much health was lost to claws, and how much to everything else, while no boss was there.
    lost: [i64; 2],
    /// What everybody could do at the end of the first stage: power, bombs, and speed, together.
    grown: i64,
    slain: i64,
    furthest: i32,
}

/// Lets everybody be played by a brain.
fn play(players: usize, seed: u64, smooth: bool, from: u8) -> Course {
    let mut world = World::new(Config { smooth, ..config(players) }, seed);
    if from > 0 {
        // With what one has by then.
        for p in &mut world.players {
            (p.power, p.max_bombs, p.speed_ups) = (4 + i32::from(from), 1 + i32::from(from), 1);
        }
        world.skip_to_stage(from);
    }
    let mut brains: Vec<Brain> = (0..players).map(|i| Brain::new(seed * 100 + i as u64)).collect();
    let (mut began, mut revived, mut lost, mut grown, mut slain) = (vec![0; from as usize + 1], 0, [0; 2], 0, 0);
    let mut furthest = 0;
    while !world.is_over() && world.now < 1_500_000 {
        let inputs: Vec<PlayerInput> = brains.iter_mut().enumerate().map(|(i, b)| b.play(&world, i)).collect();
        let before: Vec<i32> = world.players.iter().map(|p| p.health).collect();
        world.step(&inputs);
        check(&world);
        let is_bitten = world.events.contains(&Event::Sound(Sound::AlienBites));
        slain += world.events.iter().filter(|e| **e == Event::Sound(Sound::AlienDies)).count() as i64;
        for (p, before) in world.players.iter().zip(before).take(players) {
            lost[usize::from(!is_bitten)] += i64::from((before - p.health).max(0));
        }
        revived += world.events.iter().filter(|e| **e == Event::Sound(Sound::Resurrected)).count();
        let stage = world.coop.as_ref().unwrap().stage as usize;
        if stage == 1 {
            furthest = world.players.iter().filter(|p| p.is_alive()).map(|p| p.pos.x).max().unwrap_or(0).max(furthest);
        }
        if stage == began.len() {
            if stage == 1 {
                grown = world.players.iter().map(|p| i64::from(p.power - 3 + p.max_bombs - 1) + i64::from(p.speed_ups)).sum::<i64>() / players as i64;
            }
            began.push(world.now / 1000);
        }
    }
    let coop = world.coop.as_ref().unwrap();
    Course { is_won: coop.outcome.is_some_and(|o| o.is_won), stage: coop.stage, seconds: world.now / 1000, began, revived, lost, grown, slain, furthest }
}

fn check(world: &World) {
    let dead = world.players.iter().filter(|p| !p.is_boss() && !p.is_alive()).count();
    let items = world.squares().filter(|(_, s)| s.item.kind == ItemKind::Resurrection).count();
    assert!(items <= dead, "{items} to bring back {dead}");
    for p in &world.players {
        assert!(world.square(p.pos).is_some_and(|s| !s.is_outside), "{:?} is outside", p.pos);
    }
    for n in &world.npcs {
        assert!(world.square(n.pos).is_some_and(|s| s.tile != Tile::Barrier), "{:?} of {:?}", n.pos, n.kind);
    }
}

#[test]
fn every_stage_can_be_walked_through() {
    for seed in 0..20 {
        let mut world = world(8, seed);
        for stage in 0..Level::PlanetCoop.stages() {
            if stage > 0 {
                world.skip_to_stage(stage);
            }
            let coop = world.coop.clone().unwrap();
            let (start, field) = (coop.start(), coop.field());
            assert!(world.width % 2 == 1 && world.height % 2 == 1);
            assert_eq!(world.squares().count() as i32, world.width * world.height);
            assert!(world.players.iter().filter(|p| !p.is_boss()).all(|p| start.has(p.pos) && world.is_walkable(p.pos)));
            // Nobody has to share a tile at first.
            let places: std::collections::BTreeSet<(i32, i32)> = world.players.iter().map(|p| (p.pos.x, p.pos.y)).collect();
            assert_eq!(places.len(), world.players.len());
            assert!(start.tiles().all(|p| world.square(p).unwrap().tile == Tile::Empty || field.has(p)));
            for (p, s) in world.squares() {
                let is_inside = field.has(p) || start.has(p) || coop.exit().is_some_and(|e| e.has(p));
                assert_eq!(s.is_outside, !is_inside, "{p:?}");
                assert!(!s.is_outside || s.tile == Tile::Barrier);
            }
            let goal = coop.exit().map_or_else(|| world.boss().unwrap().pos, |e| e.to);
            assert!(path::find(&world, world.players[0].pos, goal).len() > 10);
        }
        assert!(world.boss().is_some() && world.people() == 8);
    }
}

#[test]
fn the_first_stage_is_as_it_was_drawn() {
    let world = world(8, 1);
    let coop = world.coop.as_ref().unwrap();
    let size = |a: crate::Area| (a.to.x - a.from.x + 1, a.to.y - a.from.y + 1);
    assert_eq!((size(coop.start()), size(coop.field())), ((4, 4), (21, 21)));
    assert!(coop.start().tiles().all(|p| world.square(p).unwrap().tile == Tile::Empty), "no barriers either");
}

#[test]
fn aliens_come_after_a_while_and_get_stronger() {
    for seed in 0..10 {
        let mut world = world(4, seed);
        let mut first = None;
        let mut strongest = vec![];
        for _ in 0..120_000 / TICK_MS {
            world.players.iter_mut().for_each(|p| p.health = 100);
            world.step(&[]);
            if !world.npcs.is_empty() {
                first.get_or_insert(world.now);
            }
            let wave = world.coop.as_ref().unwrap().wave as usize;
            strongest.resize(wave.max(strongest.len()), 0);
            if let Some(last) = strongest.last_mut() {
                *last = world.npcs.iter().filter(|n| n.kind == NpcKind::Raider).map(|n| n.max_health).max().unwrap_or(0).max(*last);
            }
            if world.now % 5_000 == 0 {
                world.npcs.clear();
            }
        }
        assert!((20_000..=30_005).contains(&first.unwrap()), "{first:?}");
        assert!(strongest.len() >= 4 && strongest.windows(2).all(|w| w[0] < w[1]), "{strongest:?}");
    }
}

#[test]
fn aliens_come_over_the_border_and_break_blocks() {
    let mut world = world(2, 3);
    let pos = world.squares().find(|(p, s)| p.x == 24 && s.tile == Tile::Block).unwrap().0;
    let now = world.now;
    world.add_enemy(NpcKind::Raider, pos, Dir::Left, 0, now);
    run(&mut world, ENTER_MS - 100);
    assert!(world.npcs[0].entered(world.now).is_some_and(|t| t > 0.8));
    world.hurt_others(|_, _| true, 50);
    assert_eq!((world.npcs.len(), world.square(pos).unwrap().tile), (1, Tile::Block));
    assert!(run(&mut world, 200).contains(&Sound::Smash));
    assert_eq!(world.square(pos).unwrap().tile, Tile::Empty);
    // And on to the players, through whatever is there.
    let before = world.squares().filter(|(_, s)| s.tile == Tile::Block).count();
    run(&mut world, 15_000);
    assert!(world.squares().filter(|(_, s)| s.tile == Tile::Block).count() < before);
}

#[test]
fn a_bomb_that_an_alien_hits_burns_no_more_than_others() {
    for smooth in [true, false] {
        let mut world = World::new(Config { smooth, ..config(2) }, 5);
        // An empty row with an item and a block far behind where the flames end, and another bomb.
        for x in 4..=24 {
            let sq = world.square_mut(Pos::new(x, 12));
            (sq.tile, sq.item.kind) = (Tile::Empty, ItemKind::None);
        }
        let (item, block, bomb) = (Pos::new(16, 12), Pos::new(22, 12), Pos::new(19, 12));
        world.square_mut(item).item.kind = ItemKind::Rollerskates;
        world.square_mut(block).tile = Tile::Block;
        put(&mut world, 0, Pos::new(8, 12));
        world.add_bomb(bomb, 1);
        world.add_bomb(Pos::new(9, 12), 0);
        let now = world.now - ENTER_MS;
        world.add_enemy(NpcKind::Brute, Pos::new(10, 12), Dir::Left, 0, now);
        world.players.iter_mut().for_each(|p| (p.health, p.max_health) = (9_000, 9_000));
        for _ in 0..1_500 / TICK_MS {
            world.step(&[]);
            assert!(world.explosions.iter().all(|e| e.strength > 0));
        }
        assert!(!world.has_bomb(Pos::new(9, 12)), "nobody has hit it");
        assert!(world.has_bomb(bomb));
        assert_eq!((world.square(item).unwrap().item.kind, world.square(block).unwrap().tile), (ItemKind::Rollerskates, Tile::Block));
        // Nothing keeps burning either.
        assert!(world.squares().all(|(_, s)| s.fires == 0));
    }
}

#[test]
fn only_what_helps_everybody_turns_up() {
    let rates = Rates::default();
    use ItemKind::*;
    for kind in [AngelOfDeath, HolyChalice, SwapPortal, Earthquake, WerewolfHead, Glutton, Mommet, Firefighters, Extinguisher, Ghost, BunkerBuster, Resurrection] {
        assert_eq!(rates.share(Loot::Item(kind), Level::PlanetCoop, Experiments::ALL), 0.0, "{kind:?}");
    }
    for kind in [Heatseeker, Popsicle, TwinPop, Laser, Banana, Stopwatch, TurtleShell, BombShell] {
        assert!(rates.share(Loot::Item(kind), Level::PlanetCoop, Experiments::ALL) > 0.0, "{kind:?}");
    }
    // Not those either, but on their own planet they are always there.
    assert_eq!(rates.share(Loot::Egg, Level::PirateCoop, Experiments::ALL), 0.0);
    assert!(rates.share(Loot::Egg, Level::PlanetCoop, Experiments::NONE) > 0.0);
    // Everywhere else all is as before.
    assert_eq!(rates.share(Loot::Item(Resurrection), Level::Forest, Experiments::ALL), 0.0);
    assert!(rates.share(Loot::Item(Earthquake), Level::Planet, Experiments::NONE) > 0.0);
}

#[test]
fn an_egg_never_takes_the_place_of_a_resurrection() {
    let mut rates = Rates::default();
    rates.set(Loot::Egg, crate::MOST_TICKETS);
    let mut world = World::new(Config { rates, ..config(2) }, 5);
    let tile = world.squares.iter().position(|s| s.tile == Tile::Block).unwrap();
    for (kind, is_kept) in [(ItemKind::Resurrection, true), (ItemKind::Bomb, false)] {
        world.things.clear();
        // Almost every block has an egg now.
        for _ in 0..20 {
            world.squares[tile].item = crate::Item::new(kind, 0);
            world.maybe_lay_egg(tile);
        }
        assert_eq!(world.things.is_empty(), is_kept, "{kind:?}");
        assert!(!is_kept || world.squares[tile].item.kind == kind);
    }
}

#[test]
fn the_dead_come_back_from_the_next_blocks() {
    let mut world = world(3, 5);
    assert_ne!(break_block(&mut world), ItemKind::Resurrection);
    world.players[1].power = 7;
    let start = world.players[1].spawn;
    for i in [1, 2] {
        put(&mut world, i, Pos::new(10, 10));
        world.harm(i, 1000);
        run(&mut world, 100);
    }
    assert_eq!([(); 3].map(|_| break_block(&mut world) == ItemKind::Resurrection), [true, true, false]);
    let item = world.squares().find(|(_, s)| s.item.kind == ItemKind::Resurrection).unwrap().0;
    put(&mut world, 0, item);
    assert!(run(&mut world, TICK_MS).contains(&Sound::Resurrected));
    // Whoever died first.
    let [_, one, two] = &world.players[..] else { panic!() };
    assert_eq!((one.is_alive(), one.health, one.power, two.is_alive()), (true, 100, 7, false));
    assert!(one.pos.distance(start) <= 2 && world.coop.as_ref().unwrap().start().has(one.pos), "{:?}", one.pos);
    // Nothing hurts them at once, and there is still one on the board for the other.
    world.harm(1, 50);
    assert_eq!(world.players[1].health, 100);
    assert!(break_block(&mut world) != ItemKind::Resurrection);
    run(&mut world, 2_100);
    world.harm(1, 50);
    assert_eq!(world.players[1].health, 50);
}

#[test]
fn a_stopwatch_holds_only_the_enemies() {
    for stage in 0..Level::PlanetCoop.stages() {
        let mut world = world(2, 5);
        world.skip_to_stage(stage);
        world.players.iter_mut().for_each(|p| p.safe_until = i64::MAX / 2);
        while world.npcs.is_empty() && world.players.iter().all(|p| !p.is_boss()) {
            run(&mut world, 100);
        }
        run(&mut world, ENTER_MS + 1_500);
        world.coop.as_mut().unwrap().next_wave = i64::MAX / 2;
        world.players[0].item = crate::Item { kind: ItemKind::Stopwatch, charges: 1, since: 0 };
        world.step(&[PlayerInput { use_item: true, ..Default::default() }]);
        assert!(world.are_foes_held() && !world.is_time_stopped());
        let foes = |w: &World| -> Vec<_> {
            let bosses = w.players.iter().filter(|p| p.is_boss()).map(|p| (p.pos, p.offset));
            w.npcs.iter().map(|n| (n.pos, n.offset)).chain(bosses).collect()
        };
        let (held, health) = (foes(&world), world.players[1].health);
        assert!(!held.is_empty(), "stage {stage}");
        // Everybody else goes on, and so do their bombs.
        let from = world.players[1].pos;
        world.step(&[PlayerInput::default(), PlayerInput { bomb: true, ..Default::default() }]);
        assert_eq!(world.bombs.iter().filter(|b| b.owner == 1).count(), 1);
        world.players[1].safe_until = i64::MAX / 2;
        let way = Dir::ALL.into_iter().find(|d| world.is_walkable(from + *d)).unwrap();
        let mut going = [PlayerInput::default(); 2];
        going[1].held[way as usize] = true;
        for _ in 0..3_500 / TICK_MS {
            world.step(&going);
        }
        assert!(world.players[1].pos != from && world.bombs.iter().all(|b| b.owner != 1));
        assert_eq!((foes(&world), world.players[1].health), (held.clone(), health));
        // They are not safe from anything.
        let before = world.npcs.len();
        if before > 0 {
            world.npcs[0].health = 0;
            run(&mut world, TICK_MS);
            assert_eq!(world.npcs.len(), before - 1);
        }
        let heard = run(&mut world, 3_000);
        assert!(heard.contains(&Sound::TimeGoesOn) && foes(&world) != held);
    }
}

#[test]
fn missiles_and_popsicles_leave_friends_alone() {
    for smooth in [true, false] {
        let mut world = World::new(Config { smooth, ..config(3) }, 5);
        world.clear_blocks();
        world.coop.as_mut().unwrap().shift_times(500_000);
        for (i, x) in [(0, 6), (1, 10), (2, 14)] {
            put(&mut world, i, Pos::new(x, 10));
        }
        let use_item = [PlayerInput { use_item: true, ..Default::default() }];
        run(&mut world, 3_000);
        world.players[0].item = crate::Item::new(ItemKind::Heatseeker, 0);
        world.step(&use_item);
        assert_eq!((world.rockets.len(), world.players[0].item.charges), (0, 4), "nobody to aim at");
        // Past two friends in a row.
        world.send_npc(NpcKind::Raider, Pos::new(22, 10), None);
        world.npcs[0].iced_until = i64::MAX / 2;
        world.step(&use_item);
        assert_eq!((world.rockets.len(), world.players[0].item.charges), (1, 3));
        run(&mut world, 9_000);
        assert!(world.npcs.is_empty() && world.rockets.is_empty());
        assert!(world.players.iter().all(|p| p.health == 100));

        world.players[0].item = crate::Item::new(ItemKind::Popsicle, 0);
        put(&mut world, 1, Pos::new(6, 10));
        run(&mut world, 100);
        assert!(!world.players[1].iced && world.players[0].item.kind == ItemKind::Popsicle);
        world.send_npc(NpcKind::Raider, Pos::new(6, 10), None);
        run(&mut world, 100);
        assert!(world.npcs[0].is_iced(world.now) && world.players[0].item.kind == ItemKind::None);
        // Fire is everybody's enemy.
        put(&mut world, 0, Pos::new(7, 10));
        world.fire_beam(Pos::new(8, 10), Dir::Left, true);
        run(&mut world, 500);
        assert!(world.players[1].health < 100);
    }
}

#[test]
fn a_stage_ends_when_all_who_live_are_at_its_exit() {
    let mut world = world(3, 5);
    world.coop.as_mut().unwrap().shift_times(500_000);
    let exit = world.coop.as_ref().unwrap().exit().unwrap();
    world.players[0].speed_ups = 3;
    world.harm(2, 1000);
    put(&mut world, 0, exit.from);
    run(&mut world, 3_000);
    assert!(world.coop.as_ref().unwrap().leaving.is_none());
    put(&mut world, 1, exit.to);
    assert!(run(&mut world, 100).contains(&Sound::StageLeft));
    // Nothing can go wrong now.
    world.harm(0, 1000);
    assert!(world.players[0].is_alive());
    run(&mut world, LEAVE_MS);
    let coop = world.coop.as_ref().unwrap();
    assert_eq!((coop.stage, world.width, world.players[0].speed_ups), (1, 53, 3));
    assert!(coop.start().has(world.players[1].pos));
    // Whoever was dead still is, and can come back here.
    assert!(!world.players[2].is_alive() && world.is_left_behind(2) && !world.is_left_behind(0));
    assert_eq!(break_block(&mut world), ItemKind::Resurrection);
    let item = world.squares().find(|(_, s)| s.item.kind == ItemKind::Resurrection).unwrap().0;
    put(&mut world, 0, item);
    run(&mut world, 10);
    assert!(world.players[2].is_alive() && world.players[2].pos.x <= 4);
}

#[test]
fn a_disease_dies_with_whoever_had_it() {
    let mut world = world(2, 5);
    let sick = |w: &World| [0, 1].map(|i| w.players[i].is_sick());
    world.players[1].infect(world.now);
    world.harm(1, 1000);
    let place = world.players[1].pos;
    put(&mut world, 0, place);
    run(&mut world, 100);
    assert_eq!(sick(&world), [false, false]);
    // Nor does the dead one catch it, and give it back later.
    world.players[0].infect(world.now);
    run(&mut world, 100);
    assert_eq!(sick(&world), [true, false]);
    world.players[0].sick_since = None;
    world.resurrect();
    assert!(world.players[1].is_alive());
    assert_eq!(sick(&world), [false, false]);
}

#[test]
fn it_is_lost_when_all_are_dead_and_won_when_the_boss_is() {
    let mut lost = world(2, 5);
    lost.harm(0, 1000);
    run(&mut lost, 10);
    assert!(!lost.is_over(), "one is left");
    lost.harm(1, 1000);
    assert!(run(&mut lost, 10).contains(&Sound::AllDead));
    assert!(lost.is_over() && !lost.coop.as_ref().unwrap().outcome.unwrap().is_won && lost.winner().is_none());

    let mut won = world(2, 5);
    won.skip_to_stage(2);
    let health = won.boss().unwrap().health;
    won.harm(2, health - 1);
    assert!(!won.is_over());
    won.harm(2, 1);
    assert!(run(&mut won, 10).contains(&Sound::BossDies));
    assert!(won.coop.as_ref().unwrap().outcome.unwrap().is_won && won.winner().is_none());
}

#[test]
fn the_boss_grows_with_the_number_of_players() {
    let boss = |players| {
        let mut world = world(players, 5);
        world.skip_to_stage(2);
        let b = world.boss().unwrap();
        (b.health, b.power, b.max_bombs, b.speed_ups)
    };
    let all: Vec<_> = (2..=8).map(boss).collect();
    assert!(all.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1 && w[0].2 <= w[1].2 && w[0].3 <= w[1].3), "{all:?}");
}

#[test]
fn the_boss_plays_like_a_player() {
    let (mut bombs, mut picked, mut used, mut hits) = (0, 0, 0, 0);
    for seed in 0..12 {
        let mut world = world(4, seed);
        world.skip_to_stage(2);
        let mut brains: Vec<Brain> = (0..4).map(|i| Brain::new(seed + i)).collect();
        for _ in 0..60_000 / TICK_MS {
            let inputs: Vec<PlayerInput> = brains.iter_mut().enumerate().map(|(i, b)| b.play(&world, i)).collect();
            let before: i32 = world.players[..4].iter().map(|p| p.health).sum();
            world.step(&inputs);
            hits += (before - world.players[..4].iter().map(|p| p.health).sum::<i32>()).max(0);
            world.players.iter_mut().for_each(|p| p.health = p.max_health);
        }
        let deeds = &world.tally.players[4];
        bombs += deeds.bombs;
        picked += deeds.picked.iter().sum::<u16>();
        used += deeds.used.iter().sum::<u16>();
    }
    assert!(bombs > 12 * 10 && picked > 12 * 5 && used > 12 && hits > 12 * 60, "{bombs} bombs, {picked} items, {used} used, {hits} damage");
}

#[test]
fn the_boss_knows_where_it_wants_to_go() {
    let (mut turns, mut quick) = (0, 0);
    for seed in 0..12 {
        let mut world = world(2, seed);
        world.skip_to_stage(2);
        let mut brains: Vec<Brain> = (0..2).map(|i| Brain::new(seed + i)).collect();
        let mut last = 0;
        for _ in 0..60_000 / TICK_MS {
            let inputs: Vec<PlayerInput> = brains.iter_mut().enumerate().map(|(i, b)| b.play(&world, i)).collect();
            let before = world.boss().unwrap().facing;
            world.step(&inputs);
            world.players.iter_mut().for_each(|p| p.health = p.max_health);
            if world.boss().unwrap().facing == before.opposite() {
                turns += 1;
                quick += usize::from(world.now < last + 250);
                last = world.now;
            }
        }
    }
    println!("it turned round {turns} times in 12 minutes, {quick} of them right after the time before");
    assert!(quick < 12 * 4, "{quick} of {turns}");
}

#[test]
fn the_boss_comes_to_those_who_hide() {
    for (seed, smooth) in [(1, true), (2, false), (3, true)] {
        let mut world = World::new(Config { smooth, ..config(2) }, seed);
        world.skip_to_stage(2);
        // Nothing is left on the board, and somebody stands in the corner that is furthest away.
        let blocks: Vec<Pos> = world.squares().filter(|(_, s)| s.tile == Tile::Block).map(|(p, _)| p).collect();
        blocks.into_iter().for_each(|p| world.square_mut(p).tile = Tile::Empty);
        put(&mut world, 0, Pos::new(0, 0));
        put(&mut world, 1, Pos::new(0, 1));
        world.players[1].health = 0;
        world.players[2].pos = Pos::new(14, 14);
        let before = world.players[0].health;
        run(&mut world, 30_000);
        assert!(world.players[0].health < before, "it stands at {:?}", world.boss().unwrap().pos);
    }
}

#[test]
fn rounds_are_the_same_everywhere() {
    for smooth in [true, false] {
        let mut a = World::new(Config { smooth, ..config(5) }, 9);
        let mut brains: Vec<Brain> = (0..5).map(|i| Brain::new(i)).collect();
        let mut dice = Rng::new(4);
        let mut later: Option<(World, Vec<Vec<PlayerInput>>)> = None;
        for step in 0..60_000 {
            if step == 12_000 || step == 30_000 {
                a.players.iter_mut().for_each(|p| p.health = p.max_health);
                a.skip_to_stage(if step == 12_000 { 1 } else { 2 });
                later = None;
            }
            let mut inputs: Vec<PlayerInput> = brains.iter_mut().enumerate().map(|(i, b)| b.play(&a, i)).collect();
            if dice.below(50) == 0 {
                inputs[0].bomb = true;
            }
            // Goes back now and then, as guests do.
            if let Some((world, all)) = &mut later {
                all.push(inputs.clone());
                if all.len() == 400 {
                    all.iter().for_each(|i| world.step(i));
                }
            }
            a.step(&inputs);
            if let Some((world, all)) = &later && all.len() == 400 {
                assert!(world.checksum() == a.checksum() && *world == a, "differs at {step}");
                later = None;
            } else if later.is_none() && step % 12_000 < 11_000 {
                later = Some((a.clone(), vec![]));
            }
        }
    }
}

#[test]
fn whole_rounds_can_be_won_and_lost() {
    let mut won = 0;
    for seed in 0..6 {
        let course = play(2 + seed as usize, seed, seed % 2 == 0, 0);
        won += usize::from(course.is_won);
        assert!(course.seconds < 1_500, "it goes on forever");
    }
    println!("{won} of 6 were won");
}

/// `cargo test --release -p boomboom-rules courses -- --ignored --nocapture` tells how rounds go that are played by
/// brains, for finding numbers that make sense.
#[test]
#[ignore]
fn courses() {
    let rounds = std::env::var("ROUNDS").map_or(24, |n| n.parse().unwrap());
    let from = std::env::var("FROM").map_or(0, |n| n.parse().unwrap());
    std::thread::scope(|scope| {
        let all: Vec<_> = [2, 3, 4, 6, 8].map(|players| (players, scope.spawn(move || (0..rounds).map(|s| play(players, s, true, from)).collect::<Vec<_>>()))).into();
        for (players, courses) in all {
            let courses = courses.join().unwrap();
            let lost_on = |stage| courses.iter().filter(|c| !c.is_won && c.stage == stage).count();
            let mean = |of: &dyn Fn(&Course) -> i64| courses.iter().map(of).sum::<i64>() / rounds as i64;
            let took = |k: usize| {
                let of: Vec<i64> = courses.iter().filter_map(|c| Some(c.began.get(k + 1).copied().or((c.is_won || c.stage == k as u8).then_some(c.seconds))? - c.began.get(k)?)).collect();
                of.iter().sum::<i64>() / of.len().max(1) as i64
            };
            println!("{players} players: {} of {rounds} won, lost on {:?}, stages took {:?} s, {} s in all, {} revived, lost {:?}, grown {}, {} slain, got to {}", courses.iter().filter(|c| c.is_won).count(), [lost_on(0), lost_on(1), lost_on(2)], [took(0), took(1), took(2)], mean(&|c| c.seconds), mean(&|c| c.revived as i64), [mean(&|c| c.lost[0]), mean(&|c| c.lost[1])], mean(&|c| c.grown), mean(&|c| c.slain), mean(&|c| c.furthest.into()));
        }
    });
}

/// Without any blocks there is nothing left that could have a resurrection in it.
#[test]
fn somebody_comes_back_even_if_there_are_no_blocks_left() {
    for is_empty in [true, false] {
        let mut world = World::new(Config { level: Level::PirateCoop, players: 2, ..Config::default() }, 8);
        world.coop.as_mut().unwrap().next_wave = i64::MAX / 4;
        if is_empty {
            world.clear_blocks();
        }
        let has_one = |w: &World| w.squares().any(|(_, s)| s.item.kind == ItemKind::Resurrection);
        world.die(0);
        (0..14_000 / TICK_MS).for_each(|_| world.step(&[]));
        assert!(!has_one(&world));
        (0..3_000 / TICK_MS).for_each(|_| world.step(&[]));
        assert_eq!(has_one(&world), is_empty);
        // One is enough.
        (0..5_000 / TICK_MS).for_each(|_| world.step(&[]));
        assert_eq!(world.squares().filter(|(_, s)| s.item.kind == ItemKind::Resurrection).count(), usize::from(is_empty));
    }
}
