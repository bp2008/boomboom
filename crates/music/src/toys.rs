//! The songs of a child's bedroom: a desk at night, a railway on the carpet, and what lives in the toy box.

use crate::instruments::{Drum::*, Sound::*};
use crate::tape::{Part, Tape};
use crate::voyages::hold;

/// On tiptoe between the pencils, with a cat behind the monitor. Somebody types.
pub fn bedtime() -> Tape {
    let mut t = Tape::new(118.0, 4.0, 42, 0.64, 71);
    t.room_size = 0.5;
    let bass = Part::new(Pizzicato, 0.42).room(0.12);
    let chops = Part::new(Damped, 0.17).side(0.45).room(0.25);
    let lead = Part::new(Clarinet, 0.31).side(-0.2).room(0.3);
    let bones = Part::new(Bones, 0.24).side(0.35).room(0.25);
    let box_ = Part::new(MusicBox, 0.17).side(-0.4).room(0.45).echo(0.2);
    let purr = Part::new(Strings, 0.19).side(0.15).room(0.4);
    let one = ["a3+c4+e4", "a3+c4+e4", "d4+f4+a4", "a3+c4+e4", "f3+a3+c4", "b3+d4+f4", "e3+g#3+d4", "e3+g#3+d4"];
    let one_deep = "a2 c3 e3 f#3 | g3 f#3 e3 c3 | d3 f3 a3 f3 | a2 g3 e3 c3 | f2 a2 c3 d3 | b2 d3 f3 d3 | e2 g#2 b2 d3 | e3 d3 b2 g#2 |";
    let two = ["c4+e4+g4", "b3+e4+g#4", "a3+c4+e4", "g3+bb3+e4", "f3+a3+c4", "f3+ab3+c4", "e3+g3+c4", "e3+g#3+d4"];
    let two_deep = "c3 e3 g3 e3 | b2 e3 g#3 e3 | a2 c3 e3 c3 | g2 c3 e3 bb2 | f2 a2 c3 a2 | f2 ab2 c3 ab2 | g2 c3 e3 g3 | e3 d3 b2 g#2 |";
    let creep = "-:.5 e5:.5 a5 g#5:.5 a5:.5 - | -:.5 c5:.5 e5 eb5:.5 e5:.5 - | f5:.5 e5:.5 d5 a4:.5 d5:.5 f5 | e5:3 - | -:.5 a5:.5 c6 b5:.5 a5:.5 f5 | d5:.5 f5:.5 g#5 f5 d5 | e5:.5 d5:.5 b4 g#4 b4 | e5:2 - - |";
    let dream = "g5:2 e5 c5 | b4:2 g#4:.5 b4:.5 e5 | a5:2 e5 c5 | bb4:3 c5:.5 e5:.5 | a5:1.5 g5:.5 f5 c5 | ab5:1.5 g5:.5 f5 c5 | e5 g5 c6 e6 | d6:2 b5 g#5 |";
    let walk = |t: &mut Tape, bar: usize, chords: &[&str], deep: &str| {
        t.play(bass, bar, deep).arpeggio(chops, bar, chords, 0.5, "..01..01").arpeggio(chops.loud(0.8), bar, chords, 0.5, "..23..2.");
    };

    // Two bars of a clock, and of somebody who holds their breath.
    t.play(bass, 0, "a2 - e2 - | a2 - e2 g#2 |").play(box_, 0, "e6:.5 -:.5 c6:.5 -:.5 a5:.5 -:.5 c6:.5 -:.5 | e6:.5 -:.5 f6:.5 -:.5 e6 - |");
    walk(&mut t, 2, &one, one_deep);
    t.play(lead, 2, creep);
    walk(&mut t, 10, &one, one_deep);
    t.play(lead, 10, creep).play_moved(bones, 10, 0, creep);
    walk(&mut t, 18, &two, two_deep);
    t.play(box_.loud(1.2), 18, dream).play(purr, 18, "e4:4 | e4:4 | c4:4 | c4:4 | c4:4 | c4:4 | c4:4 | b3:4 |").arpeggio(bones.loud(0.7), 18, &two, 0.5, "0.12.21.");
    // 26: two yellow eyes. Nobody moves.
    hold(&mut t, purr.loud(1.2), 26, 4, &["d3+f3+b3", "d3+f3+b3", "c3+e3+a3", "c3+e3+a3", "b2+d3+g#3", "b2+d3+g#3", "e3+g#3+d4", "e3+g#3+d4"]);
    t.play(bass.loud(1.1), 26, "b1 - - b1 | - - f2 - | a1 - - a1 | - - e2 - | g#1 - - g#1 | - - d2 - | e2 e2:.5 e2:.5 e2 - | e2:.5 e2:.5 g#2:.5 b2:.5 d3 e3 |");
    t.play(lead, 26, "-:4 | b4:.5 c5:.5 b4 f4:2 | -:4 | a4:.5 b4:.5 a4 e4:2 | -:4 | g#4:.5 a4:.5 g#4 d4:2 | -:4 | e4:.5 g#4:.5 b4:.5 d5:.5 g#5 - |").play(box_, 26, "f6 - - - | -:4 | e6 - - - | -:4 | d6 - - - | -:4 | -:4 | -:4 |");
    walk(&mut t, 34, &one, one_deep);
    t.play(lead.loud(1.1), 34, creep).play_moved(bones, 34, 0, creep).play(purr, 34, "c4:4 | e4:4 | f4:4 | e4:4 | c4:4 | d4:4 | b3:4 | d4:4 |").arpeggio(box_, 34, &one, 0.5, "3.5.4.5.");

    for (bar, bars) in [(2, 24), (34, 8)] {
        t.drum(Brush, 0.20, 0.2, bar, bars, 0.5, "x.xox.xo").drum(Snap, 0.15, -0.3, bar, bars, 1.0, ".x.x").drum(Kick, 0.24, 0.0, bar, bars, 1.0, "x.o.");
    }
    // The keys of a keyboard, far too large.
    for (bar, bars) in [(10, 8), (18, 8), (34, 8)] {
        t.drum(Rim, 0.15, 0.55, bar, bars, 0.25, "x.oox..ox.x.oo.x").drum(Rim, 0.12, -0.55, bar, bars, 0.25, "..x..o.x.o.x...o");
    }
    t.drum(Rim, 0.16, 0.5, 0, 2, 1.0, "xoxo").drum(Heart, 0.42, 0.0, 26, 8, 0.5, "x.o.....").drum(Rim, 0.14, 0.5, 26, 8, 1.0, "xoxo").drum(Crash, 0.10, 0.3, 34, 1, 4.0, "x");
    t
}

/// The carpet line runs on time, all day, in a circle.
pub fn carpet_line() -> Tape {
    let mut t = Tape::new(144.0, 4.0, 52, 0.5, 72);
    t.room_size = 0.45;
    let tuba = Part::new(Tuba, 0.29).room(0.12).gate(0.7);
    let chops = Part::new(Pluck, 0.18).side(0.4).room(0.15).gate(0.5);
    let bones = Part::new(Bones, 0.28).side(-0.35).room(0.2);
    let pipe = Part::new(Flute, 0.32).side(0.15).room(0.3).echo(0.12);
    let box_ = Part::new(Damped, 0.20).side(-0.5).room(0.3);
    let horn = Part::new(Clarinet, 0.24).side(0.35).room(0.3);
    let wide = Part::new(Strings, 0.22).side(-0.1).room(0.4);
    let one = ["c4+e4+g4", "c4+e4+g4", "f4+a4+c5", "c4+e4+g4", "a3+c4+e4", "d4+f4+a4", "g3+b3+d4", "g3+b3+f4"];
    let one_deep = "c2 g1 c2 g1 | c2 g1 e2 g1 | f2 c2 f2 c2 | c2 g1 c2 e2 | a1 e2 a1 e2 | d2 a1 d2 f2 | g1 d2 g1 d2 | g1 a1 b1 d2 |";
    let two = ["f4+a4+c5", "g4+b4+d5", "e4+g4+b4", "a4+c5+e5", "f4+a4+c5", "d4+f#4+a4", "g3+b3+d4", "g3+b3+f4"];
    let two_deep = "f2 c2 f2 a2 | g2 d2 g2 b2 | e2 b1 e2 g2 | a2 e2 a2 c3 | f2 c2 f2 a2 | d2 a1 d2 f#2 | g1 d2 g2 d2 | g2 f2 d2 b1 |";
    let tune = "g5:.5 a5:.5 g5 e5 c5 | e5:.5 f5:.5 e5 c5 g4 | a5:.5 b5:.5 c6 a5 f5 | g5:3 - | c6:.5 b5:.5 a5 e5 c5 | f5:.5 e5:.5 d5 f5 a5 | g5:.5 a5:.5 b5 g5 d5 | f5 d5 b4 g4 |";
    let sing = "a5:2 c6:2 | b5:1.5 c6:.5 d6:2 | g5:2 b5:2 | c6:3 a5 | a5:2 c6 e6 | d6:1.5 c6:.5 a5 f#5 | g5:2 b5 d6 | g6:2 - - |";
    let roll = |t: &mut Tape, bar: usize, chords: &[&str], deep: &str| {
        t.play(tuba, bar, deep).arpeggio(chops, bar, chords, 0.5, ".0.1.0.1").arpeggio(chops.loud(0.8), bar, chords, 0.5, ".2.2.2.2");
    };

    // It gets going.
    t.play(horn, 0, "e5+g5:1 - e5+g5:2 | -:4 | e5+g5:1 - e5+g5:2 | -:4 |").arpeggio(chops, 2, &["c4+e4+g4", "g3+b3+f4"], 0.5, ".0.1.0.1").play(tuba, 2, "c2 g1 c2 g1 | g1 a1 b1 d2 |");
    roll(&mut t, 4, &one, one_deep);
    t.play(bones, 4, tune);
    roll(&mut t, 12, &one, one_deep);
    t.play(bones, 12, tune).play(pipe, 12, tune).arpeggio(box_, 12, &one, 0.5, "0.2.1.2.");
    roll(&mut t, 20, &two, two_deep);
    t.play(pipe, 20, sing).play(wide, 20, "c5:4 | d5:4 | b4:4 | e5:4 | c5:4 | f#4:4 | d5:4 | f5:2 d5:2 |").arpeggio(bones.loud(0.7), 20, &two, 0.5, "01234321");
    // 28: below a table. The mice come out.
    t.arpeggio(bones, 28, &["a3+c4+e4", "a3+c4+e4", "bb3+d4+f4", "bb3+d4+f4", "a3+c4+e4", "a3+c4+e4", "b3+d4+f4", "g3+b3+f4"], 0.25, "0.12.1.20.12.1.3");
    t.play(tuba, 28, "a1 - a1 - | a1 - e2 - | bb1 - bb1 - | bb1 - f2 - | a1 - a1 - | a1 - e2 - | b1 - b1 d2 | g1:.5 g1:.5 a1 b1 d2 |").play(horn, 28, "-:4 | c5:.5 b4:.5 c5:.5 e5:.5 a4:2 | -:4 | d5:.5 c5:.5 d5:.5 f5:.5 bb4:2 | -:4 | c5:.5 b4:.5 c5:.5 e5:.5 a5:2 | g#5:.5 a5:.5 b5:.5 a5:.5 g#5:2 | g5:1 f5 d5 b4 |");
    roll(&mut t, 36, &two, two_deep);
    t.play(pipe.loud(1.1), 36, sing).play(wide, 36, "f4:4 | g4:4 | e4:4 | a4:4 | f4:4 | a4:4 | b4:4 | b4:2 f5:2 |").arpeggio(box_, 36, &two, 0.5, "01234321");
    roll(&mut t, 44, &one, one_deep);
    t.play(bones, 44, tune).play(pipe, 44, tune).play_moved(horn, 44, -12, tune).arpeggio(box_, 44, &one, 0.5, "3.5.4.5.");

    // Over the joints between the rails, all the way round.
    t.drum(Brush, 0.20, 0.1, 0, 4, 0.5, "xo..xo..").drum(Brush, 0.19, 0.15, 4, 48, 0.25, "x.oxx.oxx.oxx.ox");
    for (bar, bars) in [(4, 24), (36, 16)] {
        t.drum(Kick, 0.30, 0.0, bar, bars, 1.0, "x.x.").drum(Snare, 0.18, 0.05, bar, bars, 0.5, "..x...xo");
    }
    for (bar, bars) in [(12, 16), (36, 16)] {
        t.drum(Rim, 0.17, -0.45, bar, bars, 0.25, "x..x..x.x..x.x..").drum(Hat, 0.11, 0.35, bar, bars, 0.5, "oxoxoxox");
    }
    t.drum(Tom(130.0), 0.20, -0.3, 28, 8, 0.5, "x..x..x.").drum(Snap, 0.15, 0.3, 28, 8, 1.0, ".x.x").drum(Snare, 0.20, 0.05, 35, 1, 0.25, "o.o.o.o.ooooxxxx");
    for bar in [4, 20, 36, 44] {
        t.drum(Crash, 0.12, 0.3, bar, 1, 4.0, "x");
    }
    t
}

/// A waltz of a fair that has closed long ago. It gets wound up, and up.
pub fn jack() -> Tape {
    let mut t = Tape::new(196.0, 3.0, 84, 0.5, 73);
    t.room_size = 0.75;
    let tuba = Part::new(Tuba, 0.40).room(0.2).gate(0.75);
    let pipes = Part::new(Organ, 0.17).side(0.3).room(0.35).gate(0.6);
    let lead = Part::new(Organ, 0.22).side(-0.15).room(0.35);
    let reed = Part::new(Clarinet, 0.30).side(0.2).room(0.35);
    let box_ = Part::new(MusicBox, 0.16).side(-0.45).room(0.5).echo(0.2);
    let saw = Part::new(Theremin, 0.15).side(0.1).room(0.55);
    let bones = Part::new(Bones, 0.24).side(0.5).room(0.25);
    let one = ["c4+eb4+g4", "c4+eb4+g4", "b3+d4+g4", "b3+f4+g4", "ab3+c4+f4", "ab3+c4+f#4", "b3+d4+g4", "c4+eb4+g4"];
    let one_deep = "c2 | g1 | d2 | g1 | f1 | f#1 | g1 | c2 |";
    let two = ["ab3+c4+eb4", "ab3+c4+eb4", "bb3+d4+f4", "bb3+d4+f4", "g3+bb3+eb4", "c4+eb4+g4", "ab3+c4+f#4", "g3+b3+f4"];
    let two_deep = "ab1 | eb2 | bb1 | f2 | eb2 | c2 | d2 | g1 |";
    let turn = "g5 eb5 c5 | g5:.5 ab5:.5 g5 eb5 | d5 b4 g4 | f5:.5 g5:.5 f5 d5 | ab5 f5 c5 | f#5 eb5 c5 | b4 d5 g5 | c5:2 - |";
    let answer = "g5 eb5 c5 | c6:.5 b5:.5 c6 g5 | d5 b4 g4 | b5:.5 ab5:.5 g5 f5 | ab5 c6 f5 | f#5 a5 eb5 | d5 f5 b5 | c6:2 - |";
    let swing = "eb5:2 c5 | ab5:3 | f5:2 d5 | bb5:3 | g5:2 eb5 | c6:2 g5 | f#5:2 a5 | b5:3 |";
    // One in the bass, and two above it.
    let spin = |t: &mut Tape, bar: usize, chords: &[&str], deep: &str| {
        for (n, (chord, low)) in chords.iter().zip(deep.split('|')).enumerate() {
            t.play(tuba, bar + n, &format!("{} -:2 |", low.trim())).play(pipes, bar + n, &format!("- {chord} {chord} |"));
        }
    };

    // Somebody turns a handle.
    t.play(box_.loud(1.3), 0, "g5 eb5 c5 | g5 ab5 g5 | d5 b4 g4 | f5:3 |");
    spin(&mut t, 4, &one, one_deep);
    t.play(lead, 4, turn);
    spin(&mut t, 12, &one, one_deep);
    t.play(lead, 12, answer).play(reed.loud(0.8), 12, "eb4:3 | eb4:3 | d4:3 | f4:3 | f4:3 | eb4:3 | d4:3 | eb4:2 - |");
    spin(&mut t, 20, &two, two_deep);
    t.play(reed, 20, swing).arpeggio(box_, 20, &two, 0.5, "012321");
    spin(&mut t, 28, &two, two_deep);
    t.play(reed, 28, swing).play_moved(lead.loud(0.7), 28, 12, swing).arpeggio(box_, 28, &two, 0.5, "345543");
    // 36: which of the lids? Slower steps, one above the other.
    for (n, (low, chord)) in [("c2", "c4+f#4"), ("c2", "c4+g4"), ("c#2", "c#4+g4"), ("c#2", "c#4+g#4"), ("d2", "d4+g#4"), ("d2", "d4+a4"), ("eb2", "eb4+a4"), ("eb2", "eb4+bb4"), ("e2", "e4+bb4"), ("f2", "f4+b4"), ("f#2", "f#4+c5"), ("g2", "g4+b4+f5")].into_iter().enumerate() {
        t.play(tuba, 36 + n, &format!("{low} - {low} |")).play(bones, 36 + n, &format!("{chord}:.5 -:.5 {chord}:.5 -:.5 {chord}:.5 -:.5 |"));
    }
    t.play(saw, 36, "c5:3 | f#5:3 | c#5:3 | g5:3 | d5:3 | g#5:3 | eb5:3 | a5:3 | bb5:3 | b5:3 | c6:3 | b5:3 |");
    // 48: there it is.
    spin(&mut t, 48, &one, one_deep);
    t.play(lead.loud(1.1), 48, turn).play_moved(reed, 48, 0, turn).arpeggio(bones, 48, &one, 0.5, "0.1.2.");
    spin(&mut t, 56, &one, one_deep);
    t.play(lead.loud(1.1), 56, answer).play_moved(reed, 56, 0, answer).arpeggio(box_, 56, &one, 0.5, "345543");
    spin(&mut t, 64, &two, two_deep);
    t.play(saw.loud(1.5), 64, swing).play_moved(reed, 64, -12, swing).arpeggio(box_, 64, &two, 0.5, "012321");
    spin(&mut t, 72, &two, two_deep);
    t.play(saw.loud(1.5), 72, swing).play(lead, 72, swing).play_moved(reed, 72, -12, swing).arpeggio(bones, 72, &two, 0.5, "012345");
    t.play(tuba, 80, "c2 - g1 | c2 - g1 | b1 - g1 | g1 a1 b1 |").play(pipes, 80, "- c4+eb4+g4 c4+eb4+g4 | - c4+eb4+g4 - | - b3+f4+g4 b3+f4+g4 | - - - |").play(box_, 80, "c6 g5 eb5 | c5 eb5 g5 | f5 d5 b4 | g4:3 |");

    t.drum(Rim, 0.16, 0.4, 0, 4, 0.5, "x.o.o.");
    for (bar, bars) in [(4, 32), (48, 32)] {
        t.drum(Kick, 0.36, 0.0, bar, bars, 1.0, "x..").drum(Snare, 0.15, 0.1, bar, bars, 1.0, ".xx").drum(Hat, 0.10, -0.35, bar, bars, 0.5, "xoxoxo");
    }
    for (bar, bars) in [(20, 16), (48, 32)] {
        t.drum(Tom(92.0), 0.20, -0.3, bar, bars, 0.5, "x..x..x.x.x.").drum(Rim, 0.14, 0.45, bar, bars, 0.5, "..x.xo");
    }
    t.drum(Heart, 0.5, 0.0, 36, 11, 1.0, "x.o").drum(Rim, 0.18, 0.4, 36, 8, 0.5, "x.o.o.").drum(Rim, 0.20, 0.4, 44, 3, 0.25, "x.x.x.x.x.x.").drum(Snare, 0.26, 0.0, 47, 1, 0.25, "ooooooxxxxxx").drum(Tom(60.0), 0.4, 0.0, 80, 4, 1.0, "x..");
    for bar in [4, 20, 48, 64] {
        t.drum(Crash, 0.15, 0.3, bar, 1, 3.0, "x");
    }
    t
}
