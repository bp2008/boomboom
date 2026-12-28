//! The sunken temple. Nobody can breathe there but where bubbles rise, so everybody has to go and get air now and then.
//! There is a ray of light that mirrors lead to where it is needed, a turtle that has to be brought through the halls,
//! and what lives below them, which cannot stand light.

use crate::{Area, Coop, Dir, Event, Npc, Offset, Player, Pos, Sound, StrikeKind, TICK_MS, Terrain, ThingKind, Tile, World, maps::{Goal, Map}, smooth::spot};

// --- Air -------------------------------------------------------------------------------------------

/// So long somebody can do without fresh air.
pub const FULL_AIR: i64 = 45_000;
/// Below this one should think of it.
pub const LOW_AIR: i64 = FULL_AIR * 3 / 10;
/// It takes much less time to get it back.
const BREATHES: i64 = 16;
/// How often somebody without any suffers, and how much.
const CHOKES_MS: i64 = 1_000;
const CHOKES: i32 = 6;
/// How close to the turtle there are still enough bubbles.
const NEAR_TURTLE: i32 = 2;

impl World {
    /// Whether it is a level under water.
    pub fn is_deep_down(&self) -> bool {
        self.level.is_deep_down()
    }

    /// Whether there is air on this tile.
    pub fn has_air(&self, p: Pos) -> bool {
        self.square(p).is_some_and(|s| s.has_air) || self.turtle_area().is_some_and(|a| a.distance(p) <= NEAR_TURTLE)
    }

    pub(crate) fn update_air(&mut self) {
        if !self.is_deep_down() || self.coop.as_ref().is_some_and(|c| c.leaving.is_some() || c.outcome.is_some()) {
            return;
        }
        for i in 0..self.players.len() {
            let has_air = self.has_air(self.players[i].pos);
            let p = &mut self.players[i];
            if !p.is_alive() {
                continue;
            }
            let before = p.air;
            p.air = if has_air { (before + BREATHES * TICK_MS).min(FULL_AIR) } else { (before - TICK_MS).max(0) };
            let air = p.air;
            if has_air && before < FULL_AIR * 7 / 10 && air >= FULL_AIR * 7 / 10 {
                self.sound(Sound::AirTaken);
            } else if before >= LOW_AIR && air < LOW_AIR {
                self.sound(Sound::AirLow);
            }
            if air == 0 && self.now % CHOKES_MS == 0 {
                self.sound(Sound::AirGone);
                self.harm(i, CHOKES);
            }
        }
    }

    /// For those who are played by a brain: whether they should get some air now, and don't stop too early.
    pub(crate) fn needs_air(&self, me: usize) -> bool {
        let p = &self.players[me];
        self.is_deep_down() && !p.is_boss() && (p.air < FULL_AIR * 2 / 5 || p.air < FULL_AIR * 9 / 10 && self.has_air(p.pos))
    }
}

// --- Light -----------------------------------------------------------------------------------------

/// So long the eye has to be lit until it opens the gate.
pub const WAKES_MS: i64 = 1_500;
/// One explosion does not turn a mirror twice.
const TURNS_AGAIN_MS: i64 = 700;
/// How often the light burns those who don't like it, and how hard.
const GLARES_MS: i64 = 300;
const GLARE: i32 = 4;

/// Sunlight from far above, and the eye that waits for it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Light {
    /// The first tile it gets to, and which way it goes there.
    pub from: Pos,
    pub way: Dir,
    pub eye: Pos,
    /// Since when it is lit.
    pub lit: Option<i64>,
}

impl Light {
    fn new(map: &Map) -> Option<Self> {
        let (from, eye) = map.all('I').next().zip(map.all('G').next())?;
        let way = match from {
            Pos { x: 0, .. } => Dir::Right,
            Pos { y: 0, .. } => Dir::Up,
            Pos { x, .. } if x == map.size.0 - 1 => Dir::Left,
            _ => Dir::Down,
        };
        Some(Light { from, way, eye, lit: None })
    }
}

/// Where a mirror sends what comes this way. One stands like a slash, and once it is turned like a backslash.
pub fn mirrored(way: Dir, is_turned: bool) -> Dir {
    let slash = match way {
        Dir::Right => Dir::Up,
        Dir::Up => Dir::Right,
        Dir::Left => Dir::Down,
        Dir::Down => Dir::Left,
    };
    if is_turned { slash.opposite() } else { slash }
}

impl World {
    pub fn light(&self) -> Option<&Light> {
        self.coop.as_ref()?.light.as_ref()
    }

    /// The tiles that the light gets to one after the other, and which way it leaves them.
    pub fn ray_of_light(&self) -> Vec<(Pos, Dir)> {
        self.trace(&|p| self.square(p).is_some_and(|s| s.tile == Tile::Empty), &|p| self.things.iter().find(|t| t.pos == p && t.kind == ThingKind::Mirror).map(|t| t.is_turned))
    }

    fn trace(&self, is_open: &dyn Fn(Pos) -> bool, mirror: &dyn Fn(Pos) -> Option<bool>) -> Vec<(Pos, Dir)> {
        let Some(light) = self.light() else { return vec![] };
        let (mut at, mut way, mut ray) = (light.from, light.way, vec![]);
        // It cannot go round for ever, but nobody has to rely on that.
        while ray.len() < 400 && (at == light.eye || is_open(at) || self.square(at).is_some_and(|s| s.terrain == Terrain::Deep)) {
            if let Some(is_turned) = mirror(at) {
                way = mirrored(way, is_turned);
            }
            ray.push((at, way));
            if at == light.eye {
                break;
            }
            at = at + way;
        }
        ray
    }

    /// The ray as it will be once the fewest mirrors that it takes have been turned, whatever blocks there are.
    fn planned_ray(&self) -> (Vec<Pos>, Vec<(Pos, Dir)>) {
        let mirrors: Vec<(Pos, bool)> = self.things.iter().filter(|t| t.kind == ThingKind::Mirror).map(|t| (t.pos, t.is_turned)).collect();
        let eye = self.light().map(|l| l.eye);
        let is_open = |p: Pos| self.square(p).is_some_and(|s| s.tile != Tile::Barrier);
        let plan = |turned: u32| {
            let mirror = |p: Pos| mirrors.iter().enumerate().find(|(_, (at, _))| *at == p).map(|(k, (_, is_turned))| is_turned ^ (turned >> k & 1 == 1));
            self.trace(&is_open, &mirror)
        };
        let all = 0..1u32 << mirrors.len().min(10);
        let best = all.map(|turned| (turned, plan(turned))).filter(|(_, ray)| ray.last().map(|(p, _)| *p) == eye).min_by_key(|(turned, _)| (turned.count_ones(), *turned));
        let Some((turned, ray)) = best else { return (vec![], vec![]) };
        (mirrors.iter().enumerate().filter(|(k, _)| turned >> k & 1 == 1).map(|(_, (p, _))| *p).collect(), ray)
    }

    /// Notes which mirrors don't stand as they should.
    pub(crate) fn check_mirrors(&mut self) {
        let (wrong, _) = self.planned_ray();
        self.things.iter_mut().filter(|t| t.kind == ThingKind::Mirror).for_each(|t| t.is_wrong = wrong.contains(&t.pos));
    }

    /// Puts them where the drawing says so, and none of the ways to the eye is open yet.
    pub(crate) fn hang_mirrors(&mut self) {
        let Some(places) = self.coop.as_ref().filter(|c| c.light.is_some()).map(|c| c.map().all('Z').collect::<Vec<_>>()) else { return };
        for p in &places {
            self.put_thing(ThingKind::Mirror, *p, None);
            let is_turned = self.rng.below(2) == 0;
            self.things.iter_mut().filter(|t| t.pos == *p).for_each(|t| t.is_turned = is_turned);
        }
        self.check_mirrors();
        // At least half of them have work to do.
        while self.things.iter().filter(|t| t.is_wrong).count() * 2 < places.len() {
            let right: Vec<usize> = (0..self.things.len()).filter(|k| !self.things[*k].is_wrong).collect();
            if right.is_empty() {
                return;
            }
            let k = right[self.rng.below(right.len() as u32) as usize];
            self.things[k].is_turned ^= true;
            let before = self.things.iter().filter(|t| t.is_wrong).count();
            self.check_mirrors();
            if self.things.iter().filter(|t| t.is_wrong).count() <= before {
                return;
            }
        }
    }

    pub(crate) fn turn_mirror(&mut self, k: usize) {
        let now = self.now;
        let t = &mut self.things[k];
        if t.hit_at.is_some_and(|at| now < at + TURNS_AGAIN_MS) || self.coop.as_ref().is_some_and(|c| c.opened.is_some()) {
            return;
        }
        (t.is_turned, t.hit_at) = (!t.is_turned, Some(now));
        self.sound(Sound::MirrorTurns);
        self.check_mirrors();
    }

    pub(crate) fn update_light(&mut self) {
        let now = self.now;
        let Some(light) = self.light().cloned() else { return };
        let ray = self.ray_of_light();
        let is_lit = ray.last().is_some_and(|(p, _)| *p == light.eye);
        if is_lit != light.lit.is_some() && self.coop.as_ref().is_some_and(|c| c.opened.is_none()) {
            self.coop.iter_mut().filter_map(|c| c.light.as_mut()).for_each(|l| l.lit = is_lit.then_some(now));
            if is_lit {
                self.sound(Sound::EyeLit);
            }
        }
        if now % GLARES_MS == 0 {
            self.hurt_npcs(&|at, _| ray.iter().any(|(p, _)| *p == at), GLARE);
        }
    }
    /// Whether the eye has been lit for long enough.
    pub(crate) fn is_eye_awake(&self) -> bool {
        self.light().and_then(|l| l.lit).is_some_and(|t| self.now >= t + WAKES_MS)
    }

    /// For those who are played by a brain: the blocks that are in the way of the light or of the turtle, and the
    /// mirrors that should stay as they are.
    pub(crate) fn chores(&self) -> (Vec<Pos>, Vec<Pos>) {
        if !self.is_deep_down() || self.coop.as_ref().is_some_and(|c| c.opened.is_some()) {
            return (vec![], vec![]);
        }
        let is_block = |p: &Pos| self.square(*p).is_some_and(|s| matches!(s.tile, Tile::Block | Tile::Hammered));
        if let Some(turtle) = self.coop.as_ref().and_then(|c| c.turtle.as_ref()) {
            let ahead = turtle.path.iter().skip(turtle.step).take(6).flat_map(|p| body(*p).tiles());
            return (ahead.filter(is_block).collect(), vec![]);
        }
        if self.light().is_none() {
            return (vec![], vec![]);
        }
        let right = self.things.iter().filter(|t| t.kind == ThingKind::Mirror && !t.is_wrong).map(|t| t.pos).collect();
        (self.planned_ray().1.into_iter().map(|(p, _)| p).filter(is_block).collect(), right)
    }
}

// --- The turtle ------------------------------------------------------------------------------------

/// How long it takes from one tile to the next, and how close somebody has to be for it to dare.
pub const SWIMS_MS: i64 = 820;
const DARES: i32 = 3;

/// It knows the way, but does not go anywhere alone. What it suffers is up to the [`crate::Ward`] of the stage.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Turtle {
    pub path: Vec<Pos>,
    /// Which part of it lies behind, and how much of the next step.
    pub step: usize,
    pub along: i64,
    /// Why it does not go on right now.
    pub waits: Option<Waits>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Waits {
    /// Nobody is with it.
    Alone,
    /// There are blocks, bombs or people in front of it.
    Blocked,
}

/// It is as large as nine tiles.
pub(crate) fn body(p: Pos) -> Area {
    Area::new(p.x - 1, p.y - 1, p.x + 1, p.y + 1)
}

impl Turtle {
    fn new(map: &Map) -> Option<Self> {
        let all: Vec<Pos> = map.all('W').collect();
        let count = |p: &Pos| Dir::ALL.iter().filter(|d| all.contains(&(*p + **d))).count();
        // It begins at the end that is closer to where everybody comes in.
        let first = all.iter().copied().filter(|p| count(p) == 1).min_by_key(|p| map.start.distance(*p))?;
        let mut path = vec![first];
        while let Some(next) = Dir::ALL.into_iter().map(|d| path[path.len() - 1] + d).find(|p| all.contains(p) && !path.contains(p)) {
            path.push(next);
        }
        Some(Turtle { path, step: 0, along: 0, waits: None })
    }
    pub fn is_there(&self) -> bool {
        self.step + 1 >= self.path.len()
    }
    /// The middle of the tiles that it takes up.
    pub fn pos(&self) -> Pos {
        self.path[self.step + usize::from(self.along * 2 > SWIMS_MS)]
    }
    /// Which way it goes, or went last.
    pub fn facing(&self) -> Dir {
        let k = self.step.min(self.path.len() - 2);
        Dir::ALL.into_iter().find(|d| self.path[k] + *d == self.path[k + 1]).unwrap_or(Dir::Right)
    }
}

impl World {
    pub fn turtle(&self) -> Option<&Turtle> {
        self.coop.as_ref()?.turtle.as_ref()
    }
    fn turtle_area(&self) -> Option<Area> {
        self.turtle().map(|t| body(t.pos()))
    }
    /// Whether it is in the way there.
    pub(crate) fn has_turtle(&self, p: Pos) -> bool {
        self.turtle_area().is_some_and(|a| a.has(p))
    }

    pub(crate) fn update_turtle(&mut self) {
        let Some(mut turtle) = self.turtle().cloned() else { return };
        if turtle.is_there() || self.are_foes_held() {
            return;
        }
        let (here, was_waiting) = (body(turtle.pos()), turtle.waits);
        let ahead = body(turtle.path[turtle.step + 1]);
        let is_free = |p: Pos| self.square(p).is_some_and(|s| s.tile == Tile::Empty && s.bomb.is_none()) && !self.players.iter().any(|q| q.is_alive() && q.pos == p);
        let has_company = self.players.iter().any(|p| p.is_alive() && here.distance(p.pos) <= DARES);
        turtle.waits = match (has_company, ahead.tiles().filter(|p| !here.has(*p)).all(is_free)) {
            (false, _) => Some(Waits::Alone),
            (_, false) => Some(Waits::Blocked),
            _ => None,
        };
        if turtle.waits.is_none() {
            turtle.along += TICK_MS;
            if turtle.along >= SWIMS_MS {
                (turtle.along, turtle.step) = (0, turtle.step + 1);
            }
            if was_waiting.is_some() {
                self.sound(Sound::TurtleSings);
            }
        }
        let area = body(turtle.pos());
        if let Some(coop) = &mut self.coop {
            coop.ward.iter_mut().for_each(|w| w.area = area);
            coop.turtle = Some(turtle);
        }
        // Whatever swims there gets out of its way.
        let mut npcs = std::mem::take(&mut self.npcs);
        for n in npcs.iter_mut().filter(|n| area.has(n.pos) && !n.kind.flies()) {
            let out = self.squares().filter(|(p, s)| s.tile == Tile::Empty && !area.has(*p)).min_by_key(|(p, _)| p.distance(n.pos));
            out.into_iter().for_each(|(p, _)| (n.pos, n.offset) = (p, Offset::default()));
        }
        self.npcs = npcs;
    }

    /// Where it wants to go next, for those who are played by a brain and might stand there. They still
    /// have time to get through, or they would not find a way out.
    pub(crate) fn turtle_ahead(&self, mut tell: impl FnMut(Pos, i64, i64)) {
        let Some(turtle) = self.turtle().filter(|t| !t.is_there()) else { return };
        let next = turtle.path.iter().skip(turtle.step + 1).take(3);
        next.flat_map(|p| body(*p).tiles()).filter(|p| self.square(*p).is_some()).for_each(|p| tell(p, self.now + 1_000, self.now + 1_200));
    }
}

// --- What lives below ------------------------------------------------------------------------------

/// How long it looks for somebody, at first and when it is angry.
const LURKS_MS: [i64; 2] = [2_600, 1_600];
/// How long it breathes in, and how fast that carries people and bombs away.
const SUCKS_MS: i64 = 2_900;
pub const CURRENT_MS: i64 = 400;
/// How far to each side of its mouth, and how far into the board.
const DRAWS_WIDE: i32 = 3;
const DRAWS_FAR: i32 = 13;
/// How long a crystal shines once it has been hit, and how long whoever is dazzled lies there.
pub const SHINES_MS: i64 = 15_000;
const DAZZLED_MS: i64 = 9_000;
/// Whoever is too close to it then gets stung.
const STINGS_MS: i64 = 600;
const STING: i32 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Hunt {
    /// Only its lure can be seen, in line with somebody.
    Lurks,
    /// Right through the board.
    Rushes,
    /// Opens its mouth, and everything drifts towards it.
    Sucks,
    /// There is too much light, and down it comes.
    Falls,
    Dazzled,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Angler {
    pub health: i32,
    pub max_health: i32,
    pub hurt_at: i64,
    pub hunt: Hunt,
    pub since: i64,
    pub until: i64,
    /// At which edge of the board it is, and in line with which row or column.
    pub side: Dir,
    pub lane: i32,
    /// Where it comes down.
    pub nest: Pos,
    /// So many crystals have to shine at once.
    pub needs: usize,
    turn: u32,
}

impl Angler {
    fn new(nest: Pos, people: i32, now: i64) -> Self {
        let health = 120 + 60 * people;
        let needs = (2 + (people - 1) / 2).clamp(2, 4) as usize;
        Angler { health, max_health: health, hurt_at: -10_000, hunt: Hunt::Lurks, since: now, until: now + 5_000, side: Dir::Up, lane: nest.x, nest, needs, turn: 0 }
    }
    pub fn is_angry(&self) -> bool {
        self.health * 2 <= self.max_health
    }
    /// Where it lies, if it does.
    pub fn body(&self) -> Option<Area> {
        (self.hunt == Hunt::Dazzled).then(|| self.place())
    }
    pub fn place(&self) -> Area {
        Area::new(self.nest.x - 2, self.nest.y - 1, self.nest.x + 2, self.nest.y + 1)
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        [&mut self.hurt_at, &mut self.since, &mut self.until].into_iter().for_each(|t| *t += by);
    }
    fn begin(&mut self, hunt: Hunt, now: i64, ms: i64) {
        (self.hunt, self.since, self.until) = (hunt, now, now + ms);
    }
}

impl World {
    pub fn angler(&self) -> Option<&Angler> {
        self.coop.as_ref()?.angler.as_ref()
    }
    /// How many crystals shine at the moment.
    pub fn shining(&self) -> usize {
        self.things.iter().filter(|t| t.kind == ThingKind::Crystal && t.hit_at.is_some()).count()
    }

    /// So many tiles from the edge where its mouth is, if a tile is close enough to it.
    fn before_mouth(&self, a: &Angler, p: Pos, wide: i32) -> Option<i32> {
        let (across, far) = match a.side {
            Dir::Left => (p.y, p.x),
            Dir::Right => (p.y, self.width - 1 - p.x),
            Dir::Down => (p.x, p.y),
            Dir::Up => (p.x, self.height - 1 - p.y),
        };
        Some(far).filter(|_| (across - a.lane).abs() <= wide)
    }

    /// Which way the water runs on this tile, while it breathes in.
    pub fn current(&self, p: Pos) -> Option<Dir> {
        let a = self.angler().filter(|a| a.hunt == Hunt::Sucks && self.now >= a.since + 500)?;
        self.before_mouth(a, p, DRAWS_WIDE).filter(|far| *far <= DRAWS_FAR).map(|_| a.side)
    }

    pub(crate) fn update_angler(&mut self) {
        if self.are_foes_held() {
            return;
        }
        let Some(mut a) = self.coop.as_mut().and_then(|c| c.angler.take()) else { return };
        self.run_angler(&mut a);
        self.coop.iter_mut().for_each(|c| c.angler = Some(a.clone()));
    }

    fn run_angler(&mut self, a: &mut Angler) {
        let now = self.now;
        for t in self.things.iter_mut().filter(|t| t.kind == ThingKind::Crystal) {
            // While it lies there none of them goes out.
            t.hit_at = t.hit_at.filter(|at| now < at + SHINES_MS || matches!(a.hunt, Hunt::Falls | Hunt::Dazzled));
        }
        let is_dazzled = matches!(a.hunt, Hunt::Falls | Hunt::Dazzled);
        if !is_dazzled && a.hunt != Hunt::Rushes && self.shining() >= a.needs {
            a.begin(Hunt::Falls, now, StrikeKind::Flop.warns());
            self.announce(StrikeKind::Flop, a.place(), Dir::Down);
            return;
        }
        if a.hunt == Hunt::Dazzled && now % STINGS_MS == 0 {
            for i in 0..self.players.len() {
                if self.players[i].is_alive() && a.place().has(self.players[i].pos) {
                    self.harm(i, STING);
                }
            }
        }
        if a.hunt == Hunt::Lurks {
            self.follow(a);
        }
        if a.hunt == Hunt::Sucks && self.chokes_it(a) {
            (a.health, a.hurt_at) = ((a.health - a.max_health / 14).max(0), now);
            self.sound(Sound::AnglerHurt);
        }
        if now < a.until {
            return;
        }
        let mood = usize::from(a.is_angry());
        match a.hunt {
            Hunt::Lurks => {
                a.turn += 1;
                let (width, height) = (self.width, self.height);
                let lane = |wide: i32, deep: Option<i32>| match a.side {
                    Dir::Left | Dir::Right => {
                        let (from, to) = match (deep, a.side) {
                            (None, _) => (0, width - 1),
                            (Some(d), Dir::Left) => (0, d - 1),
                            (Some(d), _) => (width - d, width - 1),
                        };
                        Area::new(from, (a.lane - wide).max(0), to, (a.lane + wide).min(height - 1))
                    }
                    Dir::Up | Dir::Down => {
                        let (from, to) = match (deep, a.side) {
                            (None, _) => (0, height - 1),
                            (Some(d), Dir::Down) => (0, d - 1),
                            (Some(d), _) => (height - d, height - 1),
                        };
                        Area::new((a.lane - wide).max(0), from, (a.lane + wide).min(width - 1), to)
                    }
                };
                if a.turn % 3 == 0 {
                    self.announce(StrikeKind::Gulp, lane(2, Some(2)), a.side);
                    a.begin(Hunt::Sucks, now, SUCKS_MS);
                } else {
                    let length = i64::from(if a.side.is_vertical() { height } else { width });
                    self.announce(StrikeKind::Rush, lane(1, None), a.side.opposite());
                    a.begin(Hunt::Rushes, now, StrikeKind::Rush.warns() + length * StrikeKind::Rush.pace() + 500);
                }
            }
            Hunt::Falls => a.begin(Hunt::Dazzled, now, DAZZLED_MS),
            Hunt::Rushes | Hunt::Sucks | Hunt::Dazzled => {
                if a.hunt == Hunt::Dazzled {
                    self.things.iter_mut().filter(|t| t.kind == ThingKind::Crystal).for_each(|t| t.hit_at = None);
                    self.sound(Sound::AnglerGrowls);
                }
                a.side = if a.hunt == Hunt::Rushes { a.side.opposite() } else { Dir::ALL[self.rng.below(4) as usize] };
                a.begin(Hunt::Lurks, now, LURKS_MS[mood]);
            }
        }
    }

    /// Stays in line with whoever is closest to where it is, but not faster than one could run.
    fn follow(&mut self, a: &mut Angler) {
        const EVERY_MS: i64 = 150;
        if self.now % EVERY_MS != 0 {
            return;
        }
        let is_up = a.side.is_vertical();
        let far = |p: &Player| (if is_up { p.pos.x } else { p.pos.y } - a.lane).abs();
        let Some(prey) = self.players.iter().filter(|p| p.is_alive() && !p.is_boss()).min_by_key(|p| far(p)) else { return };
        let (at, last) = if is_up { (prey.pos.x, self.width - 2) } else { (prey.pos.y, self.height - 2) };
        a.lane = (a.lane + (at - a.lane).signum()).clamp(1, last);
    }

    /// A bomb that has drifted into its mouth is the last thing it wanted.
    fn chokes_it(&mut self, a: &Angler) -> bool {
        let is_in = |b: &crate::Bomb| self.before_mouth(a, b.pos, 1).is_some_and(|far| far == 0) && b.offset == Offset::default();
        let Some(k) = self.bombs.iter().position(is_in).filter(|_| self.now >= a.since + 500) else { return false };
        let bomb = self.bombs.remove(k);
        self.square_mut(bomb.pos).bomb = None;
        self.release_bomb(bomb.id, bomb.pos);
        self.events.push(Event::FuseOut(bomb.id));
        true
    }

    /// Once at a time, however many of its tiles are hit.
    pub(crate) fn hurt_angler(&mut self, is_hit: &impl Fn(Pos, Offset) -> bool, amount: i32) {
        let now = self.now;
        let Some(a) = self.coop.as_mut().and_then(|c| c.angler.as_mut()) else { return };
        if a.hurt_at == now || a.health <= 0 || !a.body().is_some_and(|b| b.tiles().any(|p| is_hit(p, Offset::default()))) {
            return;
        }
        (a.health, a.hurt_at) = ((a.health - amount).max(0), now);
        self.sound(Sound::AnglerHurt);
    }
    pub(crate) fn touches_angler(&self, here: Offset) -> bool {
        self.angler().and_then(Angler::body).is_some_and(|b| b.tiles().any(|p| crate::smooth::close(here, spot(p, Offset::default()))))
    }

    pub(crate) fn light_crystal(&mut self, k: usize) {
        if self.things[k].hit_at.is_none() {
            self.sound(Sound::CrystalRings);
        }
        // Another hit makes it last longer.
        self.things[k].hit_at = Some(self.now);
    }
}

// --- Those who swim about --------------------------------------------------------------------------

/// How long one can see that a jellyfish is about to give somebody a shock, and how far that gets.
pub const JELLY_GLOWS_MS: i64 = 800;
const JELLY_AGAIN_MS: i64 = 2_300;
/// Whoever a crab gets hold of stays where they are for a moment.
pub(crate) const PINCH_MS: i64 = 380;

/// All tiles around, and the one in the middle.
pub(crate) fn around(p: Pos) -> Area {
    Area::new(p.x - 1, p.y - 1, p.x + 1, p.y + 1)
}

impl World {
    /// Whether it stays where it is, because there is somebody to shock.
    pub(crate) fn jelly_shocks(&mut self, n: &mut Npc) -> bool {
        let now = self.now;
        let area = around(n.pos);
        if let Some(until) = n.aims_until {
            if now >= until {
                (n.aims_until, n.last, n.attacks) = (None, now, n.attacks + 1);
                self.sound(Sound::JellyZaps);
                for i in 0..self.players.len() {
                    if self.players[i].is_alive() && area.has(self.players[i].pos) {
                        self.harm(i, 11 + (n.grade / 2).clamp(0, 6));
                    }
                }
            }
            return true;
        }
        let is_close = n.offset == Offset::default() && now >= n.last + JELLY_AGAIN_MS && self.players.iter().any(|p| p.is_alive() && area.has(p.pos));
        if is_close {
            n.aims_until = Some(now + JELLY_GLOWS_MS);
            self.sound(Sound::JellyGlows);
        }
        is_close
    }
}

// --- The trident -----------------------------------------------------------------------------------

/// How long the wave takes from one tile to the next, how far it gets, and how hard it hits.
pub const WAVE_MS: i64 = 85;
pub const WAVE_REACH: i32 = 7;
const WAVE: i32 = 14;

/// Three tiles wide, it washes away whatever it can.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Wave {
    pub from: Pos,
    pub dir: Dir,
    pub since: i64,
    /// How far each part of it has got, and whether it goes on.
    pub lanes: [(i32, bool); 3],
    owner: usize,
    hit: Vec<u32>,
}

impl Wave {
    /// Where one of its three parts is after so many tiles.
    pub fn tile(&self, lane: usize, far: i32) -> Pos {
        let ((x, y), side) = (self.dir.delta(), lane as i32 - 1);
        Pos::new(self.from.x + x * far + y * side, self.from.y + y * far + x * side)
    }
    pub fn is_over(&self, now: i64) -> bool {
        now > self.since + WAVE_MS * i64::from(WAVE_REACH + 4)
    }
}

impl World {
    pub(crate) fn make_wave(&mut self, i: usize, from: Pos, dir: Dir) {
        self.waves.push(Wave { from, dir, since: self.now, lanes: [(0, true); 3], owner: i, hit: vec![] });
    }

    pub(crate) fn update_waves(&mut self) {
        let now = self.now;
        let mut waves = std::mem::take(&mut self.waves);
        for w in &mut waves {
            if (now - w.since) % WAVE_MS != 0 {
                continue;
            }
            let far = ((now - w.since) / WAVE_MS) as i32 + 1;
            for lane in 0..3 {
                if w.lanes[lane].1 && far <= WAVE_REACH {
                    let p = w.tile(lane, far);
                    let goes_on = self.wash(w, p);
                    w.lanes[lane] = (if goes_on || self.square(p).is_some_and(|s| s.tile == Tile::Empty) { far } else { far - 1 }, goes_on);
                }
            }
        }
        waves.retain(|w| !w.is_over(now));
        self.waves = waves;
    }

    /// Whether the wave gets past this tile.
    fn wash(&mut self, w: &mut Wave, p: Pos) -> bool {
        let Some(sq) = self.square(p).filter(|s| !s.is_outside) else { return false };
        match sq.tile {
            Tile::Block | Tile::Hammered => {
                self.open_block(p);
                return false;
            }
            Tile::Barrier if sq.terrain != Terrain::Deep => return false,
            _ => {}
        }
        let now = self.now;
        let (dir, next) = (w.dir, p + w.dir);
        let swept: Vec<u32> = self.npcs.iter().filter(|n| n.pos == p && !n.is_entering(now)).map(|n| n.id).collect();
        let fresh: Vec<u32> = swept.iter().copied().filter(|id| !w.hit.contains(id)).collect();
        if !fresh.is_empty() {
            let struck: Vec<Pos> = self.npcs.iter().filter(|n| fresh.contains(&n.id)).map(|n| n.pos).collect();
            self.hurt_npcs(&|at, _| struck.contains(&at), WAVE);
            w.hit.extend(fresh);
        }
        // And it takes them along.
        if self.is_walkable(next) {
            for n in self.npcs.iter_mut().filter(|n| swept.contains(&n.id)) {
                (n.pos, n.offset, n.aims_until) = (next, Offset::default(), None);
            }
        }
        for j in 0..self.players.len() {
            if j != w.owner && self.players[j].pos == p && self.players[j].is_alive() && !self.are_friends(w.owner, j) {
                self.harm_from(j, WAVE, Some(dir));
            }
        }
        // The large one feels it only once.
        if !w.hit.contains(&u32::MAX) && self.angler().and_then(Angler::body).is_some_and(|b| b.has(p)) {
            w.hit.push(u32::MAX);
            self.hurt_angler(&|at, _| at == p, WAVE);
        }
        self.hurt_things(p, WAVE);
        if let Some(k) = self.bombs.iter().position(|b| b.pos == p && b.kicked.is_none()).filter(|_| self.bomb_can_enter(next)) {
            self.push_bomb(k, dir);
        }
        true
    }
}

// --- All of it -------------------------------------------------------------------------------------

/// What only this level has on a stage.
pub(crate) struct Sunken {
    pub light: Option<Light>,
    pub turtle: Option<Turtle>,
    pub angler: Option<Angler>,
}

impl Sunken {
    pub(crate) fn new(map: &Map, people: i32, now: i64) -> Self {
        let nest = map.all('X').next().filter(|_| map.goal == Goal::Abyss);
        Sunken { light: Light::new(map), turtle: Turtle::new(map), angler: nest.map(|p| Angler::new(p, people, now)) }
    }
}

impl Coop {
    pub(crate) fn shift_sunken(&mut self, by: i64) {
        self.light.iter_mut().filter_map(|l| l.lit.as_mut()).for_each(|t| *t += by);
        self.angler.iter_mut().for_each(|a| a.shift_times(by));
    }
}

impl World {
    pub(crate) fn write_sunken(&self, coop: &Coop, out: &mut impl FnMut(i64)) {
        coop.light.iter().for_each(|l| out(l.lit.unwrap_or(-1)));
        coop.turtle.iter().for_each(|t| out(t.step as i64 * 10_000 + t.along));
        if let Some(a) = &coop.angler {
            for v in [i64::from(a.health), a.hunt as i64, a.since, a.until, a.side as i64, i64::from(a.lane), i64::from(a.turn)] {
                out(v);
            }
        }
        if self.is_deep_down() {
            self.players.iter().for_each(|p| out(p.air));
            self.things.iter().for_each(|t| out(i64::from(t.is_turned)));
            self.waves.iter().for_each(|w| w.lanes.iter().for_each(|l| out(w.since * 100 + i64::from(l.0) * 2 + i64::from(l.1))));
        }
    }
}
