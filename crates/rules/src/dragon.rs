//! The dragon at the end of its keep. It lies in the middle of its lair with lava all around it, too large for the
//! board, and people get at it from three sides. It feels every flame that reaches it, and what the ballistas shoot far
//! more than that. But it does not wait for that: it breathes fire at one side, or at two of them, its tail sweeps
//! along the shore, its claws come down on people, and it spits at whoever hides from all of this. With its wings it
//! blows away what is laid at its feet, though never on two sides at once.

use crate::{
    Area, Dir, Event, Offset, Pos, Sound, StrikeKind, Tile, World,
    smooth::{close, spot},
    threats::Terrain,
};

/// So many of these it loses to the spear of a ballista.
const SPEAR: i32 = 34;
/// Its scales take most of the heat, and it feels it only so often.
const FEELS_MS: i64 = 400;
const BURNS: i32 = 2;
const MOST: i32 = 14;
/// How long its claw stays where it came down. It is softer than the rest.
pub const CLAW_RESTS_MS: i64 = 2_400;
const SOFT: i32 = 2;
/// So long it leaves a bomb alone before it does something about it, and when it does so again.
const NOTICES_MS: i64 = 400;
const GUARDS_AGAIN_MS: i64 = 8_500;
const GUARDS_AGAIN_ANGRY_MS: i64 = 5_500;
/// How far to each side its breath gets.
const WIDE: i32 = 3;
/// How far its claws get from its body.
const REACH: i32 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Move {
    Breath,
    Claw,
    Tail,
    /// At those who hide, or at anybody.
    Spit,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Dragon {
    /// The tiles that it lies on, none of which are ground.
    pub body: Area,
    pub health: i32,
    pub max_health: i32,
    pub hurt_at: i64,
    /// Which side it has last been hurt on. Down is the front.
    pub hurt_from: Dir,
    /// Where its claw is, and until when.
    pub claw: Option<(Area, i64)>,
    guards_at: i64,
    pub(crate) last: Move,
    /// What else it has in mind, and when.
    next: Option<(i64, Move)>,
}

impl Dragon {
    pub(crate) fn new(body: Area, people: i32, now: i64) -> Self {
        let health = 400 + 170 * people;
        Dragon { body, health, max_health: health, hurt_at: -10_000, hurt_from: Dir::Down, claw: None, guards_at: now, last: Move::Claw, next: None }
    }
    pub fn is_angry(&self) -> bool {
        self.health * 2 <= self.max_health
    }
    /// Which side of it that is. There is nothing behind it.
    pub fn side(&self, p: Pos) -> Dir {
        match p {
            _ if p.y < self.body.from.y - 1 => Dir::Down,
            _ if p.x < self.body.middle().x => Dir::Left,
            _ => Dir::Right,
        }
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        self.hurt_at += by;
        self.guards_at += by;
        self.claw.iter_mut().for_each(|(_, until)| *until += by);
        self.next.iter_mut().for_each(|(at, _)| *at += by);
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        for v in [
            i64::from(self.health), self.hurt_at, self.hurt_from as i64, self.claw.map_or(-1, |(area, until)| until * 1_000 + i64::from(area.from.x * 30 + area.from.y)), self.guards_at,
            self.last as i64, self.next.map_or(-1, |(at, what)| at * 4 + what as i64),
        ] {
            out(v);
        }
    }
}

impl World {
    pub(crate) fn dragon(&self) -> Option<&Dragon> {
        self.coop.as_ref()?.dragon.as_ref()
    }

    /// All of the shore on one side of it.
    fn shore(&self, dragon: &Dragon, side: Dir) -> Area {
        let (body, low) = (dragon.body, dragon.body.from.y - 1);
        match side {
            Dir::Left => Area::new(0, low, body.from.x - 1, self.height - 1),
            Dir::Right => Area::new(body.to.x + 1, low, self.width - 1, self.height - 1),
            _ => Area::new(0, 0, self.width - 1, low),
        }
    }

    /// What it does next, and how long after that it does something else.
    pub(crate) fn dragon_acts(&mut self, who: Pos) -> i64 {
        let now = self.now;
        let Some(dragon) = self.dragon() else { return 1_000 };
        let (is_angry, last) = (dragon.is_angry(), dragon.last);
        // It has learnt what the ballistas do, and goes for whoever is about to use one.
        let is_at_one = |p: &Pos| self.things.iter().any(|t| t.is_waiting_target() && t.pos.distance(*p) <= 3);
        let who = self.players.iter().filter(|p| p.is_alive()).map(|p| p.pos).find(is_at_one).filter(|_| now / 1_000 % 2 == 0).unwrap_or(who);
        let all: Vec<Move> = [Move::Breath, Move::Claw, Move::Tail, Move::Spit, Move::Breath].into_iter().filter(|m| *m != last).collect();
        let what = all[self.rng.below(all.len() as u32) as usize];
        // Two things at once if it is angry, and otherwise whoever hides from its breath is next.
        let next = match what {
            _ if is_angry => Some(if what == Move::Breath { Move::Claw } else { Move::Breath }),
            Move::Breath => Some(Move::Spit),
            _ => None,
        };
        if let Some(dragon) = self.coop.as_mut().and_then(|c| c.dragon.as_mut()) {
            dragon.last = what;
            dragon.next = next.map(|n| (now + if is_angry { 1_100 } else { 1_900 }, n));
        }
        self.attack_from_lair(what, who);
        // Whoever is on another side is not safe either, if there are many of them.
        let elsewhere = |p: &&crate::Player| p.is_alive() && self.dragon().is_some_and(|d| d.side(p.pos) != d.side(who));
        let others: Vec<Pos> = self.players.iter().filter(elsewhere).map(|p| p.pos).collect();
        if !others.is_empty() && self.rng.below(3) < others.len() as u32 {
            let who = others[self.rng.below(others.len() as u32) as usize];
            self.attack_from_lair(if what == Move::Claw { Move::Tail } else { Move::Claw }, who);
        }
        if is_angry { 2_100 } else { 3_000 }
    }

    fn attack_from_lair(&mut self, what: Move, who: Pos) {
        let Some(dragon) = self.dragon().cloned() else { return };
        let side = dragon.side(who);
        let shore = self.shore(&dragon, side);
        match what {
            Move::Breath => self.breathe(shore, side, who),
            Move::Claw if dragon.body.distance(who) <= REACH => {
                let at = Pos::new(who.x.clamp(1, self.width - 2), who.y.clamp(1, self.height - 2));
                self.announce(StrikeKind::Claw, Area::new(at.x - 1, at.y - 1, at.x + 1, at.y + 1), side);
            }
            Move::Tail => {
                // Close to the lava, so that there is room to get away from it.
                let area = match side {
                    Dir::Left => Area { from: Pos::new(shore.to.x - 5, shore.from.y), ..shore },
                    Dir::Right => Area { to: Pos::new(shore.from.x + 5, shore.to.y), ..shore },
                    _ => Area::new(dragon.body.from.x - 5, shore.to.y - 3, dragon.body.to.x + 5, shore.to.y),
                };
                let way = match side {
                    Dir::Left | Dir::Right => Dir::Down,
                    _ if who.x < dragon.body.middle().x => Dir::Right,
                    _ => Dir::Left,
                };
                self.announce(StrikeKind::Tail, area, way);
            }
            Move::Claw | Move::Spit => self.spit_at_hidden(who),
        }
    }

    fn breathe(&mut self, shore: Area, side: Dir, who: Pos) {
        let wide = WIDE + i32::from(self.dragon().is_some_and(Dragon::is_angry));
        let area = if side == Dir::Down {
            Area { from: Pos::new((who.x - wide).max(0), shore.from.y), to: Pos::new((who.x + wide).min(self.width - 1), shore.to.y) }
        } else {
            Area { from: Pos::new(shore.from.x, (who.y - wide).max(shore.from.y)), to: Pos::new(shore.to.x, (who.y + wide).min(shore.to.y)) }
        };
        self.announce(StrikeKind::Breath, area, side);
    }

    /// Everybody who is where its breath won't get, or just somebody.
    fn spit_at_hidden(&mut self, who: Pos) {
        let burns: Vec<Pos> = self.strikes.iter().filter(|s| s.kind == StrikeKind::Breath).flat_map(|s| self.tiles_of(s)).collect();
        let is_hidden = |p: &Pos| self.strikes.iter().any(|s| s.kind == StrikeKind::Breath && s.area.has(*p)) && !burns.contains(p);
        let mut at: Vec<Pos> = self.players.iter().filter(|p| p.is_alive()).map(|p| p.pos).filter(is_hidden).collect();
        at.push(who);
        at.dedup();
        for p in at.into_iter().take(3) {
            let p = Pos::new(p.x + self.rng.below(2) as i32, p.y + self.rng.below(2) as i32 - 1);
            if self.square(p).is_some_and(|s| s.tile != Tile::Barrier) {
                self.announce(StrikeKind::LavaBomb, Area { from: p, to: p }, Dir::Down);
            }
        }
    }

    pub(crate) fn update_dragon(&mut self) {
        let now = self.now;
        if self.are_foes_held() {
            return;
        }
        let Some(dragon) = self.dragon().cloned() else { return };
        if dragon.claw.is_some_and(|(_, until)| now >= until) {
            self.coop.iter_mut().filter_map(|c| c.dragon.as_mut()).for_each(|d| d.claw = None);
        }
        if let Some((_, what)) = dragon.next.filter(|(at, _)| now >= *at) {
            self.coop.iter_mut().filter_map(|c| c.dragon.as_mut()).for_each(|d| d.next = None);
            let people: Vec<Pos> = self.players.iter().filter(|p| p.is_alive()).map(|p| p.pos).collect();
            if !people.is_empty() {
                let who = people[self.rng.below(people.len() as u32) as usize];
                self.attack_from_lair(what, who);
            }
        }
        if now >= dragon.guards_at && now % 100 == 0 {
            self.guard_itself(&dragon);
        }
    }

    /// It blows away what is about to hurt it, where there is most of that.
    fn guard_itself(&mut self, dragon: &Dragon) {
        let now = self.now;
        let is_seen = |b: &&crate::Bomb| now >= b.placed_at + NOTICES_MS && b.explodes_at.is_none_or(|t| t > now + StrikeKind::Gust.warns());
        let hurts = |b: &&crate::Bomb| self.blast(b.pos, self.players[b.owner].power).iter().any(|(p, _)| dragon.body.has(*p));
        let sides: Vec<Dir> = self.bombs.iter().filter(is_seen).filter(hurts).map(|b| dragon.side(b.pos)).collect();
        let count = |side: Dir| sides.iter().filter(|s| **s == side).count();
        let Some(side) = [Dir::Down, Dir::Left, Dir::Right].into_iter().max_by_key(|s| count(*s)).filter(|s| count(*s) > 0) else { return };
        self.announce(StrikeKind::Gust, self.shore(dragon, side), side);
        let pause = if dragon.is_angry() { GUARDS_AGAIN_ANGRY_MS } else { GUARDS_AGAIN_MS };
        self.coop.iter_mut().filter_map(|c| c.dragon.as_mut()).for_each(|d| d.guards_at = now + pause);
    }

    /// Whatever its claw comes down on is gone, bombs as well.
    pub(crate) fn flatten(&mut self, p: Pos) {
        if self.square(p).is_some_and(|s| matches!(s.tile, Tile::Block | Tile::Hammered)) {
            self.crush_block(p);
        }
        if let Some(id) = self.square(p).and_then(|s| s.bomb) {
            self.bombs.retain(|b| b.id != id);
            // One that rolls is on two of them.
            self.squares.iter_mut().filter(|s| s.bomb == Some(id)).for_each(|s| s.bomb = None);
            self.events.push(Event::FuseOut(id));
        }
    }
    /// A block is broken by something so heavy that nothing is left of what was in it, but for what everybody needs.
    pub(crate) fn crush_block(&mut self, p: Pos) {
        let is_needed = self.square(p).is_some_and(|s| s.has_relic) || self.needs_resurrection();
        let item = if is_needed { self.item_inside(p) } else { crate::Item::new(crate::ItemKind::None, self.now) };
        let sq = self.square_mut(p);
        (sq.tile, sq.item) = (Tile::Empty, item);
        self.sound(Sound::Smash);
    }

    pub(crate) fn rest_claw(&mut self, area: Area) {
        let until = self.now + CLAW_RESTS_MS;
        self.coop.iter_mut().filter_map(|c| c.dragon.as_mut()).for_each(|d| d.claw = Some((area, until)));
    }

    /// Bombs roll as far as they can.
    pub(crate) fn blow_away(&mut self, p: Pos, way: Dir) {
        if let Some(k) = self.bombs.iter().position(|b| b.pos == p && b.kicked.is_none()).filter(|_| self.bomb_can_enter(p + way)) {
            self.push_bomb(k, way);
        }
    }

    pub(crate) fn hurt_dragon(&mut self, is_hit: &impl Fn(Pos, Offset) -> bool, amount: i32) {
        let now = self.now;
        let still = Offset::default();
        let Some(dragon) = self.coop.as_mut().and_then(|c| c.dragon.as_mut()) else { return };
        if dragon.health <= 0 || now < dragon.hurt_at + FEELS_MS {
            return;
        }
        let claw = dragon.claw.and_then(|(area, _)| area.tiles().find(|p| is_hit(*p, still)));
        let Some(at) = claw.or_else(|| dragon.body.tiles().find(|p| is_hit(*p, still))) else { return };
        let is_front = at.y == dragon.body.from.y && at.x > dragon.body.from.x && at.x < dragon.body.to.x;
        let side = if is_front { Dir::Down } else { dragon.side(at) };
        self.wound_dragon((amount * BURNS).min(MOST) * if claw.is_some() { SOFT } else { 1 }, side);
    }
    /// A spear from there.
    pub(crate) fn spear_dragon(&mut self, from: Pos) {
        if let Some(side) = self.dragon().map(|d| d.side(from)) {
            self.wound_dragon(SPEAR, side);
        }
    }
    fn wound_dragon(&mut self, amount: i32, side: Dir) {
        let now = self.now;
        if let Some(dragon) = self.coop.as_mut().and_then(|c| c.dragon.as_mut()) {
            (dragon.health, dragon.hurt_at, dragon.hurt_from) = ((dragon.health - amount).max(0), now, side);
            self.sound(Sound::DragonHurt);
        }
    }
    pub(crate) fn touches_dragon(&self, here: Offset) -> bool {
        self.dragon().is_some_and(|d| d.body.tiles().chain(d.claw.into_iter().flat_map(|(area, _)| area.tiles())).any(|p| close(here, spot(p, Offset::default()))))
    }
    /// Where it can be hit from the shore.
    pub(crate) fn dragon_edge(&self) -> Vec<Pos> {
        let Some(d) = self.dragon() else { return vec![] };
        let is_edge = |p: &Pos| p.x == d.body.from.x || p.x == d.body.to.x || p.y == d.body.from.y;
        d.body.tiles().filter(is_edge).chain(d.claw.map(|(area, _)| area.middle())).collect()
    }
    /// Whether that is part of the board, whatever lies there.
    pub(crate) fn is_on_board(&self, p: Pos) -> bool {
        self.square(p).is_some_and(|s| !s.is_outside && s.terrain != Terrain::Deep)
    }
}
