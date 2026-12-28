use super::*;
use crate::{Config, PlayerInput};

const STEP: i64 = TICK_MS;

fn woods(players: usize, seed: u64) -> World {
    World::new(Config { level: Level::Woods, players, width: 21, height: 11, veteran: false, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() }, seed)
}

fn wait(w: &mut World, ms: i64) -> Vec<Sound> {
    let mut heard = vec![];
    for _ in 0..ms / STEP {
        w.step(&[]);
        heard.extend(w.events.iter().filter_map(|e| if let crate::Event::Sound(s) = e { Some(*s) } else { None }));
    }
    heard
}

/// Without blocks, and the werewolf in the middle of it all.
fn hunted(players: usize) -> World {
    let mut w = woods(players, 1);
    w.close_eyes();
    w.clear_blocks();
    while !w.wolf.as_ref().is_some_and(Werewolf::is_on_board) {
        w.step(&[]);
        assert!(w.now < 20_000);
    }
    w
}

#[test]
fn a_turtle_shell_is_enough_against_a_werewolf_behind_it() {
    // It comes from the left.
    for (facing, is_hurt) in [(Dir::Right, false), (Dir::Left, true)] {
        let mut w = hunted(2);
        w.players[0].pos = Pos::new(8, 4);
        w.players[0].facing = facing;
        w.players[0].item = crate::Item::new(ItemKind::TurtleShell, w.now);
        w.players[1].pos = Pos::new(20, 10);
        move_wolf(&mut w, Pos::new(5, 4));
        let mut heard = vec![];
        while !heard.iter().any(|s| matches!(s, Sound::Claw | Sound::Bite)) {
            heard = wait(&mut w, STEP);
        }
        assert_eq!((w.players[0].health < 100, heard.contains(&Sound::Clank)), (is_hurt, !is_hurt), "{facing:?}");
    }
}

fn move_wolf(w: &mut World, pos: Pos) {
    let wolf = w.wolf.as_mut().unwrap();
    (wolf.pos, wolf.offset) = (pos, Offset::default());
}

#[test]
fn five_blocks_look_back() {
    for seed in 0..20 {
        let w = woods(4, seed);
        let eyes: Vec<_> = w.squares().filter(|(_, s)| s.has_eyes).collect();
        assert!(eyes.len() == 5 && w.eyes() == 5 && eyes.iter().all(|(_, s)| s.tile == Tile::Block));
    }
    let elsewhere = World::new(Config::default(), 3);
    assert_eq!(elsewhere.eyes(), 0);
}

#[test]
fn the_last_pair_of_eyes_calls_the_werewolf() {
    let mut w = woods(2, 4);
    let eyes: Vec<Pos> = w.squares().filter(|(_, s)| s.has_eyes).map(|(p, _)| p).collect();
    for pos in &eyes {
        assert!(w.wolf.is_none());
        w.hammer(*pos);
        // A new block in the same place has none.
        w.hammer(*pos);
        w.step(&[]);
    }
    assert!(w.is_howling() && w.eyes() == 0);
    assert!(w.events.contains(&crate::Event::Sound(Sound::Howl)));
}

#[test]
fn time_stands_still_while_it_howls() {
    let mut w = woods(2, 5);
    w.add_bomb(w.players[0].pos, 0);
    w.players[1].infect(0);
    w.players[1].max_bombs = 0;
    wait(&mut w, 500);
    w.close_eyes();
    w.step(&[]);
    let before = w.clone();
    let push = PlayerInput { held: [true; 4], bomb: true, ..Default::default() };
    for _ in 0..(Werewolf::HOWL_MS - 500) / STEP {
        w.step(&[push, push]);
        assert!(w.is_howling());
    }
    let passed = w.now - before.now;
    assert_eq!(w.players[0].pos, before.players[0].pos);
    assert_eq!(w.bombs[0].explodes_at.unwrap() - w.now, before.bombs[0].explodes_at.unwrap() - before.now);
    assert_eq!(w.players[1].sick_since.unwrap(), before.players[1].sick_since.unwrap() + passed);
    assert!(w.torches_burn());
    wait(&mut w, 600);
    assert!(!w.is_howling() && !w.torches_burn() && w.bombs.len() == 1);
}

#[test]
fn it_comes_over_the_border_and_attacks() {
    let mut w = hunted(3);
    let wolf = w.wolf.clone().unwrap();
    assert!(wolf.pos.x == 0 || wolf.pos.y == 0 || wolf.pos.x == 20 || wolf.pos.y == 10, "{wolf:?}");
    assert!(!w.torches_burn());
    let heard = wait(&mut w, Werewolf::DARK_MS);
    assert!(w.torches_burn() && heard.contains(&Sound::TorchesLit));
    let heard = wait(&mut w, 40_000);
    assert!(heard.contains(&Sound::Bite) && heard.contains(&Sound::Claw));
    assert!(w.players.iter().any(|p| !p.is_alive()), "nobody can stand still and live");
}

#[test]
fn attacks_take_turns_twice_a_second() {
    let mut w = hunted(2);
    let mut hits = vec![];
    w.players[0].health = 100;
    move_wolf(&mut w, Pos::new(10, 4));
    (w.players[0].pos, w.players[1].pos) = (Pos::new(11, 4), Pos::new(9, 4));
    let mut last = w.wolf.as_ref().unwrap().claws.count;
    while hits.len() < 6 {
        (w.players[0].health, w.players[1].health) = (100, 100);
        w.step(&[]);
        let claws = w.wolf.as_ref().unwrap().claws;
        if claws.count != last {
            hits.push((claws.attack(), w.now));
            last = claws.count;
            assert!(w.players.iter().any(|p| p.health == 100 - claws.attack().damage()));
        }
    }
    let first = hits.iter().position(|h| h.0 == Attack::LeftClaw).unwrap();
    let kinds: Vec<Attack> = hits[first..].iter().map(|h| h.0).take(3).collect();
    assert_eq!(kinds, [Attack::LeftClaw, Attack::Bite, Attack::RightClaw]);
    assert!(hits.windows(2).all(|h| h[1].1 - h[0].1 == ATTACK_MS), "{hits:?}");
}

#[test]
fn it_breaks_through_blocks() {
    let mut w = hunted(2);
    let wall = [Pos::new(1, 0), Pos::new(0, 1)];
    wall.iter().for_each(|p| w.square_mut(*p).tile = Tile::Block);
    w.players[0].pos = Pos::new(0, 0);
    w.players[1].pos = Pos::new(0, 0);
    move_wolf(&mut w, Pos::new(8, 0));
    let heard = wait(&mut w, 4_000);
    assert!(heard.contains(&Sound::Smash));
    assert!(w.players[0].health < 100);
}

#[test]
fn it_hunts_everybody_and_longer_on_large_boards() {
    for (size, least, most) in [((21, 11), 5_000, 10_000), ((99, 99), 29_000, 60_000)] {
        let config = Config { level: Level::Woods, players: 4, width: size.0, height: size.1, veteran: false, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() };
        let mut w = World::new(config, 2);
        w.close_eyes();
        w.clear_blocks();
        let (mut targets, mut since, mut last) = (std::collections::BTreeSet::new(), 0, None);
        for _ in 0..200_000 / STEP {
            w.players.iter_mut().for_each(|p| p.health = 100);
            w.step(&[]);
            let target = w.wolf.as_ref().and_then(|w| w.target);
            if target != last {
                if last.is_some() {
                    assert!((least..=most + STEP).contains(&(w.now - since)), "{}", w.now - since);
                }
                (since, last) = (w.now, target);
                targets.extend(target);
            }
        }
        assert!(targets.len() > 2, "{targets:?}");
    }
}

#[test]
fn it_runs_like_somebody_without_rollerskates() {
    let mut w = hunted(2);
    (w.players[0].pos, w.players[1].pos) = (Pos::new(20, 0), Pos::new(20, 0));
    move_wolf(&mut w, Pos::new(0, 0));
    let start = w.now;
    while w.wolf.as_ref().unwrap().pos.x < 10 {
        w.step(&[]);
    }
    // To the edge of the tenth tile.
    let expected = 9.5 * step_delay(0) as f64;
    assert!(((w.now - start) as f64 - expected).abs() < 30.0, "{} ms", w.now - start);
}

#[test]
fn a_hit_stuns_it() {
    let mut w = hunted(2);
    (w.players[0].pos, w.players[1].pos) = (Pos::new(20, 0), Pos::new(20, 0));
    move_wolf(&mut w, Pos::new(0, 0));
    wait(&mut w, 100);
    let place = |w: &World| w.wolf.as_ref().map(|w| (w.pos, w.offset)).unwrap();
    let before = place(&w);
    w.hurt_wolf(1, ExplosionKind::Rocket);
    wait(&mut w, Werewolf::STUN_MS - STEP);
    assert_eq!(place(&w), before);
    // Another hit so soon doesn't.
    w.hurt_wolf(1, ExplosionKind::Rocket);
    wait(&mut w, 200);
    assert_ne!(place(&w), before);
}

#[test]
fn beams_stun_it_half_of_the_time() {
    for kind in [ItemKind::Laser, ItemKind::Flamethrower] {
        let mut w = hunted(2);
        (w.players[0].pos, w.players[1].pos) = (Pos::new(4, 4), Pos::new(20, 0));
        w.players[0].facing = Dir::Right;
        let fire = PlayerInput { use_item: true, use_held: true, ..Default::default() };
        let (mut stunned, steps) = (0, 10_000 / STEP);
        for _ in 0..steps {
            move_wolf(&mut w, Pos::new(7, 4));
            w.wolf.as_mut().unwrap().health = Werewolf::HEALTH;
            w.players[0].item = Item { charges: 5, ..Item::new(kind, 0) };
            w.step(&[fire]);
            stunned += i64::from(w.wolf.as_ref().unwrap().is_stunned(w.now));
        }
        assert!((45..=55).contains(&(stunned * 100 / steps)), "{kind:?}: {stunned} of {steps}");
    }
}

#[test]
fn it_runs_into_bombs_and_sets_them_off() {
    let mut w = hunted(2);
    (w.players[0].pos, w.players[1].pos) = (Pos::new(20, 4), Pos::new(20, 4));
    move_wolf(&mut w, Pos::new(0, 4));
    let bomb = Pos::new(6, 4);
    w.add_bomb(bomb, 0);
    w.bombs.iter_mut().for_each(|b| b.explodes_at = None);
    let mut last = Pos::new(0, 4);
    while !w.bombs.is_empty() {
        w.step(&[]);
        last = w.wolf.as_ref().unwrap().pos;
        assert!(last.y == 4 && w.now < 40_000, "{last:?}");
    }
    assert_eq!(last, Pos::new(5, 4));
    // It stands right next to it, and stays there until the fire is out.
    while w.has_fire(bomb) {
        w.step(&[]);
        assert_eq!(w.wolf.as_ref().unwrap().pos, last);
    }
    let left = w.wolf.as_ref().unwrap().health;
    assert!(left < Werewolf::HEALTH, "{left}");
    // And on it goes, also past those that are dropped right in front of it.
    wait(&mut w, 1_000);
    let ahead = w.wolf.as_ref().unwrap().pos + Dir::Right;
    w.add_bomb(ahead, 0);
    w.bombs.iter_mut().for_each(|b| b.explodes_at = None);
    wait(&mut w, 700);
    assert!(w.bombs.is_empty());
}

#[test]
fn popsicles_freeze_it() {
    for (kind, ms) in [(ItemKind::Popsicle, 2_500), (ItemKind::TwinPop, 4_000)] {
        for smooth in [true, false] {
            let mut w = hunted(2);
            w.smooth = smooth;
            // It comes close enough by itself.
            (w.players[0].pos, w.players[1].pos) = (Pos::new(10, 4), Pos::new(11, 4));
            w.players[0].item = Item::new(kind, w.now);
            move_wolf(&mut w, Pos::new(7, 4));
            while !w.wolf.as_ref().unwrap().is_iced(w.now) {
                w.step(&[]);
                assert!(w.now < 40_000);
            }
            assert_eq!(w.players[0].item.kind, ItemKind::None);
            // The other one does not get the rest.
            assert!(!w.players[1].is_frozen(w.now));
            let state = |w: &World| (w.wolf.as_ref().map(|w| (w.pos, w.offset, w.claws.count)), w.players[0].health + w.players[1].health);
            let before = state(&w);
            wait(&mut w, ms - 2 * STEP);
            assert_eq!(state(&w), before);
            // It can still be hurt, and a second popsicle is not wasted on it.
            w.hurt_wolf(5, ExplosionKind::Rocket);
            assert!(w.wolf.as_ref().unwrap().health < Werewolf::HEALTH);
            assert!(!w.freeze_wolf(spot(before.0.unwrap().0, before.0.unwrap().1), 100));
            wait(&mut w, 1_000);
            assert!(state(&w).1 < before.1);
        }
    }
}

#[test]
fn it_slips_on_banana_peels() {
    for wall in [Tile::Empty, Tile::Block] {
        let mut w = hunted(2);
        (w.players[0].pos, w.players[1].pos) = (Pos::new(6, 4), Pos::new(6, 4));
        move_wolf(&mut w, Pos::new(0, 4));
        w.square_mut(Pos::new(3, 4)).banana_peel = true;
        w.square_mut(Pos::new(9, 4)).tile = wall;
        while !w.wolf.as_ref().unwrap().is_slipping(w.now) {
            w.step(&[]);
            assert!(w.now < 40_000);
        }
        assert!(!w.square(Pos::new(3, 4)).unwrap().banana_peel);
        assert_eq!(w.wolf.as_ref().unwrap().pos, Pos::new(3, 4));
        let (attacks, health) = (w.wolf.as_ref().unwrap().claws.count, w.players[0].health);
        // Right past the players and until something is in the way, without doing anything.
        wait(&mut w, SLIP_MS - 2 * STEP);
        let wolf = w.wolf.as_ref().unwrap();
        assert!(wolf.is_slipping(w.now) && wolf.claws.count == attacks && w.players[0].health == health);
        if wall == Tile::Block {
            assert_eq!((wolf.pos, wolf.offset), (Pos::new(8, 4), Offset::default()));
        } else {
            assert!(wolf.pos.x > 12 && wolf.pos.y == 4, "{:?}", wolf.pos);
        }
        // Then it is up again.
        wait(&mut w, 3_000);
        assert!(!w.wolf.as_ref().unwrap().is_slipping(w.now) && w.wolf.as_ref().unwrap().claws.count > attacks);
    }
}

#[test]
fn missiles_go_for_the_werewolf() {
    for smooth in [true, false] {
        let mut w = hunted(3);
        w.smooth = smooth;
        let spots = [Pos::new(0, 0), Pos::new(4, 0), Pos::new(0, 4)];
        (0..3).for_each(|i| w.players[i].pos = spots[i]);
        move_wolf(&mut w, Pos::new(10, 10));
        let goals = |w: &mut World| -> std::collections::BTreeSet<_> {
            w.rockets.clear();
            (0..30).for_each(|_| assert!(w.launch_rocket(0)));
            w.rockets.iter().map(|r| { let p = w.rocket_goal(r); (p.x, p.y) }).collect()
        };
        assert_eq!(Vec::from_iter(goals(&mut w)), [(10, 10)]);
        // Not before it is on the board, nor when it is dead. Those on the way change their minds.
        for phase in [WolfPhase::Howling, WolfPhase::Stalking, WolfPhase::Lurking, WolfPhase::Leaping, WolfPhase::Dead] {
            w.wolf.as_mut().unwrap().phase = phase;
            assert_eq!(Vec::from_iter(goals(&mut w)), [(0, 4), (4, 0)], "{phase:?}");
        }
        w.wolf = None;
        w.become_werewolf(2);
        assert_eq!(Vec::from_iter(goals(&mut w)), [(0, 4)]);
        w.players[2].health = 0;
        assert!(goals(&mut w).contains(&(4, 0)));
        // Nobody is chased by their own.
        w.players[2].health = 100;
        w.rockets.clear();
        w.launch_rocket(2);
        assert_ne!(w.rocket_goal(&w.rockets[0]), spots[2]);
    }
}

#[test]
fn a_missile_finds_the_werewolf() {
    let mut w = hunted(2);
    (w.players[0].pos, w.players[1].pos) = (Pos::new(0, 0), Pos::new(4, 0));
    move_wolf(&mut w, Pos::new(0, 6));
    w.wolf.as_mut().unwrap().iced_until = w.now + 20_000;
    w.launch_rocket(0);
    while !w.rockets.is_empty() {
        w.step(&[]);
    }
    assert!(w.wolf.as_ref().unwrap().health < Werewolf::HEALTH && w.players[1].health == 100);
}

#[test]
fn it_dies_and_leaves_its_head() {
    let mut w = hunted(2);
    move_wolf(&mut w, Pos::new(10, 4));
    w.square_mut(Pos::new(10, 4)).item = Item::new(ItemKind::Pizza, 0);
    w.hurt_wolf(20, ExplosionKind::Rocket);
    assert_eq!(w.wolf.as_ref().unwrap().health, Werewolf::HEALTH - 20);
    w.hurt_wolf(50, ExplosionKind::Rocket);
    assert_eq!(w.wolf.as_ref().unwrap().phase, WolfPhase::Dead);
    let heads = |w: &World| w.squares().filter(|(_, s)| s.item.kind == ItemKind::WerewolfHead).map(|(p, _)| p).collect::<Vec<_>>();
    (w.players[0].pos, w.players[1].pos) = (Pos::new(0, 0), Pos::new(20, 10));
    // Once its body is gone.
    wait(&mut w, Werewolf::DEAD_MS - 50);
    assert_eq!(heads(&w), []);
    wait(&mut w, 100);
    let head = heads(&w)[0];
    assert_eq!(head.distance(Pos::new(10, 4)), 1);
    // Neither bombs nor missiles nor the angel can do anything about it.
    w.players[0].power = 9;
    w.add_bomb(head, 0);
    w.explode_rocket(head, None, spot(head, Offset::default()), None, 0);
    wait(&mut w, 4_000);
    w.add_bomb(head, 0);
    w.angel_fire(head);
    wait(&mut w, 4_000);
    assert_eq!(heads(&w), [head]);
    assert!(w.wolf.is_none() && w.torches_burn());
}

#[test]
fn explosions_hurt_it() {
    let mut w = hunted(2);
    let pos = Pos::new(10, 4);
    move_wolf(&mut w, pos);
    (w.players[0].pos, w.players[1].pos) = (Pos::new(12, 4), Pos::new(0, 0));
    w.players[1].power = 8;
    let cage = [Pos::new(11, 4), Pos::new(9, 4), Pos::new(10, 5), Pos::new(10, 3)];
    cage.iter().for_each(|p| w.square_mut(*p).tile = Tile::Barrier);
    w.add_bomb(pos, 1);
    let heard = wait(&mut w, 3_500);
    assert_eq!(w.wolf.as_ref().unwrap().health, Werewolf::HEALTH - 21);
    assert!(heard.contains(&Sound::WolfHurt));
}

#[test]
fn whoever_takes_the_head_becomes_the_werewolf() {
    let mut w = hunted(2);
    w.wolf = None;
    let here = Pos::new(4, 4);
    (w.players[0].pos, w.players[1].pos) = (here, Pos::new(5, 4));
    // Or the sick ones would drop bombs.
    w.players.iter_mut().for_each(|p| p.max_bombs = 0);
    let p = &mut w.players[0];
    (p.health, p.item, p.sick_since) = (7, Item::new(ItemKind::Detonator, 0), Some(w.now));
    w.place_item(here, ItemKind::WerewolfHead);
    w.step(&[]);
    let p = &w.players[0];
    assert!(p.is_werewolf() && p.health == 100 && p.item.kind == ItemKind::None && !p.is_sick());
    assert_eq!(p.speed_ups, 0);

    // Nothing but rollerskates.
    w.place_item(here, ItemKind::Pizza);
    w.step(&[]);
    assert_eq!(w.square(here).unwrap().item.kind, ItemKind::Pizza);
    w.square_mut(here).item = Item::new(ItemKind::Rollerskates, 0);
    w.step(&[]);
    assert_eq!(w.players[0].speed_ups, 1);

    // The bomb button attacks what is in front, and there are no bombs any more.
    w.players[0].facing = Dir::Right;
    let bomb = PlayerInput { bomb: true, ..Default::default() };
    w.step(&[bomb]);
    assert_eq!((w.players[1].health, w.bombs.len(), w.players[0].health), (100 - 16, 0, 100));
    w.step(&[PlayerInput { use_held: true, ..bomb }]);
    assert_eq!(w.players[1].health, 100 - 16, "not that soon");
    for _ in 0..ATTACK_MS / STEP {
        w.step(&[PlayerInput { use_held: true, ..Default::default() }]);
    }
    // Twice as much as from the one in the woods, for a bite and a claw together.
    assert_eq!(w.players[1].health, 100 - 30);
    // Blocks fall apart, and one that is behind stays.
    w.players[1].pos = Pos::new(0, 0);
    for x in [3, 5] {
        w.square_mut(Pos::new(x, 4)).tile = Tile::Block;
    }
    wait(&mut w, ATTACK_MS);
    w.step(&[bomb]);
    assert_eq!([3, 5].map(|x| w.square(Pos::new(x, 4)).unwrap().tile), [Tile::Block, Tile::Empty]);
}

#[test]
fn it_never_comes_out_of_a_block() {
    let mut rng = crate::Rng::new(3);
    assert!((0..50_000).all(|_| crate::Rates::default().draw(Level::Woods, crate::Experiments::NONE, &mut rng) != ItemKind::WerewolfHead));
}

/// How long it takes through the blocks in a corridor, and when each of them broke.
fn through_blocks(is_player: bool, blocks: &[i32]) -> Vec<i64> {
    let mut w = hunted(2);
    for x in 0..21 {
        for y in [3, 5] {
            w.square_mut(Pos::new(x, y)).tile = Tile::Barrier;
        }
    }
    blocks.iter().for_each(|x| w.square_mut(Pos::new(*x, 4)).tile = Tile::Block);
    (w.players[0].pos, w.players[1].pos) = (Pos::new(20, 4), Pos::new(20, 4));
    if is_player {
        w.wolf = None;
        w.players[0].pos = Pos::new(1, 4);
        w.become_werewolf(0);
    } else {
        move_wolf(&mut w, Pos::new(1, 4));
    }
    let start = w.now;
    let mut broke = vec![];
    let input = PlayerInput { held: [false, false, false, true], use_held: true, ..Default::default() };
    let left = |w: &World| w.squares().filter(|(p, s)| p.y == 4 && s.tile == Tile::Block).count();
    while broke.len() < blocks.len() {
        let before = left(&w);
        w.players[1].health = 100;
        w.step(&[if is_player { input } else { PlayerInput::default() }]);
        if left(&w) < before {
            broke.push(w.now - start);
        }
        assert!(w.now < 60_000);
    }
    broke
}

#[test]
fn it_breaks_blocks_no_faster_than_a_player() {
    // In a row, both do it as fast as they can attack.
    for is_player in [false, true] {
        let broke = through_blocks(is_player, &[4, 5, 6, 7, 8, 9]);
        assert!(broke.windows(2).all(|t| t[1] - t[0] == ATTACK_MS), "{is_player}: {broke:?}");
    }
    // With gaps it stops at each of them, instead of breaking it on the run.
    let blocks = [4, 7, 10, 13, 16];
    let (wolf, player) = (through_blocks(false, &blocks), through_blocks(true, &blocks));
    let walk = 3 * step_delay(WOLF_SPEED);
    assert!(wolf.windows(2).all(|t| t[1] - t[0] == walk + WIND_UP_MS + REST_MS), "{wolf:?}");
    assert!(wolf.last() >= player.last(), "{wolf:?} {player:?}");
}

/// An open board, with the first player as a werewolf in the middle of the left side, looking right.
fn a_werewolf(smooth: bool, speed_ups: u32) -> World {
    let mut w = hunted(3);
    w.wolf = None;
    w.set_smooth(smooth);
    (0..3).for_each(|i| w.players[i].pos = Pos::new(20, 2 * i as i32));
    (w.players[0].pos, w.players[0].speed_ups, w.players[0].facing) = (Pos::new(2, 4), speed_ups, Dir::Right);
    w.players[0].next_move = w.now;
    w.become_werewolf(0);
    w
}

fn across(w: &World) -> i32 {
    spot(w.players[0].pos, w.players[0].offset).x - 2 * TILE
}

const DASH: PlayerInput =
    PlayerInput { tapped: None, held: [false; 4], stick_x: 0, stick_y: 0, face: None, bomb: false, use_item: true, use_held: false, quits: false };
/// Wants to go somewhere else.
const BACK: PlayerInput = PlayerInput { held: [true, false, true, false], face: Some(Dir::Up), use_item: false, ..DASH };

#[test]
fn whoever_takes_the_head_keeps_their_speed() {
    let mut w = hunted(3);
    (0..3).for_each(|i| w.players[i].speed_ups = 2 + 3 * i as u32);
    w.become_werewolf(0);
    assert_eq!([0, 1, 2].map(|i| w.players[i].speed_ups), [2, 5, 8]);
}

#[test]
fn a_dash_goes_three_tiles_at_twice_the_speed() {
    for smooth in [true, false] {
        for speed_ups in [0, 1, 4, 9] {
            let mut w = a_werewolf(smooth, speed_ups);
            w.step(&[DASH]);
            let dash = w.players[0].dash.unwrap();
            let long = 3 * step_delay(speed_ups) / 2;
            assert!((long..=long + 2 * TICK_MS).contains(&(dash.until - dash.since)), "{speed_ups}: {dash:?}");
            // Neither walking nor turning is possible until it is over.
            while w.now < dash.until {
                w.step(&[BACK]);
                let p = &w.players[0];
                assert!(p.facing == Dir::Right && p.pos.y == 4 && p.offset.y == 0, "{smooth} {speed_ups}: {p:?}");
            }
            assert_eq!(across(&w), 3 * TILE, "{smooth} {speed_ups}");
            w.step(&[BACK]);
            w.step(&[BACK]);
            assert_eq!((w.players[0].dash, w.players[0].facing), (None, Dir::Up));
        }
    }
}

#[test]
fn a_wall_stops_a_dash_but_does_not_end_it() {
    for smooth in [true, false] {
        let mut w = a_werewolf(smooth, 0);
        w.square_mut(Pos::new(4, 4)).tile = Tile::Block;
        w.step(&[DASH]);
        let until = w.players[0].dash.unwrap().until;
        while w.now < until {
            w.step(&[BACK]);
            assert!(across(&w) < 2 * TILE && w.players[0].facing == Dir::Right && w.players[0].pos.y == 4);
        }
        assert_eq!((w.players[0].pos, until - 300), (Pos::new(3, 4), w.now - 300));
        wait(&mut w, 2000);
        // But whoever strikes in time gets through.
        w.players[0].pos = Pos::new(2, 4);
        w.players[0].offset = Offset::default();
        w.step(&[DASH]);
        let until = w.players[0].dash.unwrap().until;
        while w.now < until {
            w.step(&[PlayerInput { bomb: w.players[0].pos.x == 3, ..Default::default() }]);
        }
        assert!(w.players[0].pos.x >= 4, "{smooth}: {:?}", w.players[0].pos);
    }
}

#[test]
fn there_are_two_seconds_between_dashes() {
    let mut w = a_werewolf(true, 0);
    w.step(&[DASH]);
    let first = w.players[0].dash.unwrap();
    // Too early, so nothing comes of it.
    wait(&mut w, 1000);
    assert!((0.45..0.55).contains(&w.players[0].dash_pause(w.now)));
    w.step(&[DASH]);
    wait(&mut w, 1500);
    assert!(w.players[0].dash.is_none() && w.players[0].dash_pause(w.now) == 0.0);
    assert_eq!(across(&w), 3 * TILE);
    w.step(&[DASH]);
    let second = w.players[0].dash.unwrap();
    assert!(second.since > first.since + 2_000);
    // Only a little too early, which counts.
    wait(&mut w, 1900);
    w.step(&[DASH]);
    wait(&mut w, 150);
    assert_eq!(w.players[0].dash.unwrap().since, second.since + 2_000);
    // Those who are no werewolves can't.
    w.step(&[Default::default(), DASH]);
    assert!(w.players[1].dash.is_none());
}

#[test]
fn peels_and_popsicles_end_a_dash() {
    for smooth in [true, false] {
        let mut w = a_werewolf(smooth, 0);
        w.square_mut(Pos::new(3, 4)).banana_peel = true;
        w.step(&[DASH]);
        wait(&mut w, 150);
        assert!(w.players[0].dash.is_none() && w.players[0].slipping == Some(Dir::Right), "{smooth}");

        let mut w = a_werewolf(smooth, 0);
        w.step(&[DASH]);
        wait(&mut w, 50);
        (w.players[0].iced, w.players[0].frozen_until) = (true, w.now + 1000);
        let before = across(&w);
        w.step(&[DASH]);
        wait(&mut w, 1500);
        assert_eq!((w.players[0].dash, across(&w)), (None, before), "{smooth}");
    }
}

#[test]
fn a_pizza_does_not_get_fresh_again_while_time_stands_still() {
    let mut w = woods(2, 1);
    w.close_eyes();
    w.clear_blocks();
    let here = Pos::new(10, 4);
    w.place_item(here, ItemKind::Pizza);
    let laid = w.square(here).unwrap().item.since;
    let age = |w: &World| w.now - w.square(here).unwrap().item.since;
    let (mut ran, mut stood) = (0, 0);
    while w.now < laid + 20_000 {
        let before = age(&w);
        w.step(&[]);
        match age(&w) - before {
            0 => stood += STEP,
            STEP => ran += STEP,
            other => panic!("{other}"),
        }
    }
    assert!(stood > 2_000 && ran > 2_000, "{stood} {ran}");
    assert_eq!(age(&w), ran);
}
