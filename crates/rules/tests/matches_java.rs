//! Plays the rounds in java_games.txt and compares every step with the original Java game.
//!
//! Each line is "seed level players veteran extras width height ticks | checksums", one checksum per
//! 1000 steps, each covering everything before it. The checksums come from the original
//! itself. The program that wrote them is in tools/java-oracle of commit eee4095.
//! "extras" keeps players alive and scatters items, so that every item gets used.

use boomboom_rules::{Event, ItemKind, Sound};

mod common;
use common::{GAMES, play};

#[test]
fn every_step_matches_the_java_game() {
    std::thread::scope(|s| {
        for (number, line) in GAMES.lines().enumerate() {
            s.spawn(move || {
                let expected: Vec<&str> = line.split(" | ").nth(1).expect("checksums").split(' ').collect();
                play(line, |tick, sum, _| {
                    if tick % 1000 == 0 {
                        let want = expected[tick / 1000 - 1];
                        assert_eq!(format!("{sum:016x}"), want, "game {number} differs within steps {}..{tick}", tick - 999);
                    }
                });
            });
        }
    });
}

/// The comparison is only worth something if the rounds make things happen.
#[test]
fn the_games_cover_every_item_and_sound() {
    let mut held = std::collections::BTreeSet::new();
    let mut sounds = std::collections::BTreeSet::new();
    let mut deaths = 0;
    for line in GAMES.lines() {
        let mut finished = false;
        play(line, |_, _, w| {
            held.extend(w.players.iter().map(|p| p.item.kind as usize));
            sounds.extend(w.events.iter().filter_map(|e| if let Event::Sound(s) = e { Some(*s) } else { None }));
            finished |= w.is_over();
        });
        deaths += finished as i32;
    }
    // Items that are kept, rather than taking effect at once.
    let kept = {
        use ItemKind::*;
        [
            Detonator, Flamethrower, Heatseeker, Hammer, ShortFuse, RandomFuse, DoubleHealthMedicine, LineBomb, Laser,
            HolyChalice, Teleporter, AutoHammer, Popsicle, TwinPop, Banana,
        ]
    };
    for kind in kept {
        assert!(held.contains(&(kind as usize)), "nobody ever held {kind:?}");
    }
    assert_eq!(sounds.len(), Sound::Earthquake as usize + 1, "only heard {sounds:?}");
    assert!(deaths > 3, "only {deaths} rounds ended");
}

/// For finding the first difference: `BB_LINE=3 BB_TICK=-1 cargo test ... -- --ignored --nocapture`
/// prints the same as `Oracle java_games.txt 3 -1` in that commit; a positive tick prints the state at that step.
#[test]
#[ignore]
fn dump() {
    let env = |k| std::env::var(k).unwrap().parse::<i64>().unwrap();
    let (line, at) = (GAMES.lines().nth(env("BB_LINE") as usize).unwrap(), env("BB_TICK"));
    play(line, |tick, sum, w| {
        if at < 0 {
            println!("{sum:016x}");
        } else if tick as i64 == at {
            let mut s = String::new();
            w.write_state(&mut |v| s += &format!("{v} "));
            println!("{s}\n{:?}", w.events);
        }
    });
}
