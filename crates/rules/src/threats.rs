//! Hits that are announced beforehand, and come from outside of the board: cannonballs, tentacles, falling rocks, the
//! breath of the dragon, and what is low above the tracks of a train. Everybody sees where it will be, and has time to
//! get away.

use crate::{Area, Coop, Dir, ExplosionKind, NpcKind, Pos, Shape, Sound, TICK_MS, ThingKind, Tile, World, maps::Threat};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum StrikeKind {
    Cannonball,
    Tentacle,
    Stalactite,
    Breath,
    Gantry,
    /// Out of a volcano, and leaves flames.
    LavaBomb,
    /// Of the beast. See beast.rs.
    Bite,
    Charge,
    /// Of the cat behind the desk.
    Paw,
    /// Those of the jack-in-the-box: it comes out, or only sounds like it, its glove, and what it throws.
    Pop,
    Rattle,
    Punch,
    ToyBall,
    /// Out of the wall of the factory. See robots.rs.
    Ram,
    /// Of the machine that runs it: along its belts, which leaves flames, and with an arm.
    Slag,
    Weld,
    /// Of what lives below the temple: right through the board, a bite at its edge, and when it falls onto it.
    Rush,
    Gulp,
    Flop,
    /// Of the storm and the bird that brings it: along a lane, lightning, and when it falls out of the sky.
    Dive,
    Bolt,
    Tumble,
    /// At the circus: a burning hoop that rolls across the ring, cards that are thrown, and a juggling ball that
    /// is a bomb.
    Hoop,
    Cards,
    Juggled,
    /// Of the dragon, besides its breath: its claw, its tail, and the wind of its wings. See dragon.rs.
    Claw,
    Tail,
    Gust,
    /// Of raiders beside the train. See captain.rs.
    Volley,
    Dynamite,
}

impl StrikeKind {
    /// How long before that people can see it.
    pub const fn warns(self) -> i64 {
        match self {
            StrikeKind::Cannonball => 1_500,
            StrikeKind::Tentacle => 1_700,
            StrikeKind::Stalactite => 1_400,
            StrikeKind::Breath => 1_550,
            StrikeKind::Gantry => 2_800,
            StrikeKind::LavaBomb => 1_800,
            StrikeKind::Bite => 750,
            StrikeKind::Charge => 1_150,
            StrikeKind::Paw => 1_600,
            StrikeKind::Pop | StrikeKind::Rattle => 1_700,
            StrikeKind::Punch => 1_000,
            StrikeKind::ToyBall => 1_350,
            StrikeKind::Ram => 1_600,
            StrikeKind::Slag => 1_300,
            StrikeKind::Weld => 1_250,
            StrikeKind::Rush => 1_500,
            StrikeKind::Gulp => 2_600,
            StrikeKind::Flop => 1_300,
            StrikeKind::Dive => 1_500,
            StrikeKind::Bolt => 1_700,
            StrikeKind::Tumble => 1_400,
            StrikeKind::Hoop => 1_300,
            StrikeKind::Cards => 1_000,
            StrikeKind::Juggled => 1_600,
            StrikeKind::Claw => 950,
            StrikeKind::Tail => 1_250,
            StrikeKind::Gust => 700,
            StrikeKind::Volley => 1_300,
            StrikeKind::Dynamite => 1_500,
        }
    }
    /// How long it takes from one tile to the next, if it does not hit all of them at once.
    pub const fn pace(self) -> i64 {
        match self {
            StrikeKind::Breath => 45,
            StrikeKind::Gantry => 40,
            StrikeKind::Charge => 85,
            StrikeKind::Punch => 32,
            StrikeKind::Ram => 40,
            StrikeKind::Slag => 120,
            StrikeKind::Rush | StrikeKind::Dive => 45,
            StrikeKind::Hoop => 105,
            StrikeKind::Cards => 40,
            StrikeKind::Tail => 60,
            StrikeKind::Volley => 24,
            _ => 0,
        }
    }
    const fn damage(self) -> i32 {
        match self {
            StrikeKind::Cannonball | StrikeKind::Breath | StrikeKind::LavaBomb | StrikeKind::Rattle | StrikeKind::Slag | StrikeKind::Juggled | StrikeKind::Gust | StrikeKind::Dynamite => 0, // which is up to the flames
            StrikeKind::Tentacle => 24,
            StrikeKind::Stalactite => 26,
            StrikeKind::Gantry | StrikeKind::Bite => 30,
            StrikeKind::Charge => 38,
            StrikeKind::Paw | StrikeKind::Pop => 28,
            StrikeKind::Punch => 26,
            StrikeKind::ToyBall => 20,
            StrikeKind::Ram => 36,
            StrikeKind::Weld => 22,
            StrikeKind::Rush => 30,
            StrikeKind::Gulp => 36,
            StrikeKind::Flop | StrikeKind::Tumble => 18,
            StrikeKind::Dive => 30,
            StrikeKind::Bolt => 26,
            StrikeKind::Hoop => 22,
            StrikeKind::Cards | StrikeKind::Volley => 18,
            StrikeKind::Claw => 30,
            StrikeKind::Tail => 24,
        }
    }
}

/// How many rows from the top the cat gets to.
const PAWS: i32 = 8;
/// So long one can still see what has hit.
pub const STRIKE_LASTS_MS: i64 = 900;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Strike {
    pub id: u32,
    pub kind: StrikeKind,
    pub area: Area,
    /// Which way it goes.
    pub way: Dir,
    pub since: i64,
    /// When it gets to the first tiles.
    pub at: i64,
}

impl Strike {
    /// When it gets to a tile of its area.
    pub fn hits_at(&self, p: Pos) -> i64 {
        let from = match self.way {
            Dir::Up => p.y - self.area.from.y,
            Dir::Down => self.area.to.y - p.y,
            Dir::Left => self.area.to.x - p.x,
            Dir::Right => p.x - self.area.from.x,
        };
        self.at + i64::from(from) * self.kind.pace()
    }
    /// When it has got to all of them.
    pub fn ends(&self) -> i64 {
        self.hits_at(self.area.from).max(self.hits_at(self.area.to))
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        self.since += by;
        self.at += by;
    }
}

impl World {
    /// The tiles that it will get to. Fire does not get past anything that stands there, so one can hide behind that.
    pub fn tiles_of(&self, strike: &Strike) -> Vec<Pos> {
        let is_board = |p: &Pos| self.square(*p).is_some_and(|s| !s.is_outside && s.terrain != Terrain::Deep);
        let is_open = |p: &Pos| self.square(*p).is_some_and(|s| match strike.kind {
            StrikeKind::Volley => s.tile == Tile::Empty || s.terrain == Terrain::Deep || s.is_outside,
            _ => s.tile != Tile::Barrier || s.terrain == Terrain::Deep,
        });
        if !matches!(strike.kind, StrikeKind::Breath | StrikeKind::Volley) {
            return strike.area.tiles().filter(is_board).collect();
        }
        // Side by side, each as far as it gets.
        let area = strike.area;
        let first: Vec<Pos> = area.tiles().filter(|p| !area.has(*p + strike.way.opposite())).collect();
        let lane = |p: Pos| std::iter::successors(Some(p), |at| Some(*at + strike.way)).take_while(|at| area.has(*at)).take_while(is_open).filter(is_board);
        first.into_iter().flat_map(lane).collect()
    }

    /// One of several, which come one after the other.
    pub(crate) fn announce_later(&mut self, kind: StrikeKind, area: Area, way: Dir, by: i64) {
        self.announce(kind, area, way);
        self.strikes.last_mut().expect("just announced").at += by;
    }

    pub(crate) fn announce(&mut self, kind: StrikeKind, area: Area, way: Dir) {
        self.next_npc_id += 1;
        let (id, since) = (self.next_npc_id, self.now);
        self.strikes.push(Strike { id, kind, area, way, since, at: since + kind.warns() });
        self.sound(match kind {
            StrikeKind::Cannonball => Sound::CannonFires,
            StrikeKind::Tentacle => Sound::TentacleRises,
            StrikeKind::Stalactite => Sound::RockCracks,
            StrikeKind::Breath => Sound::DragonBreathesIn,
            StrikeKind::Gantry => Sound::TrainWhistles,
            StrikeKind::LavaBomb => Sound::LavaBombFalls,
            StrikeKind::Bite => Sound::BeastSnarls,
            StrikeKind::Charge => Sound::RexRoars,
            StrikeKind::Paw => Sound::CatGrowls,
            StrikeKind::Pop | StrikeKind::Rattle => Sound::JackRattles,
            StrikeKind::Punch => Sound::JackAims,
            StrikeKind::ToyBall => Sound::BallFlies,
            StrikeKind::Ram => Sound::RamHisses,
            StrikeKind::Slag => Sound::SlagBoils,
            StrikeKind::Weld => Sound::WeldAims,
            StrikeKind::Rush => Sound::AnglerGrowls,
            StrikeKind::Gulp => Sound::AnglerSucks,
            StrikeKind::Flop => Sound::AnglerDazzled,
            StrikeKind::Dive => Sound::RocScreams,
            StrikeKind::Bolt => Sound::BoltCrackles,
            StrikeKind::Tumble => Sound::RocFalls,
            StrikeKind::Hoop => Sound::HoopLit,
            StrikeKind::Cards => Sound::CardsFan,
            StrikeKind::Juggled => Sound::BallsJuggled,
            StrikeKind::Claw => Sound::ClawLifted,
            StrikeKind::Tail => Sound::TailSwings,
            StrikeKind::Gust => Sound::WingsSpread,
            StrikeKind::Volley => Sound::GatlingWinds,
            StrikeKind::Dynamite => Sound::DynamiteLit,
        });
    }

    pub(crate) fn update_strikes(&mut self) {
        let now = self.now;
        let list = std::mem::take(&mut self.strikes);
        for strike in &list {
            if now < strike.at || now > strike.ends() + TICK_MS {
                continue;
            }
            if now == strike.at {
                self.sound(match strike.kind {
                    StrikeKind::Cannonball => Sound::Bomb,
                    StrikeKind::Tentacle => Sound::TentacleSlams,
                    StrikeKind::Stalactite => Sound::RockFalls,
                    StrikeKind::Breath => Sound::DragonBreathes,
                    StrikeKind::Gantry => Sound::GantryPasses,
                    StrikeKind::LavaBomb => Sound::LavaBombLands,
                    StrikeKind::Bite => Sound::RexBites,
                    StrikeKind::Charge => Sound::BeastRuns,
                    StrikeKind::Paw => Sound::CatSlams,
                    StrikeKind::Pop => Sound::JackPops,
                    StrikeKind::Punch => Sound::JackPunches,
                    StrikeKind::ToyBall | StrikeKind::Rattle => Sound::BallLands,
                    StrikeKind::Ram => Sound::RamSlams,
                    StrikeKind::Slag => Sound::SlagFlows,
                    StrikeKind::Weld => Sound::WeldSparks,
                    StrikeKind::Rush => Sound::AnglerRushes,
                    StrikeKind::Gulp => Sound::AnglerSnaps,
                    StrikeKind::Flop => Sound::AnglerFalls,
                    StrikeKind::Dive => Sound::RocDives,
                    StrikeKind::Bolt => Sound::BoltStrikes,
                    StrikeKind::Tumble => Sound::RocLands,
                    StrikeKind::Hoop => Sound::HoopRolls,
                    StrikeKind::Cards => Sound::CardsFly,
                    StrikeKind::Juggled | StrikeKind::Dynamite => Sound::Bomb,
                    StrikeKind::Claw => Sound::ClawSlams,
                    StrikeKind::Tail => Sound::TailSweeps,
                    StrikeKind::Gust => Sound::WingsBeat,
                    StrikeKind::Volley => Sound::GatlingFires,
                });
            }
            if now == strike.at && strike.kind == StrikeKind::Claw {
                self.rest_claw(strike.area);
            }
            for p in self.tiles_of(strike) {
                if strike.hits_at(p) == now {
                    self.land_strike(strike, p);
                }
            }
        }
        self.strikes = list.into_iter().filter(|s| now < s.ends() + STRIKE_LASTS_MS).collect();
    }

    fn land_strike(&mut self, strike: &Strike, p: Pos) {
        match strike.kind {
            StrikeKind::Cannonball | StrikeKind::LavaBomb | StrikeKind::Juggled | StrikeKind::Dynamite => return self.explode(p, 3, ExplosionKind::Normal),
            StrikeKind::Bite => self.smash(p),
            StrikeKind::Charge => self.crush(p),
            StrikeKind::Slag => {
                let shape = if strike.way.is_vertical() { Shape::Vertical } else { Shape::Horizontal };
                return self.set_fire(p, 6, shape, ExplosionKind::Flamethrower, Some(strike.way));
            }
            StrikeKind::Breath => {
                let shape = if strike.way.is_vertical() { Shape::Vertical } else { Shape::Horizontal };
                return self.set_fire(p, 6, shape, ExplosionKind::Flamethrower, Some(strike.way));
            }
            StrikeKind::Claw => self.flatten(p),
            StrikeKind::Tail => {
                if self.square(p).is_some_and(|s| matches!(s.tile, Tile::Block | Tile::Hammered)) {
                    self.crush_block(p);
                }
                self.blow_away(p, self.dragon().map_or(strike.way, |d| d.side(p)));
            }
            StrikeKind::Gust => return self.blow_away(p, strike.way),
            StrikeKind::Volley => {}
            // Nothing is left of what was in the block.
            StrikeKind::Tentacle => {
                if self.square(p).is_some_and(|s| matches!(s.tile, Tile::Block | Tile::Hammered)) {
                    self.crush_block(p);
                }
                self.set_off(self.square(p).and_then(|s| s.bomb));
            }
            StrikeKind::Stalactite | StrikeKind::Paw | StrikeKind::Punch | StrikeKind::ToyBall | StrikeKind::Ram | StrikeKind::Weld | StrikeKind::Rush | StrikeKind::Gulp | StrikeKind::Dive => self.smash(p),
            // A rod takes all of it.
            StrikeKind::Bolt if self.rod_near(strike.area.middle()).is_some() => {
                if p == strike.area.middle() {
                    self.catch_bolt(p);
                }
                return;
            }
            StrikeKind::Bolt => self.smash(p),
            StrikeKind::Flop | StrikeKind::Tumble => self.clear_hatch(p),
            StrikeKind::Pop => self.clear_hatch(p),
            StrikeKind::Rattle => return,
            // It hops over blocks, and sets fire to every fuse on its way.
            StrikeKind::Hoop => self.set_off(self.square(p).and_then(|s| s.bomb)),
            StrikeKind::Gantry | StrikeKind::Cards => {}
        }
        let damage = strike.kind.damage();
        for i in 0..self.players.len() {
            if self.players[i].is_alive() && self.players[i].pos == p && !self.players[i].is_boss() {
                self.harm_from(i, damage, Some(strike.way));
            }
        }
        // The beast does nothing to itself.
        self.hurt_npcs(&|at, _| at == p, damage);
        // Nor does the one below the temple light anything itself.
        if !matches!(strike.kind, StrikeKind::Rush | StrikeKind::Gulp | StrikeKind::Flop | StrikeKind::Dive | StrikeKind::Tumble | StrikeKind::Hoop | StrikeKind::Cards | StrikeKind::Tentacle | StrikeKind::Claw | StrikeKind::Tail | StrikeKind::Volley) {
            self.hurt_things(p, damage);
        }
    }

    /// What comes next, as long as the stage goes on.
    pub(crate) fn threaten(&mut self) {
        let now = self.now;
        let (threat, coop) = (self.hazards.threat, self.coop.as_ref());
        if now < self.hazards.next {
            return;
        }
        let people: Vec<Pos> = self.players.iter().filter(|p| p.is_alive() && !p.is_boss()).map(|p| p.pos).collect();
        // Nobody can silence those of an arena, which are out of reach.
        let guns = if coop.is_none() { 1 } else { self.things.iter().filter(|t| t.is_waiting_target()).count() as i64 };
        let is_wild = |c: &Coop| c.beast.as_ref().is_some_and(|b| b.is_angry()) || c.show.as_ref().is_some_and(|s| s.is_angry());
        let is_angry = coop.is_some_and(is_wild) || match (coop.and_then(|c| c.dragon.as_ref()), self.boss()) {
            (Some(d), _) => d.is_angry(),
            (_, Some(b)) => b.health * 2 <= b.max_health,
            _ => false,
        };
        if people.is_empty() || matches!(threat, Threat::None | Threat::Chase | Threat::Train | Threat::Gates) {
            return;
        }
        let who = people[self.rng.below(people.len() as u32) as usize];
        let (width, height) = (self.width, self.height);
        let pause = match threat {
            Threat::None | Threat::Chase | Threat::Train | Threat::Gates => 0,
            Threat::Lightning => {
                // Close to somebody, but not always right there.
                let by = |rng: &mut crate::Rng| rng.below(5) as i32 - 2;
                let at = Pos::new((who.x + by(&mut self.rng)).clamp(1, width - 2), (who.y + by(&mut self.rng)).clamp(1, height - 2));
                self.announce(StrikeKind::Bolt, Area::new(at.x - 1, at.y - 1, at.x + 1, at.y + 1), Dir::Down);
                (3_600 - 200 * people.len() as i64).max(1_900)
            }
            Threat::Guns => {
                if guns > 0 {
                    // Close to somebody, but not always right there.
                    let near = |rng: &mut crate::Rng| rng.below(3) as i32 - 1;
                    let at = Pos::new(who.x + near(&mut self.rng), who.y + near(&mut self.rng));
                    if self.square(at).is_some_and(|s| s.tile != Tile::Barrier) {
                        self.announce(StrikeKind::Cannonball, Area { from: at, to: at }, Dir::Down);
                    }
                }
                6_400 / guns.max(1)
            }
            Threat::Tentacles => {
                // From as many sides as there are arms, at somebody else each time.
                let first = self.rng.below(4) as usize;
                for k in 0..if is_angry { 3 } else if coop.is_none() { 1 } else { 2 } {
                    let at = people[(k + self.rng.below(people.len() as u32) as usize) % people.len()];
                    self.raise_arm(at, Dir::ALL[(first + k) % 4]);
                }
                if is_angry { 3_600 } else { 5_200 }
            }
            Threat::Raid => self.raiders_attack(who),
            Threat::Stalactites => {
                let from = Pos::new((who.x - self.rng.below(2) as i32).max(0), (who.y - self.rng.below(2) as i32).max(0));
                self.announce(StrikeKind::Stalactite, Area { from, to: Pos::new((from.x + 1).min(width - 1), (from.y + 1).min(height - 1)) }, Dir::Down);
                4_600
            }
            Threat::Volcano => {
                // One for somebody, and one that only looks good.
                for reach in [2, 5] {
                    let off = |rng: &mut crate::Rng| rng.below(2 * reach + 1) as i32 - reach as i32;
                    let at = Pos::new(who.x + off(&mut self.rng), who.y + off(&mut self.rng));
                    if self.square(at).is_some_and(|s| s.tile != Tile::Barrier) {
                        self.announce(StrikeKind::LavaBomb, Area { from: at, to: at }, Dir::Down);
                    }
                }
                if is_angry { 3_000 } else { 4_800 }
            }
            Threat::Cat => {
                // It reaches over the edge behind the desk, and only so far.
                let at = people.iter().copied().filter(|p| p.y >= height - PAWS).max_by_key(|p| (p.y, p.x)).unwrap_or(who);
                let area = Area { from: Pos::new((at.x - 1).max(0), height - PAWS), to: Pos::new((at.x + 1).min(width - 1), height - 1) };
                self.announce(StrikeKind::Paw, area, Dir::Down);
                5_200
            }
            Threat::Rams => self.push_ram(who),
            Threat::Hoops => {
                let count = if is_angry { 2 } else { 1 };
                for k in 0..count {
                    // Along the row of one, and along the column of another.
                    let at = people[(k + self.rng.below(people.len() as u32) as usize) % people.len()];
                    let (is_back, is_across) = (self.rng.below(2) == 0, (self.rng.below(2) == 0) != (k == 1));
                    let (area, way) = if is_across {
                        (Area::new(0, at.y, width - 1, at.y), if is_back { Dir::Left } else { Dir::Right })
                    } else {
                        (Area::new(at.x, 0, at.x, height - 1), if is_back { Dir::Down } else { Dir::Up })
                    };
                    self.announce(StrikeKind::Hoop, area, way);
                }
                if is_angry { 3_600 } else { 4_600 }
            }
            Threat::Breath => self.dragon_acts(who),
            Threat::Gantry if self.level.is_arena() && height >= 13 => {
                // One of the trains, from its lowest row to its highest.
                let trains = crate::arena::tracks(height);
                let (low, high) = trains.iter().copied().find(|(_, high)| who.y <= *high).unwrap_or(trains[0]);
                self.announce(StrikeKind::Gantry, Area::new(0, low, width - 1, high), Dir::Left);
                9_000
            }
            Threat::Gantry => {
                let low = if who.y * 2 < height { 0 } else { height / 2 };
                let area = Area { from: Pos::new(0, low), to: Pos::new(width - 1, low + height / 2) };
                self.announce(StrikeKind::Gantry, area, Dir::Left);
                11_000
            }
        };
        let pause = pause + i64::from(self.rng.below(pause as u32 / 4 + 1));
        self.hazards.next = now + pause;
    }

    /// An arm that comes over the edge this way, and gets most of the way across.
    fn raise_arm(&mut self, at: Pos, way: Dir) {
        const REACH: i32 = 9;
        let (dx, dy) = way.delta();
        let mut from = at;
        while self.is_on_board(from + way.opposite()) {
            from = from + way.opposite();
        }
        let to = (1..REACH).map(|k| Pos::new(from.x + dx * k, from.y + dy * k)).take_while(|p| self.is_on_board(*p)).last().unwrap_or(from);
        let area = Area::new(from.x.min(to.x), from.y.min(to.y), from.x.max(to.x), from.y.max(to.y));
        self.announce(StrikeKind::Tentacle, area, way);
    }

    /// Somebody has hit one of the targets of the stage.
    pub(crate) fn hit_target(&mut self, k: usize) {
        let now = self.now;
        let t = &mut self.things[k];
        if t.kind != ThingKind::Target || t.hit_at.is_some() {
            return;
        }
        t.hit_at = Some(now);
        let from = t.pos;
        self.sound(Sound::TargetHit);
        self.spear_dragon(from);
    }

    pub(crate) fn write_threats(&self, out: &mut impl FnMut(i64)) {
        for s in &self.strikes {
            for v in [s.kind as i64, s.area.from.x as i64, s.area.from.y as i64, s.area.to.x as i64, s.area.to.y as i64, s.at] {
                out(v);
            }
        }
        for s in &self.shots {
            for v in [s.kind as i64, s.pos.x as i64, s.pos.y as i64, s.offset.x as i64, s.offset.y as i64, s.dir as i64] {
                out(v);
            }
        }
        self.storms.iter().for_each(|s| out(s.since));
    }
}

/// What a tile of a co-op level is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum Terrain {
    #[default]
    Land,
    /// Water, lava or an abyss. A barrier for whoever walks, but not for fire.
    Deep,
    Bridge,
    /// Part of something large.
    Rock,
}

/// Whether these stand on the ground, and not above it.
impl NpcKind {
    pub const fn flies(self) -> bool {
        matches!(self, NpcKind::Whelp | NpcKind::Drone | NpcKind::Jelly | NpcKind::Buzzard)
    }
}
