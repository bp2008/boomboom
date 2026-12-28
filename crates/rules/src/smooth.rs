//! Smooth movement: players, kicked bombs and rockets glide instead of jumping from tile to tile.
//!
//! Everything still belongs to one tile, `pos`, the one its middle is on. `offset` says how far the
//! middle is from the middle of that tile. Players go wherever their body fits. Everything else only
//! moves along lanes, so that one of the two numbers in it is always zero.
//!
//! docs/smooth-movement.md explains every decision. The numbers in the comments refer to it.

use crate::{
    Dir, ItemKind, Pos, TICK_MS, Tile, World, path,
    player::{Player, PlayerInput},
    step_delay,
    world::Rocket,
};

/// Length of a tile in the units of [`Offset`].
pub const TILE: i32 = 10_000;
const HALF: i32 = TILE / 2;
/// Moving things touch when their middles are closer than this. (5)
pub(crate) const TOUCH: i32 = HALF;
/// The body of a player is a square that reaches this far from its middle. (1)
const BODY: i32 = TILE * 3 / 10;
/// So this is how far they can leave the middle of a tile without touching the next one.
pub(crate) const ROOM: i32 = HALF - BODY;
/// The longest way that is gone at once. Much shorter than anything that can be in the way.
const STRIDE: i32 = TILE / 20;
/// All of the speed of somebody. See [`Way`].
const WHOLE: i32 = 10_000;
/// A corner is rounded towards the farther tile only when at least this far onto it. (3)
const CORNER_HELP: i32 = TILE / 4;
/// Length of a rocket from its middle to its nose. (19)
const NOSE: i32 = TILE * 3 / 10;
/// A missile gets faster on every tile that it flies straight on, and slower again before it turns. These are
/// thousandths of its first speed, and what a tile adds to or takes from the square of it. (19)
const FASTEST: i64 = 2_200;
const SPEEDS_UP: i64 = 800_000;
const SLOWS_DOWN: i64 = 2_600_000;
/// How fast a new block pushes people off its tile, per step. (14)
const SQUEEZE: i32 = TILE / 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Offset {
    pub x: i32,
    pub y: i32,
}

impl Offset {
    /// How far it points that way. Negative if it points the other way.
    pub(crate) fn along(self, d: Dir) -> i32 {
        let (x, y) = d.delta();
        self.x * x + self.y * y
    }
    pub(crate) fn shifted(self, d: Dir, by: i32) -> Self {
        let (x, y) = d.delta();
        Offset { x: self.x + x * by, y: self.y + y * by }
    }
    fn is_centred(self) -> bool {
        self == Offset::default()
    }
}

/// Where something is on the whole board.
pub(crate) fn spot(pos: Pos, offset: Offset) -> Offset {
    Offset { x: pos.x * TILE + offset.x, y: pos.y * TILE + offset.y }
}

pub(crate) fn close(a: Offset, b: Offset) -> bool {
    (a.x - b.x).abs() < TOUCH && (a.y - b.y).abs() < TOUCH
}

/// Moves something that has at most a tile to go. True if its middle got onto the next tile.
pub(crate) fn glide(pos: &mut Pos, offset: &mut Offset, d: Dir, by: i32) -> bool {
    *offset = offset.shifted(d, by);
    let crossed = offset.along(d) > HALF;
    if crossed {
        *pos = *pos + d;
        *offset = offset.shifted(d, -TILE);
    }
    crossed
}

/// How far to the next middle of a tile in this direction.
pub(crate) fn to_next_middle(offset: Offset, d: Dir) -> i32 {
    let along = offset.along(d);
    if along < 0 { -along } else { TILE - along }
}

/// Units per step for something that takes this many milliseconds per tile. (2)
pub(crate) fn speed(delay: i64) -> i32 {
    // Never past a tile without noticing it.
    ((TILE as i64 * TICK_MS / delay.max(1)) as i32).min(HALF)
}

/// Which way it is from one place to another, more or less. `None` if they are the same.
pub(crate) fn heading(from: Offset, to: Offset) -> Option<Dir> {
    let (x, y) = (to.x - from.x, to.y - from.y);
    Some(match (x.abs() >= y.abs(), x, y) {
        (_, 0, 0) => return None,
        (true, 1.., _) => Dir::Right,
        (true, ..) => Dir::Left,
        (_, _, 1..) => Dir::Up,
        _ => Dir::Down,
    })
}

/// One of the four directions, and how much of the speed goes there, out of [`WHOLE`].
#[derive(Clone, Copy)]
struct Way {
    dir: Dir,
    share: i32,
}

impl Way {
    /// What is left of a distance in this direction.
    fn over(self, by: i32) -> i32 {
        (by * self.share + WHOLE / 2) / WHOLE
    }
}

/// Where somebody wants to go.
struct Wish {
    /// The one that comes first is the greater one, or if both count as much, the one that is a turn.
    ways: (Way, Option<Way>),
    /// Both directions are meant, and not only one by a thumb that is a little off. (4)
    is_diagonal: bool,
    /// How far the stick is pushed, up to 100.
    push: i64,
}

impl Wish {
    fn new(p: &Player, input: &PlayerInput) -> Option<Self> {
        let mut wanted = input.held;
        if let (Some(d), false) = (input.tapped, wanted.contains(&true)) {
            wanted[d as usize] = true;
        }
        let (mut x, mut y) = (input.stick_x as i64, input.stick_y as i64);
        if wanted.contains(&true) {
            // Of two opposite ones the one pressed last.
            let either = |more: Dir, less: Dir| match (wanted[more as usize], wanted[less as usize]) {
                (true, true) => if p.tapped == Some(less) { -100 } else { 100 },
                (a, b) => 100 * (a as i64 - b as i64),
            };
            (x, y) = (either(Dir::Right, Dir::Left), either(Dir::Up, Dir::Down));
        }
        // A hundred times as long, to be exact enough.
        let length = ((x * x + y * y) * 10_000).isqrt();
        if length == 0 {
            return None;
        }
        let way = |v: i64, more: Dir, less: Dir| {
            let share = (v.abs() * 100 * WHOLE as i64 / length) as i32;
            (share > 0).then_some(Way { dir: if v > 0 { more } else { less }, share })
        };
        let (across, up) = (way(x, Dir::Right, Dir::Left), way(y, Dir::Up, Dir::Down));
        let (ways, is_diagonal) = match (across, up) {
            (Some(a), Some(b)) => {
                let is_diagonal = 2 * a.share.min(b.share) >= a.share.max(b.share);
                let is_up_first = if is_diagonal { !p.heading.is_vertical() } else { b.share > a.share };
                (if is_up_first { (b, Some(a)) } else { (a, Some(b)) }, is_diagonal)
            }
            (one, other) => ((one.or(other)?, None), false),
        };
        // Hardly any stick gets all the way to 100 in every direction.
        let push = Some(length / 100).filter(|l| *l < 95).unwrap_or(100);
        Some(Wish { ways, is_diagonal, push })
    }
}

impl Rocket {
    pub const SLOWEST: i32 = 1_000;

    /// Faster than before, but never too fast to slow down in time for the next corner.
    fn next_pace(&self) -> i32 {
        let square = |v: i64| v * v;
        let (now, slowest) = (self.pace as i64, Self::SLOWEST as i64);
        let step = speed(self.move_delay) as i64 * now / slowest;
        let faster = square(now) + SPEEDS_UP * step / TILE as i64;
        let safe = if self.straight == i32::MAX { i64::MAX } else { square(slowest) + SLOWS_DOWN * self.straight as i64 / TILE as i64 };
        faster.min(safe).min(square(FASTEST)).max(square(slowest)).isqrt() as i32
    }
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
        self.wolf.iter_mut().for_each(|w| w.offset = Offset::default());
        self.npcs.iter_mut().for_each(|n| n.offset = Offset::default());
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
            let pace = speed(self.delay_of(i));
            if let Some(dir) = p.slipping {
                self.slide(i, dir, pace);
            } else if !p.iced {
                self.centre(i, pace); // so that the beam comes out of the middle (16)
            }
            return;
        }
        if let Some(dash) = self.players[i].dash {
            let pace = dash.pace(self.now);
            self.stride_out(i, pace);
            (self.players[i].heading, self.players[i].facing) = (dash.dir, dash.dir);
            self.slide(i, dash.dir, pace);
            return;
        }
        let Some(wish) = Wish::new(&self.players[i], input) else {
            let p = &mut self.players[i];
            (p.walked, p.stride) = (0, 1);
            return;
        };
        let delay = self.delay_of(i) + 500 - 5 * wish.push;
        let pace = speed(delay);
        self.stride_out(i, pace);

        let mut left = pace;
        while left > 0 {
            let by = left.min(STRIDE);
            left -= by;
            if self.walk_a_little(i, &wish, by) {
                return;
            }
            // Only once clear of the tile behind, or the new block would push its maker along. (15)
            let p = &mut self.players[i];
            let is_clear = |t: Pos| Dir::ALL.into_iter().all(|d| p.pos + d != t || p.offset.along(d) <= ROOM);
            if p.trail.is_some_and(is_clear)
                && let Some(behind) = p.trail.take()
                && p.item.kind == ItemKind::AutoHammer
                && input.use_held
            {
                self.hammer(behind);
            }
        }
    }

    /// Goes this far at most. True if that ended on a banana peel.
    fn walk_a_little(&mut self, i: usize, wish: &Wish, by: i32) -> bool {
        let (first, second) = wish.ways;
        self.kick_ahead(i, first.dir);
        let mut gone = (first.over(by).min(self.room(i, first.dir)), 0);
        if gone.0 > 0 && self.go(i, first.dir, gone.0) {
            return true;
        }
        let mut helped = None;
        // What is left of this step gets them round the corner at once, or a belt could hold them there forever.
        let left = by - gone.0;
        let aside = if gone.0 < first.over(by) && !wish.is_diagonal { self.help_around(i, first.dir, left) } else { 0 };
        if aside > 0 {
            helped = Some(first.dir);
            let more = (left - aside).min(self.room(i, first.dir));
            if more > 0 && self.go(i, first.dir, more) {
                return true;
            }
        } else if let Some(second) = second {
            if wish.is_diagonal {
                self.kick_ahead(i, second.dir);
            }
            let mut room = self.room(i, second.dir);
            let Player { pos, offset, .. } = self.players[i];
            if gone.0 > 0 && !wish.is_diagonal && !self.is_walkable(pos + first.dir + second.dir) {
                // A thumb that is a little off should not lead into an opening on the way, only to get stuck
                // there. (4)
                room = room.min((ROOM - offset.along(second.dir)).max(0));
            }
            // Along a wall nobody has to be slower than elsewhere, unless they mostly walk against it. (2)
            gone.1 = if gone.0 == 0 { by.min(2 * second.over(by)) } else { second.over(by) }.min(room);
            if gone.1 > 0 && self.go(i, second.dir, gone.1) {
                return true;
            }
            if gone.0 > 0 && gone.1 == 0 {
                let more = (by.min(2 * first.over(by)) - gone.0).min(self.room(i, first.dir));
                if more > 0 && self.go(i, first.dir, more) {
                    return true;
                }
            }
            if gone == (0, 0) && wish.is_diagonal {
                helped = [first.dir, second.dir].into_iter().find(|d| self.help_around(i, *d, by) > 0);
            }
        }

        let p = &mut self.players[i];
        // What they look at: where they go, if they mean to, or what is in their way. On a diagonal they go on
        // looking where they did.
        let other = second.filter(|_| wish.is_diagonal).map(|w| w.dir);
        p.facing = match (helped, other) {
            (Some(dir), _) => dir,
            (None, None) => first.dir,
            (None, Some(other)) if gone.0 > 0 && gone.1 == 0 || other != p.facing && gone.1 == 0 => first.dir,
            (None, Some(other)) if gone.0 == 0 || first.dir != p.facing => other,
            _ => p.facing,
        };
        if gone.0 != gone.1 {
            p.heading = if gone.0 > gone.1 { first.dir } else { second.map_or(first.dir, |w| w.dir) };
        }
        false
    }

    /// How far this player can go that way before something stops their body. Whatever they stand on or partly
    /// on already never holds them, but they can't get further onto it. (8)
    fn room(&self, i: usize, dir: Dir) -> i32 {
        let Player { pos, offset, .. } = self.players[i];
        let is_shut = |p: Pos| !self.is_walkable(p);
        let ahead = pos + dir;
        let catches = |side: &Dir| side.is_vertical() != dir.is_vertical() && offset.along(*side) > ROOM && is_shut(ahead + *side);
        if is_shut(ahead) || Dir::ALL.iter().any(catches) { (ROOM - offset.along(dir)).max(0) } else { TILE }
    }

    /// Moves a player, without looking. True if they slipped on what is there.
    fn go(&mut self, i: usize, dir: Dir, by: i32) -> bool {
        let p = &mut self.players[i];
        let from = p.pos;
        if !glide(&mut p.pos, &mut p.offset, dir, by) {
            return false;
        }
        p.trail = Some(from);
        let pos = p.pos;
        let slips = self.take_banana_peel(pos);
        if slips {
            self.slip(i, dir);
        }
        slips
    }

    /// Sideways towards an opening that they are not quite in front of. Gives how far they went, which is 0 without one. (3)
    fn help_around(&mut self, i: usize, dir: Dir, by: i32) -> i32 {
        let Player { pos, offset, .. } = self.players[i];
        let Some(side) = Dir::ALL.into_iter().find(|d| d.is_vertical() != dir.is_vertical() && offset.along(*d) > 0) else { return 0 };
        let aside = offset.along(side);
        if self.is_walkable(pos + dir) {
            // Only its corner is in the way.
            if aside > ROOM && self.room(i, dir) == 0 {
                let by = by.min(aside - ROOM);
                self.go(i, side.opposite(), by);
                return by;
            }
        } else if aside >= CORNER_HELP && self.is_walkable(pos + side) && self.is_walkable(pos + side + dir) {
            let by = by.min(self.room(i, side));
            if by > 0 {
                self.go(i, side, by);
                return by;
            }
        }
        0
    }

    /// Kicks a bomb that they have walked against. (9)
    fn kick_ahead(&mut self, i: usize, dir: Dir) {
        let Player { pos, offset, kick, .. } = self.players[i];
        if kick > 0 && offset.along(dir) >= ROOM && self.has_bomb(pos + dir) {
            self.kick_smoothly(pos + dir, dir, kick);
        }
    }

    fn slide(&mut self, i: usize, dir: Dir, pace: i32) {
        let mut left = pace;
        while left > 0 {
            let by = left.min(STRIDE);
            left -= by;
            self.kick_ahead(i, dir);
            let room = self.room(i, dir);
            if room > 0 {
                self.go(i, dir, by.min(room));
            } else if !self.is_walkable(self.players[i].pos + dir) || self.help_around(i, dir, by) == 0 {
                return;
            }
        }
    }

    /// Carried along by what they stand on.
    pub(crate) fn drift_smoothly(&mut self, i: usize, dir: Dir, pace: i32) {
        let room = self.room(i, dir);
        if room > 0 {
            self.go(i, dir, pace.min(room));
        }
    }

    fn centre(&mut self, i: usize, pace: i32) {
        let nearer = |v: i32| v - v.clamp(-pace, pace);
        let p = &mut self.players[i];
        p.offset = Offset { x: nearer(p.offset.x), y: nearer(p.offset.y) };
    }

    /// Pushes people back onto their own tile when a block appears on another that they are partly on. (14)
    pub(crate) fn squeeze(&mut self, i: usize) {
        let Player { pos, offset, .. } = self.players[i];
        let is_solid = |p: Pos| self.square(p).is_none_or(|s| s.tile != Tile::Empty);
        let sticks_out: Vec<Dir> = Dir::ALL.into_iter().filter(|d| offset.along(*d) > ROOM).collect();
        let mut out: Vec<Dir> = sticks_out.iter().copied().filter(|d| is_solid(pos + *d)).collect();
        if out.is_empty()
            && let [a, b] = sticks_out[..]
            && is_solid(pos + a + b)
        {
            // Off its corner the shorter way.
            out.push(if offset.along(a) < offset.along(b) { a } else { b });
        }
        for d in out {
            let p = &mut self.players[i];
            p.offset = p.offset.shifted(d, -SQUEEZE.min(p.offset.along(d) - ROOM));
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
            self.sound(self.footstep());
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
        if self.guess.acts.is_some_and(|i| self.waits_for(i)) {
            return;
        }
        let id = self.bombs[i].id;
        self.release_bomb(id, pos);
        self.square_mut(pos).bomb = Some(id);
        self.bombs[i].kicked = Some(dir);
        self.bombs[i].kick_delay = step_delay(strength);
        self.bombs[i].is_carried = false;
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
            let b = &mut self.bombs[i];
            if b.is_carried && b.offset.is_centred() {
                // The next belt may run another way.
                (b.kicked, b.is_carried) = (None, false);
                return;
            }
        }
    }

    // --- Rockets ---------------------------------------------------------------------------------

    /// False once the rocket has exploded.
    pub(crate) fn fly_smoothly(&mut self, i: usize) -> bool {
        let r = &mut self.rockets[i];
        let pace = r.next_pace();
        r.pace = pace;
        let mut left = (speed(r.move_delay) as i64 * pace as i64 / Rocket::SLOWEST as i64) as i32;
        while left > 0 {
            let Rocket { pos, offset, launched_from, .. } = self.rockets[i];
            // Finds its way anew on every tile, and when it starts anywhere else.
            let is_in_line = offset.along(self.rockets[i].heading) == 0;
            if is_in_line || (launched_from == Some(pos) && self.rockets[i].last_move < 0) {
                let r = &self.rockets[i];
                let path = path::straightest(self, pos, self.rocket_goal(r), Some(r.heading).filter(|_| r.last_move >= 0));
                let Some(next) = path.get(1).copied() else {
                    let owner = self.rockets[i].owner;
                    self.explode_rocket(pos, None, spot(pos, offset), None, owner);
                    return false;
                };
                let way = Dir::ALL.into_iter().find(|d| pos + *d == next).expect("paths go tile by tile");
                // Onto the lane first, if it is beside it.
                let aside = Dir::ALL.into_iter().find(|d| d.is_vertical() != way.is_vertical() && offset.along(*d) > 0);
                let r = &mut self.rockets[i];
                let heading = aside.map_or(way, Dir::opposite);
                if heading != r.heading {
                    // Whatever was left of its speed, it does not take it around the corner.
                    (r.heading, r.pace) = (heading, Rocket::SLOWEST);
                    left = left.min(speed(r.move_delay));
                }
                r.straight = match aside {
                    Some(d) => offset.along(d),
                    None => {
                        let ahead = path.windows(2).take_while(|w| w[0] + way == w[1]).count();
                        if ahead + 1 == path.len() { i32::MAX } else { ahead as i32 * TILE - offset.along(way) }
                    }
                };
                r.last_move = self.now;
            }
            let r = &mut self.rockets[i];
            let by = left.min(to_next_middle(r.offset, r.heading));
            left -= by;
            if r.straight != i32::MAX {
                r.straight = (r.straight - by).max(0);
            }
            glide(&mut r.pos, &mut r.offset, r.heading, by);
        }

        let Rocket { pos, offset, owner, heading, launched_from, .. } = self.rockets[i];
        let here = spot(pos, offset);
        let hit_player = (0..self.players.len()).any(|j| {
            let p = &self.players[j];
            j != owner && close(here, spot(p.pos, p.offset)) && !self.are_friends(owner, j)
        });
        if hit_player || self.wolf_touches(here) || self.touches_other(here) {
            self.explode_rocket(pos, None, here, Some(heading), owner);
            return false;
        }
        let nose = if offset.along(heading) + NOSE > HALF { pos + heading } else { pos };
        if launched_from == Some(nose) {
            return true; // whoever fired it may stand on a bomb (18)
        }
        self.rockets[i].launched_from = None;
        let Some(sq) = self.square(nose) else {
            self.explode_rocket(pos, None, here, Some(heading), owner);
            return false;
        };
        let bomb = sq.bomb;
        if bomb.is_some() || sq.fires > 0 || sq.tile != Tile::Empty || sq.item.kind != ItemKind::None || self.has_thing(nose) {
            self.explode_rocket(nose, bomb, here, Some(heading), owner);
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
        self.rockets.iter().for_each(|r| {
            out(r.heading as i64);
            out(r.pace as i64);
            out(r.straight as i64);
        });
    }
}

#[cfg(test)]
mod tests;
