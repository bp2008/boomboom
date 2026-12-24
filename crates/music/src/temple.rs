//! The songs of a temple that has sunk into the sea: the light that still gets there, somebody who has lived in it for
//! a thousand years, and what lives below.

use crate::instruments::{Drum::*, Sound::*};
use crate::tape::{Part, Tape};
use crate::voyages::hold;

/// A riff for each bar, moved as far from the first chord as asked for.
fn under(t: &mut Tape, part: Part, bar: usize, steps: &[i32], riff: &str) {
    for (n, by) in steps.iter().enumerate() {
        t.play_moved(part, bar + n, *by, riff);
    }
}

/// A boat song, heard from below the boat.
pub fn light_from_above() -> Tape {
    let mut t = Tape::new(150.0, 3.0, 88, 0.5, 91);
    t.room_size = 0.95;
    let bass = Part::new(Contrabass, 0.36).room(0.2);
    let harp = Part::new(Pluck, 0.17).side(-0.3).room(0.5);
    let drops = Part::new(Glass, 0.12).side(0.45).room(0.65).echo(0.3);
    let pipe = Part::new(Flute, 0.30).side(0.1).room(0.5).echo(0.12);
    let wide = Part::new(Strings, 0.24).side(-0.1).room(0.55);
    let choir = Part::new(Choir, 0.20).room(0.7);
    let foam = Part::new(Bubble, 0.13).side(0.55).room(0.4);
    let (f, g, a, e, d) = ("f3+a3+c4", "g3+b3+d4", "a3+c4+e4", "e3+g3+b3", "d3+f3+a3");
    let (c, b) = ("c3+e3+g3", "bb2+d3+f3");
    let one = [f, f, g, g, e, a, d, g, f, f, g, g, a, e, f, c];
    let one_steps = [0, 0, 2, 2, -1, 4, -3, 2, 0, 0, 2, 2, 4, -1, 0, -5];
    let two = [d, d, b, b, c, c, a, a, d, d, b, b, c, c, f, f];
    let two_steps = [-3, -3, 5, 5, -5, -5, 4, 4, -3, -3, 5, 5, -5, -5, 0, 0];
    let tune = "c5:2 a4 | e5:2 c5 | d5:2 b4 | g5:3 | b5:2 g5 | a5:2 e5 | f5 e5 d5 | d5:3 | c5:2 a4 | f5:2 c5 | b5:2 g5 | d6:3 | c6:2 a5 | b5:2 g5 | a5 f5 c5 | g5:3 |";
    let answer = "f5:1.5 e5:.5 d5 | a5:3 | bb5:1.5 a5:.5 f5 | d5:3 | e5:1.5 f5:.5 g5 | c6:3 | a5:1.5 g5:.5 e5 | c5:3 | f5:1.5 e5:.5 d5 | d6:3 | bb5:1.5 d6:.5 f6 | d6:3 | e6:1.5 d6:.5 c6 | g5:3 | a5:3 | c6:3 |";
    let row = "f2:2 c3 |";
    let ripple = "012343";

    t.arpeggio(harp, 0, &one[..8], 0.5, ripple).arpeggio(drops, 4, &one[4..8], 1.5, "42");
    under(&mut t, bass.loud(0.8), 4, &one_steps[4..8], "f2:3 |");
    under(&mut t, bass, 8, &one_steps, row);
    t.arpeggio(harp, 8, &one, 0.5, ripple).play(pipe, 8, tune);
    under(&mut t, bass, 24, &two_steps, row);
    t.arpeggio(harp, 24, &two, 0.5, ripple).play_moved(wide.loud(1.2), 24, -12, answer).play(pipe.loud(0.8), 24, answer);
    hold(&mut t, choir, 24, 3, &two);
    // 40: behind the gate it is dark, and something there opens an eye.
    let dark = ["db3+f3+ab3+c4", "db3+f3+ab3+c4", "eb3+g3+bb3+db4", "eb3+g3+bb3+db4", "c3+eb3+g3+bb3", "f3+ab3+c4+eb4", "db3+f3+ab3+c4", "c3+e3+g3+bb3"];
    for bar in [40, 48] {
        hold(&mut t, choir.loud(1.1), bar, 3, &dark);
        under(&mut t, bass, bar, &[-4, -4, -2, -2, -5, 0, -4, -5], "f2:3 |");
        t.arpeggio(drops, bar, &dark, 0.5, "0.3.2.");
    }
    t.play(wide, 40, "f4:3 | ab4:2 c5 | bb4:3 | g4:3 | eb5:2 g4 | ab4:3 | f4:2 ab4 | g4:3 |");
    t.play(pipe.loud(0.9), 48, "c6:3 | ab5:2 f5 | g5:2 bb5 | db6:3 | c6:2 g5 | eb6:2 c6 | ab5 f5 db5 | e5:3 |").arpeggio(harp.loud(0.8), 48, &dark, 0.5, ripple);
    under(&mut t, bass.loud(1.1), 56, &one_steps, row);
    t.arpeggio(harp, 56, &one, 0.5, ripple).play(pipe, 56, tune).play_moved(wide, 56, -12, tune).arpeggio(drops, 56, &one, 1.5, "42");
    hold(&mut t, choir, 56, 3, &one);
    under(&mut t, bass.loud(1.1), 72, &two_steps, row);
    t.arpeggio(harp, 72, &two, 0.5, ripple).play(wide.loud(1.2), 72, answer).play(pipe.loud(0.8), 72, answer);
    hold(&mut t, choir, 72, 3, &two);

    for (bar, bars) in [(0, 8), (24, 16), (72, 16)] {
        t.arpeggio(foam, bar, &vec!["f5+a5+c6+f6"; bars], 0.5, ".....0.......1...2..3...");
    }
    for (bar, bars) in [(8, 32), (56, 32)] {
        t.drum(Heart, 0.40, 0.0, bar, bars, 1.0, "x..").drum(Brush, 0.13, 0.25, bar, bars, 0.5, "..o.oo").drum(Rim, 0.07, -0.5, bar, bars, 0.5, "...x..");
    }
    t.drum(Heart, 0.5, 0.0, 40, 16, 1.0, "xo.").wind(0.05, 220.0, 700.0, 8.0);
    for bar in [24, 56, 72] {
        t.drum(Crash, 0.09, 0.3, bar, 1, 3.0, "x");
    }
    t
}

/// It has been here for longer than the temple, and it does not hurry: three steps, two steps, two steps.
pub fn the_old_one() -> Tape {
    let mut t = Tape::new(108.0, 3.5, 56, 0.5, 92);
    t.room_size = 0.9;
    let bass = Part::new(Contrabass, 0.40).room(0.15);
    let lute = Part::new(Pluck, 0.20).side(-0.4).room(0.3);
    let harp = Part::new(Pizzicato, 0.16).side(0.45).room(0.35);
    let pipe = Part::new(Clarinet, 0.25).side(-0.1).room(0.4).echo(0.12);
    let flute = Part::new(Flute, 0.24).side(0.25).room(0.5);
    let whale = Part::new(Theremin, 0.24).room(0.8).echo(0.2);
    let wide = Part::new(Strings, 0.22).room(0.5);
    let choir = Part::new(Choir, 0.22).room(0.7);
    let (d, c, a, f, g, b, y) = ("d3+f3+a3", "c3+e3+g3", "a3+c4+e4", "f3+a3+c4", "g3+bb3+d4", "bb2+d3+f3", "a2+c#3+e3");
    let one = [d, c, d, a, f, c, g, y];
    let one_steps = [0, -2, 0, -5, 3, -2, 5, -5];
    let two = [d, b, c, f, g, d, y, d];
    let two_steps = [0, -4, -2, 3, 5, 0, -5, 0];
    let song = [b, f, g, d, "eb3+g3+bb3", b, y, y];
    let song_steps = [-4, 3, 5, 0, 1, -4, -5, -5];
    let tune = "d5:1.5 e5 f5 | g5:1.5 e5 c5 | d5:1.5 a5 f5 | e5:3.5 | f5:1.5 a5 c6 | g5:1.5 e5 g5 | bb5:1.5 a5 g5 | a5:3.5 |";
    let answer = "a5:1.5 d6 c6 | bb5:1.5 f5 d5 | c6:1.5 g5 e5 | a5:2.5 f5 | g5:1.5 a5 bb5 | a5:1.5 f5 d5 | c#5:1.5 e5 g5 | d5:3.5 |";
    let calls = "d5:2.5 f5 | c5:3.5 | bb4:2.5 d5 | a4:3.5 | g5:2.5 eb5 | f5:3.5 | e5:2.5 c#5 | a4:3.5 |";
    let walk = "d2:1.5 a2 d2 |";
    let long = |t: &mut Tape, part: Part, bar: usize, chords: &[&str]| {
        for (n, chord) in chords.iter().enumerate() {
            t.play(part, bar + n, &format!("{chord}:3.5 |"));
        }
    };

    // Somebody sings far away, and nobody has seen them yet.
    t.play(whale, 0, "d4:3.5 | a4:2.5 g4 | f4:3.5 | e4:2.5 a4 |").play(choir, 0, "d3+a3:3.5 | d3+a3:3.5 | d3+a3:3.5 | a2+e3:3.5 |");
    for (bar, melody, chords, steps) in [(4, tune, &one, &one_steps), (12, answer, &two, &two_steps), (36, tune, &one, &one_steps), (44, answer, &two, &two_steps)] {
        under(&mut t, bass, bar, steps, walk);
        t.arpeggio(lute, bar, chords, 0.5, "0.12.21").play(pipe, bar, melody);
        if bar > 4 {
            t.arpeggio(harp, bar, chords, 0.5, ".3..3.4");
            long(&mut t, wide, bar, chords);
        }
        if bar > 30 {
            t.play_moved(flute, bar, 12, melody).play_moved(wide, bar, 0, melody);
            long(&mut t, choir, bar, chords);
        }
    }
    under(&mut t, bass, 20, &song_steps, "d2:3.5 |");
    t.play(whale.loud(1.2), 20, calls).arpeggio(harp, 20, &song, 0.5, "0123432");
    long(&mut t, choir, 20, &song);
    // 28: the way is blocked. It waits, and so does the song.
    for (n, (low, chord)) in [("d2", "d3+a3+eb4"), ("d2", "d3+a3+d4"), ("d2", "d3+bb3+eb4"), ("c#2", "c#3+g3+e4")].into_iter().enumerate() {
        t.play(bass.loud(1.1), 28 + 2 * n, &format!("{low}:1.5 {low} {low} | -:3.5 |")).play(choir, 28 + 2 * n, &format!("{chord}:3.5 | {chord}:3.5 |"));
    }
    t.play(whale, 28, "-:3.5 | a4:3.5 | -:3.5 | d5:2.5 a4 | -:3.5 | eb5:2.5 bb4 | -:3.5 | e5:3.5 |").arpeggio(lute, 32, &["d3+a3+eb4", "d3+a3+d4", "c#3+g3+e4", "a2+e3+g3+c#4"], 0.5, "0.12.21");
    under(&mut t, bass, 52, &[-4, -2, 0, 0], walk);
    t.play(whale, 52, "d5:2.5 bb4 | c5:2.5 e5 | d5:3.5 | a4:3.5 |").arpeggio(lute, 52, &[b, c, d, d], 0.5, "0.12.21");
    long(&mut t, choir, 52, &[b, c, d, d]);

    for (bar, bars) in [(4, 16), (36, 20)] {
        t.drum(Tom(88.0), 0.30, -0.15, bar, bars, 0.5, "x..o.o.").drum(Rim, 0.13, 0.4, bar, bars, 0.5, "..x..xx").drum(Brush, 0.10, 0.3, bar, bars, 0.25, "..o...o.o...o.");
    }
    t.drum(Snap, 0.13, 0.35, 12, 8, 0.5, "...x.x.").drum(Snap, 0.13, 0.35, 36, 16, 0.5, "...x.x.");
    t.drum(Heart, 0.5, 0.0, 0, 4, 0.5, "x......").drum(Heart, 0.45, 0.0, 20, 8, 0.5, "x..o...").drum(Tom(62.0), 0.40, 0.0, 28, 8, 0.5, "x..x.x........");
    for bar in [4, 20, 36, 44] {
        t.drum(Crash, 0.10, 0.3, bar, 1, 3.5, "x");
    }
    t
}

/// A little light, far below. How pretty it is. Come closer.
pub fn something_below() -> Tape {
    let mut t = Tape::new(158.0, 4.0, 72, 0.5, 93);
    t.room_size = 0.95;
    let bass = Part::new(Tuba, 0.34).room(0.12).gate(0.8);
    let grit = Part::new(Acid(620.0), 0.19).room(0.08).gate(0.7);
    let lure = Part::new(MusicBox, 0.24).side(0.25).room(0.7).echo(0.3);
    let glass = Part::new(Glass, 0.13).side(-0.5).room(0.6);
    let choir = Part::new(Choir, 0.27).room(0.6);
    let low = Part::new(Organ, 0.20).side(-0.1).room(0.45);
    let lead = Part::new(Strings, 0.30).side(0.1).room(0.4);
    let whale = Part::new(Theremin, 0.19).side(0.2).room(0.7);
    let one = ["e4+g4+b4", "f4+a4+c5", "e4+g4+b4", "d4+f#4+a4", "c4+e4+g4", "a3+c4+e4", "f#3+a3+c4", "b3+d#4+f#4"];
    let one_steps = [0, 1, 0, -2, -4, 5, 2, -5];
    let two = ["a3+c4+e4", "e4+g4+b4", "f4+a4+c5", "c4+e4+g4", "a3+c4+e4", "c4+e4+g4", "f#4+a4+c5", "b3+d#4+a4"];
    let two_steps = [5, 0, 1, -4, 5, -4, 2, -5];
    let light = "b5 g5 e5:2 | c6 a5 f5:2 | b5 g5 e6 b5 | a5:3 - | g5 e5 c5:2 | c6 a5 e5:2 | f#5 a5 c6 a5 | b5:3 - |";
    let hunt = "e2:.5 e2:.5 f2:.5 e2:.5 -:.5 e2:.5 e3:.5 b2:.5 |";
    let tune = "e5:1.5 f#5:.5 e5 b4 | c5:1.5 a4:.5 f5:2 | e5 g5 b5 g5 | f#5:2 d5:2 | c6:1.5 b5:.5 g5 e5 | a5:1.5 g5:.5 e5 c5 | f#5 a5 c6 a5 | b5:3 d#5 |";
    let answer = "b5:1.5 c6:.5 b5 g5 | a5:1.5 c6:.5 f6 c6 | b5 g5 e6 b5 | a5:2 f#5:2 | g5:1.5 a5:.5 c6 e6 | e6:1.5 d6:.5 c6 a5 | c6 a5 f#5 c6 | b5 d#6 f#6 a6 |";
    let cry = "c6:3 a5 | b5:3 g5 | a5:2 c6:2 | g5:3 e5 | c6:2 e6:2 | g6:3 e6 | c6:2 a5:2 | b5:4 |";

    t.play(lure, 0, light).play(low.loud(0.7), 4, "c2:4 | a1:4 | f#1:4 | b1:4 |");
    under(&mut t, bass, 8, &one_steps, hunt);
    under(&mut t, grit, 8, &one_steps, hunt);
    hold(&mut t, choir, 8, 4, &one);
    for (bar, melody) in [(16, tune), (24, answer), (56, tune), (64, answer)] {
        under(&mut t, bass, bar, &one_steps, hunt);
        under(&mut t, grit, bar, &one_steps, hunt);
        hold(&mut t, choir, bar, 4, &one);
        t.play(lead, bar, melody).play_moved(low, bar, -12, melody);
        if bar > 16 {
            t.arpeggio(glass, bar, &one, 0.5, "01234321");
        }
        if bar > 50 {
            t.play(lure.loud(0.8), bar, melody);
        }
    }
    under(&mut t, bass, 32, &two_steps, hunt);
    under(&mut t, grit, 32, &two_steps, hunt);
    hold(&mut t, choir.loud(1.15), 32, 4, &two);
    t.play(whale.loud(1.2), 32, cry).play_moved(lead, 32, -12, cry).arpeggio(glass, 32, &two, 0.5, "01234321");
    // 40: only the light again, and it is much closer.
    t.play(lure.loud(1.1), 40, light).play(low, 40, "e2:4 | f2:4 | e2:4 | d2:4 | c2:4 | a1:4 | f#1:4 | b1:4 |");
    t.play(bass, 40, "-:2 e2:.5 f2:.5 -:1 | -:4 | -:2 e2:.5 f2:.5 -:1 | -:4 | -:2 e2:.5 f2:.5 -:1 | -:2 e2:.5 f2:.5 -:1 | e2:.5 f2:.5 - e2:.5 f2:.5 - | b1:.5 c2:.5 b1:.5 c2:.5 b1:.5 c2:.5 b1:.5 c2:.5 |");
    // 48: it breathes in, and everything goes up with it.
    for n in 0..8 {
        let by = n as i32;
        t.play_moved(grit.loud(0.8 + 0.08 * n as f32), 48 + n, by, "e2:.5 e2:.5 e2:.5 e2:.5 e2:.5 e2:.5 e2:.5 e2:.5 |").play_moved(bass, 48 + n, by, "e2:2 e2:2 |");
        t.play_moved(choir.loud(0.7 + 0.08 * n as f32), 48 + n, by, "e3+bb3+e4:4 |").play_moved(whale, 48 + n, by, "e5:2 bb5:2 |");
    }

    t.drum(Heart, 0.6, 0.0, 0, 8, 1.0, "xo..").drum(Heart, 0.7, 0.0, 40, 8, 0.5, "x.o...x.");
    for (bar, bars) in [(8, 32), (56, 16)] {
        t.drum(Kick, 0.44, 0.0, bar, bars, 0.5, "x..x..x.").drum(Snare, 0.28, 0.05, bar, bars, 1.0, "..x.").drum(Tom(66.0), 0.26, -0.35, bar, bars, 0.25, "x.....x...x.xx..").drum(Hat, 0.10, 0.35, bar, bars, 0.5, "xoxoxoxo");
    }
    for (bar, bars) in [(24, 16), (56, 16)] {
        t.drum(Rim, 0.14, 0.5, bar, bars, 0.25, "..x..x....x..x.x").drum(Snare, 0.16, -0.1, bar, bars, 0.25, "..............oo");
    }
    t.drum(Tom(54.0), 0.42, 0.0, 48, 4, 1.0, "x.x.").drum(Tom(54.0), 0.42, 0.0, 52, 2, 0.5, "x.x.x.x.").drum(Snare, 0.24, 0.0, 54, 1, 0.5, "x.x.x.x.").drum(Snare, 0.30, 0.0, 55, 1, 0.25, "o.o.o.o.xxxxxxxx");
    for bar in [8, 16, 24, 32, 40, 56, 64] {
        t.drum(Crash, 0.16, 0.3, bar, 1, 4.0, "x");
    }
    t
}
