//! The songs of the co-op levels that lead to a cove full of pirates, into a dragon's keep, and along a train.

use crate::instruments::{Drum::*, Sound::*};
use crate::tape::{Part, Tape};

/// A chord for each bar, held for all of it.
pub fn hold(t: &mut Tape, part: Part, bar: usize, beats: usize, chords: &[&str]) {
    for (n, chord) in chords.iter().enumerate() {
        t.play(part, bar + n, &format!("{chord}:{beats} |"));
    }
}

// --- The cove ------------------------------------------------------------------------------------

/// A shanty for the beach: a squeezebox, a whistle, and boots on wood.
pub fn skull_beach() -> Tape {
    let mut t = Tape::new(178.0, 3.0, 80, 0.5, 51);
    t.room_size = 0.5;
    let bass = Part::new(Contrabass, 0.44).room(0.12);
    let squeeze = Part::new(Organ, 0.13).side(-0.35).room(0.2).gate(0.55);
    let box_ = Part::new(Organ, 0.16).side(-0.2).room(0.25);
    let whistle = Part::new(Flute, 0.27).side(0.25).room(0.35).echo(0.15);
    let fiddle = Part::new(Strings, 0.25).side(0.1).room(0.3);
    let guitar = Part::new(Pluck, 0.26).side(0.45).room(0.2);
    let one = ["d4+f4+a4", "c4+e4+g4", "d4+f4+a4", "d4+f4+a4", "c4+f4+a4", "c4+e4+g4", "bb3+d4+f4", "d4+f4+a4"];
    let one_deep = ["d2+a2+d3", "c2+g2+c3", "d2+a2+d3", "d2+a2+f2", "f2+c3+f3", "c2+g2+e2", "bb1+f2+a1", "d2+a2+d3"];
    let two = ["c4+f4+a4", "c4+e4+g4", "d4+f4+a4", "c4+e4+a4", "bb3+d4+f4", "c4+e4+g4", "c#4+e4+a4", "c#4+e4+a4"];
    let two_deep = ["f2+c3+f3", "c2+g2+c3", "d2+a2+d3", "a1+e2+a2", "bb1+f2+bb2", "c2+g2+c3", "a1+e2+a2", "a1+e2+c#2"];
    let verse = "d5:1.5 e5:.5 f5 | e5:1.5 d5:.5 c5 | d5 a4 a4 | d5:2 a4 | f5:1.5 g5:.5 a5 | g5:1.5 f5:.5 e5 | f5 d5 e5 | d5:3 |";
    let chorus = "a5:2 f5 | g5:1.5 a5:.5 g5 | f5:2 d5 | e5:1.5 f5:.5 e5 | d5:2 bb4 | c5:1.5 d5:.5 e5 | c#5 e5 g5 | a5:3 |";
    let below = "f4:2 a4 | g4:2 e4 | f4:3 | a4:2 f4 | a4:2 c5 | bb4:2 g4 | bb4 f4 g4 | f4:3 |";
    let sway = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(bass, bar, deep, 1.0, "0.1").arpeggio(squeeze, bar, chords, 1.0, ".33");
        // All of a chord at once is what a squeezebox does.
        for (n, chord) in chords.iter().enumerate() {
            t.play(squeeze.loud(0.8), bar + n, &format!("- {chord} {chord} |"));
        }
    };
    let (a, b) = (|t: &mut Tape, bar| sway(t, bar, &one, &one_deep), |t: &mut Tape, bar| sway(t, bar, &two, &two_deep));

    a(&mut t, 0);
    t.arpeggio(guitar, 0, &one, 0.5, "012321");
    a(&mut t, 8);
    t.play(whistle, 8, verse).arpeggio(guitar, 8, &one, 0.5, "012321");
    a(&mut t, 16);
    t.play(whistle, 16, verse).play(fiddle, 16, below).arpeggio(guitar, 16, &one, 0.5, "012321");
    b(&mut t, 24);
    t.play(fiddle.loud(1.1), 24, chorus).play(box_, 24, chorus).arpeggio(guitar, 24, &two, 0.5, "012343");
    a(&mut t, 32);
    t.play_moved(box_, 32, -12, verse).arpeggio(guitar, 32, &one, 0.5, "345432");
    // 40: the tide goes out. Something is buried here.
    hold(&mut t, Part::new(Choir, 0.12).room(0.6), 40, 3, &["d3+a3+d4", "d3+bb3+d4", "d3+a3+d4", "c#3+a3+e4", "d3+a3+f4", "eb3+bb3+g4", "c#3+a3+e4", "c#3+a3+e4"]);
    t.arpeggio(Part::new(Pizzicato, 0.34).side(0.2).room(0.4), 40, &["d3+f3+a3", "d3+g3+bb3", "d3+f3+a3", "c#3+e3+a3", "d3+f3+a3", "eb3+g3+bb3", "c#3+e3+g3", "c#3+e3+a3"], 0.5, "0.12.1");
    t.play(whistle.loud(0.8), 40, "a4:3 | bb4:2 a4 | f4:3 | e4:3 | a4:3 | bb4:2 g4 | e4:2 g4 | a4:3 |").play(bass, 40, "d2:3 | d2:3 | d2:3 | a1:3 | d2:3 | eb2:3 | a1:3 | a1 b1 c#2 |");
    a(&mut t, 48);
    t.play(whistle, 48, verse).play(fiddle, 48, verse).arpeggio(guitar, 48, &one, 0.5, "012321");
    b(&mut t, 56);
    t.play(fiddle.loud(1.1), 56, chorus).play_moved(whistle.loud(0.8), 56, 12, chorus).arpeggio(guitar, 56, &two, 0.5, "012343");
    b(&mut t, 64);
    t.play(fiddle.loud(1.1), 64, chorus).play(box_.loud(1.1), 64, chorus).play(whistle.loud(0.8), 64, "c6:3 | c6:2 bb5 | a5:3 | a5:2 g5 | f5:2 d5 | e5:2 g5 | e5 g5 bb5 | c#6:3 |").arpeggio(guitar, 64, &two, 0.5, "012343");
    a(&mut t, 72);
    t.play(whistle, 72, verse).play(fiddle, 72, below).play_moved(box_, 72, -12, verse).arpeggio(guitar, 72, &one, 0.5, "012321");

    for (bar, bars) in [(4, 36), (48, 32)] {
        t.drum(Kick, 0.34, 0.0, bar, bars, 1.0, "x..").drum(Snap, 0.22, 0.35, bar, bars, 0.5, "..x.x.").drum(Brush, 0.17, -0.4, bar, bars, 0.5, "x.oxoo");
    }
    for (bar, bars) in [(24, 8), (56, 24)] {
        t.drum(Tom(92.0), 0.24, -0.2, bar, bars, 0.5, "x..x.o").drum(Rim, 0.18, 0.5, bar, bars, 0.5, "..o.xo");
    }
    t.drum(Heart, 0.5, 0.0, 40, 8, 1.0, "x..").drum(Tom(92.0), 0.26, -0.2, 47, 1, 0.5, "x.xxxx");
    t.wind(0.05, 300.0, 1500.0, 8.0);
    t
}

/// Two ships side by side, with all guns firing.
pub fn broadside() -> Tape {
    let mut t = Tape::new(142.0, 4.0, 52, 0.5, 52);
    t.room_size = 0.6;
    let bass = Part::new(Tuba, 0.30).room(0.15).gate(0.7);
    let gallop = Part::new(Contrabass, 0.36).room(0.1).gate(0.7);
    let strings = Part::new(Strings, 0.17).side(0.35).room(0.3).gate(0.6);
    let lead = Part::new(Strings, 0.29).side(-0.15).room(0.35);
    let horns = Part::new(Clarinet, 0.27).side(0.2).room(0.35);
    let choir = Part::new(Choir, 0.12).room(0.6);
    let guitar = Part::new(Pluck, 0.26).side(-0.5).room(0.2);
    let one = ["g3+bb3+d4", "g3+bb3+d4", "f3+a3+c4", "f3+a3+c4", "eb3+g3+bb3", "f3+a3+c4", "g3+bb3+d4", "f#3+a3+d4"];
    let one_deep = ["g1", "g1", "f1", "f1", "eb2", "f1", "g1", "d2"];
    let two = ["bb3+d4+f4", "f3+a3+c4", "g3+bb3+d4", "eb3+g3+bb3", "bb3+d4+f4", "f3+a3+c4", "c4+eb4+g4", "f#3+a3+d4"];
    let two_deep = ["bb1", "f1", "g1", "eb2", "bb1", "f1", "c2", "d2"];
    let theme = "g4:1.5 a4:.5 bb4 d5 | g5:2 f5:.5 eb5:.5 d5 | c5:1.5 d5:.5 c5 a4 | f4:2 a4 c5 | bb4:1.5 c5:.5 bb4 g4 | a4:1.5 bb4:.5 c5 a4 | g4 bb4 d5 g5 | f#5:2 d5:2 |";
    let song = "f5:2 d5 bb4 | c5:1.5 d5:.5 c5:2 | bb4:1.5 c5:.5 d5 g5 | g5:3 f5 | f5:2 d5 bb4 | c5:1.5 d5:.5 eb5 f5 | g5 eb5 c5 g5 | f#5:2 a5:2 |";
    let ride = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(gallop, bar, deep, 0.25, "0.000.000.000.00").arpeggio(bass, bar, deep, 1.0, "0.0.").arpeggio(strings, bar, chords, 0.25, "0121012101210121");
        hold(t, choir, bar, 4, chords);
    };

    ride(&mut t, 0, &one[..4], &one_deep[..4]);
    t.play(horns, 0, "g4:3 d4 | g4:4 | f4:3 c4 | f4:2 a4:2 |");
    ride(&mut t, 4, &one, &one_deep);
    t.play(lead, 4, theme);
    ride(&mut t, 12, &one, &one_deep);
    t.play(lead, 12, theme).play_moved(horns, 12, 0, "g4:4 | bb4:2 g4:2 | a4:4 | c4:2 f4:2 | g4:4 | f4:4 | d4:2 g4:2 | a4:2 f#4:2 |").arpeggio(guitar, 12, &one, 0.5, "01234321");
    ride(&mut t, 20, &two, &two_deep);
    t.play(lead.loud(1.1), 20, song).play_moved(horns, 20, -12, song).arpeggio(guitar, 20, &two, 0.5, "01234321");
    // 28: smoke. One gun answers the other.
    t.play(bass, 28, "g1:1 -:3 | -:4 | ab1:1 -:3 | -:4 | g1:1 -:3 | -:4 | d2:1 -:3 | d2 d2 d2 d2 |");
    t.play(choir.loud(1.5), 28, "g3+d4+g4:8 | ab3+eb4+g4:8 | g3+d4+bb4:8 | f#3+d4+a4:8 |").arpeggio(strings, 28, &["g3+bb3+d4", "g3+bb3+d4", "ab3+c4+eb4", "ab3+c4+eb4", "g3+bb3+d4", "g3+bb3+d4", "f#3+a3+c4", "f#3+a3+c4"], 0.5, "0.1.2.1.");
    t.play(horns, 28, "-:4 | d5 bb4 g4:2 | -:4 | eb5 c5 ab4:2 | -:4 | g5 d5 bb4:2 | a4 c5 d5 f#5 | a5:4 |");
    ride(&mut t, 36, &two, &two_deep);
    t.play(lead.loud(1.1), 36, song).play(horns, 36, "d5:4 | a4:4 | d5:2 bb4:2 | eb5:4 | d5:4 | a4:2 c5:2 | c5:4 | a4:2 d5:2 |").arpeggio(guitar, 36, &two, 0.25, "0121232101212321");
    ride(&mut t, 44, &one, &one_deep);
    t.play_moved(lead, 44, 0, theme).play_moved(horns, 44, 0, theme).arpeggio(guitar, 44, &one, 0.25, "0121232101212321");

    for (bar, bars) in [(4, 24), (36, 16)] {
        t.drum(Kick, 0.40, 0.0, bar, bars, 0.5, "x..xx..x").drum(Snare, 0.30, 0.05, bar, bars, 0.25, "o.ooxoooo.ooxoxx").drum(Hat, 0.15, -0.35, bar, bars, 0.5, "xoxoxoxo");
    }
    t.drum(Snare, 0.24, 0.05, 0, 4, 0.25, "o.oox.ooo.ooxxxx").drum(Tom(48.0), 0.55, -0.4, 28, 8, 1.0, "x.......").drum(Tom(55.0), 0.45, 0.5, 28, 8, 0.5, ".....x..........").drum(Snare, 0.26, 0.05, 34, 2, 0.25, "o.o.o.o.ooooxxxx");
    for bar in [4, 12, 20, 36, 44] {
        t.drum(Crash, 0.17, 0.3, bar, 1, 4.0, "x");
    }
    t
}

/// A storm at night, a captain who laughs, and something with eight arms below.
pub fn flagship() -> Tape {
    let mut t = Tape::new(186.0, 3.0, 88, 0.5, 53);
    t.room_size = 0.85;
    let pipes = Part::new(Organ, 0.21).side(-0.2).room(0.5);
    let low = Part::new(Tuba, 0.33).room(0.25);
    let bass = Part::new(Contrabass, 0.36).room(0.15).gate(0.8);
    let choir = Part::new(Choir, 0.15).room(0.6);
    let lead = Part::new(Strings, 0.30).side(0.15).room(0.4);
    let run = Part::new(Organ, 0.12).side(0.35).room(0.35).gate(0.7);
    let ghost = Part::new(Theremin, 0.18).side(-0.4).room(0.6).echo(0.25);
    let one = ["c4+eb4+g4", "c4+eb4+g4", "ab3+c4+eb4", "g3+b3+d4", "c4+eb4+g4", "f3+ab3+c4", "db4+f4+ab4", "g3+b3+f4"];
    let one_deep = ["c2+g2+c3", "c2+g2+eb2", "ab1+eb2+ab2", "g1+d2+g2", "c2+g2+c3", "f1+c2+f2", "db2+ab2+db3", "g1+d2+b1"];
    let two = ["ab3+c4+eb4", "bb3+d4+f4", "c4+eb4+g4", "c4+eb4+g4", "ab3+c4+f4", "eb4+g4+bb4", "d4+f4+ab4", "g3+b3+d4"];
    let two_deep = ["ab1+eb2+ab2", "bb1+f2+bb2", "c2+g2+c3", "c2+g2+bb1", "f1+c2+f2", "eb2+bb2+eb3", "d2+ab2+f2", "g1+d2+g2"];
    let theme = "c5:2 g4 | eb5:2 c5 | ab5:2 g5 | f5 eb5 d5 | g5:2 eb5 | c5:2 ab4 | f5 db5 ab4 | g4:3 |";
    let song = "eb5:2 c5 | f5:2 d5 | g5:1.5 ab5:.5 g5 | eb5:3 | ab5:2 f5 | bb5:2 g5 | ab5 f5 d5 | g5:3 |";
    let waltz = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(bass, bar, deep, 0.5, "0.0.1.").arpeggio(low, bar, deep, 1.0, "0..").arpeggio(run, bar, chords, 0.5, "012321");
        hold(t, choir, bar, 3, chords);
    };

    // 0: an organ in the captain's cabin.
    t.play(pipes, 0, "c3+g3+c4+eb4:3 | c5 b4 c5 | ab2+eb3+ab3+c4:3 | c5 b4 g4 | db3+ab3+db4+f4:3 | f5 eb5 db5 | g2+d3+g3+b3:3 | b4 d5 f5 |");
    for (bar, by) in [(8, 1.0), (16, 1.1)] {
        waltz(&mut t, bar, &one, &one_deep);
        t.play(pipes.loud(by), bar, theme);
    }
    t.play(lead, 16, theme);
    waltz(&mut t, 24, &two, &two_deep);
    t.play(lead.loud(1.1), 24, song);
    waltz(&mut t, 32, &two, &two_deep);
    t.play(lead.loud(1.1), 32, song).play_moved(pipes, 32, 0, song);
    // 40: it is quiet, but for what comes up from below.
    t.play(low.loud(1.2), 40, "c1:3 | db1:3 | c1:3 | -:3 | c1:3 | eb1:3 | d1:3 | db1:3 | c1:3 | c1:3 | db1:3 | -:3 | ab1:3 | g1:3 | f1:3 | g1:3 |");
    t.play(ghost, 44, "g4:3 | ab4:2 gb4 | g4:3 | eb4:3 | c5:3 | db5:2 b4 | c5:3 | g4:3 | eb5:3 | d5:2 db5 | c5:2 b4 | d5:3 |");
    t.play(choir.loud(1.2), 48, "c3+g3+eb4:6 | db3+ab3+f4:6 | ab2+eb3+c4:6 | g2+d3+b3+f4:6 |");
    t.arpeggio(Part::new(Pizzicato, 0.3).side(0.3).room(0.4), 48, &["c3+eb3+g3", "c3+eb3+g3", "db3+f3+ab3", "db3+f3+ab3", "ab2+c3+eb3", "ab2+c3+eb3", "g2+b2+f3", "g2+b2+f3"], 0.5, "0.12.1");
    for bar in [56, 64] {
        waltz(&mut t, bar, &one, &one_deep);
        t.play(pipes.loud(1.1), bar, theme).play(lead, bar, theme);
    }
    t.play(ghost, 64, "g5:3 | g5:2 eb5 | c5:3 | b4:2 d5 | eb5:3 | f5:2 c5 | ab5:3 | g5:3 |");
    for bar in [72, 80] {
        waltz(&mut t, bar, &two, &two_deep);
        t.play(lead.loud(1.15), bar, song).play(pipes, bar, song);
    }
    t.play_moved(ghost, 80, 0, song);

    for (bar, bars) in [(8, 32), (56, 32)] {
        t.drum(Kick, 0.42, 0.0, bar, bars, 0.5, "x..x..").drum(Snare, 0.30, 0.05, bar, bars, 0.5, "..o.x.").drum(Tom(73.0), 0.26, -0.3, bar, bars, 0.5, "x.ox.o");
    }
    for (bar, bars) in [(24, 16), (72, 16)] {
        t.drum(Hat, 0.17, 0.4, bar, bars, 0.5, "xooxoo");
    }
    t.drum(Heart, 0.6, 0.0, 40, 16, 1.0, "x.o").drum(Tom(55.0), 0.30, 0.0, 52, 4, 0.5, "x..xxx");
    for bar in [8, 24, 32, 56, 72, 80] {
        t.drum(Crash, 0.17, 0.3, bar, 1, 3.0, "x");
    }
    t.wind(0.09, 250.0, 1300.0, 7.0);
    t
}

// --- The keep ------------------------------------------------------------------------------------

/// Before the walls, at dusk: slow drums, a harp, and a horn that calls those who are left.
pub fn castle_gate() -> Tape {
    let mut t = Tape::new(92.0, 4.0, 36, 0.5, 54);
    t.room_size = 0.9;
    let harp = Part::new(Pluck, 0.29).side(-0.35).room(0.4).echo(0.2);
    let low = Part::new(Contrabass, 0.36).room(0.25);
    let strings = Part::new(Strings, 0.17).side(0.3).room(0.5);
    let horn = Part::new(Tuba, 0.31).side(0.1).room(0.5);
    let choir = Part::new(Choir, 0.13).room(0.7);
    let voice = Part::new(Flute, 0.23).side(-0.1).room(0.5).echo(0.2);
    let one = ["d3+a3+d4+f4", "d3+a3+d4+f4", "c3+g3+c4+e4", "g3+bb3+d4+g4", "bb2+f3+bb3+d4", "c3+g3+c4+e4", "d3+a3+d4+f4", "a2+e3+a3+c#4"];
    let one_deep = "d2:4 | d2:3 a1 | c2:4 | g1:3 a1 | bb1:4 | c2:4 | d2:4 | a1:2 c#2:2 |";
    let two = ["f3+a3+c4+f4", "c3+g3+c4+e4", "g3+bb3+d4+g4", "d3+a3+d4+f4", "bb2+f3+bb3+d4", "f3+a3+c4+f4", "eb3+g3+bb3+eb4", "a2+e3+a3+c#4"];
    let two_deep = "f2:4 | c2:4 | g1:4 | d2:4 | bb1:4 | f2:4 | eb2:4 | a1:4 |";
    let call = "d4:3 e4:.5 f4:.5 | a4:4 | g4:2 e4 c4 | d4:4 | bb4:2 a4 g4 | g4:2 e4:2 | f4:1.5 e4:.5 d4:2 | e4:4 |";
    let song = "a5:3 g5 | g5:1.5 f5:.5 e5 c5 | d5:3 bb4 | a4:4 | bb4:1.5 c5:.5 d5 f5 | a5:2 c6:2 | bb5:2 g5 eb5 | e5:2 c#5:2 |";
    let play = "01234321";

    t.arpeggio(harp, 0, &one[..4], 0.5, play).play(low, 0, "d2:4 | d2:4 | c2:4 | g1:4 |");
    t.arpeggio(harp, 4, &one, 0.5, play).play(low, 4, one_deep).play(horn, 4, call);
    hold(&mut t, strings, 4, 4, &one);
    t.arpeggio(harp, 12, &two, 0.5, play).play(low, 12, two_deep).play(voice, 12, song);
    hold(&mut t, choir, 12, 4, &two);
    // 20: a shadow passes over the towers.
    t.play(low.loud(1.1), 20, "d2:4 | eb2:4 | d2:4 | a1:4 |").play(choir.loud(1.4), 20, "d3+a3+f4:4 | eb3+bb3+g4:4 | d3+ab3+f4:4 | a2+e3+c#4+g4:4 |").play(horn, 20, "-:4 | g3:2 bb3:2 | ab3:4 | a3:2 c#4:2 |");
    t.arpeggio(harp, 20, &["d4+f4+a4", "eb4+g4+bb4", "d4+f4+ab4", "c#4+e4+g4"], 0.25, "0123432101234321");
    // 24: on, over the bridge.
    t.arpeggio(harp, 24, &one, 0.25, "0121232101234321").play(low, 24, one_deep).play(horn.loud(1.1), 24, call).play_moved(strings.loud(1.5), 24, 12, call);
    hold(&mut t, choir, 24, 4, &one);
    t.arpeggio(harp, 32, &two[4..], 0.25, "0121232101234321").play(low, 32, "bb1:4 | f2:4 | eb2:4 | a1:4 |").play(voice.loud(1.1), 32, "bb4:1.5 c5:.5 d5 f5 | a5:2 c6:2 | bb5:2 g5 eb5 | e5:2 c#5:2 |");
    hold(&mut t, strings.loud(1.2), 32, 4, &two[4..]);

    t.drum(Tom(55.0), 0.44, 0.0, 0, 20, 0.5, "x..x....").drum(Tom(82.0), 0.20, 0.35, 4, 16, 0.5, ".....xx.");
    t.drum(Heart, 0.6, 0.0, 20, 4, 1.0, "x...").drum(Snare, 0.20, 0.0, 23, 1, 0.25, "o.o.ooooxxxxxxxx");
    t.drum(Tom(55.0), 0.46, 0.0, 24, 12, 0.5, "x..xx.x.").drum(Snare, 0.20, 0.05, 24, 12, 0.25, "..o.x.oo..o.x.ox").drum(Brush, 0.16, -0.4, 24, 12, 0.5, "xoxoxoxo");
    t.drum(Crash, 0.13, 0.3, 12, 1, 4.0, "x").drum(Crash, 0.15, 0.3, 24, 1, 4.0, "x").drum(Crash, 0.13, 0.3, 32, 1, 4.0, "x");
    t.wind(0.07, 220.0, 900.0, 6.0);
    t
}

/// Below. Its bars have five beats, so nobody's feet are ever quite where they should be.
pub fn burning_depths() -> Tape {
    let mut t = Tape::new(126.0, 5.0, 36, 0.5, 55);
    t.room_size = 0.95;
    t.echo_after = 1.5;
    let bass = Part::new(Acid(500.0), 0.28).room(0.05).gate(0.8);
    let low = Part::new(Contrabass, 0.38).room(0.2);
    let bones = Part::new(Bones, 0.33).side(-0.35).room(0.35).echo(0.15);
    let bells = Part::new(Damped, 0.17).side(0.4).room(0.5).echo(0.35);
    let choir = Part::new(Choir, 0.14).room(0.7);
    let reed = Part::new(Clarinet, 0.27).side(0.1).room(0.45).echo(0.15);
    let strings = Part::new(Strings, 0.24).side(-0.2).room(0.45);
    let one = ["e4+g4+b4", "e4+g4+b4", "f4+a4+c5", "e4+g4+b4", "e4+g4+b4", "d4+f4+a4", "c4+e4+a4", "b3+d#4+f#4"];
    let one_deep = ["e2+b2+e3", "e2+b2+g2", "f2+c3+f3", "e2+b2+e3", "e2+b2+g2", "d2+a2+d3", "a1+e2+a2", "b1+f#2+a1"];
    let two = ["c4+e4+g4", "d4+f#4+a4", "e4+g4+b4", "e4+g4+b4", "c4+e4+a4", "f4+a4+c5", "b3+d#4+f#4", "b3+d#4+a4"];
    let two_deep = ["c2+g2+c3", "d2+a2+d3", "e2+b2+e3", "e2+b2+d2", "a1+e2+a2", "f2+c3+f3", "b1+f#2+b2", "b1+f#2+a1"];
    let creep = "e5:1.5 f5:.5 e5 b4:2 | g4:3 b4:2 | a4:1.5 c5:.5 a4 f4:2 | e4:5 | b4:1.5 c5:.5 b4 g4:2 | f4:3 a4:2 | e4 a4 c5 e5 d5 | d#5:5 |";
    let climb = "g5:3 e5:2 | f#5:3 d5:2 | b5:2 g5 e5:2 | b4:3 g4 b4 | c5:3 e5:2 | f5:2 c5 a5:2 | f#5:3 d#5:2 | b4 d#5 f#5 a5:2 |";
    let walk = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(low, bar, deep, 0.5, "0..1.20.1.").arpeggio(bones, bar, chords, 0.5, "0.12.01.21");
    };

    walk(&mut t, 0, &one[..4], &one_deep[..4]);
    walk(&mut t, 4, &one, &one_deep);
    t.play(reed, 4, creep).arpeggio(bells, 4, &one, 0.5, "4....5....");
    walk(&mut t, 12, &one, &one_deep);
    t.play(reed, 12, creep).play_moved(strings.loud(0.7), 12, -12, creep).arpeggio(bass, 12, &one_deep, 0.25, "0.0.0.0.0.1.0.0.1.2.").arpeggio(bells, 12, &one, 0.5, "4..3.5..4.");
    hold(&mut t, choir, 12, 5, &one);
    walk(&mut t, 20, &two, &two_deep);
    t.play(strings, 20, climb).arpeggio(bass, 20, &two_deep, 0.25, "0.000.0.0.1.000.1.2.").arpeggio(bells, 20, &two, 0.25, "0123210123210123210.");
    hold(&mut t, choir.loud(1.1), 20, 5, &two);
    // 28: the ground gives way, and nobody moves.
    t.play(low, 28, "e2:5 | f2:3 c2:2 | e2:5 | b1:3 d#2:2 |").play(choir.loud(1.5), 28, "e3+b3+g4:5 | f3+c4+a4:5 | e3+b3+g4:5 | d#3+b3+f#4:5 |").arpeggio(bells, 28, &["e5+g5+b5", "f5+a5+c6", "e5+g5+b5", "d#5+f#5+b5"], 0.5, "0..1..2..1");
    walk(&mut t, 32, &two[4..], &two_deep[4..]);
    t.play(strings.loud(1.1), 32, "c5:3 e5:2 | f5:2 c5 a5:2 | f#5:3 d#5:2 | b4 d#5 f#5 a5:2 |").play(reed, 32, "a4:3 c5:2 | c5:3 f5:2 | d#5:3 b4:2 | f#4:2 a4:3 |").arpeggio(bass, 32, &two_deep[4..], 0.25, "0.000.0.0.1.000.1.2.");
    hold(&mut t, choir.loud(1.1), 32, 5, &two[4..]);

    t.drum(Heart, 0.55, 0.0, 0, 36, 0.5, "x..x..x.x.").drum(Rim, 0.22, 0.45, 4, 24, 0.5, "..x..x.x.x");
    for (bar, bars) in [(12, 16), (32, 4)] {
        t.drum(Kick, 0.36, 0.0, bar, bars, 0.5, "x..x..x...").drum(Tom(73.0), 0.28, -0.3, bar, bars, 0.25, "x..x..x..x..x.x.x.xx").drum(Snare, 0.24, 0.05, bar, bars, 0.5, "...x....x.").drum(Hat, 0.14, 0.4, bar, bars, 0.5, "xoxoxxoxox");
    }
    t.drum(Tom(49.0), 0.4, 0.0, 28, 4, 1.0, "x..x.").drum(Crash, 0.14, 0.3, 12, 1, 5.0, "x").drum(Crash, 0.14, 0.3, 20, 1, 5.0, "x").drum(Crash, 0.14, 0.3, 32, 1, 5.0, "x");
    t.wind(0.06, 90.0, 420.0, 5.0);
    t
}

/// It fills the cave.
pub fn dragon() -> Tape {
    let mut t = Tape::new(164.0, 4.0, 64, 0.5, 56);
    t.room_size = 0.9;
    let motor = Part::new(Strings, 0.17).side(0.35).room(0.25).gate(0.6);
    let low = Part::new(Contrabass, 0.36).room(0.12).gate(0.75);
    let growl = Part::new(Acid(1100.0), 0.25).room(0.05).gate(0.8);
    let brass = Part::new(Tuba, 0.34).side(-0.1).room(0.4);
    let lead = Part::new(Strings, 0.31).side(-0.2).room(0.45);
    let choir = Part::new(Choir, 0.18).room(0.65);
    let bell = Part::new(Bell, 0.18).side(0.3).room(0.6);
    let pipes = Part::new(Organ, 0.13).room(0.5);
    let one = ["e3+g3+b3", "e3+g3+b3", "f3+a3+c4", "e3+g3+b3", "e3+g3+b3", "g3+bb3+d4", "f3+a3+c4", "d#3+f#3+b3"];
    let one_deep = ["e1", "e1", "f1", "e1", "e1", "g1", "f1", "b1"];
    let two = ["c4+e4+g4", "g3+b3+d4", "a3+c4+e4", "e3+g3+b3", "c4+e4+g4", "d4+f#4+a4", "e4+g4+b4", "b3+d#4+f#4"];
    let two_deep = ["c2", "g1", "a1", "e1", "c2", "d2", "e2", "b1"];
    let wings = "e4:3 f4 | e4:2 b3:2 | c4:3 a3 | b3:4 | e4:2 g4:2 | bb4:3 g4 | a4 g4 f4 a4 | b4:4 |";
    let hope = "g5:3 e5 | d5:2 b4:2 | c5:1.5 d5:.5 e5 a5 | g5:4 | e5:1.5 f#5:.5 g5 c6 | a5:2 f#5 d5 | b5:3 g5 | f#5:2 b5:2 |";
    let march = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str], order: &str| {
        t.arpeggio(low, bar, deep, 0.5, "00000000").arpeggio(growl, bar, deep, 0.25, "0.000.000.000.00").arpeggio(motor, bar, chords, 0.25, order);
    };

    // 0: it wakes up.
    t.play(brass.loud(1.1), 0, "e1:4 | f1:4 | e1:4 | -:4 | e1:4 | f1:4 | g1:2 f1:2 | b0:4 |").play(choir, 4, "e3+b3+e4:4 | f3+c4+f4:4 | g3+d4+bb4:4 | f#3+b3+d#4:4 |").play(bell, 0, "e4:4 | -:4 | bb3:4 | -:4 | e4:4 | -:4 | bb3:4 | b3:4 |");
    t.arpeggio(motor, 4, &one[..4], 0.25, "0101010101010101");
    march(&mut t, 8, &one, &one_deep, "0120210201202102");
    t.play(brass, 8, wings);
    hold(&mut t, choir.loud(0.8), 8, 4, &one);
    march(&mut t, 16, &one, &one_deep, "0120210201202102");
    t.play(brass, 16, wings).play_moved(lead, 16, 12, wings).play_moved(pipes, 16, 12, wings);
    hold(&mut t, choir, 16, 4, &one);
    // 24: those who have come are not alone, either.
    march(&mut t, 24, &two, &two_deep, "0121012101210121");
    t.play(lead.loud(1.1), 24, hope).play_moved(brass.loud(0.7), 24, -12, "g4:4 | d4:4 | e4:4 | b3:4 | g4:4 | f#4:4 | g4:4 | f#4:2 d#4:2 |");
    hold(&mut t, choir.loud(0.9), 24, 4, &two);
    // 32: it breathes in.
    t.play(choir.loud(1.3), 32, "e3+b3+g4:8 | f3+c4+a4:8 | g3+d4+bb4:8 | f#3+d#4+b4:8 |").arpeggio(motor.loud(0.8), 32, &["e3+g3+b3", "e3+g3+b3", "f3+a3+c4", "f3+a3+c4", "g3+bb3+d4", "g3+bb3+d4", "f#3+b3+d#4", "f#3+b3+d#4"], 0.25, "0.1.2.1.0.1.2.1.");
    t.play(low.loud(1.1), 32, "e1:4 | e1:4 | f1:4 | f1:4 | g1:4 | g1:4 | b1:4 | b1 b1 b1 b1 |").play(bell, 32, "b4:4 | g4:4 | c5:4 | a4:4 | d5:4 | bb4:4 | b4:2 d#5:2 | f#5:4 |");
    for bar in [40, 48] {
        march(&mut t, bar, &one, &one_deep, "0120210201202102");
        t.play(brass.loud(1.1), bar, wings).play_moved(lead, bar, 12, wings);
        hold(&mut t, choir.loud(1.1), bar, 4, &one);
    }
    t.play(pipes.loud(1.1), 48, "e5 b4 g4 b4 | e5 g5 f5 e5 | f5 c5 a4 c5 | e5 b4 g4:2 | e5 b4 g4 b4 | d5 bb4 g4 d5 | c5 a4 f4 c5 | d#5 f#5 b5:2 |");
    march(&mut t, 56, &two, &two_deep, "0121012101210121");
    t.play(lead.loud(1.2), 56, hope).play_moved(pipes.loud(1.1), 56, 0, hope).play_moved(brass.loud(0.8), 56, -12, hope);
    hold(&mut t, choir.loud(1.1), 56, 4, &two);

    t.drum(Tom(49.0), 0.50, 0.0, 0, 8, 1.0, "x...").drum(Tom(65.0), 0.34, 0.2, 4, 4, 0.5, "x..x..xx");
    for (bar, bars) in [(8, 24), (40, 24)] {
        t.drum(Kick, 0.42, 0.0, bar, bars, 0.25, "x...x...x...x.x.").drum(Snare, 0.32, 0.05, bar, bars, 0.25, "....x..o....x.oo").drum(Tom(65.0), 0.32, -0.3, bar, bars, 0.25, "x..x..x.x..x..x.").drum(Hat, 0.15, 0.4, bar, bars, 0.5, "oxoxoxox");
    }
    t.drum(Tom(49.0), 0.44, 0.0, 32, 8, 0.5, "x..x....").drum(Snare, 0.26, 0.05, 38, 2, 0.25, "o.o.o.o.ooooxxxx");
    for bar in [8, 16, 24, 40, 48, 56] {
        t.drum(Crash, 0.18, 0.3, bar, 1, 4.0, "x");
    }
    t
}

// --- The express ---------------------------------------------------------------------------------

/// What a train says, all the time.
fn rattle(t: &mut Tape, bar: usize, bars: usize, loud: f32) {
    t.drum(Brush, 0.26 * loud, 0.25, bar, bars, 0.25, "x.ooxoooxxooxooo").drum(Snare, 0.12 * loud, 0.05, bar, bars, 0.25, "..o.x.o...o.x.oo");
}

/// Somebody plays the banjo in the last car, and doesn't stop when the shooting starts.
pub fn last_cars() -> Tape {
    let mut t = Tape::new(148.0, 4.0, 52, 0.5, 57);
    t.room_size = 0.4;
    let bass = Part::new(Contrabass, 0.44).room(0.08);
    let banjo = Part::new(Pluck, 0.34).side(-0.4).room(0.12);
    let harp = Part::new(Clarinet, 0.25).side(0.25).room(0.25);
    let fiddle = Part::new(Strings, 0.24).side(0.1).room(0.25);
    let piano = Part::new(Damped, 0.24).side(0.45).room(0.2);
    let one = ["a3+c4+e4", "a3+c4+e4", "g3+b3+d4", "a3+c4+e4", "c4+e4+g4", "g3+b3+d4", "a3+c4+e4", "e3+g#3+b3"];
    let one_deep = ["a1+e2", "a1+e2", "g1+d2", "a1+e2", "c2+g1", "g1+d2", "a1+e2", "e2+b1"];
    let two = ["f3+a3+c4", "c4+e4+g4", "g3+b3+d4", "a3+c4+e4", "f3+a3+c4", "c4+e4+g4", "e3+g#3+b3", "e3+g#3+d4"];
    let two_deep = ["f1+c2", "c2+g1", "g1+d2", "a1+e2", "f1+c2", "c2+g1", "e2+b1", "e2+b1"];
    let tune = "a4:.5 c5:.5 e5 e5:.5 d5:.5 c5 | a4:.5 c5:.5 e5 a5:2 | g5:.5 e5:.5 d5 b4:.5 d5:.5 g5 | e5:3 - | g5:.5 e5:.5 c5 c5:.5 e5:.5 g5 | d5:.5 b4:.5 g4 g4:.5 b4:.5 d5 | c5:.5 b4:.5 a4 c5 e5 | e5:2 g#4:2 |";
    let song = "a5:1.5 g5:.5 f5 c5 | e5:3 g5 | d5:1.5 e5:.5 d5 b4 | c5:2 a4:2 | a5:1.5 g5:.5 f5 a5 | g5:2 e5 c5 | b4 e5 g#5 b5 | b5:2 e5:2 |";
    let ride = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(bass, bar, deep, 1.0, "0.1.").arpeggio(banjo, bar, chords, 0.25, "0.12301203120312");
    };

    ride(&mut t, 0, &one[..4], &one_deep[..4]);
    ride(&mut t, 4, &one, &one_deep);
    t.play(harp, 4, tune);
    ride(&mut t, 12, &one, &one_deep);
    t.play(harp, 12, tune).play_moved(fiddle.loud(0.7), 12, -12, tune).arpeggio(piano, 12, &one, 0.5, ".3.4.3.4");
    ride(&mut t, 20, &two, &two_deep);
    t.play(fiddle.loud(1.1), 20, song).arpeggio(piano, 20, &two, 0.5, ".3.4.3.4");
    // 28: a tunnel.
    t.play(bass, 28, "a1:4 | a1:4 | bb1:4 | a1:4 | a1:4 | f1:4 | e1:4 | e1 e1 g1 g#1 |").arpeggio(banjo.loud(0.8), 28, &["a3+c4+e4", "a3+c4+e4", "bb3+d4+f4", "a3+c4+e4", "a3+c4+e4", "f3+a3+c4", "e3+g#3+b3", "e3+g#3+d4"], 0.5, "0.12.1.2");
    t.play(harp, 28, "e5:3 d5 | c5:4 | d5:3 c5 | a4:4 | e5:3 f5 | a5:4 | g#5:2 e5:2 | b4:4 |");
    ride(&mut t, 36, &two, &two_deep);
    t.play(fiddle.loud(1.1), 36, song).play_moved(harp, 36, -12, song).arpeggio(piano, 36, &two, 0.5, ".3.4.3.4");
    ride(&mut t, 44, &one, &one_deep);
    t.play(harp, 44, tune).play_moved(fiddle.loud(0.9), 44, 12, tune).arpeggio(piano, 44, &one, 0.25, "3...4...3.4.5.4.");

    rattle(&mut t, 0, 52, 1.0);
    for (bar, bars) in [(4, 24), (36, 16)] {
        t.drum(Kick, 0.34, 0.0, bar, bars, 1.0, "x.x.").drum(Snap, 0.20, 0.35, bar, bars, 1.0, ".x.x");
    }
    t.drum(Heart, 0.4, 0.0, 28, 8, 0.5, "x..x..x.").drum(Crash, 0.10, 0.3, 20, 1, 4.0, "x").drum(Crash, 0.10, 0.3, 36, 1, 4.0, "x").drum(Crash, 0.10, 0.3, 44, 1, 4.0, "x");
    t
}

/// The moon, the wind, and somebody who whistles before he draws.
pub fn roofs() -> Tape {
    let mut t = Tape::new(126.0, 4.0, 48, 0.5, 58);
    t.room_size = 0.85;
    t.echo_after = 0.75;
    let bass = Part::new(Contrabass, 0.40).room(0.12);
    let twang = Part::new(Pluck, 0.38).side(-0.25).room(0.4).echo(0.35);
    let whistle = Part::new(Theremin, 0.21).side(0.15).room(0.6).echo(0.3);
    let strings = Part::new(Strings, 0.18).side(0.3).room(0.45);
    let choir = Part::new(Choir, 0.13).room(0.7);
    let bell = Part::new(Bell, 0.13).side(0.45).room(0.7);
    let guitar = Part::new(Pluck, 0.22).side(0.4).room(0.2);
    let one = ["d3+f3+a3", "d3+f3+a3", "c3+e3+g3", "d3+f3+a3", "f3+a3+c4", "c3+e3+g3", "bb2+d3+f3", "a2+c#3+e3"];
    let one_deep = ["d2+a1", "d2+a1", "c2+g1", "d2+a1", "f1+c2", "c2+g1", "bb1+f1", "a1+e2"];
    let two = ["bb3+d4+f4", "f3+a3+c4", "g3+bb3+d4", "d3+f3+a3", "bb3+d4+f4", "c4+e4+g4", "a3+c#4+e4", "a3+c#4+g4"];
    let two_deep = ["bb1+f1", "f1+c2", "g1+d2", "d2+a1", "bb1+f1", "c2+g1", "a1+e2", "a1+e2"];
    let call = "a4:.5 d5:.5 a4:.5 d5:.5 a4:2 | -:1 f4:1 g4:1 d4:1 | a4:.5 d5:.5 a4:.5 d5:.5 g4:2 | -:4 | a4:.5 d5:.5 a4:.5 d5:.5 c5:2 | -:1 g4:1 e4:1 c4:1 | d4:1.5 e4:.5 f4 d4 | e4:4 |";
    let song = "f5:3 d5 | c5:2 a4:2 | bb4:1.5 c5:.5 d5 g5 | f5:4 | f5:1.5 g5:.5 f5 d5 | e5:2 g5:2 | a5:3 g5 | e5:2 c#5:2 |";
    let low = "d3:.5 d3:.5 f3 d3:2 | - c3 a2:2 | d3:.5 d3:.5 g3 e3:2 | d3:4 | f3:.5 f3:.5 a3 f3:2 | e3 c3 g2:2 | bb2 d3 f3 bb3 | a3:4 |";
    let ride = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(bass, bar, deep, 0.5, "0..00.1.").arpeggio(guitar, bar, chords, 0.25, "2.222.222.222.22");
    };

    ride(&mut t, 0, &one[..4], &one_deep[..4]);
    t.play(bell, 0, "d5:4 | a4:4 | c5:4 | a4:4 |");
    ride(&mut t, 4, &one, &one_deep);
    t.play(whistle, 4, call);
    ride(&mut t, 12, &one, &one_deep);
    t.play(whistle.loud(0.8), 12, call).play(twang, 12, low);
    hold(&mut t, strings.loud(0.7), 12, 4, &one);
    ride(&mut t, 20, &two, &two_deep);
    t.play(whistle.loud(1.1), 20, song).play(choir, 20, "bb3+f4:4 | a3+c4:4 | bb3+d4:4 | a3+f4:4 | bb3+f4:4 | c4+g4:4 | c#4+e4:4 | c#4+g4:4 |");
    hold(&mut t, strings, 20, 4, &two);
    // 28: two of them look at each other.
    t.play(bass, 28, "d2:4 | -:4 | d2:4 | -:4 | bb1:4 | -:4 | a1:4 | -:4 |").play(bell.loud(1.3), 28, "d5:2 a5:2 | -:4 | d5:2 g5:2 | -:4 | d5:2 f5:2 | -:4 | c#5:2 e5:2 | -:4 |").play(twang, 28, "-:4 | d3 a3 d4:2 | -:4 | c3 g3 c4:2 | -:4 | bb2 f3 d4:2 | -:4 | a2 e3 c#4:2 |");
    t.play(choir.loud(1.2), 32, "d3+bb3+f4:8 | e3+a3+c#4:8 |");
    ride(&mut t, 36, &two, &two_deep);
    t.play(strings.loud(1.7), 36, song).play(whistle, 36, song).play(twang.loud(0.9), 36, "bb2 d3 f3:2 | a2 c3 f3:2 | g2 bb2 d3 g3 | d3:4 | bb2 d3 f3:2 | c3 e3 g3:2 | a2 c#3 e3 g3 | a3:4 |");
    hold(&mut t, choir, 36, 4, &two);
    ride(&mut t, 44, &one[4..], &one_deep[4..]);
    t.play(whistle, 44, "a4:.5 d5:.5 a4:.5 d5:.5 c5:2 | -:1 g4:1 e4:1 c4:1 | d4:1.5 e4:.5 f4 d4 | e4:4 |").play(twang, 44, "f3:.5 f3:.5 a3 f3:2 | e3 c3 g2:2 | bb2 d3 f3 bb3 | a3:4 |");

    for (bar, bars) in [(0, 28), (36, 12)] {
        t.drum(Tom(82.0), 0.27, -0.25, bar, bars, 0.25, "x.oox.oox.oox.oo");
        rattle(&mut t, bar, bars, 0.6);
    }
    for (bar, bars) in [(12, 16), (36, 12)] {
        t.drum(Kick, 0.34, 0.0, bar, bars, 0.5, "x..x..x.").drum(Snare, 0.24, 0.05, bar, bars, 1.0, ".x.x");
    }
    t.drum(Snap, 0.30, 0.3, 28, 8, 1.0, "..x...x.").drum(Heart, 0.5, 0.0, 28, 8, 1.0, "x.o.").drum(Snare, 0.22, 0.05, 35, 1, 0.25, "o.o.ooooxxxxxxxx").drum(Crash, 0.13, 0.3, 20, 1, 4.0, "x").drum(Crash, 0.14, 0.3, 36, 1, 4.0, "x");
    t.wind(0.12, 400.0, 1700.0, 4.0);
    t
}

/// There is a bridge ahead, and it is broken.
pub fn full_steam() -> Tape {
    let mut t = Tape::new(176.0, 4.0, 60, 0.5, 59);
    t.room_size = 0.55;
    let bass = Part::new(Acid(900.0), 0.27).room(0.05).gate(0.75);
    let low = Part::new(Contrabass, 0.38).room(0.08).gate(0.8);
    let banjo = Part::new(Pluck, 0.28).side(-0.4).room(0.15);
    let brass = Part::new(Tuba, 0.30).side(-0.15).room(0.3).gate(0.9);
    let lead = Part::new(Strings, 0.30).side(0.15).room(0.3);
    let whistle = Part::new(Clarinet, 0.25).side(0.3).room(0.3);
    let choir = Part::new(Choir, 0.13).room(0.5);
    let steam = Part::new(Organ, 0.12).side(0.2).room(0.4);
    let one = ["e3+g3+b3", "e3+g3+b3", "d3+f#3+a3", "e3+g3+b3", "g3+b3+d4", "d3+f#3+a3", "c3+e3+g3", "b2+d#3+f#3"];
    let one_deep = ["e1", "e1", "d2", "e1", "g1", "d2", "c2", "b1"];
    let two = ["c4+e4+g4", "d4+f#4+a4", "b3+d4+g4", "e4+g4+b4", "c4+e4+g4", "d4+f#4+a4", "b3+d#4+f#4", "b3+d#4+a4"];
    let two_deep = ["c2", "d2", "g1", "e1", "c2", "d2", "b1", "b1"];
    let theme = "e5:.5 e5:.5 b4 e5:.5 e5:.5 g5 | f#5:.5 e5:.5 d5 b4:2 | d5:.5 d5:.5 a4 d5:.5 d5:.5 f#5 | e5:4 | g5:.5 g5:.5 d5 g5:.5 g5:.5 b5 | a5:.5 g5:.5 f#5 d5:2 | e5 g5 c5 e5 | d#5:2 f#5:2 |";
    let song = "g5:3 e5 | a5:3 f#5 | b5:2 g5 d5 | e5:3 f#5 | g5:1.5 a5:.5 g5 e5 | f#5:1.5 g5:.5 a5:2 | b5 f#5 d#5 f#5 | b5:4 |";
    let run = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(bass, bar, deep, 0.25, "0.000.000.000.00").arpeggio(low, bar, deep, 0.5, "0.0.0.0.").arpeggio(banjo, bar, chords, 0.25, "0123012301230123");
        hold(t, choir, bar, 4, chords);
    };

    // 0: the whistle, which is two chords.
    t.play(steam.loud(1.5), 0, "e4+g4+b4+d5:3 - | e4+g4+b4+d5:1 -:3 | e4+g4+b4+d5:4 | -:4 |").arpeggio(low, 0, &["e1"; 4], 0.5, "0.0.0.0.");
    run(&mut t, 4, &one, &one_deep);
    t.play(lead, 4, theme);
    run(&mut t, 12, &one, &one_deep);
    t.play(lead, 12, theme).play(brass, 12, "e3:2 g3:2 | f#3:2 b2:2 | d3:2 f#3:2 | e3:4 | g3:2 b3:2 | a3:2 f#3:2 | c4:2 g3:2 | b3:4 |");
    run(&mut t, 20, &two, &two_deep);
    t.play(lead.loud(1.1), 20, song).play_moved(whistle, 20, -12, song);
    // 28: how far is it still?
    t.arpeggio(low, 28, &["e1", "e1", "f1", "f1", "e1", "e1", "b1", "b1"], 0.5, "00000000").arpeggio(banjo, 28, &["e3+g3+b3", "e3+g3+b3", "f3+a3+c4", "f3+a3+c4", "e3+g3+b3", "g3+bb3+d4", "f#3+a3+c4", "f#3+b3+d#4"], 0.25, "0.1.2.1.0.1.2.1.");
    t.play(brass, 28, "e3:4 | -:2 e3 g3 | f3:4 | -:2 f3 a3 | b3:4 | -:2 bb3 g3 | a3:2 c4:2 | b3:4 |").play(steam.loud(1.3), 34, "f#4+a4+c5:4 | f#4+b4+d#5:4 |");
    run(&mut t, 36, &one, &one_deep);
    t.play_moved(lead, 36, 0, theme).play(whistle, 36, theme).play(brass, 36, "e3:2 g3:2 | f#3:2 b2:2 | d3:2 f#3:2 | e3:4 | g3:2 b3:2 | a3:2 f#3:2 | c4:2 g3:2 | b3:4 |");
    for bar in [44, 52] {
        run(&mut t, bar, &two, &two_deep);
        t.play(lead.loud(1.15), bar, song).play_moved(whistle, bar, -12, song);
    }
    t.play(brass.loud(1.1), 52, "c4:4 | d4:4 | b3:2 d4:2 | e4:4 | c4:2 e4:2 | d4:2 f#4:2 | d#4:2 b3:2 | f#4:4 |").play(steam, 58, "f#4+b4+d#5:4 | a4+b4+d#5:4 |");

    rattle(&mut t, 0, 60, 1.1);
    for (bar, bars) in [(4, 24), (36, 24)] {
        t.drum(Kick, 0.40, 0.0, bar, bars, 0.5, "x.x.x.xx").drum(Snare, 0.30, 0.05, bar, bars, 0.5, "..x...xo").drum(Hat, 0.15, -0.35, bar, bars, 0.25, "x.oox.oox.oox.oo");
    }
    t.drum(Tom(65.0), 0.38, 0.0, 28, 8, 0.5, "x.x.x.xx").drum(Snare, 0.26, 0.05, 34, 2, 0.25, "o.o.o.o.ooooxxxx");
    for bar in [4, 12, 20, 36, 44, 52] {
        t.drum(Crash, 0.16, 0.3, bar, 1, 4.0, "x");
    }
    t
}
