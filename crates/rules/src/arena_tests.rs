//! Tests for the arenas. See arena.rs.

use crate::*;

const ARENAS: [Level; 9] = [Level::Cove, Level::Keep, Level::Express, Level::Valley, Level::Toys, Level::Works, Level::Sunken, Level::Harbor, Level::Carnival];

fn arena(level: Level, (width, height): (i32, i32), players: usize, seed: u64) -> World {
    World::new(Config { level, width, height, players, smooth: true, ..Default::default() }, seed)
}

fn sizes() -> impl Iterator<Item = (i32, i32)> {
    (3..=41).step_by(2).flat_map(|w| (3..=31).step_by(2).map(move |h| (w, h)))
}

/// Every tile that can be reached from here once all blocks are gone.
fn reached(w: &World, from: Pos) -> Vec<Pos> {
    let mut seen = vec![from];
    let mut k = 0;
    while k < seen.len() {
        for next in Dir::ALL.map(|d| seen[k] + d) {
            if w.square(next).is_some_and(|s| s.tile != Tile::Barrier) && !seen.contains(&next) {
                seen.push(next);
            }
        }
        k += 1;
    }
    seen
}

fn sign(w: &World, p: Pos) -> char {
    let s = w.square(p).unwrap();
    let is_rail = w.hazards.loco.as_ref().is_some_and(|l| l.rails.contains(&p));
    let is_gate = w.hazards.line.as_ref().is_some_and(|l| l.gates.iter().any(|g| g.has(p)));
    match s {
        _ if w.players.iter().any(|q| q.pos == p) => 'S',
        s if s.has_relic => 'C',
        s if s.belt.is_some() => ['^', 'V', '<', '>'][s.belt.unwrap() as usize],
        s if s.terrain == Terrain::Deep => '~',
        s if s.terrain == Terrain::Bridge => '=',
        s if s.has_air => 'A',
        _ if is_rail => 'R',
        _ if is_gate => 'L',
        s if s.tile == Tile::Barrier => '#',
        s if s.tile == Tile::Block => ',',
        _ => '.',
    }
}

/// Shows what the boards look like: `cargo test -p boomboom-rules draw_arenas -- --ignored --nocapture`
#[test]
#[ignore]
fn draw_arenas() {
    for level in ARENAS {
        for (size, players) in [((21, 11), 4), ((13, 13), 8), ((31, 17), 8), ((11, 19), 6), ((9, 7), 2)] {
            let w = arena(level, size, players, 5);
            println!("{level:?} {size:?}");
            for y in (0..w.height).rev() {
                println!("{}", (0..w.width).map(|x| sign(&w, Pos::new(x, y))).collect::<String>());
            }
        }
    }
}

#[test]
fn everybody_starts_where_nothing_happens_to_them() {
    for level in ARENAS {
        for size in sizes() {
            for players in [2, 4, most_players(size.0, size.1)] {
                let w = arena(level, size, players, 3);
                let is_railway = |p: Pos| w.hazards.loco.as_ref().is_some_and(|l| l.rails.contains(&p));
                let is_gate = |p: Pos| w.hazards.line.as_ref().is_some_and(|l| l.gates.iter().any(|g| g.has(p)));
                for p in w.players.iter().map(|p| p.pos) {
                    let s = w.square(p).unwrap();
                    assert!(s.belt.is_none() && s.terrain != Terrain::Deep && !is_railway(p) && !is_gate(p), "{level:?} {size:?}, {players} players: {p:?}");
                }
            }
        }
    }
}

#[test]
fn an_arena_has_the_size_that_was_asked_for() {
    for level in ARENAS {
        assert!(level.is_arena() && !level.is_coop() && level.size().is_none() && level.relic().is_some(), "{level:?}");
        assert!(level.origin().is_some_and(|(from, stage)| from.is_coop() && stage < from.stages() && from.relic() == level.relic()), "{level:?}");
        for (width, height) in sizes() {
            let w = arena(level, (width, height), 2, 1);
            assert_eq!((w.width, w.height, w.squares.len() as i32), (width, height, width * height));
        }
    }
}

#[test]
fn everybody_can_get_to_everything_on_boards_of_any_size() {
    for level in ARENAS {
        for (n, size) in sizes().enumerate() {
            for players in [2, most_players(size.0, size.1)] {
                let w = arena(level, size, players, n as u64);
                let name = format!("{level:?} {size:?} for {players}");
                let all = reached(&w, w.players[0].pos);
                assert_eq!(all.len(), w.squares().filter(|(_, s)| s.tile != Tile::Barrier).count(), "{name}: there is a place without a way to it");
                for p in &w.players {
                    assert!(all.contains(&p.pos) && w.is_walkable(p.pos), "{name}: somebody starts where they can't");
                    // Whoever lays a bomb has to have a way round a corner.
                    let ways: Vec<Dir> = Dir::ALL.into_iter().filter(|d| all.contains(&(p.pos + *d)) && (size.0.min(size.1) < 5 || w.is_walkable(p.pos + *d))).collect();
                    assert!(ways.iter().any(|d| d.is_vertical()) && ways.iter().any(|d| !d.is_vertical()), "{name}: {ways:?} from {:?}", p.pos);
                }
            }
        }
    }
}

#[test]
fn an_arena_looks_the_same_from_both_ends() {
    for level in ARENAS {
        for size in sizes() {
            let w = arena(level, size, 2, 3);
            for (p, s) in w.squares() {
                let there = w.square(Pos::new(w.width - 1 - p.x, w.height - 1 - p.y)).unwrap();
                assert_eq!((s.terrain, s.is_fixed, s.has_air, s.belt), (there.terrain, there.is_fixed, there.has_air, there.belt.map(Dir::opposite)), "{level:?} {size:?} {p:?}");
            }
        }
    }
}

#[test]
fn there_is_something_special_wherever_there_is_room_for_it() {
    for level in ARENAS {
        for size in sizes().filter(|s| s.0 >= 11 && s.1 >= 9) {
            let w = arena(level, size, 2, 4);
            let count = w.squares.iter().filter(|s| s.is_fixed).count() as i32;
            assert!(count >= 2 && count * 2 < size.0 * size.1, "{level:?} {size:?}: {count}");
        }
    }
}

#[test]
fn the_weapon_is_in_a_block_near_the_middle() {
    for level in ARENAS {
        for (players, count) in [(2, 1), (4, 1), (8, 2)] {
            for seed in 0..6 {
                let mut w = arena(level, (21, 11), players, seed);
                let at: Vec<Pos> = w.squares().filter(|(_, s)| s.has_relic).map(|(p, _)| p).collect();
                assert_eq!(at.len(), count, "{level:?} for {players}");
                assert!(at.iter().all(|p| w.square(*p).unwrap().tile == Tile::Block));
                assert!(at.iter().all(|p| p.distance(Pos::new(10, 5)) <= if count == 1 { 4 } else { 8 }), "{level:?} {at:?}");
                w.open_block(at[0]);
                assert_eq!(Some(w.square(at[0]).unwrap().item.kind), level.relic());
            }
        }
    }
}

/// A board with nothing on it but two players at these places, where nothing goes on by itself.
fn duel(level: Level, item: ItemKind, places: [Pos; 2]) -> World {
    let mut w = arena(level, (21, 11), 2, 1);
    w.clear_blocks();
    w.hazards = Hazards { next: i64::MAX / 4, ..Default::default() };
    for (p, place) in w.players.iter_mut().zip(places) {
        p.pos = place;
    }
    (w.players[0].item, w.players[0].facing) = (Item::new(item, 0), Dir::Right);
    w
}
fn fire(w: &mut World) {
    w.step(&[PlayerInput { use_item: true, ..Default::default() }]);
}
fn wait(w: &mut World, ms: i64) {
    (0..ms / TICK_MS).for_each(|_| w.step(&[]));
}
const LEFT: Pos = Pos::new(2, 8);
const NEAR: Pos = Pos::new(6, 8);

#[test]
fn a_boomerang_hits_somebody_on_both_ways() {
    let mut w = duel(Level::Sunken, ItemKind::Boomerang, [LEFT, NEAR]);
    fire(&mut w);
    wait(&mut w, 330);
    assert_eq!(w.players[1].health, 86);
    wait(&mut w, 900);
    assert_eq!((w.players[1].health, w.players[0].health), (72, 100));
}

#[test]
fn whoever_is_in_a_bubble_can_do_nothing_for_a_moment() {
    let mut w = duel(Level::Toys, ItemKind::BubbleBlaster, [LEFT, NEAR]);
    fire(&mut w);
    wait(&mut w, 400);
    assert!(w.players[1].is_bubbled(w.now));
    let (health, at) = (w.players[1].health, w.players[1].pos);
    let tries = PlayerInput { bomb: true, held: [false, true, false, false], ..Default::default() };
    (0..200).for_each(|_| w.step(&[PlayerInput::default(), tries]));
    assert!(w.bombs.is_empty() && w.players[1].pos == at);
    // Another one hurts, but does not hold them again right away.
    wait(&mut w, 800);
    assert!(!w.players[1].is_bubbled(w.now));
    fire(&mut w);
    wait(&mut w, 400);
    assert!(!w.players[1].is_bubbled(w.now) && w.players[1].health < health);
    w.step(&[PlayerInput::default(), tries]);
    assert_eq!(w.bombs.len(), 1);
}

#[test]
fn the_wand_makes_a_rabbit_of_another_player_for_a_while() {
    // It finds them even behind something.
    let mut w = duel(Level::Carnival, ItemKind::MagicWand, [Pos::new(2, 10), Pos::new(5, 8)]);
    fire(&mut w);
    assert!(w.players[1].is_rabbit(w.now) && w.players[1].health == 90, "it hurts a little");
    // They are small, and everything is twice as bad for them.
    w.harm(1, 5);
    assert_eq!(w.players[1].health, 80);
    let hops = PlayerInput { bomb: true, use_item: true, held: [false, true, false, false], ..Default::default() };
    w.players[1].pos = Pos::new(4, 0);
    let runs = PlayerInput { held: [true, false, false, false], ..hops };
    (0..200).for_each(|_| w.step(&[PlayerInput::default(), runs]));
    assert!(w.bombs.is_empty() && w.players[1].pos.y > 2, "it can hop, and nothing else");
    wait(&mut w, 2_600);
    assert!(!w.players[1].is_rabbit(w.now));
    w.step(&[PlayerInput::default(), hops]);
    assert_eq!(w.bombs.len(), 1);
    // Not again and again. The magic hits them like anybody else then.
    (w.players[0].relic_ready, w.players[1].health) = (0, 100);
    w.players[1].pos = Pos::new(6, 10);
    fire(&mut w);
    assert!(!w.players[1].is_rabbit(w.now) && w.players[1].health == 76);
}

#[test]
fn the_grapnel_pulls_another_player_over() {
    let mut w = duel(Level::Works, ItemKind::Grapnel, [LEFT, NEAR]);
    fire(&mut w);
    assert_eq!((w.players[1].pos, w.players[1].health), (Pos::new(3, 8), 86));
    assert!(w.players[1].is_frozen(w.now) && w.hooks[0].drags == Some((1, NEAR)));
    wait(&mut w, 600);
    assert!(!w.players[1].is_frozen(w.now));
}

#[test]
fn every_weapon_hurts_other_players_or_holds_them() {
    for level in ARENAS {
        let mut w = duel(level, level.relic().unwrap(), [Pos::new(8, 4), Pos::new(11, 4)]);
        w.squares.iter_mut().filter(|s| s.is_fixed).for_each(|s| (s.tile, s.terrain, s.belt) = (Tile::Empty, Terrain::Land, None));
        fire(&mut w);
        wait(&mut w, 900);
        let p = &w.players[1];
        assert!(p.health < 100 || p.is_rabbit(w.now), "{level:?}");
        assert_eq!(w.players[0].health, 100, "{level:?}");
    }
}

#[test]
fn nothing_hits_an_arena_at_first_and_then_it_goes_on_until_somebody_has_won() {
    for level in ARENAS {
        let mut w = arena(level, (21, 13), 4, 7);
        w.clear_blocks();
        let is_quiet = |w: &World| w.strikes.is_empty() && w.players.iter().all(|p| p.health == 100);
        wait(&mut w, 8_000);
        assert!(is_quiet(&w), "{level:?}");
        w.players.iter_mut().for_each(|p| p.health = 100_000);
        let (mut strikes, mut gusts) = (0, 0);
        for _ in 0..60_000 / TICK_MS {
            w.step(&[]);
            strikes += usize::from(w.strikes.iter().any(|s| s.since == w.now));
            gusts += usize::from(w.gust().is_some_and(|g| g.since == w.now));
        }
        let goes_on = match level {
            Level::Toys => w.hazards.loco.as_ref().unwrap().along() > 100.0,
            Level::Works => w.hazards.line.as_ref().unwrap().gates.len() >= 4,
            _ => strikes >= 3,
        };
        assert!(goes_on, "{level:?}: {strikes}");
        assert_eq!(gusts > 2, level == Level::Harbor, "{level:?}");
        (1..4).for_each(|i| w.die(i));
        wait(&mut w, 4_000);
        let health = w.players[0].health;
        wait(&mut w, 20_000);
        assert_eq!(w.players[0].health, health, "{level:?}: whoever has won is left alone");
    }
}

#[test]
fn nobody_can_breathe_for_long_in_the_sunken_arena() {
    let mut w = duel(Level::Sunken, ItemKind::None, [LEFT, Pos::new(4, 8)]);
    let vent = w.squares().find(|(_, s)| s.has_air).unwrap().0;
    w.players[1].pos = vent;
    wait(&mut w, 50_000);
    assert!(w.players[0].health < 100 && w.players[1].health == 100);
}

#[test]
fn doors_of_light_burn_whoever_stands_in_them() {
    let mut w = arena(Level::Works, (21, 11), 2, 1);
    let gate = w.hazards.line.as_ref().unwrap().gates[0].from;
    w.players[0].pos = gate;
    wait(&mut w, 2 * GATE_MS);
    assert!((1..100).contains(&w.players[0].health), "{}", w.players[0].health);
}

/// A belt used to take back what the corner had given them, and held them there forever.
#[test]
fn nobody_gets_stuck_at_a_corner_beside_a_belt() {
    let starts = (5..=8).flat_map(|x| (0..12).flat_map(move |k| (0..8).map(move |s| (x, (k - 6) * TILE / 12, s))));
    for (x, offset, speed_ups) in starts {
        let mut w = duel(Level::Works, ItemKind::None, [Pos::new(x, 2), Pos::new(20, 10)]);
        assert!(w.belt(Pos::new(x, 2)) == Some(Dir::Right));
        (w.players[0].offset.x, w.players[0].speed_ups) = (offset, speed_ups);
        let up = PlayerInput { held: [true, false, false, false], ..Default::default() };
        (0..1_500 / TICK_MS).for_each(|_| w.step(&[up]));
        assert!(w.players[0].pos.y > 2, "{x} {offset} {speed_ups}: {:?} {:?}", w.players[0].pos, w.players[0].offset);
    }
}

/// The scenery is built around these, so nothing may move them or make them any different.
#[test]
fn neither_an_earthquake_nor_an_angel_nor_a_bunker_buster_changes_what_an_arena_is_built_around() {
    for level in ARENAS {
        let mut w = arena(level, (21, 13), 4, 9);
        let fixed = |w: &World| w.squares().filter(|(_, s)| s.is_fixed).map(|(p, s)| (p, s.terrain, s.belt, s.has_air, s.tile, s.floor)).collect::<Vec<_>>();
        let before = fixed(&w);
        w.start_quake();
        wait(&mut w, 3_000);
        w.angel_fire(Pos::new(10, 6));
        wait(&mut w, 1_000);
        before.iter().filter(|(.., tile, _)| *tile == Tile::Empty).for_each(|(p, ..)| w.dig(*p));
        wait(&mut w, 100);
        assert_eq!(fixed(&w), before, "{level:?}");
    }
}

#[test]
fn a_gantry_only_passes_over_one_train() {
    for (height, trains) in [(11, 1), (13, 3), (15, 2), (21, 3), (23, 2)] {
        assert_eq!(crate::arena::tracks(height).len(), trains, "{height}");
        let mut w = arena(Level::Express, (21, height), 2, 2);
        while w.strikes.is_empty() {
            w.step(&[]);
        }
        let area = w.strikes[0].area;
        assert!((area.from.y..=area.to.y).all(|y| trains == 1 || (0..21).any(|x| w.square(Pos::new(x, y)).unwrap().terrain != Terrain::Deep)));
        assert!(area.to.y - area.from.y + 1 < height, "there is always somewhere to go");
    }
}

#[test]
fn a_feast_and_a_pause_leave_everything_as_it_was() {
    for level in ARENAS {
        let mut w = arena(level, (21, 13), 2, 5);
        wait(&mut w, 16_000);
        let before = (w.hazards.clone(), w.squares.iter().map(|s| (s.terrain, s.belt)).collect::<Vec<_>>(), w.now);
        w.pause = 3_000;
        wait(&mut w, 3_000);
        let mut after = w.hazards.clone();
        after.shift_times(before.2 - w.now);
        assert_eq!(after, before.0, "{level:?}");
        w.next_feast = Some(0);
        wait(&mut w, 30_000);
        assert_eq!(w.squares.iter().map(|s| (s.terrain, s.belt)).collect::<Vec<_>>(), before.1, "{level:?}");
    }
}
