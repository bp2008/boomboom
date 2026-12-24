//! The experiments and the graveyard.

use crate::*;

fn board(level: Level, on: &[Experiment], players: usize, smooth: bool) -> World {
    let experiments = on.iter().fold(Experiments::NONE, |all, e| all.with(*e));
    let mut w = World::new(Config { level, players, width: 21, height: 11, veteran: false, smooth, experiments, rates: Default::default(), bots: Default::default() }, 3);
    w.clear_blocks();
    for (i, p) in w.players.iter_mut().enumerate() {
        p.pos = Pos::new(2 * i as i32, 0);
    }
    w
}
fn with(on: Experiment, players: usize) -> World {
    board(Level::Temple, &[on], players, true)
}
fn hold(w: &mut World, i: usize, kind: ItemKind) {
    w.players[i].item = Item::new(kind, w.now);
}
fn run(w: &mut World, ms: i64, inputs: &[PlayerInput]) -> Vec<Sound> {
    let mut heard = vec![];
    for _ in 0..ms / TICK_MS {
        w.step(inputs);
        heard.extend(w.events.iter().filter_map(|e| if let Event::Sound(s) = e { Some(*s) } else { None }));
    }
    heard
}
fn wait(w: &mut World, ms: i64) -> Vec<Sound> {
    run(w, ms, &[])
}
fn using() -> PlayerInput {
    PlayerInput { use_item: true, ..Default::default() }
}
fn bombing() -> PlayerInput {
    PlayerInput { bomb: true, ..Default::default() }
}
fn going(dir: Dir) -> PlayerInput {
    let mut held = [false; 4];
    held[dir as usize] = true;
    PlayerInput { held, tapped: Some(dir), ..Default::default() }
}
/// One press of the button for items, by one player.
fn use_item(w: &mut World, i: usize) -> Vec<Sound> {
    let mut inputs = vec![PlayerInput::default(); w.players.len()];
    inputs[i] = using();
    run(w, TICK_MS, &inputs)
}
fn drop_bomb(w: &mut World, i: usize) {
    let mut inputs = vec![PlayerInput::default(); w.players.len()];
    inputs[i] = bombing();
    run(w, TICK_MS, &inputs);
}
fn wall(w: &mut World, x: i32, y: i32) {
    w.square_mut(Pos::new(x, y)).tile = Tile::Block;
}

#[test]
fn nothing_new_turns_up_unless_it_is_switched_on() {
    let mut rng = Rng::new(1);
    let seen = |on: Experiments, rng: &mut Rng| -> Vec<ItemKind> { (0..200_000).map(|_| Rates::default().draw(Level::Temple, on, rng)).collect() };
    assert!(seen(Experiments::NONE, &mut rng).iter().all(|k| k.experiment().is_none()));
    let all = seen(Experiments::ALL, &mut rng);
    for kind in ItemKind::ALL.into_iter().filter(|k| k.experiment().is_some()) {
        assert!(all.contains(&kind), "{kind:?}");
    }
    for one in Experiment::ALL {
        let mut set = Experiments::NONE;
        set.toggle(one);
        assert!(set.count() == 1 && set.has(one) && Experiments::from_bits(set.bits()) == set);
        assert!(seen(set, &mut rng).iter().all(|k| k.experiment().is_none_or(|e| e == one)));
    }
}

#[test]
fn random_rounds_with_everything_stay_sound() {
    for (seed, level) in (0..12).flat_map(|s| [(s, Level::Graveyard), (s, Level::Woods), (s, Level::Temple)]) {
        let config = Config { level, players: 4, width: 13, height: 9, veteran: false, smooth: seed % 3 > 0, experiments: Experiments::ALL, rates: Default::default(), bots: Default::default() };
        let mut w = World::new(config, seed);
        let mut rng = Rng::new(seed + 100);
        let mut inputs = [PlayerInput::default(); 4];
        for step in 0..24_000 {
            for input in &mut inputs {
                (input.bomb, input.use_item, input.tapped) = (rng.below(150) == 0, rng.below(80) == 0, None);
                if rng.below(40) == 0 {
                    *input = going(Dir::ALL[rng.below(4) as usize]);
                }
            }
            if step % 150 == 0 {
                let pos = Pos::new(rng.below(13) as i32, rng.below(9) as i32);
                w.place_item(pos, ItemKind::ALL[27 + rng.below(9) as usize]);
            }
            if step % 4_000 == 0 {
                w.players.iter_mut().for_each(|p| p.health = 100);
            }
            let mut copy = w.clone();
            w.step(&inputs);
            // A guest who plays it again has to get the same.
            copy.step(&inputs);
            assert_eq!(copy.checksum(), w.checksum());
            for b in &w.bombs {
                assert_eq!(w.square(b.pos).unwrap().bomb, Some(b.id));
            }
            for p in w.players.iter().filter(|p| p.is_alive()) {
                assert!(w.square(p.pos).is_some_and(|s| s.tile != Tile::Barrier));
            }
            for n in &w.npcs {
                assert!(w.square(n.pos).is_some_and(|s| s.tile != Tile::Barrier), "{n:?}");
            }
            let ids: std::collections::BTreeSet<u32> = w.npcs.iter().map(|n| n.id).chain(w.things.iter().map(|t| t.id)).collect();
            assert_eq!(ids.len(), w.npcs.len() + w.things.len());
        }
    }
}

// --- Holes ---------------------------------------------------------------------------------------

#[test]
fn a_bunker_buster_leaves_a_hole_and_cracks() {
    let mut w = with(Experiment::Holes, 2);
    w.players[0].pos = Pos::new(6, 4);
    hold(&mut w, 0, ItemKind::BunkerBuster);
    // The usual bomb is still there, and still the only one of its kind.
    drop_bomb(&mut w, 0);
    assert!(w.players[0].item.charges == 3 && !w.bombs[0].digs);
    w.players[0].pos = Pos::new(12, 8);
    drop_bomb(&mut w, 0);
    assert_eq!(w.bombs.len(), 1);
    w.players[0].pos = Pos::new(6, 4);
    use_item(&mut w, 0);
    assert_eq!(w.players[0].item.charges, 3, "there is a bomb already");
    let bomb = w.bombs.remove(0);
    w.square_mut(bomb.pos).bomb = None;
    assert!(use_item(&mut w, 0).contains(&Sound::BusterLaid));
    assert!(w.players[0].item.charges == 2 && w.bombs.len() == 1 && w.bombs[0].digs && w.bombs_of(0) == 0);
    w.players[0].pos = Pos::new(20, 10);
    let heard = wait(&mut w, 6_000);
    assert!(heard.contains(&Sound::BusterBlast) && heard.contains(&Sound::FloorBreaks) && !heard.contains(&Sound::Firecracker));
    let floor = |x, y| w.square(Pos::new(x, y)).unwrap().floor;
    assert_eq!(floor(6, 4), Floor::Hole);
    assert!([floor(5, 4), floor(7, 4)].iter().all(|f| *f == Floor::Cracked));
    assert_eq!(floor(9, 4), Floor::Whole);
}

#[test]
fn whoever_walks_into_a_hole_falls_and_angels_fly() {
    let mut w = with(Experiment::Holes, 3);
    w.set_floor(Pos::new(1, 0), Floor::Hole);
    let heard = run(&mut w, 400, &[going(Dir::Right)]);
    assert_eq!(heard.iter().filter(|s| **s == Sound::Fall).count(), 1);
    let p = &w.players[0];
    assert!(p.health == 90 && p.pos == p.spawn && p.fell.is_some_and(|f| f.1 == Pos::new(1, 0)), "{:?}", p.pos);
    let mut w = with(Experiment::Holes, 3);
    w.set_floor(Pos::new(1, 0), Floor::Hole);
    w.players[0].has_angel = true;
    run(&mut w, 400, &[going(Dir::Right)]);
    assert!(w.players[0].is_alive());
}

#[test]
fn cracked_ground_gives_way_under_a_player_but_not_at_once() {
    let mut w = with(Experiment::Holes, 2);
    w.set_floor(Pos::new(0, 0), Floor::Cracked);
    w.players[0].spawn = Pos::new(0, 0);
    let heard = wait(&mut w, 800);
    assert!(heard.contains(&Sound::FloorCracks) && w.players[0].is_alive());
    // That is where they started, so they come out next to it.
    let heard = wait(&mut w, 3_000);
    assert_eq!(heard.iter().filter(|s| **s == Sound::Fall).count(), 1);
    let p = &w.players[0];
    assert!(p.health == 90 && w.is_hole(Pos::new(0, 0)) && p.pos.distance(p.spawn) == 1);
}

#[test]
fn nobody_is_sent_onto_a_hole() {
    let mut w = with(Experiment::Holes, 2);
    let (own, other) = (w.players[0].spawn, w.players[1].spawn);
    for spawn in [own, other] {
        w.set_floor(spawn, Floor::Hole);
        for at in Dir::ALL.map(|d| spawn + d) {
            if w.square(at).is_some() {
                w.set_floor(at, Floor::Cracked);
            }
        }
    }
    w.players[0].pos = Pos::new(10, 4);
    w.players[1].pos = Pos::new(12, 4);
    w.teleport(0);
    assert_eq!((w.square(w.players[0].pos).unwrap().floor, w.players[0].pos.distance(own)), (Floor::Whole, 2));
    // From there it leads to somebody else's corner.
    w.players[0].pos = own;
    w.teleport(0);
    assert_eq!((w.square(w.players[0].pos).unwrap().floor, w.players[0].pos.distance(other)), (Floor::Whole, 2));
    // A portal, from somebody who flies over a hole.
    w.players[1].has_angel = true;
    w.players[1].pos = other;
    w.players[0].pos = Pos::new(10, 4);
    w.swap_places(0);
    assert!(!w.is_hole(w.players[0].pos) && w.players[1].pos == Pos::new(10, 4));
    assert!(!wait(&mut w, 2_000).contains(&Sound::Fall));
}

#[test]
fn nobody_falls_from_the_edge_of_a_hole() {
    let mut w = with(Experiment::Holes, 2);
    w.players[0].pos = Pos::new(4, 4);
    w.set_floor(Pos::new(5, 4), Floor::Hole);
    // Their middle has just got onto the tile, and there they stop.
    while w.players[0].pos.x < 5 {
        assert!(!run(&mut w, TICK_MS, &[going(Dir::Right)]).contains(&Sound::Fall));
    }
    assert!(!wait(&mut w, 2_000).contains(&Sound::Fall) && w.players[0].pos == Pos::new(5, 4));
    assert!(run(&mut w, 100, &[going(Dir::Right)]).contains(&Sound::Fall));

    // In steps they are there halfway through one, even if they go straight on.
    let mut w = board(Level::Temple, &[Experiment::Holes], 2, false);
    w.players[0].pos = Pos::new(4, 4);
    w.set_floor(Pos::new(5, 4), Floor::Hole);
    run(&mut w, TICK_MS, &[going(Dir::Right)]);
    assert_eq!(w.players[0].pos, Pos::new(5, 4));
    assert!(!run(&mut w, 90, &[going(Dir::Right)]).contains(&Sound::Fall));
    assert!(run(&mut w, 20, &[going(Dir::Right)]).contains(&Sound::Fall));
}

#[test]
fn players_who_are_werewolves_sound_like_one() {
    let mut w = with(Experiment::Holes, 2);
    w.players[0].become_werewolf(0);
    let heard = |w: &mut World, i: usize, amount: i32| {
        w.events.clear();
        w.harm(i, amount);
        w.events.clone()
    };
    assert_eq!(heard(&mut w, 0, 10), [Event::Sound(Sound::WolfHurt)]);
    assert_eq!(heard(&mut w, 0, 100), [Event::Sound(Sound::WolfDies)]);
    assert_eq!(heard(&mut w, 1, 10), [Event::Sound(Sound::Hurt)]);
}

#[test]
fn a_fall_can_be_the_end() {
    let mut w = with(Experiment::Holes, 3);
    w.players[0].health = 10;
    w.players[0].pos = Pos::new(4, 4);
    w.set_floor(Pos::new(4, 4), Floor::Hole);
    wait(&mut w, 100);
    assert!(!w.players[0].is_alive() && w.players[0].fell.is_some());
    // Those who survived one are not in a hole when something else gets them.
    w.players[1].pos = Pos::new(4, 4);
    wait(&mut w, 1_000);
    w.harm(1, 100);
    assert!(!w.players[1].is_alive() && w.players[1].fell.is_none());
}

#[test]
fn a_bomb_falls_into_a_hole_and_the_hammer_mends_it() {
    let mut w = with(Experiment::Holes, 2);
    w.players[0].kick = 1;
    w.set_floor(Pos::new(6, 0), Floor::Hole);
    drop_bomb(&mut w, 0);
    let bomb = w.bombs.remove(0);
    w.square_mut(bomb.pos).bomb = None;
    w.square_mut(Pos::new(5, 0)).bomb = Some(bomb.id);
    w.bombs.push(Bomb { pos: Pos::new(5, 0), kicked: Some(Dir::Right), ..bomb });
    let heard = wait(&mut w, 1_000);
    assert!(w.bombs.is_empty() && heard.contains(&Sound::Fall));
    w.hammer(Pos::new(6, 0));
    assert_eq!(w.square(Pos::new(6, 0)).unwrap().floor, Floor::Whole);
}

// --- Stopwatch -----------------------------------------------------------------------------------

#[test]
fn only_the_owner_of_the_stopwatch_moves() {
    let mut w = with(Experiment::Stopwatch, 2);
    hold(&mut w, 0, ItemKind::Stopwatch);
    assert!(use_item(&mut w, 0).contains(&Sound::TimeStops));
    let heard = run(&mut w, 1_000, &[going(Dir::Up), going(Dir::Right)]);
    assert!(w.is_time_stopped() && w.players[0].pos.y >= 4 && w.players[1].pos == Pos::new(2, 0), "{:?}", w.players[0].pos);
    assert!(!heard.contains(&Sound::TimeGoesOn));
    let heard = run(&mut w, 4_100, &[]);
    assert!(heard.contains(&Sound::TimeGoesOn) && !w.is_time_stopped());
    // What was pressed meanwhile is not kept.
    assert_eq!(w.players[1].pos, Pos::new(2, 0));
}

#[test]
fn fuses_wait_while_time_stands_still_and_nothing_hurts() {
    let mut w = with(Experiment::Stopwatch, 2);
    w.players[1].pos = Pos::new(20, 10);
    // A fire where the player stands.
    w.fire_beam(Pos::new(1, 0), Dir::Left, false);
    hold(&mut w, 0, ItemKind::Stopwatch);
    use_item(&mut w, 0);
    let health = w.players[0].health;
    w.players[0].pos = Pos::new(4, 4);
    drop_bomb(&mut w, 0);
    let fuse = w.bombs[0].explodes_at.unwrap() - w.now;
    w.players[0].pos = Pos::new(0, 0);
    wait(&mut w, 4_000);
    assert_eq!(w.players[0].health, health);
    assert_eq!(w.bombs[0].explodes_at.unwrap() - w.now, fuse);
    wait(&mut w, 1_200 + fuse);
    assert!(w.bombs.is_empty());
}

#[test]
fn a_laser_goes_off_once_when_time_goes_on() {
    let mut w = with(Experiment::Stopwatch, 2);
    w.players[0].pos = Pos::new(4, 4);
    hold(&mut w, 0, ItemKind::Stopwatch);
    use_item(&mut w, 0);
    hold(&mut w, 0, ItemKind::Laser);
    let before = w.players[0].item.charges;
    for _ in 0..5 {
        use_item(&mut w, 0);
        wait(&mut w, 600);
    }
    assert!(w.explosions.is_empty() && w.players[0].item.charges == before - 1);
    while w.is_time_stopped() {
        wait(&mut w, TICK_MS);
    }
    assert!(!w.explosions.is_empty());
}

#[test]
fn a_kicked_bomb_needs_whoever_kicked_it_until_time_goes_on() {
    for smooth in [true, false] {
        let mut w = board(Level::Temple, &[Experiment::Stopwatch], 2, smooth);
        w.players[1].pos = Pos::new(20, 10);
        w.players[0].pos = Pos::new(2, 4);
        w.players[0].kick = 1;
        drop_bomb(&mut w, 0);
        w.players[0].pos = Pos::new(0, 4);
        hold(&mut w, 0, ItemKind::Stopwatch);
        use_item(&mut w, 0);
        run(&mut w, 1_300, &[going(Dir::Right)]);
        let pushed = w.bombs[0].pos.x;
        assert!(pushed > 3, "{smooth} {pushed} {:?}", w.players[0].pos);
        run(&mut w, 1_000, &[going(Dir::Left)]);
        let left = w.bombs[0].pos.x;
        assert!(left - pushed <= 1);
        wait(&mut w, 500);
        assert_eq!(w.bombs[0].pos.x, left);
        while w.is_time_stopped() {
            wait(&mut w, TICK_MS);
        }
        wait(&mut w, 700);
        assert!(w.bombs[0].pos.x > left, "{smooth}");
    }
}

// --- The feast -------------------------------------------------------------------------------------

fn feast(players: usize) -> World {
    let mut w = with(Experiment::Glutton, players);
    wall(&mut w, 10, 10);
    w.place_item(Pos::new(12, 10), ItemKind::Laser);
    w.players[0].pos = Pos::new(6, 6);
    drop_bomb(&mut w, 0);
    w.players[0].pos = Pos::new(8, 10);
    w.place_item(Pos::new(8, 10), ItemKind::Glutton);
    assert!(wait(&mut w, TICK_MS).contains(&Sound::FeastBegins));
    w
}

#[test]
fn a_feast_puts_the_round_aside_and_brings_it_back() {
    let mut w = feast(3);
    assert!(w.bombs.is_empty() && w.square(Pos::new(10, 10)).unwrap().morsel == Some(Morsel::Candy));
    assert_eq!(w.square(Pos::new(20, 10)).unwrap().morsel, Some(Morsel::Chili));
    w.players[0].health = 50;
    run(&mut w, 1_200 + 1_300, &[going(Dir::Right)]);
    assert!(w.feast.as_ref().unwrap().eaten >= 2);
    assert_eq!(w.players[0].health, 52);
    let heard = wait(&mut w, 15_000);
    assert!(heard.contains(&Sound::FeastEnds) && w.feast.is_none());
    assert_eq!(w.square(Pos::new(10, 10)).unwrap().tile, Tile::Block);
    assert_eq!(w.square(Pos::new(12, 10)).unwrap().item.kind, ItemKind::Laser);
    assert_eq!(w.players[0].pos, Pos::new(8, 10));
    assert_eq!(w.players[0].health, 52);
    assert_eq!(w.bombs.len(), 1);
    let left = w.bombs[0].explodes_at.unwrap() - w.now;
    assert!(left > 0);
    wait(&mut w, left + 1_300);
    assert!(w.bombs.is_empty());
}

#[test]
fn imps_catch_the_glutton_at_once() {
    let mut w = feast(3);
    // Nobody is caught in the first moment.
    w.players[1].pos = w.players[0].pos;
    wait(&mut w, 1_200 + 1_400);
    assert_eq!([w.players[0].health, w.players[1].health], [100; 2]);
    assert!(wait(&mut w, 200).contains(&Sound::GluttonCaught));
    assert!(w.feast.is_none() && !w.players[0].is_alive() && w.tally.players[0].died_at.is_some());
    assert_eq!(w.players[1].health, 100);
}

#[test]
fn a_chili_turns_a_feast_around() {
    let mut w = feast(3);
    wait(&mut w, 1_200 + 1_600);
    w.players[1].pos = Pos::new(20, 9);
    w.players[0].pos = Pos::new(20, 10);
    let usual = w.delay_of(0);
    assert_eq!(w.delay_of(1), usual);
    let heard = wait(&mut w, 100);
    assert!(heard.contains(&Sound::ChiliEaten) && w.delay_of(0) == usual && w.delay_of(1) > usual);
    w.players[1].pos = w.players[0].pos;
    assert!(wait(&mut w, 100).contains(&Sound::ImpEaten));
    assert!(!w.players[1].is_alive());
    wait(&mut w, 14_000);
    assert!(w.feast.is_none() && !w.players[1].is_alive() && w.tally.players[1].died_at.is_some());
}

// --- Shells --------------------------------------------------------------------------------------

#[test]
fn a_turtle_shell_keeps_off_what_comes_from_behind() {
    for (facing, is_hurt) in [(Dir::Left, true), (Dir::Right, false), (Dir::Up, true)] {
        let mut w = with(Experiment::TurtleShell, 2);
        w.players[0].pos = Pos::new(4, 4);
        w.players[0].facing = Dir::Right;
        w.players[1].pos = Pos::new(7, 4);
        w.players[1].facing = facing;
        hold(&mut w, 1, ItemKind::TurtleShell);
        hold(&mut w, 0, ItemKind::Laser);
        wait(&mut w, 500);
        let mut heard = use_item(&mut w, 0);
        heard.extend(wait(&mut w, 500));
        assert_eq!(w.players[1].health < 100, is_hurt, "{facing:?}");
        assert_eq!(heard.contains(&Sound::Clank), !is_hurt);
    }
}

#[test]
fn a_turtle_shell_keeps_off_claws_and_teeth_from_behind() {
    for (facing, is_hurt) in [(Dir::Left, true), (Dir::Right, false), (Dir::Up, true)] {
        // A player who is a werewolf, and then the alien.
        let mut w = with(Experiment::TurtleShell, 2);
        w.players[0].pos = Pos::new(4, 4);
        w.players[0].become_werewolf(0);
        w.players[0].facing = Dir::Right;
        w.players[1].pos = Pos::new(5, 4);
        w.players[1].facing = facing;
        hold(&mut w, 1, ItemKind::TurtleShell);
        wait(&mut w, 1_000);
        let mut heard = run(&mut w, TICK_MS, &[bombing()]);
        heard.extend(wait(&mut w, 300));
        assert_eq!(w.players[1].health < 100, is_hurt, "{facing:?} {heard:?}");
        assert_eq!(heard.contains(&Sound::Clank), !is_hurt);

        let mut w = with(Experiment::TurtleShell, 2);
        w.players[0].pos = Pos::new(20, 10);
        w.players[1].pos = Pos::new(5, 4);
        w.players[1].facing = facing;
        hold(&mut w, 1, ItemKind::TurtleShell);
        w.send_npc(NpcKind::Alien, Pos::new(4, 4), None);
        let heard = wait(&mut w, 1_600);
        assert!(heard.contains(&Sound::AlienBites));
        assert_eq!(w.players[1].health < 100, is_hurt, "{facing:?}");
    }
}

#[test]
fn a_bomb_with_a_shell_waits_for_its_own_fuse() {
    for shelled in [false, true] {
        let mut w = with(Experiment::BombShells, 2);
        w.players[1].pos = Pos::new(20, 10);
        w.players[0].max_bombs = 2;
        w.place_item(Pos::new(0, 0), ItemKind::BombShell);
        wait(&mut w, TICK_MS);
        assert_eq!(w.players[0].item.kind, ItemKind::BombShell);
        if !shelled {
            // Any other item takes its place, and then bombs are what they were.
            w.place_item(Pos::new(0, 0), ItemKind::ShortFuse);
            wait(&mut w, TICK_MS);
        }
        w.players[0].pos = Pos::new(4, 4);
        drop_bomb(&mut w, 0);
        w.players[0].pos = Pos::new(1, 4);
        w.players[0].facing = Dir::Right;
        hold(&mut w, 0, ItemKind::Laser);
        wait(&mut w, 500);
        use_item(&mut w, 0);
        wait(&mut w, 500);
        assert_eq!(w.bombs.len(), shelled as usize);
        // And nothing gets past it.
        w.players[0].pos = Pos::new(20, 0);
        wait(&mut w, 6_000);
        assert!(w.bombs.is_empty());
    }
}

// --- Mommet, foam, firefighters, ghost ----------------------------------------------------------

#[test]
fn a_mommet_passes_on_two_fifths_to_somebody_else() {
    let mut w = with(Experiment::Mommet, 3);
    w.players[0].pos = Pos::new(4, 4);
    hold(&mut w, 0, ItemKind::Mommet);
    use_item(&mut w, 0);
    assert_eq!(w.things.len(), 1);
    w.players[0].pos = Pos::new(6, 4);
    w.players[1].pos = Pos::new(4, 7);
    w.players[2].pos = Pos::new(20, 0);
    // Small amounts add up, and it stands for 125 health.
    for _ in 0..62 {
        w.hurt_things(Pos::new(4, 4), 2);
    }
    assert_eq!((w.things.len(), w.players[1].health), (1, 51));
    w.hurt_things(Pos::new(4, 4), 2);
    assert!(w.things.is_empty());
    let health: Vec<i32> = w.players.iter().map(|p| p.health).collect();
    assert_eq!(health, [100, 50, 100]);
    hold(&mut w, 0, ItemKind::Mommet);
    use_item(&mut w, 0);
    assert!(wait(&mut w, 8_100).contains(&Sound::MommetGone) && w.things.is_empty());
}

#[test]
fn foam_leaves_nothing_of_bombs() {
    let mut w = with(Experiment::Extinguisher, 2);
    w.players[0].pos = Pos::new(7, 4);
    drop_bomb(&mut w, 0);
    w.players[0].pos = Pos::new(4, 4);
    w.players[0].facing = Dir::Right;
    hold(&mut w, 0, ItemKind::Extinguisher);
    assert!(use_item(&mut w, 0).contains(&Sound::Spray));
    assert!(w.bombs.is_empty() && w.square(Pos::new(7, 4)).unwrap().tile == Tile::Empty);
    assert!(!w.has_bomb(Pos::new(7, 4)) && w.is_walkable(Pos::new(7, 4)));
    assert_eq!(w.players[0].item.charges, 3);
}

#[test]
fn firefighters_put_out_all_they_can_reach_and_leave() {
    let mut w = with(Experiment::Firefighters, 2);
    for at in [Pos::new(4, 4), Pos::new(9, 4), Pos::new(4, 8), Pos::new(12, 8)] {
        w.players[1].pos = at;
        w.players[1].max_bombs = 9;
        drop_bomb(&mut w, 1);
    }
    w.players[1].pos = Pos::new(20, 0);
    hold(&mut w, 0, ItemKind::Firefighters);
    w.players[0].pos = Pos::new(6, 4);
    assert!(use_item(&mut w, 0).contains(&Sound::Siren));
    assert_eq!(w.npcs.len(), 3);
    wait(&mut w, 2_500);
    assert!(w.bombs.is_empty(), "{:?}", w.npcs);
    assert_eq!(w.squares().filter(|(_, s)| s.tile == Tile::Block).count(), 0);
    assert!(w.players.iter().all(|p| p.health == 100));
    wait(&mut w, 8_000);
    assert!(w.npcs.is_empty());
}

#[test]
fn a_ghost_steals_and_takes_half_the_damage() {
    let mut w = with(Experiment::Ghost, 3);
    hold(&mut w, 1, ItemKind::Laser);
    w.players[1].item.charges = 2;
    hold(&mut w, 0, ItemKind::Ghost);
    use_item(&mut w, 0);
    assert!(w.players[0].item.kind == ItemKind::Laser && w.players[0].item.charges == 2);
    assert_eq!(w.players[1].item.kind, ItemKind::None);
    for _ in 0..5 {
        w.harm(0, 5);
    }
    assert_eq!(w.players[0].health, 88);
    wait(&mut w, 4_100);
    w.harm(0, 5);
    assert_eq!(w.players[0].health, 83);
}

// --- Aliens --------------------------------------------------------------------------------------

#[test]
fn a_hit_from_the_front_gets_a_facehugger_off() {
    for (way, is_off) in [(Some(Dir::Left), true), (Some(Dir::Right), false), (Some(Dir::Up), false), (None, false)] {
        let mut w = with(Experiment::Facehugger, 2);
        w.players[0].facing = Dir::Right;
        w.players[0].alien = Some(w.now);
        w.harm_from(0, 10, way);
        assert_eq!((w.players[0].alien.is_none(), w.players[0].health), (is_off, 90), "{way:?}");
        // Later there is nothing left to hit.
        w.players[0].alien = Some(w.now - HUG_MS);
        w.harm_from(0, 10, way);
        assert!(w.players[0].alien.is_some());
    }
    // Flames that run towards their face, and one that kills.
    let mut w = with(Experiment::Facehugger, 2);
    w.players[0].pos = Pos::new(4, 4);
    w.players[0].facing = Dir::Right;
    (w.players[0].alien, w.players[0].health) = (Some(0), 5);
    w.fire_beam(Pos::new(6, 4), Dir::Left, true);
    let heard = wait(&mut w, 500);
    assert!(!w.players[0].is_alive() && heard.contains(&Sound::AlienDies) && w.npcs.is_empty());
}

#[test]
fn a_full_healing_potion_cures_what_a_facehugger_left() {
    for kind in [ItemKind::HealthMedicine, ItemKind::DoubleHealthMedicine] {
        let mut w = with(Experiment::Facehugger, 2);
        wait(&mut w, 100);
        w.players[0].alien = Some(w.now);
        w.place_item(Pos::new(0, 0), kind);
        wait(&mut w, 100);
        assert!(w.players[0].alien.is_some(), "it still sits there");
        wait(&mut w, HUG_MS);
        if kind == ItemKind::DoubleHealthMedicine {
            // The second dose is good for that, even in full health.
            assert_eq!(w.players[0].health, 100);
            use_item(&mut w, 0);
            assert_eq!(w.players[0].item.charges, 0);
        } else {
            w.place_item(Pos::new(0, 0), kind);
            wait(&mut w, 100);
        }
        assert!(w.players[0].alien.is_none());
        assert!(!wait(&mut w, 20_000).contains(&Sound::AlienBorn) && w.players[0].health == 100);
    }
}

#[test]
fn eggs_are_rare() {
    let mut w = with(Experiment::Facehugger, 2);
    let eggs = (0..40_000).filter(|_| w.rates.has_egg(w.level, w.experiments, &mut w.rng)).count();
    assert!((70..180).contains(&eggs), "{eggs}");
}

#[test]
fn an_egg_can_be_destroyed_or_hatches() {
    let mut w = with(Experiment::Facehugger, 2);
    w.lay_egg(Pos::new(10, 5));
    assert!(!w.is_walkable(Pos::new(10, 5)));
    w.hurt_things(Pos::new(10, 5), 12);
    assert!(w.things.is_empty());
    w.lay_egg(Pos::new(10, 5));
    assert!(wait(&mut w, 12_100).contains(&Sound::EggHatches));
    assert!(w.npcs.len() == 1 && w.npcs[0].kind == NpcKind::Facehugger);
}

#[test]
fn a_facehugger_stops_at_blocks_and_ends_in_an_alien() {
    let mut w = with(Experiment::Facehugger, 2);
    w.players[1].pos = Pos::new(20, 10);
    (0..11).for_each(|y| wall(&mut w, 3, y));
    w.send_npc(NpcKind::Facehugger, Pos::new(8, 0), None);
    wait(&mut w, 4_000);
    assert!(w.npcs[0].pos == Pos::new(4, 0) && w.players[0].alien.is_none(), "{:?}", w.npcs);
    w.clear_blocks();
    assert!(wait(&mut w, 2_000).contains(&Sound::Caught));
    assert!(w.npcs.is_empty() && w.players[0].alien.is_some());
    let caught = w.players[0].alien.unwrap();
    let left = caught + 19_900 - w.now;
    wait(&mut w, left);
    assert_eq!(w.players[0].health, 100);
    let heard = wait(&mut w, 13_000);
    assert!(heard.contains(&Sound::AlienBorn) && !w.players[0].is_alive());
    assert!(w.npcs.iter().any(|n| n.kind == NpcKind::Alien));
    // And it goes for whoever is left.
    let heard = wait(&mut w, 20_000);
    assert!(heard.contains(&Sound::AlienBites) && w.players[1].health < 100);
}

// --- The graveyard -------------------------------------------------------------------------------

fn graveyard(players: usize) -> World {
    let mut w = board(Level::Graveyard, &[], players, true);
    // The stones are gone, so the dead come, and are sent away.
    w.step(&[]);
    w.npcs.clear();
    w
}

#[test]
fn the_last_cursed_stone_raises_one_zombie_for_everybody() {
    let config = Config { level: Level::Graveyard, players: 3, width: 21, height: 11, veteran: false, smooth: true, experiments: Experiments::NONE, rates: Default::default(), bots: Default::default() };
    let mut w = World::new(config, 4);
    let stones: Vec<Pos> = w.squares().filter(|(_, s)| s.has_eyes).map(|(p, _)| p).collect();
    assert_eq!(stones.len(), 5);
    for pos in stones {
        assert!(w.npcs.is_empty());
        w.hammer(pos);
        w.step(&[]);
    }
    assert!(w.events.contains(&Event::Sound(Sound::DeadRise)) && w.wolf.is_none());
    let mut prey: Vec<_> = w.npcs.iter().map(|n| n.goal.unwrap()).collect();
    prey.sort();
    assert_eq!(prey, [0, 1, 2]);
}

#[test]
fn zombies_are_slower_and_angels_take_half() {
    for angel in [false, true] {
        let mut w = graveyard(2);
        w.players[1].pos = Pos::new(0, 10);
        w.players[0].has_angel = angel;
        w.send_npc(NpcKind::Zombie, Pos::new(10, 0), Some(0));
        wait(&mut w, Undead::RISE_MS + 1_990);
        // Ten tiles for players, and three quarters of that for them.
        assert!((2..=3).contains(&w.npcs[0].pos.x), "{:?}", w.npcs[0]);
        w.npcs[0].health = 10_000;
        while w.players[0].health == 100 {
            wait(&mut w, TICK_MS);
        }
        let before = w.players[0].health;
        wait(&mut w, 1_000);
        assert_eq!(before - w.players[0].health, if angel { 20 } else { 40 });
    }
}

#[test]
fn the_dead_walk_again_and_can_only_force_a_tie() {
    let mut w = graveyard(2);
    w.players[0].speed_ups = 2;
    let pace = step_delay(2);
    hold(&mut w, 0, ItemKind::Laser);
    w.harm(0, 100);
    let p = &w.players[0];
    assert!(p.is_alive() && !p.is_human() && p.item.kind == ItemKind::None);
    assert!((w.delay_of(0) - pace * 4 / 3).abs() <= 1);
    assert!(!w.is_over());
    // On the way out of the ground nothing hurts them.
    w.harm(0, 100);
    assert!(w.players[0].is_alive());
    wait(&mut w, Undead::RISE_MS);
    w.place_item(Pos::new(1, 0), ItemKind::Laser);
    run(&mut w, 1_500, &[going(Dir::Right)]);
    assert!(w.players[0].item.kind == ItemKind::None && w.players[1].health < 100);
    let mut tie = w.clone();
    tie.harm(1, 1_000);
    assert!(tie.is_over() && tie.winner().is_none());
    w.harm(0, 1_000);
    assert!(w.is_over() && w.winner() == Some(1));
}
