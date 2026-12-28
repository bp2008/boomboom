//! What there is at the carnival: tin ducks to shoot at, a carousel on which everybody needs a seat when the music
//! stops, a ringmaster below one of his hats, those who work for him, and his magic wand.

use crate::{
    Area, Coop, Dir, ExplosionKind, ItemKind, Npc, NpcKind, Offset, Pos, Rng, Sound, StrikeKind, TICK_MS, TILE, Terrain, Tile, World,
    beast::{ahead, body},
    maps::{Goal, Map},
    robots::BELT_MS,
    smooth::{close, spot},
};
use std::collections::VecDeque;

// --- The shooting gallery --------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum DuckKind {
    Tin,
    /// Counts three times.
    Gold,
    /// Goes off when it is hit.
    Black,
}

impl DuckKind {
    pub const fn worth(self) -> i32 {
        if matches!(self, DuckKind::Gold) { 3 } else { 1 }
    }
}

/// Rides on a belt from one end to the other.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Duck {
    pub id: u32,
    pub kind: DuckKind,
    pub lane: Lane,
    pub since: i64,
    /// When somebody has hit it. It falls over, and rides on like that for a moment.
    pub hit_at: Option<i64>,
}

/// A belt from this tile on, and how many tiles long it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lane {
    pub from: Pos,
    pub dir: Dir,
    pub length: i32,
}

/// So long one can still see a duck that has been hit.
pub const FALLEN_MS: i64 = 700;
/// Between two ducks on the same belt, at least, and how much more it may be.
const DUCKS_MS: i64 = 1_500;
const DUCKS_MORE_MS: u32 = 2_200;
/// How hot it gets when a black one goes off.
const BLACK: i32 = 4;

impl Duck {
    /// How many tiles it has come along its belt.
    pub fn along(&self, now: i64) -> f32 {
        (now - self.since) as f32 / BELT_MS as f32
    }
    /// The tile it is on, and where on it.
    pub fn place(&self, now: i64) -> (Pos, Offset) {
        let walked = ((now - self.since).max(0) * i64::from(TILE) / BELT_MS) as i32;
        let tile = (walked + TILE / 2) / TILE;
        let (x, y) = self.lane.dir.delta();
        let rest = walked - tile * TILE;
        (Pos::new(self.lane.from.x + x * tile, self.lane.from.y + y * tile), Offset { x: x * rest, y: y * rest })
    }
    fn is_gone(&self, now: i64) -> bool {
        now - self.since >= i64::from(self.lane.length - 1) * BELT_MS || self.hit_at.is_some_and(|t| now >= t + FALLEN_MS)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Gallery {
    pub ducks: Vec<Duck>,
    pub score: i32,
    pub wanted: i32,
    /// When it last went up, and by how much.
    pub scored: Option<(i64, i32)>,
    /// When the next one comes, on each belt.
    lanes: Vec<(Lane, i64)>,
}

impl Gallery {
    fn new(map: &Map, people: i32, now: i64) -> Self {
        let is_belt = |p: Pos| map.sign(p).and_then(crate::robots::belt);
        let starts = map.tiles().filter_map(|p| Some((p, is_belt(p)?))).filter(|(p, d)| is_belt(*p + d.opposite()) != Some(*d));
        let lanes = starts.enumerate().map(|(k, (from, dir))| {
            let length = std::iter::successors(Some(from), |p| Some(*p + dir)).take_while(|p| is_belt(*p) == Some(dir)).count() as i32;
            (Lane { from, dir, length }, now + 1_200 + 700 * k as i64)
        });
        Gallery { ducks: vec![], score: 0, wanted: 15 + 8 * people, scored: None, lanes: lanes.collect() }
    }
}

impl World {
    pub fn gallery(&self) -> Option<&Gallery> {
        self.coop.as_ref()?.gallery.as_ref()
    }

    fn update_gallery(&mut self) {
        let now = self.now;
        let Some(mut g) = self.coop.as_mut().and_then(|c| c.gallery.take()) else { return };
        g.ducks.retain(|d| !d.is_gone(now));
        let is_closed = g.score >= g.wanted;
        for (lane, next) in &mut g.lanes {
            if is_closed || now < *next {
                continue;
            }
            *next = now + DUCKS_MS + i64::from(self.rng.below(DUCKS_MORE_MS));
            let kind = match self.rng.below(10) {
                0 => DuckKind::Gold,
                1 | 2 => DuckKind::Black,
                _ => DuckKind::Tin,
            };
            self.next_npc_id += 1;
            g.ducks.push(Duck { id: self.next_npc_id, kind, lane: *lane, since: now, hit_at: None });
            if self.rng.below(4) == 0 {
                self.sound(Sound::DuckQuacks);
            }
        }
        let blasts: Vec<Pos> = g.ducks.iter().filter(|d| d.kind == DuckKind::Black && d.hit_at.is_some_and(|t| now >= t && now < t + TICK_MS)).map(|d| d.place(now).0).collect();
        self.coop.iter_mut().for_each(|c| c.gallery = Some(g.clone()));
        for at in blasts {
            self.sound(Sound::Bomb);
            self.explode(at, BLACK, ExplosionKind::Normal);
        }
    }

    pub(crate) fn hit_ducks(&mut self, is_hit: &impl Fn(Pos, Offset) -> bool) {
        // Counted from the next step on, so that a black one always goes off, whoever hits it and when.
        let (now, at) = (self.now, self.now + TICK_MS);
        let Some(g) = self.coop.as_mut().and_then(|c| c.gallery.as_mut()) else { return };
        let mut sounds = vec![];
        for d in g.ducks.iter_mut().filter(|d| d.hit_at.is_none()) {
            let (pos, offset) = d.place(now);
            if !is_hit(pos, offset) {
                continue;
            }
            d.hit_at = Some(at);
            g.score += d.kind.worth();
            g.scored = Some((now, d.kind.worth()));
            sounds.push(if d.kind == DuckKind::Gold { Sound::GoldDuckHit } else { Sound::DuckHit });
        }
        sounds.into_iter().for_each(|s| self.sound(s));
    }
    fn touches_duck(&self, here: Offset) -> bool {
        self.gallery().is_some_and(|g| g.ducks.iter().filter(|d| d.hit_at.is_none()).any(|d| {
            let (pos, offset) = d.place(self.now);
            close(here, spot(pos, offset))
        }))
    }
    /// Where the ducks will be after so long, for those who lay bombs for them.
    pub(crate) fn ducks_in(&self, ms: i64) -> impl Iterator<Item = Pos> + '_ {
        let at = self.now + ms;
        let ducks = self.gallery().into_iter().filter(|g| g.score < g.wanted).flat_map(|g| &g.ducks);
        ducks.filter(move |d| d.hit_at.is_none() && !d.is_gone(at)).map(move |d| d.place(at).0)
    }
}

// --- Musical chairs --------------------------------------------------------------------------------

/// How long the music plays, at least, how much longer it may be, and how long everybody has to find a seat.
const PLAYS_MS: i64 = 9_000;
const PLAYS_MORE_MS: u32 = 6_000;
pub const SEATS_MS: i64 = 4_000;
/// Each time there is a little less.
const LESS_MS: i64 = 150;
/// So many times it has to work out.
const TURNS: i32 = 5;
/// What happens to whoever has none.
const UNSEATED: i32 = 30;
/// How far away a seat may be.
const SEAT_GAPS: std::ops::RangeInclusive<i32> = 3..=7;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Seat {
    pub pos: Pos,
    /// Who has it. Clowns are fond of them as well.
    pub taken: Option<Sitter>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sitter {
    Player(usize),
    Clown,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Party {
    pub won: i32,
    pub needs: i32,
    /// There are only any while there is no music.
    pub seats: Vec<Seat>,
    pub since: i64,
    pub until: i64,
    /// How it ended last time, and when.
    pub last: Option<(bool, i64)>,
}

impl Party {
    fn new(now: i64) -> Self {
        Party { won: 0, needs: TURNS, seats: vec![], since: now, until: now + PLAYS_MS, last: None }
    }
    /// While there is music, everything turns.
    pub fn plays(&self) -> bool {
        self.seats.is_empty()
    }
    pub fn is_seated(&self, i: usize) -> bool {
        self.seats.iter().any(|s| s.taken == Some(Sitter::Player(i)))
    }
}

impl World {
    pub fn party(&self) -> Option<&Party> {
        self.coop.as_ref()?.party.as_ref()
    }
    /// Whether the carousel stands still at the moment.
    pub(crate) fn has_stopped(&self) -> bool {
        self.party().is_some_and(|p| !p.plays())
    }

    /// So long nothing goes off, and nobody but a clown in search of a seat moves.
    pub(crate) fn silence(&self) -> i64 {
        self.party().filter(|p| !p.plays()).map_or(0, |p| p.until - self.now)
    }

    /// Whether no belt of the carnival runs. When the show is over, nothing keeps anybody from leaving.
    pub(crate) fn has_shut_down(&self) -> bool {
        let is_over = self.coop.as_ref().is_some_and(|c| (c.gallery.is_some() || c.party.is_some()) && c.opened.is_some());
        self.has_stopped() || is_over
    }

    fn update_party(&mut self) {
        let now = self.now;
        if self.are_foes_held() || self.coop.as_ref().is_none_or(|c| c.opened.is_some()) {
            return;
        }
        let Some(mut party) = self.coop.as_mut().and_then(|c| c.party.take()) else { return };
        if party.plays() {
            if now >= party.until {
                party.seats = self.place_seats();
                (party.since, party.until) = (now, now + SEATS_MS - LESS_MS * i64::from(party.won));
                self.sound(Sound::MusicStops);
            }
        } else {
            // Everybody holds their breath, even the bombs.
            self.bombs.iter_mut().filter_map(|b| b.explodes_at.as_mut()).for_each(|t| *t += TICK_MS);
            self.sit_down(&mut party);
            if now >= party.until {
                self.judge(&mut party);
            }
        }
        self.coop.iter_mut().for_each(|c| c.party = Some(party.clone()));
    }

    /// One for each who is alive, not far from them, and one more.
    fn place_seats(&mut self) -> Vec<Seat> {
        let people: Vec<Pos> = self.players.iter().filter(|p| p.is_alive() && !p.is_boss()).map(|p| p.pos).collect();
        let mut seats: Vec<Seat> = vec![];
        for k in 0..=people.len() {
            let from = people[k % people.len().max(1)];
            let near = self.within_reach(from, *SEAT_GAPS.end());
            let is_free = |p: &Pos, apart: i32| seats.iter().all(|s| s.pos.distance(*p) >= apart);
            let mut good: Vec<Pos> = near.iter().filter(|(p, steps)| SEAT_GAPS.contains(steps) && is_free(p, 2)).map(|(p, _)| *p).collect();
            if good.is_empty() {
                good = near.iter().filter(|(p, _)| is_free(p, 1)).map(|(p, _)| *p).collect();
            }
            if !good.is_empty() {
                let pos = good[self.rng.below(good.len() as u32) as usize];
                seats.push(Seat { pos, taken: None });
            }
        }
        seats
    }

    /// All tiles that somebody can walk to in so many steps, with how many it takes.
    fn within_reach(&self, from: Pos, most: i32) -> Vec<(Pos, i32)> {
        let mut seen = vec![(from, 0)];
        let mut open = VecDeque::from([(from, 0)]);
        while let Some((here, steps)) = open.pop_front() {
            if steps == most {
                continue;
            }
            for next in Dir::ALL.map(|d| here + d) {
                if self.is_walkable(next) && !seen.iter().any(|(p, _)| *p == next) {
                    seen.push((next, steps + 1));
                    open.push_back((next, steps + 1));
                }
            }
        }
        seen
    }

    /// Whoever is there first keeps it for as long as they stay.
    fn sit_down(&mut self, party: &mut Party) {
        let now = self.now;
        for k in 0..party.seats.len() {
            let at = party.seats[k].pos;
            let is_there = |s: Sitter| match s {
                Sitter::Player(i) => self.players[i].is_alive() && self.players[i].pos == at,
                Sitter::Clown => self.npcs.iter().any(|n| n.kind == NpcKind::Clown && n.pos == at && !n.is_entering(now) && n.bubbled.is_none()),
            };
            if party.seats[k].taken.is_some_and(is_there) {
                continue;
            }
            party.seats[k].taken = None;
            let next = (0..self.people()).map(Sitter::Player).chain([Sitter::Clown]).find(|s| is_there(*s) && !matches!(s, Sitter::Player(i) if party.is_seated(*i)));
            party.seats[k].taken = next;
            if matches!(next, Some(Sitter::Player(_))) {
                self.sound(Sound::SeatTaken);
            } else if next.is_some() {
                self.sound(Sound::ClownHonks);
            }
        }
    }

    /// The time is up. With many of them, one or two without a seat are no reason to do it again.
    fn judge(&mut self, party: &mut Party) {
        let now = self.now;
        let alive: Vec<usize> = (0..self.people()).filter(|i| self.players[*i].is_alive()).collect();
        let losers: Vec<usize> = alive.iter().copied().filter(|i| !party.is_seated(*i)).collect();
        let is_good = !alive.is_empty() && losers.len() * 4 <= alive.len();
        for i in losers {
            self.harm(i, UNSEATED);
            self.players[i].freeze(now, 500);
        }
        party.won += i32::from(is_good);
        party.last = Some((is_good, now));
        party.seats.clear();
        (party.since, party.until) = (now, now + PLAYS_MS + i64::from(self.rng.below(PLAYS_MORE_MS)));
        self.sound(if is_good { Sound::CrowdCheers } else { Sound::Buzzer });
    }

    /// For a clown who is closer to a seat than any other: he goes and sits down.
    pub(crate) fn seat_to_steal(&self, n: &Npc) -> Option<Pos> {
        let party = self.party().filter(|p| n.kind == NpcKind::Clown && !p.plays())?;
        let own = party.seats.iter().filter(|s| !matches!(s.taken, Some(Sitter::Player(_)))).map(|s| s.pos).min_by_key(|p| (p.distance(n.pos), p.x, p.y))?;
        // One of them is annoying enough.
        let gap = |other: &Npc| (party.seats.iter().map(|s| s.pos.distance(other.pos)).min(), other.id);
        self.npcs.iter().filter(|o| o.kind == NpcKind::Clown && !o.is_entering(self.now)).all(|o| gap(n) <= gap(o)).then_some(own)
    }

    /// For players who are played by a brain: the seat that is theirs, which is one nobody else is closer to.
    pub(crate) fn seat_for(&self, me: usize) -> Option<Pos> {
        let party = self.party().filter(|p| !p.plays())?;
        if let Some(own) = party.seats.iter().find(|s| s.taken == Some(Sitter::Player(me))) {
            return Some(own.pos);
        }
        let mut people: Vec<usize> = (0..self.people()).filter(|i| self.players[*i].is_alive() && !party.is_seated(*i)).collect();
        let mut free: Vec<Pos> = party.seats.iter().filter(|s| s.taken.is_none()).map(|s| s.pos).collect();
        while !people.is_empty() && !free.is_empty() {
            let pairs = people.iter().enumerate().flat_map(|(a, i)| free.iter().enumerate().map(move |(b, p)| (self.players[*i].pos.distance(*p), a, b)));
            let Some((_, a, b)) = pairs.min() else { break };
            let (who, seat) = (people.remove(a), free.remove(b));
            if who == me {
                return Some(seat);
            }
        }
        None
    }
}

// --- The ringmaster --------------------------------------------------------------------------------

/// How long he bows, how long it takes a hat to come down or go up, and how long he waits to be found.
const BOWS_MS: i64 = 2_600;
pub const COVERS_MS: i64 = 900;
const WAITS_MS: i64 = 11_000;
/// How long he stands there without any idea of what has happened.
const CAUGHT_MS: i64 = 7_500;
const LAUGHS_MS: i64 = 2_200;
/// How long two hats take to change places. They get faster every time.
const SWAPS_MS: i64 = 1_000;
const LEAST_SWAP_MS: i64 = 560;
/// What happens to whoever is below a hat, or too close to him, and how often.
const SQUASHES: i32 = 8;
const SQUASHES_MS: i64 = 450;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Trick {
    Bows,
    /// The hats come down, and everybody can see which one is his.
    Hides,
    Shuffles,
    /// Somebody has to say which one it is, with a bomb.
    Waits,
    Caught,
    /// Nobody has found him.
    Laughs,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Hat {
    pub from: Pos,
    pub to: Pos,
    /// When it left the one, and when it gets to the other.
    pub since: i64,
    pub until: i64,
    pub(crate) hit_at: Option<i64>,
}

impl Hat {
    fn new(at: Pos, now: i64) -> Self {
        Hat { from: at, to: at, since: now, until: now, hit_at: None }
    }
    pub(crate) fn area(&self) -> Area {
        body(self.to)
    }
    /// How far it has got, from 0 to 1.
    pub fn along(&self, now: i64) -> f32 {
        if self.until <= self.since { 1.0 } else { ((now - self.since) as f32 / (self.until - self.since) as f32).clamp(0.0, 1.0) }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Show {
    pub health: i32,
    pub max_health: i32,
    pub hurt_at: i64,
    pub trick: Trick,
    pub since: i64,
    pub until: i64,
    /// Where he stands, or will come out.
    pub pos: Pos,
    pub hats: Vec<Hat>,
    /// Which of them is his.
    under: usize,
    swaps: i32,
    /// How many times he has been found, and what he had left then.
    pub found: i32,
    before: i32,
}

impl Show {
    fn new(pos: Pos, people: i32, now: i64) -> Self {
        let health = 330 + 120 * people;
        Show { health, max_health: health, hurt_at: -10_000, trick: Trick::Bows, since: now, until: now + BOWS_MS + 1_600, pos, hats: vec![], under: 0, swaps: 0, found: 0, before: health }
    }
    pub fn is_angry(&self) -> bool {
        self.health * 2 <= self.max_health
    }
    /// Only then can anybody hurt him.
    pub fn is_out(&self) -> bool {
        matches!(self.trick, Trick::Bows | Trick::Caught | Trick::Laughs)
    }
    pub fn body(&self) -> Option<Area> {
        self.is_out().then(|| body(self.pos))
    }
    fn begin(&mut self, trick: Trick, now: i64, ms: i64) {
        (self.trick, self.since, self.until) = (trick, now, now + ms);
    }
    fn shift_times(&mut self, by: i64) {
        [&mut self.hurt_at, &mut self.since, &mut self.until].into_iter().for_each(|t| *t += by);
        for h in &mut self.hats {
            (h.since, h.until) = (h.since + by, h.until + by);
            h.hit_at.iter_mut().for_each(|t| *t += by);
        }
    }
}

impl World {
    pub fn show(&self) -> Option<&Show> {
        self.coop.as_ref()?.show.as_ref()
    }

    fn update_show(&mut self) {
        if self.are_foes_held() {
            return;
        }
        let Some(mut show) = self.coop.as_mut().and_then(|c| c.show.take()) else { return };
        self.go_on_with(&mut show);
        self.coop.iter_mut().for_each(|c| c.show = Some(show.clone()));
    }

    fn go_on_with(&mut self, s: &mut Show) {
        let now = self.now;
        if now % SQUASHES_MS == 0 {
            self.squash(s);
        }
        if s.trick == Trick::Waits && self.lift_hats(s) {
            return;
        }
        // He has had enough for once.
        let is_enough = s.trick == Trick::Caught && s.before - s.health >= s.max_health / 3;
        if now < s.until && !is_enough {
            return;
        }
        match s.trick {
            Trick::Bows | Trick::Laughs => self.cover(s),
            Trick::Hides => {
                s.swaps = 3 + s.found.min(3) + if s.is_angry() { 2 } else { 0 };
                s.begin(Trick::Shuffles, now, 0);
            }
            Trick::Shuffles if s.swaps == 0 => s.begin(Trick::Waits, now, WAITS_MS),
            Trick::Shuffles => self.swap_hats(s),
            Trick::Waits => {
                s.pos = s.hats[s.under].to;
                s.hats.clear();
                s.begin(Trick::Laughs, now, LAUGHS_MS);
                self.sound(Sound::RingmasterLaughs);
                self.deal_cards(s.pos);
            }
            Trick::Caught => {
                let others: Vec<Pos> = self.hat_places().into_iter().filter(|p| *p != s.pos).collect();
                s.pos = others[self.rng.below(others.len() as u32) as usize];
                s.begin(Trick::Bows, now, BOWS_MS);
                self.clear_place(s.pos);
                self.sound(Sound::RingmasterVanishes);
                self.deal_cards(s.pos);
                if s.is_angry() {
                    self.juggle();
                }
            }
        }
    }

    fn hat_places(&self) -> Vec<Pos> {
        self.coop.as_ref().map(|c| c.map().all('@').collect()).unwrap_or_default()
    }
    fn clear_place(&mut self, at: Pos) {
        body(at).tiles().for_each(|p| self.clear_hatch(p));
    }

    /// One hat comes down on him, and others beside.
    fn cover(&mut self, s: &mut Show) {
        let now = self.now;
        let mut others: Vec<Pos> = self.hat_places().into_iter().filter(|p| *p != s.pos).collect();
        let count = if s.is_angry() { 4 } else { 2 };
        while others.len() > count {
            others.swap_remove(self.rng.below(others.len() as u32) as usize);
        }
        s.hats = std::iter::once(s.pos).chain(others).map(|p| Hat::new(p, now)).collect();
        s.under = 0;
        s.begin(Trick::Hides, now, COVERS_MS + 500);
        s.hats.iter().map(|h| h.to).collect::<Vec<_>>().into_iter().for_each(|p| self.clear_place(p));
        self.sound(Sound::HatsLand);
    }

    fn swap_hats(&mut self, s: &mut Show) {
        let now = self.now;
        let ms = (SWAPS_MS - 90 * i64::from(s.found) - if s.is_angry() { 120 } else { 0 }).max(LEAST_SWAP_MS);
        let count = s.hats.len() as u32;
        let a = self.rng.below(count) as usize;
        let b = (a + 1 + self.rng.below(count - 1) as usize) % count as usize;
        let (from, to) = (s.hats[a].to, s.hats[b].to);
        for (k, from, to) in [(a, from, to), (b, to, from)] {
            (s.hats[k].from, s.hats[k].to, s.hats[k].since, s.hats[k].until) = (from, to, now, now + ms);
        }
        s.swaps -= 1;
        // A moment in which nothing moves, or nobody could follow.
        s.begin(Trick::Shuffles, now, ms + 130);
        self.sound(Sound::HatsSwap);
    }

    /// Whichever has been hit goes up. True if he was below it.
    fn lift_hats(&mut self, s: &mut Show) -> bool {
        let now = self.now;
        if s.hats[s.under].hit_at.is_some() {
            s.pos = s.hats[s.under].to;
            s.hats.clear();
            (s.found, s.before) = (s.found + 1, s.health);
            s.begin(Trick::Caught, now, CAUGHT_MS);
            self.sound(Sound::RingmasterCaught);
            return true;
        }
        while let Some(k) = s.hats.iter().position(|h| h.hit_at.is_some()) {
            let hat = s.hats.remove(k);
            s.under -= usize::from(k < s.under);
            self.surprise(hat.to);
        }
        false
    }

    /// What is below a hat that he is not below: dogs made of balloons, or somebody's juggling balls, which are bombs.
    fn surprise(&mut self, at: Pos) {
        let now = self.now;
        self.sound(Sound::HatEmpty);
        if self.rng.below(2) == 0 {
            for by in [Dir::Left, Dir::Right] {
                self.add_enemy(NpcKind::Hound, at + by, by, 1, now - crate::ENTER_MS + 300);
            }
        } else {
            self.juggle();
        }
    }

    /// From him in all four directions.
    fn deal_cards(&mut self, from: Pos) {
        Dir::ALL.into_iter().for_each(|dir| self.announce(StrikeKind::Cards, ahead(from, dir, 2, 8), dir));
    }

    /// One bomb for everybody, and some beside them, so that it is no use to run just anywhere.
    fn juggle(&mut self) {
        let people: Vec<Pos> = self.players.iter().filter(|p| p.is_alive() && !p.is_boss()).map(|p| p.pos).collect();
        for k in 0..4.max(people.len() + 2) {
            let Some(who) = people.get(k % people.len().max(1)) else { return };
            let off = |rng: &mut Rng| if k < people.len() { 0 } else { rng.below(5) as i32 - 2 };
            let to = Pos::new(who.x + off(&mut self.rng), who.y + off(&mut self.rng));
            if self.square(to).is_some_and(|s| s.tile != Tile::Barrier) {
                self.announce(StrikeKind::Juggled, Area { from: to, to }, Dir::Down);
            }
        }
    }

    /// Hats are heavy, and he has a cane.
    fn squash(&mut self, s: &Show) {
        let areas: Vec<Area> = s.body().into_iter().chain(s.hats.iter().filter(|h| self.now >= h.until).map(Hat::area)).collect();
        for i in 0..self.players.len() {
            let p = &self.players[i];
            if p.is_alive() && areas.iter().any(|a| a.has(p.pos)) {
                self.harm(i, SQUASHES);
            }
        }
    }

    /// Once at a time, however many of his tiles are hit. His hats only feel something while they stand still.
    pub(crate) fn hurt_show(&mut self, is_hit: &impl Fn(Pos, Offset) -> bool, amount: i32) {
        let now = self.now;
        let Some(s) = self.coop.as_mut().and_then(|c| c.show.as_mut()) else { return };
        let is_there = |a: Area| a.tiles().any(|p| is_hit(p, Offset::default()));
        if s.trick == Trick::Waits {
            s.hats.iter_mut().filter(|h| h.hit_at.is_none() && is_there(h.area())).for_each(|h| h.hit_at = Some(now));
        }
        if s.hurt_at == now || s.health <= 0 || !s.body().is_some_and(is_there) {
            return;
        }
        (s.health, s.hurt_at) = ((s.health - amount).max(0), now);
        self.sound(Sound::RingmasterHurt);
    }
    fn touches_show(&self, here: Offset) -> bool {
        let Some(s) = self.show() else { return false };
        let hats = s.hats.iter().filter(|_| s.trick == Trick::Waits).map(Hat::area);
        s.body().into_iter().chain(hats).any(|a| a.tiles().any(|p| close(here, spot(p, Offset::default()))))
    }
    /// What nobody should stand on: where he is, and wherever a hat stands or will soon.
    pub(crate) fn below_hats(&self) -> impl Iterator<Item = Area> + '_ {
        self.show().into_iter().flat_map(|s| s.body().into_iter().chain(s.hats.iter().map(Hat::area)))
    }
    /// For players who are played by a brain: the hat they believe it is. Not all of them have watched closely.
    fn guess(&self, me: usize) -> Option<Area> {
        let s = self.show().filter(|s| s.trick == Trick::Waits)?;
        let luck = (s.since as usize / 7 + me * 37) % 100;
        let hat = if luck < 65 { s.under } else { luck % s.hats.len() };
        Some(s.hats[hat].area())
    }
    pub(crate) fn what_to_bomb(&self, me: usize) -> impl Iterator<Item = Pos> + '_ {
        let him = self.show().and_then(Show::body);
        him.into_iter().chain(self.guess(me)).flat_map(|a| [a.middle(), a.from, a.to, Pos::new(a.from.x, a.to.y), Pos::new(a.to.x, a.from.y)])
    }
}

// --- Those who work there --------------------------------------------------------------------------

/// How long a dog made of balloons squeaks before it bursts, and who gets something of that.
pub const SQUEAKS_MS: i64 = 620;
const BURSTS: i32 = 18;
/// From how far away clowns throw their pies.
const PIE_REACH: i32 = 5;
/// How long somebody has cream in their face.
pub const CREAM_MS: i64 = 2_600;
/// How long a rabbit hops about before it leaves something behind.
pub const HOPS_MS: i64 = 6_500;

impl World {
    /// True while it stands there and squeaks.
    pub(crate) fn hound_squeaks(&mut self, n: &mut Npc) -> bool {
        let now = self.now;
        if let Some(until) = n.aims_until {
            if now >= until {
                n.health = 0;
                self.sound(Sound::BalloonPops);
                for i in 0..self.players.len() {
                    if self.players[i].is_alive() && body(n.pos).has(self.players[i].pos) {
                        self.harm(i, BURSTS + n.grade.clamp(0, 8));
                    }
                }
            }
            return true;
        }
        let here = spot(n.pos, n.offset);
        let is_near = self.players.iter().any(|p| {
            let there = spot(p.pos, p.offset);
            p.is_alive() && !p.is_boss() && (here.x - there.x).abs().max((here.y - there.y).abs()) <= TILE * 11 / 10
        });
        if is_near {
            n.aims_until = Some(now + SQUEAKS_MS);
            self.sound(Sound::HoundSqueaks);
        }
        is_near
    }

    /// Whether a clown has somebody right where he wants them, and only waits for the next pie. Whoever is right beside
    /// him gets his hand instead.
    pub(crate) fn clown_waits(&self, n: &mut Npc) -> bool {
        if n.kind != NpcKind::Clown || n.offset != Offset::default() || self.players.iter().any(|p| p.is_alive() && p.pos.distance(n.pos) <= 1) {
            return false;
        }
        let seen = self.sees_someone(n.pos, PIE_REACH);
        n.facing = seen.unwrap_or(n.facing);
        seen.is_some()
    }

    /// Hops about, and leaves something behind in the end.
    pub(crate) fn update_rabbit(&mut self, n: &mut Npc) {
        let is_done = self.now >= n.until;
        if is_done && n.offset == Offset::default() {
            n.health = 0;
            self.sound(Sound::RabbitGone);
            if self.square(n.pos).is_some_and(|s| s.tile == Tile::Empty && s.item.kind == ItemKind::None && s.belt.is_none()) {
                let item = self.random_item();
                self.square_mut(n.pos).item = item;
            }
            return;
        }
        let turn = self.rng.below(12) as usize;
        let facing = n.facing;
        self.stroll(n, |world, here| {
            let onward = if turn < 4 { Dir::ALL[turn] } else { facing };
            std::iter::once(onward).chain(Dir::ALL).find(|d| !is_done && world.is_walkable(here + *d))
        });
    }

    /// Somebody has got a pie into their face.
    pub(crate) fn cream(&mut self, i: usize) {
        let now = self.now;
        self.players[i].creamed_until = now + CREAM_MS;
        self.players[i].freeze(now, 320);
        self.sound(Sound::PieSplats);
    }
}

// --- The magic wand --------------------------------------------------------------------------------

/// How far its magic gets, what it does to those who are too large for it, and how long one can see it.
pub const WAND_REACH: i32 = 8;
const WAND: i32 = 24;
/// It hurts somebody a little to become a rabbit.
const SHOCK: i32 = 10;
/// How long another player is a rabbit, and how long nobody can do that to them again.
pub(crate) const RABBIT_MS: i64 = 3_500;
const SPARES_MS: i64 = 3_500;
pub const SPELL_LASTS_MS: i64 = 900;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Spell {
    pub from: Pos,
    pub to: Pos,
    pub since: i64,
}

impl World {
    /// The enemy it goes for by itself, wherever that is and whatever is in between: the nearest one, but rather one that
    /// is ahead.
    pub(crate) fn prey_of_wand(&self, i: usize, from: Pos, dir: Dir) -> Option<Pos> {
        let (dx, dy) = dir.delta();
        let gap = |p: Pos| from.distance(p) + if (p.x - from.x) * dx + (p.y - from.y) * dy > 0 { 0 } else { 3 };
        let is_prey = |n: &&Npc| n.kind.is_foe() && !n.is_entering(self.now) && from.distance(n.pos) <= WAND_REACH;
        let players = (0..self.players.len()).filter(|j| self.can_be_rabbit(i, *j) && from.distance(self.players[*j].pos) <= WAND_REACH);
        self.npcs.iter().filter(is_prey).map(|n| n.pos).chain(players.map(|j| self.players[j].pos)).min_by_key(|p| gap(*p))
    }

    fn can_be_rabbit(&self, by: usize, i: usize) -> bool {
        let p = &self.players[i];
        by != i && !self.are_friends(by, i) && !p.is_boss() && p.is_human() && !p.is_werewolf() && self.now >= p.spared_until && !self.is_safe(i)
    }

    /// An enemy that is close becomes a rabbit. If there is none, the magic flies ahead to whatever it gets to first.
    pub(crate) fn cast(&mut self, i: usize, from: Pos, dir: Dir) {
        let now = self.now;
        // Whoever stands in front of a boss means that one.
        let is_open = |at: &Pos| self.square(*at).is_some_and(|s| !s.is_outside && (s.tile == Tile::Empty || s.terrain == Terrain::Deep));
        let mut ahead = std::iter::successors(Some(from + dir), |at| Some(*at + dir)).take(WAND_REACH as usize).take_while(is_open);
        let has_boss_ahead = ahead.any(|at| self.touches_other(spot(at, Offset::default())));
        if let Some(to) = self.prey_of_wand(i, from, dir).filter(|p| !has_boss_ahead && self.enchant(i, *p)) {
            return self.spells.push(Spell { from, to, since: now });
        }
        let mut at = from;
        for _ in 0..WAND_REACH {
            let next = at + dir;
            let Some((tile, is_solid)) = self.square(next).filter(|s| !s.is_outside).map(|s| (s.tile, s.tile != Tile::Empty && s.terrain != Terrain::Deep)) else { break };
            at = next;
            if self.enchant(i, at) {
                break;
            }
            if let Some(j) = (0..self.players.len()).find(|j| *j != i && self.players[*j].pos == at && self.players[*j].is_alive() && !self.are_friends(i, *j)) {
                self.harm_from(j, WAND, Some(dir));
                break;
            }
            if is_solid {
                if tile != Tile::Barrier {
                    self.open_block(at);
                }
                break;
            }
            if self.touches_other(spot(at, Offset::default())) || self.has_thing(at) {
                self.hurt_others(|p, offset| close(spot(at, Offset::default()), spot(p, offset)), WAND);
                break;
            }
        }
        self.spells.push(Spell { from, to: at, since: now });
    }

    /// False if nobody is there whom it could turn into a rabbit.
    fn enchant(&mut self, by: usize, at: Pos) -> bool {
        let now = self.now;
        if let Some(j) = (0..self.players.len()).find(|j| self.players[*j].pos == at && self.can_be_rabbit(by, *j)) {
            self.harm(j, SHOCK);
            let p = &mut self.players[j];
            if !p.is_alive() {
                return true;
            }
            (p.rabbit_until, p.spared_until) = (now + RABBIT_MS, now + RABBIT_MS + SPARES_MS);
            p.drop_wishes();
            self.sound(Sound::RabbitMade);
            return true;
        }
        let Some(n) = self.npcs.iter_mut().find(|n| n.pos == at && n.kind.is_foe() && !n.is_entering(now)) else { return false };
        (n.kind, n.health, n.max_health) = (NpcKind::Rabbit, NpcKind::Rabbit.health(), NpcKind::Rabbit.health());
        (n.since, n.until, n.goal, n.aims_until, n.fallen, n.bubbled) = (now, now + HOPS_MS, None, None, None, None);
        (n.iced_until, n.slipped_until, n.leaps_until) = (now, now, now);
        self.sound(Sound::RabbitMade);
        true
    }
}

// --- All of it together ----------------------------------------------------------------------------

/// What a stage begins with.
pub(crate) struct Carnival {
    pub gallery: Option<Gallery>,
    pub party: Option<Party>,
    pub show: Option<Show>,
}

impl Carnival {
    pub fn new(map: &Map, people: i32, now: i64) -> Self {
        let middle = Pos::new(map.size.0 / 2, map.size.1 / 2);
        Carnival {
            gallery: (map.goal == Goal::Gallery).then(|| Gallery::new(map, people, now)),
            party: (map.goal == Goal::Chairs).then(|| Party::new(now)),
            show: map.all('@').min_by_key(|p| p.distance(middle)).map(|p| Show::new(p, people, now)),
        }
    }
}

impl Coop {
    pub(crate) fn shift_carnival(&mut self, by: i64) {
        if let Some(g) = &mut self.gallery {
            g.lanes.iter_mut().for_each(|(_, next)| *next += by);
            g.scored.iter_mut().for_each(|(at, _)| *at += by);
            for d in &mut g.ducks {
                d.since += by;
                d.hit_at.iter_mut().for_each(|t| *t += by);
            }
        }
        if let Some(p) = &mut self.party {
            (p.since, p.until) = (p.since + by, p.until + by);
            p.last.iter_mut().for_each(|(_, at)| *at += by);
        }
        self.show.iter_mut().for_each(|s| s.shift_times(by));
    }
}

impl World {
    pub(crate) fn update_carnival(&mut self) {
        self.update_gallery();
        self.update_party();
        self.update_show();
    }
    pub(crate) fn is_carnival_done(&self) -> bool {
        self.gallery().is_some_and(|g| g.score >= g.wanted) || self.party().is_some_and(|p| p.won >= p.needs)
    }
    pub(crate) fn hurt_carnival(&mut self, is_hit: &impl Fn(Pos, Offset) -> bool, amount: i32) {
        self.hit_ducks(is_hit);
        self.hurt_show(is_hit, amount);
    }
    pub(crate) fn touches_carnival(&self, here: Offset) -> bool {
        self.touches_duck(here) || self.touches_show(here)
    }

    pub(crate) fn write_carnival(&self, coop: &Coop, out: &mut impl FnMut(i64)) {
        if let Some(g) = &coop.gallery {
            out(i64::from(g.score));
            g.lanes.iter().for_each(|(_, next)| out(*next));
            g.ducks.iter().for_each(|d| out((d.since + d.hit_at.unwrap_or(0) * 7) * 3 + d.kind as i64));
        }
        if let Some(p) = &coop.party {
            out(i64::from(p.won));
            out(p.until);
            p.seats.iter().for_each(|s| out(i64::from(s.pos.x * 1_000 + s.pos.y) * 100 + match s.taken { None => 0, Some(Sitter::Clown) => 1, Some(Sitter::Player(i)) => 2 + i as i64 }));
        }
        if let Some(s) = &coop.show {
            for v in [i64::from(s.health), s.hurt_at, s.trick as i64, s.since, s.until, i64::from(s.pos.x * 1_000 + s.pos.y), s.under as i64, i64::from(s.swaps), i64::from(s.found)] {
                out(v);
            }
            s.hats.iter().for_each(|h| out(i64::from(h.to.x * 1_000 + h.to.y) + h.until * 100_000));
        }
    }
}
