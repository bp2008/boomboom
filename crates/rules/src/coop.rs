//! Levels where the players are on the same side, against others who walk by themselves.
//!
//! Such a level has several stages, one after the other. Every stage has a board with a shape of its own, a place
//! where the players come in, and one that leads on. Once all who are alive stand in that, the next stage begins. In
//! the last one waits a boss, who is one more player at the end of the list, and plays like one. See brain.rs.
//!
//! While anybody is dead, what is in the next blocks brings them back. Never more of that lies on a stage than there
//! are dead. docs/co-op.md explains the rest.

use crate::{
    Captain, Dragon, Hazards,
    Dir, Event, Item, ItemKind, Level, NpcKind, Offset, Player, PlayerInput, Pos, Rng, Sound, Square, TICK_MS, Terrain, ThingKind, Tile, World,
    beast::Beast,
    brain::Brain,
    carnival::{Carnival, Gallery, Party, Show},
    chase::Chase,
    jack::Jack,
    maps::{Goal, Map, Threat},
    overseer::Overseer,
    robots::{Lift, Line},
    harbor::{Flight, Roc, Sky},
    temple::{Angler, Light, Sunken, Turtle, body},
    toys::{Loco, Puzzle, Typing, rails},
    ward::Ward,
    world::Deeds,
};

/// A rectangle of tiles, with both corners.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Area {
    pub from: Pos,
    pub to: Pos,
}

impl Area {
    pub(crate) const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Area { from: Pos::new(x0, y0), to: Pos::new(x1, y1) }
    }
    pub fn has(&self, p: Pos) -> bool {
        (self.from.x..=self.to.x).contains(&p.x) && (self.from.y..=self.to.y).contains(&p.y)
    }
    pub fn tiles(self) -> impl Iterator<Item = Pos> {
        (self.from.x..=self.to.x).flat_map(move |x| (self.from.y..=self.to.y).map(move |y| Pos::new(x, y)))
    }
    /// To its closest tile.
    pub fn distance(&self, p: Pos) -> i32 {
        p.distance(Pos::new(p.x.clamp(self.from.x, self.to.x), p.y.clamp(self.from.y, self.to.y)))
    }
    pub fn middle(&self) -> Pos {
        Pos::new((self.from.x + self.to.x) / 2, (self.from.y + self.to.y) / 2)
    }
}

/// How long an alien takes to climb over the border. Until it is down, nothing can hurt it.
pub const ENTER_MS: i64 = 1_300;
/// They come one after the other.
const APART_MS: i64 = 700;
/// From when all are at the exit until the next stage begins.
pub const LEAVE_MS: i64 = 1_300;
/// So long nothing can hurt somebody who has just come back.
const SAFE_MS: i64 = 2_000;
/// How long somebody has to be dead before what brings them back comes by itself.
const HELP_MS: i64 = 15_000;
/// Nothing else hits a stage before that.
const FIRST_THREAT_MS: i64 = 6_000;
/// How long it takes to load a ballista.
pub const LOADS_MS: i64 = 15_000;
/// And the boss waits so long before it begins.
const ROAR_MS: i64 = 2_600;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Outcome {
    pub is_won: bool,
    pub at: i64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Coop {
    pub(crate) level: Level,
    /// From 0 on.
    pub stage: u8,
    /// When it began.
    pub since: i64,
    /// Since when all are at the exit.
    pub leaving: Option<i64>,
    /// How many groups of aliens have come on this stage.
    pub wave: u32,
    pub(crate) next_wave: i64,
    /// Since when there is a way on.
    pub opened: Option<i64>,
    /// When it is too late.
    pub ends: Option<i64>,
    pub dragon: Option<Dragon>,
    pub captain: Option<Captain>,
    pub beast: Option<Beast>,
    pub chase: Option<Chase>,
    pub(crate) ward: Option<Ward>,
    pub jack: Option<Jack>,
    pub typing: Option<Typing>,
    pub puzzle: Option<Puzzle>,
    pub lift: Option<Lift>,
    pub overseer: Option<Overseer>,
    pub light: Option<Light>,
    pub turtle: Option<Turtle>,
    pub angler: Option<Angler>,
    pub flight: Option<Flight>,
    pub roc: Option<Roc>,
    pub gallery: Option<Gallery>,
    pub party: Option<Party>,
    pub show: Option<Show>,
    pub outcome: Option<Outcome>,
    pub(crate) brain: Option<Brain>,
}

impl Coop {
    pub(crate) fn map(&self) -> &'static Map {
        &self.level.maps()[self.stage as usize]
    }
    /// Where the bridge is, or will be.
    pub fn bridge(&self) -> impl Iterator<Item = Pos> + use<> {
        self.map().all('D')
    }
    /// The middles of the hatches that something comes out of.
    pub fn hatches(&self) -> impl Iterator<Item = Pos> + use<> {
        self.map().all('H')
    }
    pub fn goal(&self) -> Goal {
        self.map().goal
    }
    pub fn threat(&self) -> Threat {
        self.map().threat
    }
    pub fn field(&self) -> Area {
        self.map().field
    }
    pub fn start(&self) -> Area {
        self.map().start
    }
    pub fn exit(&self) -> Option<Area> {
        self.map().exit
    }
    /// Nothing happens to anybody any more.
    fn is_decided(&self) -> bool {
        self.leaving.is_some() || self.outcome.is_some_and(|o| o.is_won)
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        self.since += by;
        self.next_wave += by;
        self.opened.iter_mut().chain(&mut self.ends).for_each(|t| *t += by);
        self.dragon.iter_mut().for_each(|d| d.shift_times(by));
        self.captain.iter_mut().for_each(|c| c.shift_times(by));
        self.beast.iter_mut().for_each(|b| b.shift_times(by));
        self.chase.iter_mut().for_each(|c| c.shift_times(by));
        self.ward.iter_mut().for_each(|w| w.hurt_at += by);
        self.jack.iter_mut().for_each(|j| j.shift_times(by));
        self.typing.iter_mut().for_each(|t| t.typed_at += by);
        self.overseer.iter_mut().for_each(|o| o.shift_times(by));
        self.shift_sunken(by);
        self.shift_sky(by);
        self.shift_carnival(by);
        self.leaving.iter_mut().for_each(|t| *t += by);
        self.outcome.iter_mut().for_each(|o| o.at += by);
        self.brain.iter_mut().for_each(|b| b.shift_times(by));
    }
    /// Whoever is on their way waits as well, while a stopwatch holds them.
    pub(crate) fn hold_foes(&mut self) {
        self.next_wave += TICK_MS;
        self.dragon.iter_mut().for_each(|d| d.shift_times(TICK_MS));
        self.captain.iter_mut().for_each(|c| c.shift_times(TICK_MS));
        self.beast.iter_mut().for_each(|b| b.shift_times(TICK_MS));
        self.chase.iter_mut().for_each(|c| c.shift_times(TICK_MS));
        self.jack.iter_mut().for_each(|j| j.shift_times(TICK_MS));
        self.overseer.iter_mut().for_each(|o| o.shift_times(TICK_MS));
        self.angler.iter_mut().for_each(|a| a.shift_times(TICK_MS));
        self.shift_sky(TICK_MS);
        self.shift_carnival(TICK_MS);
        self.brain.iter_mut().for_each(|b| b.shift_times(TICK_MS));
    }
    /// For players who are played by a brain: what one of them has to do somewhere else.
    pub(crate) fn errand(&self, world: &World, me: usize) -> Option<Pos> {
        // Two of them go for the next key, and the others keep everybody away from them.
        let key = self.next_key().filter(|_| self.opened.is_none());
        let gap = |i: usize, key: Pos| (world.players[i].pos.distance(key), i);
        let is_near = |key: &Pos| (0..world.people()).filter(|i| world.players[*i].is_alive() && gap(*i, *key) < gap(me, *key)).count() < 2;
        key.filter(is_near).or_else(|| world.shift(self, me)).or_else(|| world.sky_errand(self, me)).or_else(|| self.wants_out(world))
    }
    /// For the same: where to go when they are done here.
    pub(crate) fn wants_out(&self, world: &World) -> Option<Pos> {
        let are_all_alive = world.players.iter().all(|p| p.is_alive() || p.is_gone);
        let time = world.now - self.since;
        if self.chase.is_some() {
            return self.exit().map(|e| e.middle());
        }
        if self.level != Level::PlanetCoop {
            // They wait for the dead, but not forever.
            let since = self.opened?.max(self.since + 20_000);
            return self.exit().filter(|_| world.now > since && are_all_alive || world.now > since + 45_000).map(|e| e.middle());
        }
        let is_done = if self.stage == 0 { time > 75_000 && are_all_alive || time > 150_000 } else { are_all_alive || time > 60_000 };
        self.exit().filter(|_| is_done).map(|e| e.middle())
    }
}

/// The board of a stage, column by column.
fn lay_out(map: &Map, rng: &mut Rng) -> Vec<Square> {
    let mut squares = vec![];
    let block_chance = map.blocks + rng.below(11);
    for x in 0..map.size.0 {
        for y in 0..map.size.1 {
            let pos = Pos::new(x, y);
            let mut sq = Square::new(rng.below(3) as u8, rng.below(3) as u8);
            if let Some(sign) = map.sign(pos) {
                let has_block = rng.below(100) < block_chance && map.start.tiles().all(|p| p.distance(pos) > 2);
                (sq.tile, sq.terrain) = drawn(sign, has_block);
                (sq.is_outside, sq.has_relic, sq.belt, sq.has_air) = (sign == ' ', sign == 'C', crate::robots::belt(sign), sign == 'A');
                squares.push(sq);
                continue;
            }
            let is_open = map.start.has(pos) || map.exit.is_some_and(|e| e.has(pos));
            let is_kept_clear = is_open || map.clear.has(pos) || map.boss.is_some_and(|b| b.distance(pos) <= 3);
            if !is_open && !map.field.has(pos) {
                (sq.tile, sq.is_outside) = (Tile::Barrier, true);
            } else if !is_open && x % 2 == 1 && y % 2 == 1 {
                sq.tile = Tile::Barrier;
            } else if rng.below(100) < block_chance && !is_kept_clear {
                sq.tile = Tile::Block;
            }
            squares.push(sq);
        }
    }
    squares
}

/// What a sign of a drawing stands for. See maps.rs.
fn drawn(sign: char, has_block: bool) -> (Tile, Terrain) {
    match sign {
        ' ' | '#' => (Tile::Barrier, Terrain::Land),
        'O' | 'N' | 'M' | 'G' => (Tile::Barrier, Terrain::Rock),
        '~' | 'D' => (Tile::Barrier, Terrain::Deep),
        '=' => (Tile::Empty, Terrain::Bridge),
        'C' => (Tile::Block, Terrain::Land),
        ',' if has_block => (Tile::Block, Terrain::Land),
        _ => (Tile::Empty, Terrain::Land),
    }
}

/// Everybody somewhere else at the entrance, as long as there is room.
fn places(map: &Map, players: usize, rng: &mut Rng) -> Vec<Pos> {
    let is_free = |p: &Pos| !map.art.is_empty() || !map.field.has(*p) || p.x % 2 == 0 || p.y % 2 == 0;
    let all: Vec<Pos> = map.start.tiles().filter(is_free).collect();
    let mut left = vec![];
    (0..players)
        .map(|_| {
            if left.is_empty() {
                left.clone_from(&all);
            }
            left.swap_remove(rng.below(left.len() as u32) as usize)
        })
        .collect()
}

/// The first board of a level, where everybody starts, and how it goes on.
pub(crate) fn begin(level: Level, players: usize, rng: &mut Rng) -> (Vec<Square>, Vec<Pos>, Coop) {
    let map = &level.maps()[0];
    let squares = lay_out(map, rng);
    let spawns = places(map, players, rng);
    let next_wave = first_wave(level, 0, rng);
    (squares, spawns, Coop::new(level, 0, 0, next_wave, players, None))
}

/// How many of them the other side is made for. More than four get in each other's way, so each of those counts for half.
fn strength(people: usize) -> i32 {
    (people.min(4) + people.saturating_sub(4).div_ceil(2)) as i32
}

impl Coop {
    fn new(level: Level, stage: u8, now: i64, next_wave: i64, people: usize, brain: Option<Brain>) -> Self {
        let map = &level.maps()[stage as usize];
        let strength = strength(people);
        let Sunken { light, turtle, angler } = Sunken::new(map, strength, now);
        let Sky { flight, roc } = Sky::new(map, strength, now);
        let Carnival { gallery, party, show } = Carnival::new(map, strength, now);
        let nest = map.all('N').min_by_key(|p| p.x + p.y).zip(map.all('N').max_by_key(|p| p.x + p.y)).map(|(from, to)| Area { from, to });
        Coop {
            level,
            stage,
            since: now,
            leaving: None,
            wave: 0,
            next_wave,
            opened: (map.goal == Goal::Exit).then_some(now),
            // A few people get a little more time.
            ends: map.limit.map(|ms| now + ms + if map.goal == Goal::Targets { 15_000 * (4 - people as i64).max(0) } else { 0 }),
            dragon: (map.goal == Goal::Dragon).then(|| Dragon::new(crate::maps::DRAGON_LIES, strength, now)),
            captain: map.boss.filter(|_| crate::captain::has_captain(map.threat)).map(|at| Captain::new(at, now)),
            beast: map.all('X').next().filter(|_| map.goal == Goal::Beast).map(|at| Beast::new(at, strength, now)),
            chase: (map.threat == Threat::Chase).then(Chase::new),
            ward: nest.or(turtle.as_ref().map(|t| body(t.pos()))).map(|area| Ward::new(area, people as i32)),
            jack: map.all('H').next().map(|at| Jack::new(at, strength, now)),
            typing: None,
            puzzle: None,
            lift: map.exit.filter(|_| map.goal == Goal::Hold).map(Lift::new),
            overseer: map.all('M').min_by_key(|p| p.x + p.y).zip(map.all('M').max_by_key(|p| p.x + p.y)).map(|(from, to)| Overseer::new(Area { from, to }, strength, now)),
            light,
            turtle,
            angler,
            flight,
            roc,
            gallery,
            party,
            show,
            outcome: None,
            brain,
        }
    }
    /// What goes on by itself on this stage.
    pub(crate) fn hazards(&self, people: usize) -> Hazards {
        let map = self.map();
        Hazards {
            since: self.since,
            threat: map.threat,
            next: self.since + if map.goal == Goal::Dragon { FIRST_THREAT_MS / 2 } else { FIRST_THREAT_MS },
            loco: (map.threat == Threat::Train).then(|| Loco::new(rails(&map.all('R').collect::<Vec<_>>()), self.since)),
            line: (map.goal == Goal::Carry).then(|| Line::new(map, people as i32)),
            gust: None,
        }
    }
}

/// So long after the start of a stage the first aliens come.
fn first_wave(level: Level, stage: u8, rng: &mut Rng) -> i64 {
    match stage {
        0 if level != Level::PlanetCoop => 12_000,
        2 if level != Level::PlanetCoop => 9_000,
        0 => 20_000 + i64::from(rng.below(10_001)),
        1 => 7_000,
        _ => i64::MAX / 4,
    }
}

impl World {
    /// Whether two players are on the same side.
    pub(crate) fn are_friends(&self, i: usize, j: usize) -> bool {
        self.level.is_coop() && self.players[i].is_boss() == self.players[j].is_boss()
    }
    /// The people who play, without the boss. It is always the last one of all players.
    pub fn people(&self) -> usize {
        self.players.iter().filter(|p| !p.is_boss()).count()
    }
    pub fn boss(&self) -> Option<&Player> {
        self.players.last().filter(|p| p.is_boss())
    }
    /// Whoever was dead when this stage began. They have been left behind, and nothing is to be seen of them. Nor is there
    /// of those who have left the game.
    pub fn is_left_behind(&self, i: usize) -> bool {
        self.players[i].is_gone || self.coop.as_ref().is_some_and(|c| !self.players[i].is_alive() && self.tally.players[i].died_at.is_some_and(|t| t < c.since))
    }
    fn dead_people(&self) -> usize {
        self.players.iter().filter(|p| !p.is_boss() && !p.is_alive() && !p.is_gone).count()
    }

    /// Whether the next block has to have something in it that brings somebody back.
    pub(crate) fn needs_resurrection(&self) -> bool {
        self.level.is_coop() && self.squares.iter().filter(|s| s.item.kind == ItemKind::Resurrection).count() < self.dead_people()
    }

    /// Nothing can hurt them right now.
    pub(crate) fn is_safe(&self, i: usize) -> bool {
        self.now < self.players[i].safe_until || self.coop.as_ref().is_some_and(Coop::is_decided)
    }

    /// What a player presses. The boss presses its own buttons, and whoever is leaving none at all.
    pub(crate) fn input_of(&mut self, i: usize, inputs: &[PlayerInput]) -> PlayerInput {
        let own = || inputs.get(i).copied().unwrap_or_default();
        let Some(coop) = &mut self.coop else { return own() };
        if coop.leaving.is_some() {
            return PlayerInput::default();
        }
        if !self.players[i].is_boss() {
            return own();
        }
        if self.now < coop.since + ROAR_MS || coop.captain.as_ref().is_some_and(|c| c.swing.is_some()) {
            return PlayerInput::default();
        }
        let Some(mut brain) = coop.brain.take() else { return PlayerInput::default() };
        let input = brain.play(self, i);
        self.coop.iter_mut().for_each(|c| c.brain = Some(brain.clone()));
        input
    }

    /// Brings back whoever has been dead for longest.
    pub(crate) fn resurrect(&mut self) {
        let dead = (0..self.players.len()).filter(|i| !self.players[*i].is_boss() && !self.players[*i].is_alive() && !self.players[*i].is_gone);
        let Some(i) = dead.min_by_key(|i| (self.tally.players[*i].died_at, *i)) else { return };
        let to = self.players[i].spawn;
        let is_free = |(p, s): &(Pos, &Square)| s.tile == Tile::Empty && s.bomb.is_none() && s.fires == 0 && !self.has_npc(*p) && !self.has_thing(*p) && !self.is_lost(*p);
        let place = self.squares().filter(is_free).min_by_key(|(p, _)| p.distance(to)).map_or(to, |(p, _)| p);
        let now = self.now;
        self.players[i].come_back(place, now, now + SAFE_MS);
        self.tally.players[i].died_at = None;
        self.sound(Sound::Resurrected);
    }

    /// Without any blocks left, there would be nothing that could bring anybody back. So it comes by itself after a while.
    fn send_help(&mut self) {
        let now = self.now;
        let has_waited = self.players.iter().zip(&self.tally.players).any(|(p, d)| !p.is_boss() && !p.is_alive() && !p.is_gone && d.died_at.is_some_and(|t| now >= t + HELP_MS));
        if now % 1_000 != 0 || !has_waited || !self.needs_resurrection() || self.squares.iter().any(|s| s.tile != Tile::Empty && s.tile != Tile::Barrier) {
            return;
        }
        let is_free = |(p, s): &(Pos, &Square)| s.tile == Tile::Empty && s.item.kind == ItemKind::None && s.bomb.is_none() && s.fires == 0 && s.belt.is_none() && !self.has_thing(*p) && !self.is_lost(*p) && !self.has_player(*p);
        let free: Vec<Pos> = self.squares().filter(is_free).map(|(p, _)| p).collect();
        if free.is_empty() {
            return;
        }
        let at = free[self.rng.below(free.len() as u32) as usize];
        self.square_mut(at).item = Item::new(ItemKind::Resurrection, now);
        self.tally.appeared[ItemKind::Resurrection as usize] += 1;
        self.sound(Sound::RelicFound);
    }

    /// Everything that only happens on such a level.
    pub(crate) fn update_coop(&mut self) {
        let now = self.now;
        let Some(coop) = &self.coop else { return };
        if coop.outcome.is_some() {
            return;
        }
        if let Some(since) = coop.leaving {
            if now >= since + LEAVE_MS {
                let next = coop.stage + 1;
                self.begin_stage(next);
            }
            return;
        }
        let (exit, next_wave, goal) = (coop.exit(), coop.next_wave, coop.goal());
        let is_time_over = coop.ends.is_some_and(|t| now >= t);
        let is_guarded = goal == Goal::Guard && is_time_over && coop.opened.is_none();
        let is_plundered = coop.ward.as_ref().is_some_and(|w| w.health <= 0) || self.has_come_down();
        let is_late = goal != Goal::Guard && is_time_over;
        let are_targets_hit = goal == Goal::Targets && coop.opened.is_none() && !self.things.iter().any(|t| t.is_waiting_target());
        let is_won = match goal {
            Goal::Boss => self.boss().is_some_and(|b| !b.is_alive()),
            Goal::Dragon => coop.dragon.as_ref().is_some_and(|d| d.health <= 0),
            Goal::Targets => are_targets_hit && exit.is_none(),
            Goal::Beast => coop.beast.as_ref().is_some_and(|b| b.health <= 0),
            Goal::Jack => coop.jack.as_ref().is_some_and(|j| j.health <= 0),
            Goal::Core => coop.overseer.as_ref().is_some_and(|o| o.health <= 0),
            Goal::Abyss => coop.angler.as_ref().is_some_and(|a| a.health <= 0),
            Goal::Roc => coop.roc.as_ref().is_some_and(|r| r.health <= 0),
            Goal::Hats => coop.show.as_ref().is_some_and(|s| s.health <= 0),
            Goal::Exit | Goal::Guard | Goal::Spell | Goal::Find | Goal::Hold | Goal::Carry | Goal::Light | Goal::Escort | Goal::Beacons | Goal::Fly | Goal::Gallery | Goal::Chairs => false,
        };
        if is_won || is_late || is_plundered || self.dead_people() == self.people() {
            self.sound(match goal {
                _ if is_late => Sound::TimeRunsOut,
                Goal::Escort if is_plundered => Sound::TurtleLost,
                Goal::Fly if is_plundered => Sound::ShipLost,
                _ if is_plundered => Sound::NestLost,
                _ if !is_won => Sound::AllDead,
                Goal::Beast => Sound::BeastDies,
                Goal::Jack => Sound::JackDies,
                Goal::Core => Sound::CoreDies,
                Goal::Abyss => Sound::AnglerDies,
                Goal::Roc => Sound::RocDies,
                Goal::Hats => Sound::RingmasterDies,
                Goal::Dragon => Sound::DragonDies,
                Goal::Targets => Sound::TrainBrakes,
                _ => Sound::BossDies,
            });
            self.coop.iter_mut().for_each(|c| c.outcome = Some(Outcome { is_won, at: now }));
            return;
        }
        let is_repaired = self.hazards.line.as_ref().is_some_and(|l| l.missing() == 0);
        let is_done = |c: &Coop| c.lift.as_ref().is_some_and(Lift::is_full) || is_repaired;
        let are_toys_done = self.coop.as_ref().is_some_and(|c| c.opened.is_none() && is_done(c)) || self.coop.as_ref().is_some_and(|c| c.opened.is_none()) && self.are_toys_done();
        let is_led = self.coop.as_ref().is_some_and(|c| c.opened.is_none()) && (self.is_eye_awake() || self.turtle().is_some_and(Turtle::is_there) || self.are_signals_lit() || self.has_arrived() || self.is_carnival_done());
        if are_targets_hit || is_guarded || are_toys_done || is_led {
            self.open_way();
        }
        self.load_ballistas();
        if let Some(exit) = exit.filter(|_| self.coop.as_ref().is_some_and(|c| c.opened.is_some()))
            && self.players.iter().filter(|p| p.is_alive()).all(|p| exit.has(p.pos))
        {
            self.end_stopwatch();
            self.sound(Sound::StageLeft);
            self.coop.iter_mut().for_each(|c| c.leaving = Some(now));
            return;
        }
        if now >= next_wave {
            self.send_wave();
        }
        self.send_help();
        self.update_dragon();
        self.update_captain();
        self.update_beast();
        self.update_chase();
        self.update_typing();
        self.update_jack();
        self.update_lift();
        self.update_overseer();
        self.update_light();
        self.update_turtle();
        self.update_angler();
        self.update_fires();
        self.update_flight();
        self.update_roc();
        self.update_carnival();
    }

    /// The bridges that were not there come down.
    fn open_way(&mut self) {
        let Some(map) = self.coop.as_ref().map(Coop::map) else { return };
        for p in map.all('D') {
            let sq = self.square_mut(p);
            (sq.tile, sq.terrain) = (Tile::Empty, Terrain::Bridge);
        }
        let now = self.now;
        self.coop.iter_mut().for_each(|c| c.opened = Some(now));
        // Whoever has seen one signal does not have to look for the others.
        self.things.iter_mut().filter(|t| t.kind == ThingKind::Fire && t.hit_at.is_none()).for_each(|t| t.hit_at = Some(now));
        self.sound(Sound::WayOpens);
    }

    /// Those that shoot at the dragon can do so again after a while.
    fn load_ballistas(&mut self) {
        let now = self.now;
        if self.coop.as_ref().is_some_and(|c| c.dragon.is_some()) {
            self.things.iter_mut().filter(|t| t.hit_at.is_some_and(|at| now >= at + LOADS_MS)).for_each(|t| t.hit_at = None);
        }
    }

    /// Puts everything on a stage that is more than a tile: the targets, and the relics of the level if this is the
    /// first one.
    pub(crate) fn furnish(&mut self) {
        let Some((map, stage)) = self.coop.as_ref().map(|c| (c.map(), c.stage)) else { return };
        self.prepare_toys(map.goal);
        self.lay_cells();
        self.hang_mirrors();
        self.hang_up();
        for p in map.all('K') {
            self.put_thing(ThingKind::Crystal, p, None);
        }
        for p in map.all('T') {
            self.put_thing(ThingKind::Target, p, None);
        }
        // A second one for many players is in a block far from the first one.
        if stage == 0 && self.relics() > 1 && let Some(first) = map.all('C').next() {
            let far = self.squares().filter(|(_, s)| s.tile == Tile::Block).max_by_key(|(p, _)| p.distance(first)).map(|(p, _)| p);
            far.into_iter().for_each(|p| self.square_mut(p).has_relic = true);
        }
    }

    /// Clears the board and sets up another one. The players keep what they have.
    fn begin_stage(&mut self, stage: u8) {
        let (map, now, people) = (&self.level.maps()[stage as usize], self.now, self.people());
        // Nobody has to look for a relic twice.
        let mut relics = self.loose_relics();
        let hidden = self.squares.iter().filter(|s| s.has_relic).count();
        relics.extend(self.level.relic().into_iter().flat_map(|kind| std::iter::repeat_n(kind, hidden)));
        for bomb in std::mem::take(&mut self.bombs) {
            self.events.push(Event::FuseOut(bomb.id));
        }
        self.rockets.clear();
        self.explosions.clear();
        self.npcs.clear();
        self.things.clear();
        self.sprays.clear();
        self.strikes.clear();
        self.shots.clear();
        self.storms.clear();
        self.slugs.clear();
        self.waves.clear();
        self.hooks.clear();
        self.spells.clear();
        self.players.iter_mut().for_each(|p| (p.carries, p.air) = (false, crate::FULL_AIR));
        self.quake = None;
        (self.width, self.height) = map.size;
        self.squares = lay_out(map, &mut self.rng);
        let places = places(map, people, &mut self.rng);
        for (p, place) in self.players.iter_mut().zip(places) {
            p.move_to(place, now);
        }
        let brain = map.boss.map(|pos| {
            let mut boss = Player::boss(pos, people as i32);
            if crate::captain::has_captain(map.threat) {
                // He has a little more to lose, and more to throw.
                boss.max_health = boss.max_health * 21 / 20;
                (boss.health, boss.max_bombs, boss.speed_ups) = (boss.max_health, boss.max_bombs + 1, boss.speed_ups + 1);
            }
            self.players.push(boss);
            self.tally.players.push(Deeds::default());
            self.sound(Sound::BossRoars);
            Brain::new(u64::from(self.rng.next_u32()))
        });
        if let Some(kind) = self.level.relic().filter(|_| self.boss().is_some())
            && let Some(boss) = self.players.last_mut()
        {
            boss.item = Item::new(kind, now);
        }
        let next_wave = now + first_wave(self.level, stage, &mut self.rng);
        let coop = Coop::new(self.level, stage, now, next_wave, people, brain);
        self.hazards = coop.hazards(people);
        self.coop = Some(coop);
        self.furnish();
        relics.into_iter().for_each(|kind| self.lay_relic(kind, map.start.middle()));
    }

    /// A few aliens come over the border.
    fn send_wave(&mut self) {
        let now = self.now;
        let Some(coop) = &mut self.coop else { return };
        coop.wave += 1;
        let (stage, wave, field) = (coop.stage, coop.wave as i32, coop.field());
        let people = strength(self.players.iter().filter(|p| !p.is_boss()).count());
        let (is_planet, [usual, strong]) = (self.level == Level::PlanetCoop, coop.map().foes);
        let is_fair = self.level == Level::CarnivalCoop;
        let (is_train, flyer) = (self.level == Level::TrainCoop, coop.map().flyer);
        let goal = coop.goal();
        let has_boss = matches!(goal, Goal::Boss | Goal::Dragon | Goal::Beast | Goal::Jack | Goal::Core | Goal::Abyss | Goal::Roc | Goal::Hats);
        // In the cave there is less time, but a few people get a little more of it.
        let is_guard = coop.ward().is_some() || coop.lift.as_ref().is_some_and(|l| !l.is_full());
        coop.next_wave = now + if is_guard { 15_000 } else if stage == 0 { 22_000 } else { 18_000 + 1_500 * i64::from((6 - people).max(0)) } + match goal {
            Goal::Dragon => 1_000,
            // The tyrant hunts with a pack.
            Goal::Beast => -9_000,
            _ if has_boss => 9_000,
            _ => 0,
        };
        if is_train {
            coop.next_wave -= 3_000 + 1_000 * i64::from(stage);
        }
        let (count, most) = match stage {
            _ if goal == Goal::Dragon => (1 + people / 2, 2 + people / 2),
            _ if goal == Goal::Beast => (1 + people, 2 + people),
            _ if has_boss => ((people + 1) / 2, 1 + people / 2),
            // Whoever looks after the turtle can't get far away from it.
            _ if coop.turtle.is_some() => ((people + 1) / 2 + wave / 4, 1 + people),
            _ if is_guard => ((people + 2) / 2 + wave / 2, 3 + people),
            0 => ((people + 1) / 2 + wave / 2, 2 + people),
            _ => ((people + 1) / 2 + wave / 3, 2 + people),
        };
        // Whoever works at a fair is everywhere, and most of them are gone as soon as somebody touches them.
        let (count, most) = if is_fair { (count + 1, most + 1 + people / 2) } else { (count, most) };
        // And a whole gang is after the train, more of them the closer it gets to the end of the line.
        let (count, most) = if is_train { (count + i32::from(people > 2 || wave % 2 == 0), most + 1 + people / 3) } else { (count, most) };
        let count = count.min(most - self.npcs.len() as i32).max(0);
        if count > 0 {
            self.sound(match usual {
                _ if is_planet => Sound::AliensCome,
                NpcKind::Raptor => Sound::RaptorsCall,
                NpcKind::Soldier | NpcKind::Mouse => Sound::ToysCome,
                NpcKind::Sawbot | NpcKind::Drone => Sound::RobotsCome,
                NpcKind::Crab | NpcKind::Jelly => Sound::SeaFolkCome,
                NpcKind::Gremlin | NpcKind::Buzzard => Sound::SkyFolkCome,
                NpcKind::Clown | NpcKind::Hound => Sound::ShowFolkCome,
                _ => Sound::FoesCome,
            });
        }
        for k in 0..count {
            // Stronger ones among them, and further on nothing else.
            let is_strong = match stage {
                _ if !is_planet => k % 2 == 1 || wave % 3 == 0 && k == 0,
                0 => wave >= 4 && k % 4 == 3,
                _ => k % 2 == 1 && wave >= 2 || wave >= 7,
            };
            let Some((pos, facing)) = self.way_in(field, stage) else { return };
            let kind = flyer.filter(|_| (k + wave) % 3 == 2).unwrap_or(if is_strong { strong } else { usual });
            let (kind, grade) = (kind, wave - 1 + if stage == 0 { 0 } else { 1 });
            let grade = if kind == NpcKind::Brute && stage == 0 { grade - 3 } else { grade };
            self.add_enemy(kind, pos, facing, grade, now + APART_MS * i64::from(k));
        }
    }

    /// Where an alien gets onto the field, and which way it comes. Somewhere at the border, not right beside
    /// anybody, but on a long stage not far from them either.
    fn way_in(&mut self, field: Area, stage: u8) -> Option<(Pos, Dir)> {
        let mut doors: Vec<(Pos, Dir)> = vec![];
        if self.level != Level::PlanetCoop {
            return self.way_from_anywhere();
        }
        for x in field.from.x..=field.to.x {
            doors.extend([(Pos::new(x, field.from.y), Dir::Up), (Pos::new(x, field.to.y), Dir::Down)]);
        }
        for y in field.from.y..=field.to.y {
            // In the cave they only come from above and below.
            if stage == 0 {
                doors.extend([(Pos::new(field.from.x, y), Dir::Right), (Pos::new(field.to.x, y), Dir::Left)]);
            }
        }
        // Where there is a way out, nothing comes in.
        doors.retain(|(p, d)| self.square(*p + d.opposite()).is_none_or(|s| s.is_outside));
        let is_taken = |p: Pos| self.npcs.iter().any(|n| n.pos.distance(p) < 2);
        let gap = |p: Pos| self.players.iter().filter(|q| q.is_alive()).map(|q| q.pos.distance(p)).min().unwrap_or(0);
        let good: Vec<_> = doors.iter().copied().filter(|(p, _)| !is_taken(*p) && gap(*p) >= 4 && (stage == 0 || gap(*p) <= 13)).collect();
        let from = if good.is_empty() { doors } else { good };
        let i = self.rng.below(from.len().max(1) as u32) as usize;
        from.get(i).copied()
    }

    /// The same for a stage of any shape: over its edge, or out of whatever is deep.
    fn way_from_anywhere(&mut self) -> Option<(Pos, Dir)> {
        let coop = self.coop.as_ref()?;
        let is_kept_free = |p: Pos| coop.start().has(p) || self.is_lost(p) || coop.exit().is_some_and(|e| e.distance(p) <= 2);
        let is_beyond = |p: Pos| self.square(p).is_none_or(|s| s.is_outside || s.terrain == Terrain::Deep);
        let gap = |p: Pos| self.players.iter().filter(|q| q.is_alive() && !q.is_boss()).map(|q| q.pos.distance(p)).min().unwrap_or(0);
        let mut doors: Vec<(Pos, Dir)> = vec![];
        for (p, s) in self.squares() {
            if s.tile == Tile::Barrier || s.terrain == Terrain::Bridge || is_kept_free(p) || self.has_thing(p) || self.npcs.iter().any(|n| n.pos.distance(p) < 2) {
                continue;
            }
            doors.extend(Dir::ALL.into_iter().filter(|d| is_beyond(p + d.opposite())).map(|d| (p, d)));
        }
        let good: Vec<_> = doors.iter().copied().filter(|(p, _)| (4..=12).contains(&gap(*p))).collect();
        let from = if good.is_empty() { doors } else { good };
        let i = self.rng.below(from.len().max(1) as u32) as usize;
        from.get(i).copied()
    }

    pub(crate) fn write_coop(&self, out: &mut impl FnMut(i64)) {
        let Some(coop) = &self.coop else { return };
        for v in [
            i64::from(coop.stage), coop.since, coop.leaving.unwrap_or(-1), i64::from(coop.wave), coop.next_wave,
            coop.outcome.map_or(-1, |o| o.at * 2 + i64::from(o.is_won)), coop.opened.unwrap_or(-1),
        ] {
            out(v);
        }
        coop.dragon.iter().for_each(|d| d.write_state(out));
        coop.captain.iter().for_each(|c| c.write_state(out));
        coop.beast.iter().for_each(|b| b.write_state(out));
        coop.chase.iter().for_each(|c| c.write_state(out));
        coop.ward.iter().for_each(|w| out(i64::from(w.health)));
        coop.jack.iter().for_each(|j| j.write_state(out));
        coop.typing.iter().for_each(|t| out(t.done as i64 + 100 * t.words[1].len() as i64));
        coop.puzzle.iter().for_each(|p| out(i64::from(p.found)));
        self.write_machines(coop, out);
        self.write_sunken(coop, out);
        self.write_sky(coop, out);
        self.write_carnival(coop, out);
        coop.brain.iter().for_each(|b| b.write_state(out));
    }

    /// The same for what there is in arenas as well.
    pub(crate) fn write_hazards(&self, out: &mut impl FnMut(i64)) {
        if self.coop.is_none() && !self.level.is_arena() {
            return;
        }
        self.hazards.write_state(out);
        self.slugs.iter().for_each(|s| out(s.since));
        self.hooks.iter().for_each(|h| out(h.since));
        self.spells.iter().for_each(|s| out(s.since));
        for p in &self.players {
            [p.safe_until, p.relic_ready, p.lets_go.unwrap_or(-1), p.creamed_until, p.air, p.bubbled_until, p.rabbit_until].into_iter().for_each(&mut *out);
        }
    }
}

/// For tests and tools.
impl World {
    /// Goes on with this stage at once.
    pub fn skip_to_stage(&mut self, stage: u8) {
        self.begin_stage(stage);
    }
}

impl Player {
    /// Its health and what it can do depend on how many it is up against.
    fn boss(spawn: Pos, people: i32) -> Self {
        let mut boss = Player::new(spawn, false);
        boss.max_health = 100 + 48 * people;
        boss.health = boss.max_health;
        boss.power = 4 + people / 6;
        boss.max_bombs = 2 + people / 3;
        boss.speed_ups = 1 + people as u32 / 4;
        boss.kick = 1;
        boss.facing = Dir::Up;
        boss.is_boss = true;
        boss
    }
    /// Somewhere else, as if they had just walked in.
    pub(crate) fn move_to(&mut self, place: Pos, now: i64) {
        (self.pos, self.spawn, self.offset, self.trail) = (place, place, Offset::default(), None);
        (self.tapped, self.fell, self.slipping, self.iced, self.dash) = (None, None, None, false, None);
        (self.frozen_until, self.next_move) = (now, now);
        self.drop_wishes();
    }
    fn come_back(&mut self, place: Pos, now: i64, safe_until: i64) {
        let spawn = self.spawn;
        self.move_to(place, now);
        (self.spawn, self.health, self.safe_until) = (spawn, self.first_health, safe_until);
        (self.sick_since, self.alien, self.air) = (None, None, crate::FULL_AIR);
        self.facing = Dir::Down;
    }
}

