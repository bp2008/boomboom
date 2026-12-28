//! A boss that is three tiles wide and walks on the board. It bites whoever is close, and runs at whoever is in line
//! with it, through blocks and pillars and everything else but the largest rocks. Whoever stands in front of one of
//! those and gets out of the way in time has it run into the rock. Then it is dazed, and gets hurt twice as much.

use crate::{
    Area, Dir, Offset, Pos, Sound, StrikeKind, Terrain, Tile, World, path,
    smooth::{glide, speed, spot, to_next_middle},
};

const WALKS_MS: i64 = 470;
const WAKES_MS: i64 = 2_800;
/// How far away somebody may be for it to run at them.
const SEES: i32 = 14;
/// After an attack it waits so long for the next one.
const RESTS_MS: i64 = 1_700;
/// How long it lies there after running into a rock, or into nothing but the edge of the board.
const DAZED_MS: i64 = 4_600;
const STOPS_MS: i64 = 1_300;
const SNAPS_MS: i64 = 400;
/// What happens to whoever it steps on, and how often.
const STEP: i32 = 12;
const STEPS_ON_MS: i64 = 400;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Mood {
    Wakes,
    Walks,
    /// Its head goes back, and then down.
    Bites,
    /// It has seen somebody, and scratches the ground.
    Aims,
    Charges,
    Dazed,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Beast {
    /// The middle of the nine tiles that it stands on.
    pub pos: Pos,
    pub offset: Offset,
    pub facing: Dir,
    pub health: i32,
    pub max_health: i32,
    pub hurt_at: i64,
    pub mood: Mood,
    pub since: i64,
    /// When it does something else, or while it walks, when it may attack again.
    pub until: i64,
    /// From where it has begun to run, and how far.
    from: Pos,
    run: i32,
}

/// The nine tiles around one.
pub(crate) fn body(middle: Pos) -> Area {
    Area::new(middle.x - 1, middle.y - 1, middle.x + 1, middle.y + 1)
}
fn steps(from: Pos, dir: Dir, count: i32) -> Pos {
    let (x, y) = dir.delta();
    Pos::new(from.x + x * count, from.y + y * count)
}
/// Three tiles wide, from so many tiles in front of its middle to so many.
pub(crate) fn ahead(middle: Pos, dir: Dir, from: i32, to: i32) -> Area {
    let (a, b) = (steps(middle, dir, from), steps(middle, dir, to));
    let wide = if dir.is_vertical() { (1, 0) } else { (0, 1) };
    Area::new(a.x.min(b.x) - wide.0, a.y.min(b.y) - wide.1, a.x.max(b.x) + wide.0, a.y.max(b.y) + wide.1)
}

impl Beast {
    pub(crate) fn new(pos: Pos, people: i32, now: i64) -> Self {
        let health = 240 + 140 * people;
        Beast { pos, offset: Offset::default(), facing: Dir::Down, health, max_health: health, hurt_at: -10_000, mood: Mood::Wakes, since: now, until: now + WAKES_MS, from: pos, run: 0 }
    }
    pub fn body(&self) -> Area {
        body(self.pos)
    }
    /// It gets faster when there is not much left of it.
    pub fn is_angry(&self) -> bool {
        self.health * 2 <= self.max_health
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        [&mut self.hurt_at, &mut self.since, &mut self.until].into_iter().for_each(|t| *t += by);
    }
    fn be(&mut self, mood: Mood, now: i64, ms: i64) {
        (self.mood, self.since, self.until) = (mood, now, now + ms);
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        for v in [
            self.pos.x as i64, self.pos.y as i64, self.offset.x as i64, self.offset.y as i64, self.facing as i64, self.health as i64,
            self.hurt_at, self.mood as i64, self.since, self.until, self.run as i64,
        ] {
            out(v);
        }
    }
}

impl World {
    pub(crate) fn beast(&self) -> Option<&Beast> {
        self.coop.as_ref()?.beast.as_ref()
    }

    /// Whether there is anything in the way that does not give way.
    fn is_solid(&self, p: Pos) -> bool {
        self.square(p).is_none_or(|s| s.is_outside || s.terrain != Terrain::Land)
    }
    /// How far it could run.
    fn free_run(&self, from: Pos, dir: Dir) -> i32 {
        (1..).take_while(|k| ahead(from, dir, k + 1, k + 1).tiles().all(|p| !self.is_solid(p))).count() as i32
    }

    pub(crate) fn update_beast(&mut self) {
        if self.are_foes_held() {
            return;
        }
        let Some(mut beast) = self.coop.as_mut().and_then(|c| c.beast.take()) else { return };
        self.move_beast(&mut beast);
        self.coop.iter_mut().for_each(|c| c.beast = Some(beast.clone()));
    }

    fn move_beast(&mut self, b: &mut Beast) {
        let now = self.now;
        match b.mood {
            Mood::Walks => self.walk_beast(b),
            Mood::Charges => {
                let pace = StrikeKind::Charge.pace();
                let gone = now - b.since;
                let done = (gone / pace) as i32;
                if done >= b.run {
                    (b.pos, b.offset) = (steps(b.from, b.facing, b.run), Offset::default());
                    let is_rock = ahead(b.pos, b.facing, 2, 2).tiles().any(|p| self.square(p).is_some_and(|s| s.terrain == Terrain::Rock));
                    b.be(Mood::Dazed, now, if is_rock { DAZED_MS } else { STOPS_MS });
                    self.sound(if is_rock { Sound::BeastCrashes } else { Sound::RexSteps });
                } else {
                    let along = (gone % pace * i64::from(crate::TILE) / pace) as i32;
                    // The second half of a step belongs to the next tile.
                    let is_past = along > crate::TILE / 2;
                    b.pos = steps(b.from, b.facing, done + i32::from(is_past));
                    b.offset = Offset::default().shifted(b.facing, along - if is_past { crate::TILE } else { 0 });
                }
                self.trample(b.pos);
            }
            _ if now < b.until => {}
            Mood::Aims => {
                let run = b.run;
                b.from = b.pos;
                b.be(Mood::Charges, now, i64::from(run) * StrikeKind::Charge.pace());
            }
            Mood::Wakes | Mood::Bites | Mood::Dazed => b.be(Mood::Walks, now, if b.is_angry() { RESTS_MS / 2 } else { RESTS_MS }),
        }
        if b.mood != Mood::Dazed && now % STEPS_ON_MS == 0 {
            let under = b.body();
            for i in 0..self.players.len() {
                if self.players[i].is_alive() && under.has(self.players[i].pos) {
                    self.harm_from(i, STEP, Some(b.facing));
                }
            }
        }
    }

    /// Goes where it can run at somebody, or bite them.
    fn walk_beast(&mut self, b: &mut Beast) {
        let now = self.now;
        let mut left = speed(if b.is_angry() { WALKS_MS * 3 / 4 } else { WALKS_MS });
        while left > 0 {
            if b.offset == Offset::default() {
                let Some(prey) = self.nearest_player(b.pos, |i| !self.players[i].is_boss()).map(|i| self.players[i].pos) else { return };
                if now >= b.until && self.attacks(b, prey) {
                    return;
                }
                let fits = |p: Pos| body(p).tiles().all(|q| !self.is_solid(q));
                let Some(way) = path::toward(self, b.pos, prey, fits) else { return };
                b.facing = way;
            }
            let by = left.min(to_next_middle(b.offset, b.facing));
            left -= by;
            if glide(&mut b.pos, &mut b.offset, b.facing, by) {
                self.sound(Sound::RexSteps);
                self.trample(b.pos);
            }
        }
    }

    fn attacks(&mut self, b: &mut Beast, prey: Pos) -> bool {
        let now = self.now;
        if let Some(dir) = Dir::ALL.into_iter().find(|d| ahead(b.pos, *d, 1, 3).has(prey)) {
            b.facing = dir;
            b.be(Mood::Bites, now, StrikeKind::Bite.warns() + SNAPS_MS);
            self.announce(StrikeKind::Bite, ahead(b.pos, dir, 2, 3), dir);
            return true;
        }
        for dir in Dir::ALL {
            let run = self.free_run(b.pos, dir).min(SEES);
            if run >= 2 && ahead(b.pos, dir, 2, run + 1).has(prey) {
                (b.facing, b.run) = (dir, run);
                b.be(Mood::Aims, now, StrikeKind::Charge.warns());
                self.announce(StrikeKind::Charge, ahead(b.pos, dir, 2, run + 1), dir);
                return true;
            }
        }
        false
    }

    /// Nothing stands below it but the largest rocks, which it never gets onto.
    fn trample(&mut self, middle: Pos) {
        for p in body(middle).tiles() {
            self.crush(p);
        }
    }
    /// Breaks blocks and pillars alike.
    pub(crate) fn crush(&mut self, p: Pos) {
        let Some(sq) = self.square(p) else { return };
        match (sq.tile, sq.terrain, sq.is_outside) {
            (Tile::Barrier, Terrain::Land, false) => {
                self.square_mut(p).tile = Tile::Empty;
                self.sound(Sound::Smash);
            }
            (Tile::Block | Tile::Hammered, ..) => self.open_block(p),
            _ => {}
        }
    }

    /// Flames and shots, which hurt it no more often than once at a time, however many of its tiles they hit.
    pub(crate) fn hurt_beast(&mut self, is_hit: &impl Fn(Pos, Offset) -> bool, amount: i32) {
        let now = self.now;
        let Some(b) = self.coop.as_mut().and_then(|c| c.beast.as_mut()) else { return };
        if b.hurt_at == now || b.mood == Mood::Wakes || b.health <= 0 || !b.body().tiles().any(|p| is_hit(p, b.offset)) {
            return;
        }
        b.health = (b.health - amount * if b.mood == Mood::Dazed { 2 } else { 1 }).max(0);
        b.hurt_at = now;
        self.sound(Sound::BeastHurt);
    }
    /// Whether something that flies there has hit it.
    pub(crate) fn touches_beast(&self, here: Offset) -> bool {
        self.beast().is_some_and(|b| b.body().tiles().any(|p| crate::smooth::close(here, spot(p, b.offset))))
    }
}
