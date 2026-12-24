//! Something huge that comes after everybody from the left, along the whole stage. Whatever it gets to is gone, and
//! whoever it gets to is eaten. Bombs right in front of it hold it up for a moment.

use crate::{Item, ItemKind, Pos, Sound, TICK_MS, Tile, World};

/// Milliseconds per tile.
const PACE_MS: i64 = 2_300;
/// It has so many tiles to go before it is on the board.
const AWAY: i32 = 6;
/// How often it bites, and how hard.
const BITES_MS: i64 = 450;
const BITE: i32 = 34;
/// How long a bomb holds it up, and how soon another one can.
const HELD_MS: i64 = 2_600;
const HARDENED_MS: i64 = 6_000;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Chase {
    /// How long it has walked.
    walked: i64,
    pub held_until: i64,
    /// When it last got hold of somebody.
    pub bit_at: i64,
}

impl Chase {
    pub(crate) fn new() -> Self {
        Chase { walked: 0, held_until: -10_000, bit_at: -10_000 }
    }
    /// The last column that is lost.
    pub fn front(&self) -> i32 {
        (self.walked / PACE_MS) as i32 - AWAY
    }
    /// The same, but with every step of it.
    pub fn reach(&self) -> f32 {
        self.walked as f32 / PACE_MS as f32 - AWAY as f32
    }
    pub fn is_held(&self, now: i64) -> bool {
        now < self.held_until
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        self.held_until += by;
        self.bit_at += by;
    }
    /// When it gets to a column, if nothing holds it up.
    pub(crate) fn arrives(&self, x: i32, now: i64) -> i64 {
        now.max(self.held_until) + (i64::from(x + AWAY) * PACE_MS - self.walked).max(0)
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        [self.walked, self.held_until, self.bit_at].into_iter().for_each(out);
    }
}

impl World {
    fn chase(&self) -> Option<&Chase> {
        self.coop.as_ref()?.chase.as_ref()
    }
    /// Whether nothing should be put there any more.
    pub(crate) fn is_lost(&self, p: Pos) -> bool {
        self.chase().is_some_and(|c| p.x <= c.front() + 2)
    }

    pub(crate) fn update_chase(&mut self) {
        let now = self.now;
        if self.are_foes_held() {
            return;
        }
        let Some(chase) = self.coop.as_mut().and_then(|c| c.chase.as_mut()).filter(|c| !c.is_held(now)) else { return };
        let before = chase.front();
        chase.walked += TICK_MS;
        let (front, walked) = (chase.front(), chase.walked);
        if front > before {
            self.trample_column(front);
        }
        if walked % (PACE_MS / 2) == 0 {
            self.sound(Sound::RexSteps);
        }
        if walked % BITES_MS == 0 {
            let caught: Vec<usize> = (0..self.players.len()).filter(|i| self.players[*i].is_alive() && self.players[*i].pos.x <= front && !self.is_safe(*i)).collect();
            if !caught.is_empty() {
                self.sound(Sound::RexBites);
                self.coop.iter_mut().filter_map(|c| c.chase.as_mut()).for_each(|c| c.bit_at = now);
            }
            caught.into_iter().for_each(|i| self.harm(i, BITE));
            self.hurt_others(|p, _| p.x <= front, BITE);
        }
    }

    /// Nothing is left of a column but the ground, and what must not get lost lies further on.
    fn trample_column(&mut self, x: i32) {
        for y in 0..self.height {
            let at = Pos::new(x, y);
            let Some(sq) = self.square(at) else { continue };
            let (kind, is_block) = (sq.item.kind, matches!(sq.tile, Tile::Block | Tile::Hammered));
            let now = self.now;
            self.set_off(self.square(at).and_then(|s| s.bomb));
            let sq = self.square_mut(at);
            sq.item = Item::new(ItemKind::None, now);
            if is_block {
                sq.tile = Tile::Empty;
                self.sound(Sound::Smash);
            }
            if kind.is_relic() {
                self.lay_relic(kind, Pos::new(x + 4, y));
            }
        }
    }

    /// Something has gone off there.
    pub(crate) fn hold_up(&mut self, at: Pos) {
        let now = self.now;
        let Some(chase) = self.coop.as_mut().and_then(|c| c.chase.as_mut()) else { return };
        let front = chase.front();
        if (front - 1..=front + 2).contains(&at.x) && now >= chase.held_until + HARDENED_MS {
            chase.held_until = now + HELD_MS;
            self.sound(Sound::RexRoars);
        }
    }
}
