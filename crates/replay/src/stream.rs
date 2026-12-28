//! What everybody pressed, as a list of changes, and how that becomes bytes.
//!
//! A round is 200 steps per second, but people change what they press only a few times in that. So
//! only steps where something is not as expected are written, with the number of steps between them.
//! What is held stays held; presses, such as dropping a bomb, last one step.

use crate::coder::{Bit, Coder, Number};
use boomboom_rules::{Dir, MAX_PLAYERS, PlayerInput};

pub type Inputs = [PlayerInput; MAX_PLAYERS];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Change {
    /// What a step is played with.
    Inputs(Inputs),
    /// Before a step: from now on everybody moves smoothly, or does not.
    Smooth(bool),
}

/// What a step is played with if nobody does anything new.
pub fn expected(inputs: &Inputs) -> Inputs {
    inputs.map(|i| PlayerInput { tapped: None, bomb: false, use_item: false, ..i })
}

/// What is known about one player's way of pressing things. Everybody has their own, as a stick and a
/// keyboard have little in common.
#[derive(Clone)]
struct Hands {
    has_changed: [Bit; 4],
    held_changed: [Bit; 2],
    held: Box<[[Bit; 16]; 16]>,
    tapped: Box<[[Bit; 8]; 16]>,
    bomb: [Bit; 2],
    use_item: [Bit; 2],
    use_held: [Bit; 4],
    face_changed: [Bit; 2],
    face: [[Bit; 8]; 5],
    stick_changed: [Bit; 4],
    axes: [Axis; 2],
    /// Whether this player and this stick changed last time.
    was_changed: bool,
    was_stick: bool,
}

#[derive(Clone)]
struct Axis {
    changed: [Bit; 4],
    at_rest: [Bit; 3],
    at_end: [Bit; 3],
    step: Box<[[Bit; 256]; 5]>,
    /// In which direction and how fast it moved last.
    pace: usize,
    was_changed: bool,
}

impl Default for Hands {
    fn default() -> Self {
        let b = Bit::default();
        let axis = Axis { changed: [b; 4], at_rest: [b; 3], at_end: [b; 3], step: Box::new([[b; 256]; 5]), pace: 2, was_changed: false };
        Hands {
            has_changed: [b; 4],
            held_changed: [b; 2],
            held: Box::new([[b; 16]; 16]),
            tapped: Box::new([[b; 8]; 16]),
            bomb: [b; 2],
            use_item: [b; 2],
            use_held: [b; 4],
            face_changed: [b; 2],
            face: [[b; 8]; 5],
            stick_changed: [b; 4],
            axes: [axis.clone(), axis],
            was_changed: false,
            was_stick: false,
        }
    }
}

/// In place of a direction: this player leaves the game. That happens once at most, so it is not worth a bit of its own.
const QUITS: u32 = 5;

fn number_of(dir: Option<Dir>) -> u32 {
    dir.map_or(0, |d| d as u32 + 1)
}
fn dir_of(number: u32) -> Option<Dir> {
    Dir::ALL.get((number as usize).wrapping_sub(1)).copied()
}

impl Axis {
    fn code(&mut self, c: &mut impl Coder, before: i8, now: i8) -> i8 {
        let context = usize::from(self.was_changed) + 2 * usize::from(before == 0);
        self.was_changed = c.bit(&mut self.changed[context], now != before);
        if !self.was_changed {
            self.pace = 2;
            return before;
        }
        let side = (before.signum() + 1) as usize;
        // Most of the time a stick is let go or pushed as far as it goes.
        let now = if before != 0 && c.bit(&mut self.at_rest[side], now == 0) {
            0
        } else if before.unsigned_abs() != 100 && c.bit(&mut self.at_end[side], now.unsigned_abs() == 100) {
            let mut sign = self.step[4][usize::from(before > 0)];
            let is_right = c.bit(&mut sign, now > 0);
            self.step[4][usize::from(before > 0)] = sign;
            if is_right { 100 } else { -100 }
        } else {
            before.wrapping_add(c.tree(&mut self.step[self.pace.min(4)], 8, u32::from(now.wrapping_sub(before) as u8)) as u8 as i8)
        };
        self.pace = match i32::from(now) - i32::from(before) {
            ..-12 => 0,
            -12..0 => 1,
            0 => 2,
            1..=12 => 3,
            _ => 4,
        };
        now
    }
}

impl Hands {
    fn code(&mut self, c: &mut impl Coder, before: &PlayerInput, now: &PlayerInput) -> PlayerInput {
        let mut next = *before;
        let bits = |held: [bool; 4]| held.iter().rev().fold(0u32, |all, on| all << 1 | u32::from(*on));
        let (old, new) = (bits(before.held), bits(now.held));
        // Sticks are what changes most often, so that comes first.
        let context = usize::from(self.was_stick) + 2 * usize::from(before.stick_x != 0 || before.stick_y != 0);
        self.was_stick = c.bit(&mut self.stick_changed[context], (now.stick_x, now.stick_y) != (before.stick_x, before.stick_y));
        if self.was_stick {
            next.stick_x = self.axes[0].code(c, before.stick_x, now.stick_x);
            next.stick_y = self.axes[1].code(c, before.stick_y, now.stick_y);
        }
        let stick = usize::from(self.was_stick);
        let mut difference = 0;
        if c.bit(&mut self.held_changed[stick], old != new) {
            difference = c.tree(&mut self.held[old as usize], 4, old ^ new);
        }
        next.held = std::array::from_fn(|i| (old ^ difference) >> i & 1 == 1);
        let quits = now.quits && !before.quits;
        let tapped = c.tree(&mut self.tapped[difference as usize], 3, if quits { QUITS } else { number_of(now.tapped) });
        next.tapped = dir_of(tapped);
        next.quits |= tapped == QUITS;
        next.bomb = c.bit(&mut self.bomb[stick], now.bomb);
        next.use_item = c.bit(&mut self.use_item[stick], now.use_item);
        let context = usize::from(before.use_held) + 2 * usize::from(next.use_item);
        next.use_held = c.bit(&mut self.use_held[context], now.use_held);
        if c.bit(&mut self.face_changed[stick], now.face != before.face) {
            next.face = dir_of(c.tree(&mut self.face[number_of(before.face) as usize], 3, number_of(now.face)));
        }
        next
    }
}

/// Carries on from one part of a file to the next, and so gets better at guessing.
#[derive(Clone)]
pub struct Stream {
    players: usize,
    last: Inputs,
    /// After which kind of change.
    gaps: [Number; 2],
    is_smooth: Bit,
    smooth: Bit,
    hands: Vec<Hands>,
}

impl Stream {
    pub fn new(players: usize) -> Self {
        Stream {
            players: players.min(MAX_PLAYERS),
            last: Inputs::default(),
            gaps: Default::default(),
            is_smooth: Bit::default(),
            smooth: Bit::default(),
            hands: vec![Hands::default(); players.min(MAX_PLAYERS)],
        }
    }

    /// `count` steps. Writing, `changes` are what is new in them, counted from 0; reading, they are
    /// not looked at. Calls `each` for every change.
    pub fn code(&mut self, c: &mut impl Coder, count: u32, changes: &[(u32, Change)], mut each: impl FnMut(u32, Change)) {
        let mut list = changes.iter();
        let mut at = 0u32;
        // Damaged files must not keep anybody busy forever.
        for _ in 0..count.saturating_mul(2).saturating_add(2) {
            let next = list.next();
            let context = usize::from(self.hands.iter().any(|h| h.was_stick));
            let gap = c.number(&mut self.gaps[context], next.map_or(count, |n| n.0) - at.min(count));
            at = at.saturating_add(gap);
            if at >= count {
                return;
            }
            let change = next.map(|n| n.1);
            if c.bit(&mut self.is_smooth, matches!(change, Some(Change::Smooth(_)))) {
                let smooth = c.bit(&mut self.smooth, change == Some(Change::Smooth(true)));
                each(at, Change::Smooth(smooth));
                continue;
            }
            let now = if let Some(Change::Inputs(inputs)) = change { inputs } else { Inputs::default() };
            let before = expected(&self.last);
            self.last = before;
            let mut has_other = false;
            for i in 0..self.players {
                let hands = &mut self.hands[i];
                let context = usize::from(hands.was_changed) + 2 * usize::from(has_other);
                hands.was_changed = c.bit(&mut hands.has_changed[context], now[i] != before[i]);
                has_other |= hands.was_changed;
                if hands.was_changed {
                    self.last[i] = hands.code(c, &before[i], &now[i]);
                } else {
                    hands.was_stick = false;
                }
            }
            each(at, Change::Inputs(self.last));
            at += 1;
        }
    }
}
