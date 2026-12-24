//! The songs of a harbor above the clouds: the morning there, a ship that must not fall, and the bird that brings the
//! storm.

use crate::instruments::{Drum::*, Sound::*};
use crate::tape::{Part, Tape};
use crate::voyages::hold;

/// A riff for each bar, moved as far from the first chord as asked for.
fn under(t: &mut Tape, part: Part, bar: usize, steps: &[i32], riff: &str) {
    for (n, by) in steps.iter().enumerate() {
        t.play_moved(part, bar + n, *by, riff);
    }
}

/// The sun comes up from below, the mills begin to turn, and somebody whistles on the way to work.
pub fn the_harbor_wakes() -> Tape {
    let mut t = Tape::new(138.0, 4.0, 56, 0.54, 94);
    t.room_size = 0.7;
    let bass = Part::new(Contrabass, 0.36).room(0.12).gate(0.6);
    let pluck = Part::new(Pizzicato, 0.24).side(-0.4).room(0.25).gate(0.5);
    let harp = Part::new(Pluck, 0.15).side(0.4).room(0.4);
    let whistle = Part::new(Flute, 0.31).side(0.1).room(0.4).echo(0.12);
    let reed = Part::new(Clarinet, 0.24).side(-0.2).room(0.3);
    let wide = Part::new(Strings, 0.25).room(0.5);
    let bells = Part::new(MusicBox, 0.13).side(0.5).room(0.55).echo(0.2);
    let choir = Part::new(Choir, 0.17).room(0.7);
    let (g, a, c, d, e, b) = ("g3+b3+d4", "a3+c#4+e4", "c3+e3+g3", "d3+f#3+a3", "e3+g3+b3", "b3+d4+f#4");
    // The fourth step is higher than it ought to be, and so everything floats.
    let one = [g, a, c, g, e, a, c, d];
    let one_steps = [0, 2, 5, 0, -3, 2, 5, -5];
    let two = [c, d, b, e, c, a, d, d];
    let two_steps = [5, 7, 4, -3, 5, 2, -5, -5];
    let tune = "d5 g5:.5 a5:.5 b5 d6 | c#6:1.5 b5:.5 a5 e5 | g5 e5:.5 g5:.5 c6 b5 | d6:3 b5:.5 a5:.5 | g5 b5:.5 a5:.5 g5 e5 | a5:1.5 b5:.5 c#6 e6 | g6:1.5 e6:.5 c6 g5 | a5:2 f#5 a5 |";
    let answer = "e6:1.5 d6:.5 c6 g5 | f#6:1.5 e6:.5 d6 a5 | b5 d6 f#6 d6 | e6:3 b5 | c6:1.5 b5:.5 g5 e5 | c#6:1.5 b5:.5 a5 e5 | d6:2 a5:.5 b5:.5 c6:.5 a5:.5 | d6:3 - |";
    let calm = "g4:4 | f#4:2 a4:2 | b4:3 c5 | b4:4 | e4:4 | a4:2 g4:2 | a4:3 b4 | d5:4 |";
    let walk = "g2 d3:.5 g2:.5 b2 d3 |";
    let hops = ".0.1.2.1";

    t.arpeggio(harp, 0, &one, 0.5, "01234321").arpeggio(bells, 4, &one[4..], 1.0, "4.2.");
    t.play(wide.loud(0.8), 0, "d4:4 | e4:4 | g4:4 | d4:4 | b3:4 | c#4:4 | e4:4 | f#4:4 |");
    for (bar, melody, chords, steps) in [(8, tune, &one, &one_steps), (16, answer, &two, &two_steps), (32, tune, &one, &one_steps), (40, answer, &two, &two_steps), (48, tune, &one, &one_steps)] {
        under(&mut t, bass, bar, steps, walk);
        t.arpeggio(pluck, bar, chords, 0.5, hops).play(whistle, bar, melody);
        if bar > 8 {
            t.arpeggio(harp, bar, chords, 0.5, "01234321").play_moved(reed, bar, -12, melody);
        }
        if bar > 30 {
            t.play_moved(wide.loud(1.1), bar, -12, melody).arpeggio(bells, bar, chords, 1.0, "4.23");
            hold(&mut t, choir, bar, 4, chords);
        }
    }
    // 24: a look over the edge.
    t.play(wide.loud(1.2), 24, calm).play_moved(reed, 24, 12, calm).arpeggio(harp, 24, &one, 0.5, "01234321").arpeggio(bells, 24, &one, 0.5, "4..3..2.");
    under(&mut t, bass, 24, &one_steps, "g2:4 |");
    hold(&mut t, choir.loud(1.2), 24, 4, &one);

    for (bar, bars) in [(8, 16), (32, 24)] {
        t.drum(Kick, 0.26, 0.0, bar, bars, 0.5, "x...x...").drum(Brush, 0.20, 0.2, bar, bars, 0.5, "..x...xo").drum(Rim, 0.09, -0.45, bar, bars, 0.25, "x..x..x.x..x.x..").drum(Hat, 0.06, 0.4, bar, bars, 0.5, "oxoxoxox");
    }
    t.drum(Snap, 0.14, 0.35, 16, 8, 1.0, ".x.x").drum(Snap, 0.14, 0.35, 32, 24, 1.0, ".x.x").drum(Heart, 0.30, 0.0, 24, 8, 1.0, "x..o");
    t.drum(Snare, 0.16, 0.0, 31, 1, 0.25, "o.o.o.o.ooooxxxx").wind(0.045, 300.0, 1200.0, 7.0);
    for bar in [8, 16, 32, 40, 48] {
        t.drum(Crash, 0.10, 0.3, bar, 1, 4.0, "x");
    }
    t
}

/// Four engines, and never all of them.
pub fn losing_height() -> Tape {
    let mut t = Tape::new(164.0, 4.0, 68, 0.5, 95);
    t.room_size = 0.6;
    let bass = Part::new(Acid(760.0), 0.27).room(0.05).gate(0.6);
    let deep = Part::new(Tuba, 0.30).room(0.1).gate(0.7);
    let motor = Part::new(Damped, 0.15).side(-0.35).room(0.12);
    let saw = Part::new(Chip(0.25), 0.07).side(0.4).room(0.15);
    let lead = Part::new(Strings, 0.33).side(0.1).room(0.3);
    let horn = Part::new(Organ, 0.19).side(-0.15).room(0.3);
    let alarm = Part::new(Chip(0.5), 0.10).side(0.3).room(0.3).echo(0.2);
    let choir = Part::new(Choir, 0.22).room(0.5);
    let (d, b, g, a, f, c) = ("d4+f4+a4", "bb3+d4+f4", "g3+bb3+d4", "a3+c#4+e4", "f3+a3+c4", "c4+e4+g4");
    let one = [d, d, b, b, g, g, a, a];
    let one_steps = [0, 0, -4, -4, 5, 5, -5, -5];
    let two = [f, c, g, d, b, c, a, a];
    let two_steps = [3, -2, 5, 0, -4, -2, -5, -5];
    let gallop = "d2:.5 d2:.25 d2:.25 d3:.5 d2:.5 d2:.5 d2:.25 d2:.25 a2:.5 c3:.5 |";
    let tune = "d5:1.5 e5:.5 f5 a5 | d6:3 c6:.5 a5:.5 | bb5:1.5 a5:.5 f5 d5 | f5:3 e5:.5 f5:.5 | g5:1.5 a5:.5 bb5 d6 | g6:2 f6 d6 | e6:1.5 d6:.5 c#6 a5 | e6:3 - |";
    let answer = "a5:1.5 c6:.5 f6 c6 | g6:1.5 f6:.5 e6 c6 | d6:1.5 bb5:.5 g5 bb5 | a5:3 d6 | f6:1.5 d6:.5 bb5 d6 | e6:1.5 c6:.5 g5 c6 | c#6 e6 a6 e6 | g6:2 e6 c#6 |";
    let turns = "0121012101210121";

    t.arpeggio(motor, 0, &one[..4], 0.25, turns);
    under(&mut t, bass.loud(0.8), 0, &one_steps[..4], gallop);
    for (bar, melody, chords, steps) in [(4, tune, &one, &one_steps), (12, answer, &two, &two_steps), (20, tune, &one, &one_steps), (44, tune, &one, &one_steps), (52, answer, &two, &two_steps), (60, tune, &one, &one_steps)] {
        under(&mut t, bass, bar, steps, gallop);
        t.arpeggio(motor, bar, chords, 0.25, turns).play(lead, bar, melody);
        if bar > 4 {
            t.play_moved(horn, bar, -12, melody).arpeggio(saw, bar, chords, 0.25, "0123210301232103");
        }
        if bar > 40 {
            under(&mut t, deep, bar, steps, "d2:1.5 d2:1.5 a2 |");
            hold(&mut t, choir, bar, 4, chords);
        }
    }
    // 28: one of them stands still, and then another one. It is quiet, and it goes down.
    for n in 0..8 {
        let by = -(n as i32);
        t.play_moved(deep, 28 + n, by, "d3:4 |").play_moved(choir, 28 + n, by, "d4+f4+ab4:4 |").play_moved(lead.loud(0.7), 28 + n, by, "ab5:2 f5:2 |");
        t.play(alarm, 28 + n, "a5:.5 -:.5 a5:.5 -:.5 eb5:1 -:1 |");
        t.play_changed(motor.loud(1.0 - 0.07 * n as f32), 28 + n, by, 1.0, if n < 4 { "d4:.5 f4:.5 d4:.5 f4:.5 d4:.5 f4:.5 d4:.5 f4:.5 |" } else { "d4 f4 d4 f4 |" });
    }
    // 36: somebody has got it going again.
    for n in 0..8 {
        let by = n as i32 - 5;
        t.play_moved(bass.loud(0.7 + 0.05 * n as f32), 36 + n, by, gallop).play_moved(motor, 36 + n, by, "a3:.25 c4:.25 e4:.25 c4:.25 a3:.25 c4:.25 e4:.25 c4:.25 a3:.25 c4:.25 e4:.25 c4:.25 a3:.25 c4:.25 e4:.25 c4:.25 |");
        t.play_moved(horn, 36 + n, by, "a3+e4:4 |").play_moved(lead.loud(0.8), 36 + n, by, "a4:.5 c5:.5 e5 a5:.5 e5:.5 c5 |");
    }

    for (bar, bars) in [(4, 24), (44, 24)] {
        t.drum(Kick, 0.42, 0.0, bar, bars, 0.25, "x...x..xx...x...").drum(Snare, 0.28, 0.05, bar, bars, 1.0, ".x.x").drum(Hat, 0.10, 0.35, bar, bars, 0.25, "x.oxx.oxx.oxx.ox").drum(Tom(92.0), 0.18, -0.4, bar, bars, 0.25, "......x......x.x");
    }
    t.drum(Hat, 0.09, 0.35, 0, 4, 0.25, "x.oxx.oxx.oxx.ox").drum(Snare, 0.24, 0.0, 3, 1, 0.25, "o.o.o.o.xxxxxxxx").drum(Snare, 0.13, -0.1, 52, 16, 0.25, "..o..o....o..o.o");
    t.drum(Heart, 0.55, 0.0, 28, 8, 1.0, "xo..").drum(Rim, 0.12, 0.4, 28, 8, 0.5, "x.x.x.x.");
    t.drum(Kick, 0.38, 0.0, 36, 8, 1.0, "xxxx").drum(Snare, 0.18, 0.05, 36, 6, 0.5, "..o...o.").drum(Snare, 0.26, 0.05, 42, 2, 0.25, "o.o.o.o.o.o.o.o.oooooooooxxxxxxx").wind(0.07, 260.0, 1400.0, 5.0);
    for bar in [4, 12, 20, 28, 44, 52, 60] {
        t.drum(Crash, 0.16, 0.3, bar, 1, 4.0, "x");
    }
    t
}

/// A waltz for something that is wider than a house. It only touches the ground if it has to.
pub fn the_storm_roc() -> Tape {
    let mut t = Tape::new(184.0, 3.0, 100, 0.5, 96);
    t.room_size = 0.9;
    let bass = Part::new(Tuba, 0.36).room(0.12).gate(0.7);
    let grit = Part::new(Acid(560.0), 0.18).room(0.08).gate(0.7);
    let lead = Part::new(Strings, 0.33).side(0.1).room(0.4);
    let horn = Part::new(Organ, 0.21).side(-0.15).room(0.4);
    let choir = Part::new(Choir, 0.29).room(0.6);
    let rain = Part::new(Damped, 0.13).side(0.45).room(0.3);
    let cry = Part::new(Theremin, 0.20).side(0.25).room(0.7).echo(0.2);
    let bell = Part::new(Bell, 0.20).side(-0.4).room(0.6);
    let (c, d, a, g, f, e, b) = ("c4+eb4+g4", "db4+f4+ab4", "ab3+c4+eb4", "g3+b3+d4", "f3+ab3+c4", "eb4+g4+bb4", "bb3+d4+f4");
    let one = [c, c, d, d, c, c, g, g, a, a, f, f, d, d, g, g];
    let one_steps = [0, 0, 1, 1, 0, 0, -5, -5, -4, -4, 5, 5, 1, 1, -5, -5];
    let two = [a, a, b, b, e, e, c, c, f, f, d, d, g, g, g, g];
    let two_steps = [-4, -4, -2, -2, 3, 3, 0, 0, 5, 5, 1, 1, -5, -5, -5, -5];
    let tune = "c5:2 g5 | eb5:2 c5 | db5:2 ab5 | f5:3 | g5:2 c6 | eb6:2 c6 | d6 b5 g5 | d6:3 | eb6:2 c6 | ab5:2 eb5 | f5:2 c6 | ab5:3 | f5:2 db6 | f6:2 db6 | b5 d6 f6 | g6:3 |";
    let answer = "c6:2 eb6 | ab6:3 | bb5:2 d6 | f6:3 | g6:2 eb6 | bb5:2 g5 | c6:2 eb6 | g6:3 | ab6:2 f6 | c6:2 ab5 | f6:2 db6 | ab5:3 | g5 b5 d6 | f6:2 d6 | g6:3 | g6:2 - |";
    let steps_ = "c2 c2:.5 c2:.5 g2 |";
    let storm = "012343";

    t.play(cry, 0, "g5:3 | c6:3 | -:3 | g5:2 ab5 | c6:3 | db6:3 | -:3 | b5:3 |").play(bell, 0, "c3:3 | -:3 | c3:3 | -:3 | db3:3 | -:3 | g2:3 | -:3 |");
    hold(&mut t, choir.loud(0.7), 0, 3, &one[..8]);
    for (bar, melody, chords, steps) in [(8, tune, &one, &one_steps), (24, answer, &two, &two_steps), (60, tune, &one, &one_steps), (76, answer, &two, &two_steps)] {
        under(&mut t, bass, bar, steps, steps_);
        under(&mut t, grit, bar, steps, steps_);
        hold(&mut t, choir, bar, 3, chords);
        t.play(lead, bar, melody).play_moved(horn, bar, -12, melody).arpeggio(rain, bar, chords, 0.5, storm);
        if bar > 50 {
            t.play_moved(cry, bar, 0, melody).arpeggio(bell, bar, chords, 3.0, "0");
        }
    }
    // 40: it circles, and only its shadow is there.
    t.play(cry.loud(1.3), 40, "c6:3 | -:3 | ab5:2 c6 | g5:3 | -:3 | f5:2 ab5 | db6:3 | b5:3 | c6:3 | -:3 | eb6:2 db6 | c6:3 |").play(bell, 40, "c3:3 | -:3 | ab2:3 | -:3 | f2:3 | -:3 | db3:3 | g2:3 | c3:3 | -:3 | ab2:3 | -:3 |");
    hold(&mut t, choir.loud(0.8), 40, 3, &[c, c, a, a, f, f, d, g, c, c, a, a]);
    // 52: and down.
    for n in 0..8 {
        let by = if n < 6 { 7 - 2 * n as i32 } else { -5 };
        t.play_moved(grit.loud(0.8 + 0.06 * n as f32), 52 + n, by, "c3:.5 c3:.5 c3:.5 c3:.5 c3:.5 c3:.5 |").play_moved(lead, 52 + n, by, "c6:.5 b5:.5 c6:.5 g5:.5 ab5:.5 g5:.5 |").play_moved(choir, 52 + n, by, "c4+gb4+c5:3 |");
    }
    under(&mut t, bass, 92, &[0, 1, 0, 1, 0, 1, -5, -5], steps_);
    under(&mut t, grit, 92, &[0, 1, 0, 1, 0, 1, -5, -5], steps_);
    hold(&mut t, choir, 92, 3, &[c, d, c, d, c, d, g, g]);
    t.play(lead, 92, "g5:2 eb5 | ab5:2 f5 | g5:2 c6 | db6:2 ab5 | eb6:2 c6 | f6:2 db6 | d6 b5 g5 | b5:3 |").arpeggio(rain, 92, &[c, d, c, d, c, d, g, g], 0.5, storm);

    for (bar, bars) in [(8, 32), (60, 40)] {
        t.drum(Kick, 0.46, 0.0, bar, bars, 0.5, "x....x").drum(Snare, 0.26, 0.05, bar, bars, 0.5, "..x.x.").drum(Tom(64.0), 0.30, -0.3, bar, bars, 0.5, "x..x.x......").drum(Hat, 0.09, 0.35, bar, bars, 0.5, "xoxoxo");
    }
    t.drum(Heart, 0.6, 0.0, 0, 8, 1.0, "x.....").drum(Heart, 0.6, 0.0, 40, 12, 1.0, "xo.").drum(Tom(54.0), 0.44, 0.0, 52, 6, 0.5, "x.x.x.").drum(Snare, 0.30, 0.0, 58, 2, 0.25, "o.o.o.o.o.o.xxxxxxxxxxxx").drum(Rim, 0.12, 0.45, 76, 24, 0.25, "x..x..x.x.x.").wind(0.09, 200.0, 1300.0, 8.0);
    for bar in [0, 8, 16, 24, 32, 40, 52, 60, 68, 76, 84, 92] {
        t.drum(Crash, 0.18, 0.3, bar, 1, 3.0, "x");
    }
    t
}
