//! Smooth movement: players, kicked bombs and rockets glide instead of jumping from tile to tile.
//!
//! Everything still belongs to one tile, `pos`, the one its middle is on. `offset` says how far the
//! middle is from the middle of that tile. Things only move along lanes, so one of the two numbers
//! in it is always zero, and nobody is ever on more than two tiles.
//!
//! docs/smooth-movement.md explains every decision. The numbers in the comments refer to it.

use crate::{
    Dir, ItemKind, Pos, TICK_MS, Tile, World, path,
    player::PlayerInput,
    step_delay,
    world::Rocket,
};

/// Length of a tile in the units of [`Offset`].
pub const TILE: i32 = 10_000;
const HALF: i32 = TILE / 2;
/// Moving things touch when their middles are closer than this. (5)
const TOUCH: i32 = HALF;
/// A corner is rounded towards the farther tile only when at least this far onto it. (3)
const CORNER_HELP: i32 = TILE / 4;
/// Length of a rocket from its middle to its nose. (19)
const NOSE: i32 = TILE * 3 / 10;
/// How fast a new block pushes people off its tile, per step. (14)
const SQUEEZE: i32 = TILE / 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Offset {
    pub x: i32,
    pub y: i32,
}

impl Offset {
    /// How far it points that way. Negative if it points the other way.
    fn along(self, d: Dir) -> i32 {
        let (x, y) = d.delta();
        self.x * x + self.y * y
    }
    fn shifted(self, d: Dir, by: i32) -> Self {
        let (x, y) = d.delta();
        Offset { x: self.x + x * by, y: self.y + y * by }
    }
    fn is_centred(self) -> bool {
        self == Offset::default()
    }
    /// The way it points, unless centred.
    fn direction(self) -> Option<Dir> {
        Dir::ALL.into_iter().find(|d| self.along(*d) > 0)
    }
}

/// Where something is on the whole board.
fn spot(pos: Pos, offset: Offset) -> Offset {
    Offset { x: pos.x * TILE + offset.x, y: pos.y * TILE + offset.y }
}

fn close(a: Offset, b: Offset) -> bool {
    (a.x - b.x).abs() < TOUCH && (a.y - b.y).abs() < TOUCH
}

/// Moves something that has at most a tile to go. True if its middle got onto the next tile.
fn glide(pos: &mut Pos, offset: &mut Offset, d: Dir, by: i32) -> bool {
    *offset = offset.shifted(d, by);
    let crossed = offset.along(d) > HALF;
    if crossed {
        *pos = *pos + d;
        *offset = offset.shifted(d, -TILE);
    }
    crossed
}

/// How far to the next middle of a tile in this direction.
fn to_next_middle(offset: Offset, d: Dir) -> i32 {
    let along = offset.along(d);
    if along < 0 { -along } else { TILE - along }
}

/// Units per step for something that takes this many milliseconds per tile. (2)
fn speed(delay: i64) -> i32 {
    // Never past a tile without noticing it.
    ((TILE as i64 * TICK_MS / delay.max(1)) as i32).min(HALF)
}

impl World {
    pub fn is_smooth(&self) -> bool {
        self.smooth
    }

    /// Changes how things move, even in the middle of a round.
    pub fn set_smooth(&mut self, smooth: bool) {
        if self.smooth == smooth {
            return;
        }
        self.settle();
        self.smooth = smooth;
        let now = self.now;
        self.players.iter_mut().for_each(|p| p.next_move = now);
        self.bombs.iter_mut().for_each(|b| b.next_kick_move = now);
        self.rockets.iter_mut().for_each(|r| r.last_move = now);
    }

    /// Puts everything in the middle of its tile.
    pub(crate) fn settle(&mut self) {
        for p in &mut self.players {
            (p.offset, p.trail) = (Offset::default(), None);
        }
        for r in &mut self.rockets {
            r.offset = Offset::default();
        }
        for i in 0..self.bombs.len() {
            let (id, pos) = (self.bombs[i].id, self.bombs[i].pos);
            self.release_bomb(id, pos);
            self.square_mut(pos).bomb = Some(id);
            self.bombs[i].offset = Offset::default();
        }
    }

    /// Whether two players touch. In steps that means sharing a tile.
    pub(crate) fn touching(&self, i: usize, j: usize) -> bool {
        let (a, b) = (&self.players[i], &self.players[j]);
        if self.smooth { close(spot(a.pos, a.offset), spot(b.pos, b.offset)) } else { a.pos == b.pos }
    }

    // --- Players ---------------------------------------------------------------------------------

    pub(crate) fn walk_smoothly(&mut self, i: usize, input: &PlayerInput, frozen: bool) {
        if frozen {
            let p = &self.players[i];
            let pace = speed(step_delay(p.speed_ups));
            if let Some(dir) = p.slipping {
                self.slide(i, dir, pace);
            } else if !p.iced {
                self.centre(i, pace); // so that the beam comes out of the middle (16)
            }
            return;
        }
        let Some((wishes, push)) = self.wishes(i, input) else {
            let p = &mut self.players[i];
            (p.walked, p.stride) = (0, 1);
            return;
        };
        let delay = step_delay(self.players[i].speed_ups) + 500 - 5 * push;
        let pace = speed(delay);
        self.stride_out(i, pace);

        let mut left = pace;
        while left > 0 {
            let Some((way, face)) = self.choose_way(i, &wishes) else {
                // Walk on the spot against the wall.
                self.players[i].facing = wishes[0];
                return;
            };
            let p = &mut self.players[i];
            (p.heading, p.facing) = (way, face);
            let by = left.min(to_next_middle(p.offset, way));
            left -= by;
            let from = p.pos;
            if glide(&mut p.pos, &mut p.offset, way, by) {
                p.trail = Some(from);
                let pos = p.pos;
                if self.take_banana_peel(pos) {
                    self.slip(i, way);
                    return;
                }
            }
            let p = &mut self.players[i];
            // Only once clear of the tile behind, or the new block would push its maker along. (15)
            if p.offset.is_centred()
                && let Some(behind) = p.trail.take()
                && p.item.kind == ItemKind::AutoHammer
                && input.use_held
            {
                self.hammer(behind);
            }
        }
    }

    /// The one or two directions asked for, best first, and how far the stick is pushed. (3, 4)
    fn wishes(&self, i: usize, input: &PlayerInput) -> Option<(Vec<Dir>, i64)> {
        let p = &self.players[i];
        let mut wanted = input.held;
        let mut push = 100;
        if let (Some(d), false) = (input.tapped, wanted.contains(&true)) {
            wanted[d as usize] = true;
        }
        let (x, y) = (input.stick_x as i64, input.stick_y as i64);
        if !wanted.contains(&true) {
            push = x.abs().max(y.abs());
            // The lesser direction counts when it is meant, not when a thumb is a little off.
            let meant = |v: i64| v != 0 && v.abs() * 2 >= push;
            wanted = [meant(y) && y > 0, meant(y) && y < 0, meant(x) && x < 0, meant(x) && x > 0];
        }
        for (a, b) in [(Dir::Up, Dir::Down), (Dir::Left, Dir::Right)] {
            if wanted[a as usize] && wanted[b as usize] {
                // Both at once: the one pressed last.
                let loser = if p.tapped == Some(b) { a } else { b };
                wanted[loser as usize] = false;
            }
        }
        let mut wishes: Vec<Dir> = Dir::ALL.into_iter().filter(|d| wanted[*d as usize]).collect();
        // Turn when there is a way to turn into.
        wishes.sort_by_key(|d| d.is_vertical() == p.heading.is_vertical());
        (!wishes.is_empty()).then_some((wishes, push))
    }

    /// Where to go next and which way to look meanwhile.
    fn choose_way(&mut self, i: usize, wishes: &[Dir]) -> Option<(Dir, Dir)> {
        let (pos, offset) = (self.players[i].pos, self.players[i].offset);
        // Between two tiles there is no turning, so go on along the lane if that is wanted.
        let lane = offset.direction();
        let along_lane = |d: &Dir| lane.is_none_or(|l| l.is_vertical() == d.is_vertical());
        for wish in wishes.iter().copied().filter(along_lane) {
            if offset.along(wish) < 0 || self.may_enter(i, pos + wish, wish) {
                return Some((wish, wish));
            }
        }
        // Otherwise slide along to a tile where the way is free.
        let lane = lane?;
        for wish in wishes.iter().copied().filter(|d| !along_lane(d)) {
            if self.has_way(i, pos + wish, wish) {
                return Some((lane.opposite(), wish));
            }
            let next = pos + lane;
            if offset.along(lane) >= CORNER_HELP && self.is_walkable(next) && self.has_way(i, next + wish, wish) {
                return Some((lane, wish));
            }
        }
        None
    }

    /// Whether a player could get onto a tile, if need be by kicking the bomb there away.
    fn has_way(&self, i: usize, to: Pos, dir: Dir) -> bool {
        self.is_walkable(to) || (self.players[i].kick > 0 && self.has_bomb(to) && self.bomb_can_enter(to + dir))
    }

    /// Whether a player can get onto a tile now. Kicks a bomb that is in the way. (9)
    fn may_enter(&mut self, i: usize, to: Pos, dir: Dir) -> bool {
        let kick = self.players[i].kick;
        if kick > 0 && self.has_bomb(to) {
            self.kick_smoothly(to, dir, kick);
        }
        self.is_walkable(to)
    }

    fn slide(&mut self, i: usize, dir: Dir, pace: i32) {
        let mut left = pace;
        while left > 0 {
            let p = &self.players[i];
            let (pos, offset) = (p.pos, p.offset);
            if offset.direction().is_some_and(|d| d.is_vertical() != dir.is_vertical()) {
                // A portal brought them onto a lane that runs the other way. (21)
                return self.centre(i, pace);
            }
            if offset.along(dir) >= 0 && !self.may_enter(i, pos + dir, dir) {
                return;
            }
            let p = &mut self.players[i];
            let by = left.min(to_next_middle(offset, dir));
            left -= by;
            if glide(&mut p.pos, &mut p.offset, dir, by) {
                let pos = p.pos;
                if self.take_banana_peel(pos) {
                    self.slip(i, dir);
                }
            }
        }
    }

    fn centre(&mut self, i: usize, pace: i32) {
        let p = &mut self.players[i];
        if let Some(d) = p.offset.direction() {
            p.offset = p.offset.shifted(d, -pace.min(p.offset.along(d)));
        }
    }

    /// Pushes people back onto their own tile when a block appears on the other. (14)
    pub(crate) fn squeeze(&mut self, i: usize) {
        let p = &self.players[i];
        if let Some(d) = p.offset.direction()
            && self.square(p.pos + d).is_none_or(|s| s.tile != Tile::Empty)
        {
            self.centre(i, SQUEEZE);
        }
    }

    /// Two strides and one footstep per tile. (25)
    fn stride_out(&mut self, i: usize, by: i32) {
        let p = &mut self.players[i];
        let before = p.walked;
        p.walked += by;
        let passed = |every: i32| before == 0 || before / every != p.walked / every;
        let (stride, step) = (passed(HALF), passed(TILE));
        if stride {
            p.animate();
        }
        if step {
            self.sound(self.level.footstep());
        }
    }

    // --- Bombs -----------------------------------------------------------------------------------

    /// Forgets that a bomb is on any tile. A rolling one is on two: its own and the one ahead. (10)
    pub(crate) fn release_bomb(&mut self, id: u32, pos: Pos) {
        for p in [pos, pos + Dir::Up, pos + Dir::Down, pos + Dir::Left, pos + Dir::Right] {
            if self.has_bomb(p) && self.square(p).is_some_and(|s| s.bomb == Some(id)) {
                self.square_mut(p).bomb = None;
            }
        }
    }

    fn kick_smoothly(&mut self, at: Pos, dir: Dir, strength: u32) {
        let id = self.square(at).and_then(|s| s.bomb);
        let Some(i) = self.bombs.iter().position(|b| Some(b.id) == id) else { return };
        let (pos, offset, kicked) = (self.bombs[i].pos, self.bombs[i].offset, self.bombs[i].kicked);
        if kicked == Some(dir) {
            return; // already on its way
        }
        if offset.is_centred() {
            if !self.bomb_can_enter(pos + dir) {
                return;
            }
        } else if offset.along(dir) >= 0 {
            return; // between two tiles it can only be sent back (11)
        }
        let id = self.bombs[i].id;
        self.release_bomb(id, pos);
        self.square_mut(pos).bomb = Some(id);
        self.bombs[i].kicked = Some(dir);
        self.bombs[i].kick_delay = step_delay(strength);
    }

    pub(crate) fn roll_smoothly(&mut self, i: usize) {
        let Some(dir) = self.bombs[i].kicked else { return };
        let mut left = speed(self.bombs[i].kick_delay);
        while left > 0 {
            let (id, pos, offset) = (self.bombs[i].id, self.bombs[i].pos, self.bombs[i].offset);
            if offset.is_centred() {
                if !self.bomb_can_enter(pos + dir) {
                    self.bombs[i].kicked = None;
                    return;
                }
                self.square_mut(pos + dir).bomb = Some(id);
            }
            let by = left.min(to_next_middle(offset, dir));
            left -= by;
            let b = &mut self.bombs[i];
            if glide(&mut b.pos, &mut b.offset, dir, by) {
                self.square_mut(pos).bomb = None;
            }
        }
    }

    // --- Rockets ---------------------------------------------------------------------------------

    /// False once the rocket has exploded.
    pub(crate) fn fly_smoothly(&mut self, i: usize) -> bool {
        let mut left = speed(self.rockets[i].move_delay);
        while left > 0 {
            let Rocket { pos, offset, target, launched_from, .. } = self.rockets[i];
            // Finds its way anew on every tile, and when it starts between two.
            if offset.is_centred() || (launched_from == Some(pos) && self.rockets[i].last_move < 0) {
                let path = path::find(self, pos, self.players[target].pos);
                let Some(next) = path.get(1).copied() else {
                    self.explode_rocket(pos, None, spot(pos, offset));
                    return false;
                };
                let way = Dir::ALL.into_iter().find(|d| pos + *d == next).expect("paths go tile by tile");
                let same_lane = offset.direction().is_none_or(|d| d.is_vertical() == way.is_vertical());
                let r = &mut self.rockets[i];
                r.heading = if same_lane { way } else { offset.direction().expect("off-centre").opposite() };
                r.last_move = self.now;
            }
            let r = &mut self.rockets[i];
            let by = left.min(to_next_middle(r.offset, r.heading));
            left -= by;
            glide(&mut r.pos, &mut r.offset, r.heading, by);
        }

        let Rocket { pos, offset, owner, heading, launched_from, .. } = self.rockets[i];
        let here = spot(pos, offset);
        let hit_player = (0..self.players.len()).any(|j| {
            let p = &self.players[j];
            j != owner && close(here, spot(p.pos, p.offset))
        });
        if hit_player {
            self.explode_rocket(pos, None, here);
            return false;
        }
        let nose = if offset.along(heading) + NOSE > HALF { pos + heading } else { pos };
        if launched_from == Some(nose) {
            return true; // whoever fired it may stand on a bomb (18)
        }
        self.rockets[i].launched_from = None;
        let Some(sq) = self.square(nose) else {
            self.explode_rocket(pos, None, here);
            return false;
        };
        let bomb = sq.bomb;
        if bomb.is_some() || sq.fires > 0 || sq.tile != Tile::Empty || sq.item.kind != ItemKind::None {
            self.explode_rocket(nose, bomb, here);
            return false;
        }
        true
    }

    /// Whether a rocket that blows up hurts this player.
    pub(crate) fn in_rocket_blast(&self, i: usize, tile: Pos, rocket: Offset) -> bool {
        let p = &self.players[i];
        p.pos == tile || (self.smooth && close(rocket, spot(p.pos, p.offset)))
    }

    pub(crate) fn rocket_spot(r: &Rocket) -> Offset {
        spot(r.pos, r.offset)
    }

    /// The part of the state that only smooth games have.
    pub(crate) fn write_offsets(&self, out: &mut impl FnMut(i64)) {
        let mut offset = |o: Offset| {
            out(o.x as i64);
            out(o.y as i64);
        };
        self.players.iter().for_each(|p| offset(p.offset));
        self.bombs.iter().for_each(|b| offset(b.offset));
        self.rockets.iter().for_each(|r| offset(r.offset));
        self.players.iter().for_each(|p| {
            out(p.heading as i64);
            out(p.walked as i64);
            out(p.trail.map_or(-1, |t| (t.x * 1000 + t.y) as i64));
        });
        self.bombs.iter().for_each(|b| out(b.kicked.map_or(-1, |d| d as i64)));
        self.rockets.iter().for_each(|r| out(r.heading as i64));
    }
}

#[cfg(test)]
mod tests;
