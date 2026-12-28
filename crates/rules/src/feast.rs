//! A feast: one player is a glutton for a while, a ball with a very large mouth, and all others are imps.
//!
//! Imps catch the glutton, unless it has just eaten a chili. Then they are afraid, and it eats them. Whoever is
//! caught or eaten is dead at once.
//!
//! The round itself is put aside, with everything on the board, and comes back as it was. Only health stays as it
//! is when the feast ends, and whoever has died meanwhile is dead.

use crate::{Event, Floor, Item, ItemKind, Offset, PlayerInput, Pos, Sound, TICK_MS, Tile, World};

/// Everybody stands still so long before it begins, and when the round goes on.
const READY_MS: i64 = 1_200;
/// Then nobody is caught for a moment, as an imp may have been right beside the glutton.
const TRUCE_MS: i64 = 1_500;
/// How long the imps are afraid.
const SCARED_MS: i64 = 5_000;
/// Milliseconds per tile: the usual speed, and that with one pair of rollerskates, which only imps that are afraid
/// do not have.
const SLOW: i64 = 200;
const FAST: i64 = 180;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Morsel {
    Candy,
    /// Makes imps afraid.
    Chili,
}

impl Morsel {
    fn food(self) -> i32 {
        match self {
            Morsel::Candy => 1,
            Morsel::Chili => 5,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Feast {
    /// Who that is.
    pub glutton: usize,
    pub since: i64,
    pub until: i64,
    /// Until when the imps can be eaten.
    pub scared_until: i64,
    /// How much has been eaten.
    pub eaten: u32,
    /// The round as it was.
    pub(crate) saved: World,
}

impl Feast {
    /// How long it lasts.
    pub const LASTS_MS: i64 = 15_000;

    pub fn is_scary(&self, now: i64) -> bool {
        now < self.scared_until
    }
    /// Nobody is caught yet.
    pub fn is_truce(&self, now: i64) -> bool {
        now < self.since + TRUCE_MS
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        for t in [&mut self.since, &mut self.until, &mut self.scared_until] {
            *t += by;
        }
    }
}

impl World {
    /// Starts it at the end of a step, if somebody has picked it up during that.
    pub(crate) fn begin_feast(&mut self) {
        let Some(glutton) = self.next_feast.take() else { return };
        if !self.players[glutton].is_human() || self.alive() < 2 || self.is_howling() {
            return;
        }
        let mut saved = self.clone();
        saved.events.clear();
        let now = self.now;
        // Fuses are quiet meanwhile.
        let fuses: Vec<Event> = self.bombs.iter().map(|b| Event::FuseOut(b.id)).collect();
        self.events.extend(fuses);
        let (right, top) = (self.width - 1, self.height - 1);
        for i in 0..self.squares.len() {
            let pos = Pos::new(i as i32 / self.height, i as i32 % self.height);
            let is_corner = [0, right].contains(&pos.x) && [0, top].contains(&pos.y);
            let sq = &mut self.squares[i];
            if sq.tile != Tile::Barrier {
                let was_full = sq.tile != Tile::Empty || sq.item.kind != ItemKind::None;
                let is_open = sq.floor != Floor::Hole;
                sq.morsel = if is_corner && is_open { Some(Morsel::Chili) } else { was_full.then_some(Morsel::Candy) };
                sq.tile = Tile::Empty;
            }
            sq.item = Item::new(ItemKind::None, now);
            (sq.floor, sq.gives_way) = (Floor::Whole, 0);
            (sq.banana_peel, sq.has_eyes) = (false, false);
            sq.put_out();
        }
        self.eyes = 0;
        self.bombs.clear();
        self.rockets.clear();
        self.explosions.clear();
        self.npcs.clear();
        self.things.clear();
        self.sprays.clear();
        (self.angel, self.quake, self.wolf, self.stopwatch) = (None, None, None, None);
        for p in &mut self.players {
            p.become_plain(now);
        }
        let until = now + Feast::LASTS_MS;
        self.feast = Some(Box::new(Feast { glutton, since: now, until, scared_until: now, eaten: 0, saved }));
        self.pause = READY_MS;
        self.sound(Sound::FeastBegins);
    }

    pub(crate) fn update_feast(&mut self, inputs: &[PlayerInput]) {
        let Some(mut mode) = self.feast.take() else { return };
        let (now, glutton) = (self.now, mode.glutton);
        // Walking has to know who is who.
        self.feast = Some(mode);
        for i in 0..self.players.len() {
            if self.players[i].is_alive() {
                self.only_walk(i, inputs.get(i).unwrap_or(&PlayerInput::default()));
            }
        }
        mode = self.feast.take().expect("just put there");

        let pos = self.players[glutton].pos;
        if let Some(morsel) = self.square_mut(pos).morsel.take() {
            self.players[glutton].heal(morsel.food());
            mode.eaten += 1;
            if morsel == Morsel::Chili {
                mode.scared_until = now + SCARED_MS;
            }
            self.sound(if morsel == Morsel::Chili { Sound::ChiliEaten } else { Sound::CandyEaten });
        }
        let near: Vec<usize> = (0..self.players.len()).filter(|i| *i != glutton && self.players[*i].is_alive() && self.touching(glutton, *i)).collect();
        if mode.is_scary(now) {
            for i in near {
                self.players[i].health = 0;
                self.sound(Sound::ImpEaten);
            }
        } else if !near.is_empty() && !mode.is_truce(now) {
            self.players[glutton].health = 0;
            self.sound(Sound::GluttonCaught);
        }
        self.feast = Some(mode);

        let is_done = self.feast.as_ref().is_some_and(|m| now >= m.until);
        if is_done || !self.players[glutton].is_alive() || self.alive() < 2 {
            self.end_feast();
        }
    }

    /// Everything is back where it was.
    fn end_feast(&mut self) {
        let Some(mode) = self.feast.take() else { return };
        let mut back = mode.saved;
        back.shift_all(self.now - back.now);
        back.now = self.now;
        back.rng = self.rng.clone();
        back.tally = self.tally.clone();
        back.events = std::mem::take(&mut self.events);
        back.pause = READY_MS;
        back.sound(Sound::FeastEnds);
        let burning = back.bombs.iter().filter(|b| b.explodes_at.is_some()).map(|b| Event::FuseLit(b.id));
        back.events.extend(burning);
        let health: Vec<i32> = self.players.iter().map(|p| p.health).collect();
        *self = back;
        for (i, health) in health.into_iter().enumerate() {
            if health > 0 {
                self.players[i].health = health;
            } else if self.players[i].is_alive() {
                self.die(i);
            }
        }
    }

    /// Milliseconds per tile of this player, right now.
    pub(crate) fn delay_of(&self, i: usize) -> i64 {
        if let Some(mode) = &self.feast {
            return if i != mode.glutton && mode.is_scary(self.now) { SLOW } else { FAST };
        }
        let p = &self.players[i];
        p.undead.map_or_else(|| crate::step_delay(p.speed_ups), |u| u.delay)
    }

    /// The round that waits until the feast is over.
    pub(crate) fn write_feast(&self, out: &mut impl FnMut(i64)) {
        let Some(m) = &self.feast else { return out(-1) };
        for v in [m.glutton as i64, m.since, m.until, m.scared_until, m.eaten as i64] {
            out(v);
        }
        self.squares.iter().for_each(|s| out(s.morsel.map_or(-1, |p| p as i64)));
        out(m.saved.checksum() as i64);
    }
}

impl crate::Player {
    /// Without anything that could make a difference as a glutton or as an imp.
    fn become_plain(&mut self, now: i64) {
        self.item = Item::new(ItemKind::None, now);
        (self.has_angel, self.iced, self.kick) = (false, false, 0);
        (self.sick_since, self.slipping, self.claws, self.dash) = (None, None, None, None);
        (self.undead, self.alien, self.ghostly_until) = (None, None, now);
        (self.frozen_until, self.next_move, self.tapped, self.trail) = (now, now, None, None);
        if !self.is_alive() {
            self.offset = Offset::default();
        }
    }
}

const _: () = assert!(Feast::LASTS_MS % TICK_MS == 0 && READY_MS % TICK_MS == 0);
