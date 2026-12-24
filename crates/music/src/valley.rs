//! The songs of the valley where the dinosaurs are: a nest in the jungle, a run through a canyon, and a tyrant.

use crate::instruments::{Drum::*, Sound::*};
use crate::tape::{Part, Tape};
use crate::voyages::hold;

/// Morning in a jungle that nobody has seen before: bones and pipes, drums from somewhere, and a wide tune for
/// something with a very long neck.
pub fn nest() -> Tape {
    let mut t = Tape::new(108.0, 4.0, 42, 0.5, 61);
    t.room_size = 0.8;
    let bass = Part::new(Contrabass, 0.40).room(0.15);
    let bones = Part::new(Bones, 0.27).side(-0.4).room(0.25);
    let more = Part::new(Bones, 0.20).side(0.5).room(0.3);
    let pipe = Part::new(Flute, 0.30).side(0.2).room(0.45).echo(0.2);
    let wide = Part::new(Strings, 0.27).side(-0.1).room(0.45);
    let horn = Part::new(Clarinet, 0.25).side(0.3).room(0.45);
    let choir = Part::new(Choir, 0.12).room(0.6);
    let one = ["g3+b3+d4", "f3+a3+c4", "c4+e4+g4", "g3+b3+d4", "g3+b3+d4", "f3+a3+c4", "a3+c4+e4", "d4+f#4+a4"];
    let one_deep = ["g1+d2+g2", "f1+c2+f2", "c2+g2+c3", "g1+d2+g2", "g1+d2+g2", "f1+c2+f2", "a1+e2+a2", "d2+a2+d3"];
    let two = ["c4+e4+g4", "d4+f#4+a4", "b3+d4+g4", "e4+g4+b4", "c4+e4+g4", "d4+f#4+a4", "g3+b3+d4", "d4+f#4+a4"];
    let two_deep = ["c2+g2+c3", "d2+a2+d3", "b1+g2+b2", "e2+b2+e3", "c2+g2+c3", "d2+a2+d3", "g1+d2+g2", "d2+a2+f#2"];
    let call = "d5:1.5 e5:.5 d5 b4 | c5:1.5 a4:.5 f4:2 | g4:.5 a4:.5 c5 e5 d5 | b4:3 - | d5:1.5 e5:.5 g5 e5 | f5:1.5 e5:.5 c5:2 | e5 d5 c5 a4 | d5:4 |";
    let song = "g4:2 c5 e5 | f#5:3 d5 | d5:2 g5 b5 | b5:3 g5 | e5:2 g5 c6 | a5:3 f#5 | g5:2 d5 b4 | a4:4 |";
    let dance = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(bass, bar, deep, 0.5, "0..1.0.2").arpeggio(bones, bar, chords, 0.25, "0.21.2101.21.102").arpeggio(more, bar, chords, 0.5, "..3.4.3.");
    };

    // Two bars in which it gets light.
    hold(&mut t, choir.loud(1.2), 0, 4, &["g3+d4+g4", "g3+d4+a4"]);
    t.play(pipe, 0, "-:2 d5:.5 g5:.5 d5 | -:2 e5:.5 a5:.5 e5 |").arpeggio(bones, 0, &["g3+b3+d4"; 2], 0.5, "0.12.1.2");
    dance(&mut t, 2, &one, &one_deep);
    t.play(pipe, 2, call);
    dance(&mut t, 10, &one, &one_deep);
    t.play(pipe, 10, call).play(horn, 10, "b4:4 | a4:4 | g4:4 | d4:2 g4:2 | b4:4 | a4:4 | a4:2 c5:2 | a4:2 f#4:2 |");
    dance(&mut t, 18, &two, &two_deep);
    hold(&mut t, choir, 18, 4, &two);
    t.play(wide, 18, song);
    // 26: she lifts her head, and looks around.
    hold(&mut t, choir.loud(1.4), 26, 4, &["eb3+bb3+g4", "f3+c4+a4", "g3+d4+b4", "g3+d4+b4", "eb3+bb3+g4", "f3+c4+a4", "d3+a3+f#4", "d3+a3+f#4"]);
    t.play(wide, 26, "g5:3 bb5 | a5:2 f5:2 | d5:4 | -:4 | g5:3 bb5 | c6:2 a5:2 | f#5:4 | a5:4 |").play(horn, 26, "eb4:4 | f4:4 | g4:2 b4:2 | d5:2 b4:2 | bb4:4 | a4:4 | d5:4 | c5:2 a4:2 |");
    t.play(bass, 26, "eb2:4 | f2:4 | g1:4 | g1:4 | eb2:4 | f2:4 | d2:4 | d2:2 d2 d2 |").arpeggio(more, 26, &["eb4+g4+bb4", "f4+a4+c5", "g4+b4+d5", "g4+b4+d5", "eb4+g4+bb4", "f4+a4+c5", "d4+f#4+a4", "d4+f#4+a4"], 0.5, "0.12.1.2");
    dance(&mut t, 34, &two, &two_deep);
    hold(&mut t, choir, 34, 4, &two);
    t.play(wide.loud(1.1), 34, song).play(pipe, 34, song).play(horn, 34, "e4:4 | a4:4 | g4:4 | g4:2 b4:2 | g4:4 | f#4:2 a4:2 | b4:2 g4:2 | f#4:4 |");

    for (bar, bars) in [(2, 24), (34, 8)] {
        t.drum(Tom(92.0), 0.30, -0.3, bar, bars, 0.5, "x..x..x.").drum(Tom(130.0), 0.22, 0.4, bar, bars, 0.25, "..o...x...o..xo.").drum(Brush, 0.14, 0.2, bar, bars, 0.5, ".xox.xox");
    }
    for (bar, bars) in [(10, 16), (34, 8)] {
        t.drum(Kick, 0.34, 0.0, bar, bars, 1.0, "x.x.").drum(Rim, 0.16, -0.5, bar, bars, 0.25, "x..x..x...x.x...");
    }
    t.drum(Tom(60.0), 0.46, 0.0, 26, 8, 2.0, "xo").drum(Tom(92.0), 0.26, -0.3, 33, 1, 0.25, "x.o.x.o.x.o.xxxx");
    t.wind(0.045, 350.0, 1800.0, 6.0);
    t
}

/// Something very heavy is right behind you, and does not stop.
pub fn run() -> Tape {
    let mut t = Tape::new(172.0, 4.0, 64, 0.5, 62);
    t.room_size = 0.6;
    let feet = Part::new(Tuba, 0.36).room(0.2).gate(0.6);
    let bass = Part::new(Contrabass, 0.36).room(0.1).gate(0.65);
    let saw = Part::new(Strings, 0.17).side(0.35).room(0.25).gate(0.55);
    let lead = Part::new(Strings, 0.29).side(-0.15).room(0.35);
    let brass = Part::new(Clarinet, 0.28).side(0.2).room(0.35);
    let bones = Part::new(Bones, 0.24).side(-0.45).room(0.2);
    let choir = Part::new(Choir, 0.12).room(0.6);
    let one = ["e3+g3+b3", "e3+g3+b3", "f3+a3+c4", "e3+g3+b3", "e3+g3+b3", "g3+b3+d4", "f3+a3+c4", "d#3+f#3+b3"];
    let one_deep = ["e1", "e1", "f1", "e1", "e1", "g1", "f1", "b1"];
    let two = ["a3+c4+e4", "c4+e4+g4", "g3+b3+d4", "d4+f#4+a4", "a3+c4+e4", "c4+e4+g4", "f3+a3+c4", "f#3+b3+d#4"];
    let two_deep = ["a1", "c2", "g1", "d2", "a1", "c2", "f1", "b1"];
    let theme = "e5 e5:.5 g5:.5 f#5 e5 | b4:3 e5:.5 g5:.5 | a5 g5:.5 f5:.5 e5 f5 | e5:3 - | e5 e5:.5 g5:.5 b5 g5 | d5:3 g5:.5 b5:.5 | c6 a5:.5 f5:.5 c5 a5 | b5:2 f#5:2 |";
    let song = "e5:2 a5 c6 | b5:1.5 g5:.5 e5:2 | d5:2 g5 b5 | a5:3 f#5 | e5:2 a5 c6 | e6:1.5 c6:.5 g5:2 | a5 c6 a5 f5 | f#5:2 d#5:2 |";
    let race = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(bass, bar, deep, 0.5, "00.00.00").arpeggio(feet, bar, deep, 1.0, "0...").arpeggio(saw, bar, chords, 0.5, "01210121");
    };

    // It is not there yet, but the water in the puddles trembles.
    t.play(feet.loud(1.2), 0, "e1:1 -:3 | -:4 | e1:1 -:3 | -:2 f1:2 |").arpeggio(saw, 0, &["e3+g3+b3", "e3+g3+b3", "e3+g3+b3", "f3+a3+c4"], 0.5, "0.0.0.01");
    race(&mut t, 4, &one, &one_deep);
    t.arpeggio(bones, 4, &one, 0.5, "..3.4.35");
    race(&mut t, 12, &one, &one_deep);
    t.play(lead, 12, theme);
    race(&mut t, 20, &one, &one_deep);
    t.play(lead, 20, theme).play_moved(brass, 20, -12, theme).arpeggio(bones, 20, &one, 0.5, "..3.4.35");
    race(&mut t, 28, &two, &two_deep);
    hold(&mut t, choir, 28, 4, &two);
    t.play(lead.loud(1.1), 28, song);
    // 36: behind a rock. It breathes, and turns its head.
    t.play(feet.loud(1.3), 36, "e1:1 -:3 | -:4 | f1:1 -:3 | -:4 | e1:1 -:3 | -:4 | bb1:1 -:3 | b1 b1 b1 b1 |");
    t.play(choir.loud(1.5), 36, "e3+b3+e4:8 | f3+c4+e4:8 | e3+b3+g4:8 | bb3+d4+f4:4 | b3+d#4+f#4:4 |");
    t.play(brass, 36, "-:4 | b4 bb4 b4:2 | -:4 | c5 b4 a4:2 | -:4 | g4 f#4 g4:2 | f5:4 | f#5:4 |").arpeggio(bones, 36, &["e3+g3+b3", "e3+g3+b3", "f3+a3+c4", "f3+a3+c4", "e3+g3+b3", "e3+g3+b3", "bb3+d4+f4", "b3+d#4+f#4"], 0.5, "0.1.2.1.");
    race(&mut t, 44, &two, &two_deep);
    hold(&mut t, choir, 44, 4, &two);
    t.play(lead.loud(1.1), 44, song).play(brass, 44, "a4:4 | g4:4 | b4:4 | a4:2 f#4:2 | a4:4 | c5:4 | a4:2 c5:2 | b4:4 |").arpeggio(bones, 44, &two, 0.5, "01234321");
    for bar in [52, 60] {
        let bars = if bar == 52 { 8 } else { 4 };
        race(&mut t, bar, &one[..bars], &one_deep[..bars]);
        t.arpeggio(bones, bar, &one[..bars], 0.5, "..3.4.35");
    }
    t.play(lead.loud(1.1), 52, theme).play_moved(lead.loud(0.8), 52, -12, theme).play_moved(brass, 52, -12, theme);
    t.play(brass, 60, "e4:4 | b4:4 | c5:2 a4:2 | b4:4 |");

    for (bar, bars) in [(4, 32), (44, 20)] {
        t.drum(Tom(55.0), 0.50, 0.0, bar, bars, 0.5, "x...x...").drum(Tom(92.0), 0.26, -0.35, bar, bars, 0.5, ".xx.ox.x").drum(Tom(130.0), 0.20, 0.4, bar, bars, 0.5, "x.ox.oxo");
    }
    for (bar, bars) in [(12, 24), (44, 20)] {
        t.drum(Snare, 0.28, 0.05, bar, bars, 0.5, "..x..ox.").drum(Hat, 0.14, -0.3, bar, bars, 0.5, "xoxoxoxo").drum(Kick, 0.38, 0.0, bar, bars, 0.5, "x.ox..x.");
    }
    t.drum(Tom(48.0), 0.62, 0.0, 0, 4, 1.0, "x.......").drum(Tom(48.0), 0.62, 0.0, 36, 8, 1.0, "x.......").drum(Heart, 0.5, 0.0, 36, 8, 1.0, "x.o.").drum(Snare, 0.24, 0.05, 43, 1, 0.25, "o.o.o.ooooooxxxx");
    for bar in [4, 12, 20, 28, 44, 52] {
        t.drum(Crash, 0.16, 0.3, bar, 1, 4.0, "x");
    }
    t
}

/// The tyrant itself, below a mountain that burns. It limps along in sevens.
pub fn tyrant() -> Tape {
    let mut t = Tape::new(152.0, 3.5, 64, 0.5, 63);
    t.room_size = 0.9;
    let low = Part::new(Tuba, 0.38).room(0.3).gate(0.8);
    let bass = Part::new(Contrabass, 0.36).room(0.15).gate(0.7);
    let choir = Part::new(Choir, 0.16).room(0.6);
    let saw = Part::new(Strings, 0.17).side(0.4).room(0.3).gate(0.6);
    let lead = Part::new(Strings, 0.30).side(-0.15).room(0.4);
    let brass = Part::new(Clarinet, 0.28).side(0.25).room(0.4);
    let pipes = Part::new(Organ, 0.13).room(0.4);
    let one = ["d3+f3+a3", "d3+f3+a3", "eb3+g3+bb3", "d3+f3+a3", "bb3+d4+f4", "g3+bb3+d4", "eb3+g3+bb3", "c#3+e3+a3"];
    let one_deep = ["d1+a1+d2", "d1+a1+d2", "eb1+bb1+eb2", "d1+a1+d2", "bb1+f2+bb2", "g1+d2+g2", "eb1+bb1+eb2", "a1+e2+a2"];
    let two = ["f3+a3+c4", "c4+e4+g4", "g3+bb3+d4", "d4+f4+a4", "bb3+d4+f4", "f3+a3+c4", "g3+bb3+eb4", "a3+c#4+e4"];
    let two_deep = ["f1+c2+f2", "c2+g2+c3", "g1+d2+g2", "d2+a2+d3", "bb1+f2+bb2", "f1+c2+f2", "eb2+bb2+eb3", "a1+e2+a2"];
    let theme = "d5:1.5 a4:.5 d5:.5 f5 | e5:.5 f5:.5 e5:.5 d5:2 | eb5:1.5 bb4:.5 eb5:.5 g5 | f5:.5 eb5:.5 f5:.5 d5:2 | f5:1.5 d5:.5 f5:.5 bb5 | a5:.5 bb5:.5 a5:.5 g5:2 | g5:1.5 eb5:.5 bb4:.5 g4 | a4:1.5 c#5:.5 e5:1.5 |";
    let song = "a5:2 c6:1.5 | g5:2 e5:1.5 | bb5:2 d6:1.5 | a5:3.5 | f5:2 bb5:1.5 | c6:2 a5:1.5 | g5:1.5 bb5:.5 eb6:1.5 | c#6:2 a5:1.5 |";
    let stomp = |t: &mut Tape, bar: usize, chords: &[&str], deep: &[&str]| {
        t.arpeggio(bass, bar, deep, 0.5, "0.00.0.").arpeggio(low, bar, deep, 0.5, "0..1.1.").arpeggio(saw, bar, chords, 0.25, "0121.121.121.1");
        for (n, chord) in chords.iter().enumerate() {
            t.play(choir, bar + n, &format!("{chord}:3.5 |")).play(pipes, bar + n, &format!("{chord}:3.5 |"));
        }
    };

    // Ash falls. One step, and one more.
    t.play(low.loud(1.2), 0, "d1:3.5 | -:3.5 | eb1:3.5 | -:3.5 |").play(choir.loud(1.3), 0, "d3+a3:7 | eb3+bb3:7 |").play(brass, 0, "-:3.5 | a4:.5 bb4:.5 a4:2.5 | -:3.5 | g4:.5 a4:.5 bb4:2.5 |");
    stomp(&mut t, 4, &one, &one_deep);
    t.play_moved(brass, 4, -12, theme);
    for (bar, by) in [(12, 1.0), (20, 1.08)] {
        stomp(&mut t, bar, &one, &one_deep);
        t.play(lead.loud(by), bar, theme);
    }
    t.play_moved(brass, 20, -12, theme);
    stomp(&mut t, 28, &two, &two_deep);
    t.play(lead.loud(1.1), 28, song).play_moved(brass, 28, -12, song);
    // 36: dazed. It shakes its head, and gets up again.
    t.play(low.loud(1.2), 36, "d1:3.5 | -:3.5 | db1:3.5 | -:3.5 | c1:3.5 | -:3.5 | a1:3.5 | a1:1.5 a1 a1 |");
    t.play(choir.loud(1.4), 36, "d3+a3+f4:7 | db3+ab3+f4:7 | c3+g3+eb4:7 | a2+e3+c#4:7 |");
    t.arpeggio(Part::new(Pizzicato, 0.32).side(0.3).room(0.4), 36, &["d3+f3+a3", "d3+f3+a3", "db3+f3+ab3", "db3+f3+ab3", "c3+eb3+g3", "c3+eb3+g3", "c#3+e3+a3", "c#3+e3+a3"], 0.5, "0.12.1.");
    t.play(Part::new(Theremin, 0.16).side(-0.3).room(0.6).echo(0.2), 36, "a4:3.5 | f4:3.5 | ab4:3.5 | f4:3.5 | g4:3.5 | eb5:3.5 | c#5:3.5 | e5:3.5 |");
    stomp(&mut t, 44, &two, &two_deep);
    t.play(lead.loud(1.1), 44, song).play(brass, 44, "c5:3.5 | c5:2 g4:1.5 | d5:3.5 | f4:2 a4:1.5 | d5:3.5 | f4:2 a4:1.5 | bb4:3.5 | a4:3.5 |");
    stomp(&mut t, 52, &one, &one_deep);
    t.play(lead.loud(1.1), 52, theme).play_moved(brass, 52, -12, theme);
    stomp(&mut t, 60, &one[..4], &one_deep[..4]);
    t.play(lead, 60, "d5:3.5 | f5:3.5 | g5:2 eb5:1.5 | d5:3.5 |");

    for (bar, bars) in [(4, 32), (44, 20)] {
        t.drum(Tom(52.0), 0.46, 0.0, bar, bars, 0.5, "x..x...").drum(Kick, 0.40, 0.0, bar, bars, 0.5, "x..x.x.").drum(Tom(92.0), 0.28, -0.35, bar, bars, 0.25, "..x.o...x.o.xo");
    }
    for (bar, bars) in [(12, 24), (44, 20)] {
        t.drum(Snare, 0.30, 0.05, bar, bars, 0.5, "..x..xo").drum(Hat, 0.14, 0.35, bar, bars, 0.5, "xooxoxo");
    }
    t.drum(Tom(48.0), 0.66, 0.0, 0, 4, 0.5, "x......").drum(Tom(48.0), 0.60, 0.0, 36, 8, 3.5, "xo").drum(Heart, 0.5, 0.0, 36, 8, 0.5, "x..x...").drum(Snare, 0.26, 0.05, 43, 1, 0.25, "o.o.o.o.ooxxxx");
    for bar in [4, 12, 20, 28, 44, 52, 60] {
        t.drum(Crash, 0.17, 0.3, bar, 1, 3.5, "x");
    }
    t.wind(0.07, 200.0, 900.0, 8.0);
    t
}
