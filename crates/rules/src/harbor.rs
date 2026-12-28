//! What there is high up in the sky: wind that comes in gusts, signal fires, an airship whose engines somebody has to
//! keep running, and a bird that brings the storm.

use crate::{
    Area, Coop, Dir, Npc, Offset, Player, Pos, Sound, StrikeKind, TICK_MS, Tile, World,
    maps::{Goal, Map},
    smooth::spot,
    things::ThingKind,
};

// --- The wind --------------------------------------------------------------------------------------

/// How long one hears a gust before it is there, how long it blows, and how long it is calm after that.
pub const RISES_MS: i64 = 1_500;
const BLOWS_MS: i64 = 3_000;
const CALM_MS: i64 = 6_500;
/// How long it takes to push somebody from one tile to the next.
pub const GUST_MS: i64 = 460;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Gust {
    /// Where it pushes everything.
    pub dir: Dir,
    pub since: i64,
    pub until: i64,
}

impl Gust {
    fn new(dir: Dir, now: i64, ms: i64) -> Self {
        Gust { dir, since: now, until: now + RISES_MS + ms }
    }
    pub fn blows(&self, now: i64) -> bool {
        (self.since + RISES_MS..self.until).contains(&now)
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        self.since += by;
        self.until += by;
    }
}

impl World {
    /// The one that blows, or that is about to.
    pub fn gust(&self) -> Option<&Gust> {
        self.hazards.gust.as_ref().filter(|g| self.now < g.until)
    }
    /// Whether something right beside this tile keeps this wind off.
    pub fn is_sheltered(&self, p: Pos, dir: Dir) -> bool {
        let before = p + dir.opposite();
        self.square(before).is_some_and(|s| s.tile != Tile::Empty && !s.is_outside && s.terrain != crate::Terrain::Deep) || self.has_thing(before)
    }
    /// Where the wind pushes whoever is on this tile.
    pub fn blown(&self, p: Pos) -> Option<Dir> {
        self.gust().filter(|g| g.blows(self.now) && !self.is_sheltered(p, g.dir)).map(|g| g.dir)
    }

    pub(crate) fn update_wind(&mut self) {
        let now = self.now;
        if !self.level.is_high_up() || self.are_foes_held() {
            return;
        }
        let last = self.hazards.gust;
        // The bird makes its own.
        let is_calm = self.roc().is_some();
        let calm_since = last.map_or(self.hazards.since, |g| g.until);
        if is_calm || now < calm_since + CALM_MS {
            return;
        }
        // Never twice the same way.
        let ways: Vec<Dir> = Dir::ALL.into_iter().filter(|d| last.is_none_or(|g| g.dir != *d)).collect();
        let dir = ways[self.rng.below(ways.len() as u32) as usize];
        self.raise_wind(dir, BLOWS_MS);
    }
    fn raise_wind(&mut self, dir: Dir, ms: i64) {
        let now = self.now;
        self.hazards.gust = Some(Gust::new(dir, now, ms));
        self.sound(Sound::WindRises);
    }
}

// --- All of it together ----------------------------------------------------------------------------

/// What a stage begins with.
pub(crate) struct Sky {
    pub flight: Option<Flight>,
    pub roc: Option<Roc>,
}
impl Sky {
    pub fn new(map: &Map, people: i32, now: i64) -> Self {
        Sky {
            flight: (map.goal == Goal::Fly).then_some(Flight { way: 0, height: HIGH }),
            roc: map.all('X').next().filter(|_| map.goal == Goal::Roc).map(|nest| Roc::new(nest, people, now)),
        }
    }
}

impl World {
    pub(crate) fn hang_up(&mut self) {
        let Some(map) = self.coop.as_ref().map(Coop::map) else { return };
        for (sign, kind) in [('F', ThingKind::Fire), ('Y', ThingKind::Engine), ('J', ThingKind::Rod)] {
            for p in map.all(sign) {
                self.put_thing(kind, p, None);
            }
        }
    }
}

// --- The signal fires ------------------------------------------------------------------------------

/// How long one burns by itself.
pub const BURNS_MS: i64 = 26_000;

impl World {
    /// How many signal fires burn.
    pub fn burning(&self) -> usize {
        self.things.iter().filter(|t| t.kind == ThingKind::Fire && t.hit_at.is_some()).count()
    }
    /// How many of them have to burn at the same time.
    pub fn fires_needed(&self) -> usize {
        if self.people() > 2 { 4 } else { 3 }
    }
    pub(crate) fn are_signals_lit(&self) -> bool {
        self.coop.as_ref().is_some_and(|c| c.goal() == Goal::Beacons) && self.burning() >= self.fires_needed()
    }

    pub(crate) fn light_fire(&mut self, k: usize) {
        if self.things[k].hit_at.is_none() {
            self.sound(Sound::FireLit);
        }
        self.things[k].hit_at = Some(self.now);
    }

    pub(crate) fn update_fires(&mut self) {
        let now = self.now;
        if self.coop.as_ref().is_none_or(|c| c.goal() != Goal::Beacons || c.opened.is_some()) {
            return;
        }
        // Whatever stands in the way of the wind saves a fire. Only at the end is it gone, so there is time to see it.
        let ends = self.gust().filter(|g| now + TICK_MS >= g.until).map(|g| g.dir);
        let is_out = |w: &World, p: Pos, at: i64| now >= at + BURNS_MS || ends.is_some_and(|dir| !w.is_sheltered(p, dir));
        let out: Vec<usize> = (0..self.things.len()).filter(|k| {
            let t = &self.things[*k];
            t.kind == ThingKind::Fire && t.hit_at.is_some_and(|at| is_out(self, t.pos, at))
        }).collect();
        for k in &out {
            self.things[*k].hit_at = None;
        }
        if !out.is_empty() {
            self.sound(Sound::FireOut);
        }
    }
}

// --- The airship -----------------------------------------------------------------------------------

/// How much an engine stands, how long it takes to get one going again, and how close one has to be for that.
pub const ENGINE: i32 = 40;
pub const MENDS_MS: i64 = 1_600;
/// How far it is. Every engine that runs takes it further by one every millisecond, so all four need 70 seconds.
pub const FAR: i64 = 280_000;
/// So long it stays up without any engine.
pub const HIGH: i64 = 20_000;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Flight {
    /// From 0 to [`FAR`].
    pub way: i64,
    /// From [`HIGH`] down to 0, which is the ground.
    pub height: i64,
}

impl World {
    pub fn flight(&self) -> Option<&Flight> {
        self.coop.as_ref()?.flight.as_ref()
    }
    /// How many engines run, and how many there are.
    pub fn engines(&self) -> (usize, usize) {
        let all = || self.things.iter().filter(|t| t.kind == ThingKind::Engine);
        (all().filter(|t| t.hit_at.is_none()).count(), all().count())
    }
    pub(crate) fn has_arrived(&self) -> bool {
        self.flight().is_some_and(|f| f.way >= FAR)
    }
    pub(crate) fn has_come_down(&self) -> bool {
        self.flight().is_some_and(|f| f.height <= 0)
    }

    pub(crate) fn update_flight(&mut self) {
        let now = self.now;
        if self.coop.as_ref().is_none_or(|c| c.flight.is_none() || c.opened.is_some()) {
            return;
        }
        // `until` counts how long somebody has been at an engine that has stopped.
        for k in 0..self.things.len() {
            let t = &self.things[k];
            if t.kind != ThingKind::Engine || t.hit_at.is_none() {
                continue;
            }
            let hands = self.players.iter().filter(|p| p.is_alive() && !p.is_boss() && p.pos.distance(t.pos) == 1).count() as i64;
            let t = &mut self.things[k];
            t.owed = if hands == 0 { (t.owed - TICK_MS as i32).max(0) } else { t.owed + (TICK_MS * hands.min(2)) as i32 };
            if i64::from(t.owed) >= MENDS_MS {
                (t.hit_at, t.owed, t.health) = (None, 0, ENGINE);
                self.sound(Sound::EngineStarts);
            }
        }
        let run = self.engines().0 as i64;
        let Some(f) = self.coop.as_mut().and_then(|c| c.flight.as_mut()) else { return };
        f.way = (f.way + TICK_MS * run).min(FAR);
        // One engine is enough not to sink, and with more of them it climbs again.
        let was = f.height;
        f.height = (f.height + match run { 0 => -TICK_MS, 1 => 0, n => TICK_MS * (n - 1) }).min(HIGH);
        if was / 5_000 != f.height / 5_000 && f.height < was && now > 0 {
            self.sound(Sound::ShipSinks);
        }
    }

    /// An engine that still runs, for a gremlin that nobody gets in the way of: the tile beside it from where it can be
    /// reached.
    pub(crate) fn engine_to_gnaw(&self, n: &Npc, crowd: &[(u32, Pos)]) -> Option<Pos> {
        self.flight()?;
        let is_annoyed = self.players.iter().any(|p| p.is_alive() && p.pos.distance(n.pos) <= 1);
        if n.id % 4 == 3 || is_annoyed {
            return None;
        }
        let is_free = |p: &Pos| self.is_walkable(*p) && !crowd.iter().any(|(other, at)| *other != n.id && at == p);
        let runs = self.things.iter().filter(|t| t.kind == ThingKind::Engine && t.hit_at.is_none());
        runs.flat_map(|t| Dir::ALL.map(|d| t.pos + d)).filter(is_free).min_by_key(|p| (p.distance(n.pos), p.x, p.y))
    }
    /// Whether it had one in reach.
    pub(crate) fn gnaw(&mut self, pos: Pos, damage: i32) -> bool {
        let now = self.now;
        let beside = |t: &&mut crate::things::Thing| t.kind == ThingKind::Engine && t.hit_at.is_none() && t.pos.distance(pos) == 1;
        let Some(t) = self.things.iter_mut().find(beside) else { return false };
        t.health = (t.health - damage).max(1);
        let is_done = t.health <= 1;
        if is_done {
            (t.hit_at, t.owed) = (Some(now), 0);
        }
        self.sound(if is_done { Sound::EngineStops } else { Sound::GremlinGnaws });
        true
    }
}

// --- The storm roc ---------------------------------------------------------------------------------

/// How long it looks for somebody, at first and when it is angry.
const CIRCLES_MS: [i64; 2] = [2_800, 1_700];
/// How long a rod stays charged, and how far away a bolt still goes there.
pub const CHARGED_MS: i64 = 22_000;
pub const ROD_REACH: i32 = 2;
const STUNNED_MS: i64 = 9_000;
/// How long it beats its wings.
const BEATS_MS: i64 = 3_600;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Soars {
    /// Only its shadow is on the ground.
    Circles,
    /// Along a lane, with its claws out.
    Dives,
    /// At one edge, with a wind that takes everybody to the other.
    Beats,
    /// Lightning goes to where people are.
    Calls,
    /// The rods have given it all back.
    Falls,
    Stunned,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Roc {
    pub health: i32,
    pub max_health: i32,
    pub hurt_at: i64,
    pub mood: Soars,
    pub since: i64,
    pub until: i64,
    /// Where it comes from when it dives or beats its wings, and along which row or column.
    pub side: Dir,
    pub lane: i32,
    pub nest: Pos,
    /// So many rods have to be charged at once.
    pub needs: usize,
    turn: u32,
}

impl Roc {
    fn new(nest: Pos, people: i32, now: i64) -> Self {
        let health = 130 + 54 * people;
        let needs = (2 + (people - 1) / 2).clamp(2, 4) as usize;
        Roc { health, max_health: health, hurt_at: -10_000, mood: Soars::Circles, since: now, until: now + 5_000, side: Dir::Up, lane: nest.x, nest, needs, turn: 0 }
    }
    pub fn is_angry(&self) -> bool {
        self.health * 2 <= self.max_health
    }
    pub fn place(&self) -> Area {
        Area::new(self.nest.x - 2, self.nest.y - 1, self.nest.x + 2, self.nest.y + 1)
    }
    /// Where it lies, if it does.
    pub fn body(&self) -> Option<Area> {
        (self.mood == Soars::Stunned).then(|| self.place())
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        [&mut self.hurt_at, &mut self.since, &mut self.until].into_iter().for_each(|t| *t += by);
    }
    fn begin(&mut self, mood: Soars, now: i64, ms: i64) {
        (self.mood, self.since, self.until) = (mood, now, now + ms);
    }
}

impl World {
    pub fn roc(&self) -> Option<&Roc> {
        self.coop.as_ref()?.roc.as_ref()
    }
    pub fn charged(&self) -> usize {
        self.things.iter().filter(|t| t.kind == ThingKind::Rod && t.hit_at.is_some()).count()
    }
    /// The rod that takes a bolt which is meant for this tile.
    pub fn rod_near(&self, p: Pos) -> Option<Pos> {
        self.things.iter().filter(|t| t.kind == ThingKind::Rod && t.pos.distance(p) <= ROD_REACH).min_by_key(|t| (t.pos.distance(p), t.pos.x, t.pos.y)).map(|t| t.pos)
    }

    /// Lightning that hits this tile, or the rod beside it. Returns whether it hit a rod, and so nobody.
    pub(crate) fn catch_bolt(&mut self, p: Pos) -> bool {
        let Some(rod) = self.rod_near(p) else { return false };
        let now = self.now;
        self.things.iter_mut().filter(|t| t.kind == ThingKind::Rod && t.pos == rod).for_each(|t| t.hit_at = Some(now));
        self.sound(Sound::RodCharged);
        true
    }

    pub(crate) fn update_roc(&mut self) {
        if self.are_foes_held() {
            return;
        }
        let Some(mut r) = self.coop.as_mut().and_then(|c| c.roc.take()) else { return };
        self.run_roc(&mut r);
        self.coop.iter_mut().for_each(|c| c.roc = Some(r.clone()));
    }

    fn run_roc(&mut self, r: &mut Roc) {
        let now = self.now;
        let is_down = matches!(r.mood, Soars::Falls | Soars::Stunned);
        for t in self.things.iter_mut().filter(|t| t.kind == ThingKind::Rod) {
            t.hit_at = t.hit_at.filter(|at| now < at + CHARGED_MS || is_down);
        }
        if !is_down && r.mood != Soars::Dives && self.charged() >= r.needs {
            r.begin(Soars::Falls, now, StrikeKind::Tumble.warns());
            self.announce(StrikeKind::Tumble, r.place(), Dir::Down);
            return;
        }
        if r.mood == Soars::Circles && now % 150 == 0 {
            self.shadow(r);
        }
        if now < r.until {
            return;
        }
        let mood = usize::from(r.is_angry());
        match r.mood {
            Soars::Circles => {
                r.turn += 1;
                match r.turn % 4 {
                    1 | 3 => self.call_lightning(r),
                    2 => {
                        let (across, along) = if r.side.is_vertical() { (self.width, self.height) } else { (self.height, self.width) };
                        let (from, to) = ((r.lane - 1).max(0), (r.lane + 1).min(across - 1));
                        let lane = if r.side.is_vertical() { Area::new(from, 0, to, along - 1) } else { Area::new(0, from, along - 1, to) };
                        self.announce(StrikeKind::Dive, lane, r.side.opposite());
                        r.begin(Soars::Dives, now, StrikeKind::Dive.warns() + i64::from(along) * StrikeKind::Dive.pace() + 500);
                    }
                    _ => {
                        self.raise_wind(r.side.opposite(), BEATS_MS);
                        self.sound(Sound::RocBeats);
                        r.begin(Soars::Beats, now, RISES_MS + BEATS_MS);
                    }
                }
            }
            Soars::Falls => r.begin(Soars::Stunned, now, STUNNED_MS),
            Soars::Dives | Soars::Beats | Soars::Calls | Soars::Stunned => {
                if r.mood == Soars::Stunned {
                    self.things.iter_mut().filter(|t| t.kind == ThingKind::Rod).for_each(|t| t.hit_at = None);
                    self.sound(Sound::RocScreams);
                }
                r.side = if r.mood == Soars::Dives { r.side.opposite() } else { Dir::ALL[self.rng.below(4) as usize] };
                r.begin(Soars::Circles, now, CIRCLES_MS[mood]);
            }
        }
    }

    /// Up to three people have to get away from where they are, or better to a rod.
    fn call_lightning(&mut self, r: &mut Roc) {
        let mut at: Vec<Pos> = self.players.iter().filter(|p| p.is_alive() && !p.is_boss()).map(|p| p.pos).collect();
        at.sort_by_key(|p| (p.x, p.y));
        at.dedup();
        while at.len() > if r.is_angry() { 4 } else { 3 } {
            let k = self.rng.below(at.len() as u32) as usize;
            at.remove(k);
        }
        for p in at {
            self.announce(StrikeKind::Bolt, Area::new(p.x - 1, p.y - 1, p.x + 1, p.y + 1), Dir::Down);
        }
        self.sound(Sound::RocScreams);
        r.begin(Soars::Calls, self.now, StrikeKind::Bolt.warns() + 700);
    }

    /// Its shadow stays in line with whoever is closest to it.
    fn shadow(&self, r: &mut Roc) {
        let is_up = r.side.is_vertical();
        let along = |p: &Player| if is_up { p.pos.x } else { p.pos.y };
        let Some(prey) = self.players.iter().filter(|p| p.is_alive() && !p.is_boss()).min_by_key(|p| (along(p) - r.lane).abs()) else { return };
        let last = if is_up { self.width } else { self.height } - 2;
        r.lane = (r.lane + (along(prey) - r.lane).signum()).clamp(1, last);
    }

    /// Once at a time, however many of its tiles are hit.
    pub(crate) fn hurt_roc(&mut self, is_hit: &impl Fn(Pos, Offset) -> bool, amount: i32) {
        let now = self.now;
        let Some(r) = self.coop.as_mut().and_then(|c| c.roc.as_mut()) else { return };
        if r.hurt_at == now || r.health <= 0 || !r.body().is_some_and(|b| b.tiles().any(|p| is_hit(p, Offset::default()))) {
            return;
        }
        (r.health, r.hurt_at) = ((r.health - amount).max(0), now);
        self.sound(Sound::RocHurt);
    }
    pub(crate) fn touches_roc(&self, here: Offset) -> bool {
        self.roc().and_then(Roc::body).is_some_and(|b| b.tiles().any(|p| crate::smooth::close(here, spot(p, Offset::default()))))
    }
}

// --- Those who fly about ---------------------------------------------------------------------------

/// How long a buzzard is on its way down, and how long it sits there after that.
pub const SWOOPS_FOR_MS: i64 = 450;
pub(crate) const SWOOP_MS: i64 = 90;
pub const SITS_MS: i64 = 1_700;

impl World {
    /// Stays in line with somebody, comes down on them, and has to rest then. It gets over everything.
    pub(crate) fn update_buzzard(&mut self, n: &mut Npc) {
        let now = self.now;
        if n.is_leaping(now) {
            return self.swoop(n);
        }
        if let Some(until) = n.aims_until {
            if now >= until {
                (n.aims_until, n.leaps_until, n.last, n.attacks) = (None, now + SWOOPS_FOR_MS, now, n.attacks + 1);
                self.sound(Sound::BuzzardScreams);
            }
            return;
        }
        let is_tired = n.attacks > 0 && now < n.last + SWOOPS_FOR_MS + SITS_MS;
        // There is nothing to sit on beside the board.
        if is_tired && self.square(n.pos).is_some_and(|s| !s.is_outside && s.terrain != crate::Terrain::Deep) {
            return;
        }
        let Some(prey) = self.nearest_player(n.pos, |i| self.players[i].is_human()).map(|i| self.players[i].pos) else { return };
        let (x, y) = (prey.x - n.pos.x, prey.y - n.pos.y);
        let along = if x > 0 { Dir::Right } else { Dir::Left };
        let up = if y > 0 { Dir::Up } else { Dir::Down };
        let is_in_line = x == 0 || y == 0;
        if !is_tired && n.offset == Offset::default() && is_in_line && (2..=5).contains(&prey.distance(n.pos)) {
            (n.facing, n.aims_until) = (if x == 0 { up } else { along }, Some(now + n.kind.aims_ms()));
            return;
        }
        // Into the same row or column first, whichever is closer, and away from whoever is right below it.
        let wish = match (x, y) {
            (0, 0) => n.facing,
            (0, _) | (_, 0) if prey.distance(n.pos) < 2 => (if x == 0 { up } else { along }).opposite(),
            (0, _) => up,
            (_, 0) => along,
            _ if x.abs() <= y.abs() => along,
            _ => up,
        };
        self.fly(n, wish, n_pace(n));
    }

    /// Towards there, and over whatever it is, but not off the board.
    pub(crate) fn fly(&mut self, n: &mut Npc, wish: Dir, pace: i64) {
        let mut left = crate::smooth::speed(pace);
        while left > 0 {
            if n.offset == Offset::default() {
                n.facing = wish;
                if self.square(n.pos + wish).is_none() {
                    return;
                }
            }
            let by = left.min(crate::smooth::to_next_middle(n.offset, n.facing));
            left -= by;
            crate::smooth::glide(&mut n.pos, &mut n.offset, n.facing, by);
            if n.offset == Offset::default() {
                return;
            }
        }
    }

    /// Straight on, until it is level with somebody and turns towards them.
    fn swoop(&mut self, n: &mut Npc) {
        if n.offset == Offset::default() {
            let ways = Dir::ALL.into_iter().filter(|d| *d != n.facing.opposite());
            let sees = |d: &Dir| (1..=3).any(|k| self.players.iter().any(|p| p.is_human() && p.pos == n.pos.step(*d, k)));
            n.facing = ways.into_iter().find(sees).unwrap_or(n.facing);
        }
        self.fly(n, n.facing, SWOOP_MS);
        let here = spot(n.pos, n.offset);
        let hit = (0..self.players.len()).find(|i| self.players[*i].is_alive() && crate::smooth::close(here, spot(self.players[*i].pos, self.players[*i].offset)));
        if let Some(i) = hit {
            // Once is enough. It lands where they are.
            n.leaps_until = self.now;
            self.strike(i, 10 + (n.grade / 2).clamp(0, 7), n.facing);
        }
    }

    /// For gremlins: the engine it is after, and the tile that it does that from.
    pub(crate) fn sabotage(&mut self, n: &mut Npc, at: Pos, in_the_way: Option<Dir>, damage: i32) {
        let engine = Dir::ALL.into_iter().find(|d| self.things.iter().any(|t| t.kind == ThingKind::Engine && t.hit_at.is_none() && t.pos == n.pos + *d));
        let Some(way) = in_the_way.or(engine.filter(|_| n.pos == at)) else { return };
        (n.facing, n.last, n.attacks) = (way, self.now, n.attacks + 1);
        if in_the_way.is_some() {
            self.smash(n.pos + way);
        } else {
            self.gnaw(n.pos, damage);
        }
    }
}

/// Milliseconds per tile, less for those that come later.
fn n_pace(n: &Npc) -> i64 {
    (290 - 6 * i64::from(n.grade.max(0))).max(220)
}

// --- The grapnel -----------------------------------------------------------------------------------

/// How far its hook gets, how long it needs for a tile on its way out and back, and how hard it hits.
pub const HOOK_REACH: i32 = 8;
pub const HOOK_OUT_MS: i64 = 22;
pub const HOOK_BACK_MS: i64 = 48;
const HOOK: i32 = 14;
/// Whoever was pulled needs a moment to get up again.
const DAZED_MS: i64 = 900;
const STUMBLES_MS: i64 = 250;

/// What a hook on a rope has got hold of. The rules move it at once, and whoever draws it has time for that.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Hook {
    pub owner: usize,
    pub dir: Dir,
    /// Where it was thrown from, and what it got hold of or where it came to its end.
    pub from: Pos,
    pub to: Pos,
    pub since: i64,
    /// Which one it pulls over to them, and to which tile.
    pub takes: Option<(u32, Pos)>,
    /// The same for another player, and from where.
    pub drags: Option<(usize, Pos)>,
    /// Where it pulls them.
    pub reels: Option<Pos>,
}

impl Hook {
    pub fn length(&self) -> i32 {
        self.from.distance(self.to)
    }
    /// When it has got to its end.
    pub fn holds_at(&self) -> i64 {
        self.since + HOOK_OUT_MS * i64::from(self.length())
    }
    pub fn ends(&self) -> i64 {
        self.holds_at() + HOOK_BACK_MS * i64::from(self.length())
    }
}

impl World {
    /// Pulls the first enemy in line over to this player, or the player to the first thing that holds, even across a
    /// ravine.
    pub(crate) fn throw_hook(&mut self, i: usize, from: Pos, dir: Dir) {
        let now = self.now;
        let (mut at, mut last_free) = (from, from);
        let (mut takes, mut drags, mut reels) = (None, None, None);
        let beside = if self.is_walkable(from + dir) { from + dir } else { from };
        for _ in 0..HOOK_REACH {
            let next = at + dir;
            let Some(sq) = self.square(next).filter(|s| !s.is_outside) else { break };
            let (is_deep, is_solid) = (sq.terrain == crate::Terrain::Deep, sq.tile != Tile::Empty);
            at = next;
            if let Some(id) = self.npcs.iter().find(|n| n.pos == at && n.kind.is_foe() && !n.is_entering(now)).map(|n| n.id) {
                let place = beside;
                takes = Some((id, place));
                self.hurt_npcs(&|p, _| p == at, HOOK);
                for n in self.npcs.iter_mut().filter(|n| n.id == id) {
                    (n.pos, n.offset, n.aims_until, n.leaps_until) = (place, Offset::default(), None, now);
                    n.slipped_until = now + DAZED_MS;
                }
                break;
            }
            if self.roc().and_then(Roc::body).is_some_and(|b| b.has(at)) {
                self.hurt_roc(&|p, _| p == at, HOOK);
                break;
            }
            let foe = (0..self.players.len()).find(|j| *j != i && self.players[*j].pos == at && self.players[*j].is_alive() && !self.are_friends(i, *j));
            if let Some(j) = foe {
                self.harm_from(j, HOOK, Some(dir));
                drags = Some((j, at)).filter(|_| self.players[j].is_alive() && !self.players[j].is_boss() && !self.is_safe(j));
                break;
            }
            if self.has_thing(at) || is_solid && !is_deep {
                if last_free != from {
                    reels = Some(last_free);
                } else {
                    // Too close to be pulled anywhere, but a block gives way.
                    self.smash(at);
                }
                break;
            }
            if self.is_walkable(at) {
                last_free = at;
            }
        }
        let hook = Hook { owner: i, dir, from, to: at, since: now, takes, drags, reels };
        if let Some((j, _)) = drags {
            let p = &mut self.players[j];
            (p.pos, p.offset, p.trail) = (beside, Offset::default(), None);
            p.drop_wishes();
            p.freeze(now, hook.ends() - now + STUMBLES_MS);
        }
        let p = &mut self.players[i];
        if let Some(to) = reels {
            (p.pos, p.offset, p.trail) = (to, Offset::default(), None);
            p.drop_wishes();
            p.freeze(now, hook.ends() - now);
        } else {
            p.freeze(now, 160);
        }
        self.sound(if takes.is_some() || drags.is_some() || reels.is_some() { Sound::GrapnelHolds } else { Sound::GrapnelFires });
        self.hooks.push(hook);
    }
}

// --- For players who are played by a brain ---------------------------------------------------------

impl World {
    /// The engine that somebody has to get going again, or a rod to wait at for the lightning.
    pub(crate) fn sky_errand(&self, coop: &Coop, me: usize) -> Option<Pos> {
        let here = self.players[me].pos;
        let kind = match coop.goal() {
            Goal::Fly if coop.opened.is_none() => ThingKind::Engine,
            Goal::Roc if self.charged() < self.roc()?.needs => ThingKind::Rod,
            _ => return None,
        };
        let is_wanted = |t: &&crate::Thing| t.kind == kind && (kind == ThingKind::Rod) == t.hit_at.is_none();
        let mut at: Vec<Pos> = self.things.iter().filter(is_wanted).map(|t| t.pos).collect();
        at.sort_by_key(|p| (p.distance(here), p.x, p.y));
        // Everybody goes for one that not two others are closer to.
        let gap = |i: usize, p: Pos| (self.players[i].pos.distance(p), i);
        let closer = |p: &Pos| (0..self.people()).filter(|i| *i != me && self.players[*i].is_alive() && gap(*i, *p) < gap(me, *p)).count();
        let thing = at.into_iter().find(|p| closer(p) < 1 + usize::from(kind == ThingKind::Rod))?;
        Dir::ALL.into_iter().map(|d| thing + d).filter(|p| self.is_walkable(*p)).min_by_key(|p| (p.distance(here), p.x, p.y))
    }
}

// --- All of it, over the network and in recordings -------------------------------------------------

impl Coop {
    pub(crate) fn shift_sky(&mut self, by: i64) {
        self.roc.iter_mut().for_each(|r| r.shift_times(by));
    }
}

impl World {
    pub(crate) fn write_sky(&self, coop: &Coop, out: &mut impl FnMut(i64)) {
        coop.flight.iter().for_each(|f| out(f.way * 100_000 + f.height));
        if let Some(r) = &coop.roc {
            for v in [i64::from(r.health), r.mood as i64, r.since, r.until, r.side as i64, i64::from(r.lane), i64::from(r.turn)] {
                out(v);
            }
        }
    }
}
