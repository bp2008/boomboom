//! Plays like a player: looks at the board and presses buttons. Bots are played by it, and the boss of a co-op level. It sees no more than what is on the screen, and all it can do is what a player can.
//!
//! What it does has to be the same everywhere, so it only counts in whole numbers and has dice of its own.

use crate::{Area, Dir, Floor, ItemKind, Morsel, NpcKind, PlayerInput, Pos, Rng, Terrain, Tile, World, world::{FADE_MS, MAX_STRENGTH}};
use std::collections::VecDeque;

/// How well somebody plays who is no person.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Skill {
    Easy,
    Medium,
    Hard,
}

impl Skill {
    pub const ALL: [Skill; 3] = [Skill::Easy, Skill::Medium, Skill::Hard];

    /// What all of them are called, and what their results count for.
    pub fn name(self) -> &'static str {
        match self {
            Skill::Easy => "Easy bot",
            Skill::Medium => "Medium bot",
            Skill::Hard => "Hard bot",
        }
    }

    fn manner(self) -> Manner {
        match self {
            Skill::Easy => Manner { pace: 240, overlooks: 45, late: 550, dreams: 14, hunts: false, roams: true, traps: 0 },
            Skill::Medium => Manner { pace: 130, overlooks: 18, late: 750, dreams: 4, hunts: true, roams: true, traps: 2 },
            Skill::Hard => Manner { pace: 55, overlooks: 2, late: 1_100, dreams: 0, hunts: true, roams: true, traps: 5 },
        }
    }
}

/// Which players are bots, and how good ones.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Bots(u32);

impl Bots {
    pub fn from_bits(bits: u32) -> Self {
        Bots(bits)
    }
    pub fn bits(self) -> u32 {
        self.0
    }
    pub fn with(self, player: usize, skill: Skill) -> Self {
        let place = 2 * player;
        Bots(self.0 & !(3 << place) | (skill as u32 + 1) << place)
    }
    pub fn skill(self, player: usize) -> Option<Skill> {
        Skill::ALL.get((self.0 >> (2 * player) & 3).checked_sub(1)? as usize).copied()
    }
    pub fn has(self, player: usize) -> bool {
        self.skill(player).is_some()
    }
}
const _: () = assert!(2 * crate::MAX_PLAYERS <= 32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Manner {
    /// How often it makes up its mind, in milliseconds. It reacts no faster than this.
    pace: i64,
    /// This many out of a hundred bombs it does not notice in time, and only runs so many milliseconds before they go
    /// off, when it is nearly too late. Nobody would ever win against somebody who sees everything.
    overlooks: u32,
    late: i64,
    /// This many times out of a hundred it stops and thinks of something else.
    dreams: u32,
    /// Whether it goes after the others as soon as it can get to them.
    hunts: bool,
    /// Whether it slowly gets closer to them, once there is nothing else to do.
    roams: bool,
    /// Within so many steps it sees where a bomb would leave somebody no way out.
    traps: i32,
}

/// The boss, and those who play in tests.
const USUAL: Manner = Manner { pace: 80, overlooks: 30, late: 450, dreams: 0, hunts: false, roams: false, traps: 0 };
/// Flames may come so much earlier or later than it expects.
const SPARE_MS: i64 = 60;
/// Once it has turned round it rather waits for a moment than to turn round again, as long as it is safe there.
const TURNS_MS: i64 = 400;
/// Bombs that wait for somebody to press a button may go off in no time.
const ANY_MOMENT_MS: i64 = 700;
const OWN_BUTTON_MS: i64 = 60_000;
/// It does not stay anywhere for longer than this, unless it has to.
const STUCK_MS: i64 = 6_000;
/// Without a bomb for so long, somebody with friends has to look further away for something to do.
const IDLE_MS: i64 = 12_000;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Brain {
    next: i64,
    input: PlayerInput,
    /// Where it is going, so that it does not change its mind all the time.
    goal: Option<Pos>,
    /// Where it hides from fire if it can't get there, for the same reason.
    shelter: Option<Pos>,
    /// Which way it went last, and when it last turned round.
    heading: Option<Dir>,
    turned: i64,
    /// Where it is, and since when.
    settled: (Pos, i64),
    /// When it last laid a bomb.
    bombed: i64,
    rng: Rng,
    manner: Manner,
}

/// So long before a bomb goes off, which is when a duck has to be there.
const DUCK_FUSE_MS: i64 = 2_300;

/// When every tile will be on fire: from when until when, or `None` if it won't.
struct Danger(Vec<Option<(i64, i64)>>);

/// A bomb as somebody sees it who thinks about what it will do.
#[derive(Clone, Copy)]
struct Fuse {
    pos: Pos,
    at: i64,
    power: i32,
}

/// How to get to a tile: when one is there, and the first step.
#[derive(Clone, Copy)]
struct Way {
    at: i64,
    first: Option<Dir>,
    steps: i32,
}

impl World {
    fn tile_number(&self, p: Pos) -> usize {
        (p.x * self.height + p.y) as usize
    }

    /// All tiles that a bomb there would set on fire, and how hot.
    pub(crate) fn blast(&self, from: Pos, power: i32) -> Vec<(Pos, i32)> {
        let mut tiles = vec![(from, power)];
        for dir in Dir::ALL {
            let mut at = from;
            for strength in (1..power).rev() {
                at = at + dir;
                let Some(sq) = self.square(at).filter(|s| s.tile != Tile::Barrier || s.terrain == Terrain::Deep) else { break };
                tiles.push((at, strength));
                if sq.tile != Tile::Empty && sq.terrain != Terrain::Deep || self.has_fixture(at) {
                    break;
                }
            }
        }
        tiles
    }

    /// Everybody this player wants dead: where they are, and whether they can be hurt at the moment.
    fn foes(&self, me: usize) -> Vec<Pos> {
        let now = self.now;
        let players = (0..self.players.len()).filter(|j| *j != me && !self.are_friends(me, *j)).map(|j| &self.players[j]);
        let mut foes: Vec<Pos> = players.filter(|p| p.is_alive() && now >= p.safe_until).map(|p| p.pos).collect();
        if self.level.is_coop() && !self.players[me].is_boss() {
            foes.extend(self.npcs.iter().filter(|n| !n.is_entering(now) && n.kind != NpcKind::Rabbit).map(|n| n.pos));
            // Its middle, and what it is easiest to hit.
            let beast = self.beast().filter(|b| b.mood != crate::Mood::Wakes).map(|b| b.pos);
            foes.extend(beast.into_iter().flat_map(|at| std::iter::once(at).chain(Dir::ALL.map(|d| at + d))));
            // What lies there is easiest to hit from its sides.
            let angler = self.angler().and_then(crate::Angler::body);
            foes.extend(angler.into_iter().flat_map(|a| [a.from, a.to, a.middle(), Pos::new(a.from.x, a.to.y), Pos::new(a.to.x, a.from.y)]));
            let roc = self.roc().and_then(crate::Roc::body);
            foes.extend(roc.into_iter().flat_map(|a| [a.from, a.to, a.middle(), Pos::new(a.from.x, a.to.y), Pos::new(a.to.x, a.from.y)]));
            foes.extend(self.dragon_edge());
            foes.extend(self.what_to_bomb(me));
            foes.extend(self.ducks_in(DUCK_FUSE_MS));
            foes.extend(self.coop.iter().filter_map(|c| c.jack.as_ref()).filter(|j| j.is_out()).map(|j| j.pos));
        }
        foes
    }

    /// What is about to hit there, or fly by.
    fn announced(&self, mut tell: impl FnMut(Pos, i64, i64)) {
        let now = self.now;
        for strike in &self.strikes {
            if strike.kind == crate::StrikeKind::Bolt && self.rod_near(strike.area.middle()).is_some() {
                continue; // a rod takes that
            }
            for p in self.tiles_of(strike) {
                let at = strike.hits_at(p);
                if at >= now {
                    tell(p, at, at + 250);
                }
            }
        }
        // Below the beast, and wherever the other one will be soon.
        if let Some(beast) = self.beast() {
            let near = Area::new(beast.pos.x - 2, beast.pos.y - 2, beast.pos.x + 2, beast.pos.y + 2);
            near.tiles().filter(|p| self.square(*p).is_some()).for_each(|p| tell(p, now, now + 700));
        }
        if let Some(jack) = self.coop.as_ref().and_then(|c| c.jack.as_ref()).filter(|j| j.is_out()) {
            jack.body().tiles().for_each(|p| tell(p, now, now + 1_500));
        }
        if let Some(loco) = &self.hazards.loco {
            if !loco.is_held(now) {
                loco.cars().for_each(|p| tell(p, now, now + loco.passes_in()));
            }
            loco.ahead(now).for_each(|(p, at)| tell(p, at - 60, at + loco.passes_in()));
        }
        if let Some(area) = self.roc().and_then(crate::Roc::body) {
            area.tiles().for_each(|p| tell(p, now, now + 1_500));
        }
        if let Some(area) = self.angler().and_then(crate::Angler::body) {
            area.tiles().for_each(|p| tell(p, now, now + 1_500));
        }
        for area in self.below_hats() {
            area.tiles().for_each(|p| tell(p, now, now + 1_500));
        }
        for n in self.npcs.iter().filter(|n| matches!(n.kind, NpcKind::Jelly | NpcKind::Hound)) {
            let at = n.aims_until.into_iter();
            at.for_each(|at| crate::temple::around(n.pos).tiles().filter(|p| self.square(*p).is_some()).for_each(|p| tell(p, at, at + 200)));
        }
        self.turtle_ahead(&mut tell);
        self.gates_ahead(&mut tell);
        self.beams_ahead(&mut tell);
        if let Some(chase) = self.coop.as_ref().and_then(|c| c.chase.as_ref()) {
            for x in 0..(chase.front() + 4).clamp(0, self.width) {
                let at = chase.arrives(x, now);
                (0..self.height).for_each(|y| tell(Pos::new(x, y), at, at + 60_000));
            }
        }
        // Where a gun points, and where lead flies.
        let guns = self.npcs.iter().filter(|n| n.aims_until.is_some() && !matches!(n.kind, NpcKind::Jelly | NpcKind::Hound)).map(|n| (n.pos, n.facing, n.aims_until.unwrap_or(now)));
        let lead = self.shots.iter().filter(|s| s.owner.is_none()).map(|s| (s.pos, s.dir, now));
        for (from, dir, at) in guns.chain(lead) {
            let mut p = from + dir;
            for _ in 0..8 {
                if self.square(p).is_none_or(|s| s.is_outside || s.tile != Tile::Empty && s.terrain != Terrain::Deep) {
                    break;
                }
                tell(p, at, at + 900);
                p = p + dir;
            }
        }
    }
}

impl Danger {
    /// Without what is overlooked, or with everything there is.
    fn new(world: &World, me: usize, manner: &Manner, more: &[Fuse]) -> Self {
        let now = world.now;
        // The same ones every time it looks.
        let is_seen = |b: &&crate::Bomb| b.owner == me || b.id.wrapping_mul(0x9E37_79B1) >> 8 & 0xFFFF >= manner.overlooks * 0xFFFF / 100 || b.explodes_at.is_some_and(|t| t < now + manner.late);
        // Its own wait for its own button.
        let is_mine = |b: &crate::Bomb| b.owner == me && world.players[me].item.kind == ItemKind::Detonator;
        let fuse = |b: &crate::Bomb| Fuse { pos: b.pos, at: world.silence() + b.explodes_at.unwrap_or(now + if is_mine(b) { OWN_BUTTON_MS } else { ANY_MOMENT_MS }), power: world.players[b.owner].power };
        let mut bombs: Vec<Fuse> = world.bombs.iter().filter(is_seen).map(fuse).collect();
        bombs.extend(more);
        let blasts: Vec<_> = bombs.iter().map(|b| world.blast(b.pos, b.power)).collect();
        // One sets off the next.
        loop {
            let mut changed = false;
            for i in 0..bombs.len() {
                for j in 0..bombs.len() {
                    if bombs[i].at < bombs[j].at && blasts[i].iter().any(|(p, _)| *p == bombs[j].pos) {
                        bombs[j].at = bombs[i].at;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let mut danger = Danger(vec![None; (world.width * world.height) as usize]);
        for (bomb, blast) in bombs.iter().zip(&blasts) {
            for (pos, strength) in blast {
                let lasts = i64::from((*strength).min(MAX_STRENGTH)) * FADE_MS;
                danger.add(world.tile_number(*pos), bomb.at.max(now), bomb.at.max(now) + lasts);
            }
        }
        for e in &world.explosions {
            danger.add(world.tile_number(e.pos), now, now + i64::from(e.strength) * FADE_MS);
        }
        if !world.players[me].is_boss() {
            world.announced(|p, from, to| danger.add(world.tile_number(p), from, to));
        }
        danger
    }
    fn add(&mut self, tile: usize, from: i64, to: i64) {
        let (a, b) = self.0[tile].unwrap_or((from, to));
        self.0[tile] = Some((a.min(from), b.max(to)));
    }
    fn is_free(&self, tile: usize, from: i64, to: i64) -> bool {
        self.0[tile].is_none_or(|(a, b)| to + SPARE_MS < a || from > b + SPARE_MS)
    }
}

/// Every tile that can be reached from this one without getting burnt.
fn ways(world: &World, me: usize, start: Pos, danger: &Danger) -> Vec<Option<Way>> {
    ways_around(world, me, start, danger, &|_| false)
}

/// With more in the way than there is now.
fn ways_around(world: &World, me: usize, start: Pos, danger: &Danger, is_blocked: &dyn Fn(Pos) -> bool) -> Vec<Option<Way>> {
    let (now, delay) = (world.now, world.delay_of(me).max(1));
    let mut all = vec![None; (world.width * world.height) as usize];
    all[world.tile_number(start)] = Some(Way { at: now, first: None, steps: 0 });
    let mut open = VecDeque::from([start]);
    while let Some(here) = open.pop_front() {
        let way = all[world.tile_number(here)].expect("only those that were reached");
        for dir in Dir::ALL {
            let next = here + dir;
            if !world.is_walkable(next) || is_blocked(next) || world.square(next).is_some_and(|s| s.floor == Floor::Hole) {
                continue;
            }
            let i = world.tile_number(next);
            let at = way.at + delay;
            // It is on the next tile halfway there already.
            if all[i].is_some() || !danger.is_free(i, at - delay / 2, at + delay / 2) {
                continue;
            }
            all[i] = Some(Way { at, first: way.first.or(Some(dir)), steps: way.steps + 1 });
            open.push_back(next);
        }
    }
    all
}

impl Brain {
    pub fn new(seed: u64) -> Self {
        Brain { next: 0, input: PlayerInput::default(), goal: None, shelter: None, heading: None, turned: -TURNS_MS, settled: (Pos::new(-1, -1), 0), bombed: 0, rng: Rng::new(seed), manner: USUAL }
    }
    pub fn bot(seed: u64, skill: Skill) -> Self {
        Brain { manner: skill.manner(), ..Brain::new(seed) }
    }

    pub(crate) fn shift_times(&mut self, by: i64) {
        self.next += by;
        self.turned += by;
        self.settled.1 += by;
        self.bombed += by;
    }

    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        out(self.next);
        out(self.rng.state() as i64);
        for place in [self.goal, self.shelter] {
            out(place.map_or(-1, |p| i64::from(p.x) * 1000 + i64::from(p.y)));
        }
        out(self.heading.map_or(-1, |d| d as i64));
        out(self.turned);
        out(self.settled.1);
        out(self.bombed);
        Dir::ALL.into_iter().for_each(|d| out(i64::from(self.input.held[d as usize])));
    }

    /// What this player presses now.
    pub fn play(&mut self, world: &World, me: usize) -> PlayerInput {
        if world.now < self.next {
            // Buttons are pressed once, directions are held.
            self.input = PlayerInput { held: self.input.held, ..PlayerInput::default() };
            return self.input;
        }
        self.next = world.now + self.manner.pace;
        if self.settled.0 != world.players[me].pos {
            self.settled = (world.players[me].pos, world.now);
        }
        if self.manner.dreams > 0 && self.rng.below(100) < self.manner.dreams {
            // It goes on with what it was doing, or stands there.
            self.next += 3 * self.manner.pace;
            self.input = PlayerInput { held: self.input.held, ..PlayerInput::default() };
            return self.input;
        }
        self.input = if world.players[me].is_alive() && !world.players[me].is_frozen(world.now) { self.think(world, me) } else { PlayerInput::default() };
        if self.input.bomb {
            self.bombed = world.now;
        }
        if let Some(way) = Dir::ALL.into_iter().find(|d| self.input.held[*d as usize]) {
            if self.heading == Some(way.opposite()) {
                self.turned = world.now;
            }
            self.heading = Some(way);
        }
        self.input
    }

    fn think(&mut self, world: &World, me: usize) -> PlayerInput {
        let now = world.now;
        let p = &world.players[me];
        let mut input = PlayerInput::default();
        let danger = Danger::new(world, me, &self.manner, &[]);
        let ways = ways(world, me, p.pos, &danger);
        if world.feast.is_some() {
            return self.dine(world, me, &ways);
        }
        let foes = world.foes(me);
        if p.is_werewolf() || p.undead.is_some() {
            return self.prowl(world, me, &foes, &danger, &ways);
        }
        let here = world.tile_number(p.pos);
        let go = |input: &mut PlayerInput, way: Option<Dir>| way.into_iter().for_each(|d| input.held[d as usize] = true);
        let gap = |a: Pos| foes.iter().map(|f| f.distance(a)).min().unwrap_or(99);
        let is_safe = |i: usize| danger.0[i].is_none();

        // --- Musical chairs ---
        if let Some(way) = world.seat_for(me).and_then(|seat| ways[world.tile_number(seat)]) {
            // Nothing goes off before the music plays again, so nothing else matters.
            go(&mut input, way.first);
            self.goal = None;
            return input;
        }

        // --- Out of the fire ---
        let wolf = world.wolf.as_ref().filter(|w| w.is_hunting()).map(|w| w.pos);
        let is_hunted = !p.is_boss() && (world.npcs.iter().any(|n| n.kind != NpcKind::Rabbit && n.pos.distance(p.pos) <= 2) || wolf.is_some_and(|at| at.distance(p.pos) <= 4));
        let has_bomb_left = world.bombs_of(me) < p.max_bombs && !world.has_bomb(p.pos) && !world.has_fire(p.pos) && !world.has_thing(p.pos) && !p.carries;
        if is_hunted && has_bomb_left && self.rng.below(3) == 0 && self.can_get_away(world, me, p.pos) {
            // Whoever comes after it runs into this.
            input.bomb = true;
            self.next = now + 15;
            return input;
        }
        let exits = |pos: Pos| Dir::ALL.into_iter().filter(|d| world.is_walkable(pos + *d)).count() as i32;
        if is_hunted && is_safe(here) {
            // Away from claws and teeth, but not into a corner.
            let claws = |pos: Pos| world.npcs.iter().filter(|n| !n.is_iced(now) && n.kind != NpcKind::Rabbit).map(|n| n.pos).chain(wolf).map(|at| at.distance(pos)).min().unwrap_or(9).min(6);
            let score = |pos: Pos, w: &Way| {
                let first = w.first.map_or(p.pos, |d| p.pos + d);
                12 * claws(pos) + 10 * claws(first) + 3 * exits(pos) - 4 * w.steps + self.wants(world, me, world.square(pos).map_or(ItemKind::None, |s| s.item.kind)) / 3
            };
            let best = world.squares().enumerate().filter_map(|(i, (pos, _))| ways[i].filter(|w| is_safe(i) && w.steps < 12).map(|w| (score(pos, &w), w)));
            go(&mut input, best.max_by_key(|(score, _)| *score).and_then(|(_, w)| w.first));
            return input;
        }
        if !is_safe(here) {
            // It knew that there will be fire when it came this way, and that there is time enough to get through. To
            // turn round for every bomb would have it run to and fro in front of them.
            let is_open = |to: &Pos| world.square(*to).is_some() && is_safe(world.tile_number(*to)) && ways[world.tile_number(*to)].is_some();
            self.goal = self.goal.filter(is_open);
            self.shelter = self.shelter.filter(is_open);
            if let Some(to) = self.goal.or(self.shelter) {
                go(&mut input, ways[world.tile_number(to)].and_then(|w| w.first));
                return input;
            }
            let best = world.squares().enumerate().filter_map(|(i, (pos, _))| ways[i].filter(|_| is_safe(i)).map(|w| (w.steps * 4 - exits(pos), pos, w)));
            if let Some((_, pos, way)) = best.min_by_key(|(cost, ..)| *cost) {
                go(&mut input, way.first);
                self.shelter = Some(pos);
                return input;
            }
            if p.item.kind == ItemKind::Teleporter && p.item.charges > 0 {
                input.use_item = true;
                return input;
            }
            if p.item.kind == ItemKind::Detonator && world.bombs.iter().any(|b| b.owner == me && b.explodes_at.is_none() && now - b.placed_at > 8_000) {
                // It has locked itself in. That hurts, but it would wait forever.
                input.use_item = true;
                return input;
            }
            // Where it takes longest.
            let latest = (0..ways.len()).filter_map(|i| ways[i].map(|w| (danger.0[i].map_or(i64::MAX, |d| d.0), w)));
            go(&mut input, latest.max_by_key(|(at, w)| (*at, if self.manner.roams { w.steps } else { 0 })).and_then(|(_, w)| w.first));
            return input;
        }

        self.shelter = None;

        // --- What it holds ---
        if !p.carries && self.uses_item(world, me, &foes, &danger, &mut input) {
            return input;
        }

        // --- Bombs ---
        // From where a bomb would get at how many of them.
        let mut aims = vec![0i32; ways.len()];
        let targets = world.things.iter().filter(|t| !p.is_boss() && t.is_waiting_target()).map(|t| t.pos);
        // What is in the way of something else than themselves has to go as well.
        let (rubble, keep) = if p.is_boss() { (vec![], vec![]) } else { world.chores() };
        let targets = targets.chain(rubble);
        // Whoever plunders comes first.
        let ward = world.coop.as_ref().and_then(|c| c.ward()).filter(|_| !p.is_boss());
        for foe in foes.iter().copied().chain(targets) {
            for (at, _) in world.blast(foe, p.power) {
                aims[world.tile_number(at)] += 1 + i32::from(ward.is_some_and(|w| w.area.distance(foe) <= 1));
            }
        }
        for at in keep {
            for (at, _) in world.blast(at, p.power) {
                aims[world.tile_number(at)] -= 1;
            }
        }
        // What lies on some belts ends up where it does the most good.
        let feeds = world.feeding_places();
        // More than this many at once are not worth a longer way.
        let most = if ward.is_some() { 4 } else if feeds.is_empty() { 2 } else { 3 };
        for at in feeds {
            aims[world.tile_number(at)] += 3;
        }
        // On the way out nobody stops for a block, or the others would have to wait for the fire.
        let is_leaving = !p.is_boss() && world.coop.as_ref().and_then(|c| c.wants_out(world)).is_some_and(|exit| ways[world.tile_number(exit)].is_some());
        let blocks_at = |at: Pos| if is_leaving { 0 } else { world.blast(at, p.power).iter().filter(|(b, _)| world.square(*b).is_some_and(|s| s.tile != Tile::Empty)).count() as i32 };
        // Once it has won, it only has to survive.
        let is_over = world.is_over();
        let can_bomb = has_bomb_left && !is_over;
        let can_reach_them = (0..ways.len()).any(|i| aims[i] > 0 && ways[i].is_some() && is_safe(i));
        if can_bomb {
            // Close to somebody is good enough now and then: it takes away room.
            let is_worth_it = aims[here] > 0 || self.is_trap(world, me, p.pos, &foes) || gap(p.pos) <= 3 && self.rng.below(4) == 0 || self.goal == Some(p.pos) && blocks_at(p.pos) > 0;
            // After an earthquake for example, there may be walls all around it. To get out hurts, but not for long.
            let is_stuck = !p.is_boss() && now - self.settled.1 > if p.health > 40 { STUCK_MS } else { 4 * STUCK_MS } && blocks_at(p.pos) > 0;
            if is_stuck || is_worth_it && self.can_get_away(world, me, p.pos) {
                input.bomb = true;
                self.goal = None;
                self.settled.1 = now;
                self.next = now + 15;
                return input;
            }
        }

        // --- Kicks somebody else's trouble back to them ---
        if p.kick > 0 {
            for dir in Dir::ALL {
                let bomb = p.pos + dir;
                if !world.has_bomb(bomb) {
                    continue;
                }
                let lane: Vec<Pos> = std::iter::successors(Some(bomb + dir), |at| Some(*at + dir)).take(8).take_while(|at| world.square(*at).is_some_and(|s| s.tile == Tile::Empty && s.item.kind == ItemKind::None && s.bomb.is_none())).collect();
                if lane.iter().any(|at| foes.contains(at)) {
                    go(&mut input, Some(dir));
                    return input;
                }
            }
        }

        // --- Where to go ---
        let touches_to_freeze = matches!(p.item.kind, ItemKind::Popsicle | ItemKind::TwinPop);
        let is_brave = p.is_boss() || self.manner.hunts && !world.level.is_coop() && !is_over && can_reach_them;
        let needs_air = world.needs_air(me);
        let vents: Vec<Pos> = world.squares().filter(|(p, _)| needs_air && world.has_air(*p)).map(|(p, _)| p).collect();
        // With what a bomb there would be worth, if there is a way out.
        let mut all: Vec<(i32, i32, Pos, Way)> = vec![];
        for (i, (pos, sq)) in world.squares().enumerate() {
            let Some(way) = ways[i].filter(|_| is_safe(i)) else { continue };
            let mut score = self.wants(world, me, sq.item.kind) - 5 * way.steps;
            if sq.banana_peel {
                score -= 60;
            }
            let mut bomb = 0;
            if !is_over && !p.carries && (can_bomb || world.bombs_of(me) < p.max_bombs) {
                bomb += 45 * aims[i].min(most) + if needs_air { -400 } else { 0 };
                if !can_reach_them || !is_brave {
                    // Makes its way to them, and finds something on it.
                    bomb += 9 * blocks_at(pos).min(3);
                }
                if way.steps <= self.manner.traps && self.is_trap(world, me, pos, &foes) {
                    bomb += 150;
                }
            }
            let near = gap(pos);
            if is_brave || foes.is_empty() {
                score -= 2 * near.min(20);
                if touches_to_freeze && near == 0 {
                    score += 90;
                }
            } else if near <= 2 {
                score -= 60 - 20 * near;
            } else if self.manner.roams {
                score -= 3 * near;
            }
            if let Some(exit) = world.coop.as_ref().filter(|_| !is_brave).and_then(|c| c.errand(world, me)) {
                score += 60 - 3 * exit.distance(pos).min(40) + if exit == pos { 200 } else { 0 };
            }
            if let Some(ward) = ward {
                score -= 6 * (ward.area.distance(pos) - 4).max(0);
            }
            if needs_air {
                score += if world.has_air(pos) { 400 - 8 * way.steps } else { -8 * vents.iter().map(|v| v.distance(pos)).min().unwrap_or(0) };
            }
            if self.goal == Some(pos) {
                score += 12;
            }
            if !is_brave && pos == p.pos && near > 4 && blocks_at(pos) == 0 {
                // Nothing ever happens here.
                score -= 60;
            }
            all.push((score, bomb, pos, way));
        }
        // It takes long to find out, so only for those that might be the best.
        let mut best: Option<(i32, Pos, Way)> = None;
        all.sort_by_key(|(score, bomb, ..)| -(score + bomb));
        for (score, bomb, pos, way) in all {
            if best.is_some_and(|(most, ..)| most >= score + bomb) {
                break;
            }
            // Where the boss is, there is always room.
            let total = if bomb > 0 && (p.is_boss() || self.can_get_away(world, me, pos)) { score + bomb } else { score };
            if best.is_none_or(|(most, ..)| total > most) {
                best = Some((total, pos, way));
            }
        }
        if is_brave && world.bombs_of(me) < p.max_bombs && best.is_some_and(|(_, pos, _)| pos == p.pos && aims[here] == 0) {
            // Nothing is worth the way, so it goes after somebody, or it would wait for them forever.
            let near = world.squares().enumerate().filter_map(|(i, (pos, _))| ways[i].filter(|_| is_safe(i)).map(|w| (0, pos, w)));
            best = near.min_by_key(|(_, pos, way)| (gap(*pos), way.steps));
        }
        if can_bomb && !needs_air && !p.is_boss() && now - self.bombed > IDLE_MS && let Some(coop) = &world.coop && coop.wants_out(world).is_none() {
            // Everything close is done, and what is left is a long way off.
            let aim = world.things.iter().filter(|t| t.is_waiting_target()).map(|t| t.pos).chain(coop.next_key()).chain(world.shift(coop, me)).chain(coop.exit().map(|e| e.middle())).min_by_key(|at| at.distance(p.pos));
            let mut far: Vec<(i32, Pos, Way)> = (world.squares().enumerate())
                .filter_map(|(i, (pos, _))| Some((pos, ways[i].filter(|_| is_safe(i) && (aims[i] > 0 || blocks_at(pos) > 0))?)))
                .map(|(pos, way)| (way.steps + aim.map_or(0, |a| 2 * a.distance(pos)), pos, way))
                .collect();
            far.sort_by_key(|(cost, ..)| *cost);
            best = far.into_iter().find(|(_, pos, _)| self.can_get_away(world, me, *pos)).or(best);
        }
        if let Some((_, pos, way)) = best {
            self.goal = Some(pos);
            let is_hesitant = now < self.turned + TURNS_MS;
            go(&mut input, way.first.filter(|d| !is_hesitant || self.heading != Some(d.opposite())));
        }
        input
    }

    /// At a feast there are no bombs, and it is all about who runs after whom.
    fn dine(&self, world: &World, me: usize, ways: &[Option<Way>]) -> PlayerInput {
        let Some(feast) = &world.feast else { return PlayerInput::default() };
        let is_scary = feast.is_scary(world.now);
        let others: Vec<Pos> = (0..world.players.len()).filter(|i| *i != me && world.players[*i].is_alive() && (me == feast.glutton || *i == feast.glutton)).map(|i| world.players[i].pos).collect();
        let is_hunter = (me == feast.glutton) == is_scary;
        let score = |pos: Pos, w: &Way| {
            let near = others.iter().map(|at| at.distance(pos)).min().unwrap_or(9);
            let food = match world.square(pos).and_then(|s| s.morsel).filter(|_| me == feast.glutton) {
                None => 0,
                Some(Morsel::Candy) => 6,
                Some(Morsel::Chili) => if is_scary { 0 } else { 60 },
            };
            food - 3 * w.steps + if is_hunter { -8 * near } else { 14 * near.min(6) }
        };
        let best = world.squares().enumerate().filter_map(|(i, (pos, _))| ways[i].map(|w| (score(pos, &w), w)));
        let mut input = PlayerInput::default();
        best.max_by_key(|(score, _)| *score).and_then(|(_, w)| w.first).into_iter().for_each(|d| input.held[d as usize] = true);
        input
    }

    /// As a werewolf or as a zombie it has no bombs, and runs after whoever is closest.
    fn prowl(&self, world: &World, me: usize, foes: &[Pos], danger: &Danger, ways: &[Option<Way>]) -> PlayerInput {
        let p = &world.players[me];
        // Zombies want the living.
        let living: Vec<Pos> = (0..world.players.len()).filter(|i| *i != me && world.players[*i].is_human()).map(|i| world.players[i].pos).collect();
        let foes = if p.undead.is_some() { &living[..] } else { foes };
        let gap = |a: Pos| foes.iter().map(|f| f.distance(a)).min().unwrap_or(99);
        let is_safe = |i: usize| danger.0[i].is_none();
        let mut input = PlayerInput::default();
        if gap(p.pos) <= 1 && p.is_werewolf() {
            input.face = Dir::ALL.into_iter().find(|d| foes.contains(&(p.pos + *d)));
            (input.bomb, input.use_held) = (true, true);
            return input;
        }
        let best = world.squares().enumerate().filter_map(|(i, (pos, _))| ways[i].filter(|_| is_safe(i)).map(|w| (4 * gap(pos) + w.steps, w)));
        if let Some(way) = best.min_by_key(|(cost, _)| *cost).and_then(|(_, w)| w.first) {
            input.held[way as usize] = true;
            // Three tiles at once, if somebody is there.
            let ahead = p.pos + way + way + way;
            input.use_item = p.is_werewolf() && p.facing == way && gap(ahead) <= 1 && gap(p.pos) >= 3 && world.square(ahead).is_some() && is_safe(world.tile_number(ahead));
        }
        input
    }

    /// Whether somebody could not get away from a bomb there, who still can now.
    fn is_trap(&self, world: &World, me: usize, from: Pos, foes: &[Pos]) -> bool {
        if self.manner.traps == 0 {
            return false;
        }
        let p = &world.players[me];
        let seen = Manner { overlooks: 0, ..self.manner };
        let bomb = Fuse { pos: from, at: world.now + 3_000, power: p.power };
        let is_out = |foe: Pos, more: &[Fuse]| {
            let danger = Danger::new(world, me, &seen, more);
            let blocked = |pos: Pos| more.iter().any(|f| f.pos == pos);
            let ways = ways_around(world, me, foe, &danger, &blocked);
            (0..ways.len()).any(|i| ways[i].is_some() && danger.0[i].is_none())
        };
        foes.iter().any(|foe| foe.distance(from) <= 4 && *foe != from && !is_out(*foe, &[bomb]) && is_out(*foe, &[]))
    }

    /// Whether there is a place to hide from a bomb that it lays there, as things are now.
    fn can_get_away(&self, world: &World, me: usize, from: Pos) -> bool {
        let p = &world.players[me];
        let ms = match p.item.kind {
            ItemKind::ShortFuse => 1_500,
            ItemKind::RandomFuse => 750,
            ItemKind::Detonator => OWN_BUTTON_MS,
            _ => 3_000,
        };
        let mut more = vec![Fuse { pos: from, at: world.now + ms, power: p.power }];
        if p.item.kind == ItemKind::LineBomb {
            let ahead = std::iter::successors(Some(from + p.facing), |at| Some(*at + p.facing)).take_while(|at| world.bomb_can_enter(*at));
            more.extend(ahead.take((p.max_bombs - 1).max(0) as usize).map(|pos| Fuse { pos, at: world.now + ms, power: p.power }));
        }
        let danger = Danger::new(world, me, &self.manner, &more);
        let is_free = |pos: Pos| !more.iter().any(|f| f.pos == pos);
        let ways = ways(world, me, from, &danger);
        let found = world.squares().enumerate().any(|(i, (pos, _))| danger.0[i].is_none() && is_free(pos) && ways[i].is_some_and(|w| w.steps < 9));
        found
    }

    /// How much it likes an item.
    fn wants(&self, world: &World, me: usize, kind: ItemKind) -> i32 {
        let p = &world.players[me];
        let missing = (p.max_health - p.health) * 100 / p.max_health.max(1);
        let is_empty = !p.item.is_useful();
        match kind {
            ItemKind::None => 0,
            ItemKind::Resurrection => if p.is_boss() { 0 } else { 250 },
            ItemKind::PuzzlePiece => 200,
            ItemKind::Disease => -80,
            ItemKind::Rollerskates => 55,
            ItemKind::Bomb | ItemKind::Power => 50,
            ItemKind::Foot => 25,
            ItemKind::HealthMedicine | ItemKind::DoubleHealthMedicine => 10 + missing,
            ItemKind::Pizza | ItemKind::Banana => 5 + missing / 2,
            ItemKind::Hammer | ItemKind::AutoHammer | ItemKind::RandomFuse => if is_empty { 10 } else { -15 },
            kind if kind.is_relic() => if p.item.kind.is_relic() { 0 } else { 160 },
            // They never put it down.
            _ if p.item.kind.is_relic() => 0,
            _ => if is_empty { 40 } else { 5 },
        }
    }

    /// True if there is nothing else to do for now.
    fn uses_item(&mut self, world: &World, me: usize, foes: &[Pos], danger: &Danger, input: &mut PlayerInput) -> bool {
        let now = world.now;
        let p = &world.players[me];
        let gap = foes.iter().map(|f| f.distance(p.pos)).min().unwrap_or(99);
        let is_loaded = p.item.charges > 0;
        match p.item.kind {
            ItemKind::Detonator => {
                let own: Vec<_> = world.bombs.iter().filter(|b| b.owner == me && b.explodes_at.is_none()).collect();
                let hits = |who: &Pos| own.iter().any(|b| world.blast(b.pos, p.power).iter().any(|(at, _)| at == who));
                let is_old = own.iter().any(|b| now - b.placed_at > 2_500);
                input.use_item = !own.is_empty() && (is_old || foes.iter().any(&hits));
            }
            ItemKind::Flamethrower | ItemKind::Laser if is_loaded => {
                let reach = if p.item.kind == ItemKind::Laser { 8 } else { 4 };
                let hits = |dir: &Dir| {
                    let mut at = p.pos;
                    (0..reach).any(|_| {
                        at = at + *dir;
                        // Whatever is behind something else is safe.
                        let is_hit = foes.contains(&at);
                        if world.square(at).is_none_or(|s| s.tile != Tile::Empty) {
                            at = Pos::new(-99, -99);
                        }
                        is_hit
                    })
                };
                // It can't move for a moment after that.
                let is_free = Dir::ALL.into_iter().all(|d| world.square(p.pos + d).is_none() || danger.is_free(world.tile_number(p.pos + d), now, now + 500));
                if let Some(dir) = Dir::ALL.into_iter().find(hits).filter(|_| is_free) {
                    (input.face, input.use_item) = (Some(dir), p.facing == dir);
                    return true;
                }
            }
            ItemKind::HandCannon | ItemKind::Revolver | ItemKind::Boomerang | ItemKind::BubbleBlaster | ItemKind::MagicWand if now >= p.relic_ready => {
                let hits = |dir: &Dir| {
                    let ahead = std::iter::successors(Some(p.pos + *dir), |at| Some(*at + *dir)).take(if matches!(p.item.kind, ItemKind::Boomerang | ItemKind::BubbleBlaster) { 7 } else { 9 });
                    let mut open = ahead.take_while(|at| world.square(*at).is_some_and(|s| s.tile == Tile::Empty || s.terrain == Terrain::Deep));
                    open.any(|at| foes.contains(&at) || !p.is_boss() && world.things.iter().any(|t| t.pos == at && t.is_waiting_target()))
                };
                if p.item.kind == ItemKind::MagicWand && world.prey_of_wand(me, p.pos, p.facing).is_some() {
                    // It finds the way by itself.
                    input.use_item = true;
                    return true;
                }
                if let Some(dir) = Dir::ALL.into_iter().find(hits) {
                    (input.face, input.use_item) = (Some(dir), p.facing == dir);
                    return true;
                }
            }
            ItemKind::Trident if now >= p.relic_ready => {
                let hits = |dir: &Dir| {
                    let is_open = |at: &Pos| world.square(*at).is_some_and(|s| s.tile == Tile::Empty || s.terrain == Terrain::Deep);
                    let (x, y) = dir.delta();
                    let lane = |side: i32| std::iter::successors(Some(Pos::new(p.pos.x + x + y * side, p.pos.y + y + x * side)), |at| Some(*at + *dir)).take(5).take_while(is_open);
                    (-1..=1).flat_map(lane).filter(|at| foes.contains(at)).count()
                };
                if let Some(dir) = Dir::ALL.into_iter().filter(|d| hits(d) > 0).max_by_key(hits) {
                    (input.face, input.use_item) = (Some(dir), p.facing == dir);
                    return true;
                }
            }
            ItemKind::Grapnel if now >= p.relic_ready => {
                // Only for enemies, and not for those that are here already.
                let hits = |dir: &Dir| {
                    let ahead = std::iter::successors(Some(p.pos + *dir), |at| Some(*at + *dir)).take(crate::HOOK_REACH as usize);
                    let mut open = ahead.take_while(|at| world.square(*at).is_some_and(|s| s.tile == Tile::Empty || s.terrain == Terrain::Deep) && !world.has_thing(*at));
                    open.position(|at| foes.contains(&at)).is_some_and(|k| k > 0)
                };
                if let Some(dir) = Dir::ALL.into_iter().find(hits) {
                    (input.face, input.use_item) = (Some(dir), p.facing == dir);
                    return true;
                }
            }
            ItemKind::RailGun if now >= p.relic_ready => {
                let hits = |dir: &Dir| {
                    let line = std::iter::successors(Some(p.pos + *dir), |at| Some(*at + *dir)).take_while(|at| world.square(*at).is_some_and(|s| s.tile != Tile::Barrier || s.terrain == Terrain::Deep));
                    line.take(12).filter(|at| foes.contains(at)).count()
                };
                if let Some(dir) = Dir::ALL.into_iter().filter(|d| hits(d) > 0).max_by_key(hits) {
                    (input.face, input.use_item) = (Some(dir), p.facing == dir);
                    return true;
                }
            }
            ItemKind::StormHammer if now >= p.relic_ready => input.use_item = gap <= 4,
            ItemKind::Heatseeker if is_loaded => input.use_item = !foes.is_empty(),
            ItemKind::DoubleHealthMedicine if is_loaded => input.use_item = p.health * 10 < p.max_health * 6 || p.is_sick(),
            ItemKind::Banana if is_loaded => input.use_item = p.health * 10 < p.max_health * 7 || gap <= 3 && p.is_boss(),
            ItemKind::Stopwatch if is_loaded => input.use_item = gap <= 4,
            _ => {}
        }
        false
    }
}
