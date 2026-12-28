//! The co-op levels that are drawn: what is special about them, and whether they can be done.

use crate::{
    Bots, Brain, Config, Dir, Item, ItemKind, Level, NpcKind, Offset, PlayerInput, Pos, Skill, StrikeKind, TICK_MS, Terrain, ThingKind, Tile, World,
};

fn level(level: Level, players: usize, seed: u64) -> World {
    World::new(Config { level, players, smooth: true, ..Config::default() }, seed)
}

fn wait(world: &mut World, ms: i64) {
    (0..ms / TICK_MS).for_each(|_| world.step(&[]));
}

/// Nobody comes, and nothing hits.
fn quiet(world: &mut World) {
    world.coop.as_mut().unwrap().next_wave = i64::MAX / 4;
    world.hazards.next = i64::MAX / 4;
}

fn put(world: &mut World, i: usize, pos: Pos) {
    let p = &mut world.players[i];
    (p.pos, p.offset, p.trail) = (pos, Default::default(), None);
}

fn targets(world: &World) -> Vec<Pos> {
    world.things.iter().filter(|t| t.is_waiting_target()).map(|t| t.pos).collect()
}

fn hit_all(world: &mut World) {
    for at in targets(world) {
        world.hurt_things(at, 1);
    }
}

const DRAWN: [Level; 9] = [Level::PirateCoop, Level::DragonCoop, Level::TrainCoop, Level::ValleyCoop, Level::ToyCoop, Level::FactoryCoop, Level::TempleCoop, Level::SkyCoop, Level::CarnivalCoop];

#[test]
fn planks_come_down_once_all_targets_are_hit() {
    for (kind, stage) in [(Level::PirateCoop, 0), (Level::PirateCoop, 1), (Level::DragonCoop, 0)] {
        let mut w = level(kind, 2, 1);
        w.skip_to_stage(stage);
        quiet(&mut w);
        let exit = w.coop.as_ref().unwrap().exit().unwrap();
        // Whoever got there somehow has to wait.
        put(&mut w, 0, exit.from);
        put(&mut w, 1, exit.to);
        wait(&mut w, 200);
        assert_eq!(w.coop.as_ref().unwrap().leaving, None, "{kind:?} {stage}");
        let deep = w.squares().filter(|(_, s)| s.terrain == Terrain::Deep).count();
        hit_all(&mut w);
        wait(&mut w, 20);
        let coop = w.coop.as_ref().unwrap();
        assert!(coop.opened.is_some() && coop.leaving.is_some(), "{kind:?} {stage}");
        assert!(w.squares().filter(|(_, s)| s.terrain == Terrain::Deep).count() < deep);
        wait(&mut w, 1_500);
        assert_eq!(w.coop.as_ref().unwrap().stage, stage + 1);
    }
}

#[test]
fn flames_get_across_water_and_people_do_not() {
    let mut w = level(Level::PirateCoop, 2, 1);
    quiet(&mut w);
    w.clear_blocks();
    let shore = w.squares().find(|(p, s)| s.tile == Tile::Empty && w.square(*p + Dir::Right).is_some_and(|s| s.terrain == Terrain::Deep)).unwrap().0;
    assert!(!w.is_walkable(shore + Dir::Right));
    w.explode(shore, 5, crate::ExplosionKind::Normal);
    let beyond = Pos::new(shore.x + 4, shore.y);
    assert!(w.has_fire(shore + Dir::Right) && w.has_fire(beyond), "{shore:?}");
}

#[test]
fn a_relic_is_kept_whatever_else_there_is_and_falls_down_with_its_holder() {
    for kind in [ItemKind::HandCannon, ItemKind::StormHammer, ItemKind::Revolver, ItemKind::Boomerang, ItemKind::BubbleBlaster, ItemKind::RailGun] {
        let mut w = level(Level::DragonCoop, 3, 2);
        quiet(&mut w);
        w.clear_blocks();
        let here = Pos::new(12, 12);
        put(&mut w, 0, here);
        w.players[0].item = Item::new(kind, 0);
        w.place_item(here, ItemKind::Laser);
        wait(&mut w, 20);
        assert_eq!((w.players[0].item.kind, w.square(here).unwrap().item.kind), (kind, ItemKind::Laser));
        w.square_mut(here).item = Item::new(ItemKind::HealthMedicine, 0);
        wait(&mut w, 20);
        assert_eq!(w.players[0].item.kind, kind, "medicine helps, but does not take it away");
        w.die(0);
        let lies = |w: &World| w.squares().find(|(_, s)| s.item.kind == kind).map(|(p, _)| p);
        let at = lies(&w).expect("it lies somewhere");
        w.explode(at, 3, crate::ExplosionKind::Normal);
        wait(&mut w, 1_500);
        assert_eq!(lies(&w), Some(at), "fire does nothing to it");
        // And if nobody takes it, it is there on the next stage.
        w.skip_to_stage(1);
        assert!(lies(&w).is_some());
    }
}

#[test]
fn everybody_can_find_the_relic_of_the_level() {
    for kind in DRAWN {
        for (players, relics) in [(2, 1), (4, 1), (5, 2), (8, 2)] {
            let mut w = level(kind, players, 3);
            let with: Vec<Pos> = w.squares().filter(|(_, s)| s.has_relic).map(|(p, _)| p).collect();
            assert_eq!(with.len(), relics, "{kind:?} for {players}");
            assert!(with.iter().all(|p| w.square(*p).unwrap().tile == Tile::Block));
            w.smash(with[0]);
            assert_eq!(Some(w.square(with[0]).unwrap().item.kind), kind.relic());
            // One that was never found comes along.
            w.skip_to_stage(1);
            assert_eq!(w.loose_relics().len(), relics);
        }
    }
}

#[test]
fn relics_hurt_foes_and_never_run_out() {
    for kind in [ItemKind::HandCannon, ItemKind::StormHammer, ItemKind::Revolver, ItemKind::Boomerang, ItemKind::BubbleBlaster, ItemKind::RailGun] {
        let mut w = level(Level::DragonCoop, 2, 4);
        quiet(&mut w);
        w.clear_blocks();
        let here = Pos::new(4, 12);
        put(&mut w, 0, here);
        put(&mut w, 1, Pos::new(5, 12));
        w.players[1].facing = Dir::Left;
        let health = w.players[1].health;
        w.players[0].item = Item::new(kind, 0);
        w.players[0].facing = Dir::Right;
        let mut hits = 0;
        for _ in 0..12 {
            w.send_npc(NpcKind::Pirate, Pos::new(8, 12), None);
            w.npcs.iter_mut().for_each(|n| n.iced_until = i64::MAX / 4);
            let before: i32 = w.npcs.iter().map(|n| n.health).sum();
            w.step(&[PlayerInput { use_item: true, face: Some(Dir::Right), ..Default::default() }]);
            wait(&mut w, 5_000);
            hits += usize::from(w.npcs.iter().map(|n| n.health).sum::<i32>() < before);
            w.npcs.clear();
        }
        assert_eq!(hits, 12, "{kind:?}");
        assert_eq!(w.players[1].health, health, "{kind:?} does nothing to friends in the way");
    }
}

#[test]
fn a_skeleton_gets_up_again_unless_its_bones_are_hit() {
    let mut w = level(Level::DragonCoop, 2, 5);
    quiet(&mut w);
    w.clear_blocks();
    let at = Pos::new(4, 12);
    let hit = |w: &mut World| w.hurt_others(|p, _| p == at, 99);
    w.send_npc(NpcKind::Skeleton, at, None);
    hit(&mut w);
    assert!(w.npcs[0].fallen.is_some());
    hit(&mut w);
    assert_eq!(w.npcs.len(), 1, "it is still falling");
    wait(&mut w, 7_000);
    assert!(w.npcs[0].fallen.is_none() && w.npcs[0].health > 1);
    let at = w.npcs[0].pos;
    w.hurt_others(|p, _| p == at, 99);
    wait(&mut w, 1_000);
    w.hurt_others(|p, _| p == at, 1);
    assert!(w.npcs.is_empty());
}

#[test]
fn what_is_announced_hits_only_who_is_still_there() {
    for kind in [StrikeKind::Tentacle, StrikeKind::Stalactite, StrikeKind::Gantry] {
        let mut w = level(Level::TrainCoop, 2, 6);
        w.skip_to_stage(1);
        quiet(&mut w);
        w.clear_blocks();
        let (here, there) = (Pos::new(6, 4), Pos::new(6, 0));
        put(&mut w, 0, here);
        put(&mut w, 1, there);
        w.announce(kind, crate::Area { from: Pos::new(5, 4), to: Pos::new(8, 4) }, Dir::Left);
        let at = w.strikes[0].hits_at(here);
        let left = at - w.now - TICK_MS;
        wait(&mut w, left);
        assert_eq!(w.players[0].health, 100, "{kind:?}");
        wait(&mut w, 2 * TICK_MS);
        assert!(w.players[0].health < 100 && w.players[1].health == 100, "{kind:?}");
        wait(&mut w, 2_000);
        assert!(w.strikes.is_empty());
    }
}

#[test]
fn one_can_hide_from_the_dragon_behind_a_rock() {
    let mut w = level(Level::DragonCoop, 2, 7);
    w.skip_to_stage(2);
    quiet(&mut w);
    w.clear_blocks();
    // Below the rocks on the left, and beside them.
    let (behind, beside) = (Pos::new(1, 5), Pos::new(0, 5));
    put(&mut w, 0, behind);
    put(&mut w, 1, beside);
    w.announce(StrikeKind::Breath, crate::Area { from: Pos::new(0, 0), to: Pos::new(6, 8) }, Dir::Down);
    wait(&mut w, 5_000);
    assert_eq!(w.players[0].health, 100);
    assert!(w.players[1].health < 100);
}

/// The last stage of the keep, where nobody comes and nothing stands about.
fn lair(players: usize, seed: u64) -> World {
    let mut w = level(Level::DragonCoop, players, seed);
    w.skip_to_stage(2);
    quiet(&mut w);
    w.clear_blocks();
    w
}
fn dragon(w: &World) -> &crate::Dragon {
    w.coop.as_ref().unwrap().dragon.as_ref().unwrap()
}

#[test]
fn the_dragon_falls_to_the_ballistas() {
    let mut w = lair(2, 8);
    let mut volleys = 0;
    while !w.is_over() {
        hit_all(&mut w);
        assert!(targets(&w).is_empty(), "they have to be loaded first");
        wait(&mut w, crate::LOADS_MS + 100);
        volleys += 1;
        assert!(volleys < 10);
    }
    assert!(volleys >= 2 && w.coop.as_ref().unwrap().outcome.unwrap().is_won);
}

#[test]
fn bombs_hurt_the_dragon_from_three_sides() {
    for (at, side) in [(Pos::new(7, 13), Dir::Left), (Pos::new(19, 13), Dir::Right), (Pos::new(13, 7), Dir::Down)] {
        let mut w = lair(2, 8);
        let health = dragon(&w).health;
        w.explode(at, 4, crate::ExplosionKind::Normal);
        wait(&mut w, 1_000);
        assert!(dragon(&w).health < health, "{side:?}");
        assert_eq!(dragon(&w).hurt_from, side);
    }
}

#[test]
fn the_dragon_blows_bombs_away_but_only_on_one_side() {
    let mut w = lair(3, 9);
    let (left, right) = (Pos::new(7, 13), Pos::new(19, 13));
    w.add_bomb(left, 0);
    w.add_bomb(right, 1);
    w.add_bomb(Pos::new(19, 15), 1);
    wait(&mut w, 1_700);
    let of = |w: &World, i: usize| w.bombs.iter().filter(|b| b.owner == i).map(|b| b.pos).collect::<Vec<_>>();
    assert_eq!(of(&w, 0), [left], "there are more of them on the other side");
    assert!(of(&w, 1).iter().all(|p| p.x > 21), "{:?}", of(&w, 1));
}

#[test]
fn its_claw_leaves_nothing_where_it_comes_down_and_can_be_hit_there() {
    let mut w = lair(2, 10);
    let at = Pos::new(6, 12);
    put(&mut w, 0, at);
    put(&mut w, 1, Pos::new(13, 0));
    w.square_mut(at + Dir::Left).tile = Tile::Block;
    w.add_bomb(at + Dir::Down, 1);
    w.announce(StrikeKind::Claw, crate::Area::new(5, 11, 7, 13), Dir::Left);
    wait(&mut w, 1_200);
    let left = w.square(at + Dir::Left).unwrap();
    assert_eq!((left.tile, left.item.kind, w.bombs.len()), (Tile::Empty, ItemKind::None, 0));
    assert!(w.players[0].health < 100 && dragon(&w).claw.is_some());
    let health = dragon(&w).health;
    w.explode(at, 1, crate::ExplosionKind::Normal);
    wait(&mut w, 600);
    assert!(dragon(&w).health < health);
    wait(&mut w, crate::CLAW_RESTS_MS);
    assert!(dragon(&w).claw.is_none());
}

#[test]
fn its_tail_gets_everybody_close_to_the_lava() {
    let mut w = lair(2, 11);
    put(&mut w, 0, Pos::new(6, 13));
    put(&mut w, 1, Pos::new(1, 13));
    w.announce(StrikeKind::Tail, crate::Area::new(3, 8, 8, 16), Dir::Down);
    wait(&mut w, 3_000);
    assert_eq!((w.players[0].health < 100, w.players[1].health), (true, 100));
}

#[test]
fn the_dragon_does_not_do_the_same_thing_twice() {
    let mut w = lair(2, 12);
    let who = Pos::new(7, 13);
    put(&mut w, 0, who);
    put(&mut w, 1, who);
    let (mut kinds, mut moves) = (vec![], vec![]);
    for _ in 0..30 {
        w.strikes.clear();
        w.dragon_acts(who);
        kinds.extend(w.strikes.iter().map(|s| s.kind));
        moves.push(dragon(&w).last);
    }
    for kind in [StrikeKind::Breath, StrikeKind::Claw, StrikeKind::Tail, StrikeKind::LavaBomb] {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    assert!(!moves.windows(2).any(|m| m[0] == m[1]));
}

#[test]
fn small_dragons_never_stand_still_for_long() {
    let mut w = level(Level::DragonCoop, 2, 13);
    quiet(&mut w);
    w.clear_blocks();
    put(&mut w, 0, Pos::new(9, 9));
    put(&mut w, 1, Pos::new(9, 9));
    w.send_npc(NpcKind::Whelp, Pos::new(20, 5), Some(0));
    let (mut places, mut longest, mut since) = (vec![], 0, w.now);
    while w.players.iter().any(|p| p.is_alive()) && w.now < 90_000 {
        let before = (w.npcs[0].pos, w.npcs[0].offset);
        w.step(&[]);
        if (w.npcs[0].pos, w.npcs[0].offset) != before {
            since = w.now;
        }
        longest = longest.max(w.now - since);
        places.push(w.npcs[0].pos);
    }
    places.sort_by_key(|p| (p.x, p.y));
    places.dedup();
    assert!(longest < 1_200 && places.len() > 12, "{longest} ms, {} places", places.len());
    assert!(!w.players[0].is_alive(), "it burns whoever does nothing about it");
}

// --- Skull Cove ----------------------------------------------------------------------------------

fn last_ship(seed: u64) -> World {
    let mut w = level(Level::PirateCoop, 3, seed);
    w.skip_to_stage(2);
    quiet(&mut w);
    w.clear_blocks();
    w
}

#[test]
fn the_captain_swings_out_of_a_corner() {
    let mut w = last_ship(1);
    let corner = Pos::new(1, 9);
    let me = w.players.len() - 1;
    put(&mut w, me, corner);
    // Shut in, and with something about to go off.
    for way in Dir::ALL {
        if w.is_walkable(corner + way) {
            w.square_mut(corner + way).tile = Tile::Barrier;
        }
    }
    let mut left = None;
    while left.is_none() && w.now < 12_000 {
        w.step(&[]);
        left = (w.players[me].pos != corner).then_some(w.now);
    }
    let at = w.players[me].pos;
    assert!(left.is_some_and(|t| t < 9_000), "{left:?}");
    assert!((0..me).any(|i| w.players[i].pos.distance(at) <= 4), "right to somebody");
}

#[test]
fn arms_start_at_the_edge_and_leave_nothing_in_the_blocks() {
    let mut w = last_ship(2);
    w.hazards.next = w.now;
    w.step(&[]);
    assert_eq!(w.strikes.len(), 2);
    for s in &w.strikes {
        assert!(s.area.tiles().all(|p| w.is_on_board(p)), "{:?}", s.area);
        let first = s.area.tiles().find(|p| s.hits_at(*p) == s.at && !s.area.has(*p + s.way.opposite())).unwrap();
        assert!(!w.is_on_board(first + s.way.opposite()));
    }
    let at = w.strikes[0].area.tiles().find(|p| w.is_walkable(*p)).unwrap();
    w.square_mut(at).tile = Tile::Block;
    wait(&mut w, 2_000);
    let sq = w.square(at).unwrap();
    assert_eq!((sq.tile, sq.item.kind), (Tile::Empty, ItemKind::None));
}

// --- What cannot be broken -----------------------------------------------------------------------

#[test]
fn fire_does_not_get_past_a_cannon() {
    let mut w = level(Level::PirateCoop, 2, 3);
    w.skip_to_stage(1);
    quiet(&mut w);
    w.clear_blocks();
    let gun = targets(&w)[0];
    assert!(w.is_permanent(gun) && !w.is_permanent(gun + Dir::Left));
    w.explode(gun + Dir::Left, 5, crate::ExplosionKind::Normal);
    assert!(w.has_fire(gun) && !w.has_fire(gun + Dir::Right));
    assert!(w.blast(gun + Dir::Left, 5).iter().all(|(p, _)| *p != gun + Dir::Right), "and bots know that");
    wait(&mut w, 100);
    assert!(!targets(&w).contains(&gun), "but it gets at the cannon itself");
}

#[test]
fn foes_leave_the_targets_to_the_players() {
    let mut w = level(Level::PirateCoop, 2, 4);
    w.skip_to_stage(1);
    quiet(&mut w);
    w.clear_blocks();
    let guns = targets(&w);
    for (k, gun) in guns.iter().enumerate() {
        put(&mut w, 0, *gun + Dir::Right);
        put(&mut w, 1, *gun + Dir::Right);
        w.send_npc(if k % 2 == 0 { NpcKind::Pirate } else { NpcKind::Gunner }, *gun + Dir::Left, Some(0));
        wait(&mut w, 3_000);
        w.break_through(*gun);
    }
    assert_eq!(targets(&w), guns);
}

// --- Relics ----------------------------------------------------------------------------------------

#[test]
fn both_buttons_together_put_a_relic_down() {
    let mut w = lair(2, 14);
    let here = w.players[0].pos;
    w.players[0].item = Item::new(ItemKind::Revolver, 0);
    let both = PlayerInput { use_held: true, ..Default::default() };
    w.step(&[PlayerInput { bomb: true, use_item: true, ..both }]);
    assert!(w.bombs.is_empty() && w.shots.is_empty(), "the buttons do nothing else");
    (0..100).for_each(|_| w.step(&[both]));
    assert!(w.players[0].letting_go(w.now).is_some_and(|share| (0.4..0.7).contains(&share)));
    w.step(&[]);
    assert_eq!((w.players[0].letting_go(w.now), w.players[0].item.kind), (None, ItemKind::Revolver), "it was not long enough");
    (0..200).for_each(|_| w.step(&[both]));
    assert_eq!(w.players[0].item.kind, ItemKind::None);
    let (at, _) = w.squares().find(|(_, s)| s.item.kind == ItemKind::Revolver).unwrap();
    assert!(at.distance(here) <= 2);
    put(&mut w, 0, at);
    w.step(&[]);
    assert_eq!(w.players[0].item.kind, ItemKind::None, "nobody picks up at once what they have just let go of");
    wait(&mut w, 2_000);
    assert_eq!(w.players[0].item.kind, ItemKind::Revolver);
}

#[test]
fn a_large_potion_heals_whoever_has_a_relic_at_once() {
    let mut w = lair(2, 15);
    w.players[0].item = Item::new(ItemKind::HandCannon, 0);
    w.players[0].health = 5;
    let here = w.players[0].pos;
    w.square_mut(here).item = Item::new(ItemKind::DoubleHealthMedicine, 0);
    w.step(&[]);
    assert_eq!((w.players[0].health, w.players[0].item.kind), (100, ItemKind::HandCannon));
    assert_eq!(w.square(here).unwrap().item.kind, ItemKind::None);
}

#[test]
fn one_can_see_when_a_revolver_is_ready_again() {
    let mut w = lair(2, 16);
    w.players[0].item = Item::new(ItemKind::Revolver, 0);
    let fire = PlayerInput { use_item: true, ..Default::default() };
    assert_eq!(w.players[0].chambers(w.now), Some(crate::CHAMBERS));
    for left in (0..crate::CHAMBERS).rev() {
        w.step(&[fire]);
        assert_eq!(w.players[0].chambers(w.now), Some(left));
        assert!(w.players[0].relic_wait(w.now) > 0.9);
        if left > 0 {
            wait(&mut w, 300);
        }
    }
    wait(&mut w, 750);
    assert!((0.3..0.7).contains(&w.players[0].relic_wait(w.now)));
    wait(&mut w, 800);
    assert_eq!((w.players[0].chambers(w.now), w.players[0].relic_wait(w.now)), (Some(crate::CHAMBERS), 0.0));
}

#[test]
fn the_train_has_to_stop_in_time() {
    for brakes in [true, false] {
        let mut w = level(Level::TrainCoop, 2, 9);
        w.skip_to_stage(2);
        quiet(&mut w);
        let ends = w.coop.as_ref().unwrap().ends.unwrap();
        if brakes {
            hit_all(&mut w);
        }
        while !w.is_over() {
            w.step(&[]);
            assert!(w.now <= ends);
        }
        assert_eq!(w.coop.as_ref().unwrap().outcome.unwrap().is_won, brakes);
        assert_eq!(w.now < ends, brakes);
    }
}

#[test]
fn guns_aim_first_and_hit_who_stays() {
    let mut w = level(Level::TrainCoop, 2, 10);
    quiet(&mut w);
    w.clear_blocks();
    put(&mut w, 0, Pos::new(3, 4));
    put(&mut w, 1, Pos::new(0, 3));
    w.send_npc(NpcKind::Bandit, Pos::new(9, 4), None);
    w.npcs[0].last = -10_000;
    wait(&mut w, 100);
    assert!(w.npcs[0].aims_until.is_some());
    assert_eq!(w.players[0].health, 100);
    wait(&mut w, 1_900);
    assert_eq!((w.players[0].health < 100, w.players[1].health), (true, 100));
}

/// A whole round of bots, and how far they got. None of them may get lost on the way.
fn play(kind: Level, players: usize, skill: Skill, seed: u64) -> World {
    let bots = (1..players).fold(Bots::default(), |b, i| b.with(i, skill));
    let mut w = World::new(Config { level: kind, players, smooth: true, bots, ..Config::default() }, seed);
    let mut brains: Vec<Brain> = (0..players).map(|i| Brain::bot(seed * 100 + i as u64, skill)).collect();
    while !w.is_over() && w.now < 900_000 {
        let inputs: Vec<PlayerInput> = brains.iter_mut().enumerate().map(|(i, b)| b.play(&w, i)).collect();
        w.step(&inputs);
        for p in w.players.iter().filter(|p| p.is_alive()) {
            let sq = w.square(p.pos).unwrap();
            assert!(!sq.is_outside && sq.terrain != Terrain::Deep && sq.terrain != Terrain::Rock, "{kind:?} {seed}: {:?} at {}", p.pos, w.now);
        }
    }
    w
}

#[test]
fn bots_get_through_the_levels() {
    std::thread::scope(|s| {
        for kind in DRAWN {
            s.spawn(move || {
                let best = (0..4).map(|seed| play(kind, 4, Skill::Hard, seed)).map(|w| w.coop.unwrap().stage).max();
                assert!(best >= Some(1), "{kind:?}: {best:?}");
            });
        }
    });
}

/// All of them, or the one whose name is in WATCH.
fn watched() -> impl Iterator<Item = Level> {
    let only = std::env::var("WATCH").ok();
    DRAWN.into_iter().filter(move |l| only.as_ref().is_none_or(|name| format!("{l:?}").contains(name.as_str())))
}

/// How hard they are, for whoever wants to change that.
#[test]
#[ignore]
fn watch() {
    std::thread::scope(|s| {
        for (kind, players) in watched().flat_map(|l| [(l, 2), (l, 4), (l, 8)]) {
            s.spawn(move || {
                let rounds: Vec<String> = (0..8)
                    .map(|seed| {
                        let w = play(kind, players, Skill::Hard, seed);
                        let coop = w.coop.as_ref().unwrap();
                        let result = match coop.outcome { Some(o) if o.is_won => "won", Some(_) => "lost", None => "-" };
                        let relics = w.players.iter().filter(|p| p.item.kind.is_relic() && !p.is_boss()).count();
                        let ward = coop.ward.as_ref().map_or(0, |w| w.health);
                        let beast = coop.beast.as_ref().map_or(0, |b| b.health) + coop.jack.as_ref().map_or(0, |j| j.health) + coop.overseer.as_ref().map_or(0, |o| o.health);
                        let sky = w.flight().map_or(0, |f| (f.way * 100 / crate::FAR) as i32) + w.burning() as i32;
                        let beast = beast + w.roc().map_or(0, |r| r.health);
                        let toys = sky + coop.typing.as_ref().map_or(0, |t| t.done as i32) + coop.puzzle.map_or(0, |p| p.found) + w.hazards.line.as_ref().map_or(0, |l| l.missing() as i32) + coop.lift.as_ref().map_or(0, |l| (l.charged() * 100.0) as i32);
                        format!("{}/{}s {result} t{} w{ward} b{beast} r{relics} k{toys}", coop.stage + 1, w.now / 1000, targets(&w).len())
                    })
                    .collect();
                println!("{kind:?} {players}: {}", rounds.join(", "));
            });
        }
    });
}

#[test]
fn targets_are_where_the_drawing_has_them() {
    let w = level(Level::DragonCoop, 2, 1);
    assert_eq!(w.things.iter().filter(|t| t.kind == ThingKind::Target).count(), 3);
    let w = lair(2, 1);
    assert_eq!(targets(&w).len(), 4);
}

// --- The valley ----------------------------------------------------------------------------------

#[test]
fn the_nest_has_to_be_there_until_the_time_is_over() {
    for is_plundered in [false, true] {
        let mut w = level(Level::ValleyCoop, 2, 11);
        quiet(&mut w);
        assert!(w.coop.as_ref().unwrap().ward().is_some());
        if is_plundered {
            w.plunder(9_999);
            wait(&mut w, 20);
            assert!(!w.coop.as_ref().unwrap().outcome.unwrap().is_won);
            continue;
        }
        let ends = w.coop.as_ref().unwrap().ends.unwrap();
        wait(&mut w, ends + 20);
        let coop = w.coop.as_ref().unwrap();
        assert!(coop.opened.is_some() && coop.outcome.is_none() && coop.ward().is_none());
    }
}

#[test]
fn raptors_go_for_the_nest_unless_somebody_is_in_their_way() {
    let mut w = level(Level::ValleyCoop, 2, 12);
    quiet(&mut w);
    w.clear_blocks();
    w.next_npc_id = 100;
    w.send_npc(NpcKind::Raptor, Pos::new(2, 8), None);
    w.send_npc(NpcKind::Raptor, Pos::new(20, 9), None);
    let health = w.coop.as_ref().unwrap().ward().unwrap().health;
    wait(&mut w, 8_000);
    assert!(w.coop.as_ref().unwrap().ward().unwrap().health < health);
    assert!(w.players.iter().all(|p| p.health == 100));
}

#[test]
fn whoever_is_too_slow_in_the_canyon_gets_eaten() {
    let mut w = level(Level::ValleyCoop, 2, 13);
    w.skip_to_stage(1);
    quiet(&mut w);
    let relic = Pos::new(3, 5);
    w.clear_blocks();
    w.square_mut(relic).item = Item::new(ItemKind::Boomerang, 0);
    put(&mut w, 1, Pos::new(40, 5));
    wait(&mut w, 40_000);
    assert!(!w.players[0].is_alive() && w.players[1].is_alive());
    let front = w.coop.as_ref().unwrap().chase.as_ref().unwrap().front();
    assert!(front > 3);
    assert!(w.squares().filter(|(_, s)| s.item.kind == ItemKind::Boomerang).all(|(p, _)| p.x > front), "nothing that matters gets lost");
    // Whoever comes back is not right in its mouth.
    w.resurrect();
    assert!(w.players[0].pos.x > front + 1);
}

#[test]
fn a_bomb_in_front_of_it_holds_the_rex_up_for_a_moment() {
    let mut w = level(Level::ValleyCoop, 2, 14);
    w.skip_to_stage(1);
    quiet(&mut w);
    let front = |w: &World| w.coop.as_ref().unwrap().chase.as_ref().unwrap().front();
    put(&mut w, 0, Pos::new(40, 5));
    put(&mut w, 1, Pos::new(40, 5));
    wait(&mut w, 20_000);
    let at = front(&w);
    w.explode(Pos::new(at + 1, 5), 2, crate::ExplosionKind::Normal);
    wait(&mut w, 2_500);
    assert_eq!(front(&w), at);
    wait(&mut w, 3_000);
    assert!(front(&w) > at);
}

#[test]
fn the_beast_runs_into_rocks_and_is_dazed_then() {
    let mut w = level(Level::ValleyCoop, 2, 15);
    w.skip_to_stage(2);
    quiet(&mut w);
    w.clear_blocks();
    // Somebody stands right in front of a rock, in line with it.
    let (mut dazed, mut charged) = (false, false);
    put(&mut w, 0, Pos::new(5, 4));
    put(&mut w, 1, Pos::new(5, 4));
    let beast = w.coop.as_mut().unwrap().beast.as_mut().unwrap();
    (beast.pos, beast.mood, beast.until) = (Pos::new(14, 4), crate::Mood::Walks, 0);
    for _ in 0..40_000 / TICK_MS {
        w.step(&[]);
        w.players.iter_mut().for_each(|p| p.health = 100);
        let beast = w.beast().unwrap();
        charged |= beast.mood == crate::Mood::Charges;
        if beast.mood == crate::Mood::Dazed && beast.until - beast.since > 4_000 {
            dazed = true;
            break;
        }
        assert!(beast.body().tiles().all(|p| w.square(p).is_some_and(|s| !s.is_outside && s.terrain == Terrain::Land)));
    }
    assert!(charged && dazed);
    let before = w.beast().unwrap().health;
    let at = w.beast().unwrap().pos;
    w.hurt_others(|p, _| p == at, 10);
    w.hurt_others(|p, _| p == at, 10);
    assert_eq!(w.beast().unwrap().health, before - 20, "not twice at once");
    wait(&mut w, 20);
    w.hurt_others(|p, _| p == at, 9_999);
    wait(&mut w, 20);
    assert!(w.coop.as_ref().unwrap().outcome.unwrap().is_won);
}

#[test]
fn a_boomerang_comes_back() {
    let mut w = level(Level::ValleyCoop, 2, 16);
    quiet(&mut w);
    w.clear_blocks();
    put(&mut w, 0, Pos::new(1, 8));
    w.shoot(crate::ShotKind::Boomerang, Pos::new(1, 8), Default::default(), Dir::Right, Some(0));
    let mut far = 0;
    let mut last = 0;
    while let Some(shot) = w.shots.first() {
        (far, last) = (far.max(shot.pos.x), shot.pos.x);
        wait(&mut w, TICK_MS);
        assert!(w.now < 5_000);
    }
    assert!(far >= 3 && last <= 2, "{far} {last}");
}

// --- The toy room ----------------------------------------------------------------------------------

/// One player walks from key to key.
fn type_all(w: &mut World) {
    while let Some(key) = w.coop.as_ref().unwrap().next_key() {
        put(w, 0, key);
        wait(w, 20);
    }
}

#[test]
fn words_have_to_be_typed_in_the_right_order() {
    let mut w = level(Level::ToyCoop, 2, 21);
    quiet(&mut w);
    let done = |w: &World| w.coop.as_ref().unwrap().typing.as_ref().unwrap().done;
    let key = |w: &World, letter| w.coop.as_ref().unwrap().key(letter).unwrap();
    // There is a key for every letter of every word that can come up.
    for seed in 0..12 {
        let w = level(Level::ToyCoop, 2, seed);
        let words = w.coop.as_ref().unwrap().typing.as_ref().unwrap().words;
        words.concat().chars().for_each(|c| assert!(w.coop.as_ref().unwrap().key(c).is_some(), "{c}"));
        words.concat().as_bytes().windows(2).for_each(|two| assert_ne!(two[0], two[1], "nobody has to step off a key and on again"));
    }
    for (letter, typed) in [('M', 0), ('B', 1), ('M', 1), ('O', 2), ('M', 3), ('B', 4)] {
        let at = key(&w, letter);
        put(&mut w, 1, at);
        wait(&mut w, 20);
        assert_eq!(done(&w), typed, "{letter}");
    }
    assert_eq!(w.coop.as_ref().unwrap().typing.as_ref().unwrap().word().1, 0);
    assert!(w.coop.as_ref().unwrap().opened.is_none());
    type_all(&mut w);
    wait(&mut w, 20);
    assert!(w.coop.as_ref().unwrap().opened.is_some());
}

#[test]
fn all_pieces_of_the_puzzle_are_hidden_and_none_gets_lost() {
    for seed in 0..10 {
        let mut w = level(Level::ToyCoop, 2, seed);
        w.skip_to_stage(1);
        quiet(&mut w);
        let hidden: Vec<Pos> = w.squares().filter(|(_, s)| s.has_piece).map(|(p, _)| p).collect();
        assert_eq!(hidden.len() as i32, w.coop.as_ref().unwrap().puzzle.unwrap().total);
        assert!(hidden.len() >= 5);
        hidden.iter().for_each(|p| w.smash(*p));
        w.explode(hidden[0], 3, crate::ExplosionKind::Normal);
        wait(&mut w, 1_500);
        for (k, p) in hidden.iter().enumerate() {
            assert_eq!(w.square(*p).unwrap().item.kind, ItemKind::PuzzlePiece);
            assert!(w.coop.as_ref().unwrap().opened.is_none());
            w.players[0].health = 100;
            w.players[0].item = Item::new(ItemKind::BubbleBlaster, 0);
            put(&mut w, 0, *p);
            wait(&mut w, 20);
            assert_eq!(w.coop.as_ref().unwrap().puzzle.unwrap().found, k as i32 + 1);
            assert_eq!(w.players[0].item.kind, ItemKind::BubbleBlaster);
        }
        assert!(w.coop.as_ref().unwrap().opened.is_some());
    }
}

#[test]
fn the_toy_train_runs_people_over_and_a_bomb_stops_it() {
    let mut w = level(Level::ToyCoop, 2, 22);
    w.skip_to_stage(1);
    quiet(&mut w);
    let loco = |w: &World| w.hazards.loco.clone().unwrap();
    let ahead = loco(&w).ahead(w.now).nth(8).unwrap();
    put(&mut w, 0, ahead.0);
    let until = ahead.1 - w.now;
    wait(&mut w, until - 20);
    assert_eq!(w.players[0].health, 100);
    wait(&mut w, 40);
    assert!(w.players[0].health < 100);
    put(&mut w, 0, Pos::new(1, 1));
    let front = loco(&w).cars().next().unwrap();
    w.explode(front, 2, crate::ExplosionKind::Normal);
    assert!(loco(&w).is_derailed);
    let along = loco(&w).along();
    wait(&mut w, 3_000);
    assert_eq!(loco(&w).along(), along);
    wait(&mut w, 3_000);
    assert!(loco(&w).along() > along && !loco(&w).is_derailed);
}

#[test]
fn the_cat_only_gets_to_the_upper_half() {
    let mut w = level(Level::ToyCoop, 2, 23);
    quiet(&mut w);
    w.clear_blocks();
    put(&mut w, 0, Pos::new(3, 1));
    put(&mut w, 1, Pos::new(9, 12));
    w.announce(StrikeKind::Paw, crate::Area::new(8, 7, 10, 14), Dir::Down);
    wait(&mut w, StrikeKind::Paw.warns() + 200);
    assert!(w.players[1].health < 100 && w.players[0].health == 100);
}

#[test]
fn the_jack_can_only_be_hurt_while_it_is_out() {
    let mut w = level(Level::ToyCoop, 2, 24);
    w.skip_to_stage(2);
    quiet(&mut w);
    let hatches: Vec<Pos> = w.coop.as_ref().unwrap().map().all('H').collect();
    let jack = |w: &World| w.coop.as_ref().unwrap().jack.clone().unwrap();
    let hit = |w: &mut World, amount: i32| {
        let at = jack(w).pos;
        w.hurt_others(|p, _| p == at, amount);
    };
    let full = jack(&w).health;
    hit(&mut w, 20);
    assert_eq!(jack(&w).health, full);
    let mut seen = vec![];
    let mut outs = 0;
    while w.coop.as_ref().unwrap().outcome.is_none() {
        wait(&mut w, 100);
        w.players.iter_mut().for_each(|p| p.health = 100);
        let j = jack(&w);
        assert!(hatches.contains(&j.pos));
        if j.is_out() && seen.last() != Some(&j.pos) {
            seen.push(j.pos);
            outs += 1;
            hit(&mut w, 60);
        }
        assert!(w.now < 200_000);
    }
    assert!(w.coop.as_ref().unwrap().outcome.unwrap().is_won && outs >= 4, "{outs}");
}

#[test]
fn whoever_is_in_a_bubble_floats_and_falls() {
    let mut w = level(Level::ToyCoop, 2, 25);
    quiet(&mut w);
    w.clear_blocks();
    w.send_npc(NpcKind::Soldier, Pos::new(5, 6), None);
    while w.npcs[0].is_entering(w.now) {
        wait(&mut w, TICK_MS);
    }
    let (health, at) = (w.npcs[0].health, w.npcs[0].pos);
    w.shoot(crate::ShotKind::Bubble, at + Dir::Left, Default::default(), Dir::Right, Some(0));
    wait(&mut w, 600);
    assert!(w.npcs[0].bubbled.is_some() && w.shots.is_empty());
    let at = w.npcs[0].pos;
    wait(&mut w, 2_000);
    assert_eq!(w.npcs[0].pos, at);
    wait(&mut w, 2_000);
    assert!(w.npcs.first().is_none_or(|n| n.health < health - 5 && n.bubbled.is_none()));
}

#[test]
fn a_mouse_runs_until_it_has_to_be_wound_up() {
    let mut w = level(Level::ToyCoop, 2, 26);
    quiet(&mut w);
    w.clear_blocks();
    w.send_npc(NpcKind::Mouse, Pos::new(12, 4), None);
    let (mut rests, mut last, mut steps) = (0, None, 0);
    let mut was_resting = false;
    for _ in 0..20_000 / TICK_MS {
        w.step(&[]);
        w.players.iter_mut().for_each(|p| p.health = 100);
        let n = &w.npcs[0];
        steps += i32::from(last.replace(n.pos).is_some_and(|p| p != n.pos));
        rests += i32::from(n.aims_until.is_some() && !was_resting);
        was_resting = n.aims_until.is_some();
    }
    assert!((2..=5).contains(&rests) && steps > 50, "{rests} {steps}");
}

// --- The factory ---------------------------------------------------------------------------------

fn lay_bomb(world: &mut World, i: usize, at: Pos) {
    let was = world.players[i].pos;
    put(world, i, at);
    world.add_bomb(at, i);
    put(world, i, was);
}

#[test]
fn the_lift_only_gets_charged_while_somebody_stands_on_it_alone() {
    let mut w = level(Level::FactoryCoop, 2, 31);
    quiet(&mut w);
    w.clear_blocks();
    let charge = |w: &World| w.coop.as_ref().unwrap().lift.as_ref().unwrap().charged();
    wait(&mut w, 2_000);
    assert_eq!(charge(&w), 0.0);
    put(&mut w, 0, Pos::new(12, 7));
    wait(&mut w, 5_000);
    let alone = charge(&w);
    assert!(alone > 0.0);
    w.send_npc(NpcKind::Pirate, Pos::new(10, 9), None);
    w.npcs[0].slipped_until = i64::MAX / 4;
    wait(&mut w, 2_000);
    assert_eq!(charge(&w), alone, "not while one of the others is on it as well");
    w.npcs.clear();
    put(&mut w, 1, Pos::new(13, 8));
    wait(&mut w, 5_000);
    assert!(charge(&w) - alone > 1.3 * alone, "two are faster than one");
    wait(&mut w, 40_000);
    // Then it takes them up at once.
    assert_eq!(w.coop.as_ref().unwrap().stage, 1);
}

#[test]
fn rams_hit_who_stands_in_front_of_them() {
    let mut w = level(Level::FactoryCoop, 2, 32);
    quiet(&mut w);
    w.clear_blocks();
    let rams: Vec<_> = w.coop.as_ref().unwrap().rams().collect();
    assert_eq!(rams.len(), 4);
    let (area, way) = rams[0];
    put(&mut w, 0, area.from);
    put(&mut w, 1, Pos::new(12, 7));
    w.announce(StrikeKind::Ram, area, way);
    wait(&mut w, 2_500);
    assert!(w.players[0].health < 100 && w.players[1].health == 100);
}

#[test]
fn belts_carry_people_and_bombs() {
    for smooth in [true, false] {
        let mut w = World::new(Config { level: Level::FactoryCoop, players: 2, smooth, ..Config::default() }, 33);
        w.skip_to_stage(1);
        quiet(&mut w);
        w.clear_blocks();
        let (first, last) = (Pos::new(5, 3), Pos::new(9, 3));
        assert_eq!(w.belt(first), Some(Dir::Right));
        put(&mut w, 0, first);
        wait(&mut w, 1_300);
        assert!(w.players[0].pos.x > first.x + 1 && w.players[0].pos.y == first.y, "{smooth}: {:?}", w.players[0].pos);
        put(&mut w, 0, Pos::new(1, 7));
        lay_bomb(&mut w, 0, first);
        wait(&mut w, 1_300);
        assert!(w.bombs[0].pos.x > first.x + 1 && w.has_bomb(w.bombs[0].pos), "{smooth}: {:?}", w.bombs[0]);
        wait(&mut w, 200);
        assert!(w.bombs.len() == 1 && w.bombs[0].pos.x > last.x - 2, "{smooth}: {:?}", w.bombs);
        wait(&mut w, 1_800);
        assert!(w.bombs.is_empty() && w.squares().all(|(_, s)| s.bomb.is_none()));
    }
}

#[test]
fn cells_have_to_be_carried_to_their_sockets() {
    let mut w = level(Level::FactoryCoop, 2, 34);
    w.skip_to_stage(1);
    quiet(&mut w);
    w.clear_blocks();
    let cells = |w: &World| w.squares().filter(|(_, s)| s.item.kind == ItemKind::PowerCell).map(|(p, _)| p).collect::<Vec<_>>();
    let sockets: Vec<Pos> = w.hazards.line.as_ref().unwrap().sockets.iter().map(|(p, _)| *p).collect();
    assert_eq!((cells(&w).len(), sockets.len()), (4, 4));
    wait(&mut w, 1_000);
    w.players[0].item = Item::new(ItemKind::RailGun, 0);
    let first = cells(&w)[0];
    put(&mut w, 0, first);
    wait(&mut w, 20);
    assert!(w.players[0].carries && cells(&w).len() == 3);
    // Whoever dies loses it, and so does whoever wants to lay a bomb.
    w.step(&[PlayerInput { bomb: true, ..Default::default() }]);
    assert!(!w.players[0].carries && cells(&w).len() == 4 && w.bombs.is_empty() && w.players[0].item.kind == ItemKind::RailGun);
    for socket in &sockets {
        let at = cells(&w)[0];
        put(&mut w, 0, at);
        wait(&mut w, 1_000);
        assert!(w.players[0].carries);
        put(&mut w, 0, *socket);
        wait(&mut w, 20);
        assert!(!w.players[0].carries);
    }
    wait(&mut w, 20);
    assert!(w.coop.as_ref().unwrap().opened.is_some());
}

#[test]
fn one_half_of_the_gates_is_always_open() {
    let mut w = level(Level::FactoryCoop, 2, 35);
    w.skip_to_stage(1);
    let since = w.coop.as_ref().unwrap().since;
    let line = w.hazards.line.clone().unwrap();
    assert_eq!(line.gates.len(), 4);
    for time in (0..10_000).step_by(50) {
        assert!(!(line.burns(0, time) && line.burns(1, time)));
        assert_eq!(line.burns(0, time), line.burns_in(0, time) == 0);
    }
    quiet(&mut w);
    w.clear_blocks();
    put(&mut w, 0, line.gates[0].from);
    put(&mut w, 1, Pos::new(1, 7));
    wait(&mut w, crate::GATE_MS * 2);
    assert!(w.now > since && w.players[0].health < 100 && w.players[1].health == 100);
}

#[test]
fn the_rail_gun_goes_through_everything_up_to_the_wall() {
    let mut w = level(Level::FactoryCoop, 2, 36);
    quiet(&mut w);
    w.clear_blocks();
    put(&mut w, 0, Pos::new(12, 4));
    put(&mut w, 1, Pos::new(14, 4));
    let behind = [Pos::new(16, 4), Pos::new(20, 4)];
    behind.into_iter().for_each(|p| w.send_npc(NpcKind::Sawbot, p, None));
    w.square_mut(Pos::new(18, 4)).tile = Tile::Block;
    w.npcs.iter_mut().for_each(|n| n.iced_until = i64::MAX / 4);
    w.players[0].item = Item::new(ItemKind::RailGun, 0);
    w.step(&[PlayerInput { use_item: true, face: Some(Dir::Right), ..Default::default() }]);
    assert!(w.npcs.is_empty() && w.players[1].health == 100 && w.square(Pos::new(18, 4)).unwrap().tile == Tile::Empty);
}

#[test]
fn the_overseer_only_suffers_from_what_it_swallows() {
    let mut w = level(Level::FactoryCoop, 2, 37);
    w.skip_to_stage(2);
    quiet(&mut w);
    w.clear_blocks();
    w.players.iter_mut().for_each(|p| p.max_bombs = 9);
    let core = |w: &World| w.coop.as_ref().unwrap().overseer.clone().unwrap();
    let health = core(&w).health;
    wait(&mut w, 3_100);
    assert!(core(&w).is_open());
    let body = core(&w).body;
    w.explode(Pos::new(body.from.x - 1, body.from.y), 6, crate::ExplosionKind::Normal);
    assert_eq!(core(&w).health, health);
    // On the belt from the left, which runs into it.
    lay_bomb(&mut w, 0, Pos::new(5, 8));
    wait(&mut w, 2_500);
    assert!(w.bombs.is_empty() && core(&w).health == health, "it has swallowed it");
    wait(&mut w, 2_000);
    assert_eq!(core(&w).health, health - 1);
    while !core(&w).has_turned_belts() {
        w.step(&[]);
    }
    assert_eq!(w.belt(Pos::new(5, 8)), Some(Dir::Left));
    assert!(w.strikes.iter().filter(|s| s.kind == StrikeKind::Slag).count() == 4);
}

#[test]
fn one_can_hide_from_the_beam() {
    let mut w = level(Level::FactoryCoop, 2, 38);
    w.skip_to_stage(2);
    quiet(&mut w);
    w.clear_blocks();
    // Behind a pillar, as seen from the middle, and out in the open.
    put(&mut w, 0, Pos::new(1, 13));
    put(&mut w, 1, Pos::new(3, 10));
    let before = [w.players[0].health, w.players[1].health];
    let body = w.overseer().unwrap().body;
    let all: Vec<Pos> = (0..crate::TURN).step_by(25).flat_map(|a| w.beam(body, a)).collect();
    assert!(!all.contains(&Pos::new(3, 13)) && all.contains(&Pos::new(3, 10)));
    wait(&mut w, 3_000 + 1_800 + 14_000);
    assert!(w.players[1].health < before[1]);
}

// --- The sunken temple ---------------------------------------------------------------------------

#[test]
fn nobody_can_do_without_air_for_long() {
    let mut w = level(Level::TempleCoop, 2, 40);
    quiet(&mut w);
    w.clear_blocks();
    let vent = w.squares().find(|(_, s)| s.has_air).map(|(p, _)| p).unwrap();
    put(&mut w, 0, vent);
    put(&mut w, 1, Pos::new(1, 7));
    wait(&mut w, crate::FULL_AIR - 1_000);
    assert_eq!((w.players[0].air, w.players[0].health, w.players[1].health), (crate::FULL_AIR, 100, 100));
    wait(&mut w, 6_000);
    assert!(w.players[1].air == 0 && w.players[1].health < 80 && w.players[0].health == 100);
    // It does not take long to get it back, and then all is well again.
    put(&mut w, 1, vent);
    wait(&mut w, 3_000);
    let health = w.players[1].health;
    assert_eq!(w.players[1].air, crate::FULL_AIR);
    wait(&mut w, 3_000);
    assert_eq!(w.players[1].health, health);
    // Everywhere else there is enough of it.
    let mut other = level(Level::FactoryCoop, 2, 40);
    quiet(&mut other);
    wait(&mut other, 2_000);
    assert_eq!(other.players[0].air, crate::FULL_AIR);
}

#[test]
fn mirrors_lead_the_light_to_the_eye() {
    for seed in 0..12 {
        let mut w = level(Level::TempleCoop, 2, seed);
        quiet(&mut w);
        let wrong = targets(&w);
        assert!(wrong.len() >= 2, "{seed}: {wrong:?}");
        wait(&mut w, 2_000);
        assert!(w.light().unwrap().lit.is_none() && w.coop.as_ref().unwrap().opened.is_none(), "{seed}");
        hit_all(&mut w);
        assert!(targets(&w).is_empty(), "{seed}");
        w.clear_blocks();
        assert_eq!(w.ray_of_light().last().unwrap().0, w.light().unwrap().eye, "{seed}");
        wait(&mut w, 1_000);
        assert!(w.light().unwrap().lit.is_some() && w.coop.as_ref().unwrap().opened.is_none());
        wait(&mut w, 1_000);
        assert!(w.coop.as_ref().unwrap().opened.is_some(), "{seed}");
    }
}

#[test]
fn an_explosion_turns_a_mirror_once_and_a_block_stops_the_light() {
    let mut w = level(Level::TempleCoop, 2, 41);
    quiet(&mut w);
    w.clear_blocks();
    let first = *w.ray_of_light().iter().map(|(p, _)| p).find(|p| w.has_thing(**p)).unwrap();
    let is_turned = |w: &World| w.things.iter().find(|t| t.pos == first).unwrap().is_turned;
    let before = is_turned(&w);
    w.explode(Pos::new(first.x - 1, first.y), 4, crate::ExplosionKind::Normal);
    wait(&mut w, 1_500);
    assert_ne!(is_turned(&w), before);
    let from = w.light().unwrap().from;
    assert!(w.ray_of_light().len() as i32 > first.x - from.x);
    w.square_mut(from + Dir::Right).tile = Tile::Block;
    assert_eq!(w.ray_of_light().len(), 1);
}

#[test]
fn the_turtle_only_swims_while_somebody_is_with_it() {
    let mut w = level(Level::TempleCoop, 2, 42);
    w.skip_to_stage(1);
    quiet(&mut w);
    w.clear_blocks();
    let start = w.turtle().unwrap().pos();
    let far = w.squares().map(|(p, _)| p).filter(|p| w.is_walkable(*p)).max_by_key(|p| p.distance(start)).unwrap();
    [0, 1].into_iter().for_each(|i| put(&mut w, i, far));
    wait(&mut w, 2_000);
    assert_eq!((w.turtle().unwrap().step, w.turtle().unwrap().waits), (0, Some(crate::Waits::Alone)));
    // Behind it, all the way.
    for _ in 0..80_000 / TICK_MS {
        let pos = w.turtle().unwrap().pos();
        let near = w.squares().map(|(p, _)| p).filter(|p| w.is_walkable(*p) && !w.turtle().unwrap().path.iter().any(|q| crate::temple::body(*q).has(*p))).min_by_key(|p| p.distance(pos));
        put(&mut w, 0, near.unwrap());
        w.step(&[]);
        if w.coop.as_ref().unwrap().opened.is_some() {
            break;
        }
        // Nobody walks through it, and it takes its health along.
        assert!(!w.is_walkable(pos) && w.coop.as_ref().unwrap().ward().unwrap().area.has(pos));
    }
    assert!(w.coop.as_ref().unwrap().opened.is_some(), "{:?}", w.turtle());
}

#[test]
fn a_block_or_a_bomb_stops_the_turtle() {
    let mut w = level(Level::TempleCoop, 2, 43);
    w.skip_to_stage(1);
    quiet(&mut w);
    w.clear_blocks();
    let next = w.turtle().unwrap().path[2];
    w.square_mut(next).tile = Tile::Block;
    put(&mut w, 0, Pos::new(2, 7));
    wait(&mut w, 3_000);
    assert_eq!(w.turtle().unwrap().waits, Some(crate::Waits::Blocked));
    w.square_mut(next).tile = Tile::Empty;
    wait(&mut w, 1_500);
    assert!(w.turtle().unwrap().step > 0);
}

#[test]
fn light_brings_the_angler_down_and_only_then_it_can_be_hurt() {
    let mut w = level(Level::TempleCoop, 2, 44);
    w.skip_to_stage(2);
    quiet(&mut w);
    w.clear_blocks();
    let angler = |w: &World| w.angler().unwrap().clone();
    let (nest, health) = (angler(&w).nest, angler(&w).health);
    w.explode(nest, 5, crate::ExplosionKind::Normal);
    wait(&mut w, 1_000);
    assert_eq!(angler(&w).health, health);
    let crystals = targets(&w);
    assert_eq!((crystals.len(), angler(&w).needs), (4, 2));
    w.hurt_things(crystals[0], 5);
    wait(&mut w, 1_000);
    assert_eq!(w.shining(), 1);
    w.hurt_things(crystals[1], 5);
    while angler(&w).hunt != crate::Hunt::Dazzled {
        w.step(&[]);
        assert!(w.now < 30_000);
    }
    w.explode(nest, 5, crate::ExplosionKind::Normal);
    wait(&mut w, 1_000);
    assert!(angler(&w).health < health);
    wait(&mut w, 10_000);
    assert!(angler(&w).hunt != crate::Hunt::Dazzled && w.shining() == 0);
}

#[test]
fn the_angler_draws_people_and_bombs_towards_it_and_chokes_on_them() {
    let mut w = level(Level::TempleCoop, 2, 45);
    w.skip_to_stage(2);
    quiet(&mut w);
    w.clear_blocks();
    let mut was_drawn = false;
    for _ in 0..60_000 / TICK_MS {
        w.step(&[]);
        w.players.iter_mut().for_each(|p| p.health = 100);
        let at = w.squares().map(|(p, _)| p).find(|p| w.current(*p).is_some() && w.is_walkable(*p) && p.distance(w.angler().unwrap().nest) < 4);
        if let Some(at) = at {
            let dir = w.current(at).unwrap();
            put(&mut w, 0, at);
            wait(&mut w, 700);
            assert!(w.players[0].pos != at && w.players[0].pos.distance(at + dir) < 2);
            was_drawn = true;
            break;
        }
    }
    assert!(was_drawn);
}

#[test]
fn the_trident_washes_enemies_away() {
    let mut w = level(Level::TempleCoop, 2, 46);
    quiet(&mut w);
    w.clear_blocks();
    let from = Pos::new(2, 6);
    put(&mut w, 0, from);
    put(&mut w, 1, Pos::new(4, 6));
    w.send_npc(NpcKind::Crab, Pos::new(6, 6), None);
    w.npcs[0].health = 30;
    w.npcs[0].iced_until = i64::MAX / 4;
    w.square_mut(Pos::new(5, 7)).tile = Tile::Block;
    w.players[0].item = Item::new(ItemKind::Trident, 0);
    w.step(&[PlayerInput { use_item: true, face: Some(Dir::Right), ..Default::default() }]);
    wait(&mut w, 1_500);
    assert_eq!((w.npcs[0].health, w.players[1].health), (16, 100));
    assert!(w.npcs[0].pos.x > 8 && w.square(Pos::new(5, 7)).unwrap().tile == Tile::Empty, "{:?}", w.npcs[0].pos);
}

#[test]
fn a_jellyfish_glows_before_it_gives_shocks() {
    let mut w = level(Level::TempleCoop, 2, 47);
    quiet(&mut w);
    w.clear_blocks();
    put(&mut w, 0, Pos::new(4, 8));
    put(&mut w, 1, Pos::new(1, 7));
    w.send_npc(NpcKind::Jelly, Pos::new(5, 8), Some(0));
    w.npcs[0].last = -10_000;
    wait(&mut w, 400);
    assert!(w.npcs[0].aims_until.is_some() && w.players[0].health == 100);
    wait(&mut w, 600);
    assert!(w.players[0].health < 100 && w.players[1].health == 100);
}

// --- The sky harbor ------------------------------------------------------------------------------

/// A calm stage without blocks, high up.
fn sky(stage: u8, players: usize, seed: u64) -> World {
    let mut w = level(Level::SkyCoop, players, seed);
    if stage > 0 {
        w.skip_to_stage(stage);
    }
    quiet(&mut w);
    w.clear_blocks();
    w
}

fn blow(w: &mut World, dir: Dir) {
    let since = w.now - crate::RISES_MS;
    w.hazards.gust = Some(crate::Gust { dir, since, until: w.now + 3_000 });
}

#[test]
fn the_wind_takes_people_and_bombs_along_unless_something_keeps_it_off() {
    let mut w = sky(0, 2, 50);
    // One in the open, and one with a pillar right before them.
    let open = Pos::new(2, 12);
    let pillar = w.squares().find(|(p, s)| s.tile == Tile::Barrier && s.terrain == Terrain::Land && p.x > 14 && w.is_walkable(*p + Dir::Up) && w.is_walkable(*p + Dir::Up + Dir::Up)).unwrap().0;
    let behind = pillar + Dir::Up;
    put(&mut w, 0, open);
    put(&mut w, 1, behind);
    blow(&mut w, Dir::Up);
    assert_eq!((w.blown(open), w.blown(behind)), (Some(Dir::Up), None));
    wait(&mut w, 600);
    assert!(w.players[0].pos.y > open.y && w.players[1].pos == behind);
    // Nobody is blown off the island.
    wait(&mut w, 3_000);
    assert!(w.players.iter().all(|p| p.is_alive() && p.health == 100 && w.square(p.pos).is_some_and(|s| !s.is_outside)));
    // One hears it before it is there.
    assert!(w.gust().is_none());
    while w.gust().is_none() {
        w.step(&[]);
    }
    assert!(!w.gust().unwrap().blows(w.now) && w.blown(open).is_none());
    let since = w.now;
    while !w.gust().unwrap().blows(w.now) {
        w.step(&[]);
    }
    assert_eq!(w.now - since, crate::RISES_MS);
}

#[test]
fn enough_fires_have_to_burn_at_the_same_time() {
    for (players, needs) in [(2, 3), (4, 4)] {
        let mut w = sky(0, players, 51);
        let fires = targets(&w);
        assert_eq!((fires.len(), w.fires_needed()), (5, needs));
        // They don't burn for ever.
        w.hurt_things(fires[0], 1);
        assert_eq!(w.burning(), 1);
        w.hazards.gust = Some(crate::Gust { dir: Dir::Up, since: i64::MAX / 4, until: i64::MAX / 4 });
        wait(&mut w, crate::BURNS_MS + 100);
        assert_eq!(w.burning(), 0);
        for at in &fires[..needs - 1] {
            w.hurt_things(*at, 1);
        }
        wait(&mut w, 100);
        assert!(w.coop.as_ref().unwrap().opened.is_none());
        w.hurt_things(fires[needs - 1], 1);
        wait(&mut w, 100);
        assert!(w.coop.as_ref().unwrap().opened.is_some() && targets(&w).is_empty());
    }
}

#[test]
fn the_wind_blows_out_a_fire_that_nothing_shelters() {
    for dir in Dir::ALL {
        let mut w = sky(0, 2, 52);
        hit_all(&mut w);
        w.coop.as_mut().unwrap().opened = None;
        let kept = w.things.iter().filter(|t| w.is_sheltered(t.pos, dir)).count();
        let players = w.players.len();
        // Too few to be seen, so that nothing opens.
        w.things.iter_mut().skip(2).for_each(|t| t.hit_at = None);
        let kept_of_two = w.things.iter().take(2).filter(|t| w.is_sheltered(t.pos, dir)).count();
        blow(&mut w, dir);
        wait(&mut w, 2_500);
        assert_eq!(w.burning(), 2, "{dir:?}: not before the end of it");
        wait(&mut w, 600);
        assert_eq!(w.burning(), kept_of_two, "{dir:?}: {kept} for {players}");
    }
}

#[test]
fn an_airship_flies_as_fast_as_its_engines_let_it() {
    let mut w = sky(1, 2, 53);
    assert_eq!(w.engines(), (4, 4));
    wait(&mut w, crate::FAR / 8);
    let half = w.flight().unwrap().way;
    assert!((half - crate::FAR / 2).abs() < 100);
    // Two of them are gone.
    let engines: Vec<Pos> = w.things.iter().filter(|t| t.kind == ThingKind::Engine).map(|t| t.pos).collect();
    for at in &engines[..2] {
        while w.engines().0 == 4 || w.things.iter().any(|t| t.pos == *at && t.hit_at.is_none()) {
            assert!(w.gnaw(*at + Dir::Up, 9));
        }
    }
    assert_eq!(w.engines(), (2, 4));
    wait(&mut w, 10_000);
    assert!((w.flight().unwrap().way - half - 20_000).abs() < 100);
    // Whoever stands beside one gets it going again.
    let beside = Dir::ALL.into_iter().map(|d| engines[0] + d).find(|p| w.is_walkable(*p)).unwrap();
    put(&mut w, 0, beside);
    w.hazards.gust = Some(crate::Gust { dir: Dir::Up, since: i64::MAX / 4, until: i64::MAX / 4 });
    wait(&mut w, crate::MENDS_MS + 50);
    assert_eq!(w.engines(), (3, 4));
    while w.coop.as_ref().unwrap().opened.is_none() {
        w.step(&[]);
        assert!(w.now < 200_000);
    }
    assert!(!w.is_over());
}

#[test]
fn an_airship_without_engines_comes_down() {
    let mut w = sky(1, 2, 54);
    let now = w.now;
    w.things.iter_mut().filter(|t| t.kind == ThingKind::Engine).for_each(|t| t.hit_at = Some(now));
    wait(&mut w, crate::HIGH - 1_000);
    assert!(!w.is_over() && w.flight().unwrap().height > 0);
    wait(&mut w, 2_000);
    assert!(w.is_over() && !w.coop.as_ref().unwrap().outcome.unwrap().is_won);
}

#[test]
fn gremlins_take_engines_apart() {
    let mut w = sky(1, 2, 55);
    put(&mut w, 0, Pos::new(0, 5));
    put(&mut w, 1, Pos::new(0, 7));
    for k in 0..3 {
        w.send_npc(NpcKind::Gremlin, Pos::new(14 + k, 11), None);
    }
    for _ in 0..40_000 / TICK_MS {
        w.step(&[]);
        w.players.iter_mut().for_each(|p| p.health = 100);
        if w.engines().0 < 4 {
            return;
        }
    }
    panic!("they did not care");
}

#[test]
fn a_rod_takes_lightning_and_enough_of_them_bring_the_bird_down() {
    let mut w = sky(2, 2, 56);
    let bolt = |w: &mut World, p: Pos| {
        w.announce(StrikeKind::Bolt, crate::Area::new(p.x - 1, p.y - 1, p.x + 1, p.y + 1), Dir::Down);
        wait(w, StrikeKind::Bolt.warns() + 50);
    };
    let rods: Vec<Pos> = w.things.iter().filter(|t| t.kind == ThingKind::Rod).map(|t| t.pos).collect();
    let far = w.squares().map(|(p, _)| p).find(|p| w.is_walkable(*p) && w.rod_near(*p).is_none()).unwrap();
    let held = |w: &mut World| w.coop.as_mut().unwrap().roc.as_mut().unwrap().until = i64::MAX / 4;
    held(&mut w);
    put(&mut w, 0, far);
    bolt(&mut w, far);
    assert!(w.players[0].health < 100 && w.charged() == 0);
    let health = w.players[1].health;
    for (k, rod) in rods.iter().take(2).enumerate() {
        let beside = Dir::ALL.into_iter().map(|d| *rod + d).find(|p| w.is_walkable(*p)).unwrap();
        put(&mut w, 1, beside);
        bolt(&mut w, beside);
        assert_eq!(w.players[1].health, health, "nobody is hurt beside a rod");
        assert!(w.charged() == k + 1 || w.roc().unwrap().mood == crate::Soars::Falls);
    }
    let nest = w.roc().unwrap().nest;
    w.hurt_others(|p, _| p == nest, 20);
    assert_eq!(w.roc().unwrap().health, w.roc().unwrap().max_health, "not yet");
    wait(&mut w, 2_000);
    assert_eq!(w.roc().unwrap().mood, crate::Soars::Stunned);
    w.hurt_others(|p, _| p == nest, 9_999);
    wait(&mut w, 50);
    assert!(w.coop.as_ref().unwrap().outcome.unwrap().is_won);
}

#[test]
fn the_grapnel_pulls_enemies_over_and_its_owner_across() {
    let mut w = sky(0, 2, 57);
    let shoot = |w: &mut World, dir: Dir| {
        w.players[0].relic_ready = w.now;
        w.players[0].facing = dir;
        w.use_relic(0);
    };
    w.players[0].item = Item::new(ItemKind::Grapnel, 0);
    // A row without anything in it, except for somebody at its other end.
    let from = Pos::new(1, 12);
    put(&mut w, 0, from);
    w.send_npc(NpcKind::Gremlin, Pos::new(6, 12), None);
    let health = w.npcs[0].health + 50;
    w.npcs[0].health = health;
    shoot(&mut w, Dir::Right);
    assert_eq!((w.npcs[0].pos, w.players[0].pos), (Pos::new(2, 12), from));
    assert!(w.npcs[0].health < health && w.npcs[0].is_slipping(w.now));
    w.npcs.clear();
    // Across the ravine, where there is no bridge.
    let edge = w.squares().map(|(p, _)| p).find(|p| {
        let row: Vec<_> = (1..=8).map_while(|k| w.square(Pos::new(p.x + k, p.y))).collect();
        w.is_walkable(*p) && row.len() == 8 && row[..3].iter().all(|s| s.terrain == Terrain::Deep) && row[3].tile == Tile::Empty && row[4..].iter().any(|s| s.tile == Tile::Barrier && !s.is_outside)
    }).expect("a place to cross");
    put(&mut w, 0, edge);
    wait(&mut w, 2_000);
    put(&mut w, 0, edge);
    shoot(&mut w, Dir::Right);
    let to = w.players[0].pos;
    assert!(to.x > edge.x + 3 && w.is_walkable(to), "{edge:?} {to:?}");
    assert_eq!(w.hooks.last().unwrap().reels, Some(to));
}

#[test]
fn a_buzzard_comes_down_and_can_be_hit_while_it_sits_there() {
    let mut w = sky(0, 2, 58);
    w.hazards.gust = Some(crate::Gust { dir: Dir::Up, since: i64::MAX / 4, until: i64::MAX / 4 });
    put(&mut w, 0, Pos::new(3, 12));
    put(&mut w, 1, Pos::new(25, 7));
    w.send_npc(NpcKind::Buzzard, Pos::new(8, 14), None);
    for _ in 0..12_000 / TICK_MS {
        w.step(&[]);
        if w.players[0].health < 100 {
            let at = w.npcs[0].pos;
            wait(&mut w, crate::SITS_MS / 2);
            assert_eq!(w.npcs[0].pos, at, "it has to rest");
            w.hurt_others(|p, _| p == at, 99);
            assert!(w.npcs.is_empty());
            return;
        }
    }
    panic!("it never came down: {:?}", w.npcs[0]);
}

/// Somebody stands beside a ravine, so that it could end up above it.
#[test]
fn a_buzzard_never_sits_down_beside_the_ground() {
    let mut w = sky(0, 2, 59);
    w.hazards.gust = Some(crate::Gust { dir: Dir::Up, since: i64::MAX / 4, until: i64::MAX / 4 });
    let is_deep = |w: &World, p: Pos| w.square(p).is_some_and(|s| s.is_outside || s.terrain == Terrain::Deep);
    let edge = w.squares().map(|(p, _)| p).find(|p| w.is_walkable(*p) && is_deep(&w, *p + Dir::Up)).unwrap();
    [0, 1].into_iter().for_each(|i| put(&mut w, i, edge));
    w.players.iter_mut().for_each(|p| p.health = 100_000);
    w.send_npc(NpcKind::Buzzard, edge.step(Dir::Down, 4), None);
    let (mut last, mut since) = (w.npcs[0].pos, w.now);
    for _ in 0..40_000 / TICK_MS {
        w.step(&[]);
        let n = &w.npcs[0];
        if n.pos != last || n.offset != Offset::default() || n.aims_until.is_some() {
            (last, since) = (n.pos, w.now);
        }
        assert!(!is_deep(&w, n.pos) || w.now - since < 800, "it sits at {:?}", n.pos);
    }
    assert!(w.npcs[0].attacks > 2);
}

// --- The crooked carnival ------------------------------------------------------------------------

/// A stage without blocks, to which nobody comes.
fn carnival(stage: u8, players: usize, seed: u64) -> World {
    let mut w = level(Level::CarnivalCoop, players, seed);
    if stage > 0 {
        w.skip_to_stage(stage);
    }
    quiet(&mut w);
    w.clear_blocks();
    w
}

#[test]
fn ducks_ride_with_the_belts_and_enough_of_them_open_the_way() {
    let mut w = carnival(0, 2, 70);
    wait(&mut w, 6_000);
    let duck = w.gallery().unwrap().ducks[0].clone();
    // As fast as a bomb on the same belt.
    let (at, _) = duck.place(w.now);
    assert!(w.belt(at) == Some(duck.lane.dir));
    let mut worth = 0;
    while w.coop.as_ref().unwrap().opened.is_none() {
        w.step(&[]);
        let now = w.now;
        let Some(duck) = w.gallery().unwrap().ducks.iter().find(|d| d.hit_at.is_none() && d.place(now).0.distance(d.lane.from) > 3).cloned() else { continue };
        let (score, at) = (w.gallery().unwrap().score, duck.place(now).0);
        w.players.iter_mut().for_each(|p| p.health = 100);
        w.hurt_others(|p, _| p == at, 5);
        assert_eq!(w.gallery().unwrap().score, score + duck.kind.worth());
        worth += duck.kind.worth();
        // A second hit does not count.
        w.hurt_others(|p, _| p == at, 5);
        assert_eq!(w.gallery().unwrap().score, score + duck.kind.worth());
        assert!(w.now < 200_000);
    }
    assert!(worth >= w.gallery().unwrap().wanted - 12 && !w.is_over());
    wait(&mut w, 9_000);
    assert!(w.gallery().unwrap().ducks.is_empty(), "nobody shoots any more");
}

#[test]
fn a_black_duck_goes_off() {
    let mut w = carnival(0, 2, 71);
    loop {
        w.step(&[]);
        let now = w.now;
        let Some(at) = w.gallery().unwrap().ducks.iter().find(|d| d.kind == crate::DuckKind::Black && d.along(now) > 4.0).map(|d| d.place(now).0) else { continue };
        w.hurt_others(|p, _| p == at, 5);
        wait(&mut w, 15);
        assert!(w.explosions.iter().filter(|e| e.pos.distance(at) <= 3).count() > 4);
        return;
    }
}

#[test]
fn everybody_needs_a_seat_when_the_music_stops() {
    let mut w = carnival(1, 3, 72);
    let ring = w.squares().find(|(_, s)| s.belt.is_some()).unwrap().0;
    assert!(w.belt(ring).is_some());
    let stop = |w: &mut World| {
        while w.party().unwrap().plays() {
            w.step(&[]);
            w.players.iter_mut().for_each(|p| p.health = 100);
        }
        w.party().unwrap().seats.iter().map(|s| s.pos).collect::<Vec<_>>()
    };
    let seats = stop(&mut w);
    assert_eq!((seats.len(), w.belt(ring)), (4, None));
    // Two of them share one, which only counts for one of them.
    for i in 0..3 {
        put(&mut w, i, seats[i.min(1)]);
    }
    let sit = |w: &mut World| {
        while !w.party().unwrap().plays() {
            w.step(&[]);
        }
    };
    sit(&mut w);
    assert_eq!((w.party().unwrap().won, w.party().unwrap().last.unwrap().0), (0, false));
    assert_eq!(w.players.iter().filter(|p| p.health < 100).count(), 1);
    // And five times all of them have one.
    for k in 1..=5 {
        let seats = stop(&mut w);
        assert!(seats.iter().all(|s| w.is_walkable(*s)));
        (0..3).for_each(|i| put(&mut w, i, seats[i]));
        sit(&mut w);
        assert_eq!(w.party().unwrap().won, k);
        assert!(w.players.iter().all(|p| p.health == 100));
    }
    wait(&mut w, 20);
    assert!(w.coop.as_ref().unwrap().opened.is_some());
}

#[test]
fn a_clown_takes_a_seat() {
    let mut w = carnival(1, 2, 73);
    while w.party().unwrap().plays() {
        w.step(&[]);
    }
    let seat = w.party().unwrap().seats[2].pos;
    let near = Dir::ALL.into_iter().map(|d| seat + d).find(|p| w.is_walkable(*p) && !w.party().unwrap().seats.iter().any(|s| s.pos == *p)).unwrap();
    w.send_npc(NpcKind::Clown, near, None);
    wait(&mut w, 1_000);
    let taken = w.party().unwrap().seats.iter().filter(|s| s.taken == Some(crate::Sitter::Clown)).count();
    assert_eq!(taken, 1);
}

/// Goes on until he has begun with this.
fn until(w: &mut World, trick: crate::Trick) {
    for _ in 0..60_000 / TICK_MS {
        if w.show().unwrap().trick == trick {
            return;
        }
        w.step(&[]);
        w.players.iter_mut().for_each(|p| p.health = 100);
    }
    panic!("{trick:?} never came");
}

#[test]
fn the_ringmaster_is_below_the_hat_that_came_down_on_him() {
    let mut w = carnival(2, 2, 74);
    until(&mut w, crate::Trick::Hides);
    let (at, hats) = (w.show().unwrap().pos, w.show().unwrap().hats.clone());
    assert_eq!(hats.len(), 3);
    // Follows it with the eyes.
    let mut mine = hats.iter().position(|h| h.to == at).unwrap();
    until(&mut w, crate::Trick::Waits);
    let full = w.show().unwrap().health;
    let place = w.show().unwrap().hats[mine].to;
    // Another one first.
    let wrong = w.show().unwrap().hats.iter().position(|h| h.to != place).unwrap();
    let there = w.show().unwrap().hats[wrong].to;
    w.hurt_others(|p, _| p == there, 5);
    w.step(&[]);
    assert_eq!((w.show().unwrap().hats.len(), w.show().unwrap().trick), (2, crate::Trick::Waits));
    assert!(!w.npcs.is_empty() || !w.strikes.is_empty(), "there was something else in it");
    mine -= usize::from(wrong < mine);
    assert_eq!(w.show().unwrap().hats[mine].to, place);
    w.hurt_others(|p, _| p == place, 5);
    w.step(&[]);
    assert_eq!((w.show().unwrap().trick, w.show().unwrap().pos, w.show().unwrap().health), (crate::Trick::Caught, place, full));
    w.hurt_others(|p, _| p == place, 20);
    assert_eq!(w.show().unwrap().health, full - 20);
    // Enough for once.
    w.step(&[]);
    w.hurt_others(|p, _| p == place, full / 3);
    w.step(&[]);
    assert_eq!(w.show().unwrap().trick, crate::Trick::Bows);
    let next = w.show().unwrap().pos;
    w.hurt_others(|p, _| p == next, 9_999);
    wait(&mut w, 50);
    assert!(w.coop.as_ref().unwrap().outcome.unwrap().is_won);
}

#[test]
fn he_laughs_at_those_who_do_not_find_him() {
    let mut w = carnival(2, 2, 75);
    until(&mut w, crate::Trick::Waits);
    until(&mut w, crate::Trick::Laughs);
    assert_eq!(w.strikes.iter().filter(|s| s.kind == StrikeKind::Cards).count(), 4);
    until(&mut w, crate::Trick::Hides);
}

#[test]
fn a_wand_makes_rabbits_of_enemies_and_they_leave_something_behind() {
    let mut w = carnival(0, 2, 76);
    let from = Pos::new(4, 8);
    put(&mut w, 0, from);
    put(&mut w, 1, Pos::new(18, 0));
    w.players[0].item = Item::new(ItemKind::MagicWand, 0);
    w.players[0].facing = Dir::Right;
    w.send_npc(NpcKind::Clown, Pos::new(9, 8), None);
    w.use_relic(0);
    assert_eq!((w.npcs[0].kind, w.npcs[0].pos, w.spells.len()), (NpcKind::Rabbit, Pos::new(9, 8), 1));
    // Nothing does it any harm.
    w.hurt_others(|_, _| true, 50);
    assert_eq!(w.npcs.len(), 1);
    let lying = |w: &World| w.squares().filter(|(_, s)| s.tile == Tile::Empty && s.item.kind != ItemKind::None).count();
    let before = lying(&w);
    wait(&mut w, crate::HOPS_MS + 500);
    assert!(w.npcs.is_empty());
    assert_eq!(lying(&w), before + 1);
}

#[test]
fn a_wand_finds_enemies_behind_blocks_and_beside_whoever_holds_it() {
    let mut w = carnival(0, 2, 79);
    put(&mut w, 0, Pos::new(6, 8));
    put(&mut w, 1, Pos::new(18, 0));
    w.players[0].item = Item::new(ItemKind::MagicWand, 0);
    w.players[0].facing = Dir::Right;
    w.send_npc(NpcKind::Clown, Pos::new(3, 6), None);
    w.use_relic(0);
    assert_eq!((w.npcs[0].kind, w.spells[0].to), (NpcKind::Rabbit, Pos::new(3, 6)));
}

/// Those that fly had once been waiting for a target that nobody had given them.
#[test]
fn whoever_comes_by_itself_goes_after_somebody_and_hurts_them() {
    for (level, kind) in [
        (Level::DragonCoop, NpcKind::Whelp), (Level::DragonCoop, NpcKind::Skeleton), (Level::FactoryCoop, NpcKind::Drone), (Level::FactoryCoop, NpcKind::Sawbot), (Level::TempleCoop, NpcKind::Jelly),
        (Level::TempleCoop, NpcKind::Crab), (Level::CarnivalCoop, NpcKind::Clown), (Level::CarnivalCoop, NpcKind::Hound), (Level::SkyCoop, NpcKind::Gremlin), (Level::SkyCoop, NpcKind::Buzzard),
        (Level::ToyCoop, NpcKind::Soldier), (Level::ToyCoop, NpcKind::Mouse), (Level::ValleyCoop, NpcKind::Raptor), (Level::ValleyCoop, NpcKind::Spitter), (Level::PirateCoop, NpcKind::Gunner),
        (Level::PirateCoop, NpcKind::Pirate), (Level::TrainCoop, NpcKind::Outlaw), (Level::TrainCoop, NpcKind::Bandit),
    ] {
        let mut w = World::new(Config { level, players: 2, smooth: true, ..Config::default() }, 80);
        w.clear_blocks();
        let from = w.players[0].pos;
        let at = w.squares().filter(|(p, s)| s.tile == Tile::Empty && !s.is_outside && s.terrain == Terrain::Land && p.distance(from) == 6).map(|(p, _)| p).next().unwrap();
        w.add_enemy(kind, at, Dir::Left, 1, w.now);
        let id = w.npcs[0].id;
        let mut lost = 0;
        for _ in 0..12_000 / TICK_MS {
            let before: i32 = w.players.iter().map(|p| p.health).sum();
            // Only this one.
            w.npcs.retain(|n| n.id == id);
            w.step(&[]);
            lost += (before - w.players.iter().map(|p| p.health).sum::<i32>()).max(0);
            w.players.iter_mut().for_each(|p| (p.health, p.air) = (100, crate::FULL_AIR));
        }
        assert!(lost > 0, "{kind:?} did nothing");
    }
}

#[test]
fn a_dog_made_of_balloons_bursts_beside_somebody() {
    let mut w = carnival(0, 2, 77);
    put(&mut w, 0, Pos::new(6, 8));
    put(&mut w, 1, Pos::new(18, 0));
    w.send_npc(NpcKind::Hound, Pos::new(12, 8), None);
    wait(&mut w, 5_000);
    assert!(w.npcs.is_empty() && w.players[0].health < 100);
}

#[test]
fn a_pie_in_the_face_takes_a_moment() {
    let mut w = carnival(0, 2, 78);
    put(&mut w, 0, Pos::new(6, 8));
    put(&mut w, 1, Pos::new(18, 0));
    w.send_npc(NpcKind::Clown, Pos::new(11, 8), None);
    for _ in 0..10_000 / TICK_MS {
        w.step(&[]);
        if w.players[0].creamed_until > w.now {
            assert!(w.players[0].is_frozen(w.now) && w.players[0].health < 100);
            return;
        }
    }
    panic!("nobody threw anything");
}

/// How the last stage of a level goes for bots that get there unharmed, for whoever wants to change that.
#[test]
#[ignore]
fn finale() {
    let kind = watched().next().unwrap();
    std::thread::scope(|s| {
        for players in [2, 4, 8] {
            s.spawn(move || {
                let round = |seed: u64| {
                    let bots = (1..players).fold(Bots::default(), |b, i| b.with(i, Skill::Hard));
                    let mut w = World::new(Config { level: kind, players, smooth: true, bots, ..Config::default() }, seed);
                    for p in &mut w.players {
                        (p.max_bombs, p.power, p.speed_ups) = (3, 5, 2);
                    }
                    w.skip_to_stage(2);
                    let mut brains: Vec<Brain> = (0..players).map(|i| Brain::bot(seed * 100 + i as u64, Skill::Hard)).collect();
                    let (mut deaths, mut alive) = (0, players);
                    while !w.is_over() && w.now < 500_000 {
                        let inputs: Vec<PlayerInput> = brains.iter_mut().enumerate().map(|(i, b)| b.play(&w, i)).collect();
                        w.step(&inputs);
                        let left = w.players.iter().filter(|p| p.is_alive() && !p.is_boss()).count();
                        deaths += alive.saturating_sub(left);
                        alive = left;
                    }
                    let is_won = w.coop.as_ref().unwrap().outcome.is_some_and(|o| o.is_won);
                    format!("{}{}s {deaths}+", if is_won { "won " } else { "LOST " }, w.now / 1000)
                };
                println!("{kind:?} {players}: {}", (0..10).map(round).collect::<Vec<_>>().join(", "));
            });
        }
    });
}
