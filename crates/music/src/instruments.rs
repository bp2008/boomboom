//! What the notes are played on. Everything is made of numbers, there are no recordings behind it.

use std::f32::consts::TAU;

pub const RATE: f32 = 44_100.0;

/// The same numbers every time.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// From 0 to 1.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    /// From -1 to 1.
    pub fn both(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n - 1)
    }
}

/// Two filters in one, which stay calm when their pitch moves.
#[derive(Default, Clone, Copy)]
pub struct Filter {
    a: f32,
    b: f32,
}

impl Filter {
    /// (low, band) parts of the sound. `ring` from 0 to nearly 1.
    pub fn step(&mut self, v: f32, cut: f32, ring: f32) -> (f32, f32) {
        let g = (std::f32::consts::PI * cut.clamp(15.0, RATE * 0.45) / RATE).tan();
        let k = 2.0 - 1.96 * ring;
        let high = (v - (g + k) * self.a - self.b) / (1.0 + g * (g + k));
        let band = g * high + self.a;
        let low = g * band + self.b;
        self.a = g * high + band;
        self.b = g * band + low;
        (low, band)
    }

    pub fn low(&mut self, v: f32, cut: f32) -> f32 {
        self.step(v, cut, 0.3).0
    }
}

/// Rounds the corners of a wave off, or high notes would whistle.
fn corner(phase: f32, step: f32) -> f32 {
    if phase < step {
        let t = phase / step;
        t + t - t * t - 1.0
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

fn saw(phase: f32, step: f32) -> f32 {
    2.0 * phase - 1.0 - corner(phase, step)
}

fn pulse(phase: f32, step: f32, width: f32) -> f32 {
    let other = (phase + 1.0 - width).fract();
    (if phase < width { 1.0 } else { -1.0 }) + corner(phase, step) - corner(other, step) + 1.0 - 2.0 * width
}

/// Rises, falls to a level, and dies away after the key is let go. All in seconds.
fn shape(t: f32, held: f32, rise: f32, fall: f32, level: f32, gone: f32) -> f32 {
    let on = |t: f32| if t < rise { t / rise } else { level + (1.0 - level) * (-(t - rise) / fall).exp() };
    if t < held { on(t) } else { on(held) * (1.0 - (t - held) / gone).max(0.0).powi(2) }
}

/// Sines that die away on their own: (pitch, loudness, seconds until a third is left).
fn struck(f: f32, parts: &[(f32, f32, f32)], seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0; (seconds * RATE) as usize];
    for &(ratio, loud, fade) in parts {
        if f * ratio > RATE * 0.42 {
            continue;
        }
        for (i, v) in out.iter_mut().enumerate() {
            let t = i as f32 / RATE;
            *v += loud * (TAU * (f * ratio * t).fract()).sin() * (-t / fade).exp();
        }
    }
    let (first, last) = (0.0015 * RATE, 0.02 * RATE);
    let n = out.len();
    for (i, v) in out.iter_mut().enumerate() {
        *v *= (i as f32 / first).min(1.0) * ((n - i) as f32 / last).min(1.0);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    /// The voices of old game consoles, with how wide the pulse is.
    Chip(f32),
    /// Their bass.
    Triangle,
    /// Many strings far away, with how bright they are.
    Pad(f32),
    /// A few strings close by.
    Strings,
    Organ,
    /// Soft pipes only.
    Flute,
    Pedal,
    MusicBox,
    /// The same with a finger on it, for quick notes, which would become a blur.
    Damped,
    Glass,
    Bones,
    Pizzicato,
    Contrabass,
    Tuba,
    Clarinet,
    /// Slides from note to note, and trembles.
    Theremin,
    Choir,
    Bell,
    /// A synthesizer that squelches, with how far it opens.
    Acid(f32),
    Pluck,
    Bubble,
}

impl Sound {
    /// Left and right. `from` is the pitch before, for those that slide.
    pub fn play(self, f: f32, held: f32, from: Option<f32>, dice: &mut Dice) -> Vec<[f32; 2]> {
        let both = |x: Vec<f32>| x.into_iter().map(|v| [v, v]).collect::<Vec<_>>();
        let long = |gone: f32| ((held + gone) * RATE) as usize;
        match self {
            Sound::Chip(width) => {
                let mut phase = 0.0;
                both((0..long(0.09)).map(|i| {
                    let t = i as f32 / RATE;
                    let tremble = 1.0 + 0.006 * ((t - 0.18) / 0.2).clamp(0.0, 1.0) * (TAU * 5.6 * t).sin();
                    let step = f * tremble / RATE;
                    phase = (phase + step).fract();
                    pulse(phase, step, width) * 0.5 * shape(t, held, 0.003, 0.12, 0.62, 0.08)
                }).collect())
            }
            Sound::Triangle => {
                let (mut phase, mut filter) = (0.0f32, Filter::default());
                both((0..long(0.05)).map(|i| {
                    let t = i as f32 / RATE;
                    phase = (phase + f / RATE).fract();
                    // In sixteen steps, as it was there.
                    let v = ((1.0 - 4.0 * (phase - 0.5).abs()) * 8.0).round() / 8.0;
                    filter.low(v, 5000.0) * shape(t, held, 0.003, 0.3, 0.8, 0.045)
                }).collect())
            }
            Sound::Pad(bright) => {
                let mut sides = [0, 1].map(|_| {
                    let voices: Vec<(f32, f32)> = (0..4).map(|k| (dice.unit(), 1.0 + (k as f32 - 1.5) * 0.0036 + dice.both() * 0.001)).collect();
                    (voices, Filter::default(), dice.unit())
                });
                let rise = (held * 0.35).min(1.4);
                (0..long(1.8)).map(|i| {
                    let t = i as f32 / RATE;
                    let loud = shape(t, held, rise, 1.0, 1.0, 1.8);
                    let mut out = [0.0; 2];
                    for (v, (voices, filter, turn)) in out.iter_mut().zip(&mut sides) {
                        let mut sum = 0.0;
                        for (phase, tune) in voices {
                            let step = f * *tune / RATE;
                            *phase = (*phase + step).fract();
                            sum += saw(*phase, step);
                        }
                        let cut = bright * (0.55 + 0.45 * loud) * (1.0 + 0.25 * (TAU * (0.13 * t + *turn)).sin());
                        *v = filter.step(sum * 0.22, cut, 0.25).0 * loud;
                    }
                    out
                }).collect()
            }
            Sound::Strings => {
                let mut sides = [0, 1].map(|_| ([dice.unit(), dice.unit(), dice.unit()], Filter::default()));
                (0..long(0.16)).map(|i| {
                    let t = i as f32 / RATE;
                    let loud = shape(t, held, 0.035, 0.25, 0.75, 0.16);
                    let mut out = [0.0; 2];
                    for (side, (v, (phases, filter))) in out.iter_mut().zip(&mut sides).enumerate() {
                        let mut sum = 0.0;
                        for (k, phase) in phases.iter_mut().enumerate() {
                            let turn = TAU * ((5.1 + 0.4 * k as f32) * t + side as f32 * 0.3);
                            let step = f * (1.0 + (k as f32 - 1.0) * 0.003 + 0.0035 * turn.sin()) / RATE;
                            *phase = (*phase + step).fract();
                            sum += saw(*phase, step);
                        }
                        *v = filter.step(sum * 0.3, (f * 5.0).clamp(1400.0, 5200.0), 0.2).0 * loud;
                    }
                    out
                }).collect()
            }
            Sound::Organ | Sound::Flute | Sound::Pedal => {
                let pipes: &[(f32, f32)] = match self {
                    Sound::Organ => &[(0.5, 0.35), (1.0, 1.0), (2.0, 0.75), (3.0, 0.32), (4.0, 0.42), (6.0, 0.16), (8.0, 0.2), (5.0, 0.06)],
                    Sound::Flute => &[(1.0, 1.0), (2.0, 0.22), (3.0, 0.09), (4.0, 0.1)],
                    _ => &[(1.0, 1.0), (2.0, 0.6), (3.0, 0.25), (4.0, 0.3), (0.5, 0.45)],
                };
                let turns: Vec<[f32; 2]> = pipes.iter().map(|_| [dice.unit(), dice.unit()]).collect();
                let mut wind = Filter::default();
                (0..long(0.12)).map(|i| {
                    let t = i as f32 / RATE;
                    let loud = shape(t, held, 0.022, 1.0, 1.0, 0.12);
                    let shake = 1.0 + 0.05 * (TAU * 5.4 * t).sin();
                    let puff = wind.step(dice.both(), (f * 2.0).min(6000.0), 0.8).1 * 0.12 * (-t / 0.03).exp();
                    let mut out = [puff; 2];
                    for (&(ratio, k), turn) in pipes.iter().zip(&turns) {
                        if f * ratio < 9000.0 {
                            for side in 0..2 {
                                let tune = 1.0 + (side as f32 - 0.5) * 0.0012;
                                out[side] += k * 0.3 * (TAU * (f * ratio * tune * t + turn[side]).fract()).sin();
                            }
                        }
                    }
                    out.map(|v| v * loud * shake)
                }).collect()
            }
            Sound::MusicBox => both(struck(f, &[(1.0, 0.7, 0.9), (2.0, 0.18, 0.5), (5.4, 0.12, 0.09), (8.9, 0.06, 0.04), (1.003, 0.2, 1.1)], 2.6)),
            Sound::Damped => both(struck(f, &[(1.0, 0.75, 0.2), (2.0, 0.22, 0.14), (5.4, 0.16, 0.06), (8.9, 0.09, 0.03), (1.003, 0.15, 0.24)], 0.9)),
            Sound::Glass => {
                let mut out = Vec::new();
                for i in 0..(3.6 * RATE) as usize {
                    let t = i as f32 / RATE;
                    let wobble = 1.0 + 0.002 * (TAU * 3.1 * t).sin();
                    let side = |tune: f32| {
                        let inner = (TAU * (f * 3.51 * t).fract()).sin() * 1.7 * (-t / 0.5).exp();
                        (TAU * (f * tune * wobble * t).fract() + inner).sin() * (-t / 1.0).exp()
                    };
                    let edge = (t / 0.004).min(1.0) * ((3.6 - t) / 0.1).min(1.0);
                    out.push([side(1.0) * 0.6 * edge, side(1.0023) * 0.6 * edge]);
                }
                out
            }
            Sound::Bones => {
                let mut x = struck(f, &[(1.0, 0.8, 0.13), (3.0, 0.4, 0.06), (6.1, 0.22, 0.025), (10.2, 0.1, 0.012)], 0.7);
                for (i, v) in x.iter_mut().take(400).enumerate() {
                    *v += dice.both() * 0.25 * (-(i as f32) / 70.0).exp();
                }
                both(x)
            }
            Sound::Pizzicato | Sound::Contrabass | Sound::Pluck => {
                // A string that is let go, and gets duller each time the wave comes back.
                let (keep, dull, seconds): (f32, f32, f32) = match self {
                    Sound::Pizzicato => (0.982, 0.5, 0.9),
                    Sound::Contrabass => (0.991, 0.42, 1.5),
                    _ => (0.994, 0.22, 1.6),
                };
                let length = RATE / f - dull;
                let whole = length.floor() as usize;
                let part = length - whole as f32;
                let mut soft = Filter::default();
                let bright = if self == Sound::Contrabass { 1500.0 } else { 5000.0 };
                let mut line: Vec<f32> = (0..=whole + 1).map(|_| soft.low(dice.both(), bright)).collect();
                let middle = line.iter().sum::<f32>() / line.len() as f32;
                let most = line.iter().fold(0.01f32, |a, v| a.max((v - middle).abs()));
                line.iter_mut().for_each(|v| *v = (*v - middle) / most);
                let n = (seconds.min(held + 0.5) * RATE) as usize;
                let (mut out, mut last) = (Vec::with_capacity(n), 0.0);
                let size = line.len();
                for i in 0..n {
                    // As long as the wave is, down to a part of a sample, or high notes would be out of tune.
                    let at = |back: usize| line[(i + 2 * size - back) % size];
                    let v = at(whole) * (1.0 - part) + at(whole + 1) * part;
                    let next = (v * (1.0 - dull) + last * dull) * keep;
                    last = v;
                    line[i % size] = next;
                    let t = i as f32 / RATE;
                    let body = if self == Sound::Contrabass { 0.5 * (TAU * (f * t).fract()).sin() * (-t / 0.35).exp() } else { 0.0 };
                    let end = ((n - i) as f32 / (0.06 * RATE)).min(1.0);
                    let damp = if t > held { (-(t - held) / 0.08).exp() } else { 1.0 };
                    out.push((v * 0.6 + body) * end * damp * (t / 0.002).min(1.0));
                }
                both(out)
            }
            Sound::Tuba | Sound::Clarinet => {
                let is_low = self == Sound::Tuba;
                let (mut phase, mut filter, mut breath) = (0.0, Filter::default(), Filter::default());
                both((0..long(0.09)).map(|i| {
                    let t = i as f32 / RATE;
                    let tremble = 1.0 + 0.004 * ((t - 0.25) / 0.3).clamp(0.0, 1.0) * (TAU * 5.0 * t).sin();
                    let step = f * tremble / RATE;
                    phase = (phase + step).fract();
                    let v = if is_low { saw(phase, step) } else { pulse(phase, step, 0.48) * 0.7 };
                    let loud = shape(t, held, 0.03, 0.2, 0.72, 0.09);
                    let cut = if is_low { 160.0 + 620.0 * loud } else { (f * 3.4).clamp(700.0, 3600.0) * (0.5 + 0.5 * loud) };
                    let air = breath.step(dice.both(), f * 3.0, 0.5).1 * 0.02;
                    (filter.step(v, cut, 0.3).0 * 0.7 + air) * loud
                }).collect())
            }
            Sound::Theremin => {
                let (mut phase, from) = (0.0, from.unwrap_or(f * 0.94));
                both((0..long(0.22)).map(|i| {
                    let t = i as f32 / RATE;
                    let slide = f * (from / f).powf((-t / 0.045).exp());
                    let tremble = 1.0 + 0.011 * ((t - 0.12) / 0.35).clamp(0.0, 1.0) * (TAU * 5.8 * t).sin();
                    phase = (phase + slide * tremble / RATE).fract();
                    let a = TAU * phase;
                    (a.sin() + 0.28 * (2.0 * a).sin() + 0.12 * (3.0 * a).sin() + 0.04 * (4.0 * a).sin()) * 0.5
                        * shape(t, held, 0.06, 0.5, 0.85, 0.22)
                }).collect())
            }
            Sound::Choir => {
                let mut sides = [0, 1].map(|_| ([0; 5].map(|_| dice.unit()), [0; 5].map(|_| dice.unit()), [Filter::default(); 4]));
                let rise = (held * 0.3).min(0.5);
                (0..long(0.7)).map(|i| {
                    let t = i as f32 / RATE;
                    let loud = shape(t, held, rise, 1.0, 1.0, 0.7);
                    let mut out = [0.0; 2];
                    for (v, (phases, turns, mouth)) in out.iter_mut().zip(&mut sides) {
                        let mut sum = 0.0;
                        for (k, (phase, turn)) in phases.iter_mut().zip(turns).enumerate() {
                            let wobble = 0.005 * (TAU * ((4.6 + 0.3 * k as f32) * t + *turn)).sin();
                            let step = f * (1.0 + (k as f32 - 2.0) * 0.0028 + wobble) / RATE;
                            *phase = (*phase + step).fract();
                            sum += saw(*phase, step);
                        }
                        // "Oh"
                        let mouths = [(480.0, 0.9, 1.0), (820.0, 0.9, 0.6), (2500.0, 0.9, 0.13)];
                        for (filter, (pitch, ring, k)) in mouth.iter_mut().zip(mouths) {
                            *v += filter.step(sum * 0.12, pitch, ring).1 * k;
                        }
                        *v = (*v + mouth[3].low(sum * 0.12, 400.0) * 0.5) * loud;
                    }
                    out
                }).collect()
            }
            Sound::Bell => both(struck(f, &[
                (0.5, 0.35, 3.2), (1.0, 0.5, 2.2), (1.19, 0.35, 1.6), (1.5, 0.22, 1.2), (2.0, 0.45, 1.3),
                (2.52, 0.18, 0.7), (3.01, 0.2, 0.6), (4.17, 0.14, 0.35), (5.43, 0.1, 0.2), (0.501, 0.2, 3.4),
            ], 7.0)),
            Sound::Acid(open) => {
                let (mut phase, mut one, mut two) = (0.0, Filter::default(), Filter::default());
                let from = from.unwrap_or(f);
                both((0..long(0.04)).map(|i| {
                    let t = i as f32 / RATE;
                    let step = f * (from / f).powf((-t / 0.02).exp()) / RATE;
                    phase = (phase + step).fract();
                    let cut = 130.0 + open * (-t / 0.11).exp();
                    let v = one.step(saw(phase, step), cut, 0.78).0;
                    (two.low(v, cut * 2.5) * 1.5).tanh() * 0.75 * shape(t, held, 0.003, 0.3, 0.6, 0.035)
                }).collect())
            }
            Sound::Bubble => {
                let mut phase = 0.0;
                let up = 1.6 + dice.unit();
                both((0..(0.16 * RATE) as usize).map(|i| {
                    let t = i as f32 / RATE;
                    phase = (phase + f * (1.0 + up * (t / 0.16).powi(2)) / RATE).fract();
                    (TAU * phase).sin() * (t / 0.006).min(1.0) * (1.0 - t / 0.16).powf(1.5)
                }).collect())
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Drum {
    Kick,
    /// One that is hardly more than a heartbeat.
    Heart,
    Snare,
    Brush,
    Hat,
    Open,
    Rim,
    Snap,
    /// With its pitch.
    Tom(f32),
    Crash,
}

impl Drum {
    pub fn play(self, dice: &mut Dice) -> Vec<[f32; 2]> {
        let seconds = match self {
            Drum::Kick => 0.32,
            Drum::Heart | Drum::Tom(_) => 0.5,
            Drum::Snare | Drum::Snap => 0.24,
            Drum::Brush => 0.2,
            Drum::Hat => 0.07,
            Drum::Rim => 0.06,
            Drum::Open => 0.32,
            Drum::Crash => 1.8,
        };
        let (mut phase, mut one, mut two) = (0.0f32, Filter::default(), Filter::default());
        (0..(seconds * RATE) as usize).map(|i| {
            let t = i as f32 / RATE;
            let mut fall = |low: f32, more: f32, quick: f32| {
                phase = (phase + (low + more * (-t / quick).exp()) / RATE).fract();
                (TAU * phase).sin()
            };
            let hiss = dice.both();
            let mut thin = |cut: f32| hiss - one.low(hiss, cut);
            let v = match self {
                Drum::Kick => (fall(47.0, 170.0, 0.028) * 1.6).tanh() * (-t / 0.13).exp() + hiss * 0.12 * (-t / 0.003).exp(),
                Drum::Heart => fall(42.0, 40.0, 0.04) * (-t / 0.16).exp() * (t / 0.006).min(1.0),
                Drum::Snare => thin(1400.0) * 0.55 * (-t / 0.075).exp() + fall(178.0, 90.0, 0.02) * 0.5 * (-t / 0.06).exp(),
                Drum::Brush => two.step(hiss, 3400.0, 0.3).1 * 0.8 * (t / 0.03).min(1.0) * (-t / 0.06).exp(),
                Drum::Hat => thin(7500.0) * 0.5 * (-t / 0.018).exp(),
                Drum::Open => thin(6800.0) * 0.45 * (-t / 0.1).exp(),
                Drum::Rim => (two.step(hiss, 1750.0, 0.93).1 * 1.2 + fall(1650.0, 0.0, 1.0) * 0.4) * (-t / 0.012).exp(),
                Drum::Snap => {
                    let again: f32 = [0.0, 0.011, 0.021].iter().filter(|&&at| t >= at).map(|at| (-(t - at) / if *at > 0.02 { 0.045 } else { 0.004 }).exp()).sum();
                    two.step(hiss, 1900.0, 0.75).1 * again * 0.7
                }
                Drum::Tom(f) => fall(f, f * 0.7, 0.05) * (-t / 0.17).exp() + hiss * 0.08 * (-t / 0.008).exp(),
                Drum::Crash => thin(3800.0) * 0.35 * (-t / 0.45).exp(),
            };
            let end = ((seconds - t) / 0.01).min(1.0);
            [v * end, v * end]
        }).collect()
    }
}
