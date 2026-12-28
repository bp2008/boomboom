//! Time stands still for everybody but one player.
//!
//! Nothing gets older meanwhile: every time in the state moves along with the clock. Whatever the player starts
//! only begins to run when time does.
//!
//! Where everybody is on the same side it is different: all players go on, and so does everything else, but their
//! enemies stand still and can be hurt.

use crate::{Coop, Dir, Offset, PlayerInput, Pos, Sound, TICK_MS, TILE, World, smooth::spot, world::Blocked};

/// How long it lasts for whoever used it.
const LASTS_MS: i64 = 5_000;
/// A bomb is in contact with whoever kicked it up to this distance. It has to get off its tile before they can
/// follow, so it is a little more than a tile.
const ARM: i32 = TILE * 27 / 20;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stopwatch {
    pub owner: usize,
    /// Milliseconds.
    pub left: i64,
    /// A laser or hairspray that goes off when time does: from where, which way, and whether it is a laser.
    pub shot: Option<(Pos, Dir, bool)>,
}

impl Stopwatch {
    /// From 1 to 0.
    pub fn share(&self) -> f32 {
        self.left as f32 / LASTS_MS as f32
    }
}

impl World {
    pub(crate) fn stop_time(&mut self, i: usize) -> bool {
        if self.stopwatch.is_some() {
            return false;
        }
        let now = self.now;
        let p = &mut self.players[i];
        p.item.charges -= 1;
        // Nothing roots them to the spot any more.
        p.frozen_until = p.frozen_until.min(now);
        self.stopwatch = Some(Stopwatch { owner: i, left: LASTS_MS, shot: None });
        self.sound(Sound::TimeStops);
        true
    }

    /// Remembers a shot. There is only one until time goes on.
    pub(crate) fn fire_later(&mut self, pos: Pos, facing: Dir, laser: bool) -> bool {
        let is_free = self.square(pos + facing).is_some_and(|s| s.tile != crate::Tile::Barrier);
        let Some(watch) = self.stopwatch.as_mut().filter(|w| w.shot.is_none() && is_free) else { return false };
        watch.shot = Some((pos, facing, laser));
        true
    }

    /// Those who are against the players stand still for one more step, on a co-op level. Nothing gets closer for them.
    pub(crate) fn hold_foes(&mut self) {
        let by = |t: &mut i64| *t += TICK_MS;
        self.players.iter_mut().filter(|p| p.is_boss()).for_each(|p| p.shift_times(by));
        self.coop.iter_mut().for_each(Coop::hold_foes);
        self.hazards.hold(TICK_MS);
        self.strikes.iter_mut().for_each(|s| s.shift_times(TICK_MS));
        let is_done = self.stopwatch.as_mut().is_some_and(|w| {
            w.left -= TICK_MS;
            w.left <= 0
        });
        if is_done {
            self.end_stopwatch();
        }
    }

    /// One step in which only the owner of the stopwatch does anything.
    pub(crate) fn update_stopped(&mut self, input: &PlayerInput) {
        let Some(owner) = self.stopwatch.as_ref().map(|w| w.owner) else { return };
        self.shift_all(TICK_MS);
        // Only for them time goes on, as far as walking goes.
        let p = &mut self.players[owner];
        p.next_move -= TICK_MS;
        p.frozen_until -= TICK_MS;
        self.update_player(owner, input);
        self.push_bombs(owner);
        let is_done = self.stopwatch.as_mut().is_some_and(|w| {
            w.left -= TICK_MS;
            w.left <= 0
        });
        if is_done {
            self.end_stopwatch();
        }
    }

    /// Kicked bombs only roll while whoever kicked them is right behind.
    fn push_bombs(&mut self, owner: usize) {
        let p = &self.players[owner];
        let from = spot(p.pos, p.offset);
        for i in 0..self.bombs.len() {
            let b = &self.bombs[i];
            let Some(dir) = b.kicked else { continue };
            let there = spot(b.pos, b.offset);
            let gap = Offset { x: there.x - from.x, y: there.y - from.y };
            let ahead = gap.along(dir);
            let aside = gap.x.abs() + gap.y.abs() - ahead.abs();
            if ahead > 0 && ahead <= ARM && aside < TILE / 2 {
                self.bombs[i].next_kick_move -= TICK_MS;
                self.roll_on(i);
            }
        }
    }

    pub(crate) fn end_stopwatch(&mut self) {
        let Some(watch) = self.stopwatch.take() else { return };
        self.sound(Sound::TimeGoesOn);
        if let Some((pos, facing, laser)) = watch.shot {
            let fired = self.fire_beam(pos, facing, laser);
            debug_assert!(fired == Blocked::No || self.square(pos + facing).is_some());
        }
    }

    /// For everybody but one player.
    pub fn is_time_stopped(&self) -> bool {
        self.stopwatch.is_some() && self.coop.is_none()
    }
    /// Only for the enemies of all players.
    pub fn are_foes_held(&self) -> bool {
        self.stopwatch.is_some() && self.coop.is_some()
    }
}
