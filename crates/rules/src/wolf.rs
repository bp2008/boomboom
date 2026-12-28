//! The werewolf of the spooky woods, and whoever becomes one.
//!
//! A few blocks there have eyes. When the last of them is gone, everything stands still for a howl.
//! Then the werewolf comes out of the woods, jumps over the border and hunts one player after the
//! other. When it dies it leaves its head behind, and whoever picks that up is the next werewolf.
//!
//! It always glides, even if the players move in steps.

use crate::{
    Dir, ExplosionKind, Item, ItemKind, Level, Offset, Pos, Sound, TICK_MS, Tile, World, path,
    player::SLIP_MS,
    smooth::{TILE, TOUCH, close, glide, speed, spot, to_next_middle},
    step_delay,
};

/// How many blocks have eyes, if there are that many.
pub const EYES: usize = 5;
/// It runs like somebody with this many pairs of rollerskates.
const WOLF_SPEED: u32 = 0;
/// Between two attacks.
const ATTACK_MS: i64 = 500;
/// A press this long before the next attack is possible still counts.
const EARLY_MS: i64 = 200;
/// It stops in front of a block or a bomb this long before it strikes, and this long after. With the way to
/// the next one that makes `ATTACK_MS`, so it gets through a row of them as fast as a player who keeps the
/// button pressed, and a single one holds it up about as long as such a player.
const WIND_UP_MS: i64 = 200;
const REST_MS: i64 = 100;
/// Players do this many times the damage as a werewolf. They are not as tireless as the one from the woods.
const PLAYER_DAMAGE: i32 = 2;
/// How far players dash as a werewolf, in tiles, and how many times faster than they run.
pub const DASH_TILES: i64 = 3;
const DASH_SPEED: i64 = 2;
/// From the start of one dash to the next.
pub(crate) const DASH_PAUSE_MS: i64 = 2_000;
/// It does not come closer than this to whom it hunts.
const CLOSE_ENOUGH: i32 = TILE * 7 / 10;
/// Popsicles touch it from this far away, a little further than it comes.
const POPSICLE_REACH: i32 = TILE * 8 / 10;
/// What the way through a block costs, in tiles: about the time it takes to destroy it.
const BLOCK_COST: i32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Attack {
    Bite,
    LeftClaw,
    RightClaw,
}

impl Attack {
    /// By the one from the woods. 7.5 on average, as every other one is a bite.
    pub const fn damage(self) -> i32 {
        if matches!(self, Attack::Bite) { 8 } else { 7 }
    }
}

/// What it takes to attack like a werewolf.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Claws {
    /// When they grew.
    pub since: i64,
    /// Attacks so far.
    pub count: u32,
    /// When the last one was.
    pub last: i64,
}

impl Claws {
    pub(crate) fn new(now: i64) -> Self {
        Claws { since: now, count: 0, last: now - ATTACK_MS }
    }
    /// The last attack. Every other one is a bite, and the claws take turns.
    pub fn attack(&self) -> Attack {
        [Attack::RightClaw, Attack::Bite, Attack::LeftClaw, Attack::Bite][self.count as usize % 4]
    }
    /// The one that comes after it.
    pub fn next_attack(&self) -> Attack {
        Claws { count: self.count + 1, ..*self }.attack()
    }
    fn is_ready(&self, now: i64) -> bool {
        now >= self.last + ATTACK_MS
    }
    fn next(&mut self, now: i64) -> Attack {
        (self.count, self.last) = (self.count + 1, now);
        self.attack()
    }
}

/// A player who is a werewolf rushes straight ahead. Nothing but slipping or being frozen ends that early: even
/// against a wall they have to wait until the time is up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dash {
    pub dir: Dir,
    pub since: i64,
    pub until: i64,
}

impl Dash {
    /// Units from the start after some time, if nothing is in the way.
    fn way(&self, now: i64) -> i64 {
        i64::from(TILE) * DASH_TILES * (now.min(self.until) - self.since) / (self.until - self.since)
    }
    /// How far it goes in the step that ends now.
    pub(crate) fn pace(&self, now: i64) -> i32 {
        (self.way(now) - self.way(now - TICK_MS)) as i32
    }
    /// Milliseconds per tile, for those who move in steps.
    pub(crate) fn step(&self) -> i64 {
        (self.until - self.since) / DASH_TILES
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum WolfPhase {
    /// Everything stands still, and it is only heard.
    Howling,
    /// Comes out of the woods to the border.
    Stalking,
    /// Waits there for a moment.
    Lurking,
    /// Jumps over it.
    Leaping,
    Hunting,
    /// Lies there until it is gone.
    Dead,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Werewolf {
    pub phase: WolfPhase,
    /// When that began.
    pub since: i64,
    /// Its tile. Before it hunts, the one it is going to jump onto, from behind it.
    pub pos: Pos,
    pub offset: Offset,
    pub facing: Dir,
    pub health: i32,
    pub claws: Claws,
    /// Whom it hunts.
    pub target: Option<usize>,
    /// And how long.
    until: i64,
    heading: Dir,
    /// Since the last footstep.
    walked: i32,
    /// When it last cried out.
    cried: i64,
    /// When it was on the board.
    entered: Option<i64>,
    torches_lit: bool,
    /// When it was last stunned.
    stunned: i64,
    /// Until when a popsicle keeps it frozen.
    iced_until: i64,
    /// Which way it slides on a banana peel, and until when.
    slides: Option<(Dir, i64)>,
    /// Since when it stands in front of something that it is going to destroy.
    halted: Option<i64>,
    /// Until when it stands there after that.
    rests_until: i64,
    /// Whether its head lies somewhere already.
    dropped: bool,
}

impl Werewolf {
    pub fn is_hunting(&self) -> bool {
        self.phase == WolfPhase::Hunting
    }
    pub const HEALTH: i32 = 60;
    pub const HOWL_MS: i64 = 4_200;
    pub const STALK_MS: i64 = 2_400;
    pub const LURK_MS: i64 = 900;
    pub const LEAP_MS: i64 = 550;
    pub const DEAD_MS: i64 = 1_600;
    /// The torches burn again this long after it has jumped over the border.
    pub const DARK_MS: i64 = 3_000;
    /// A hit stuns it this long, and the next hit that does comes no sooner than `STEADY_MS` after that one.
    /// Whoever fires a laser or hairspray at it as often as possible, which is every 650 ms, stuns it half
    /// of the time, and even all players together can't hold it for good.
    pub const STUN_MS: i64 = 325;
    const STEADY_MS: i64 = 600;

    fn shift_times(&mut self, by: i64) {
        let times = [&mut self.since, &mut self.claws.since, &mut self.claws.last, &mut self.until, &mut self.cried, &mut self.stunned, &mut self.iced_until, &mut self.rests_until];
        times.into_iter().chain(self.entered.as_mut()).chain(self.halted.as_mut()).chain(self.slides.as_mut().map(|s| &mut s.1)).for_each(|t| *t += by);
    }
    fn turn(&mut self, phase: WolfPhase, now: i64) {
        (self.phase, self.since) = (phase, now);
    }
    pub fn is_on_board(&self) -> bool {
        self.phase == WolfPhase::Hunting
    }
    /// It neither moves nor attacks.
    pub fn is_stunned(&self, now: i64) -> bool {
        self.is_on_board() && now < self.stunned + Werewolf::STUN_MS
    }
    /// Frozen by a popsicle, with the same effect for longer.
    pub fn is_iced(&self, now: i64) -> bool {
        self.is_on_board() && now < self.iced_until
    }
    /// How far it has got with raising its claws against what is in its way, from 0 to 1.
    pub fn wind_up(&self, now: i64) -> f32 {
        let since = self.halted.filter(|_| self.is_on_board() && now >= self.claws.last + ATTACK_MS - WIND_UP_MS);
        since.map_or(0.0, |t| ((now - t.max(self.claws.last + ATTACK_MS - WIND_UP_MS)) as f32 / WIND_UP_MS as f32).min(1.0))
    }
    /// Lies on its back and slides, after it has slipped on a banana peel.
    pub fn is_slipping(&self, now: i64) -> bool {
        self.is_on_board() && self.slides.is_some_and(|s| now < s.1)
    }
}

/// Whether an attack that way gets at somebody: on the same tile, or on the one in front.
pub(crate) fn in_reach(from: Offset, facing: Dir, who: Offset) -> bool {
    let (dx, dy) = facing.delta();
    let (x, y) = (who.x - from.x, who.y - from.y);
    let (ahead, aside) = (x * dx + y * dy, (x * dy).abs() + (y * dx).abs());
    aside < TOUCH && ahead > -TOUCH && ahead <= TILE + TOUCH
}

impl World {
    /// Gives some of the blocks eyes.
    pub(crate) fn open_eyes(&mut self) {
        if !matches!(self.level, Level::Woods | Level::Graveyard) {
            return;
        }
        let mut blocks: Vec<Pos> = self.squares().filter(|(_, s)| s.tile == Tile::Block).map(|(p, _)| p).collect();
        for _ in 0..EYES.min(blocks.len()) {
            let pos = blocks.swap_remove(self.rng.below(blocks.len() as u32) as usize);
            self.square_mut(pos).has_eyes = true;
            self.eyes += 1;
        }
    }

    /// How many blocks with eyes are left.
    pub fn eyes(&self) -> usize {
        self.eyes
    }

    /// Everything stands still while the werewolf howls.
    pub fn is_howling(&self) -> bool {
        self.wolf.as_ref().is_some_and(|w| w.phase == WolfPhase::Howling)
    }

    /// The torches of the players go out when the werewolf comes, for a while.
    pub fn torches_burn(&self) -> bool {
        self.wolf.as_ref().is_none_or(|w| w.torches_lit)
    }

    /// Looks whether the last block with eyes is gone.
    pub(crate) fn count_eyes(&mut self) {
        if self.eyes == 0 {
            return;
        }
        let mut left = 0;
        for i in 0..self.squares.len() {
            let sq = &mut self.squares[i];
            sq.has_eyes &= sq.tile == Tile::Block;
            left += sq.has_eyes as usize;
        }
        // Without anybody to hunt it stays where it is.
        if left == 0 && self.is_over() {
            return;
        }
        self.eyes = left;
        if left == 0 {
            if self.level == Level::Graveyard { self.raise_the_dead() } else { self.call_werewolf() }
        }
    }

    fn call_werewolf(&mut self) {
        let (right, top) = (self.width - 1, self.height - 1);
        // Where it can come in, and the way it jumps.
        let mut doors: Vec<(Pos, Dir)> = vec![];
        for x in 0..=right {
            doors.extend([(Pos::new(x, 0), Dir::Up), (Pos::new(x, top), Dir::Down)]);
        }
        for y in 0..=top {
            doors.extend([(Pos::new(0, y), Dir::Right), (Pos::new(right, y), Dir::Left)]);
        }
        let free: Vec<_> = doors.iter().copied().filter(|(p, _)| self.is_walkable(*p)).collect();
        // It breaks through if need be.
        let doors = if free.is_empty() { doors } else { free };
        let (pos, facing) = doors[self.rng.below(doors.len() as u32) as usize];
        let now = self.now;
        self.was_hunted = true;
        self.wolf = Some(Werewolf {
            phase: WolfPhase::Howling,
            since: now,
            pos,
            offset: Offset::default(),
            facing,
            health: Werewolf::HEALTH,
            claws: Claws::new(now),
            target: None,
            until: 0,
            heading: facing,
            walked: 0,
            cried: now,
            entered: None,
            torches_lit: true,
            stunned: now - Werewolf::STEADY_MS,
            iced_until: now,
            slides: None,
            halted: None,
            rests_until: now,
            dropped: false,
        });
        self.sound(Sound::Howl);
    }

    /// Lets this step pass without anything getting older.
    pub(crate) fn stand_still(&mut self, by: i64) {
        let shift = |t: &mut i64| *t += by;
        for p in &mut self.players {
            p.shift_times(shift);
        }
        for s in &mut self.squares {
            shift(&mut s.item.since);
            if s.gives_way > 0 {
                shift(&mut s.gives_way);
            }
        }
        for b in &mut self.bombs {
            shift(&mut b.placed_at);
            shift(&mut b.next_kick_move);
            b.explodes_at.iter_mut().for_each(shift);
        }
        self.explosions.iter_mut().for_each(|e| shift(&mut e.next_fade));
        self.rockets.iter_mut().for_each(|r| shift(&mut r.last_move));
        self.angel.iter_mut().for_each(|a| shift(&mut a.since));
        self.quake.iter_mut().for_each(|q| shift(&mut q.since));
        self.npcs.iter_mut().for_each(|n| n.shift_times(shift));
        for t in &mut self.things {
            shift(&mut t.since);
            shift(&mut t.until);
            t.hit_at.iter_mut().for_each(shift);
        }
        self.strikes.iter_mut().for_each(|s| s.shift_times(by));
        self.shots.iter_mut().for_each(|s| shift(&mut s.since));
        self.storms.iter_mut().for_each(|s| shift(&mut s.since));
        self.slugs.iter_mut().for_each(|s| shift(&mut s.since));
        self.waves.iter_mut().for_each(|w| shift(&mut w.since));
        self.hooks.iter_mut().for_each(|h| shift(&mut h.since));
        self.spells.iter_mut().for_each(|s| shift(&mut s.since));
        self.sprays.iter_mut().for_each(|s| shift(&mut s.since));
        self.coop.iter_mut().for_each(|c| c.shift_times(by));
        self.hazards.shift_times(by);
    }

    /// The same, and the werewolf waits too.
    pub(crate) fn shift_all(&mut self, by: i64) {
        self.stand_still(by);
        self.wolf.iter_mut().for_each(|w| w.shift_times(by));
        self.feast.iter_mut().for_each(|m| m.shift_times(by));
    }

    pub(crate) fn update_wolf(&mut self) {
        let now = self.now;
        let Some(mut w) = self.wolf.take() else { return };
        let age = now - w.since;
        match w.phase {
            WolfPhase::Howling if age >= Werewolf::HOWL_MS => {
                w.turn(WolfPhase::Stalking, now);
                w.torches_lit = false;
                self.sound(Sound::TorchesOut);
            }
            WolfPhase::Stalking if age >= Werewolf::STALK_MS => {
                w.turn(WolfPhase::Lurking, now);
                self.sound(Sound::Growl);
            }
            WolfPhase::Lurking if age >= Werewolf::LURK_MS => {
                w.turn(WolfPhase::Leaping, now);
                self.sound(Sound::Leap);
            }
            WolfPhase::Leaping if age >= Werewolf::LEAP_MS => {
                w.turn(WolfPhase::Hunting, now);
                w.entered = Some(now);
                // Lands on whatever has been put there meanwhile.
                self.smash(w.pos);
                self.slip_wolf(&mut w);
            }
            WolfPhase::Hunting => self.hunt(&mut w),
            WolfPhase::Dead if age >= Werewolf::DEAD_MS => {
                if !w.dropped {
                    w.dropped = true;
                    self.drop_head(w.pos);
                }
                if w.torches_lit {
                    return;
                }
            }
            _ => {}
        }
        if !w.torches_lit && w.entered.is_some_and(|t| now >= t + Werewolf::DARK_MS) {
            w.torches_lit = true;
            self.sound(Sound::TorchesLit);
        }
        self.wolf = Some(w);
    }

    /// Runs after somebody and attacks. `self.wolf` is empty meanwhile.
    fn hunt(&mut self, w: &mut Werewolf) {
        let now = self.now;
        // Whatever interrupts it, it has to start again.
        let halted = w.halted.take();
        if w.is_iced(now) {
            return;
        }
        match w.slides {
            Some((dir, until)) if now < until => return self.slide_wolf(w, dir),
            _ => w.slides = None,
        }
        if w.is_stunned(now) || now < w.rests_until {
            return;
        }
        if w.target.is_none_or(|t| now >= w.until || !self.players[t].is_alive()) {
            let alive = |i: &usize| self.players[*i].is_alive();
            let mut prey: Vec<usize> = (0..self.players.len()).filter(alive).collect();
            if prey.len() > 1 {
                prey.retain(|i| Some(*i) != w.target);
            }
            if prey.is_empty() {
                w.target = None;
                return;
            }
            // From 5 to 10 seconds, and longer on large boards. On average it has the time to get from one
            // corner to the opposite one.
            let least = (i64::from(self.width + self.height) * step_delay(WOLF_SPEED) * 3 / 4).max(5_000);
            w.target = Some(prey[self.rng.below(prey.len() as u32) as usize]);
            w.until = now + least + i64::from(self.rng.below(least as u32 + 1));
            if now >= w.cried + 1_500 {
                w.cried = now;
                self.sound(Sound::Growl);
            }
        }
        let Some(prey) = w.target.map(|t| (self.players[t].pos, self.players[t].offset)) else { return };
        let is_blocked = self.run(w, prey.0, spot(prey.0, prey.1));
        if w.slides.is_some() {
            return;
        }

        // Turns to them if they are beside it.
        let (here, there) = (spot(w.pos, w.offset), spot(prey.0, prey.1));
        if !in_reach(here, w.facing, there)
            && let Some(d) = Dir::ALL.into_iter().find(|d| in_reach(here, *d, there))
        {
            w.facing = d;
        }
        let gets_anybody =
            self.players.iter().any(|p| p.is_alive() && in_reach(here, w.facing, spot(p.pos, p.offset)));
        // What is in its way takes longer than somebody who is.
        let strikes = if is_blocked && w.facing == w.heading {
            let since = *w.halted.insert(halted.unwrap_or(now));
            now >= since + WIND_UP_MS
        } else {
            gets_anybody
        };
        if strikes && w.claws.is_ready(now) {
            let attack = w.claws.next(now);
            if w.halted.take().is_some() {
                w.rests_until = now + REST_MS;
            }
            self.maul(None, w.pos, here, w.facing, attack);
        }
    }

    /// True if there is a block or a bomb in the way, which it faces then. It does not care about bombs, and
    /// never goes around one. It waits for fire to go out.
    fn run(&mut self, w: &mut Werewolf, to: Pos, prey: Offset) -> bool {
        let mut left = speed(step_delay(WOLF_SPEED));
        while left > 0 {
            let here = spot(w.pos, w.offset);
            if (here.x - prey.x).abs() + (here.y - prey.y).abs() < CLOSE_ENOUGH {
                return false;
            }
            if w.offset == Offset::default() {
                let cost = |s: &crate::Square| match s.tile {
                    Tile::Barrier => None,
                    Tile::Block | Tile::Hammered => Some(BLOCK_COST),
                    Tile::Empty => Some(1),
                };
                let Some(next) = path::find_by(self, w.pos, to, cost).get(1).copied() else { return false };
                let way = Dir::ALL.into_iter().find(|d| w.pos + *d == next).expect("paths go tile by tile");
                (w.heading, w.facing) = (way, way);
                if !self.is_walkable(next) {
                    return true;
                }
                if self.has_fire(next) {
                    return false;
                }
            } else if w.offset.along(w.heading) > 0 && !self.is_walkable(w.pos + w.heading) {
                // Something appeared there.
                w.facing = w.heading;
                return true;
            }
            let by = left.min(to_next_middle(w.offset, w.heading));
            left -= by;
            w.walked += by;
            if glide(&mut w.pos, &mut w.offset, w.heading, by) && self.slip_wolf(w) {
                return false;
            }
            if w.walked >= TILE {
                w.walked -= TILE;
                self.sound(self.footstep());
            }
        }
        false
    }

    /// It slips like the players, if there is a banana peel on its tile. It never looks out for those.
    fn slip_wolf(&mut self, w: &mut Werewolf) -> bool {
        let slips = self.take_banana_peel(w.pos);
        if slips {
            w.slides = Some((w.heading, self.now + SLIP_MS));
            self.sound(Sound::Slip);
        }
        slips
    }

    /// On until something is in the way.
    fn slide_wolf(&mut self, w: &mut Werewolf, dir: Dir) {
        let mut left = speed(step_delay(WOLF_SPEED));
        while left > 0 && (w.offset.along(dir) < 0 || self.is_walkable(w.pos + dir)) {
            let by = left.min(to_next_middle(w.offset, dir));
            left -= by;
            if glide(&mut w.pos, &mut w.offset, dir, by) {
                self.slip_wolf(w);
            }
        }
    }

    /// One attack, by a player or the werewolf itself.
    fn maul(&mut self, by: Option<usize>, pos: Pos, from: Offset, facing: Dir, attack: Attack) {
        self.sound(if attack == Attack::Bite { Sound::Bite } else { Sound::Claw });
        self.smash(pos + facing);
        for i in 0..self.players.len() {
            let p = &self.players[i];
            if Some(i) != by && p.is_alive() && in_reach(from, facing, spot(p.pos, p.offset)) {
                self.strike(i, attack.damage() * if by.is_some() { PLAYER_DAMAGE } else { 1 }, facing);
            }
        }
    }

    /// Destroys a block or sets off a bomb, if there is one.
    pub(crate) fn smash(&mut self, pos: Pos) {
        self.hurt_things(pos, 30);
        self.break_through(pos);
    }

    /// The same for the enemies on a co-op level, who leave alone what the players have to hit.
    pub(crate) fn break_through(&mut self, pos: Pos) {
        self.set_off(self.square(pos).and_then(|s| s.bomb));
        if self.square(pos).is_some_and(|s| matches!(s.tile, Tile::Block | Tile::Hammered)) {
            let item = self.item_inside(pos);
            let sq = self.square_mut(pos);
            (sq.tile, sq.item) = (Tile::Empty, item);
            self.maybe_lay_egg((pos.x * self.height + pos.y) as usize);
            self.sound(Sound::Smash);
        }
    }

    pub(crate) fn has_wolf(&self, pos: Pos) -> bool {
        self.wolf.as_ref().is_some_and(|w| w.is_on_board() && w.pos == pos)
    }

    pub(crate) fn wolf_touches(&self, what: Offset) -> bool {
        self.wolf.as_ref().is_some_and(|w| w.is_on_board() && close(spot(w.pos, w.offset), what))
    }

    /// Freezes it, if it is close enough to somebody with a popsicle there and not frozen yet.
    pub(crate) fn freeze_wolf(&mut self, who: Offset, ms: i64) -> bool {
        let now = self.now;
        let Some(w) = self.wolf.as_mut().filter(|w| w.is_on_board() && !w.is_iced(now)) else { return false };
        let here = spot(w.pos, w.offset);
        if (here.x - who.x).abs() + (here.y - who.y).abs() >= POPSICLE_REACH {
            return false;
        }
        (w.iced_until, w.slides) = (now + ms, None);
        true
    }

    pub(crate) fn hurt_wolf(&mut self, amount: i32, kind: ExplosionKind) {
        let amount = Self::damage(amount, kind);
        let now = self.now;
        let Some(w) = self.wolf.as_mut().filter(|w| w.is_on_board()) else { return };
        w.health = (w.health - amount).max(0);
        if w.health > 0 {
            if now >= w.stunned + Werewolf::STEADY_MS {
                w.stunned = now;
            }
            if now >= w.cried + 400 {
                w.cried = now;
                self.sound(Sound::WolfHurt);
            }
            return;
        }
        w.turn(WolfPhase::Dead, now);
        self.sound(Sound::WolfDies);
    }

    /// What is left when its body is gone, so that everybody has seen where it comes from.
    pub(crate) fn drop_head(&mut self, pos: Pos) {
        let now = self.now;
        // It never lands on something else.
        let is_free = |s: &crate::Square| s.tile == Tile::Empty && s.item.kind == ItemKind::None && s.floor != crate::Floor::Hole;
        let place = self.squares().filter(|(p, s)| is_free(s) && !self.has_thing(*p)).min_by_key(|(p, _)| p.distance(pos)).map_or(pos, |(p, _)| p);
        self.square_mut(place).item = Item::new(ItemKind::WerewolfHead, now);
    }

    // --- Players who are werewolves --------------------------------------------------------------

    pub(crate) fn become_werewolf(&mut self, i: usize) {
        let now = self.now;
        let p = &mut self.players[i];
        p.become_werewolf(now);
        self.convert_bombs(i);
        self.sound(Sound::Transform);
    }

    /// Starts a dash, or remembers that somebody wants to, if they are a little too early.
    pub(crate) fn dash_as_werewolf(&mut self, i: usize, is_pressed: bool) {
        let now = self.now;
        let p = &mut self.players[i];
        if now < p.dash_ready {
            p.wants_dash |= is_pressed && now >= p.dash_ready - EARLY_MS;
            return;
        }
        if !(std::mem::take(&mut p.wants_dash) || is_pressed) {
            return;
        }
        // In whole steps, which is a little slower rather than faster.
        let long = (DASH_TILES * step_delay(p.speed_ups) + DASH_SPEED - 1) / DASH_SPEED;
        let until = now + (long + TICK_MS - 1) / TICK_MS * TICK_MS;
        p.dash = Some(Dash { dir: p.facing, since: now, until });
        p.dash_ready = until.max(now + DASH_PAUSE_MS);
        p.next_move = now;
        self.sound(Sound::Dash);
    }

    pub(crate) fn attack_as_werewolf(&mut self, i: usize, is_pressed: bool, is_held: bool) {
        let now = self.now;
        let p = &mut self.players[i];
        let Some(claws) = &mut p.claws else { return };
        if !claws.is_ready(now) {
            // Presses a little too early are remembered, others forgotten.
            p.wants_attack |= is_pressed && now >= claws.last + ATTACK_MS - EARLY_MS;
            return;
        }
        if !(std::mem::take(&mut p.wants_attack) || is_pressed || is_held) {
            return;
        }
        let attack = claws.next(now);
        let (pos, from, facing) = (p.pos, spot(p.pos, p.offset), p.facing);
        self.maul(Some(i), pos, from, facing, attack);
    }

    pub(crate) fn write_wolf(&self, out: &mut impl FnMut(i64)) {
        out(self.eyes as i64);
        self.squares.iter().filter(|_| self.eyes > 0).for_each(|s| out(s.has_eyes as i64));
        for p in &self.players {
            out(p.claws.map_or(-1, |c| c.last));
            out(p.claws.map_or(-1, |c| c.count as i64));
            out(p.dash.map_or(-1, |d| d.dir as i64));
            out(p.dash.map_or(-1, |d| d.until));
            out(p.dash_ready);
        }
        let Some(w) = &self.wolf else { return out(-1) };
        for v in [
            w.phase as i64,
            w.since,
            w.pos.x as i64,
            w.pos.y as i64,
            w.offset.x as i64,
            w.offset.y as i64,
            w.facing as i64,
            w.heading as i64,
            w.health as i64,
            w.claws.count as i64,
            w.claws.last,
            w.target.map_or(-1, |t| t as i64),
            w.until,
            w.torches_lit as i64,
            w.dropped as i64,
            w.stunned,
            w.iced_until,
            w.slides.map_or(-1, |s| s.0 as i64),
            w.slides.map_or(-1, |s| s.1),
            w.halted.unwrap_or(-1),
            w.rests_until,
        ] {
            out(v);
        }
    }

    /// For tests and tools: takes the eyes away, which calls the werewolf.
    pub fn close_eyes(&mut self) {
        for square in self.squares.iter_mut().filter(|s| s.has_eyes) {
            square.tile = Tile::Empty;
        }
    }
}

#[cfg(test)]
mod tests;
