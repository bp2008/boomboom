//! The places of the co-op levels as boards where everybody plays against everybody.
//!
//! Such a level is an ordinary board of any size, with something of its co-op level built into it: water between two
//! ships, rivers of lava, the gaps between the cars of a train. What goes on there, goes on here as well, and its
//! weapon is hidden in a block near the middle. Every board looks the same from both of its ends, so nobody starts at
//! a better place than anybody else.
//!
//! docs/new-arenas.md explains the rest.

use crate::{
    Dir, Level, Pos, Rng, Square, TICK_MS, Terrain, Tile, World,
    maps::Threat,
    robots::{Line, belt},
    toys::{CARS, Loco, rails},
};
use std::collections::VecDeque;

/// Nothing hits an arena before that. Until then, most players are still on their own.
const FIRST_MS: i64 = 15_000;
/// Less than this across, and there is only room for the ordinary board.
const LEAST: i32 = 5;

impl Level {
    /// The co-op level that this one is a part of, and which of its stages looks like it.
    pub const fn origin(self) -> Option<(Level, u8)> {
        Some(match self {
            Level::Cove => (Level::PirateCoop, 1),
            Level::Keep => (Level::DragonCoop, 1),
            Level::Express => (Level::TrainCoop, 1),
            Level::Valley => (Level::ValleyCoop, 2),
            Level::Toys => (Level::ToyCoop, 1),
            Level::Works => (Level::FactoryCoop, 1),
            Level::Sunken => (Level::TempleCoop, 1),
            Level::Harbor => (Level::SkyCoop, 0),
            Level::Carnival => (Level::CarnivalCoop, 1),
            _ => return None,
        })
    }
    pub const fn is_arena(self) -> bool {
        self.origin().is_some()
    }
    const fn threat(self) -> Threat {
        match self {
            Level::Cove => Threat::Guns,
            Level::Keep => Threat::Stalactites,
            Level::Express => Threat::Gantry,
            Level::Valley => Threat::Volcano,
            Level::Toys => Threat::Train,
            Level::Works => Threat::Gates,
            Level::Sunken => Threat::Tentacles,
            Level::Harbor => Threat::Lightning,
            Level::Carnival => Threat::Hoops,
            _ => Threat::None,
        }
    }
}

// --- Drawing a board -------------------------------------------------------------------------------

/// What is special about a board, drawn with the same signs as the maps of the co-op levels. See maps.rs. A space
/// leaves a tile as it is on every other board.
struct Plan {
    width: i32,
    height: i32,
    signs: Vec<char>,
}

/// The even number closest to a fraction, and the odd one.
fn even(over: i32, under: i32) -> i32 {
    2 * ((over + under) / (2 * under))
}
fn odd(over: i32, under: i32) -> i32 {
    2 * (over / (2 * under)) + 1
}

/// About so many of them along a side this long, the same from both of its ends. None is closer to an end than
/// `margin`.
fn spread(long: i32, count: i32, margin: i32, near: fn(i32, i32) -> i32) -> Vec<i32> {
    let middle = (long - 1) / 2;
    let half: Vec<i32> = (0..count / 2).map(|k| near((2 * k + 1) * (long - 1), 2 * count)).filter(|at| *at >= margin && *at <= middle - 2).collect();
    let mut all: Vec<i32> = half.iter().copied().chain(half.iter().map(|at| long - 1 - at)).collect();
    let has_middle = near(middle, 1) == middle && middle >= margin;
    if (count % 2 == 1 || all.is_empty()) && has_middle {
        all.push(middle);
    } else if count == 1 {
        // There is no such tile right in the middle, so there are two of them beside it.
        return spread(long, 2, margin, near);
    }
    all.sort_unstable();
    all.dedup();
    all
}

impl Plan {
    fn new(width: i32, height: i32) -> Self {
        Plan { width, height, signs: vec![' '; (width * height) as usize] }
    }
    fn is_wide(&self) -> bool {
        self.width >= self.height
    }
    /// How far it goes along its longer sides, and along the others.
    fn sides(&self) -> (i32, i32) {
        (self.width.max(self.height), self.width.min(self.height))
    }
    fn tile(&self, along: i32, across: i32) -> Pos {
        if self.is_wide() { Pos::new(along, across) } else { Pos::new(across, along) }
    }
    fn at(&self, p: Pos) -> Option<char> {
        let is_there = (0..self.width).contains(&p.x) && (0..self.height).contains(&p.y);
        is_there.then(|| self.signs[(p.x * self.height + p.y) as usize])
    }
    fn mark(&mut self, p: Pos, sign: char) {
        if self.at(p).is_some() {
            self.signs[(p.x * self.height + p.y) as usize] = sign;
        }
    }
    /// The same place as seen from the other end.
    fn opposite(&self, p: Pos) -> Pos {
        Pos::new(self.width - 1 - p.x, self.height - 1 - p.y)
    }
    fn mark_both(&mut self, p: Pos, sign: char) {
        self.mark(p, sign);
        self.mark(self.opposite(p), sign);
    }
    fn all(&self, sign: char) -> Vec<Pos> {
        let (signs, height) = (self.signs.iter().enumerate(), self.height);
        signs.filter(|(_, s)| **s == sign).map(|(i, _)| Pos::new(i as i32 / height, i as i32 % height)).collect()
    }

    /// Two ships side by side, with planks from one to the other.
    fn cove(&mut self) {
        let (long, short) = self.sides();
        let half = i32::from(short >= 15);
        let planks = spread(long, ((long + 2) / 7).max(2), 2, even);
        for along in 0..long {
            for across in short / 2 - half..=short / 2 + half {
                self.mark(self.tile(along, across), if planks.contains(&along) { '=' } else { '~' });
            }
        }
    }

    /// Lava that winds its way through a cave, and what is left of some bridges.
    fn keep(&mut self) {
        let (long, short) = self.sides();
        let middle = short / 2;
        // Below the middle a river is this far from one end, and above it a little further.
        let rivers: Vec<(i32, i32)> = match (long - 1) / 2 {
            _ if long >= 15 => {
                let at = odd(long - 3, 3).max(3);
                vec![(at, at + 2), (long - 3 - at, long - 1 - at)]
            }
            c if c % 2 == 0 => vec![(c - 1, c + 1)],
            c => vec![(c, c)],
        };
        let ways = spread(short, if short >= 15 { 4 } else { 2 }, 0, even);
        for (low, high) in rivers {
            for across in 0..short {
                let sign = if ways.contains(&across) { '=' } else { '~' };
                match across.cmp(&middle) {
                    std::cmp::Ordering::Less => self.mark(self.tile(low, across), sign),
                    std::cmp::Ordering::Equal => (low..=high).for_each(|along| self.mark(self.tile(along, across), '~')),
                    std::cmp::Ordering::Greater => self.mark(self.tile(high, across), sign),
                }
            }
        }
    }

    /// The roofs of a train, or of several beside each other, with gaps between the cars.
    fn express(&mut self) {
        let (tracks, gaps) = (tracks(self.height), spread(self.width, ((self.width + 4) / 8).max(2) - 1, 3, odd));
        let cars: Vec<(i32, i32)> = {
            let from = std::iter::once(0).chain(gaps.iter().map(|g| g + 1));
            from.zip(gaps.iter().map(|g| g - 1).chain([self.width - 1])).collect()
        };
        for x in &gaps {
            (0..self.height).for_each(|y| self.mark(Pos::new(*x, y), '~'));
            for (low, high) in &tracks {
                // A train in the middle has to look the same from both sides, and the others are each other's mirror images.
                let (is_first, is_middle) = (low + high < self.height, low + high == self.height - 1);
                let quarter = even(high - low, 4).max(2).min(high - low);
                // Two ways over to the next car, or one if there is no room for more.
                let has_both = high - low >= 6 || is_middle;
                for y in [(low + quarter, is_first), (high - quarter, !is_first)].into_iter().filter(|(_, is_one)| has_both || *is_one).map(|(y, _)| y) {
                    self.mark(Pos::new(*x, y), '=');
                }
            }
        }
        for y in tracks.iter().skip(1).map(|(low, _)| low - 1) {
            (0..self.width).for_each(|x| self.mark(Pos::new(x, y), '~'));
            for (from, to) in &cars {
                let middle = from + even(to - from, 2);
                self.mark(Pos::new(middle, y), '=');
                self.mark(Pos::new(self.width - 1 - middle, y), '=');
            }
        }
    }

    /// Pools of lava here and there, or where the floor has fallen in. Each is around one of the rocks.
    fn pools(&mut self, count: i32, spawns: &[Pos], rng: &mut Rng) {
        let is_free = |plan: &Plan, p: Pos| {
            let is_far = |others: &[Pos], gap: i32| others.iter().all(|q| q.distance(p) >= gap);
            let is_inside = p.x > 1 && p.y > 1 && p.x < plan.width - 2 && p.y < plan.height - 2;
            is_inside && is_far(spawns, 4) && is_far(&plan.all('~'), 4) && is_far(&plan.all('A'), 3) && p.distance(plan.opposite(p)) != 2
        };
        for _ in 0..count {
            let Some(at) = (0..20).map(|_| Pos::new(odd(rng.below(self.width as u32) as i32, 1), odd(rng.below(self.height as u32) as i32, 1))).find(|p| is_free(self, *p)) else { continue };
            // Some of them are long.
            let more = Dir::ALL[rng.below(4) as usize];
            let next = Some(at.step(more, 2)).filter(|p| rng.below(3) > 0 && is_free(self, *p));
            for middle in std::iter::once(at).chain(next) {
                self.mark_both(middle, '~');
                Dir::ALL.into_iter().for_each(|d| self.mark_both(middle + d, '~'));
            }
        }
    }

    /// Something that goes round: every tile with the way that leads to the next.
    fn round(from: Pos, to: Pos) -> Vec<(Pos, Dir)> {
        let mut at = from;
        let mut ring = vec![];
        for (way, count) in [(Dir::Up, to.y - from.y), (Dir::Right, to.x - from.x), (Dir::Down, to.y - from.y), (Dir::Left, to.x - from.x)] {
            for _ in 0..count {
                ring.push((at, way));
                at = at + way;
            }
        }
        ring
    }

    /// Rails around the middle, if there is room for the whole train.
    fn toys(&mut self) {
        let corner = Pos::new(even(self.width, 6).max(2), even(self.height, 6).max(2));
        let ring = Plan::round(corner, self.opposite(corner));
        if ring.len() >= 3 * CARS {
            ring.into_iter().for_each(|(p, _)| self.mark(p, 'R'));
        }
    }

    /// Two belts that run past each other, and doors of light between them.
    fn works(&mut self) {
        let (long, short) = self.sides();
        let lane = if short >= 9 { 2 } else { 0 };
        if lane > 0 {
            for along in 2..long - 2 {
                self.mark_both(self.tile(along, lane), if self.is_wide() { '>' } else { '^' });
            }
            let there = if self.is_wide() { '<' } else { 'V' };
            (2..long - 2).for_each(|along| self.mark(self.tile(along, short - 1 - lane), there));
        }
        for along in spread(long, ((long + 2) / 6).max(2), 3, odd) {
            for across in (lane..short - lane).filter(|a| a % 2 == 0 && (lane == 0 || (lane + 1..short - 1 - lane).contains(a))) {
                self.mark(self.tile(along, across), 'L');
            }
        }
    }

    /// Where bubbles rise, never far apart.
    fn sunken(&mut self) {
        for x in spread(self.width, (self.width / 7).max(1), 0, even) {
            for y in spread(self.height, (self.height / 7).max(1), 0, even) {
                self.mark(Pos::new(x, y), 'A');
            }
        }
    }

    /// Islands in the sky, and a bridge from each to the next.
    fn harbor(&mut self) {
        let (long, short) = self.sides();
        let gaps = |side: i32| spread(side, ((side + 3) / 8).max(1), 3, odd);
        let (along, across) = (gaps(long), if short >= 11 { gaps(short) } else { vec![] });
        for a in &along {
            (0..short).for_each(|b| self.mark(self.tile(*a, b), '~'));
        }
        for b in &across {
            (0..long).for_each(|a| self.mark(self.tile(a, *b), '~'));
        }
        // Their corners are round where four of them meet.
        for (a, b) in along.iter().flat_map(|a| across.iter().map(move |b| (*a, *b))) {
            for (x, y) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                self.mark(self.tile(a + x, b + y), '~');
            }
        }
        let middles = |gaps: &[i32], side: i32| -> Vec<i32> {
            let from = std::iter::once(0).chain(gaps.iter().map(|g| g + 1));
            let to = gaps.iter().map(|g| g - 1).chain([side - 1]);
            from.zip(to).flat_map(|(from, to)| [from + even(to - from, 2), to - even(to - from, 2)]).collect()
        };
        for b in middles(&across, short) {
            along.iter().for_each(|a| self.mark(self.tile(*a, b), '='));
        }
        for a in middles(&along, long) {
            across.iter().for_each(|b| self.mark(self.tile(a, *b), '='));
        }
    }

    /// Carousels: rings of belts, as many beside each other as there is room for.
    fn carnival(&mut self) {
        let (long, short) = self.sides();
        // It would take people away from where they start.
        if short < 7 {
            return;
        }
        let (low, wide) = (2, (short - 5).max(2));
        let count = if long >= 2 * wide + 9 { 2 } else { 1 };
        let ring = |from: i32, to: i32, plan: &Plan| {
            let (a, b) = (plan.tile(from, low), plan.tile(to, short - 1 - low));
            Plan::round(a, b)
        };
        let rings = if count == 2 {
            let from = even((long - 1) / 2 - wide, 2).max(2);
            vec![ring(from, from + even(wide, 1), self), ring(long - 1 - from - even(wide, 1), long - 1 - from, self)]
        } else {
            let from = (0..=even(long - 1 - wide, 2).max(2)).rev().step_by(2).find(|at| long - 1 - 2 * at >= 2).unwrap_or(0);
            vec![ring(from, long - 1 - from, self)]
        };
        for (p, way) in rings.into_iter().flatten() {
            self.mark(p, ['^', 'V', '<', '>'][way as usize]);
        }
    }
}

/// The rows of every train that runs beside the others, from the lowest one to the highest.
pub(crate) fn tracks(height: i32) -> Vec<(i32, i32)> {
    let gaps = match height / 2 {
        _ if height < 13 => vec![],
        middle if middle % 2 == 1 => vec![middle],
        middle => {
            let low = odd(height, 3).min(middle - 3);
            vec![low, height - 1 - low]
        }
    };
    let from = std::iter::once(0).chain(gaps.iter().map(|g| g + 1));
    from.zip(gaps.iter().map(|g| g - 1).chain([height - 1])).collect()
}

/// Every tile that somebody can get to from here once all blocks are gone.
fn reach(squares: &[Square], height: i32, from: Pos) -> Vec<bool> {
    let width = squares.len() as i32 / height;
    let number = |p: Pos| (p.x * height + p.y) as usize;
    let mut seen = vec![false; squares.len()];
    seen[number(from)] = true;
    let mut open = VecDeque::from([from]);
    while let Some(here) = open.pop_front() {
        for next in Dir::ALL.map(|d| here + d) {
            let is_there = (0..width).contains(&next.x) && (0..height).contains(&next.y);
            if is_there && !seen[number(next)] && squares[number(next)].tile != Tile::Barrier {
                seen[number(next)] = true;
                open.push_back(next);
            }
        }
    }
    seen
}

/// Builds into an ordinary board what there is on this level, and says what goes on there.
pub(crate) fn build(level: Level, squares: &mut [Square], (width, height): (i32, i32), spawns: &[Pos], rng: &mut Rng) -> Hazards {
    let mut plan = Plan::new(width, height);
    if width.min(height) >= LEAST {
        match level {
            Level::Cove => plan.cove(),
            Level::Keep => plan.keep(),
            Level::Express => plan.express(),
            Level::Valley => plan.pools((width * height / 70).max(1), spawns, rng),
            Level::Toys => plan.toys(),
            Level::Works => plan.works(),
            Level::Sunken => {
                plan.sunken();
                plan.pools(width * height / 110, spawns, rng);
            }
            Level::Harbor => plan.harbor(),
            Level::Carnival => plan.carnival(),
            _ => {}
        }
    }
    let ordinary = squares.to_vec();
    for (sq, sign) in squares.iter_mut().zip(&plan.signs).filter(|(_, sign)| **sign != ' ') {
        (sq.tile, sq.terrain) = match sign {
            '~' => (Tile::Barrier, Terrain::Deep),
            '=' => (Tile::Empty, Terrain::Bridge),
            _ => (Tile::Empty, Terrain::Land),
        };
        (sq.belt, sq.has_air, sq.is_fixed) = (belt(*sign), *sign == 'A', true);
    }
    // Whatever nobody can get to is gone as well. On a board that is too small for all of this, there is none of it.
    let seen = reach(squares, height, spawns[0]);
    if spawns.iter().all(|s| seen[(s.x * height + s.y) as usize]) {
        for (sq, _) in squares.iter_mut().zip(seen).filter(|(sq, seen)| !seen && sq.tile != Tile::Barrier) {
            (sq.tile, sq.terrain, sq.is_fixed) = (Tile::Barrier, Terrain::Deep, true);
        }
    } else {
        squares.clone_from_slice(&ordinary);
        plan = Plan::new(width, height);
    }
    let round = rails(&plan.all('R'));
    Hazards {
        since: 0,
        threat: level.threat(),
        next: FIRST_MS,
        loco: (!round.is_empty()).then(|| Loco::new(round, 0)),
        line: Some(Line::of_gates(plan.all('L'))).filter(|l| !l.gates.is_empty()),
        gust: None,
    }
}

// --- What goes on ----------------------------------------------------------------------------------

/// What happens on a board all by itself, on a stage of a co-op level or in an arena.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Hazards {
    pub since: i64,
    pub threat: Threat,
    /// When it hits next.
    pub(crate) next: i64,
    pub loco: Option<Loco>,
    pub line: Option<Line>,
    pub gust: Option<crate::Gust>,
}

impl Default for Hazards {
    fn default() -> Self {
        Hazards { since: 0, threat: Threat::None, next: 0, loco: None, line: None, gust: None }
    }
}

impl Hazards {
    pub(crate) fn shift_times(&mut self, by: i64) {
        self.since += by;
        self.line.iter_mut().flat_map(|l| &mut l.sockets).filter_map(|(_, since)| since.as_mut()).for_each(|t| *t += by);
        self.hold(by);
    }
    /// The gates go on and off while a stopwatch holds everything that is alive.
    pub(crate) fn hold(&mut self, by: i64) {
        self.next += by;
        self.loco.iter_mut().for_each(|l| l.held_until += by);
        self.gust.iter_mut().for_each(|g| g.shift_times(by));
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        out(self.next);
        self.loco.iter().for_each(|l| l.write_state(out));
        self.line.iter().flat_map(|l| &l.sockets).for_each(|(_, since)| out(since.unwrap_or(-1)));
        self.gust.iter().for_each(|g| out(g.since * 4 + g.dir as i64));
    }
}

impl World {
    /// Hides the weapon of an arena in a block near the middle, or two of them if many play.
    pub(crate) fn hide_relics(&mut self) {
        let (count, opposite) = (self.relics(), |w: &World, p: Pos| Pos::new(w.width - 1 - p.x, w.height - 1 - p.y));
        let middle = Pos::new(self.width / 2, self.height / 2);
        let is_free = |(p, s): &(Pos, &Square)| s.tile != Tile::Barrier && !s.is_fixed && self.players.iter().all(|q| q.spawn.distance(*p) > 1);
        // With two of them, one is for each half.
        let is_far = |p: &Pos| p.distance(opposite(self, *p)) * 3 >= self.width.max(self.height);
        let free: Vec<Pos> = self.squares().filter(is_free).map(|(p, _)| p).collect();
        let mut all: Vec<Pos> = free.iter().copied().filter(|p| count == 1 || is_far(p) && free.contains(&opposite(self, *p))).collect();
        let Some(least) = all.iter().map(|p| p.distance(middle)).min() else { return };
        all.retain(|p| p.distance(middle) <= least + 2);
        let at = all[self.rng.below(all.len() as u32) as usize];
        for p in [at, opposite(self, at)].into_iter().take(count) {
            let sq = self.square_mut(p);
            (sq.tile, sq.has_relic) = (Tile::Block, true);
        }
    }

    /// Everything of the kind that happens in this step. In an arena it stops once somebody has won.
    pub(crate) fn update_hazards(&mut self) {
        let is_done = match &self.coop {
            Some(coop) => coop.leaving.is_some() || coop.outcome.is_some(),
            None => !self.level.is_arena() || self.is_over(),
        };
        if is_done {
            return;
        }
        self.threaten();
        self.update_loco();
        self.update_line();
        self.update_wind();
        self.update_air();
    }

    /// Which co-op level this place belongs to, and to which of its stages. Any other level is only itself.
    pub fn place(&self) -> (Level, u8) {
        self.level.origin().unwrap_or((self.level, self.coop.as_ref().map_or(0, |c| c.stage)))
    }
}

const _: () = assert!(FIRST_MS % TICK_MS == 0);
