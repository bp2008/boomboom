//! The songs, all written for this game. Which of them are played is decided in `sound.rs` of the game.

use crate::instruments::{Dice, Drum::*, Sound::*};
use crate::tape::{Part, Tape};
use crate::{carnival, robots, sky, temple, toys, valley, voyages};

pub struct Song {
    /// Of the file.
    pub name: &'static str,
    /// On average. The songs the game had before are between 0.07 and 0.28.
    pub loud: f32,
    pub write: fn() -> Tape,
    /// What is played once before it, and how many bars of that. What comes after them is thrown away.
    pub opening: Option<(fn() -> Tape, usize)>,
}

pub const SONGS: [Song; 42] = [
    Song { name: "woods-1-fog-between-the-trees", loud: 0.09, write: fog, opening: None },
    Song { name: "woods-2-on-tiptoe", loud: 0.12, write: tiptoe, opening: None },
    Song { name: "woods-3-run", loud: 0.14, write: run, opening: None },
    Song { name: "woods-4-the-hunt", loud: 0.15, write: hunt, opening: Some((hunt_begins, HUNT_OPENING)) },
    Song { name: "graveyard-1-organ-at-midnight", loud: 0.12, write: organ, opening: None },
    Song { name: "graveyard-2-shamble", loud: 0.13, write: shamble, opening: None },
    Song { name: "graveyard-3-bone-dance", loud: 0.14, write: bones, opening: None },
    Song { name: "planet-1-two-moons", loud: 0.10, write: moons, opening: None },
    Song { name: "planet-2-seven-legs", loud: 0.14, write: legs, opening: None },
    Song { name: "planet-3-hatchery", loud: 0.14, write: hatchery, opening: None },
    Song { name: "planet-4-the-landing", loud: 0.12, write: landing, opening: None },
    Song { name: "planet-5-into-the-cave", loud: 0.12, write: into_the_cave, opening: None },
    Song { name: "planet-6-the-lair", loud: 0.15, write: lair, opening: None },
    Song { name: "pirates-1-skull-beach", loud: 0.12, write: voyages::skull_beach, opening: None },
    Song { name: "pirates-2-broadside", loud: 0.14, write: voyages::broadside, opening: None },
    Song { name: "pirates-3-the-flagship", loud: 0.14, write: voyages::flagship, opening: None },
    Song { name: "dragon-1-the-castle-gate", loud: 0.12, write: voyages::castle_gate, opening: None },
    Song { name: "dragon-2-burning-depths", loud: 0.12, write: voyages::burning_depths, opening: None },
    Song { name: "dragon-3-the-dragon", loud: 0.15, write: voyages::dragon, opening: None },
    Song { name: "train-1-the-last-cars", loud: 0.12, write: voyages::last_cars, opening: None },
    Song { name: "train-2-on-the-roofs", loud: 0.12, write: voyages::roofs, opening: None },
    Song { name: "train-3-full-steam", loud: 0.15, write: voyages::full_steam, opening: None },
    Song { name: "valley-1-the-nest", loud: 0.12, write: valley::nest, opening: None },
    Song { name: "valley-2-something-behind-you", loud: 0.14, write: valley::run, opening: None },
    Song { name: "valley-3-the-tyrant", loud: 0.15, write: valley::tyrant, opening: None },
    Song { name: "toys-1-past-bedtime", loud: 0.12, write: toys::bedtime, opening: None },
    Song { name: "toys-2-the-carpet-line", loud: 0.13, write: toys::carpet_line, opening: None },
    Song { name: "toys-3-pop-goes-the-jack", loud: 0.14, write: toys::jack, opening: None },
    Song { name: "robots-1-the-loading-bay", loud: 0.13, write: robots::loading_bay, opening: None },
    Song { name: "robots-2-the-assembly-line", loud: 0.13, write: robots::assembly_line, opening: None },
    Song { name: "robots-3-the-core", loud: 0.15, write: robots::core, opening: None },
    Song { name: "temple-1-light-from-above", loud: 0.12, write: temple::light_from_above, opening: None },
    Song { name: "temple-2-the-old-one", loud: 0.12, write: temple::the_old_one, opening: None },
    Song { name: "temple-3-something-below", loud: 0.15, write: temple::something_below, opening: None },
    Song { name: "sky-1-the-harbor-wakes", loud: 0.12, write: sky::the_harbor_wakes, opening: None },
    Song { name: "sky-2-losing-height", loud: 0.15, write: sky::losing_height, opening: None },
    Song { name: "sky-3-the-storm-roc", loud: 0.15, write: sky::the_storm_roc, opening: None },
    Song { name: "carnival-1-step-right-up", loud: 0.13, write: carnival::step_right_up, opening: None },
    Song { name: "carnival-2-round-and-round", loud: 0.12, write: carnival::round_and_round, opening: None },
    Song { name: "carnival-3-pick-a-hat", loud: 0.15, write: carnival::pick_a_hat, opening: None },
    Song { name: "feast-1-table-manners", loud: 0.12, write: table_manners, opening: None },
    Song { name: "feast-2-feeding-frenzy", loud: 0.17, write: frenzy, opening: None },
];

/// What the music box in the woods plays, over D minor, B flat, G minor and A, two bars each.
const TOY: &str = "a5:1.5 f5:.5 d5:2 | e5 f5 a4:2 | - d5 f5 a5 | g5:3 - | bb5:1.5 g5:.5 d5:2 | eb5 d5 bb4:2 | - c#5 e5 g5 | a5:3 - |";
/// And what the ghost there sings, over F minor, D minor, E flat and A.
const GHOST: &str = "c5:3 bb4 | ab4:4 | a4:3 g4 | f4:4 | g4:3 bb4 | eb5:4 | c#5:2 e5:2 | a4:4 |";

/// Quiet and slow: a music box somebody left in the woods.
fn fog() -> Tape {
    let mut t = Tape::new(66.0, 4.0, 24, 0.5, 11);
    t.room_size = 0.95;
    t.echo_after = 1.5;
    t.wind(0.16, 240.0, 760.0, 6.0);
    let pad = Part::new(Pad(900.0), 0.085).room(0.5);
    let low = Part::new(Contrabass, 0.30).room(0.25);
    let first = "d3+a3+d4+f4:8 | bb2+f3+bb3+d4:8 | g2+d3+g3+bb3:8 | a2+e3+a3+c#4:8 |";
    t.play(pad, 0, first).play(pad, 16, first);
    t.play(pad, 8, "f2+c3+ab3+c4:8 | d3+a3+d4+f4:8 | eb3+bb3+eb4+g4:8 | a2+e3+a3+c#4:8 |");
    let steps = "d2:3 a2:1 | d2:2 -:2 | bb1:3 f2:1 | bb1:2 -:2 | g1:3 d2:1 | g1:2 -:2 | a1:3 e2:1 | a1:2 -:2 |";
    t.play(low, 0, steps).play(low, 16, steps);
    t.play(low, 8, "f1:3 c2:1 | f1:2 -:2 | d2:3 a1:1 | d2:2 -:2 | eb2:3 bb1:1 | eb2:2 -:2 | a1:3 e2:1 | a1:2 -:2 |");
    let toy = Part::new(MusicBox, 0.30).side(0.25).room(0.55).echo(0.35);
    t.play(toy, 0, TOY).play(toy, 16, TOY);
    let ghost = Part::new(Theremin, 0.13).side(-0.3).room(0.7).echo(0.2);
    t.play(ghost, 8, GHOST);
    // The second time the ghost knows the tune as well.
    t.play(ghost.loud(0.8), 16, "d4:4 | f4:4 | d4:4 | bb4:3 a4 | g4:4 | bb4:4 | a4:2 g4:2 | e4:4 |");
    let far = Part::new(Glass, 0.10).side(0.6).room(0.8).echo(0.5);
    t.play(far, 8, "-:4 | f5+c6:4 | -:4 | -:2 a5+d6:2 | -:4 | g5+bb5:4 | -:4 | e6:4 |");
    t.drum(Heart, 0.36, 0.0, 8, 16, 0.5, "x o . . . . . . . . . . . . . .");
    t.drum(Rim, 0.12, 0.5, 4, 20, 0.5, ". . . . . . o . . . . . . . . . . . . x . . . . . . . . . . . .");
    t
}

/// With this many beats a minute, 24 beats take 8.05 seconds. That is how long it takes from the howl of the
/// werewolf until it lands on the board.
const HUNT_TEMPO: f32 = 24.0 * 60.0 / 8.05;
const HUNT_OPENING: usize = 6;
/// Three quick notes and a pause, like something heavy on four legs.
const GALLOP: &str = "0.000.000.000.12";

/// How everybody plays in the hunt. They are the ones from "Fog Between the Trees", and a few more.
mod pack {
    use super::*;
    pub const BASS: Part = Part::new(Contrabass, 0.33).room(0.06).gate(0.7);
    pub const TOY_BOX: Part = Part::new(Damped, 0.40).side(0.25).room(0.25).echo(0.12);
    pub const SPARKS: Part = Part::new(Damped, 0.19).side(-0.45).room(0.2);
    pub const WAIL: Part = Part::new(Theremin, 0.27).side(-0.2).room(0.45).echo(0.2).gate(0.98);
    pub const SHAKING: Part = Part::new(Strings, 0.30).side(0.4).room(0.2).gate(0.75);
    pub const FOG: Part = Part::new(Pad(1300.0), 0.07).room(0.4);
    pub const SHARDS: Part = Part::new(Glass, 0.13).side(0.55).room(0.5).echo(0.2);
}

/// The last bar before the werewolf lands, and before the hunt starts over: a run up into the first beat.
fn run_up(t: &mut Tape, bar: usize) {
    let up = "-:2.5 a4:.25 b4:.25 c#5:.25 d5:.25 e5:.25 f5:.25 |";
    t.play(pack::SHAKING.loud(1.7), bar, up).play_moved(pack::TOY_BOX, bar, 12, up).play_moved(pack::SHAKING.loud(1.5), bar, -12, up);
    t.play(pack::WAIL, bar, "-:2.5 a4:.25 a5:1.25 |");
    t.drum(Tom(92.0), 0.34, -0.2, bar, 1, 0.25, "..........ooxxxx").drum(Snare, 0.30, 0.1, bar, 1, 0.25, "..........ooooxx");
}

/// From the howl until the werewolf lands: 3 bars of howling, nearly 2 in which it comes closer, one in
/// which it crouches at the border, and then it leaps.
fn hunt_begins() -> Tape {
    use pack::*;
    let mut t = Tape::new(HUNT_TEMPO, 4.0, HUNT_OPENING + 6, 0.5, 14);
    t.room_size = 0.85;
    // The moon is out, and the howl has everybody's attention. Only a chord swells below it.
    t.play(FOG.loud(1.6), 0, "d2+a2+d3:12 | eb2+bb2+eb3:6 -:2 |");
    t.drum(Heart, 0.36, 0.0, 0, 3, 0.5, "x o . . . . . . x o . . . . . . x o . . x o . .");
    // The music box tries to go on, but something is wrong with it.
    t.play(Part::new(MusicBox, 0.12).side(0.25).room(0.6).echo(0.3), 1, "-:2 a5:1.5 f5:.5 | d5 - ab5:2 |");
    t.play(BASS.gate(0.95).loud(0.7), 0, "d2:4 | -:4 | d2:2 d2 d2 |");
    // It comes closer.
    t.arpeggio(BASS.loud(0.55), 3, &["d2+a2+d3"], 0.25, "0...0...0.000.00");
    t.arpeggio(BASS.loud(0.9), 4, &["eb2+bb2+eb3"], 0.25, "0.000.000.000000");
    t.arpeggio(SHAKING.loud(0.45), 3, &["d4+f4+a4"], 0.25, "0101010101010101");
    t.arpeggio(SHAKING.loud(0.95), 4, &["eb4+g4+bb4"], 0.25, "0101010112121212");
    t.arpeggio(SPARKS.loud(0.7), 3, &["d5+f5+a5"], 0.5, "21021021");
    t.arpeggio(SPARKS.loud(1.4), 4, &["eb5+g5+bb5"], 0.25, "2102102102102102");
    t.play(WAIL.loud(0.7), 3, "d4:4 | eb4:2 bb4:1.5 -:.5 |");
    t.drum(Tom(62.0), 0.26, 0.0, 3, 1, 0.25, "o...o...o.o.o.o.").drum(Tom(62.0), 0.34, 0.0, 4, 1, 0.25, "o.ooo.oox.xxx.x.");
    // Then nothing but a heart. And then it leaps.
    t.drum(Heart, 0.22, 0.0, 5, 1, 0.5, "x o . x . . . .").drum(Rim, 0.3, 0.5, 5, 1, 0.25, "......x.........");
    run_up(&mut t, 5);
    t
}

/// "Fog Between the Trees", almost three times as fast: the werewolf is on the board.
fn hunt() -> Tape {
    use pack::*;
    let mut t = Tape::new(HUNT_TEMPO, 4.0, 64, 0.5, 15);
    t.room_size = 0.6;
    t.echo_after = 0.75;
    t.wind(0.10, 300.0, 1100.0, 4.0);
    // The chords of the fog, with two bars or one for each.
    let slow = ["d", "d", "bb", "bb", "g", "g", "a", "a"];
    let quick = ["d", "bb", "g", "a", "d", "bb", "g", "a"];
    let ghostly = ["f", "f", "d", "d", "eb", "eb", "a", "a"];
    let deep = |name: &str| match name {
        "d" => "d2+a2+f2",
        "bb" => "bb1+f2+d2",
        "g" => "g1+d2+bb1",
        "a" => "a1+e2+c#2",
        "f" => "f1+c2+ab1",
        "eb" => "eb2+bb2+g2",
        "c#" => "c#2+g2+e2",
        _ => panic!("no such chord"),
    };
    let middle = |name: &str| match name {
        "d" => "d4+f4+a4",
        "bb" => "d4+f4+bb4",
        "g" => "d4+g4+bb4",
        "a" => "c#4+e4+a4",
        "f" => "c4+f4+ab4",
        "eb" => "eb4+g4+bb4",
        "c#" => "c#4+e4+g4+bb4",
        _ => panic!("no such chord"),
    };
    let chase = |t: &mut Tape, bar: usize, chords: &[&str], shaking: f32| {
        let (deep, middle): (Vec<_>, Vec<_>) = chords.iter().map(|c| (deep(c), middle(c))).unzip();
        t.arpeggio(BASS, bar, &deep, 0.25, GALLOP).arpeggio(SHAKING.loud(shaking), bar, &middle, 0.25, "0101121201011212");
        for (n, chord) in middle.iter().enumerate() {
            t.play(FOG, bar + n, &format!("{chord}:4 |"));
        }
    };
    let last = 63;

    // 0: the tune of the music box, with everybody running.
    chase(&mut t, 0, &slow, 0.8);
    t.play(TOY_BOX, 0, TOY).play_moved(TOY_BOX.loud(0.5), 0, -12, TOY);
    // 8: the ghost screams it, and sparks fly.
    chase(&mut t, 8, &slow, 1.0);
    t.play(WAIL, 8, TOY);
    let high: Vec<_> = slow.iter().map(|c| middle(c)).collect();
    for (n, chord) in high.iter().enumerate() {
        t.play_moved(SHARDS, 8 + n, 12, &format!("-:1.5 {chord}:.5 -:2 |"));
    }
    t.arpeggio(SPARKS, 8, &high, 0.25, "3454345434543454");
    // 16: the ghost's own tune.
    chase(&mut t, 16, &ghostly, 1.0);
    t.play(WAIL, 16, GHOST).play_moved(TOY_BOX.loud(0.7), 16, 12, GHOST);
    // 24: the tune again, in half the time, and then higher.
    chase(&mut t, 24, &quick, 1.1);
    t.play_changed(TOY_BOX.loud(1.15), 24, 0, 0.5, TOY).play_changed(TOY_BOX.loud(1.1), 28, 12, 0.5, TOY).play_changed(WAIL.loud(0.8), 28, 0, 0.5, TOY);
    // 32: it has lost the track, and sniffs.
    t.play(BASS.gate(0.95), 32, "d2 - - - | -:2 eb2 d2 | d2 - - - | - ab1:.5 a1:.5 eb2 d2 |");
    t.play(Part::new(MusicBox, 0.26).side(0.25).room(0.5).echo(0.2), 32, "a5:1.5 f5:.5 d5:2 | -:4 | ab5:1.5 f5:.5 d5:2 | -:4 |");
    t.play(WAIL.loud(0.7), 32, "-:4 | d4:2 eb4:2 | -:4 | eb4:2 d4:2 |");
    t.play(FOG.loud(1.4), 32, "d3+a3:8 | d3+ab3:8 |");
    // There you are.
    t.arpeggio(BASS, 36, &["d2+a2+f2", "eb2+bb2+g2", "e2+bb2+g2", "a1+e2+c#2"], 0.25, GALLOP);
    t.arpeggio(SHAKING.loud(0.7), 36, &["d4+f4+a4"], 0.25, "0101121201011212").arpeggio(SHAKING.loud(0.9), 37, &["eb4+g4+bb4"], 0.25, "0101121201011212");
    t.arpeggio(SHAKING.loud(1.1), 38, &["e4+g4+bb4"], 0.25, "0101121201011212").arpeggio(SHAKING.loud(1.4), 39, &["a4+c#5+e5"], 0.25, "0101121212122323");
    t.play(WAIL, 36, "d4:4 | eb4:4 | e4:2 g4:2 | a4 c#5 e5 g5 |");
    // 40: round and round between two trees.
    let dizzy = ["d", "c#", "d", "c#", "d", "c#", "bb", "a"];
    chase(&mut t, 40, &dizzy, 0.9);
    let spin: Vec<_> = dizzy.iter().map(|c| middle(c)).collect();
    t.arpeggio(TOY_BOX.loud(0.75), 40, &spin, 0.25, "3456543234565432");
    t.play(WAIL, 40, "d5 a4 d5:2 | e5 c#5 bb4:2 | f5 d5 f5:2 | g5 e5 c#5:2 | a5 f5 d5:2 | bb5 g5 e5:2 | f5 d5 bb4 d5 | c#5 e5 a5:2 |");
    // 48: both tunes at once.
    chase(&mut t, 48, &slow, 1.1);
    t.play(TOY_BOX.loud(1.1), 48, TOY).play_moved(TOY_BOX.loud(0.7), 48, 12, TOY);
    t.play(WAIL.loud(0.9), 48, "d4:4 | f4:4 | d4:4 | bb4:3 a4 | g4:4 | bb4:4 | a4:2 g4:2 | e4:4 |");
    t.arpeggio(SPARKS, 48, &high, 0.25, "3454345434543454");
    // 56: closer and closer, up to the same leap as at the start.
    let closing = ["g", "g", "d", "d", "bb", "bb", "a"];
    chase(&mut t, 56, &closing, 1.2);
    t.play(WAIL, 56, "g5:3 a5 | bb5:2 g5:2 | a5:3 g5 | f5:2 d5:2 | f5:3 g5 | f5:2 d5:2 | e5 a5 g5 e5 |");
    let up: Vec<_> = closing.iter().map(|c| middle(c)).collect();
    t.arpeggio(TOY_BOX.loud(0.75), 56, &up, 0.25, "0123210123454321");
    t.play(BASS, last, "a1 a1 - - |");
    run_up(&mut t, last);

    for (bar, bars) in [(0, 32), (40, 23)] {
        t.drum(Kick, 0.36, 0.0, bar, bars, 0.5, "x...x..x");
        t.drum(Tom(62.0), 0.20, -0.15, bar, bars, 0.25, "x.oxx.oxx.oxx.ox").drum(Tom(92.0), 0.16, 0.3, bar, bars, 0.25, "......x.......xx");
        t.drum(Rim, 0.42, 0.5, bar, bars, 0.25, "..x...x...x..x.x").drum(Brush, 0.40, -0.5, bar, bars, 0.5, "oxoxoxox");
        t.drum(Snare, 0.42, 0.05, bar, bars, 0.25, "....x.......x...");
    }
    t.drum(Heart, 0.6, 0.0, 32, 4, 0.5, "xo..xo..").drum(Rim, 0.25, 0.5, 32, 4, 0.25, "..........x.................x.x.");
    t.drum(Tom(62.0), 0.22, 0.0, 36, 4, 0.25, "x.oxx.oxx.oxx.ox").drum(Snare, 0.32, 0.05, 38, 1, 0.25, "o...o...o.o.o.o.").drum(Snare, 0.34, 0.05, 39, 1, 0.25, "oooooooooxxxxxxx");
    t.drum(Heart, 0.5, 0.0, last, 1, 0.5, "x o . x . . . .");
    for bar in [0, 8, 16, 24, 40, 48, 56] {
        t.drum(Crash, 0.24, 0.3, bar, 1, 4.0, "x");
    }
    t
}

/// What the band at a feast plays, eight bars each, with a chord for every bar.
mod menu {
    pub const FIRST: &str = "d4:.5 eb4:.5 f#4 g4 f#4 | a4:1.5 bb4:.5 a4:2 | g4:.5 a4:.5 bb4 a4 g4 | f#4:1.5 eb4:.5 d4:2 | \
                             bb4:.5 c5:.5 d5 c5 bb4 | a4:.5 bb4:.5 c5:.5 bb4:.5 a4:2 | g4:.5 f#4:.5 eb4:.5 g4:.5 eb4 c4 | d4:2 - d4 |";
    pub const SECOND: &str = "d5:.5 eb5:.5 d5:.5 c5:.5 bb4 d5 | c5:.5 d5:.5 c5:.5 bb4:.5 a4 c5 | bb4:.5 c5:.5 bb4:.5 a4:.5 g4 bb4 | a4 f#4 d4 - | \
                              eb4:.5 g4:.5 bb4 eb5 d5 | c5:.5 bb4:.5 a4:.5 g4:.5 f#4 a4 | g4 eb4 c4 eb4 | d4:2 d5 - |";
    pub const FIRST_CHORDS: [&str; 8] = ["d", "d", "g", "d", "g", "d", "c", "d"];
    pub const SECOND_CHORDS: [&str; 8] = ["g", "d7", "g", "d", "eb", "d7", "c", "d"];
    pub fn deep(name: &str) -> &'static str {
        match name {
            "d" | "d7" => "d2+a2+f#2",
            "g" => "g1+d2+bb1",
            "c" => "c2+g2+eb2",
            _ => "eb2+bb2+g2",
        }
    }
    pub fn middle(name: &str) -> &'static str {
        match name {
            "d" => "d4+f#4+a4",
            "d7" => "c4+f#4+a4",
            "g" => "d4+g4+bb4",
            "c" => "c4+eb4+g4",
            _ => "eb4+g4+bb4",
        }
    }
}

/// Everybody is after somebody who only wants to eat: a wedding band that has sat down on something pointed.
fn table_manners() -> Tape {
    use menu::*;
    let mut t = Tape::new(126.0, 4.0, 40, 0.56, 31);
    t.room_size = 0.4;
    let tuba = Part::new(Tuba, 0.36).room(0.08).gate(0.55);
    let plucks = Part::new(Pizzicato, 0.36).side(-0.35).room(0.2).gate(0.4);
    let reed = Part::new(Clarinet, 0.32).side(0.15).room(0.2).gate(0.82);
    let bones = Part::new(Bones, 0.26).side(0.45).room(0.2);
    let fiddle = Part::new(Strings, 0.17).side(-0.2).room(0.25).gate(0.7);
    for (bar, tune, chords) in [(0, FIRST, FIRST_CHORDS), (8, SECOND, SECOND_CHORDS), (16, FIRST, FIRST_CHORDS), (24, SECOND, SECOND_CHORDS), (32, SECOND, SECOND_CHORDS)] {
        let (low, high): (Vec<_>, Vec<_>) = chords.iter().map(|c| (deep(c), middle(c))).unzip();
        t.arpeggio(tuba, bar, &low, 1.0, "0.1.");
        for (n, chord) in high.iter().enumerate() {
            t.play(plucks, bar + n, &format!("- {chord} - {chord}:.5 {chord}:.5 |"));
        }
        t.play(reed, bar, tune).play_moved(bones, bar, 12, tune);
    }
    t.play_moved(fiddle, 16, 12, FIRST).play_moved(reed.loud(0.55), 16, -12, FIRST);
    t.play(fiddle, 32, "g4:4 | a4:4 | d5:4 | f#4:4 | g4:4 | a4:4 | eb4:4 | d4:4 |");
    t.drum(Kick, 0.34, 0.0, 0, 40, 0.5, "x...x...").drum(Snare, 0.22, 0.1, 0, 40, 0.5, "..x...xo");
    t.drum(Hat, 0.18, 0.4, 0, 40, 0.5, "oxoxoxox").drum(Rim, 0.24, -0.4, 8, 8, 0.5, "x..x..x.").drum(Rim, 0.24, -0.4, 24, 16, 0.5, "x..x..x.");
    t.drum(Snare, 0.30, 0.1, 39, 1, 0.25, "........o.o.xxxx").drum(Crash, 0.18, -0.3, 0, 1, 4.0, "x").drum(Crash, 0.18, -0.3, 16, 1, 4.0, "x");
    t
}

/// The same tune, nearly twice as fast and higher: somebody has eaten a chili, and now it is the others who run.
fn frenzy() -> Tape {
    use menu::*;
    const UP: i32 = 3;
    let mut t = Tape::new(222.0, 4.0, 72, 0.5, 32);
    t.room_size = 0.3;
    let bass = Part::new(Acid(1900.0), 0.30).room(0.03).gate(0.75);
    let tuba = Part::new(Tuba, 0.26).room(0.05).gate(0.5);
    let saws = Part::new(Strings, 0.26).side(0.35).room(0.12).gate(0.7);
    let reed = Part::new(Clarinet, 0.30).side(-0.15).room(0.12).gate(0.85);
    let lead = Part::new(Chip(0.25), 0.19).side(0.1).room(0.12).echo(0.12).gate(0.85);
    let sparks = Part::new(Chip(0.125), 0.07).side(-0.5).room(0.15).gate(0.6);
    let scream = Part::new(Theremin, 0.15).side(0.3).room(0.3).gate(0.98);
    for part in 0..9 {
        let (bar, is_first) = (part * 8, [0, 2, 4, 5, 7].contains(&part));
        let (tune, chords) = if is_first { (FIRST, FIRST_CHORDS) } else { (SECOND, SECOND_CHORDS) };
        let moved = |chord: &str| -> String {
            const NAMES: [&str; 12] = ["c", "c#", "d", "eb", "e", "f", "f#", "g", "ab", "a", "bb", "b"];
            chord.split('+').map(|n| crate::tape::key(n) + UP).map(|k| format!("{}{}", NAMES[(k % 12) as usize], k / 12 - 1)).collect::<Vec<_>>().join("+")
        };
        let (low, high): (Vec<_>, Vec<_>) = chords.iter().map(|c| (moved(deep(c)), moved(middle(c)))).unzip();
        let (low, high): (Vec<&str>, Vec<&str>) = (low.iter().map(String::as_str).collect(), high.iter().map(String::as_str).collect());
        t.arpeggio(bass, bar, &low, 0.5, "00301031").arpeggio(tuba, bar, &low, 1.0, "0101");
        t.arpeggio(saws, bar, &high, 0.5, "0120120121").arpeggio(sparks, bar, &high, 0.25, "3454345434543454");
        t.play_moved(lead, bar, 12 + UP, tune).play_moved(reed, bar, UP, tune);
        if part > 1 {
            let above = if is_first { "a4:4 | d5:4 | bb4:4 | a4:4 | d5:4 | c5:4 | eb5:4 | d5:2 f#5:2 |" } else { "bb4:4 | a4:4 | d5:4 | f#5:4 | g5:4 | f#5:4 | eb5:4 | d5:2 a5:2 |" };
            t.play_moved(scream, bar, 12 + UP, above);
        }
        t.drum(Crash, 0.26, 0.3, bar, 1, 4.0, "x").drum(Snare, 0.36, 0.05, bar + 7, 1, 0.25, "....o.o.xxxxxxxx");
    }
    t.drum(Kick, 0.42, 0.0, 0, 72, 0.5, "x.x.x.xx").drum(Snare, 0.44, 0.05, 0, 72, 0.5, "..x...xo");
    t.drum(Hat, 0.24, 0.35, 0, 72, 0.5, "xoxoxoxo").drum(Tom(92.0), 0.24, -0.3, 0, 72, 0.5, ".x..x..x").drum(Tom(62.0), 0.24, 0.3, 0, 72, 0.5, "...x..x.");
    t
}

/// Someone sneaks from tree to tree, and stops whenever a twig breaks.
fn tiptoe() -> Tape {
    let mut t = Tape::new(104.0, 4.0, 40, 0.62, 12);
    t.room_size = 0.5;
    let bass = Part::new(Contrabass, 0.44).room(0.1).gate(0.6);
    let walk = "e2 g2 b2 g2 | e2 g2 bb2 b2 | c3 g2 e2 c2 | b1 d#2 f#2 a2 | e2 g2 b2 g2 | a2 e2 c2 e2 | f#2 c3 b2 a2 | e2 b1 e2 - |";
    t.play(bass, 0, "e2 g2 b2 g2 | e2 g2 bb2 b2 | e2 g2 b2 g2 | e2 - b1 - |");
    t.play(bass, 4, walk).play(bass, 12, walk).play(bass, 28, walk);
    t.play(bass, 20, "a2 e2 c2 e2 | e2 b1 g2 b1 | a2 e2 c2 e2 | e2 g2 f#2 e2 | c2 g2 e2 g2 | g2 d2 b1 d2 | f#2 a2 c3 a2 | b2 a2 f#2 d#2 |");
    t.play(bass, 36, "e2 g2 b2 g2 | e2 g2 bb2 b2 | c3 b2 bb2 a2 | b1! - b1 - |");
    let plucks = Part::new(Pizzicato, 0.42).side(-0.4).room(0.25).gate(0.4);
    let chords = "- g4+b4 - g4+b4 | - g4+b4 - g4+b4 | - g4+bb4 - g4+bb4 | - f#4+a4 - d#4+a4 | - g4+b4 - g4+b4 | - a4+c5 - a4+c5 | - a4+c5 - f#4+a4 | - g4+b4 e4+g4 - |";
    t.play(plucks, 4, chords).play(plucks, 12, chords).play(plucks, 28, chords);
    t.play(plucks, 20, "- a4+c5 - a4+c5 | - g4+b4 - g4+b4 | - a4+c5 - a4+c5 | - g4+b4 - g4+b4 | - e4+g4 - e4+g4 | - d4+g4 - d4+g4 | - f#4+a4 - f#4+a4 | - d#4+a4 - d#4+a4 |");
    let song = "e4:.5 g4:.5 b4 -:.5 bb4:.5 b4 | e5 d5:.5 b4:.5 g4 - | c5:.5 bb4:.5 g4 -:.5 e4:.5 g4 | a4 f#4:.5 d#4:.5 b3 - | \
                e4:.5 g4:.5 b4 -:.5 bb4:.5 b4 | c5 b4:.5 a4:.5 e5 - | c5:.5 a4:.5 f#4 a4:.5 f#4:.5 d#4 | e4:2 -:2 |";
    let reed = Part::new(Clarinet, 0.30).side(0.15).room(0.25).gate(0.8);
    t.play(reed, 4, song).play(reed, 12, song).play(reed, 28, song);
    let toy = Part::new(MusicBox, 0.17).side(0.5).room(0.4).echo(0.15);
    t.play_moved(toy, 12, 12, song).play_moved(toy, 28, 12, song);
    let answer = Part::new(Bones, 0.32).side(-0.2).room(0.3);
    t.play(answer, 20, "a4:.5 c5:.5 e5:.5 c5:.5 a4 - | -:4 | a4:.5 c5:.5 e5:.5 a5:.5 g5 e5 | -:4 | e5 c5:.5 g4:.5 e4 g4 | -:4 | c5 a4 f#4 a4 | -:4 |");
    t.play(reed, 20, "-:4 | g4:.5 b4:.5 e5:.5 b4:.5 g4 - | -:4 | b4:3 - | -:4 | d5 b4:.5 g4:.5 d4 g4 | -:4 | b4 a4 f#4 d#4 |");
    let fog = Part::new(Pad(700.0), 0.08).room(0.5);
    t.play(fog, 12, "e3+b3:8 | c3+g3:4 | b2+f#3:4 | e3+b3:4 | a2+e3:4 | f#3+a3:4 | e3+b3:4 |");
    t.play(fog, 28, "e3+b3:8 | c3+g3:4 | b2+f#3:4 | e3+b3:4 | a2+e3:4 | f#3+a3:4 | e3+b3:4 |");
    // Is somebody there?
    t.play(Part::new(Theremin, 0.10).side(-0.5).room(0.7), 36, "-:4 | b4:2 bb4:2 | g4:2 f#4:2 | d#4:4 |");
    t.drum(Brush, 0.50, 0.3, 4, 32, 0.5, ". . x o . . x .");
    t.drum(Rim, 0.30, -0.5, 0, 36, 0.5, ". . . . . . . . . . . . . . x x");
    t.drum(Heart, 0.32, 0.0, 4, 32, 0.5, "x . . . x . . .");
    t.drum(Snap, 0.45, 0.4, 12, 8, 1.0, ". x . x").drum(Snap, 0.45, 0.4, 28, 8, 1.0, ". x . x");
    t
}

/// Something is behind you.
fn run() -> Tape {
    let mut t = Tape::new(152.0, 4.0, 56, 0.5, 13);
    t.room_size = 0.4;
    let bass = Part::new(Triangle, 0.25).room(0.03).gate(0.8);
    let high = Part::new(Chip(0.125), 0.11).side(-0.45).room(0.15).gate(0.7);
    let lead = Part::new(Chip(0.25), 0.23).side(0.1).room(0.2).echo(0.22).gate(0.9);
    let second = Part::new(Chip(0.5), 0.12).side(0.45).room(0.2).gate(0.9);
    let one = ["c4+eb4+g4", "c4+eb4+g4", "c4+eb4+ab4", "c4+eb4+ab4", "c4+f4+ab4", "c4+f4+ab4", "b3+d4+g4", "b3+d4+g4"];
    let two = ["bb3+eb4+g4", "bb3+d4+f4", "c4+eb4+g4", "c4+eb4+ab4", "c4+f4+ab4", "c4+eb4+g4", "c4+f#4+a4", "b3+d4+g4"];
    let roots_one = ["c2", "c2", "ab1", "ab1", "f1", "f1", "g1", "g1"];
    let roots_two = ["eb2", "bb1", "c2", "ab1", "f1", "c2", "d2", "g1"];
    t.arpeggio(bass, 0, &["c2"; 4], 0.5, "00100010");
    t.arpeggio(high, 2, &["c4+eb4+g4"; 2], 0.25, "0123");
    let theme = "c5:1.5 eb5:.5 g5 eb5 | f5:.5 eb5:.5 d5:.5 eb5:.5 c5:2 | ab5:1.5 g5:.5 eb5 c5 | eb5:.5 d5:.5 c5:.5 d5:.5 eb5:2 | \
                 f5:1.5 ab5:.5 c6 ab5 | g5:.5 f5:.5 eb5:.5 f5:.5 ab5:2 | g5 d5 b4 d5 | g5:3 - |";
    let below = "g4:2 c5:2 | ab4:2 g4:2 | c5:2 ab4:2 | ab4:2 c5:2 | ab4:2 f5:2 | c5:2 c5:2 | b4:2 g4:2 | b4 d5 g4 - |";
    let hope = "g5 bb5 eb6:1.5 d6:.5 | d6 bb5 f5:2 | eb5 g5 c6:1.5 bb5:.5 | c6:.5 bb5:.5 ab5 eb5:2 | f5 ab5 c6:1.5 bb5:.5 | g5 eb5 c5:2 | d5 f#5 a5 c6 | b5:2 g5 - |";
    let with_it = "eb5:2 g5:2 | f5:2 d5:2 | c5:2 eb5:2 | eb5:2 c5:2 | c5:2 f5:2 | eb5:2 g4:2 | a4:2 d5:2 | d5:2 b4 - |";
    for bar in [4, 12, 36] {
        t.play(lead, bar, theme).arpeggio(high, bar, &one, 0.25, "0123212").arpeggio(bass, bar, &roots_one, 0.5, "00101001");
    }
    t.play(second, 12, below).play(second, 36, below);
    for bar in [20, 44] {
        t.play(lead, bar, hope).play(second, bar, with_it).arpeggio(high, bar, &two, 0.25, "0121").arpeggio(bass, bar, &roots_two, 0.5, "00110011");
    }
    // Hiding, with a beating heart.
    let pulse = Part::new(Chip(0.5), 0.07).side(-0.3).room(0.3).gate(0.5);
    let hiding = ["c3+g3", "db3+ab3", "c3+g3", "db3+ab3", "c3+g3", "db3+ab3", "b2+f3", "g2+d3"];
    t.arpeggio(pulse, 28, &hiding, 0.5, "01010101");
    t.play(Part::new(Pad(1100.0), 0.09).room(0.5), 28, "c3+eb3+g3:4 | db3+f3+ab3:4 | c3+eb3+g3:4 | db3+f3+ab3:4 | c3+eb3+g3:4 | db3+f3+ab3:4 | b2+d3+f3:4 | g2+b2+d3:4 |");
    t.play(lead.loud(0.75), 28, "-:2 g4:.5 ab4:.5 g4 | -:2 f4:.5 ab4:.5 db5 | -:2 g4:.5 ab4:.5 g4 | -:2 f4:.5 ab4:.5 f5 | c5:.5 g4:.5 eb5:.5 c5:.5 g5:2 | f5:.5 db5:.5 ab4:.5 f4:.5 ab4:2 | b4 d5 f5 ab5 | g5:.5 f5:.5 d5:.5 b4:.5 g4:.5 b4:.5 d5:.5 g5:.5 |");
    t.arpeggio(bass, 52, &["c2", "c2", "ab1", "g1"], 0.5, "00100010");
    t.arpeggio(high, 52, &["c4+eb4+g4", "c4+eb4+g4", "c4+eb4+ab4", "b3+d4+g4"], 0.25, "0123");
    for bar in [4, 12, 20, 36, 44] {
        t.drum(Kick, 0.40, 0.0, bar, 8, 0.25, "x.....x.x.......").drum(Snare, 0.42, 0.05, bar, 8, 0.25, "....x.......x..o");
        t.drum(Hat, 0.24, 0.35, bar, 8, 0.25, "x.o.x.o.x.o.x.oo").drum(Crash, 0.20, -0.3, bar, 1, 4.0, "x");
    }
    t.drum(Kick, 0.36, 0.0, 0, 4, 0.5, "x...x...").drum(Kick, 0.36, 0.0, 52, 4, 0.5, "x...x...");
    t.drum(Heart, 0.45, 0.0, 28, 8, 0.5, "xo......").drum(Hat, 0.13, 0.35, 28, 8, 0.5, "..o...o.");
    t.drum(Snare, 0.3, 0.05, 35, 1, 0.25, "........o.o.oxxx").drum(Snare, 0.3, 0.05, 55, 1, 0.25, "............oxxx");
    t
}

/// A waltz on the organ of a church nobody has been in for years.
fn organ() -> Tape {
    let mut t = Tape::new(96.0, 3.0, 48, 0.5, 21);
    t.room_size = 0.92;
    let pipes = Part::new(Organ, 0.17).side(0.1).room(0.4).gate(0.9);
    let left = Part::new(Flute, 0.12).side(-0.25).room(0.35).gate(0.7);
    let feet = Part::new(Pedal, 0.20).room(0.25).gate(0.9);
    let song = "d5 g5 bb5 | a5:.5 g5:.5 eb5:2 | c5 f5 a5 | g5:.5 f5:.5 d5:2 | bb4 eb5 g5 | eb5:.5 d5:.5 c5 eb5 | d5 f#4 a4 | g4:3 |";
    let chords = "- g3+bb3+d4 g3+bb3+d4 | - g3+c4+eb4 g3+c4+eb4 | - a3+c4+f4 a3+c4+f4 | - f3+bb3+d4 f3+bb3+d4 | - g3+bb3+eb4 g3+bb3+eb4 | - a3+c4+eb4 a3+c4+eb4 | - a3+c4+f#4 a3+c4+f#4 | - g3+bb3+d4 g3+bb3+d4 |";
    let deep = "g2:3 | c3:3 | f2:3 | bb2:3 | eb2:3 | a2:3 | d2:3 | g2:3 |";
    for bar in [0, 8, 24, 40] {
        t.play(pipes, bar, song).play(left, bar, chords).play(feet, bar, deep);
    }
    // In thirds and sixths the second time.
    let below = "bb4 bb4 d5 | c5:.5 c5:.5 c5:2 | a4 c5 c5 | bb4:.5 bb4:.5 bb4:2 | g4 bb4 bb4 | c5:.5 bb4:.5 a4 a4 | f#4 d4 f#4 | d4:3 |";
    t.play(pipes.loud(0.7), 8, below).play(pipes.loud(0.7), 40, below);
    let flute = Part::new(Flute, 0.24).side(0.3).room(0.5).echo(0.15).gate(0.85);
    t.play(flute, 16, "g4:.5 bb4:.5 eb5:.5 g5:.5 eb5:.5 bb4:.5 | f4:.5 bb4:.5 d5:.5 f5:.5 d5:.5 bb4:.5 | eb4:.5 g4:.5 c5:.5 eb5:.5 c5:.5 g4:.5 | d4:.5 g4:.5 bb4:.5 d5:.5 bb4:.5 g4:.5 | c5 eb5 g5 | g5 d5 bb4 | a4:.5 c#5:.5 e5:.5 g5:.5 e5:.5 c#5:.5 | d5:2 c5 |");
    t.play(left, 16, "eb3+g3+bb3:3 | d3+f3+bb3:3 | c3+eb3+g3:3 | bb2+d3+g3:3 | c3+eb3+g3:3 | bb2+d3+g3:3 | c#3+e3+a3:3 | c3+f#3+a3:3 |");
    t.play(feet.loud(0.8), 16, "eb2:3 | bb2:3 | c3:3 | g2:3 | c3:3 | g2:3 | a2:3 | d2:3 |");
    // Those who used to sing here.
    let dead = Part::new(Choir, 0.30).room(0.7);
    t.play(dead, 32, "g3+bb3+d4:3 | f3+a3+c4:3 | eb3+g3+bb3:3 | d3+f#3+a3:3 | g3+bb3+d4:3 | c3+g3+eb4:3 | d3+a3+f#4:3 | g3+bb3+d4:3 |");
    t.play(dead.loud(0.6), 40, "g3+bb3+d4:3 | g3+c4+eb4:3 | a3+c4+f4:3 | f3+bb3+d4:3 | g3+bb3+eb4:3 | a3+c4+eb4:3 | a3+c4+f#4:3 | g3+bb3+d4:3 |");
    t.play(pipes, 32, "g5:2 bb5 | a5:2 f5 | g5:2 eb5 | f#5:2 d5 | d5 g5 bb5 | c6:2 g5 | a5 f#5 c5 | g5:3 |");
    t.play(feet, 32, "g2:3 | f2:3 | eb2:3 | d2:3 | g2:3 | c3:3 | d2:3 | g2:3 |");
    let tower = Part::new(Bell, 0.20).side(-0.4).room(0.6);
    for bar in [0, 8, 24, 32, 40] {
        t.play(tower, bar, "g3:3 |");
    }
    t.play(tower.loud(0.8), 36, "g3:3 | -:3 | d3:3 |");
    t.drum(Heart, 0.4, 0.0, 32, 16, 1.0, "x . .").drum(Brush, 0.25, 0.3, 40, 8, 1.0, ". x x");
    t
}

/// The dead are up again, but in no hurry.
fn shamble() -> Tape {
    let mut t = Tape::new(84.0, 4.0, 32, 0.64, 22);
    t.room_size = 0.55;
    let bass = Part::new(Tuba, 0.36).room(0.12).gate(0.72);
    let walk = "a1 e2 a1 g1:.5 g#1:.5 | a1 c2 d2:.5 d#2:.5 e2 | d2 a1 d2 c2:.5 b1:.5 | a1 e2 a1 e1 | f1 c2 f1 a1 | e1 b1 e1 g#1 | a1 g1 f#1 f1 | e1 b1 e1 - |";
    let limp = "d2 a1 d2 f2 | a1 e2 a1 c2 | d2 a1 d2 f2 | a1 g1 f#1 g1 | f1 c2 f1 a1 | e1 b1 e1 g#1 | a1 e2 a1 g1 | e1 b1 e1 - |";
    t.play(bass, 0, walk).play(bass, 8, walk).play(bass, 16, limp).play(bass, 24, walk);
    let chords = "- c4+e4+g4:.5 -:.5 - c4+e4+g4:.5 -:.5 | - c4+e4+g4:.5 -:.5 - c4+e4+a4:.5 -:.5 | - c4+f4+a4:.5 -:.5 - c4+f4+a4:.5 -:.5 | - c4+e4+a4:.5 -:.5 - c4+e4+a4:.5 -:.5 | \
                  - c4+eb4+a4:.5 -:.5 - c4+eb4+a4:.5 -:.5 | - d4+e4+g#4:.5 -:.5 - d4+e4+g#4:.5 -:.5 | - c4+e4+a4:.5 -:.5 - c4+e4+a4:.5 -:.5 | - d4+g#4+b4:.5 -:.5 - d4+g#4+b4:.5 -:.5 |";
    let old_organ = Part::new(Flute, 0.17).side(-0.4).room(0.25);
    let bars = "- d4+f4+a4:.5 -:.5 - d4+f4+a4:.5 -:.5 | - c4+e4+a4:.5 -:.5 - c4+e4+a4:.5 -:.5 | - d4+f4+a4:.5 -:.5 - d4+f4+a4:.5 -:.5 | - c4+e4+a4:.5 -:.5 - c4+e4+a4:.5 -:.5 | \
                - c4+eb4+a4:.5 -:.5 - c4+eb4+a4:.5 -:.5 | - d4+e4+g#4:.5 -:.5 - d4+e4+g#4:.5 -:.5 | - c4+e4+a4:.5 -:.5 - c4+e4+a4:.5 -:.5 | - d4+g#4+b4:.5 -:.5 - d4+g#4+b4:.5 -:.5 |";
    t.play(old_organ, 0, chords).play(old_organ, 8, chords).play(old_organ, 16, bars).play(old_organ, 24, chords);
    let moan = Part::new(Theremin, 0.25).side(0.15).room(0.45).echo(0.12).gate(0.98);
    let song = "e5:2 -:.5 d#5:.5 e5 | c5:1.5 a4:.5 -:2 | f5:2 -:.5 e5:.5 d5 | c5:.5 d5:.5 c5:.5 a4:.5 -:2 | a4 c5 eb5:1.5 c5:.5 | b4 d5 g#4:2 | a4:3 - | e4 g#4 b4 d5 |";
    t.play(moan, 0, song).play(moan, 8, song).play(moan, 24, song);
    let ribs = Part::new(Bones, 0.33).side(0.35).room(0.25);
    // They answer whenever the tune takes a breath.
    let clatter = "-:4 | -:2 a4:.5 c5:.5 e5 | -:4 | -:2 a5:.5 e5:.5 c5 | -:4 | -:2 b4:.5 g#4:.5 e4 | -:2 e5:.5 c5:.5 a4 | -:4 |";
    t.play(ribs, 8, clatter).play(ribs, 24, clatter);
    t.play(ribs, 16, "d5:.5 f5:.5 a5:.5 f5:.5 d5:.5 -:.5 d5 | c5:.5 e5:.5 a5:.5 e5:.5 c5:.5 -:.5 c5 | d5:.5 f5:.5 a5:.5 d6:.5 c6:.5 a5:.5 f5 | e5 c5 a4 - | \
                    a5:.5 f5:.5 c5:.5 f5:.5 eb5:.5 c5:.5 a4 | g#4:.5 b4:.5 d5:.5 e5:.5 g#5 e5 | a5:.5 e5:.5 c5:.5 e5:.5 a4 - | e5 d5 b4 g#4 |");
    let dead = Part::new(Choir, 0.17).room(0.6);
    t.play(dead, 24, "a3+e4:8 | d3+a3:4 | a3+e4:4 | f3+c4:4 | e3+b3:4 | a3+c4:4 | e3+g#3:4 |");
    t.drum(Kick, 0.42, 0.0, 0, 32, 0.5, "x . . . x . . o").drum(Snap, 0.62, 0.25, 0, 32, 1.0, ". x . x");
    t.drum(Brush, 0.45, -0.3, 0, 32, 0.5, "x . x o x . x o").drum(Rim, 0.22, 0.6, 8, 24, 0.5, ". . . o . . x .");
    // One foot drags.
    t.drum(Tom(88.0), 0.30, -0.2, 16, 8, 0.5, "x . . o . . x .").drum(Snare, 0.2, 0.0, 31, 1, 0.5, ". . . . x o x x");
    t
}

/// Skeletons, a fiddle, and no neighbors who could complain.
fn bones() -> Tape {
    let mut t = Tape::new(168.0, 4.0, 64, 0.5, 23);
    t.room_size = 0.5;
    let ribs = Part::new(Bones, 0.36).side(0.15).room(0.25);
    let bass = Part::new(Tuba, 0.31).room(0.1).gate(0.6);
    let plucks = Part::new(Pizzicato, 0.48).side(-0.4).room(0.2).gate(0.35);
    let song = "d5:.5 f5:.5 a5:.5 f5:.5 d5:.5 f5:.5 a5 | d6:.5 c#6:.5 d6:.5 a5:.5 f5:.5 a5:.5 d5 | c#5:.5 e5:.5 g5:.5 e5:.5 c#5:.5 e5:.5 g5 | bb5:.5 a5:.5 g#5:.5 a5:.5 g5:.5 e5:.5 c#5 | \
                d5:.5 g5:.5 bb5:.5 g5:.5 d6:.5 bb5:.5 g5 | a5:.5 f5:.5 d5:.5 f5:.5 a5:.5 f5:.5 d5 | e5:.5 g5:.5 c#6:.5 bb5:.5 a5:.5 g5:.5 e5 | d5 a5 d5 - |";
    let hops = "d2 a2 d2 a2 | d2 a2 f2 a2 | a1 e2 a1 e2 | a1 e2 c#2 e2 | g1 d2 g1 d2 | d2 a2 d2 a2 | a1 e2 a1 c#2 | d2 a1 d2 - |";
    let chords = "- f4+a4 - f4+a4 | - f4+a4 - f4+a4 | - e4+g4 - e4+g4 | - e4+g4 - e4+g4 | - g4+bb4 - g4+bb4 | - f4+a4 - f4+a4 | - e4+g4 - e4+g4 | - f4+a4 f4+a4 - |";
    for bar in [0, 8, 32, 48] {
        t.play(ribs, bar, song).play(bass, bar, hops).play(plucks, bar, chords);
    }
    let fiddle = Part::new(Strings, 0.36).side(0.2).room(0.35).echo(0.1);
    let reel = "a5:1.5 g5:.5 f5 c5 | e5:.5 f5:.5 g5:.5 e5:.5 c5:2 | f5 a5 c6:1.5 a5:.5 | g5:.5 a5:.5 g5:.5 e5:.5 c#5:2 | d5 f5 a5 d6 | bb5:1.5 a5:.5 g5 d5 | e5:.5 g5:.5 a5:.5 c#6:.5 e6 c#6 | d6:2 -:2 |";
    let below = "f2 c3 a2 c3 | c2 g2 e2 g2 | f2 c3 a2 f2 | a2 e2 c#2 a1 | d2 a2 f2 a2 | g2 d2 bb1 d2 | a1 e2 c#2 e2 | d2 a1 d2 - |";
    let with_it = "- a4+c5 - a4+c5 | - g4+bb4 - g4+bb4 | - a4+c5 - a4+c5 | - e4+g4 - e4+g4 | - f4+a4 - f4+a4 | - g4+bb4 - g4+bb4 | - e4+g4 - e4+g4 | - f4+a4 f4+a4 - |";
    for bar in [16, 24, 56] {
        t.play(fiddle, bar, reel).play(bass, bar, below).play(plucks, bar, with_it);
    }
    // In the last of these the skeletons run along.
    t.arpeggio(ribs.loud(0.6), 24, &["f4+a4+c5", "e4+g4+c5", "f4+a4+c5", "e4+g4+a4", "f4+a4+d5", "g4+bb4+d5", "e4+a4+c#5", "f4+a4+d5"], 0.5, "02102010");
    t.play(fiddle.loud(0.7), 8, "d5:4 | f5:2 a5:2 | g5:4 | e5:2 c#5:2 | bb4:2 d5:2 | f5:4 | e5:2 g5:2 | f5:2 d5 - |");
    // Then they hear something, and listen.
    let sneaky = plucks.loud(1.1).side(-0.1);
    t.play(sneaky, 40, "d3 - a3 - | eb3 - bb3 - | d3 - a3 - | eb3 - bb3 - | g3 - d3 - | d3 - a3 - | e3 - g#3 - | a3! - a2! - |");
    let quiet = Part::new(MusicBox, 0.24).side(0.3).room(0.5);
    t.play(quiet, 40, "f5 a5 d6:2 | bb5 g5 eb5:2 | f5 a5 d6:2 | bb5:.5 c6:.5 bb5:.5 g5:.5 eb5:2 | g5 bb5 d6:2 | a5 f5 d5:2 | e5 g#5 b5 d6 | c#6:2 a5:2 |");
    let bell = Part::new(Bell, 0.15).side(-0.5).room(0.6);
    t.play(bell, 40, "d4:4 |").play(bell, 44, "d4:4 |").play(bell, 0, "d4:4 |");
    for (bar, bars) in [(0, 40), (48, 16)] {
        t.drum(Kick, 0.36, 0.0, bar, bars, 0.5, "x...x...").drum(Snare, 0.27, 0.1, bar, bars, 0.5, "..x...x...x...xo");
        t.drum(Hat, 0.21, 0.4, bar, bars, 0.5, "o.xoo.xo").drum(Rim, 0.12, -0.5, bar, bars, 0.5, "...o..x.");
    }
    t.drum(Rim, 0.15, -0.5, 40, 8, 0.5, "....x...").drum(Snare, 0.25, 0.1, 47, 1, 0.25, "........oooooxxx");
    t
}

/// Calm, strange and wide.
fn moons() -> Tape {
    let mut t = Tape::new(72.0, 4.0, 28, 0.5, 31);
    t.room_size = 0.95;
    t.echo_after = 0.75;
    let pad = Part::new(Pad(1300.0), 0.09).room(0.5);
    // Each chord is a third away from the last one, which is not how things go on Earth.
    let steps = [0, -4, 4, -5, 0, 3, -2];
    for (n, by) in steps.into_iter().enumerate() {
        let bar = n * 4;
        t.play_moved(pad, bar, by, "c3+g3+b3+e4:8 | c3+g3+d4+f#4:8 |");
        t.play_moved(Part::new(Triangle, 0.10).room(0.1), bar, by, "c2:3 g2 | c2:4 | c2:3 g2 | c2:2 e2:2 |");
        let voice = Part::new(Theremin, 0.14).side(-0.2).room(0.6).echo(0.3);
        if n % 2 == 0 {
            t.play_moved(voice, bar, by, "g4:3 f#4 | e4:4 | b4:3 a4 | f#4:4 |");
        } else {
            t.play_moved(voice, bar, by, "-:4 | e5:3 d5 | b4:4 | -:4 |");
        }
        // Whatever the glass plays fits the chord, but nobody knows what comes next.
        let mut dice = Dice::new(310 + n as u64);
        let glass = [["e5", "g5", "b5", "d6", "g4", "b4"], ["e5", "a5", "b5", "d6", "f#6", "b4"]];
        let mut line = Vec::new();
        for i in 0..32 {
            let is_heard = dice.unit() < if i % 4 == 0 { 0.55 } else { 0.22 };
            line.push(if is_heard { format!("{}:.5", glass[i / 16][dice.below(6)]) } else { "-:.5".into() });
        }
        t.play_moved(Part::new(Glass, 0.085).side(0.45).room(0.6).echo(0.5), bar, by, &line.join(" "));
        if n >= 2 {
            let run = Part::new(Pluck, 0.30).side(-0.5).room(0.35).echo(0.45);
            for k in 0..4 {
                t.play_moved(run, bar + k, by, ["e4:.5 g4:.5 b4:.5 e5:.5 d5:.5 b4:.5 d4:.5 e4:.5 |", "c4:.5 f#4:.5 b4:.5 d5:.5 e5:.5 d5:.5 b4:.5 a4:.5 |"][k / 2]);
            }
        }
        // Something lives in the ponds.
        let mut line = Vec::new();
        for _ in 0..32 {
            line.push(if dice.unit() < 0.16 { format!("{}:.5", ["d5", "e5", "a5", "b5"][dice.below(4)]) } else { "-:.5".into() });
        }
        t.play_moved(Part::new(Bubble, 0.12).side(if n % 2 == 0 { 0.6 } else { -0.6 }).room(0.5).echo(0.3), bar, by, &line.join(" "));
    }
    t.drum(Heart, 0.26, 0.0, 8, 20, 0.5, "x..o....").drum(Brush, 0.22, 0.4, 12, 16, 0.5, "....x...");
    t.wind(0.05, 500.0, 1900.0, 7.0);
    t
}

/// Something with seven legs dances. Its bars have seven halves of a beat.
fn legs() -> Tape {
    let mut t = Tape::new(126.0, 3.5, 56, 0.5, 32);
    t.room_size = 0.55;
    t.echo_after = 1.0;
    let bass = Part::new(Acid(900.0), 0.34).room(0.05).gate(0.8);
    let arp = Part::new(Pluck, 0.38).side(-0.4).room(0.25).echo(0.2);
    let lead = Part::new(Chip(0.3), 0.25).side(0.15).room(0.3).echo(0.25).gate(0.92);
    let glass = Part::new(Glass, 0.09).side(0.4).room(0.5).echo(0.25);
    let one = ["e4+g#4+b4", "e4+g#4+b4", "f4+a4+c5", "f4+a4+c5", "e4+g#4+b4", "d4+f4+a4", "f4+a4+c5", "e4+g#4+b4"];
    let two = ["a3+c4+e4", "g3+b3+d4", "f3+a3+c4", "e3+g#3+b3", "a3+c4+e4", "g3+b3+d4", "f3+a3+c4", "e3+g#3+b3"];
    let deep_one = ["e2", "e2", "f2", "f2", "e2", "d2", "f2", "e2"];
    let deep_two = ["a1", "g1", "f1", "e1", "a1", "g1", "f1", "e1"];
    let song = "b4 c5:.5 b4 g#4 | a4:.5 g#4:.5 f4:.5 e4:2 | a4 c5:.5 f5 e5 | d5:.5 c5:.5 a4:.5 c5:2 | b4 d5:.5 e5 g#5 | f5:.5 e5:.5 d5:.5 a4:2 | c5 b4:.5 a4 f4 | g#4:1.5 e4:2 |";
    let high = "e5:1.5 c5 a4 | d5:1.5 b4 g4 | c5:1.5 a4 f4 | g#4:1.5 b4:2 | a5:1.5 e5 c5 | g5:1.5 d5 b4 | f5 e5:.5 c5 a4 | e5:3.5 |";
    let walk = "0..0.0."; // two, three and two: that is where the feet come down
    t.arpeggio(bass, 0, &["e2"; 4], 0.5, walk).arpeggio(arp, 2, &["e4+g#4+b4"; 2], 0.5, "0120121");
    for bar in [4, 12, 36] {
        t.play(lead, bar, song).arpeggio(arp, bar, &one, 0.5, "0120121").arpeggio(bass, bar, &deep_one, 0.5, "0.00.01");
    }
    t.play_moved(glass, 12, 12, song).play_moved(glass, 36, 12, song);
    for bar in [20, 44] {
        t.play(lead, bar, high).arpeggio(arp, bar, &two, 0.25, "01230123012321").arpeggio(bass, bar, &deep_two, 0.5, "0.00.01");
        t.play(Part::new(Pad(1500.0), 0.08).room(0.4), bar, "a3+c4+e4:3.5 | g3+b3+d4:3.5 | f3+a3+c4:3.5 | e3+g#3+b3:3.5 | a3+c4+e4:3.5 | g3+b3+d4:3.5 | f3+a3+c4:3.5 | e3+g#3+b3:3.5 |");
    }
    // It stops and looks around.
    t.play(Part::new(Pad(1000.0), 0.075).room(0.5), 28, "e3+b3+e4:7 | f3+c4+f4:7 | e3+b3+e4:7 | d3+a3+f4:3.5 | e3+g#3+d4:3.5 |");
    t.play(Part::new(Theremin, 0.24).side(-0.2).room(0.6).echo(0.3), 28, "b4:1.5 c5:2 | b4:3.5 | a4:1.5 c5:2 | f5:3.5 | e5:1.5 d5:2 | b4:1.5 g#4:2 | a4:1.5 f4:2 | g#4:3.5 |");
    t.arpeggio(Part::new(Bubble, 0.13).side(0.5).room(0.5).echo(0.3), 28, &["e5+b4+g#5"; 8], 0.5, "0..1.2.");
    t.arpeggio(bass, 52, &["e2", "e2", "f2", "e2"], 0.5, walk).arpeggio(arp, 52, &["e4+g#4+b4", "e4+g#4+b4", "f4+a4+c5", "e4+g#4+b4"], 0.5, "0120121");
    for bar in [4, 12, 20, 36, 44] {
        t.drum(Kick, 0.42, 0.0, bar, 8, 0.5, "x..x...").drum(Snap, 0.55, 0.1, bar, 8, 0.5, ".....x.");
        t.drum(Hat, 0.25, 0.4, bar, 8, 0.25, "x.o.x.x.o.x.oo");
    }
    t.drum(Tom(130.0), 0.15, -0.4, 0, 56, 0.5, "x..x.x.x..x.xo").drum(Tom(196.0), 0.13, 0.45, 4, 24, 0.5, ".x..o.o").drum(Tom(196.0), 0.13, 0.45, 36, 20, 0.5, ".x..o.o");
    t.drum(Crash, 0.13, 0.3, 4, 1, 3.5, "x").drum(Crash, 0.13, 0.3, 20, 1, 3.5, "x").drum(Crash, 0.13, 0.3, 36, 1, 3.5, "x").drum(Crash, 0.13, 0.3, 44, 1, 3.5, "x");
    t
}

/// The eggs are about to open.
fn hatchery() -> Tape {
    let mut t = Tape::new(132.0, 4.0, 48, 0.5, 33);
    t.room_size = 0.5;
    let low = Part::new(Acid(700.0), 0.36).room(0.04).gate(0.75);
    let open = Part::new(Acid(2000.0), 0.32).room(0.06).gate(0.75);
    let one = ["f1+ab1+c2", "f1+ab1+c2", "db2+f2+ab2", "db2+f2+ab2", "f1+ab1+c2", "f1+ab1+c2", "gb1+bb1+db2", "gb1+bb1+db2"];
    let two = ["bb1+db2+f2", "f1+ab1+c2", "gb1+bb1+db2", "db2+f2+ab2", "bb1+db2+f2", "f1+ab1+c2", "c2+e2+g2", "c2+e2+g2"];
    let creep = "0.030.0300.30.23";
    t.arpeggio(low, 0, &one, 0.25, creep).arpeggio(low, 8, &one, 0.25, creep).arpeggio(open, 16, &one, 0.25, creep);
    t.arpeggio(open, 32, &two, 0.25, creep).arpeggio(open, 40, &one, 0.25, creep);
    let lead = Part::new(Chip(0.2), 0.29).side(0.1).room(0.35).echo(0.3).gate(0.92);
    let song = "f5:1.5 ab5:.5 g5 f5 | c5:4 | db5:1.5 f5:.5 eb5 db5 | ab4:4 | f5:1.5 ab5:.5 c6 bb5 | ab5:2 g5:2 | gb5:1.5 bb5:.5 ab5 gb5 | f5:4 |";
    t.play(lead, 8, song).play(lead, 16, song).play(lead, 40, song);
    let along = Part::new(Strings, 0.21).side(-0.35).room(0.4);
    let below = "c5:4 | ab4:2 g4:2 | ab4:4 | f4:2 eb4:2 | c5:4 | c5:2 bb4:2 | bb4:4 | db5:2 bb4:2 |";
    t.play(along, 16, below).play(along, 40, below);
    t.play(lead, 32, "bb5:2 db6:2 | c6:2 ab5:2 | bb5:2 gb5:2 | ab5:2 f5:2 | db6 bb5 f5:2 | c6 ab5 f5:2 | e5 g5 bb5:2 | c6:4 |");
    let pad = Part::new(Pad(1400.0), 0.07).room(0.4);
    t.play(pad, 32, "bb2+f3+db4:4 | f3+ab3+c4:4 | gb3+bb3+db4:4 | db3+ab3+f4:4 | bb2+f3+db4:4 | f3+ab3+c4:4 | c3+g3+bb3+e4:8 |");
    t.play(pad, 16, "f3+ab3+c4:8 | db3+ab3+f4:8 | f3+ab3+c4:8 | gb3+bb3+db4:8 |");
    // Only shells that crack, and something that breathes.
    t.play(pad.loud(1.5), 24, "f3+c4+f4:8 | gb3+db4+f4:8 | f3+c4+f4:8 | gb3+bb3+e4:4 | c3+g3+bb3+e4:4 |");
    t.arpeggio(Part::new(Bubble, 0.16).side(0.5).room(0.5).echo(0.35), 24, &["f4+c5+ab4"; 8], 0.25, "0..1....2.1....0");
    t.play(Part::new(Theremin, 0.21).side(-0.3).room(0.6).echo(0.3), 24, "c5:4 | ab4:2 f4:2 | db5:4 | bb4:2 gb4:2 | c5:2 f5:2 | ab5:3 g5 | gb5:2 bb4:2 | c5:2 e5:2 |");
    t.arpeggio(low.loud(0.7), 28, &["f1", "f1", "gb1", "c2"], 0.5, "00000000");
    let alarm = Part::new(Chip(0.5), 0.10).side(-0.5).room(0.4).echo(0.4).gate(0.5);
    t.arpeggio(alarm, 4, &["f5+gb5"; 4], 0.5, "0.1.....");
    for (bar, bars) in [(4, 20), (32, 16)] {
        t.drum(Kick, 0.42, 0.0, bar, bars, 0.5, "x.x.x.x.").drum(Open, 0.24, 0.3, bar, bars, 0.5, ".x.x.x.x");
        t.drum(Hat, 0.19, -0.35, bar, bars, 0.25, "xoooxoooxoooxooo");
    }
    for (bar, bars) in [(8, 16), (32, 16)] {
        t.drum(Snare, 0.36, 0.0, bar, bars, 1.0, ".x.x").drum(Tom(110.0), 0.13, -0.5, bar, bars, 0.25, "...x......x..x..");
    }
    t.drum(Heart, 0.6, 0.0, 24, 8, 0.5, "x o . . . . . .").drum(Snare, 0.24, 0.0, 31, 1, 0.25, "o.o.o.o.ooooxxxx");
    for bar in [8, 16, 32, 40] {
        t.drum(Crash, 0.16, 0.3, bar, 1, 4.0, "x");
    }
    t
}

/// The planet's own tune, but this time somebody has landed there and means to stay. For the first stage of the
/// co-op level.
fn landing() -> Tape {
    let mut t = Tape::new(118.0, 4.0, 48, 0.5, 41);
    t.room_size = 0.75;
    let bass = Part::new(Acid(800.0), 0.32).room(0.05).gate(0.75);
    let pluck = Part::new(Pluck, 0.30).side(-0.45).room(0.3).echo(0.35);
    let pad = Part::new(Pad(1400.0), 0.08).room(0.5);
    let voice = Part::new(Theremin, 0.20).side(-0.15).room(0.55).echo(0.3);
    let lead = Part::new(Chip(0.25), 0.25).side(0.15).room(0.3).echo(0.25).gate(0.92);
    let strings = Part::new(Strings, 0.20).side(-0.3).room(0.4);
    let glass = Part::new(Glass, 0.08).side(0.45).room(0.6).echo(0.45);
    let calm = ["c4+e4+g4", "c4+e4+g4", "b3+d4+g4", "a3+d4+f#4", "b3+e4+g4", "b3+d4+g4", "c4+e4+a4", "a3+d4+f#4"];
    let calm_deep = ["c2+g2+c3", "c2+g2+c3", "g1+d2+g2", "d2+a2+d3", "e2+b2+e3", "g1+d2+g2", "a1+e2+a2", "d2+a2+d3"];
    let bold = ["b3+e4+g4", "b3+e4+g4", "a3+d4+f#4", "a3+d4+f#4", "c4+e4+g4", "b3+d4+g4", "c4+e4+a4", "b3+d#4+f#4"];
    let bold_deep = ["e2+b2+e3", "e2+b2+e3", "d2+a2+d3", "d2+a2+d3", "c2+g2+c3", "g1+d2+g2", "a1+e2+a2", "b1+f#2+b2"];
    let wrong = ["b3+e4+g4", "c4+f4+a4", "b3+e4+g4", "c4+f4+a4", "a3+d4+f4", "c4+f4+a4", "c4+e4+a4", "b3+d#4+f#4"];
    let wrong_deep = ["e2+b2+e3", "f2+c3+f3", "e2+b2+e3", "f2+c3+f3", "d2+a2+d3", "f2+c3+f3", "a1+e2+a2", "b1+f#2+b2"];
    let moons = "g4:3 f#4 | e4:4 | b4:3 a4 | f#4:4 | e5:3 d5 | b4:4 | a4:2 c5:2 | a4:2 f#4:2 |";
    let march = "e5:1.5 b4:.5 g4 b4 | e5:1.5 f#5:.5 g5:2 | f#5:1.5 d5:.5 a4 d5 | f#5:3 - | g5:1.5 f#5:.5 e5 c5 | b4:2 g4:2 | a4 c5 e5 g5 | f#5:3 d#5 |";
    let walk = "0...0.0.1...0.2.";
    let hold = |t: &mut Tape, bar: usize, chords: &[&str], by: f32| {
        for (n, chord) in chords.iter().enumerate() {
            t.play(pad.loud(by), bar + n, &format!("{chord}:4 |"));
        }
    };

    // 0: engines still tick as they cool down.
    t.arpeggio(bass, 0, &["e2+b2+e3"; 4], 0.25, walk).arpeggio(glass, 0, &["e5+g5+b5"; 4], 0.5, "0..1..2.");
    hold(&mut t, 0, &bold[..1], 1.0);
    // 4: the moons rise, and then everybody marches below them.
    for (bar, by) in [(4, 1.0), (12, 1.15)] {
        t.arpeggio(bass, bar, &calm_deep, 0.25, walk).arpeggio(pluck, bar, &calm, 0.5, "01232101").play(voice.loud(by), bar, moons);
        hold(&mut t, bar, &calm, 1.0);
    }
    t.play_moved(lead.loud(0.6), 12, 12, moons).arpeggio(glass, 12, &calm, 0.5, "4..5..3.");
    // 20: a march of their own.
    t.arpeggio(bass, 20, &bold_deep, 0.25, walk).arpeggio(pluck, 20, &bold, 0.25, "0121232101212321").play(lead, 20, march);
    hold(&mut t, 20, &bold, 0.9);
    // 28: they are not alone.
    t.arpeggio(bass, 28, &wrong_deep, 0.25, "0.00..0.00..0.12").arpeggio(pluck.loud(0.8), 28, &wrong, 0.25, "0..1..2.0..1..2.");
    t.play(voice.loud(1.1), 28, "b4:4 | c5:3 b4 | b4:2 e5:2 | f5:4 | d5:3 e5 | f5:2 a5:2 | g5:2 e5:2 | f#5:2 d#5:2 |");
    t.arpeggio(Part::new(Bubble, 0.13).side(0.5).room(0.5).echo(0.35), 28, &wrong, 0.25, "..4...3.....5...");
    hold(&mut t, 28, &wrong, 1.0);
    // 36: and march on all the same.
    t.arpeggio(bass, 36, &bold_deep, 0.25, "0.000.0.1.000.2.").arpeggio(pluck, 36, &bold, 0.25, "0121232101212321").play(lead.loud(1.1), 36, march);
    t.play_moved(voice.loud(0.6), 36, 12, march).play(strings, 36, "g4:4 | b4:4 | a4:4 | d5:4 | e5:4 | d5:4 | c5:4 | b4:4 |");
    hold(&mut t, 36, &bold, 1.0);
    // 44: back to the ship.
    t.arpeggio(bass, 44, &["a1+e2+a2", "c2+g2+c3", "d2+a2+d3", "b1+f#2+b2"], 0.25, walk);
    t.play(strings.loud(1.1), 44, "e5:2 c5:2 | g5:2 e5:2 | f#5:2 a5:2 | f#5:2 d#5:2 |").arpeggio(glass, 44, &["a4+c5+e5", "c5+e5+g5", "d5+f#5+a5", "b4+d#5+f#5"], 0.5, "01234321");
    hold(&mut t, 44, &["c4+e4+a4", "c4+e4+g4", "a3+d4+f#4", "b3+d#4+f#4"], 1.0);

    t.drum(Heart, 0.5, 0.0, 0, 12, 0.5, "x...x...").drum(Brush, 0.24, 0.4, 4, 8, 0.5, ".o.o.o.o");
    for (bar, bars) in [(12, 16), (36, 11)] {
        t.drum(Kick, 0.40, 0.0, bar, bars, 0.5, "x..xx...").drum(Snare, 0.30, 0.05, bar, bars, 0.25, "....x..o....x.oo");
        t.drum(Hat, 0.20, -0.35, bar, bars, 0.25, "x.o.x.o.x.o.x.oo");
    }
    t.drum(Tom(82.0), 0.24, -0.2, 28, 8, 0.25, "x..x..x...x.x...").drum(Tom(123.0), 0.18, 0.3, 28, 8, 0.25, "..............xx").drum(Rim, 0.28, 0.4, 28, 8, 0.5, "..x...x.");
    t.drum(Snare, 0.28, 0.05, 35, 1, 0.25, "o...o...o.o.oxxx").drum(Snare, 0.26, 0.05, 47, 1, 0.25, "x..x..x.x.......");
    for bar in [12, 20, 36] {
        t.drum(Crash, 0.15, 0.3, bar, 1, 4.0, "x");
    }
    t.wind(0.04, 500.0, 1900.0, 6.0);
    t
}

/// Drops fall, and something answers them. Its bars have three beats, as one doesn't march in the dark.
fn into_the_cave() -> Tape {
    let mut t = Tape::new(138.0, 3.0, 64, 0.5, 42);
    t.room_size = 0.95;
    t.echo_after = 1.0;
    let bass = Part::new(Contrabass, 0.42).room(0.2);
    let growl = Part::new(Acid(600.0), 0.26).room(0.05).gate(0.7);
    let steps = Part::new(Pizzicato, 0.34).side(-0.35).room(0.4).echo(0.15);
    let shine = Part::new(Damped, 0.16).side(0.4).room(0.5).echo(0.3);
    let reed = Part::new(Clarinet, 0.26).side(0.1).room(0.45).echo(0.15);
    let voice = Part::new(Theremin, 0.18).side(-0.2).room(0.6).echo(0.3);
    let choir = Part::new(Choir, 0.12).room(0.7);
    let strings = Part::new(Strings, 0.18).side(0.25).room(0.45);
    let drops = Part::new(Bubble, 0.15).side(0.55).room(0.7).echo(0.5);
    let one = ["d4+f4+a4", "d4+f4+a4", "eb4+g4+bb4", "d4+f4+a4", "d4+f4+a4", "d4+g4+bb4", "c#4+e4+a4", "c#4+e4+a4"];
    let one_deep = ["d2+a2+d3", "d2+a2+f3", "eb2+bb2+eb3", "d2+a2+d3", "d2+a2+f3", "g1+d2+bb2", "a1+e2+c#3", "a1+e2+a2"];
    let two = ["d4+f4+bb4", "e4+g4+c5", "d4+f4+a4", "d4+f4+a4", "d4+f4+bb4", "e4+g4+c5", "c#4+e4+a4", "c#4+e4+a4"];
    let two_deep = ["bb1+f2+bb2", "c2+g2+c3", "d2+a2+d3", "d2+a2+f3", "bb1+f2+bb2", "c2+g2+c3", "a1+e2+a2", "a1+e2+c#3"];
    let creep = "a4:1.5 bb4:.5 a4 | f4:2 e4 | g4:1.5 a4:.5 bb4 | a4:3 | d5:1.5 c5:.5 a4 | bb4:2 g4 | e4 g4 bb4 | a4:3 |";
    let climb = "d5:1.5 f5:.5 d5 | e5:2 g5 | f5:1.5 e5:.5 d5 | a4:3 | bb4 d5 f5 | g5:2 e5 | c#5 e5 g5 | a5:3 |";
    let walk = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(bass, bar, deep, 0.5, "0.10.2").arpeggio(steps, bar, chords, 0.5, ".12.21");
    };
    let hold = |t: &mut Tape, bar: usize, part: Part, chords: &[&str]| {
        for (n, chord) in chords.iter().enumerate() {
            t.play(part, bar + n, &format!("{chord}:3 |"));
        }
    };

    // 0: steps, and drops.
    walk(&mut t, 0, &one, &one_deep);
    for bar in [0, 8, 32, 40] {
        let mut dice = Dice::new(420 + bar as u64);
        let line: Vec<String> = (0..48).map(|_| if dice.unit() < 0.2 { format!("{}:.5", ["d5", "f5", "a5", "d6"][dice.below(4)]) } else { "-:.5".into() }).collect();
        t.play(drops, bar, &line.join(" "));
    }
    // 8: whoever goes first whistles, not to be afraid.
    walk(&mut t, 8, &one, &one_deep);
    t.play(reed, 8, creep);
    // 16: it is whistled back.
    walk(&mut t, 16, &one, &one_deep);
    t.play(reed, 16, creep).play_moved(voice, 16, 12, creep).arpeggio(shine, 16, &one, 0.5, "345435");
    hold(&mut t, 16, choir, &one);
    // 24: run, then.
    walk(&mut t, 24, &two, &two_deep);
    t.play(strings.loud(1.3), 24, climb).arpeggio(shine, 24, &two, 0.25, "012321234321").arpeggio(growl, 24, &two_deep, 0.5, "0.00.0");
    hold(&mut t, 24, choir, &two);
    // 32: a hall. Nobody breathes, except one.
    t.play(choir.loud(1.4), 32, "d3+a3+d4:6 | eb3+bb3+eb4:6 | d3+a3+f4:6 | c#3+a3+e4:6 |").play(bass, 32, "d2:3 | - - a1 | eb2:3 | - - bb1 | d2:3 | - - a1 | a1:3 | a1 bb1 c#2 |");
    t.play(voice.loud(0.9), 32, "-:3 | a4:2 g#4 | bb4:3 | -:3 | d5:2 c#5 | a4:3 | g4:2 e4 | c#4:3 |");
    // 40: there are more of them.
    walk(&mut t, 40, &one, &one_deep);
    t.arpeggio(growl, 40, &one_deep, 0.5, "0.00.0").arpeggio(shine, 44, &one[4..], 0.25, "012321234321");
    // 48: everybody whistles.
    walk(&mut t, 48, &one, &one_deep);
    t.play_moved(voice.loud(1.1), 48, 12, creep).play(strings.loud(1.2), 48, creep).arpeggio(growl, 48, &one_deep, 0.5, "0.00.0").arpeggio(shine, 48, &one, 0.25, "345434543234");
    hold(&mut t, 48, choir, &one);
    // 56: there is light ahead.
    walk(&mut t, 56, &two, &two_deep);
    t.play(strings.loud(1.3), 56, climb).play(voice.loud(1.1), 56, climb).arpeggio(shine, 56, &two, 0.25, "012321234321").arpeggio(growl, 56, &two_deep, 0.5, "0.00.0");
    hold(&mut t, 56, choir.loud(1.1), &two);

    t.drum(Heart, 0.5, 0.0, 0, 64, 0.5, "x..o..").drum(Rim, 0.24, 0.5, 4, 28, 0.5, "..x..x");
    for (bar, bars) in [(24, 8), (44, 20)] {
        t.drum(Kick, 0.34, 0.0, bar, bars, 0.5, "x....x").drum(Tom(98.0), 0.24, -0.3, bar, bars, 0.25, "x.oox.oox.xx").drum(Snare, 0.24, 0.05, bar, bars, 0.5, "...x..").drum(Hat, 0.16, 0.4, bar, bars, 0.5, "xoxoxo");
    }
    t.drum(Tom(73.0), 0.26, 0.2, 40, 4, 0.25, "x.oox.......").drum(Snare, 0.24, 0.0, 31, 1, 0.25, "o.o.ooxxxxxx").drum(Snare, 0.24, 0.0, 47, 1, 0.25, "o.o.ooxxxxxx");
    t.drum(Crash, 0.13, 0.3, 24, 1, 3.0, "x").drum(Crash, 0.13, 0.3, 48, 1, 3.0, "x").drum(Crash, 0.13, 0.3, 56, 1, 3.0, "x");
    t.wind(0.05, 200.0, 800.0, 8.0);
    t
}

/// Whose eggs those in the hatchery are. It is as heavy as it sounds, and knows the tune of its children.
fn lair() -> Tape {
    let mut t = Tape::new(152.0, 4.0, 64, 0.5, 43);
    t.room_size = 0.7;
    let riff_part = Part::new(Acid(1500.0), 0.34).room(0.05).gate(0.8);
    let tuba = Part::new(Tuba, 0.28).room(0.25).gate(0.8);
    let choir = Part::new(Choir, 0.15).room(0.6);
    let brass = Part::new(Strings, 0.24).side(-0.25).room(0.4);
    let lead = Part::new(Chip(0.2), 0.27).side(0.15).room(0.3).echo(0.25).gate(0.92);
    let voice = Part::new(Theremin, 0.18).side(-0.2).room(0.5).echo(0.25);
    let bell = Part::new(Bell, 0.17).side(0.35).room(0.6);
    let sparks = Part::new(Pluck, 0.26).side(0.45).room(0.3).echo(0.2);
    let one = ["f3+ab3+c4", "f3+ab3+c4", "gb3+bb3+db4", "f3+ab3+c4", "f3+ab3+db4", "f3+ab3+db4", "gb3+bb3+db4", "e3+g3+c4"];
    let one_deep = ["f1", "f1", "gb1", "f1", "db2", "db2", "gb1", "c2"];
    let young = ["f3+ab3+c4", "f3+ab3+c4", "f3+ab3+db4", "f3+ab3+db4", "f3+ab3+c4", "f3+ab3+c4", "gb3+bb3+db4", "gb3+bb3+db4"];
    let young_deep = ["f1", "f1", "db2", "db2", "f1", "f1", "gb1", "gb1"];
    let last = ["f3+bb3+db4", "f3+ab3+c4", "gb3+bb3+db4", "f3+ab3+db4", "f3+bb3+db4", "f3+ab3+c4", "e3+g3+c4", "e3+g3+c4"];
    let last_deep = ["bb1", "f1", "gb1", "db2", "bb1", "f1", "c2", "c2"];
    let stomp = "f1:.5 f1:.5 ab1:.5 f1:.5 b1:.5 bb1:.5 ab1:.5 gb1:.5 | f1:.5 f1:.5 ab1:.5 f1:.5 gb1:.5 f1:.5 eb1:.5 e1:.5 |";
    let theme = "f4:3 gb4 | f4:2 c5:2 | db5:3 bb4 | c5:4 | db5:3 eb5 | f5:2 ab5:2 | gb5:2 bb5:2 | g5:2 e5:2 |";
    let children = "f5:1.5 ab5:.5 g5 f5 | c5:4 | db5:1.5 f5:.5 eb5 db5 | ab4:4 | f5:1.5 ab5:.5 c6 bb5 | ab5:2 g5:2 | gb5:1.5 bb5:.5 ab5 gb5 | f5:4 |";
    let fight = "f5:1.5 db5:.5 bb4 db5 | c5:1.5 ab4:.5 f4 ab4 | bb4:1.5 db5:.5 gb5 bb5 | ab5:2 f5:2 | bb5:1.5 ab5:.5 f5 db5 | c5 f5 ab5 c6 | bb5:2 g5:2 | e5 g5 c6:2 |";
    let gallop = "0.000.000.000.00";
    let hold = |t: &mut Tape, bar: usize, by: f32, chords: &[&str]| {
        for (n, chord) in chords.iter().enumerate() {
            t.play(choir.loud(by), bar + n, &format!("{chord}:4 |"));
        }
    };

    // 0: its steps.
    for bar in (0..8).step_by(2) {
        t.play(riff_part, bar, stomp).play(tuba, bar, stomp);
    }
    t.play(bell, 0, "f3:4 | -:4 | b3:4 | -:4 | f3:4 | -:4 | b3:4 | -:4 |").play(choir.loud(1.1), 4, "f3+c4:4 | gb3+c4:4 | f3+c4:4 | e3+bb3+c4:4 |");
    // 8: all of it.
    for (bar, by) in [(8, 1.0), (16, 1.1), (48, 1.15)] {
        t.arpeggio(riff_part, bar, &one_deep, 0.25, gallop).arpeggio(tuba, bar, &one_deep, 1.0, "0.00").play(brass.loud(by), bar, theme);
        hold(&mut t, bar, by, &one);
    }
    t.play_moved(lead.loud(0.8), 16, 12, "f4:3 gb4 | f4:2 c5:2 | db5:3 bb4 | c5:4 | db5:3 c5 | ab4:2 f5:2 | gb5:2 db5:2 | e5:2 c5:2 |").arpeggio(sparks, 16, &one, 0.25, "3454345434543454");
    // 24: the tune of the hatchery.
    t.arpeggio(riff_part, 24, &young_deep, 0.25, gallop).arpeggio(tuba, 24, &young_deep, 1.0, "0.00").play(lead, 24, children).arpeggio(sparks.loud(0.8), 24, &young, 0.25, "0121323101213231");
    hold(&mut t, 24, 0.8, &young);
    // 32: it stands still and looks at each of them.
    t.play(tuba.loud(1.1), 32, "f1:4 | -:2 gb1:2 | f1:4 | -:2 e1:2 | f1:4 | -:2 gb1:2 | gb1:4 | c2:2 c1:2 |");
    t.play(choir.loud(1.3), 32, "f3+c4+f4:8 | f3+db4+ab4:8 | f3+c4+ab4:8 | gb3+db4+bb4:4 | e3+c4+g4:4 |");
    t.play(bell, 32, "c5:2 ab4:2 | f4:4 | db5:2 ab4:2 | f4:4 | c5:2 f5:2 | ab5:4 | bb5:2 gb5:2 | g5:2 e5:2 |");
    t.play(voice, 36, "ab4:4 | c5:4 | db5:4 | c5:2 e5:2 |");
    t.arpeggio(riff_part.loud(0.7), 36, &["f1", "f1", "gb1", "c2"], 0.5, "00000000");
    // 40: now or never.
    for (bar, by) in [(40, 1.0), (56, 1.1)] {
        t.arpeggio(riff_part, bar, &last_deep, 0.25, gallop).arpeggio(tuba, bar, &last_deep, 1.0, "0.00").play(lead.loud(by), bar, fight).arpeggio(sparks, bar, &last, 0.25, "0123210123432101");
        hold(&mut t, bar, by, &last);
    }
    t.play_moved(voice, 56, 0, fight).play(brass, 56, "db5:4 | c5:4 | bb4:4 | db5:4 | f5:4 | f5:4 | e5:4 | g5:2 e5:2 |");
    t.play_moved(lead.loud(0.7), 48, 12, "-:4 | ab4 g4 f4 ab4 | -:4 | f4 g4 ab4 c5 | -:4 | db5 c5 ab4 f4 | -:4 | c5 e4 g4 c5 |");

    t.drum(Kick, 0.44, 0.0, 0, 4, 1.0, "x.x.").drum(Tom(55.0), 0.34, 0.0, 0, 8, 0.5, "x...x..x");
    for (bar, bars) in [(4, 28), (40, 24)] {
        t.drum(Kick, 0.42, 0.0, bar, bars, 0.25, "x.o.x.o.x.o.x.oo").drum(Snare, 0.38, 0.05, bar, bars, 0.25, "....x.......x...");
        t.drum(Hat, 0.20, -0.35, bar, bars, 0.5, "xoxoxoxo").drum(Tom(110.0), 0.16, 0.4, bar, bars, 0.25, "..........x..x.x");
    }
    t.drum(Tom(55.0), 0.42, 0.0, 32, 8, 0.5, "x..x....").drum(Tom(82.0), 0.28, 0.3, 36, 4, 0.25, "x...x...x.x.x.xx").drum(Snare, 0.32, 0.05, 39, 1, 0.25, "o.o.o.o.ooooxxxx");
    for bar in [4, 8, 16, 24, 40, 48, 56] {
        t.drum(Crash, 0.17, 0.3, bar, 1, 4.0, "x");
    }
    t
}
