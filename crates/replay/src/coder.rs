//! Squeezes yes-or-no choices into less than a bit each, when they can be guessed.
//!
//! This is an adaptive binary arithmetic coder. Every [`Bit`] remembers how often it was yes lately.
//! What describes the data is written once, for both directions: see [`Coder`].

/// The chance of a yes, out of 65536. One guess follows quickly and one slowly, and they are averaged.
#[derive(Clone, Copy)]
pub struct Bit(u16, u16);

impl Default for Bit {
    fn default() -> Self {
        Bit(1 << 15, 1 << 15)
    }
}

impl Bit {
    fn chance(self) -> u32 {
        ((u32::from(self.0) + u32::from(self.1)) / 2).clamp(32, 65_536 - 32)
    }
    fn learn(&mut self, yes: bool) {
        for (chance, speed) in [(&mut self.0, 4), (&mut self.1, 7)] {
            *chance = if yes { *chance + ((65_535 - *chance) >> speed) } else { *chance - (*chance >> speed) };
        }
    }
}

pub trait Coder {
    /// Writing, this puts `yes` down and returns it. Reading, it ignores `yes` and returns what was put down.
    fn bit(&mut self, model: &mut Bit, yes: bool) -> bool;

    /// A number of so many bits. `models` needs room for all numbers of that size.
    fn tree(&mut self, models: &mut [Bit], bits: u32, value: u32) -> u32 {
        let mut node = 1usize;
        for i in (0..bits).rev() {
            node = node << 1 | usize::from(self.bit(&mut models[node], value >> i & 1 == 1));
        }
        node as u32 - (1 << bits)
    }

    /// Any number, the smaller the better.
    fn number(&mut self, models: &mut Number, value: u32) -> u32 {
        // Its length first, then all but the first bit.
        let value = u64::from(value) + 1;
        let length = self.tree(&mut models.length, 6, value.ilog2()).min(32);
        let mut read = 1u64;
        for i in (0..length).rev() {
            let known = (length - i) as usize;
            // The last bits of long numbers are as good as random.
            let mut any = Bit::default();
            let model = if known <= 3 { &mut models.rest[length as usize][(read & 7) as usize] } else { &mut any };
            read = read << 1 | u64::from(self.bit(model, value >> i & 1 == 1));
        }
        (read - 1) as u32
    }
}

#[derive(Clone)]
pub struct Number {
    length: [Bit; 64],
    rest: [[Bit; 8]; 33],
}

impl Default for Number {
    fn default() -> Self {
        Number { length: [Bit::default(); 64], rest: [[Bit::default(); 8]; 33] }
    }
}

pub struct Encoder {
    low: u32,
    high: u32,
    out: Vec<u8>,
}

/// Where the yes ends and the no begins.
fn split(low: u32, high: u32, model: Bit) -> u32 {
    low + (u64::from(high - low) * u64::from(model.chance()) >> 16) as u32
}

impl Default for Encoder {
    fn default() -> Self {
        Encoder { low: 0, high: u32::MAX, out: vec![] }
    }
}

impl Coder for Encoder {
    fn bit(&mut self, model: &mut Bit, yes: bool) -> bool {
        let middle = split(self.low, self.high, *model);
        if yes {
            self.high = middle;
        } else {
            self.low = middle + 1;
        }
        model.learn(yes);
        while (self.low ^ self.high) >> 24 == 0 {
            self.out.push((self.high >> 24) as u8);
            self.low <<= 8;
            self.high = self.high << 8 | 255;
        }
        yes
    }
}

impl Encoder {
    pub fn finish(mut self) -> Vec<u8> {
        // As few bytes as it takes. Reading goes on with zeros after the end.
        for count in 0..=4 {
            let kept = if count == 0 { 0 } else { self.high & u32::MAX << (32 - 8 * count) };
            if kept >= self.low {
                self.out.extend_from_slice(&kept.to_be_bytes()[..count]);
                break;
            }
        }
        while self.out.last() == Some(&0) {
            self.out.pop();
        }
        self.out
    }
}

pub struct Decoder<'a> {
    low: u32,
    high: u32,
    now: u32,
    rest: std::slice::Iter<'a, u8>,
}

impl<'a> Decoder<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        let mut decoder = Decoder { low: 0, high: u32::MAX, now: 0, rest: bytes.iter() };
        for _ in 0..4 {
            decoder.now = decoder.now << 8 | decoder.next();
        }
        decoder
    }
    fn next(&mut self) -> u32 {
        self.rest.next().map_or(0, |b| u32::from(*b))
    }
}

impl Coder for Decoder<'_> {
    fn bit(&mut self, model: &mut Bit, _: bool) -> bool {
        let middle = split(self.low, self.high, *model);
        let yes = self.now <= middle;
        if yes {
            self.high = middle;
        } else {
            self.low = middle + 1;
        }
        model.learn(yes);
        while (self.low ^ self.high) >> 24 == 0 {
            self.low <<= 8;
            self.high = self.high << 8 | 255;
            self.now = self.now << 8 | self.next();
        }
        yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use boomboom_rules::Rng;

    #[test]
    fn everything_comes_back() {
        for seed in 0..300 {
            let mut rng = Rng::new(seed);
            let count = rng.below(400);
            // From mostly yes to mostly no.
            let odds = rng.below(100);
            let list: Vec<(bool, u32)> = (0..count)
                .map(|_| {
                    let size = rng.below(33);
                    (rng.below(100) < odds, if size == 0 { 0 } else { rng.next_u32() >> (32 - size) })
                })
                .collect();
            let run = |coder: &mut dyn FnMut(&mut Bit, &mut Number, (bool, u32)) -> (bool, u32)| {
                let (mut bit, mut number) = Default::default();
                list.iter().map(|item| coder(&mut bit, &mut number, *item)).collect::<Vec<_>>()
            };
            let mut encoder = Encoder::default();
            run(&mut |bit, number, (yes, n)| (encoder.bit(bit, yes), encoder.number(number, n)));
            let bytes = encoder.finish();
            let mut decoder = Decoder::new(&bytes);
            let back = run(&mut |bit, number, _| (decoder.bit(bit, false), decoder.number(number, 0)));
            assert_eq!(back, list, "seed {seed}");
        }
    }

    #[test]
    fn what_is_always_the_same_takes_no_room() {
        let mut encoder = Encoder::default();
        let mut bit = Bit::default();
        for _ in 0..100_000 {
            encoder.bit(&mut bit, true);
        }
        let size = encoder.finish().len();
        assert!(size < 120, "{size}");
    }
}
