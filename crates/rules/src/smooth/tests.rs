//! One test for every decision in docs/smooth-movement.md that can be tested, and random rounds.

use super::*;
use crate::{Config, Item, Level, Player, Rng, world::Bomb};

/// A board without blocks, with everybody out of the way in the top row.
fn arena(players: usize) -> World {
    let config = Config { level: Level::Forest, players, width: 21, height: 11, veteran: false, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() };
    let mut w = World::new(config, 1);
    for x in 0..w.width {
        for y in 0..w.height {
            let sq = w.square_mut(Pos::new(x, y));
            if sq.tile == Tile::Block {
                sq.tile = Tile::Empty;
            }
        }
    }
    for i in 0..players {
        w.players[i].pos = Pos::new(20 - 2 * i as i32, 10);
    }
    w
}

fn put(w: &mut World, i: usize, x: i32, y: i32, dx: i32, dy: i32) {
    (w.players[i].pos, w.players[i].offset) = (Pos::new(x, y), Offset { x: dx, y: dy });
}

fn give(w: &mut World, i: usize, kind: ItemKind) {
    w.players[i].item = Item::new(kind, w.now);
}

fn hold(dirs: &[Dir]) -> PlayerInput {
    let mut input = PlayerInput::default();
    dirs.iter().for_each(|d| input.held[*d as usize] = true);
    input
}

/// Only the first player does anything.
fn run(w: &mut World, input: PlayerInput, steps: i32) {
    (0..steps).for_each(|_| w.step(&[input]));
}

fn wait(w: &mut World, steps: i32) {
    run(w, PlayerInput::default(), steps);
}

fn at(p: &Player) -> (i32, i32) {
    let s = spot(p.pos, p.offset);
    (s.x, s.y)
}

fn bomb(w: &mut World, x: i32, y: i32, owner: usize) -> u32 {
    w.add_bomb(Pos::new(x, y), owner);
    w.bombs.last().unwrap().id
}

fn find(w: &World, id: u32) -> &Bomb {
    w.bombs.iter().find(|b| b.id == id).expect("not exploded")
}

const USE: PlayerInput =
    PlayerInput { tapped: None, held: [false; 4], stick_x: 0, stick_y: 0, face: None, bomb: false, use_item: true, use_held: false, quits: false };

/// Steps to cross a tile without rollerskates.
const CROSS: i32 = 40;

// --- Walking -------------------------------------------------------------------------------------

#[test]
fn as_fast_as_in_steps() {
    for speed_ups in [0, 1, 4, 8, 15] {
        let far = [true, false].map(|smooth| {
            let mut w = arena(2);
            w.set_smooth(smooth);
            put(&mut w, 0, 0, 0, 0, 0);
            w.players[0].speed_ups = speed_ups;
            // The time for ten tiles.
            run(&mut w, hold(&[Dir::Right]), (step_delay(speed_ups) * 10 / TICK_MS) as i32);
            at(&w.players[0]).0
        });
        // In steps it only moves on every fifth millisecond, so fast players lose a little.
        assert!((far[0] - 10 * TILE).abs() < TILE / 4 && far[1] <= 10 * TILE && far[1] >= 8 * TILE, "{speed_ups}: {far:?}");
    }
}

#[test]
fn stops_anywhere() {
    let mut w = arena(2);
    put(&mut w, 0, 0, 0, 0, 0);
    run(&mut w, hold(&[Dir::Right]), 10);
    wait(&mut w, 50);
    assert_eq!(at(&w.players[0]), (TILE / 4, 0));
}

#[test]
fn walls_stop_the_body() {
    let mut w = arena(2);
    put(&mut w, 0, 1, 0, 0, 0);
    for dir in [Dir::Up, Dir::Down] {
        run(&mut w, hold(&[dir]), 30);
        let y = if dir == Dir::Up { ROOM } else { -ROOM };
        assert_eq!((at(&w.players[0]), w.players[0].facing), ((TILE, y), dir));
    }
    w.square_mut(Pos::new(3, 0)).tile = Tile::Block;
    run(&mut w, hold(&[Dir::Right]), 100);
    assert_eq!(at(&w.players[0]), (2 * TILE + ROOM, -ROOM));
}

#[test]
fn corners_are_rounded() {
    // Above (1, 0) is a barrier, above (0, 0) and (2, 0) the way is free.
    for (x, dx, column) in [(0, 3000, Some(0)), (1, -3000, Some(0)), (1, 3000, Some(2)), (2, -4000, Some(2)), (1, 1000, None), (1, 0, None)] {
        let mut w = arena(2);
        put(&mut w, 0, x, 0, dx, 0);
        run(&mut w, hold(&[Dir::Up]), 2 * CROSS);
        let (px, py) = at(&w.players[0]);
        match column {
            Some(c) => assert!((px - c * TILE).abs() == ROOM && py > TILE, "from {x} {dx}: {px} {py}"),
            None => assert_eq!((px, py), (TILE + dx, ROOM)),
        }
        assert_eq!(w.players[0].facing, Dir::Up);
    }
}

#[test]
fn two_directions_turn_at_the_first_opening() {
    let mut w = arena(2);
    put(&mut w, 0, 1, 0, 0, 0);
    w.square_mut(Pos::new(2, 1)).tile = Tile::Block;
    w.players[0].heading = Dir::Right;
    run(&mut w, hold(&[Dir::Right, Dir::Up]), 3 * CROSS + 20);
    let (x, y) = at(&w.players[0]);
    assert!((x - 4 * TILE).abs() <= ROOM && y > TILE / 2, "{x} {y}");
}

#[test]
fn sticks_have_a_speed_and_forgive_a_shaky_thumb() {
    let mut w = arena(2);
    put(&mut w, 0, 2, 0, 0, 0);
    run(&mut w, PlayerInput { stick_x: 100, stick_y: 45, ..default() }, 6 * CROSS);
    let (x, y) = at(&w.players[0]);
    assert!(y == ROOM && x > 7 * TILE + TILE / 2, "{x} {y}");
    // Half pushed: 200 + 250 ms per tile, as in steps.
    put(&mut w, 0, 2, 0, 0, 0);
    run(&mut w, PlayerInput { stick_x: 50, ..default() }, 90);
    assert!((at(&w.players[0]).0 - 3 * TILE).abs() < 100);
}

fn default<T: Default>() -> T {
    T::default()
}

#[test]
fn the_last_of_two_opposite_directions_counts() {
    let mut w = arena(2);
    for (tapped, x) in [(Dir::Right, 4 * TILE + 250), (Dir::Left, 4 * TILE - 250)] {
        put(&mut w, 0, 4, 0, 0, 0);
        w.step(&[PlayerInput { tapped: Some(tapped), ..hold(&[Dir::Left, Dir::Right]) }]);
        assert_eq!(at(&w.players[0]).0, x);
    }
}

/// Takes away everything that could be in the way.
fn field() -> World {
    let mut w = arena(2);
    let all: Vec<Pos> = w.squares().map(|(p, _)| p).collect();
    all.into_iter().for_each(|p| w.square_mut(p).tile = Tile::Empty);
    w
}

#[test]
fn open_ground_can_be_crossed_in_any_direction() {
    for (x, y) in [(100, 100), (100, 50), (30, 95), (-60, 80), (-100, -7), (0, -100), (71, -71)] {
        let mut w = field();
        put(&mut w, 0, 10, 5, 0, 0);
        run(&mut w, PlayerInput { stick_x: x, stick_y: y, ..default() }, 3 * CROSS);
        let (px, py) = at(&w.players[0]);
        let gone = ((px - 10 * TILE) as f64, (py - 5 * TILE) as f64);
        // As fast as straight on, and exactly where the stick points.
        assert!((gone.0.hypot(gone.1) - 3.0 * TILE as f64).abs() < 0.02 * TILE as f64, "{x} {y}: {gone:?}");
        let off = gone.1.atan2(gone.0) - (y as f64).atan2(x as f64);
        assert!(off.abs() < 0.01, "{x} {y}: {off}");
    }
    // Two keys are a diagonal, and the eyes stay where they were.
    let mut w = field();
    put(&mut w, 0, 10, 5, 0, 0);
    run(&mut w, hold(&[Dir::Left]), 1);
    run(&mut w, hold(&[Dir::Left, Dir::Down]), 2 * CROSS);
    let (px, py) = at(&w.players[0]);
    assert!((px + 250 - 10 * TILE - (py - 5 * TILE)).abs() <= 250 + 2 && py < 4 * TILE, "{px} {py}");
    assert_eq!(w.players[0].facing, Dir::Left);
}

#[test]
fn the_body_goes_around_a_lone_barrier() {
    let mut w = field();
    w.square_mut(Pos::new(10, 5)).tile = Tile::Barrier;
    for (x, y) in [(100, 100), (100, 60), (60, 100), (100, 0), (100, 20)] {
        put(&mut w, 0, 8, 4, 0, 0);
        for _ in 0..4 * CROSS {
            run(&mut w, PlayerInput { stick_x: x, stick_y: y, ..default() }, 1);
            consistent(&w, "around a barrier");
        }
        let (px, py) = at(&w.players[0]);
        assert!(px > 11 * TILE || py > 6 * TILE, "{x} {y}: {px} {py}");
    }
}

#[test]
fn nobody_gets_slow_along_a_wall() {
    // Above is the edge of the board.
    for (stick, tiles) in [((100, 100), 4.0), ((71, 71), 4.0), ((60, 100), 4.0), ((10, 100), 0.8), ((0, 100), 0.0)] {
        let mut w = arena(2);
        put(&mut w, 0, 2, 10, 0, ROOM);
        run(&mut w, PlayerInput { stick_x: stick.0, stick_y: stick.1, ..default() }, 4 * CROSS);
        let gone = (at(&w.players[0]).0 - 2 * TILE) as f64 / TILE as f64;
        assert!((gone - tiles).abs() < 0.05, "{stick:?}: {gone}");
    }
}

#[test]
fn a_diagonal_leads_through_the_lanes_as_fast_as_straight_ones() {
    let mut w = arena(2);
    put(&mut w, 0, 0, 0, 0, 0);
    run(&mut w, hold(&[Dir::Right, Dir::Up]), 12 * CROSS);
    let (x, y) = at(&w.players[0]);
    // Cutting the corners makes up for a little.
    assert!(x + y >= 12 * TILE && x + y < 14 * TILE && x >= 5 * TILE && y >= 5 * TILE, "{x} {y}");
}

#[test]
fn steps_sound_once_per_tile() {
    let mut w = arena(2);
    put(&mut w, 0, 0, 0, 0, 0);
    let mut heard = 0;
    for _ in 0..5 * CROSS {
        w.step(&[hold(&[Dir::Right])]);
        heard += w.events.len();
    }
    assert!((5..=6).contains(&heard), "{heard}");
}

// --- Standing on two tiles -----------------------------------------------------------------------

#[test]
fn fire_hurts_only_whoever_has_their_middle_in_it() {
    for (x, dx, hurt) in [(1, 4900, false), (2, -4900, true)] {
        let mut w = arena(2);
        put(&mut w, 0, x, 0, dx, 0);
        bomb(&mut w, 4, 0, 1); // reaches (2, 0)
        w.bombs[0].explodes_at = Some(0);
        wait(&mut w, 100);
        assert_eq!(w.players[0].health < 100, hurt, "at {x} {dx}");
    }
}

#[test]
fn items_go_to_whoever_gets_their_middle_there() {
    let mut w = arena(2);
    put(&mut w, 0, 0, 0, 0, 0);
    w.place_item(Pos::new(1, 0), ItemKind::Bomb);
    run(&mut w, hold(&[Dir::Right]), 20);
    assert_eq!((w.players[0].max_bombs, w.players[0].offset.x), (1, HALF));
    run(&mut w, hold(&[Dir::Right]), 1);
    assert_eq!(w.players[0].max_bombs, 2);
}

#[test]
fn players_touch_within_half_a_tile() {
    for (dx, touch) in [(5100, false), (4900, true)] {
        // On different tiles, both times.
        let mut w = arena(2);
        put(&mut w, 0, 4, 0, 2600, 0);
        put(&mut w, 1, 5, 0, 2600 + dx - TILE, 0);
        w.players[0].has_angel = true;
        w.players[0].infect(0);
        w.players[0].max_bombs = 0;
        give(&mut w, 0, ItemKind::Popsicle);
        wait(&mut w, 1);
        let p = &w.players[1];
        assert_eq!((p.health < 100, p.is_sick(), p.iced), (touch, touch, touch));
    }
}

#[test]
fn the_frozen_stay_where_they_are() {
    let mut w = arena(2);
    put(&mut w, 0, 4, 0, 3000, 0);
    (w.players[0].iced, w.players[0].frozen_until) = (true, 1000);
    run(&mut w, hold(&[Dir::Right]), 100);
    assert_eq!(at(&w.players[0]).0, 43_000);
}

// --- Bombs ---------------------------------------------------------------------------------------

#[test]
fn bombs_go_under_the_middle_and_let_go_of_their_owner() {
    for (back, dx) in [(Dir::Left, 3000), (Dir::Right, -3000)] {
        let mut w = arena(2);
        put(&mut w, 0, 4, 0, dx, 0);
        w.step(&[PlayerInput { bomb: true, ..default() }]);
        assert_eq!(w.bombs[0].pos, Pos::new(4, 0));
        run(&mut w, hold(&[back]), CROSS);
        let x = at(&w.players[0]).0;
        assert_eq!(x, 4 * TILE + dx - dx.signum() * TILE);
        // There is no way back, but nothing pushes them away either.
        run(&mut w, hold(&[back.opposite()]), CROSS);
        assert_eq!(at(&w.players[0]).0, x);
    }
}

#[test]
fn line_bombs_start_under_the_middle_and_stop_at_players() {
    let mut w = arena(2);
    put(&mut w, 0, 2, 0, 4000, 0);
    put(&mut w, 1, 6, 0, -4000, 0); // partly on (5, 0)
    give(&mut w, 0, ItemKind::LineBomb);
    (w.players[0].max_bombs, w.players[0].facing) = (9, Dir::Right);
    w.step(&[PlayerInput { bomb: true, ..default() }]);
    assert_eq!(w.bombs.iter().map(|b| b.pos.x).collect::<Vec<_>>(), [2, 3, 4, 5]);
    // The other one can still get off the last bomb.
    w.step(&[default(), hold(&[Dir::Right])]);
    assert_eq!(at(&w.players[1]).0, 6 * TILE - 3750);
}

#[test]
fn kicked_bombs_roll_until_something_is_in_the_way() {
    for obstacle in 0..4 {
        let mut w = arena(2);
        put(&mut w, 0, 0, 0, 0, 0);
        w.players[0].kick = 1;
        w.players[0].offset.x = ROOM;
        let id = bomb(&mut w, 1, 0, 1);
        match obstacle {
            0 => w.square_mut(Pos::new(6, 0)).tile = Tile::Block,
            1 => w.place_item(Pos::new(6, 0), ItemKind::Pizza),
            2 => _ = bomb(&mut w, 6, 0, 1),
            _ => put(&mut w, 1, 6, 0, -4900, 0),
        }
        wait(&mut w, 1);
        w.step(&[hold(&[Dir::Right])]);
        let mut both = false;
        for _ in 0..250 {
            wait(&mut w, 1);
            let b = find(&w, id);
            let held = w.squares().filter(|(_, s)| s.bomb == Some(id)).count();
            assert_eq!(held, if b.offset.is_centred() { 1 } else if b.offset.x > 0 { 2 } else { 1 });
            both |= held == 2;
        }
        let b = find(&w, id);
        assert!(both && b.pos == Pos::new(5, 0) && b.offset.is_centred() && b.kicked.is_none(), "{obstacle}: {b:?}");
    }
}

#[test]
fn nobody_walks_into_a_rolling_bomb() {
    let mut w = arena(2);
    put(&mut w, 0, 0, 0, ROOM, 0);
    put(&mut w, 1, 9, 0, 0, 0);
    w.players[0].kick = 1;
    let id = bomb(&mut w, 1, 0, 0);
    w.step(&[hold(&[Dir::Right])]);
    for _ in 0..200 {
        w.step(&[default(), hold(&[Dir::Left])]);
        let (b, p) = (find(&w, id), &w.players[1]);
        assert!(b.pos != p.pos);
        assert!(at(p).0 - spot(b.pos, b.offset).x > HALF, "{b:?} {:?}", at(p));
    }
}

#[test]
fn a_bomb_between_two_tiles_can_only_be_sent_back() {
    let mut w = arena(2);
    put(&mut w, 1, 0, 0, 0, 0);
    let id = bomb(&mut w, 4, 0, 0);
    w.kick_smoothly(Pos::new(4, 0), Dir::Right, 1);
    wait(&mut w, 10);
    assert!(find(&w, id).offset.x > 0);
    for dir in [Dir::Up, Dir::Down] {
        w.kick_smoothly(Pos::new(4, 0), dir, 1);
        assert_eq!(find(&w, id).kicked, Some(Dir::Right));
    }
    // By somebody at the tile ahead of it.
    w.kick_smoothly(Pos::new(5, 0), Dir::Left, 1);
    assert_eq!(find(&w, id).kicked, Some(Dir::Left));
    assert!(w.is_walkable(Pos::new(5, 0)) && w.has_bomb(Pos::new(4, 0)));
    wait(&mut w, 250);
    assert_eq!(find(&w, id).pos, Pos::new(1, 0));
}

#[test]
fn a_rolling_bomb_explodes_where_its_middle_is_and_leaves_nothing_behind() {
    let mut w = arena(2);
    let id = bomb(&mut w, 4, 0, 0);
    w.kick_smoothly(Pos::new(4, 0), Dir::Right, 1);
    wait(&mut w, 10);
    assert!(w.has_bomb(Pos::new(4, 0)) && w.has_bomb(Pos::new(5, 0)));
    w.bombs[0].explodes_at = Some(0);
    wait(&mut w, 1);
    assert_eq!(w.explosions[0].pos, Pos::new(4, 0));
    assert!(w.squares().all(|(_, s)| s.bomb != Some(id)));
}

// --- Items ---------------------------------------------------------------------------------------

#[test]
fn the_hammer_pushes_people_off_but_never_buries_them() {
    let mut w = arena(2);
    put(&mut w, 0, 4, 0, 0, 0);
    w.players[0].facing = Dir::Right;
    give(&mut w, 0, ItemKind::Hammer);
    put(&mut w, 1, 5, 0, 4000, 0);
    run(&mut w, USE, 1);
    assert_eq!(w.square(Pos::new(5, 0)).unwrap().tile, Tile::Empty);
    put(&mut w, 1, 6, 0, -4000, 0);
    run(&mut w, USE, 1);
    assert_eq!(w.square(Pos::new(5, 0)).unwrap().tile, Tile::Hammered);
    // Whatever they try.
    (0..20).for_each(|_| w.step(&[default(), hold(&[Dir::Left])]));
    assert_eq!(at(&w.players[1]).0, 6 * TILE - ROOM);
}

#[test]
fn the_auto_hammer_builds_behind_without_pushing_its_owner() {
    let mut w = arena(2);
    put(&mut w, 0, 0, 0, 0, 0);
    give(&mut w, 0, ItemKind::AutoHammer);
    let input = PlayerInput { use_held: true, ..hold(&[Dir::Right]) };
    let mut last = 0;
    for _ in 0..3 * CROSS {
        w.step(&[input]);
        let x = at(&w.players[0]).0;
        assert_eq!(x - last, 250);
        last = x;
    }
    let tiles: Vec<Tile> = (0..4).map(|x| w.square(Pos::new(x, 0)).unwrap().tile).collect();
    assert_eq!(tiles, [Tile::Hammered, Tile::Hammered, Tile::Hammered, Tile::Empty]);
}

#[test]
fn beams_start_on_the_next_tile_and_pull_the_shooter_to_the_middle() {
    let mut w = arena(2);
    put(&mut w, 0, 4, 0, 4000, 0);
    w.players[0].facing = Dir::Up;
    give(&mut w, 0, ItemKind::Laser);
    wait(&mut w, 50);
    run(&mut w, USE, 1);
    assert!(w.explosions.iter().all(|e| e.pos.x == 4 && e.pos.y > 0) && !w.explosions.is_empty());
    run(&mut w, hold(&[Dir::Right]), 20);
    assert_eq!(at(&w.players[0]), (4 * TILE, 0));
    assert_eq!(w.players[0].health, 100);
}

#[test]
fn the_teleporter_leads_to_the_middle_of_a_tile() {
    let mut w = arena(2);
    put(&mut w, 0, 4, 0, 4000, 0);
    give(&mut w, 0, ItemKind::Teleporter);
    run(&mut w, USE, 1);
    let p = &w.players[0];
    assert!(p.pos == p.spawn && p.offset.is_centred() && p.trail.is_none());
}

#[test]
fn portals_swap_exact_places() {
    let mut w = arena(2);
    put(&mut w, 0, 4, 0, 4000, 0);
    put(&mut w, 1, 6, 4, 0, -3000);
    w.swap_places(0);
    assert_eq!([at(&w.players[0]), at(&w.players[1])], [(6 * TILE, 4 * TILE - 3000), (4 * TILE + 4000, 0)]);
}

#[test]
fn a_portal_cannot_make_anybody_slide_into_a_barrier() {
    let mut w = arena(2);
    put(&mut w, 0, 6, 4, 0, -3000);
    w.slip(0, Dir::Right);
    for _ in 0..200 {
        wait(&mut w, 1);
        consistent(&w, "sliding");
    }
    assert!(at(&w.players[0]).0 > 10 * TILE && w.players[0].pos.y == 4);
}

#[test]
fn bananas_wait_for_a_middle_and_slide_to_the_next_obstacle() {
    let mut w = arena(2);
    put(&mut w, 0, 2, 0, 0, 0);
    give(&mut w, 0, ItemKind::Banana);
    run(&mut w, USE, 1);
    wait(&mut w, 20);
    assert!(w.players[0].slipping.is_none(), "not on one's own at once");
    w.square_mut(Pos::new(2, 0)).banana_peel = false;
    w.square_mut(Pos::new(3, 0)).banana_peel = true;
    w.square_mut(Pos::new(8, 0)).tile = Tile::Block;
    run(&mut w, hold(&[Dir::Right]), 20);
    assert!(w.players[0].slipping.is_none());
    run(&mut w, hold(&[Dir::Right]), 1);
    assert_eq!(w.players[0].slipping, Some(Dir::Right));
    run(&mut w, hold(&[Dir::Left]), 6 * CROSS);
    assert_eq!(at(&w.players[0]).0, 7 * TILE + ROOM);
}

// --- Rockets -------------------------------------------------------------------------------------

#[test]
fn rockets_follow_the_lanes_and_hit_on_touch() {
    let mut w = arena(2);
    put(&mut w, 0, 0, 0, 1500, 1800);
    put(&mut w, 1, 6, 4, 0, 3000);
    w.launch_rocket(0);
    let mut last = at(&w.players[0]);
    while let Some(r) = w.rockets.first() {
        let (o, s) = (r.offset, spot(r.pos, r.offset));
        assert!(o.x == 0 || o.y == 0 || r.pos == Pos::new(0, 0));
        assert!((s.x - last.0).abs() + (s.y - last.1).abs() <= 2 * 250, "jumped");
        last = (s.x, s.y);
        wait(&mut w, 1);
        assert!(w.now < 10_000);
    }
    assert_eq!((w.players[0].health, w.players[1].health < 100), (100, true));
}

#[test]
fn rockets_leave_the_bomb_they_were_fired_from_alone() {
    let mut w = arena(2);
    put(&mut w, 0, 4, 0, 0, 0);
    put(&mut w, 1, 20, 0, 0, 0);
    let id = bomb(&mut w, 4, 0, 0);
    w.launch_rocket(0);
    wait(&mut w, 200);
    assert_eq!(w.rockets.len(), 1);
    find(&w, id);
}

#[test]
fn rockets_blow_up_on_what_their_nose_runs_into() {
    let mut w = arena(2);
    put(&mut w, 0, 0, 0, 0, 0);
    put(&mut w, 1, 6, 0, 0, 0);
    let id = bomb(&mut w, 3, 0, 0);
    w.launch_rocket(0);
    let mut last = 0;
    while let Some(r) = w.rockets.first() {
        last = spot(r.pos, r.offset).x;
        wait(&mut w, 1);
        assert!(w.now < 3_000);
    }
    assert!((22_000 - 300..=22_000).contains(&last), "{last}");
    assert!(w.bombs.iter().all(|b| b.id != id));
}

/// Pressed against the block it goes into.
#[test]
fn rockets_only_break_the_block_they_hit() {
    for smooth in [true, false] {
        let mut w = arena(2);
        w.set_smooth(smooth);
        put(&mut w, 0, 0, 0, 0, 0);
        put(&mut w, 1, 6, 0, 0, 0);
        let block = Pos::new(1, 0);
        w.square_mut(block).tile = Tile::Block;
        // Somebody else leans against its other side.
        put(&mut w, 1, 2, 0, if smooth { -4000 } else { 0 }, 0);
        w.square_mut(Pos::new(0, 1)).tile = Tile::Barrier;
        w.launch_rocket(0);
        while !w.rockets.is_empty() {
            wait(&mut w, 1);
            assert!(w.now < 5_000);
        }
        assert_eq!(w.square(block).unwrap().tile, Tile::Empty);
        assert!(w.explosions.is_empty() && !w.has_fire(block));
        assert_eq!([0, 1].map(|i| w.players[i].health), [100, 100]);
    }
}

// --- Flames against blocks -----------------------------------------------------------------------

/// A block in the middle of a flame ends it there, and survives.
#[test]
fn a_new_block_stops_the_flames() {
    let mut w = arena(2);
    put(&mut w, 0, 4, 2, 0, 0);
    w.players[1].power = 8;
    let far = Pos::new(9, 0);
    w.square_mut(far).tile = Tile::Block;
    bomb(&mut w, 2, 0, 1);
    while w.explosions.is_empty() {
        wait(&mut w, 1);
    }
    let burning = |w: &World| (0..12).filter(|x| w.has_fire(Pos::new(*x, 0))).collect::<Vec<_>>();
    assert_eq!(burning(&w), (0..=9).collect::<Vec<_>>());
    wait(&mut w, 2);
    w.hammer(Pos::new(6, 0));
    assert_eq!(burning(&w), (0..=5).collect::<Vec<_>>());
    // On the other side, and up from the bomb, it goes on.
    assert!(w.has_fire(Pos::new(2, 5)));
    wait(&mut w, 200);
    assert!(w.explosions.is_empty());
    assert_eq!(w.square(Pos::new(6, 0)).unwrap().tile, Tile::Hammered);
    assert_eq!(w.square(far).unwrap().tile, Tile::Empty, "this one was already burning");
}

/// However many bombs there are in line, and whichever is older: only flames that can be seen set them off.
#[test]
fn only_flames_set_off_other_bombs() {
    for smooth in [true, false] {
        for level in Level::ALL {
            for power in 1..=9 {
                for is_older in [true, false] {
                    let mut w = arena(2);
                    (w.smooth, w.level) = (smooth, level);
                    put(&mut w, 0, 4, 2, 0, 0);
                    w.players[1].power = power;
                    // The first tile without a flame, and the last one with one.
                    let (spared, hit) = (Pos::new(2 + power, 0), Pos::new(2, power - 1));
                    let others: Vec<Pos> = [spared, hit].into_iter().filter(|p| w.square(*p).is_some() && *p != Pos::new(2, 0)).collect();
                    if is_older {
                        others.iter().for_each(|p| w.add_bomb(*p, 1));
                    }
                    w.add_bomb(Pos::new(2, 0), 1);
                    if !is_older {
                        others.iter().for_each(|p| w.add_bomb(*p, 1));
                    }
                    let now = w.now;
                    for b in &mut w.bombs {
                        b.explodes_at = Some(now + if b.pos == Pos::new(2, 0) { 100 } else { 60_000 });
                    }
                    wait(&mut w, 150);
                    let note = format!("{level:?}, smooth {smooth}, power {power}, older {is_older}");
                    assert!(!w.has_bomb(Pos::new(2, 0)), "{note}");
                    for p in others {
                        assert_eq!(w.has_bomb(p), p == spared, "{note}: {p:?}");
                    }
                }
            }
        }
    }
}

/// Where the bomb was there is nothing to stop.
#[test]
fn a_new_block_on_the_bomb_burns_up() {
    let mut w = arena(2);
    put(&mut w, 0, 4, 2, 0, 0);
    bomb(&mut w, 2, 0, 1);
    while w.explosions.is_empty() {
        wait(&mut w, 1);
    }
    wait(&mut w, 2);
    w.hammer(Pos::new(2, 0));
    wait(&mut w, 200);
    assert_eq!(w.square(Pos::new(2, 0)).unwrap().tile, Tile::Empty);
}

// --- The big ones --------------------------------------------------------------------------------

#[test]
fn the_angel_strikes_whoever_has_their_middle_in_the_strip() {
    let mut w = arena(4);
    put(&mut w, 1, 10, 4, 3000, 0);
    put(&mut w, 2, 12, 2, 4900, 0);
    put(&mut w, 3, 13, 2, -4900, 0);
    // The angel goes for a random enemy, so choose for it.
    w.summon_angel(0);
    w.angel.as_mut().unwrap().target = Pos::new(10, 4);
    let id = bomb(&mut w, 8, 0, 0);
    w.bombs[0].explodes_at = None;
    w.kick_smoothly(Pos::new(8, 0), Dir::Left, 1);
    w.bombs[0].kicked = None; // stays put
    while !w.angel.as_ref().is_some_and(|a| a.phase == crate::AngelPhase::Fired) {
        wait(&mut w, 1);
        assert!(w.now < 20_000);
    }
    // Barriers are gone, and the way through them is free.
    assert!((8..=12).all(|x| (0..11).all(|y| w.square(Pos::new(x, y)).unwrap().tile == Tile::Empty)));
    assert_eq!(w.square(Pos::new(13, 1)).unwrap().tile, Tile::Barrier);
    wait(&mut w, 200);
    assert!(w.bombs.iter().all(|b| b.id != id), "the bomb caught fire");
    let healthy: Vec<bool> = w.players.iter().map(|p| p.health == 100).collect();
    assert_eq!(healthy, [true, false, false, true]);
}

#[test]
fn an_earthquake_puts_everything_in_the_middle_of_a_tile() {
    let mut w = arena(4);
    put(&mut w, 0, 4, 0, 3000, 0);
    let id = bomb(&mut w, 8, 0, 0);
    w.bombs[0].explodes_at = None;
    w.kick_smoothly(Pos::new(8, 0), Dir::Right, 1);
    w.launch_rocket(0);
    w.start_quake();
    assert!(w.rockets.is_empty());
    let mut rolling = false;
    while !w.quake.as_ref().unwrap().shuffled {
        rolling |= !find(&w, id).offset.is_centred();
        // Walking on is possible all the while.
        w.step(&[hold(&[if w.now % 400 < 200 { Dir::Left } else { Dir::Right }])]);
    }
    assert!(rolling);
    consistent(&w, "after the quake");
    // Everybody can only have moved by the one step that came after it.
    for p in &w.players {
        assert!(p.offset.x.abs() + p.offset.y.abs() <= 250, "{p:?}");
        assert_eq!(w.square(p.pos).unwrap().tile, Tile::Empty);
    }
}

// --- Random rounds -------------------------------------------------------------------------------

/// What must be true at any moment.
fn consistent(w: &World, note: &str) {
    let lane = |pos: Pos, o: Offset| {
        assert!((o.x == 0 || o.y == 0) && o.x.abs() <= HALF && o.y.abs() <= HALF, "{note}: {pos:?} {o:?}");
        if let Some(d) = Dir::ALL.into_iter().find(|d| o.along(*d) > 0) {
            let next = w.square(pos + d).unwrap_or_else(|| panic!("{note}: hangs over the edge at {pos:?}"));
            assert_ne!(next.tile, Tile::Barrier, "{note}: in a barrier at {pos:?}");
        }
    };
    for p in &w.players {
        let o = p.offset;
        assert!(o.x.abs() <= HALF && o.y.abs() <= HALF, "{note}: {p:?}");
        let sides: Vec<Dir> = Dir::ALL.into_iter().filter(|d| o.along(*d) > ROOM).collect();
        let corner = sides.iter().fold(p.pos, |at, d| at + *d);
        for at in sides.iter().map(|d| p.pos + *d).chain([corner]) {
            assert!(w.square(at).is_some_and(|s| s.tile != Tile::Barrier), "{note}: in a barrier or over the edge at {at:?}: {p:?}");
        }
        assert_eq!(w.square(p.pos).unwrap().tile, Tile::Empty, "{note}: buried at {:?}", p.pos);
    }
    for b in &w.bombs {
        lane(b.pos, b.offset);
        assert_eq!(w.square(b.pos).unwrap().bomb, Some(b.id), "{note}: {b:?} is not on the board");
    }
    for r in w.rockets.iter().filter(|r| r.launched_from != Some(r.pos)) {
        lane(r.pos, r.offset);
    }
    if let Some(wolf) = &w.wolf {
        lane(wolf.pos, wolf.offset);
        assert!(!w.has_wolf(wolf.pos) || w.square(wolf.pos).unwrap().tile == Tile::Empty, "{note}: the werewolf is buried");
    }
    for (pos, s) in w.squares() {
        let flames = w.explosions.iter().filter(|e| e.pos == pos).count();
        assert_eq!(s.fires as usize, flames, "{note}: fire at {pos:?}");
    }
    for (pos, s) in w.squares() {
        let Some(id) = s.bomb else { continue };
        let b = w.bombs.iter().find(|b| b.id == id).unwrap_or_else(|| panic!("{note}: no bomb at {pos:?}"));
        let ahead = b.kicked.is_some_and(|d| b.pos + d == pos) && !b.offset.is_centred();
        assert!(b.pos == pos || ahead, "{note}: {b:?} also at {pos:?}");
    }
}

/// Mashes buttons and scatters items. `switch` changes the way of moving every now and then.
fn play(seed: u64, switch: bool) -> (u64, [bool; ItemKind::ALL.len()], i32) {
    let mut chance = Rng::new(!seed);
    let players = 2 + (seed % 7) as usize;
    let (width, height) = [(21, 11), (13, 9), (31, 15)][(seed % 3) as usize];
    let level = Level::ALL[(seed % 8) as usize];
    let mut w = World::new(Config { level, players, width, height, veteran: seed % 2 == 0, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() }, seed);
    let mut inputs = vec![PlayerInput::default(); players];
    let mut used = [false; ItemKind::ALL.len()];
    let mut quakes = 0;
    for step in 0..12_000 {
        for input in &mut inputs {
            input.tapped = None;
            if chance.below(60) == 0 {
                *input = PlayerInput { use_held: chance.below(2) == 0, ..default() };
                if chance.below(4) == 0 {
                    let mut any = || (chance.below(201) as i32 - 100) as i8;
                    (input.stick_x, input.stick_y) = (any(), any());
                }
                for _ in 0..chance.below(3) {
                    let dir = Dir::ALL[chance.below(4) as usize];
                    input.held[dir as usize] = true;
                    input.tapped = Some(dir);
                }
            }
            input.bomb = chance.below(100) == 0;
            input.use_item = chance.below(60) == 0;
            input.face = (chance.below(300) == 0).then(|| Dir::ALL[chance.below(4) as usize]);
        }
        if step % 25 == 0 {
            let pos = Pos::new(chance.below(width as u32) as i32, chance.below(height as u32) as i32);
            let kind = 1 + chance.below(25) as usize;
            w.place_item(pos, ItemKind::ALL[kind]);
        }
        // Somebody becomes a werewolf now and then, and dashes about.
        if seed % 6 == 5 && step % 2500 == 2400 {
            let pos = w.players[step / 2500 % players].pos;
            w.place_item(pos, ItemKind::WerewolfHead);
        }
        if step == 2000 {
            w.close_eyes();
        }
        if step % 1500 == 0 {
            w.players.iter_mut().for_each(|p| p.health = 100);
        }
        if switch && chance.below(500) == 0 {
            w.set_smooth(!w.smooth);
        }
        let (before, quaking) = (w.players.iter().map(|p| p.item.kind).collect::<Vec<_>>(), w.quake.is_some());
        w.step(&inputs);
        w.players.iter().zip(before).filter(|(p, b)| p.item.kind != *b).for_each(|(p, _)| used[p.item.kind as usize] = true);
        quakes += (w.quake.is_some() && !quaking) as i32;
        consistent(&w, &format!("seed {seed} step {step}"));
    }
    (w.checksum(), used, quakes)
}

#[test]
fn random_rounds_never_break_the_rules() {
    let results: Vec<_> = std::thread::scope(|s| {
        let games: Vec<_> = (0..24).map(|seed| s.spawn(move || play(seed, seed % 4 == 3))).collect();
        games.into_iter().map(|g| g.join().expect("a round went wrong")).collect()
    });
    let kept = [1, 2, 3, 4, 5, 6, 11, 13, 16, 18, 19, 20, 21, 22, 25];
    for kind in kept {
        assert!(results.iter().any(|r| r.1[kind]), "nobody found {:?}", ItemKind::ALL[kind]);
    }
    assert!(results.iter().map(|r| r.2).sum::<i32>() > 10, "hardly any earthquakes");
    assert_eq!(play(7, true).0, results[7].0, "the same inputs give the same round");
}

#[test]
fn rockets_hurry_on_straight_stretches_and_slow_down_for_corners() {
    let mut w = arena(2);
    put(&mut w, 0, 0, 0, 0, 0);
    // Far along the bottom, and then up between the barriers.
    put(&mut w, 1, 14, 8, 0, 0);
    give(&mut w, 0, ItemKind::Heatseeker);
    w.launch_rocket(0);
    let (mut fastest, mut turns, mut heading) = (0, 0, None);
    // Only now does it know where to.
    wait(&mut w, 1);
    let mut last = w.rockets[0].pace;
    while let Some(r) = w.rockets.first() {
        assert!((Rocket::SLOWEST..=FASTEST as i32).contains(&r.pace));
        if heading.is_some_and(|h| h != r.heading) {
            turns += 1;
            // It had already slowed down when it got there.
            assert!(last < 1_250 && r.pace <= 1_100, "{last} {}", r.pace);
        }
        (heading, last, fastest) = (Some(r.heading), r.pace, fastest.max(r.pace));
        wait(&mut w, 1);
        assert!(w.now < 60_000);
    }
    // Around one corner, although there are many other ways that are just as short.
    assert!(turns == 1 && fastest > 2_000, "{turns} {fastest}");
    assert!(w.players[1].health < 100);
}

#[test]
fn the_straightest_way_is_as_short_as_any() {
    for seed in 0..30 {
        let config = Config { level: Level::Forest, players: 4, width: 21, height: 11, veteran: false, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() };
        let w = World::new(config, seed);
        let cost = |path: &[Pos]| path[1..].iter().map(|p| if w.square(*p).unwrap().tile == Tile::Empty { 1 } else { 15 }).sum::<i32>();
        let turns = |path: &[Pos]| path.windows(3).filter(|t| (t[1].x - t[0].x, t[1].y - t[0].y) != (t[2].x - t[1].x, t[2].y - t[1].y)).count();
        for (from, to) in [(0, 1), (1, 2), (2, 3), (3, 0)].map(|(a, b)| (w.players[a].pos, w.players[b].pos)) {
            let (usual, straight) = (path::find(&w, from, to), path::straightest(&w, from, to, None));
            assert!(straight[0] == from && straight.last() == Some(&to) && straight.windows(2).all(|t| t[0].distance(t[1]) == 1));
            assert_eq!(cost(&usual), cost(&straight));
            assert!(turns(&straight) <= turns(&usual), "{seed}");
        }
    }
}

/// Whoever is sick drops bombs all the time, but still has another button.
#[test]
fn sick_players_can_use_items() {
    let mut w = arena(2);
    put(&mut w, 0, 4, 0, 4000, 0);
    give(&mut w, 0, ItemKind::Teleporter);
    w.players[0].sick_since = Some(w.now);
    run(&mut w, USE, 1);
    assert_eq!(w.players[0].pos, w.players[0].spawn);
}
