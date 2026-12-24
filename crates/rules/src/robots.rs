//! What there is in the robot factory: conveyor belts, rams that come out of the walls, a lift that has to be charged,
//! power cells that somebody has to carry to where they belong, and gates made of light.

use crate::{Area, Coop, Dir, Event, Item, ItemKind, Npc, Offset, Pos, Rng, Sound, StrikeKind, TICK_MS, Tile, World, maps::{Goal, Map, Threat}, smooth::speed};

/// How long a belt takes to carry something from one tile to the next.
pub const BELT_MS: i64 = 380;
/// How far the rams get, and how many tiles wide they are to each side of their middle.
const RAM_REACH: i32 = 8;
const RAM_SIDE: i32 = 1;

/// A platform that takes everybody up once it is charged, which it only is while somebody stands on it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Lift {
    pub area: Area,
    charge: i64,
    /// How many people stand on it, and whether one of the others does as well. Then nothing happens.
    pub crew: i32,
    pub is_blocked: bool,
}

/// How much it needs, and how much of that it gets in a step from one person out of one.
const FULL: i64 = 40_000 * 60;
const GAIN: i64 = TICK_MS * 60;

impl Lift {
    pub(crate) fn new(area: Area) -> Self {
        Lift { area, charge: 0, crew: 0, is_blocked: false }
    }
    /// From 0 to 1.
    pub fn charged(&self) -> f32 {
        self.charge as f32 / FULL as f32
    }
    pub fn is_full(&self) -> bool {
        self.charge >= FULL
    }
}

/// Where cells are missing, and light that burns whoever walks through it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    /// With the time when each of them got its cell.
    pub sockets: Vec<(Pos, Option<i64>)>,
    pub gates: Vec<Area>,
}

/// So long nobody can take a cell again that somebody has just put down.
const HANDS_OFF_MS: i64 = 900;
/// Half of the gates burn while the others don't. For a moment none of them does.
pub const GATE_MS: i64 = 2_300;
const GATE_BURNS_MS: i64 = 1_900;
/// How long before that one can see it coming.
pub const GATE_WARNS_MS: i64 = 500;
const SCORCH: i32 = 14;
const SCORCHES_MS: i64 = 350;

impl Line {
    fn new(map: &Map, people: i32) -> Self {
        let mut sockets: Vec<Pos> = map.all('U').collect();
        // Those in the middle first.
        sockets.sort_by_key(|p| ((2 * p.y - map.size.1 + 1).abs(), p.y));
        sockets.truncate((2 + people).clamp(4, 6) as usize);
        let is_light = |p: Pos| map.sign(p) == Some('L');
        let gates = map.all('L').filter(|p| !is_light(*p + Dir::Down)).map(|from| {
            let to = std::iter::successors(Some(from), |p| Some(*p + Dir::Up)).take_while(|p| is_light(*p)).last().unwrap_or(from);
            Area { from, to }
        });
        Line { sockets: sockets.into_iter().map(|p| (p, None)).collect(), gates: gates.collect() }
    }
    pub fn missing(&self) -> usize {
        self.sockets.iter().filter(|(_, since)| since.is_none()).count()
    }
    /// How long ago this gate has begun to burn, in the current turn. Negative if it still will.
    fn turn(&self, gate: usize, time: i64) -> i64 {
        let turn = (time + if gate % 2 == 0 { GATE_MS } else { 0 }).rem_euclid(2 * GATE_MS);
        if turn < GATE_BURNS_MS { turn } else { turn - 2 * GATE_MS }
    }
    pub fn burns(&self, gate: usize, time: i64) -> bool {
        self.turn(gate, time) >= 0
    }
    /// How long until it burns.
    pub fn burns_in(&self, gate: usize, time: i64) -> i64 {
        (-self.turn(gate, time)).max(0)
    }
}

impl Coop {
    /// The tiles in front of every ram, and which way it comes.
    pub fn rams(&self) -> impl Iterator<Item = (Area, Dir)> + '_ {
        let right = self.map().size.0 - 1;
        self.map().all('P').map(move |p| {
            let (from, to, way) = if p.x * 2 < right { (0, RAM_REACH - 1, Dir::Right) } else { (right + 1 - RAM_REACH, right, Dir::Left) };
            (Area::new(from, p.y - RAM_SIDE, to, p.y + RAM_SIDE), way)
        })
    }
    /// How this stage is furnished.
    pub(crate) fn machines(map: &Map, people: i32) -> (Option<Lift>, Option<Line>) {
        let lift = map.exit.filter(|_| map.goal == Goal::Hold).map(Lift::new);
        (lift, (map.goal == Goal::Carry).then(|| Line::new(map, people)))
    }
}

/// The belt that a sign of a drawing stands for.
pub(crate) fn belt(sign: char) -> Option<Dir> {
    Some(match sign {
        '^' => Dir::Up,
        'V' => Dir::Down,
        '<' => Dir::Left,
        '>' => Dir::Right,
        _ => return None,
    })
}

impl World {
    /// Which way a belt there runs at the moment, if there is one.
    pub fn belt(&self, p: Pos) -> Option<Dir> {
        // On a carousel they only run while there is music.
        let dir = self.square(p)?.belt.filter(|_| !self.has_shut_down())?;
        let is_turned = self.coop.as_ref().and_then(|c| c.overseer.as_ref()).is_some_and(|o| o.has_turned_belts());
        Some(if is_turned { dir.opposite() } else { dir })
    }

    /// Whatever carries things along there, and how long it takes for a tile.
    fn stream(&self, p: Pos) -> Option<(Dir, i64)> {
        self.belt(p).map(|d| (d, BELT_MS)).or_else(|| self.current(p).map(|d| (d, crate::CURRENT_MS))).or_else(|| self.blown(p).map(|d| (d, crate::GUST_MS)))
    }

    /// Belts carry the bombs that lie on them, one tile after the other.
    pub(crate) fn run_belts(&mut self) {
        let has_current = self.angler().is_some_and(|a| a.hunt == crate::Hunt::Sucks);
        if !has_current && self.gust().is_none() && !self.squares.iter().any(|s| s.belt.is_some()) {
            return;
        }
        let mut i = 0;
        while i < self.bombs.len() {
            let b = &self.bombs[i];
            let (id, pos, is_ready) = (b.id, b.pos, b.kicked.is_none() && b.offset == Offset::default() && !b.digs && b.next_kick_move <= self.now);
            i += 1;
            let Some((dir, pace)) = self.stream(pos).filter(|_| is_ready) else { continue };
            if self.swallows(pos + dir) {
                i -= 1;
                self.bombs.remove(i);
                self.square_mut(pos).bomb = None;
                self.release_bomb(id, pos);
                self.events.push(Event::FuseOut(id));
                self.swallow();
            } else if self.bomb_can_enter(pos + dir) {
                self.carry_bomb(i - 1, dir, pace);
            }
        }
    }

    /// And whoever stands on them.
    pub(crate) fn drift(&mut self, i: usize) {
        let p = &self.players[i];
        let Some((dir, pace)) = self.stream(p.pos).filter(|_| p.is_alive() && p.dash.is_none()) else { return };
        if self.smooth {
            self.drift_smoothly(i, dir, speed(pace));
        } else if self.now % pace == 0 && self.is_walkable(p.pos + dir) {
            self.players[i].pos = p.pos + dir;
        }
    }

    // --- The lift --------------------------------------------------------------------------------

    pub(crate) fn update_lift(&mut self) {
        let now = self.now;
        let Some(area) = self.coop.as_ref().and_then(|c| c.lift.as_ref()).filter(|l| !l.is_full()).map(|l| l.area) else { return };
        let alive: Vec<Pos> = self.players.iter().filter(|p| p.is_alive()).map(|p| p.pos).collect();
        let crew = alive.iter().filter(|p| area.has(**p)).count() as i64;
        let is_blocked = self.npcs.iter().any(|n| area.has(n.pos) && !n.is_entering(now) && !n.is_iced(now) && !n.kind.flies());
        let Some(lift) = self.coop.as_mut().and_then(|c| c.lift.as_mut()) else { return };
        let before = lift.charge * 4 / FULL;
        (lift.crew, lift.is_blocked) = (crew as i32, is_blocked);
        if crew == 0 {
            lift.charge = (lift.charge - GAIN / 4).max(0);
        } else if !is_blocked {
            // Alone it takes longer, but not as long as one would think.
            let all = alive.len() as i64;
            lift.charge = (lift.charge + GAIN * (all + 2 * crew) / (3 * all)).min(FULL);
        }
        if lift.charge * 4 / FULL > before {
            self.sound(Sound::LiftCharges);
        }
    }

    // --- Cells -----------------------------------------------------------------------------------

    /// As many cells as there are sockets, wherever the drawing has room for them.
    pub(crate) fn lay_cells(&mut self) {
        let Some((count, mut places)) = self.coop.as_ref().and_then(|c| Some((c.line.as_ref()?.sockets.len(), c.map().all('Q').collect::<Vec<_>>()))) else { return };
        for _ in 0..count {
            if places.is_empty() {
                return;
            }
            let at = places.swap_remove(self.rng.below(places.len() as u32) as usize);
            self.square_mut(at).item = Item::new(ItemKind::PowerCell, self.now);
        }
    }

    pub(crate) fn can_take_cell(&self, i: usize, cell: &Item) -> bool {
        let p = &self.players[i];
        !p.carries && !p.is_boss() && self.now >= cell.since + HANDS_OFF_MS
    }

    /// Whoever has their hands full puts it down before they do anything else. False if they have not.
    pub(crate) fn put_down(&mut self, i: usize) -> bool {
        if !std::mem::take(&mut self.players[i].carries) {
            return false;
        }
        self.lay_relic(ItemKind::PowerCell, self.players[i].pos);
        self.sound(Sound::CellDropped);
        true
    }

    pub(crate) fn update_line(&mut self) {
        let now = self.now;
        let Some(coop) = &self.coop else { return };
        let Some(line) = &coop.line else { return };
        let time = now - coop.since;
        let mut hot: Vec<Area> = vec![];
        for (k, gate) in line.gates.iter().enumerate() {
            if line.burns(k, time) && line.turn(k, time) % SCORCHES_MS == 0 {
                hot.push(*gate);
            }
        }
        let is_new = (0..line.gates.len()).any(|k| line.turn(k, time) == 0);
        let put_in: Vec<(usize, usize)> = (line.sockets.iter().enumerate())
            .filter(|(_, (_, since))| since.is_none())
            .filter_map(|(k, (at, _))| Some((k, self.players.iter().position(|p| p.carries && p.is_alive() && p.pos == *at)?)))
            .collect();
        for (socket, who) in put_in {
            self.players[who].carries = false;
            self.coop.iter_mut().filter_map(|c| c.line.as_mut()).for_each(|l| l.sockets[socket].1 = Some(now));
            self.sound(Sound::CellPlaced);
        }
        if is_new {
            self.sound(Sound::GateBurns);
        }
        for gate in hot {
            for i in 0..self.players.len() {
                if self.players[i].is_alive() && gate.has(self.players[i].pos) {
                    self.harm(i, SCORCH);
                }
            }
            gate.tiles().for_each(|p| self.set_off(self.square(p).and_then(|s| s.bomb)));
        }
    }

    /// For those who are played by a brain: where the lift or a cell needs them.
    pub(crate) fn shift(&self, coop: &Coop, me: usize) -> Option<Pos> {
        let here = self.players[me].pos;
        if let Some(lift) = coop.lift.as_ref().filter(|l| !l.is_full()) {
            // First they look for what they can use.
            let is_time = self.now > coop.since + 14_000;
            return is_time.then(|| lift.area.tiles().nth(me * 7 % 25)).flatten();
        }
        let line = coop.line.as_ref()?;
        if self.players[me].carries {
            return line.sockets.iter().filter(|(_, since)| since.is_none()).map(|(p, _)| *p).min_by_key(|p| p.distance(here));
        }
        let mut cells: Vec<Pos> = self.squares().filter(|(_, s)| s.item.kind == ItemKind::PowerCell).map(|(p, _)| p).collect();
        cells.sort_by_key(|p| p.distance(here));
        // Everybody goes for the one that nobody else is closer to.
        let gap = |i: usize, cell: Pos| (self.players[i].pos.distance(cell), i);
        let is_free = |i: &usize| *i != me && self.players[*i].is_alive() && !self.players[*i].carries;
        cells.into_iter().find(|cell| !(0..self.people()).filter(is_free).any(|i| gap(i, *cell) < gap(me, *cell)))
    }

    /// When the gates will burn, for the same.
    pub(crate) fn gates_ahead(&self, mut tell: impl FnMut(Pos, i64, i64)) {
        let Some((line, since)) = self.coop.as_ref().and_then(|c| Some((c.line.as_ref()?, c.since))) else { return };
        for (k, gate) in line.gates.iter().enumerate() {
            let turn = line.turn(k, self.now - since);
            let from = self.now - turn.min(0);
            let to = self.now - turn + GATE_BURNS_MS;
            // Nobody has to think further ahead than it takes to get through.
            if from < self.now + 1_200 {
                gate.tiles().for_each(|p| tell(p, from, to));
            }
        }
    }

    // --- Those who work there ----------------------------------------------------------------------

    /// Straight on until something is in its way, and then to one side. It does not care for anybody, but its saws are
    /// sharp.
    pub(crate) fn update_sawbot(&mut self, n: &mut Npc) {
        const CUTS_MS: i64 = 450;
        let (now, facing, id) = (self.now, n.facing, n.id);
        let chance = Rng::new(u64::from(id) * 7_919 + (now / 500) as u64).below(6);
        let in_the_way = self.stroll(n, |world, here| {
            let is_open = |d: &Dir| world.is_walkable(here + *d);
            let mut sides: Vec<Dir> = Dir::ALL.into_iter().filter(|d| d.is_vertical() != facing.is_vertical()).collect();
            sides.rotate_left(chance as usize % 2);
            let onward = Some(facing).filter(|d| is_open(d) && chance != 0);
            onward.or_else(|| sides.into_iter().find(is_open)).or(Some(facing).filter(is_open)).or(Some(facing.opposite()))
        });
        if n.facing != facing {
            self.sound(Sound::SawTurns);
        }
        if now < n.last + CUTS_MS {
            return;
        }
        if let Some(way) = in_the_way {
            (n.last, n.attacks) = (now, n.attacks + 1);
            return self.break_through(n.pos + way);
        }
        let here = crate::smooth::spot(n.pos, n.offset);
        let is_hit = |p: &crate::Player| p.is_alive() && crate::smooth::close(here, crate::smooth::spot(p.pos, p.offset));
        let hit: Vec<usize> = (0..self.players.len()).filter(|i| is_hit(&self.players[*i])).collect();
        if !hit.is_empty() {
            (n.last, n.attacks) = (now, n.attacks + 1);
            self.sound(Sound::SawCuts);
            hit.into_iter().for_each(|i| self.strike(i, 9 + (n.grade / 2).clamp(0, 5), n.facing));
        }
    }

    /// The next ram comes out, and it is one with somebody in front of it now and then.
    pub(crate) fn push_ram(&mut self, who: Pos) -> i64 {
        let Some(rams) = self.coop.as_ref().filter(|c| c.threat() == Threat::Rams).map(|c| c.rams().collect::<Vec<_>>()) else { return 0 };
        let is_busy = |area: &Area| self.strikes.iter().any(|s| s.area == *area);
        let mut ready: Vec<(Area, Dir)> = rams.into_iter().filter(|(area, _)| !is_busy(area)).collect();
        ready.sort_by_key(|(area, _)| area.distance(who));
        let choice = if self.rng.below(2) == 0 { 0 } else { self.rng.below(ready.len().max(1) as u32) as usize };
        if let Some((area, way)) = ready.get(choice).copied() {
            self.announce(StrikeKind::Ram, area, way);
        }
        3_300
    }

    pub(crate) fn write_machines(&self, coop: &Coop, out: &mut impl FnMut(i64)) {
        coop.lift.iter().for_each(|l| out(l.charge));
        coop.line.iter().flat_map(|l| &l.sockets).for_each(|(_, since)| out(since.unwrap_or(-1)));
        coop.overseer.iter().for_each(|o| o.write_state(out));
        if coop.line.is_some() {
            self.players.iter().for_each(|p| out(i64::from(p.carries)));
        }
        self.slugs.iter().for_each(|s| out(s.since));
    }
}

/// What the rail gun has left behind in the air.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Slug {
    pub from: Pos,
    pub to: Pos,
    pub dir: Dir,
    pub since: i64,
}

/// So long it can be seen, how hard it hits, and how many blocks it goes through.
pub const SLUG_LASTS_MS: i64 = 520;
const PIERCES: i32 = 22;
const BLOCKS: usize = 3;

impl World {
    /// Goes through everything up to the next wall.
    pub(crate) fn fire_slug(&mut self, i: usize, from: Pos, dir: Dir) {
        let (now, mut at, mut blocks) = (self.now, from, 0);
        let mut line: Vec<Pos> = vec![];
        while let Some(sq) = self.square(at + dir).filter(|s| !s.is_outside && (s.tile != Tile::Barrier || s.terrain == crate::Terrain::Deep)) {
            let is_block = matches!(sq.tile, Tile::Block | Tile::Hammered);
            if is_block && blocks == BLOCKS {
                break;
            }
            at = at + dir;
            line.push(at);
            if is_block {
                blocks += 1;
                self.open_block(at);
            }
        }
        for j in 0..self.players.len() {
            if j != i && self.players[j].is_alive() && !self.are_friends(i, j) && line.contains(&self.players[j].pos) {
                self.harm_from(j, PIERCES, Some(dir));
            }
        }
        self.hurt_others(|p, _| line.contains(&p), PIERCES);
        self.slugs.push(Slug { from, to: at, dir, since: now });
    }
}
