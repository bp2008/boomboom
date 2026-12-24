//! Puts notes on a tape whose end is glued to its beginning. So whatever still rings at the end can be heard
//! at the start, and nobody hears where a song begins again.

use crate::instruments::{Dice, Drum, Filter, RATE, Sound};

/// How somebody plays.
#[derive(Clone, Copy)]
pub struct Part {
    pub sound: Sound,
    pub loud: f32,
    /// -1 is left, 1 is right.
    pub side: f32,
    /// How much of it comes back from the walls.
    pub room: f32,
    /// How much of it is repeated a little later.
    pub echo: f32,
    /// How much of each note's time it sounds.
    pub gate: f32,
}

impl Part {
    pub const fn new(sound: Sound, loud: f32) -> Self {
        Part { sound, loud, side: 0.0, room: 0.2, echo: 0.0, gate: 0.95 }
    }
    pub const fn side(self, side: f32) -> Self {
        Part { side, ..self }
    }
    pub const fn room(self, room: f32) -> Self {
        Part { room, ..self }
    }
    pub const fn echo(self, echo: f32) -> Self {
        Part { echo, ..self }
    }
    pub const fn gate(self, gate: f32) -> Self {
        Part { gate, ..self }
    }
    pub fn loud(self, by: f32) -> Self {
        Part { loud: self.loud * by, ..self }
    }
}

pub struct Heard {
    pub from: f32,
    pub to: f32,
    pub key: i32,
    pub loud: f32,
    pub sound: Sound,
}

#[derive(Clone, Copy)]
pub enum Loud {
    Average(f32),
    /// Turned up as much as another one, see [`Mix::by`].
    Like(f32),
}

pub struct Mix {
    pub sound: Vec<[f32; 2]>,
    pub heard: Vec<Heard>,
    /// How much it was turned up.
    pub by: f32,
}

pub struct Tape {
    /// Beats in a minute, and in a bar.
    tempo: f32,
    bar: f32,
    /// Where the second half of a beat starts: 0.5 is even.
    swing: f32,
    /// In beats.
    pub echo_after: f32,
    pub room_size: f32,
    dry: Vec<[f32; 2]>,
    room: Vec<[f32; 2]>,
    echo: Vec<[f32; 2]>,
    dice: Dice,
    /// All notes, to look for wrong ones.
    pub heard: Vec<Heard>,
    /// How much of each instrument there is.
    much: std::collections::BTreeMap<String, f32>,
}

/// "c#4" is 61.
pub fn key(name: &str) -> i32 {
    let mut letters = name.chars();
    let step = match letters.next().unwrap() {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => panic!("{name:?} is no note"),
    };
    let rest = letters.as_str();
    let (by, octave) = match rest.as_bytes()[0] {
        b'#' => (1, &rest[1..]),
        b'b' => (-1, &rest[1..]),
        _ => (0, rest),
    };
    let octave: i32 = octave.parse().unwrap_or_else(|_| panic!("{name:?} is no note"));
    step + by + 12 * (octave + 1)
}

pub fn pitch(key: i32) -> f32 {
    440.0 * 2f32.powf((key - 69) as f32 / 12.0)
}

impl Tape {
    pub fn new(tempo: f32, bar: f32, bars: usize, swing: f32, seed: u64) -> Self {
        let empty = vec![[0.0; 2]; (bars as f32 * bar * 60.0 / tempo * RATE).round() as usize];
        Tape {
            tempo, bar, swing, echo_after: 0.75, room_size: 0.8,
            dry: empty.clone(), room: empty.clone(), echo: empty, dice: Dice::new(seed), heard: Vec::new(), much: Default::default(),
        }
    }

    /// How long so many bars are.
    pub fn samples(&self, bars: usize) -> usize {
        (self.seconds(bars as f32 * self.bar) * RATE).round() as usize
    }

    #[cfg(test)]
    pub fn samples_in_all(&self) -> usize {
        self.dry.len()
    }

    fn seconds(&self, beat: f32) -> f32 {
        let (whole, part) = (beat.floor(), beat - beat.floor());
        let part = if part < 0.5 { part * 2.0 * self.swing } else { self.swing + (part - 0.5) * 2.0 * (1.0 - self.swing) };
        (whole + part) * 60.0 / self.tempo
    }

    fn put(&mut self, at: f32, x: &[[f32; 2]], part: &Part, loud: f32, name: String) {
        *self.much.entry(name).or_default() += x.iter().flatten().map(|v| (v * loud * part.loud).powi(2)).sum::<f32>();
        let n = self.dry.len();
        // Neither side ever falls quite silent, or it would be unpleasant with headphones.
        let turn = (part.side.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let sides = [turn.cos() * 1.414, turn.sin() * 1.414].map(|k| k * loud * part.loud);
        let start = (at * RATE) as usize;
        for (i, v) in x.iter().enumerate() {
            let i = (start + i) % n;
            for side in 0..2 {
                let v = v[side] * sides[side];
                self.dry[i][side] += v;
                self.room[i][side] += v * part.room;
                self.echo[i][side] += v * part.echo;
            }
        }
    }

    fn one(&mut self, part: &Part, beat: f32, length: f32, key: i32, loud: f32, from: Option<i32>) {
        let at = self.seconds(beat);
        let held = (self.seconds(beat + length) - at) * part.gate;
        let x = part.sound.play(pitch(key), held, from.map(pitch), &mut self.dice);
        self.heard.push(Heard { from: at, to: at + held, key, loud: loud * part.loud, sound: part.sound });
        // Nobody hits every key equally hard, or exactly in time.
        let loud = loud * (1.0 + 0.06 * self.dice.both());
        let late = 0.004 * self.dice.unit();
        self.put(at + late, &x, part, loud, format!("{:?}", part.sound));
    }

    /// Plays "a4:1.5 c5+e5:.5 -:2 | ..." from the start of a bar on. "-" is a rest, "!" after a note is
    /// loud and "," is soft. Without a length a note is a beat long. A bar line in the wrong place is an error.
    pub fn play(&mut self, part: Part, bar: usize, notes: &str) -> &mut Self {
        self.play_moved(part, bar, 0, notes)
    }

    /// The same, some half tones higher.
    pub fn play_moved(&mut self, part: Part, bar: usize, by: i32, notes: &str) -> &mut Self {
        self.play_changed(part, bar, by, 1.0, notes)
    }

    /// The same, with every note so many times as long. Bars in the notes are then as much longer or shorter.
    pub fn play_changed(&mut self, part: Part, bar: usize, by: i32, stretch: f32, notes: &str) -> &mut Self {
        let start = bar as f32 * self.bar;
        let (mut beat, mut last) = (start, None);
        for word in notes.split_whitespace() {
            if word == "|" {
                let bars = (beat - start) / self.bar / stretch;
                assert!((bars - bars.round()).abs() < 1e-3, "a bar line at {bars} in {notes:?}");
                continue;
            }
            let (names, length) = word.split_once(':').unwrap_or((word, "1"));
            let length = length.parse::<f32>().unwrap_or_else(|_| panic!("{word:?} has no length")) * stretch;
            let (names, loud) = match names.as_bytes()[names.len() - 1] {
                b'!' => (&names[..names.len() - 1], 1.35),
                b',' => (&names[..names.len() - 1], 0.6),
                _ => (names, 1.0),
            };
            if names == "-" {
                last = None;
            } else {
                for name in names.split('+') {
                    let key = key(name) + by;
                    self.one(&part, beat, length, key, loud, last);
                    last = Some(key);
                }
            }
            beat += length;
        }
        let bars = (beat - start) / self.bar / stretch;
        assert!((bars - bars.round()).abs() < 1e-3, "{bars} bars in {notes:?}");
        self
    }

    /// Broken chords: which note of the bar's chord comes next, "." for none, every `step` beats.
    pub fn arpeggio(&mut self, part: Part, bar: usize, chords: &[&str], step: f32, order: &str) -> &mut Self {
        for (n, chord) in chords.iter().enumerate() {
            let keys: Vec<i32> = chord.split('+').map(key).collect();
            let steps = (self.bar / step).round() as usize;
            for (i, c) in order.chars().cycle().take(steps).enumerate() {
                if let Some(d) = c.to_digit(10) {
                    let d = d as usize;
                    let key = keys[d % keys.len()] + 12 * (d / keys.len()) as i32;
                    let beat = (bar + n) as f32 * self.bar + i as f32 * step;
                    self.one(&part, beat, step, key, if i % 4 == 0 { 1.0 } else { 0.8 }, None);
                }
            }
        }
        self
    }

    /// "x..o" is loud, nothing, nothing, soft. The pattern is repeated for so many bars.
    pub fn drum(&mut self, drum: Drum, loud: f32, side: f32, bar: usize, bars: usize, step: f32, pattern: &str) -> &mut Self {
        let part = Part { side, room: 0.12, ..Part::new(Sound::Triangle, loud) };
        let count = (bars as f32 * self.bar / step).round() as usize;
        for (i, c) in pattern.chars().filter(|c| *c != ' ').cycle().take(count).enumerate() {
            let loud = match c {
                'x' => 1.0,
                'o' => 0.5,
                _ => continue,
            };
            let x = drum.play(&mut self.dice);
            let at = self.seconds(bar as f32 * self.bar + i as f32 * step);
            let loud = loud * (1.0 + 0.1 * self.dice.both());
            self.put(at, &x, &part, loud, format!("{drum:?}"));
        }
        self
    }

    /// Wind, or something that breathes: it gets louder and quieter every so many bars.
    pub fn wind(&mut self, loud: f32, low: f32, high: f32, bars: f32) -> &mut Self {
        let n = self.dry.len();
        let turns = (n as f32 / RATE / (bars * self.bar * 60.0 / self.tempo)).round().max(1.0);
        for side in 0..2 {
            let hiss: Vec<f32> = (0..n).map(|_| self.dice.both()).collect();
            let mut filter = Filter::default();
            // Twice around, so that the end fits the beginning.
            for i in 0..2 * n {
                let turn = std::f32::consts::TAU * ((i % n) as f32 / n as f32 * turns + side as f32 * 0.12);
                let up = 0.5 - 0.5 * turn.cos();
                let up = up * (0.75 + 0.25 * (turn / turns * 3.0).sin());
                let v = filter.step(hiss[i % n], low + (high - low) * up, 0.72).1;
                if i >= n {
                    let v = v * loud * (0.12 + 0.88 * up);
                    self.dry[i - n][side] += v;
                    *self.much.entry("Wind".into()).or_default() += v * v;
                }
            }
        }
        self
    }

    /// How loud each instrument is on average, in thousandths.
    pub fn balance(&self) -> String {
        let count = 2.0 * self.dry.len() as f32;
        self.much.iter().map(|(name, much)| format!("{name} {:.0}", (much / count).sqrt() * 1000.0)).collect::<Vec<_>>().join(", ")
    }

    /// Everything together, as loud as asked for. Nothing gets louder than 0.95.
    pub fn finish(mut self, loud: Loud) -> Mix {
        let n = self.dry.len();
        // The echo wanders from one side to the other.
        let after = (self.echo_after * 60.0 / self.tempo * RATE) as usize;
        let mut line = vec![[0.0f32; 2]; after];
        let mut dull = [Filter::default(); 2];
        for i in 0..4 * n {
            let old = line[i % after];
            let new = self.echo[i % n];
            line[i % after] = [new[0] + dull[1].low(old[1], 2600.0) * 0.45, new[1] + dull[0].low(old[0], 2600.0) * 0.45];
            if i >= 3 * n {
                for side in 0..2 {
                    self.dry[i - 3 * n][side] += old[side];
                    self.room[i - 3 * n][side] += old[side] * 0.25;
                }
            }
        }
        for side in 0..2 {
            let spread = side * 23;
            let mut combs: Vec<(Vec<f32>, f32)> = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617].iter().map(|l| (vec![0.0; l + spread], 0.0)).collect();
            let mut blurs: Vec<Vec<f32>> = [556, 441, 341, 225].iter().map(|l| vec![0.0; l + spread]).collect();
            let keep = 0.7 + 0.28 * self.room_size;
            for i in 0..2 * n {
                let new = (self.room[i % n][0] + self.room[i % n][1]) * 0.03;
                let mut v = 0.0;
                for (line, dull) in &mut combs {
                    let at = i % line.len();
                    let old = line[at];
                    *dull = old * 0.7 + *dull * 0.3;
                    line[at] = new + *dull * keep;
                    v += old;
                }
                for line in &mut blurs {
                    let at = i % line.len();
                    let old = line[at];
                    line[at] = v + old * 0.5;
                    v = old - v;
                }
                if i >= n {
                    self.dry[i - n][side] += v;
                }
            }
        }
        // Nothing below what speakers can do.
        for side in 0..2 {
            let mut deep = Filter::default();
            for i in 0..2 * n {
                let v = self.dry[i % n][side];
                let low = deep.step(v, 28.0, 0.3).0;
                if i >= n {
                    self.room[i - n][side] = v - low;
                }
            }
        }
        let raw = self.room;
        // Loud peaks are bent instead of cut off.
        let turned_up = |by: f32| -> Vec<[f32; 2]> {
            raw.iter().map(|x| x.map(|v| {
                let a = (v * by).abs();
                let bent = if a < 0.6 { a } else { 0.6 + 0.35 * ((a - 0.6) / 0.35).tanh() };
                bent * v.signum()
            })).collect()
        };
        let by = match loud {
            Loud::Like(by) => by,
            Loud::Average(loud) => {
                // As that takes a little away, again until it fits.
                let measure = |x: &[[f32; 2]]| (x.iter().flatten().map(|v| v * v).sum::<f32>() / (2 * x.len()) as f32).sqrt();
                (0..6).fold(loud / measure(&raw), |by, _| by * loud / measure(&turned_up(by)))
            }
        };
        Mix { sound: turned_up(by), heard: self.heard, by }
    }
}
