//! The songs of a carnival after midnight: the midway, a carousel that goes a little too fast, and the ringmaster.

use crate::instruments::{Drum::*, Sound::*};
use crate::tape::{Part, Tape};
use crate::voyages::hold;

/// A riff for each bar, moved as far from the first chord as asked for.
fn under(t: &mut Tape, part: Part, bar: usize, steps: &[i32], riff: &str) {
    for (n, by) in steps.iter().enumerate() {
        t.play_moved(part, bar + n, *by, riff);
    }
}

/// A march for a steam organ that has seen better days.
pub fn step_right_up() -> Tape {
    let mut t = Tape::new(150.0, 4.0, 60, 0.54, 97);
    t.room_size = 0.6;
    let bass = Part::new(Tuba, 0.36).side(-0.1).room(0.12).gate(0.5);
    let off = Part::new(Organ, 0.15).side(-0.4).room(0.2).gate(0.35);
    let steam = Part::new(Flute, 0.27).side(0.2).room(0.3);
    let pipes = Part::new(Organ, 0.19).side(0.1).room(0.3);
    let reed = Part::new(Clarinet, 0.24).side(-0.25).room(0.25);
    let bells = Part::new(MusicBox, 0.13).side(0.5).room(0.45).echo(0.15);
    let plucks = Part::new(Pizzicato, 0.20).side(0.45).room(0.2).gate(0.5);
    let (c, g, a, d, f, e, x) = ("c4+e4+g4", "b3+d4+g4", "a3+c#4+g4", "a3+d4+f#4", "a3+c4+f4", "b3+e4+g4", "c4+eb4+ab4");
    let one = [c, x, c, a, d, g, c, g];
    let one_steps = [0, -4, 0, -3, 2, -5, 0, -5];
    let two = [f, f, c, a, d, d, g, g];
    let two_steps = [5, 5, 0, -3, 2, 2, -5, -5];
    let tune = "g5:.5 f#5:.5 g5:.5 e5:.5 c5 e5 | ab5:.5 g5:.5 ab5:.5 eb5:.5 c5 eb5 | g5:.5 a5:.5 g5:.5 e5:.5 c6 g5 | c#6:.5 b5:.5 a5:.5 g5:.5 e5 a5 | f#5:.5 g5:.5 a5:.5 f#5:.5 d5 f#5 | b5:.5 a5:.5 g5:.5 f5:.5 d5 b4 | c5:.5 e5:.5 g5:.5 b5:.5 c6 g5 | c6:2 g5:.5 g#5:.5 a5:.5 b5:.5 |";
    let answer = "c6:1.5 a5:.5 f5 a5 | c6:.5 d6:.5 c6:.5 a5:.5 f5:2 | e5:1.5 g5:.5 c6 e6 | c#6:3 a5 | d6:1.5 c6:.5 a5 f#5 | a5:.5 b5:.5 a5:.5 f#5:.5 d5:2 | g5:.5 a5:.5 b5:.5 c6:.5 d6 f6 | d6:.5 b5:.5 g5:.5 f5:.5 d5 g5 |";
    let calm = "c5:2 eb5:2 | f#5:3 g5 | ab5:2 g5:2 | eb5:4 | f5:2 ab5:2 | b5:3 c6 | d6:2 b5:2 | g5:4 |";
    let minor = ["c4+eb4+g4", "c4+eb4+f#4", "c4+f4+ab4", "c4+eb4+g4", "c4+f4+ab4", "b3+f4+ab4", "b3+d4+g4", "b3+d4+f4"];
    let hops = ".012.012";

    // A fanfare, and in they come.
    t.play(pipes.loud(1.2), 0, "g4:.5 g4:.25 g4:.25 c5 e5 g5 | ab5:.5 ab5:.25 ab5:.25 eb5 c5 ab4 | g4:.5 g4:.25 g4:.25 c5 e5 g5 | b5:.5 b5:.25 b5:.25 g5 d5:2 |");
    t.play_moved(reed, 0, -12, "g4:.5 g4:.25 g4:.25 c5 e5 g5 | ab5:.5 ab5:.25 ab5:.25 eb5 c5 ab4 | g4:.5 g4:.25 g4:.25 c5 e5 g5 | b5:.5 b5:.25 b5:.25 g5 d5:2 |");
    for (bar, melody, chords, steps) in [(4, tune, &one, &one_steps), (12, answer, &two, &two_steps), (20, tune, &one, &one_steps), (36, answer, &two, &two_steps), (44, tune, &one, &one_steps), (52, answer, &two, &two_steps)] {
        under(&mut t, bass, bar, steps, "c2 g2 c2 g2 |");
        t.arpeggio(off, bar, chords, 0.5, hops).play(steam, bar, melody);
        if bar > 4 {
            t.play_moved(pipes, bar, -12, melody).arpeggio(bells, bar, chords, 0.5, "4.2.3.2.");
        }
        if bar > 40 {
            t.play_moved(reed, bar, -5, "-:4 |").arpeggio(plucks, bar, chords, 0.25, "0123210301232103");
        }
    }
    // 28: behind the tents, where nobody laughs.
    t.play(reed.loud(1.1), 28, calm).play_moved(steam.loud(0.6), 28, 12, calm).arpeggio(bells, 28, &minor, 0.5, "4..3..2.").arpeggio(plucks, 28, &minor, 0.5, "0.1.2.1.");
    under(&mut t, bass.loud(0.9), 28, &[0, 0, 5, 0, 5, -1, -5, -5], "c2:2 -:2 |");
    hold(&mut t, off.gate(1.0).loud(0.7), 28, 4, &minor);

    t.drum(Snare, 0.16, 0.0, 0, 4, 0.25, "o.ooo.o.o.ooxxxx").drum(Snare, 0.22, 0.0, 35, 1, 0.25, "o.o.o.o.ooooxxxx");
    for (bar, bars) in [(4, 24), (36, 24)] {
        t.drum(Kick, 0.30, 0.0, bar, bars, 1.0, "x.x.").drum(Snare, 0.19, 0.1, bar, bars, 0.25, "....x..o....x.oo").drum(Rim, 0.10, -0.45, bar, bars, 0.25, "x..x..x.x..x.x..").drum(Hat, 0.07, 0.4, bar, bars, 0.5, "oxoxoxox");
    }
    t.drum(Heart, 0.30, 0.0, 28, 8, 1.0, "x..o").drum(Brush, 0.14, 0.2, 28, 8, 0.5, "..x...x.");
    for bar in [0, 4, 12, 20, 36, 44, 52] {
        t.drum(Crash, 0.13, 0.3, bar, 1, 4.0, "x");
    }
    t
}

/// A waltz that goes round, up and down. Now and then somebody turns the crank a little faster.
pub fn round_and_round() -> Tape {
    let mut t = Tape::new(186.0, 3.0, 96, 0.5, 98);
    t.room_size = 0.65;
    let bass = Part::new(Tuba, 0.31).side(-0.1).room(0.12).gate(0.6);
    let off = Part::new(Organ, 0.14).side(-0.35).room(0.25).gate(0.45);
    let organ = Part::new(Organ, 0.22).side(0.1).room(0.35);
    let boxes = Part::new(MusicBox, 0.27).side(0.25).room(0.45).echo(0.12);
    let steam = Part::new(Flute, 0.22).side(-0.2).room(0.4);
    let glitter = Part::new(MusicBox, 0.10).side(0.55).room(0.5).echo(0.2);
    let wide = Part::new(Strings, 0.22).room(0.5);
    let (d, a, b, e, g, x) = ("d4+f#4+a4", "c#4+e4+a4", "d4+f#4+b4", "d4+e4+g#4", "d4+g4+b4", "d4+f4+bb4");
    let one = [d, d, a, a, a, a, d, d, d, d, g, g, x, a, d, d];
    let one_steps = [0, 0, -5, -5, 7, -5, 0, 0, 0, 0, 5, 5, -4, -5, 0, 0];
    let two = [b, b, e, e, a, a, d, d, g, g, d, b, e, e, a, a];
    let two_steps = [-3, -3, 2, 2, -5, -5, 0, 0, 5, 5, 0, -3, 2, 2, -5, -5];
    let tune = "a5:2 f#5 | d5 e5 f#5 | g5:2 e5 | c#5:3 | g5:2 e5 | c#5 d5 e5 | f#5:2 a5 | d6:3 | a5:2 f#5 | d5 f#5 a5 | b5:2 d6 | g6:3 | f6:2 d6 | e6 c#6 a5 | d6:3 | a5 g#5 g5 |";
    let answer = "f#6:2 d6 | b5 c#6 d6 | e6:2 d6 | b5 g#5 e5 | c#6:2 e6 | a6:2 g6 | f#6:3 | d6 c#6 c6 | b5:2 d6 | g6 f#6 e6 | d6:2 a5 | b5 c#6 d6 | g#5:2 b5 | e6 d6 b5 | a5 b5 c#6 | e6:2 - |";
    let hops = ".12";
    let ripples = "012343";

    t.arpeggio(glitter.loud(1.5), 0, &one[..8], 0.5, ripples);
    hold(&mut t, wide.loud(0.7), 0, 3, &one[..8]);
    for (bar, melody, chords, steps) in [(8, tune, &one, &one_steps), (24, answer, &two, &two_steps), (56, tune, &one, &one_steps), (72, answer, &two, &two_steps)] {
        under(&mut t, bass, bar, steps, "d2:2 - |");
        t.arpeggio(off, bar, chords, 1.0, hops).play(boxes, bar, melody);
        if bar > 8 {
            t.play_moved(organ, bar, -12, melody).arpeggio(glitter, bar, chords, 0.5, ripples);
        }
        if bar > 50 {
            t.play(steam, bar, melody);
            hold(&mut t, wide, bar, 3, chords);
        }
    }
    // 40: it goes on while all the lamps are out.
    let dark = ["d4+f4+a4", "d4+f4+a4", "d4+f4+g#4", "d4+f4+g#4", "d4+g4+bb4", "d4+g4+bb4", "c#4+e4+a4", "c#4+e4+a4"];
    let shade = "a5:2 f5 | d5 e5 f5 | g#5:3 | f5:3 | bb5:2 g5 | d5 f5 g5 | a5:3 | e5:3 |";
    for (n, bar) in [40, 48].into_iter().enumerate() {
        t.play(boxes, bar, shade).arpeggio(glitter, bar, &dark, 0.5, "4.3.2.");
        under(&mut t, bass.loud(0.9), bar, &[0, 0, -6, -6, 5, 5, -5, -5], "d2:2 - |");
        if n > 0 {
            t.play_moved(steam, bar, -12, shade).arpeggio(off, bar, &dark, 1.0, hops);
        }
    }
    under(&mut t, bass, 88, &[0, 0, -4, -4, 0, 0, -5, -5], "d2:2 - |");
    t.arpeggio(off, 88, &[d, d, x, x, d, d, a, a], 1.0, hops).arpeggio(glitter, 88, &[d, d, x, x, d, d, a, a], 0.5, ripples);
    t.play(boxes, 88, "a5 d6 f#6 | a6:3 | bb5 d6 f6 | bb6:3 | a5 d6 f#6 | a6:2 f#6 | e6 c#6 a5 | g5 e5 c#5 |").play_moved(organ, 88, -12, "a5 d6 f#6 | a6:3 | bb5 d6 f6 | bb6:3 | a5 d6 f#6 | a6:2 f#6 | e6 c#6 a5 | g5 e5 c#5 |");

    for (bar, bars) in [(8, 32), (56, 40)] {
        t.drum(Kick, 0.25, 0.0, bar, bars, 1.0, "x..").drum(Brush, 0.16, 0.2, bar, bars, 0.5, "..x.xo").drum(Snap, 0.09, -0.4, bar, bars, 1.0, ".xx");
    }
    t.drum(Rim, 0.10, 0.4, 24, 16, 0.5, "x.xx.x").drum(Rim, 0.10, 0.4, 56, 40, 0.5, "x.xx.x").drum(Heart, 0.28, 0.0, 40, 16, 1.0, "x.o");
    for bar in [8, 24, 56, 72, 88] {
        t.drum(Crash, 0.09, 0.3, bar, 1, 3.0, "x");
    }
    t
}

/// A gallop for a gentleman with a moustache. Nothing is where it was a moment ago.
pub fn pick_a_hat() -> Tape {
    let mut t = Tape::new(168.0, 4.0, 72, 0.5, 99);
    t.room_size = 0.7;
    let bass = Part::new(Tuba, 0.36).side(-0.1).room(0.1).gate(0.5);
    let grit = Part::new(Acid(620.0), 0.17).room(0.06).gate(0.6);
    let off = Part::new(Organ, 0.16).side(-0.35).room(0.2).gate(0.35);
    let lead = Part::new(Strings, 0.31).side(0.1).room(0.3);
    let organ = Part::new(Organ, 0.21).side(-0.1).room(0.3);
    let reed = Part::new(Clarinet, 0.27).side(-0.25).room(0.3);
    let choir = Part::new(Choir, 0.23).room(0.5);
    let bells = Part::new(MusicBox, 0.14).side(0.5).room(0.45).echo(0.15);
    let saw = Part::new(Theremin, 0.17).side(0.3).room(0.6).echo(0.18);
    let (e, b, a, c, f, x) = ("e4+g4+b4", "d#4+f#4+a4", "e4+a4+c5", "e4+g4+c5", "f4+a4+c5", "e4+g4+bb4");
    let one = [e, e, b, b, a, e, f, b];
    let one_steps = [0, 0, -5, -5, 5, 0, 1, -5];
    let two = [c, c, x, x, a, f, b, b];
    let two_steps = [-4, -4, 3, 3, 5, 1, -5, -5];
    let tune = "e5:.5 d#5:.5 e5:.5 g5:.5 b5 g5 | e6:1.5 d#6:.5 e6 b5 | a5:.5 g#5:.5 a5:.5 c6:.5 b5 f#5 | d#5:3 b4 | c6:.5 b5:.5 a5:.5 e5:.5 a5 c6 | b5:.5 a5:.5 g5:.5 e5:.5 g5 b5 | a5:.5 g5:.5 f5:.5 c5:.5 f5 a5 | d#5:.5 e5:.5 f#5:.5 a5:.5 b5:2 |";
    let answer = "g5:1.5 e5:.5 c5 g5 | c6:.5 b5:.5 c6:.5 g5:.5 e5:2 | bb5:1.5 g5:.5 e5 bb5 | c#6:.5 c6:.5 c#6:.5 bb5:.5 g5:2 | e6:1.5 c6:.5 a5 c6 | f6:1.5 c6:.5 a5 f5 | d#6 f#6 a6 f#6 | b6:2 a6:.5 f#6:.5 d#6:.5 b5:.5 |";
    let gallop = "e2:.5 e3:.25 e3:.25 b2:.5 e3:.5 e2:.5 e3:.25 e3:.25 b2:.5 g2:.5 |";
    let hops = ".012.012";

    // Drums roll. Nobody breathes.
    t.drum(Snare, 0.17, 0.0, 0, 4, 0.25, "oooooooooooooooo").play(saw, 0, "e5:4 | f5:4 | g5:4 | bb5:4 |").play(bells, 0, "e6 -:3 | f6 -:3 | g6 -:3 | bb6 -:1 a6 f#6 |");
    for (bar, melody, chords, steps) in [(4, tune, &one, &one_steps), (12, answer, &two, &two_steps), (20, tune, &one, &one_steps), (40, tune, &one, &one_steps), (48, answer, &two, &two_steps), (56, tune, &one, &one_steps), (64, answer, &two, &two_steps)] {
        under(&mut t, bass, bar, steps, "e2 b2 e2 b2 |");
        under(&mut t, grit, bar, steps, gallop);
        t.arpeggio(off, bar, chords, 0.5, hops).play(lead, bar, melody);
        if bar > 4 {
            t.play_moved(organ, bar, -12, melody).arpeggio(bells, bar, chords, 0.5, "4.2.3.2.");
        }
        if bar > 36 {
            t.play(reed, bar, melody);
            hold(&mut t, choir, bar, 4, chords);
        }
    }
    // 28: the hats change places, each time one step higher.
    for n in 0..8 {
        let by = n as i32;
        t.play_moved(reed, 28 + n, by, if n % 2 == 0 { "e5:.5 g5:.5 e5:.5 bb5:.5 e5:.5 g5:.5 e5:.5 c#5:.5 |" } else { "bb5:.5 g5:.5 e5:.5 g5:.5 c#5:.5 e5:.5 g5:.5 e5:.5 |" });
        t.play_moved(bass, 28 + n, by, "e2 - bb2 - |").play_moved(bells, 28 + n, by, "e6:.5 -:1.5 bb5:.5 -:1.5 |").play_moved(off.loud(0.9), 28 + n, by, "- e4+g4+bb4 - e4+g4+bb4 |");
    }
    // 36: and stop. One of them it is.
    t.play(saw, 36, "b5:4 | c6:4 | b5:4 | a5:2 f#5:2 |").play(bells, 36, "b6:.5 -:3.5 | c7:.5 -:3.5 | b6:.5 -:.5 b6:.5 -:.5 b6:.5 -:1.5 | a6 f#6 d#6 b5 |");

    for (bar, bars) in [(4, 24), (40, 32)] {
        t.drum(Kick, 0.40, 0.0, bar, bars, 0.5, "x..xx...").drum(Snare, 0.25, 0.05, bar, bars, 0.25, "....x..o..o.x.oo").drum(Hat, 0.10, 0.35, bar, bars, 0.25, "x.oxx.oxx.oxx.ox");
    }
    t.drum(Rim, 0.14, 0.4, 28, 8, 0.25, "x..x..x.x..x.x..").drum(Brush, 0.16, -0.3, 28, 8, 0.5, "x.xxx.xx").drum(Heart, 0.5, 0.0, 28, 12, 1.0, "x.o.").drum(Snare, 0.16, 0.0, 36, 3, 0.25, "oooooooooooooooo").drum(Snare, 0.28, 0.0, 39, 1, 0.25, "oooooooooxxxxxxx");
    t.drum(Tom(70.0), 0.26, -0.3, 56, 16, 0.5, "x..x..x.");
    for bar in [4, 12, 20, 28, 40, 48, 56, 64] {
        t.drum(Crash, 0.16, 0.3, bar, 1, 4.0, "x");
    }
    t
}
