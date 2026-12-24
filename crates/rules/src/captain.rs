//! The captain of Skull Cove fights like any other player, but he knows his ship: he swings on its ropes to wherever
//! he is not expected, most of all when he is shut in somewhere, and has his guns fire broadsides across the deck. And
//! what the raiders on the second railway of the Midnight Express do.

use crate::{Area, Dir, Pos, Sound, StrikeKind, TICK_MS, Tile, World, maps::Threat, player::Player};

/// How long he is in the air, and how long he stays on the ground after that.
pub const SWINGS_MS: i64 = 1_150;
const AGAIN_MS: i64 = 8_500;
const AGAIN_ANGRY_MS: i64 = 5_000;
/// So long he puts up with being in the same corner.
const BORED_MS: i64 = 2_600;
const HARDLY_MS: i64 = 2_200;
/// Whoever is next to where he lands.
const LANDS: i32 = 16;
/// Between the balls of a broadside.
const ROLLS_MS: i64 = 170;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Captain {
    /// Where he swings to, and since when.
    pub swing: Option<(Pos, i64)>,
    swings_at: i64,
    fires_at: i64,
    /// Where he has been for how long, more or less.
    place: (Pos, i64),
}

impl Captain {
    pub(crate) fn new(at: Pos, now: i64) -> Self {
        Captain { swing: None, swings_at: now + AGAIN_MS, fires_at: now + 11_000, place: (at, now) }
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        self.swing.iter_mut().for_each(|(_, since)| *since += by);
        [&mut self.swings_at, &mut self.fires_at, &mut self.place.1].into_iter().for_each(|t| *t += by);
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        [self.swing.map_or(-1, |(to, since)| since * 1_000 + i64::from(to.x * 30 + to.y)), self.swings_at, self.fires_at, self.place.1].into_iter().for_each(out);
    }
}

impl World {
    pub fn captain(&self) -> Option<&Captain> {
        self.coop.as_ref()?.captain.as_ref()
    }

    pub(crate) fn update_captain(&mut self) {
        if self.are_foes_held() {
            return;
        }
        let Some(mut captain) = self.coop.as_mut().and_then(|c| c.captain.take()) else { return };
        if self.boss().is_some_and(|b| b.is_alive() && !b.is_frozen(self.now)) {
            self.lead(&mut captain);
        }
        self.coop.iter_mut().for_each(|c| c.captain = Some(captain.clone()));
    }

    fn lead(&mut self, captain: &mut Captain) {
        let (now, i) = (self.now, self.players.len() - 1);
        let here = self.players[i].pos;
        let is_angry = self.players[i].health * 2 <= self.players[i].max_health;
        if let Some((to, since)) = captain.swing {
            if now >= since + SWINGS_MS {
                self.land_captain(i, to);
                captain.swing = None;
                captain.place = (to, now);
            }
            return;
        }
        if here.distance(captain.place.0) > 2 {
            captain.place = (here, now);
        }
        let is_burning = |p: Pos| self.bombs.iter().any(|b| self.blast(b.pos, self.players[b.owner].power).iter().any(|(at, _)| *at == p));
        let last = captain.swings_at - if is_angry { AGAIN_ANGRY_MS } else { AGAIN_MS };
        let is_shut_in = now >= last + HARDLY_MS && (now >= captain.place.1 + BORED_MS || is_burning(here) && self.room_around(here) < 6);
        if now >= captain.swings_at || is_shut_in && now % 100 == 0 {
            let people: Vec<Pos> = self.people_alive();
            let is_good = |p: Pos| self.is_walkable(p) && p.distance(here) >= 4 && !is_burning(p) && self.room_around(p) >= 6 && !self.has_npc(p) && !self.has_player(p);
            let near = |p: Pos| people.iter().map(|q| q.distance(p)).min().unwrap_or(9);
            let spots: Vec<Pos> = self.squares().map(|(p, _)| p).filter(|p| is_good(*p) && (1..=4).contains(&near(*p))).collect();
            if spots.is_empty() {
                return;
            }
            let to = spots[self.rng.below(spots.len() as u32) as usize];
            captain.swing = Some((to, now));
            captain.swings_at = now + SWINGS_MS + if is_angry { AGAIN_ANGRY_MS } else { AGAIN_MS };
            self.players[i].safe_until = now + SWINGS_MS + TICK_MS;
            self.sound(Sound::CaptainSwings);
            return;
        }
        if now >= captain.fires_at {
            captain.fires_at = now + if is_angry { 7_500 } else { 11_500 };
            self.fire_broadside(is_angry);
        }
    }

    fn people_alive(&self) -> Vec<Pos> {
        self.players.iter().filter(|p| p.is_alive() && !p.is_boss()).map(|p| p.pos).collect()
    }
    /// How many tiles one can get to from there in a few steps.
    fn room_around(&self, from: Pos) -> usize {
        let mut found = vec![from];
        let mut k = 0;
        while k < found.len() && found.len() < 12 {
            for next in Dir::ALL.map(|d| found[k] + d) {
                if self.is_walkable(next) && !found.contains(&next) {
                    found.push(next);
                }
            }
            k += 1;
        }
        found.len()
    }

    /// Both feet first. Whatever lies there rolls away.
    fn land_captain(&mut self, i: usize, to: Pos) {
        self.players[i].land_at(to, self.now);
        self.sound(Sound::JackPunches);
        for way in Dir::ALL {
            self.blow_away(to + way, way);
            for k in 0..i {
                if self.players[k].is_alive() && self.players[k].pos == to + way {
                    self.harm_from(k, LANDS, Some(way));
                }
            }
        }
        for k in 0..i {
            if self.players[k].is_alive() && self.players[k].pos == to {
                self.harm_from(k, LANDS, None);
            }
        }
    }

    /// Every other tile of a row or a column, one after the other, so that there is room between them.
    fn fire_broadside(&mut self, is_angry: bool) {
        let people = self.people_alive();
        if people.is_empty() {
            return;
        }
        let who = people[self.rng.below(people.len() as u32) as usize];
        let (is_row, is_back) = (self.rng.below(2) == 0, self.rng.below(2) == 0);
        let count = if is_angry { 5 } else { 4 };
        for k in 0..count {
            let by = (2 * k - (count - 1)) * if is_back { -1 } else { 1 };
            let at = if is_row { Pos::new(who.x + by, who.y) } else { Pos::new(who.x, who.y + by) };
            if self.is_on_board(at) && self.square(at).is_some_and(|s| s.tile != Tile::Barrier) {
                self.announce_later(StrikeKind::Cannonball, Area { from: at, to: at }, Dir::Down, i64::from(k) * ROLLS_MS);
            }
        }
    }

    // --- The second railway ------------------------------------------------------------------------

    /// Bullets that sweep along the train, or dynamite.
    pub(crate) fn raiders_attack(&mut self, who: Pos) -> i64 {
        let people = self.people_alive();
        if self.rng.below(2) == 0 {
            let way = if self.rng.below(2) == 0 { 1 } else { -1 };
            for k in 0..4 {
                let x = who.x + way * (3 * k - 4);
                if (0..self.width).contains(&x) {
                    let area = Area::new((x - 1).max(0), 0, (x + 1).min(self.width - 1), self.height - 1);
                    self.announce_later(StrikeKind::Volley, area, Dir::Down, i64::from(k) * 420);
                }
            }
        } else {
            for k in 0..(1 + people.len() as i32 / 2).clamp(2, 4) {
                let near = people[(k as usize + self.rng.below(2) as usize) % people.len()];
                let at = Pos::new(near.x + self.rng.below(3) as i32 - 1, near.y + self.rng.below(3) as i32 - 1);
                if self.is_on_board(at) && self.square(at).is_some_and(|s| s.tile != Tile::Barrier) {
                    self.announce_later(StrikeKind::Dynamite, Area { from: at, to: at }, Dir::Down, i64::from(k) * 260);
                }
            }
        }
        (6_400 - 400 * people.len() as i64).max(3_400)
    }
}

impl Player {
    fn land_at(&mut self, place: Pos, now: i64) {
        let (spawn, frozen) = (self.spawn, self.frozen_until);
        self.move_to(place, now);
        (self.spawn, self.frozen_until) = (spawn, frozen);
    }
}

/// Whether he is there at all.
pub(crate) fn has_captain(threat: Threat) -> bool {
    threat == Threat::Tentacles
}
