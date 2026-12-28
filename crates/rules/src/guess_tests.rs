use crate::{Config, Dir, Event, Item, ItemKind, Level, PlayerInput, Sound, Tile, World};

fn world(level: Level, players: usize) -> World {
    let mut w = World::new(Config { level, players, smooth: true, ..Config::default() }, 3);
    for i in 0..w.squares.len() {
        if w.squares[i].tile == Tile::Block {
            w.squares[i].tile = Tile::Empty;
        }
    }
    w
}
fn walk(dir: Dir) -> PlayerInput {
    let mut held = [false; 4];
    held[dir as usize] = true;
    PlayerInput { held, ..Default::default() }
}
const QUITS: PlayerInput = PlayerInput { tapped: None, held: [false; 4], stick_x: 0, stick_y: 0, face: None, bomb: false, use_item: false, use_held: false, quits: true };

#[test]
fn whoever_is_guessed_at_only_walks() {
    // The second player starts in the lower right corner.
    let start = world(Level::Temple, 2);
    let at = start.players[1].pos + Dir::Left;
    let play = |guessed: u8| {
        let mut w = start.clone();
        w.square_mut(at).item = Item::new(ItemKind::Power, 0);
        w.set_guessed(guessed);
        let (mut heard, mut doubtful, mut waited) = (vec![], vec![], false);
        for _ in 0..60 {
            w.step(&[PlayerInput::default(), walk(Dir::Left)]);
            heard.extend(w.events.clone());
            doubtful.extend(w.doubtful().to_vec());
            waited |= w.waiting() == 0b10;
        }
        (w, heard, doubtful, waited)
    };
    let (real, heard, doubtful, waited) = play(0);
    assert!(heard.contains(&Event::Picked(1, ItemKind::Power)) && heard.contains(&Event::Sound(Sound::ItemOther)) && doubtful.is_empty() && !waited);
    let (guess, heard, doubtful, waited) = play(0b10);
    assert_eq!((guess.players[1].pos, guess.players[1].power), (real.players[1].pos, 3));
    assert_eq!(guess.square(at).unwrap().item.kind, ItemKind::Power, "it is still there");
    assert!(heard.is_empty() && waited, "{heard:?}");
    assert!(doubtful.iter().all(|d| *d == (1, Event::Sound(Sound::FootstepsTile))) && !doubtful.is_empty());
    // Guesses about others change nothing.
    let (other, heard, ..) = play(0b01);
    assert_eq!(other.players[1].power, 4);
    assert!(heard.contains(&Event::Picked(1, ItemKind::Power)));
}

#[test]
fn nobody_is_hurt_by_a_guess() {
    let mut w = world(Level::Temple, 2);
    w.set_guessed(0b10);
    w.harm(1, 10);
    assert_eq!((w.players[1].health, w.waiting()), (100, 0b10));
    w.harm(0, 10);
    assert_eq!((w.players[0].health, w.waiting()), (90, 0b10));
    w.set_guessed(0);
    w.step(&[]);
    w.harm(1, 10);
    assert_eq!((w.players[1].health, w.waiting()), (90, 0));
}

#[test]
fn who_leaves_is_taken_out() {
    for level in [Level::Temple, Level::Graveyard] {
        let mut w = world(level, 3);
        w.players[1].item = Item::new(ItemKind::Detonator, 0);
        w.step(&[PlayerInput::default(), PlayerInput { bomb: true, ..Default::default() }]);
        assert!(w.bombs[0].explodes_at.is_none());
        for _ in 0..10 {
            w.step(&[PlayerInput::default(), QUITS]);
        }
        let gone = &w.players[1];
        assert!(gone.is_gone && !gone.is_alive() && gone.undead.is_none() && w.is_left_behind(1));
        assert_eq!(w.tally.players[1].died_at, Some(10));
        assert!(w.bombs[0].explodes_at.is_some(), "nobody else could set it off");
        assert!(!w.has_player(gone.pos) && !w.is_over());
        w.step(&[QUITS]);
        assert_eq!((w.is_over(), w.winner()), (true, Some(2)));
    }
}

#[test]
fn nobody_brings_back_who_has_left() {
    let mut w = world(Level::PlanetCoop, 3);
    w.step(&[PlayerInput::default(), QUITS]);
    assert!(!w.needs_resurrection());
    w.resurrect();
    assert!(!w.players[1].is_alive());
    w.players[2].health = 0;
    w.die(2);
    assert!(w.needs_resurrection());
    w.resurrect();
    assert!(w.players[2].is_alive() && !w.players[1].is_alive());
}

#[test]
fn one_can_leave_in_the_middle_of_a_feast() {
    let mut w = world(Level::Temple, 3);
    w.next_feast = Some(0);
    w.step(&[]);
    assert!(w.feast.is_some());
    w.step(&[PlayerInput::default(), QUITS]);
    for _ in 0..12_000 {
        w.step(&[PlayerInput::default(), QUITS]);
    }
    assert!(w.feast.is_none());
    assert!(w.players[1].is_gone && !w.players[1].is_alive() && w.players[2].is_alive());
}
