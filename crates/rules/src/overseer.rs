//! The machine that runs the robot factory. It stands in the middle of its hall, and nothing gets through its armour. But
//! belts run into its four mouths, and it swallows whatever lies on them, bombs too. After a few of those it shuts its
//! mouths, turns the belts round, and spits hot slag along them. While they are open, its eye sweeps the hall with a beam
//! that one can only hide from.

use crate::{Area, Dir, Pos, Sound, StrikeKind, TICK_MS, TILE, Terrain, Tile, World};

/// A whole turn of the beam, which has corners where the axes are. See [`ray`].
pub const TURN: i64 = 40_000;
/// The angle is counted in thousandths of that.
const FINE: i64 = 1_000;
/// How long the beam takes for a turn, and how long the eye glows before.
const TURNS_MS: [i64; 2] = [14_000, 12_000];
pub const GLOWS_MS: i64 = 1_800;
/// How often it burns whoever stands in it, and how hard.
const BURNS_MS: i64 = 50;
const BURNS: i32 = 3;
/// How many bombs it swallows before it shuts its mouths, and how long they stay open after the first one.
const MOUTHFUL: usize = 3;
const STAYS_OPEN_MS: i64 = 1_500;
/// When the first of them goes off, and the next ones after that.
const DIGESTS_MS: i64 = 800;
const NEXT_MS: i64 = 380;
/// How long the belts run the other way.
const SPITS_MS: i64 = 5_600;
/// From one spot that it welds to the next.
const WELDS_MS: [i64; 2] = [1_500, 1_000];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Task {
    Wakes,
    /// Its mouths are open, and its eye looks round.
    Eats,
    /// It has shut them, and what it has eaten goes off.
    Chews,
    /// The belts run away from it.
    Spits,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Overseer {
    pub body: Area,
    pub health: i32,
    pub max_health: i32,
    pub hurt_at: i64,
    pub task: Task,
    pub since: i64,
    until: i64,
    /// When the bombs in it go off.
    pub eaten: Vec<i64>,
    /// When it last swallowed one.
    pub ate_at: i64,
    angle: i64,
    /// Which way the beam turns.
    is_left: bool,
    next_weld: i64,
}

const NEVER: i64 = i64::MAX / 4;

impl Overseer {
    pub(crate) fn new(body: Area, people: i32, now: i64) -> Self {
        let health = 7 + 4 * people;
        Overseer { body, health, max_health: health, hurt_at: -10_000, task: Task::Wakes, since: now, until: now + 3_000, eaten: vec![], ate_at: -10_000, angle: 5_000 * FINE, is_left: true, next_weld: NEVER }
    }
    pub fn is_angry(&self) -> bool {
        self.health * 2 <= self.max_health
    }
    pub fn has_turned_belts(&self) -> bool {
        self.task == Task::Spits
    }
    pub fn is_open(&self) -> bool {
        self.task == Task::Eats
    }
    /// Which way the beams point, from 0 to [`TURN`]. The second one only comes when it is angry.
    pub fn beams(&self) -> impl Iterator<Item = i64> + use<> {
        let angle = self.angle / FINE;
        (0..if self.is_angry() { 2 } else { 1 }).map(move |k| (angle + k * TURN / 2) % TURN)
    }
    /// Whether the beam burns already, or only glows.
    pub fn burns(&self, now: i64) -> bool {
        self.is_open() && now >= self.since + GLOWS_MS
    }
    fn pace(&self) -> i64 {
        TURN * FINE * TICK_MS / TURNS_MS[usize::from(self.is_angry())] * if self.is_left { 1 } else { -1 }
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        [&mut self.hurt_at, &mut self.since, &mut self.until, &mut self.ate_at, &mut self.next_weld].into_iter().chain(&mut self.eaten).for_each(|t| *t += by);
    }
    fn begin(&mut self, task: Task, now: i64, ms: i64) {
        (self.task, self.since, self.until) = (task, now, now + ms);
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        for v in [i64::from(self.health), self.task as i64, self.since, self.until, self.eaten.len() as i64, self.angle, i64::from(self.is_left), self.next_weld] {
            out(v);
        }
    }
}

/// Where a beam with this angle points: right at 0, up at a quarter of [`TURN`]. Both together are always as long.
pub fn ray(angle: i64) -> (i32, i32) {
    let quarter = TURN / 4;
    let (a, b) = ((quarter - angle % quarter) as i32, (angle % quarter) as i32);
    match angle / quarter {
        0 => (a, b),
        1 => (-b, a),
        2 => (-a, -b),
        _ => (b, -a),
    }
}

impl World {
    pub fn overseer(&self) -> Option<&Overseer> {
        self.coop.as_ref()?.overseer.as_ref()
    }

    /// The tiles that a beam gets to. Whatever stands on the floor stops it.
    pub fn beam(&self, body: Area, angle: i64) -> Vec<Pos> {
        let (middle, (x, y)) = (body.middle(), ray(angle));
        let tile = |from: i32, by: i32, k: i32| (from * TILE + by * k / 3 + TILE / 2).div_euclid(TILE);
        let mut tiles: Vec<Pos> = vec![];
        for k in 1.. {
            let p = Pos::new(tile(middle.x, x, k), tile(middle.y, y, k));
            if body.has(p) || tiles.last() == Some(&p) {
                continue;
            }
            if self.square(p).is_none_or(|s| s.is_outside || s.tile != Tile::Empty && s.terrain != Terrain::Deep) {
                break;
            }
            tiles.push(p);
        }
        tiles
    }

    pub(crate) fn swallows(&self, p: Pos) -> bool {
        self.overseer().is_some_and(|o| o.is_open() && o.body.has(p) && o.eaten.len() < MOUTHFUL && self.now >= o.ate_at + 100)
    }
    pub(crate) fn swallow(&mut self) {
        let now = self.now;
        let Some(o) = self.coop.as_mut().and_then(|c| c.overseer.as_mut()) else { return };
        if o.eaten.is_empty() {
            o.until = now + STAYS_OPEN_MS;
        }
        o.ate_at = now;
        // They go off once it has shut its mouths.
        o.eaten.push(NEVER);
        if o.eaten.len() == MOUTHFUL {
            o.until = now + 200;
        }
        self.sound(Sound::CoreSwallows);
    }

    pub(crate) fn update_overseer(&mut self) {
        if self.are_foes_held() {
            return;
        }
        let Some(mut o) = self.coop.as_mut().and_then(|c| c.overseer.take()) else { return };
        self.run_overseer(&mut o);
        self.coop.iter_mut().for_each(|c| c.overseer = Some(o.clone()));
    }

    fn run_overseer(&mut self, o: &mut Overseer) {
        let now = self.now;
        if o.is_open() && o.burns(now) {
            o.angle = (o.angle + o.pace()).rem_euclid(TURN * FINE);
            if (now - o.since) % BURNS_MS == 0 {
                self.burn_with_beams(o);
            }
            if (now - o.since - GLOWS_MS) % 1_900 == 0 {
                self.sound(Sound::BeamHums);
            }
        }
        if o.task == Task::Chews {
            let due = o.eaten.iter().filter(|t| **t <= now).count();
            o.eaten.retain(|t| *t > now);
            for _ in 0..due {
                (o.health, o.hurt_at) = ((o.health - 1).max(0), now);
                self.sound(Sound::CoreHurt);
            }
        }
        if matches!(o.task, Task::Chews | Task::Spits) && now >= o.next_weld {
            self.weld();
            o.next_weld = now + WELDS_MS[usize::from(o.is_angry())];
        }
        if now < o.until {
            return;
        }
        match o.task {
            Task::Wakes | Task::Spits => {
                o.begin(Task::Eats, now, NEVER - now);
                o.is_left = !o.is_left;
                self.sound(Sound::CoreOpens);
            }
            Task::Eats => {
                for (k, t) in o.eaten.iter_mut().enumerate() {
                    *t = now + DIGESTS_MS + NEXT_MS * k as i64;
                }
                o.begin(Task::Chews, now, DIGESTS_MS + NEXT_MS * o.eaten.len() as i64 + 300);
                o.next_weld = now + 600;
                self.sound(Sound::CoreShuts);
            }
            Task::Chews => {
                o.begin(Task::Spits, now, SPITS_MS);
                self.sound(Sound::BeltsTurn);
                self.spit(o.body);
            }
        }
    }

    fn burn_with_beams(&mut self, o: &Overseer) {
        for angle in o.beams() {
            let tiles = self.beam(o.body, angle);
            for i in 0..self.players.len() {
                if self.players[i].is_alive() && tiles.contains(&self.players[i].pos) {
                    self.harm(i, BURNS);
                }
            }
        }
    }

    /// Along every belt that ends at it.
    fn spit(&mut self, body: Area) {
        for way in Dir::ALL {
            let middle = body.middle();
            let mut arm = std::iter::successors(Some(middle), |p| Some(*p + way)).skip_while(|p| body.has(*p)).take_while(|p| self.square(*p).is_some_and(|s| s.belt.is_some()));
            let Some(first) = arm.next() else { continue };
            let last = arm.last().unwrap_or(first);
            let area = Area::new(first.x.min(last.x), first.y.min(last.y), first.x.max(last.x), first.y.max(last.y));
            self.announce(StrikeKind::Slag, area, way);
        }
    }

    /// One of its arms reaches down from the ceiling where somebody stands.
    fn weld(&mut self) {
        let people: Vec<Pos> = self.players.iter().filter(|p| p.is_alive()).map(|p| p.pos).collect();
        if people.is_empty() {
            return;
        }
        let who = people[self.rng.below(people.len() as u32) as usize];
        let from = Pos::new((who.x - self.rng.below(2) as i32).clamp(0, self.width - 2), (who.y - self.rng.below(2) as i32).clamp(0, self.height - 2));
        self.announce(StrikeKind::Weld, Area { from, to: Pos::new(from.x + 1, from.y + 1) }, Dir::Down);
    }

    /// For those who are played by a brain: the tiles from where a belt carries a bomb into it in time.
    pub(crate) fn feeding_places(&self) -> Vec<Pos> {
        let Some(o) = self.overseer().filter(|o| o.is_open() && o.eaten.is_empty()) else { return vec![] };
        let arm = |way: Dir| {
            let belt = std::iter::successors(Some(o.body.middle()), move |p| Some(*p + way)).skip_while(|p| o.body.has(*p));
            belt.take_while(|p| self.square(*p).is_some_and(|s| s.belt.is_some() && s.bomb.is_none())).take(6)
        };
        Dir::ALL.into_iter().flat_map(arm).collect()
    }

    /// Where the beam will be soon, for the same.
    pub(crate) fn beams_ahead(&self, mut tell: impl FnMut(Pos, i64, i64)) {
        const EVERY_MS: i64 = 120;
        let Some(o) = self.overseer().filter(|o| o.is_open()) else { return };
        let begins = (o.since + GLOWS_MS - self.now).max(0);
        for k in 0..20 {
            let (at, turned) = (self.now + begins + k * EVERY_MS, o.pace() * (k * EVERY_MS / TICK_MS) / FINE);
            for angle in o.beams() {
                self.beam(o.body, (angle + turned).rem_euclid(TURN)).into_iter().for_each(|p| tell(p, at - 160, at + 260));
            }
        }
    }
}
