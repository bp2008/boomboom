//! The songs of a factory that needs nobody: where everything arrives, where it is put together, and what thinks of it.

use crate::instruments::{Drum::*, Sound::*};
use crate::tape::{Part, Tape};
use crate::voyages::hold;

/// How far from the first chord the bass goes for each bar.
fn ride(t: &mut Tape, part: Part, bar: usize, steps: &[i32], riff: &str) {
    for (n, by) in steps.iter().enumerate() {
        t.play_moved(part, bar + n, *by, riff);
    }
}

/// Heavy doors, a crane somewhere above, and something on wheels that has not seen you yet.
pub fn loading_bay() -> Tape {
    let mut t = Tape::new(108.0, 4.0, 48, 0.5, 81);
    t.room_size = 0.85;
    let bass = Part::new(Acid(900.0), 0.26).room(0.08).gate(0.8);
    let stab = Part::new(Chip(0.5), 0.10).side(0.35).room(0.35).gate(0.45);
    let lead = Part::new(Chip(0.25), 0.15).side(-0.15).room(0.35).echo(0.25);
    let anvil = Part::new(Bell, 0.13).side(0.5).room(0.6);
    let far = Part::new(Pad(1100.0), 0.26).side(-0.2).room(0.6);
    let bones = Part::new(Bones, 0.20).side(-0.5).room(0.3);
    let one = ["d4+f4+a4", "d4+f4+a4", "bb3+d4+f4", "c4+e4+g4", "d4+f4+a4", "f4+a4+c5", "g3+bb3+d4", "a3+c#4+e4"];
    let one_steps = [0, 0, -4, -2, 0, 3, 5, -5];
    let two = ["g3+bb3+d4", "d4+f4+a4", "a3+c#4+e4", "d4+f4+a4", "g3+bb3+d4", "bb3+d4+f4", "b3+d4+e4+g#4", "a3+c#4+e4"];
    let two_steps = [5, 0, -5, 0, 5, -4, 2, -5];
    let riff = "d2:.5 d2:.25 d3:.25 d2:.5 d2:.25 a2:.25 d2:.5 d2:.25 c3:.25 d3:.25 c3:.25 a2:.5 |";
    let tune = "d5:1.5 a4:.5 d5:.5 e5:.5 f5 | e5:.5 d5:.5 a4:3 | bb4:1.5 d5:.5 f5 a5 | g5:1.5 f5:.5 e5:2 | d5:1.5 a4:.5 d5:.5 e5:.5 f5 | a5:.5 g5:.5 c5:3 | bb5:1.5 a5:.5 g5 d5 | c#5:2 e5 a4 |";
    let answer = "g5:2 bb5 a5 | f5:3 d5 | e5:2 g5 f5 | d5:4 | g5:2 d6 c6 | bb5:2 a5 f5 | g#5:2 b5 e5 | a5:4 |";

    // The machines are on, and nobody is there.
    hold(&mut t, far, 0, 4, &one[..4]);
    ride(&mut t, bass.loud(0.7), 0, &one_steps[..4], "d2:.5 d2:.25 d2:.25 -:3 |");
    t.play(anvil, 0, "d5:4 | -:4 | d5:2 a4:2 | -:4 |");
    ride(&mut t, bass, 4, &one_steps, riff);
    t.arpeggio(stab, 4, &one, 0.5, ".0...1.0").arpeggio(stab, 4, &one, 0.5, ".1...2.1");
    ride(&mut t, bass, 12, &one_steps, riff);
    t.play(lead, 12, tune).arpeggio(stab, 12, &one, 0.5, ".0...1.0").arpeggio(stab, 12, &one, 0.5, ".1...2.1").play(anvil, 12, "d5:4 | -:4 | bb4:4 | c5:4 | d5:4 | -:4 | g4:4 | a4:4 |");
    ride(&mut t, bass, 20, &two_steps, riff);
    hold(&mut t, far, 20, 4, &two);
    t.play(lead, 20, answer).arpeggio(bones, 20, &two, 0.25, "0.1.2.1.0.1.2.10");
    // 28: a ram comes out of the wall, and goes back.
    for n in 0..4 {
        let (low, high) = [("d2", "d4+g#4"), ("eb2", "eb4+a4"), ("e2", "e4+bb4"), ("f2", "f4+b4")][n];
        t.play(bass.loud(1.2), 28 + 2 * n, &format!("{low}:.5 -:.5 {low}:.5 -:.5 {low}:.25 {low}:.25 -:1.5 | -:4 |"));
        t.play(far, 28 + 2 * n, &format!("{high}:4 | {high}:4 |")).play(anvil, 28 + 2 * n, &format!("-:3 {high} | -:4 |")).play(bones, 28 + 2 * n, &format!("-:4 | {high}:.5 {high}:.5 {high}:.5 -:.5 {high}:.25 {high}:.25 {high}:.5 {high} |"));
    }
    ride(&mut t, bass, 36, &one_steps, riff);
    hold(&mut t, far, 36, 4, &one);
    t.play(lead.loud(1.1), 36, tune).play_moved(lead.loud(0.55), 36, -12, tune).arpeggio(bones, 36, &one, 0.25, "0.1.2.1.0.1.2.10").arpeggio(stab, 36, &one, 0.5, ".1...2.1");
    ride(&mut t, bass, 44, &[5, -4, 2, -5], riff);
    t.play(lead, 44, "bb5:1.5 a5:.5 g5 d5 | f5:1.5 g5:.5 a5 bb5 | b5:2 g#5 e5 | a5:3 - |").play(far, 44, "g4+bb4+d5:4 | f4+bb4+d5:4 | e4+g#4+d5:4 | e4+a4+c#5:4 |").play(anvil, 44, "g4:4 | bb4:4 | e5:4 | a4:2 a5:2 |");

    // A press, and what comes out of it.
    t.drum(Kick, 0.34, 0.0, 0, 4, 1.0, "x...").drum(Rim, 0.13, 0.5, 2, 2, 0.25, "..x...x...x.x.x.");
    for (bar, bars) in [(4, 24), (36, 12)] {
        t.drum(Kick, 0.40, 0.0, bar, bars, 0.5, "x..xx...").drum(Snare, 0.27, 0.05, bar, bars, 1.0, ".x.x").drum(Hat, 0.11, -0.35, bar, bars, 0.25, "xooxxooxxooxxoxx");
    }
    for (bar, bars) in [(12, 16), (36, 12)] {
        t.drum(Rim, 0.16, 0.55, bar, bars, 0.25, "...x..x....x..xx").drum(Tom(74.0), 0.24, -0.3, bar, bars, 0.5, "......xo");
    }
    t.drum(Kick, 0.5, 0.0, 28, 8, 0.5, "x.x.xx..").drum(Tom(62.0), 0.34, 0.2, 28, 8, 0.5, "x.x.xx..").drum(Snare, 0.24, 0.0, 35, 1, 0.25, "....o.o.ooooxxxx");
    for bar in [4, 12, 20, 28, 32, 36, 44] {
        t.drum(Crash, 0.14, 0.35, bar, 1, 4.0, "x");
    }
    t
}

/// Everybody does one thing, again and again, and it all fits together.
pub fn assembly_line() -> Tape {
    let mut t = Tape::new(138.0, 4.0, 56, 0.5, 82);
    t.room_size = 0.5;
    let bass = Part::new(Triangle, 0.36).room(0.05).gate(0.7);
    let grit = Part::new(Acid(700.0), 0.13).room(0.05).gate(0.6);
    let left = Part::new(Damped, 0.21).side(-0.6).room(0.2);
    let right = Part::new(Bones, 0.21).side(0.6).room(0.2);
    let lead = Part::new(Chip(0.12), 0.15).side(0.1).room(0.3).echo(0.18);
    let pipe = Part::new(Flute, 0.25).side(-0.2).room(0.35);
    let glass = Part::new(Glass, 0.14).side(0.4).room(0.5).echo(0.2);
    let wide = Part::new(Strings, 0.22).room(0.4);
    let one = ["e4+g4+b4", "e4+g4+b4", "c4+e4+g4", "d4+f#4+a4", "e4+g4+b4", "g4+b4+d5", "a3+c#4+e4", "b3+d#4+f#4"];
    let one_steps = [0, 0, -4, -2, 0, 3, 5, -5];
    let two = ["c4+e4+g4", "d4+f#4+a4", "b3+d4+f#4", "e4+g4+b4", "c4+e4+g4", "d4+f#4+a4", "g4+b4+d5", "b3+d#4+f#4"];
    let two_steps = [-4, -2, -5, 0, -4, -2, 3, -5];
    let step = "e2:.5 e3:.5 e2:.5 e3:.5 e2:.5 e3:.5 b2:.5 e3:.5 |";
    let tune = "e5:.5 g5:.5 b5 a5:.5 g5:.5 e5 | f#5:.5 g5:.5 f#5 d5 b4 | c5:.5 e5:.5 g5 e6:.5 d6:.5 b5 | a5:2 f#5 d5 | e5:.5 g5:.5 b5 a5:.5 b5:.5 d6 | b5:1.5 a5:.5 g5:2 | a5:.5 b5:.5 c#6 a5 e5 | d#5 f#5 b5:2 |";
    let sing = "g5:3 e5 | a5:3 f#5 | b5:2 d6 b5 | g5:4 | g5:2 c6:2 | d6:2 a5:2 | b5:2 g5:2 | f#5:2 d#5:2 |";
    // Two of them share every chord between them.
    let share = |t: &mut Tape, bar: usize, chords: &[&str]| {
        t.arpeggio(left, bar, chords, 0.25, "0.12.0.1.20.1.2.").arpeggio(right, bar, chords, 0.25, ".3.0.2.3..1.3.21");
    };

    // One after the other is switched on.
    t.arpeggio(left, 0, &one[..4], 0.25, "0.12.0.1.20.1.2.").arpeggio(right, 2, &one[2..4], 0.25, ".3.0.2.3..1.3.21");
    share(&mut t, 4, &one[..4]);
    ride(&mut t, bass, 4, &one_steps[..4], step);
    for bar in [8, 16] {
        share(&mut t, bar, &one);
        ride(&mut t, bass, bar, &one_steps, step);
        t.play(lead, bar, tune);
    }
    ride(&mut t, grit, 16, &one_steps, step);
    t.play_moved(glass, 16, 12, "e4:4 | f#4:4 | g4:4 | a4:4 | b4:4 | b4:4 | c#5:4 | d#5:4 |");
    share(&mut t, 24, &two);
    ride(&mut t, bass, 24, &two_steps, step);
    t.play(pipe, 24, sing);
    hold(&mut t, wide, 24, 4, &two);
    // 32: the gates. On, off, on, off.
    for (n, (low, chord)) in [("e2", "e4+a#4"), ("e2", "e4+b4"), ("f2", "f4+b4"), ("f2", "f4+c5"), ("f#2", "f#4+c5"), ("f#2", "f#4+c#5"), ("g2", "g4+c#5"), ("b2", "a4+d#5")].into_iter().enumerate() {
        let (a, b) = if n % 2 == 0 { (left, right) } else { (right, left) };
        t.play(a.loud(1.2), 32 + n, &format!("{chord}:.25 {chord}:.25 -:.5 {chord}:.25 {chord}:.25 -:.5 {chord}:.5 -:1.5 |"));
        t.play(b, 32 + n, &format!("-:3 {chord}:.25 {chord}:.25 {chord}:.5 |")).play(grit.loud(1.5), 32 + n, &format!("{low}:.5 {low}:.5 -:1 {low}:.5 -:1.5 |")).play(bass, 32 + n, &format!("{low}:3 - |"));
    }
    t.play(glass, 32, "e6:4 | -:4 | f6:4 | -:4 | f#6:4 | -:4 | g6:2 g6:2 | a6 a6 a6 a6 |");
    share(&mut t, 40, &two);
    ride(&mut t, bass, 40, &two_steps, step);
    ride(&mut t, grit, 40, &two_steps, step);
    t.play(pipe.loud(1.1), 40, sing).play(lead.loud(0.8), 40, sing);
    hold(&mut t, wide, 40, 4, &two);
    share(&mut t, 48, &one);
    ride(&mut t, bass, 48, &one_steps, step);
    ride(&mut t, grit, 48, &one_steps, step);
    t.play(lead, 48, tune).play_moved(pipe, 48, 0, tune);
    hold(&mut t, wide.loud(0.8), 48, 4, &one);

    t.drum(Hat, 0.11, 0.3, 0, 8, 0.25, "x.o.x.o.x.o.x.oo").drum(Rim, 0.15, -0.5, 2, 6, 0.25, "x..x..x...x.x...");
    for (bar, bars) in [(8, 24), (40, 16)] {
        t.drum(Kick, 0.36, 0.0, bar, bars, 1.0, "xxxx").drum(Snap, 0.22, 0.1, bar, bars, 1.0, ".x.x").drum(Hat, 0.12, 0.3, bar, bars, 0.25, "o.x.o.x.o.x.o.xo").drum(Rim, 0.15, -0.5, bar, bars, 0.25, "x..x..x...x.x...");
    }
    for (bar, bars) in [(16, 16), (40, 16)] {
        t.drum(Tom(150.0), 0.15, 0.5, bar, bars, 0.25, "..x.......x..x..").drum(Open, 0.10, 0.35, bar, bars, 0.5, ".x.x.x.x");
    }
    t.drum(Kick, 0.42, 0.0, 32, 8, 0.5, "xx..x...").drum(Snare, 0.18, 0.1, 32, 7, 0.5, "......xx").drum(Snare, 0.22, 0.0, 39, 1, 0.25, "o.o.o.o.ooooxxxx");
    for bar in [8, 24, 40, 48] {
        t.drum(Crash, 0.13, 0.3, bar, 1, 4.0, "x");
    }
    t
}

/// It has one eye, four mouths, and no doubts.
pub fn core() -> Tape {
    let mut t = Tape::new(154.0, 4.0, 64, 0.5, 83);
    t.room_size = 0.9;
    let bass = Part::new(Acid(1300.0), 0.27).room(0.06).gate(0.75);
    let deep = Part::new(Tuba, 0.27).room(0.2);
    let choir = Part::new(Choir, 0.25).room(0.55);
    let lead = Part::new(Organ, 0.21).side(-0.15).room(0.4);
    let chip = Part::new(Chip(0.25), 0.12).side(0.3).room(0.3).echo(0.15);
    let wave = Part::new(Theremin, 0.17).side(0.1).room(0.6);
    let anvil = Part::new(Bell, 0.13).side(0.45).room(0.6);
    let run = Part::new(Chip(0.12), 0.085).side(-0.5).room(0.25);
    let one = ["c4+eb4+g4", "db4+f4+ab4", "c4+eb4+g4", "bb3+db4+f4", "ab3+c4+eb4", "f3+ab3+c4", "db4+f4+ab4", "g3+b3+f4"];
    let one_steps = [0, 1, 0, -2, -4, 5, 1, -5];
    let two = ["f3+ab3+c4", "c4+eb4+g4", "db4+f4+ab4", "ab3+c4+eb4", "f3+ab3+c4", "bb3+db4+f4", "d4+f4+ab4", "g3+b3+f4"];
    let two_steps = [5, 0, 1, -4, 5, -2, 2, -5];
    let gallop = "c2:.5 c2:.25 c2:.25 c2:.5 c2:.25 c3:.25 c2:.5 c2:.25 c2:.25 g2:.5 c2:.25 c3:.25 |";
    let tune = "c5:1.5 db5:.5 c5 g4 | ab4:1.5 bb4:.5 ab4 f4 | g4 c5 eb5 g5 | f5:2 db5:2 | eb5:1.5 f5:.5 eb5 c5 | ab5:1.5 g5:.5 f5 c5 | db5 f5 ab5 db6 | b5:3 g5 |";
    let answer = "g5:1.5 ab5:.5 g5 eb5 | f5:1.5 ab5:.5 db6 ab5 | g5 eb5 c6 g5 | bb5:2 f5:2 | ab5:1.5 bb5:.5 c6 eb6 | c6:1.5 bb5:.5 ab5 f5 | ab5 f5 db5 ab5 | g5 b5 d6 f6 |";
    let cry = "c6:3 ab5 | g5:3 eb5 | f5:2 ab5:2 | eb5:3 g5 | ab5:2 c6:2 | db6:3 bb5 | d6:2 ab5:2 | b5:4 |";

    // An eye opens.
    t.play(deep, 0, "c2:4 | c2:4 | db2:4 | b1:4 |").play(wave, 0, "c5:4 | f#5:4 | f5:4 | g5:4 |").play(anvil, 0, "c5:2 c5:2 | c5:2 c5:2 | db5:2 db5:2 | b4 b4 b4 b4 |");
    ride(&mut t, bass, 4, &[0, 0, 1, -1], gallop);
    t.play(choir, 4, "c4+g4:4 | c4+f#4:4 | db4+ab4:4 | b3+f4:4 |");
    ride(&mut t, bass, 8, &one_steps, gallop);
    hold(&mut t, choir, 8, 4, &one);
    t.play(lead, 8, tune);
    ride(&mut t, bass, 16, &one_steps, gallop);
    hold(&mut t, choir, 16, 4, &one);
    t.play(lead, 16, answer).play(chip, 16, tune).arpeggio(run, 16, &one, 0.25, "0123432101234321");
    ride(&mut t, bass, 24, &two_steps, gallop);
    hold(&mut t, choir.loud(1.15), 24, 4, &two);
    t.play(wave.loud(1.2), 24, cry).arpeggio(run, 24, &two, 0.25, "0123432101234321").play_moved(deep, 24, 0, "f2:4 | c2:4 | db2:4 | ab1:4 | f2:4 | bb1:4 | d2:4 | g1:4 |");
    // 32: it chews. Half as fast, and something goes off in there.
    t.play(deep.loud(1.2), 32, "c2:1.5 c2:.5 -:2 | db2:1.5 db2:.5 -:2 | c2:1.5 c2:.5 -:2 | b1:1.5 b1:.5 -:2 | c2:1.5 c2:.5 -:2 | eb2:1.5 eb2:.5 -:2 | f#2:1.5 f#2:.5 -:2 | g2 g2 g2:.5 g2:.5 g2 |");
    t.play(anvil, 32, "-:2 c5+f#5:2 | -:2 db5+g5:2 | -:2 c5+f#5:2 | -:2 b4+f5:2 | -:2 c5+f#5:2 | -:2 eb5+a5:2 | -:2 f#5+c6:2 | g5 g5 g5 g5 |").play(wave, 32, "g5:4 | ab5:4 | f#5:4 | f5:4 | g5:4 | a5:4 | c6:4 | b5:4 |");
    t.arpeggio(run.loud(1.2), 36, &["c4+eb4+f#4", "eb4+f#4+a4", "f#4+a4+c5", "g4+b4+d5+f5"], 0.25, "0123012301230123");
    ride(&mut t, bass, 40, &two_steps, gallop);
    hold(&mut t, choir.loud(1.15), 40, 4, &two);
    t.play(wave.loud(1.2), 40, cry).play_moved(lead.loud(0.8), 40, -12, cry).arpeggio(run, 40, &two, 0.25, "0123432101234321");
    ride(&mut t, bass, 48, &one_steps, gallop);
    hold(&mut t, choir, 48, 4, &one);
    t.play(lead, 48, tune).play(chip, 48, tune).play_moved(deep, 48, -12, tune);
    ride(&mut t, bass, 56, &one_steps, gallop);
    hold(&mut t, choir, 56, 4, &one);
    t.play(lead.loud(1.1), 56, answer).play(chip, 56, answer).arpeggio(run, 56, &one, 0.25, "0123432101234321").play(anvil, 56, "c5:4 | db5:4 | c5:4 | bb4:4 | ab4:4 | f5:4 | db5:4 | g4:2 g5:2 |");

    t.drum(Heart, 0.6, 0.0, 0, 4, 1.0, "xoxo").drum(Kick, 0.38, 0.0, 4, 4, 1.0, "xxxx").drum(Snare, 0.22, 0.0, 7, 1, 0.25, "o...o...o.o.oxxx");
    for (bar, bars) in [(8, 24), (40, 24)] {
        t.drum(Kick, 0.42, 0.0, bar, bars, 0.25, "x..xx...x..xx..x").drum(Snare, 0.30, 0.05, bar, bars, 1.0, ".x.x").drum(Hat, 0.12, -0.35, bar, bars, 0.5, "xoxoxoxo");
    }
    for (bar, bars) in [(24, 8), (40, 24)] {
        t.drum(Tom(68.0), 0.26, -0.35, bar, bars, 0.25, "x.....x...x..x..").drum(Rim, 0.15, 0.5, bar, bars, 0.25, "..x...x...x...xx");
    }
    t.drum(Kick, 0.55, 0.0, 32, 8, 0.5, "x..x....").drum(Tom(52.0), 0.42, 0.1, 32, 8, 0.5, "x..x....").drum(Snare, 0.20, 0.0, 36, 3, 0.5, "....x...").drum(Snare, 0.28, 0.0, 39, 1, 0.25, "o.o.o.o.xxxxxxxx");
    for bar in [4, 8, 16, 24, 32, 40, 48, 56] {
        t.drum(Crash, 0.16, 0.3, bar, 1, 4.0, "x");
    }
    t
}
