//! The jack-in-the-box that is the boss of the toy box. It rattles below one of the hatches, jumps out of it, and hits
//! people with a boxing glove on a spring. Only while it is out can anybody hurt it, and then it does not stay for long.

use crate::{
    Area, Dir, Offset, Pos, Sound, StrikeKind, Terrain, Tile, World,
    beast::{ahead, body},
};

/// How long it is out, and how long nothing is to be seen of it. It hurries when there is not much left of it.
const OUT_MS: i64 = 8_600;
const HIDES_MS: [i64; 2] = [2_100, 1_200];
/// From one attack to the next.
const ATTACKS_MS: [i64; 2] = [2_300, 1_650];
/// How long it takes to get back in.
pub const DUCKS_MS: i64 = 500;
/// How far the glove gets.
const REACH: i32 = 9;
/// What happens to whoever is that close, and how often.
const SHOVE: i32 = 9;
const SHOVES_MS: i64 = 450;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Act {
    Hides,
    /// Everybody can hear where it will be.
    Rattles,
    Out,
    Ducks,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Jack {
    /// The middle of the hatch it is below, or has come out of.
    pub pos: Pos,
    /// Another one that rattles as well.
    pub decoy: Option<Pos>,
    pub facing: Dir,
    pub health: i32,
    pub max_health: i32,
    pub hurt_at: i64,
    pub act: Act,
    pub since: i64,
    pub until: i64,
    next_attack: i64,
    /// What it had when it came out.
    before: i32,
}

impl Jack {
    pub(crate) fn new(pos: Pos, people: i32, now: i64) -> Self {
        let health = 205 + 65 * people;
        Jack { pos, decoy: None, facing: Dir::Down, health, max_health: health, hurt_at: -10_000, act: Act::Hides, since: now, until: now + 3_500, next_attack: now, before: health }
    }
    pub fn body(&self) -> Area {
        body(self.pos)
    }
    pub fn is_out(&self) -> bool {
        self.act == Act::Out
    }
    pub fn is_angry(&self) -> bool {
        self.health * 2 <= self.max_health
    }
    pub(crate) fn shift_times(&mut self, by: i64) {
        [&mut self.hurt_at, &mut self.since, &mut self.until, &mut self.next_attack].into_iter().for_each(|t| *t += by);
    }
    fn act(&mut self, act: Act, now: i64, ms: i64) {
        (self.act, self.since, self.until) = (act, now, now + ms);
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        for v in [self.pos.x as i64, self.pos.y as i64, self.facing as i64, self.health as i64, self.hurt_at, self.act as i64, self.since, self.until, self.next_attack] {
            out(v);
        }
    }
}

impl World {
    fn jack(&self) -> Option<&Jack> {
        self.coop.as_ref()?.jack.as_ref()
    }

    pub(crate) fn update_jack(&mut self) {
        if self.are_foes_held() {
            return;
        }
        let Some(mut jack) = self.coop.as_mut().and_then(|c| c.jack.take()) else { return };
        self.move_jack(&mut jack);
        self.coop.iter_mut().for_each(|c| c.jack = Some(jack.clone()));
    }

    fn move_jack(&mut self, j: &mut Jack) {
        let (now, mood) = (self.now, usize::from(j.is_angry()));
        if j.act == Act::Out {
            // Whoever hits it hard enough gets rid of it sooner, but not of all of it.
            let has_enough = j.before - j.health >= j.max_health / 4;
            if has_enough || now >= j.until {
                j.act(Act::Ducks, now, DUCKS_MS);
            } else if now >= j.next_attack {
                self.attack_from_box(j);
                j.next_attack = now + ATTACKS_MS[mood];
            }
            if now % SHOVES_MS == 0 {
                for i in 0..self.players.len() {
                    if self.players[i].is_alive() && j.body().has(self.players[i].pos) {
                        self.harm_from(i, SHOVE, Some(j.facing));
                    }
                }
            }
            return;
        }
        if now < j.until {
            return;
        }
        match j.act {
            Act::Hides => {
                self.choose_hatch(j);
                j.act(Act::Rattles, now, StrikeKind::Pop.warns());
                for hatch in std::iter::once(j.pos).chain(j.decoy) {
                    self.announce(if hatch == j.pos { StrikeKind::Pop } else { StrikeKind::Rattle }, body(hatch), Dir::Up);
                }
            }
            Act::Rattles => {
                j.act(Act::Out, now, OUT_MS);
                (j.before, j.next_attack, j.decoy) = (j.health, now + ATTACKS_MS[mood] / 2, None);
            }
            Act::Ducks => j.act(Act::Hides, now, HIDES_MS[mood]),
            Act::Out => {}
        }
    }

    /// Never the same one twice, and one close to somebody.
    fn choose_hatch(&mut self, j: &mut Jack) {
        let Some(coop) = &self.coop else { return };
        let mut all: Vec<Pos> = coop.map().all('H').filter(|p| *p != j.pos).collect();
        let gap = |p: &Pos| self.players.iter().filter(|q| q.is_alive()).map(|q| q.pos.distance(*p)).min().unwrap_or(0);
        all.sort_by_key(gap);
        let i = self.rng.below(all.len().min(3) as u32) as usize;
        let Some(pos) = all.get(i).copied() else { return };
        all.remove(i);
        j.pos = pos;
        j.decoy = if j.is_angry() { all.first().copied() } else { None };
        j.facing = Dir::Down;
    }

    /// The glove for whoever is in line with it, and balls for everybody else.
    fn attack_from_box(&mut self, j: &mut Jack) {
        let people: Vec<Pos> = self.players.iter().filter(|p| p.is_alive() && !p.is_boss()).map(|p| p.pos).collect();
        if people.is_empty() {
            return;
        }
        let run = |world: &World, dir: Dir| (2..=REACH).take_while(|k| ahead(j.pos, dir, *k, *k).tiles().any(|p| world.square(p).is_some_and(|s| !s.is_outside && s.terrain != Terrain::Rock))).count() as i32;
        let lanes: Vec<(usize, Dir, i32)> = Dir::ALL.into_iter().map(|d| (d, run(self, d))).filter(|(_, n)| *n > 0)
            .map(|(d, n)| (people.iter().filter(|p| ahead(j.pos, d, 2, 1 + n).has(**p)).count(), d, n)).collect();
        if let Some((_, dir, n)) = lanes.into_iter().filter(|(count, ..)| *count > 0).max_by_key(|(count, dir, _)| (*count, *dir as usize)) {
            j.facing = dir;
            return self.announce(StrikeKind::Punch, ahead(j.pos, dir, 2, 1 + n), dir);
        }
        for k in 0..if j.is_angry() { 3 } else { 2 } {
            let who = people[self.rng.below(people.len() as u32) as usize];
            let off = |rng: &mut crate::Rng| if k == 0 { rng.below(2) as i32 - 1 } else { rng.below(7) as i32 - 3 };
            let from = Pos::new((who.x + off(&mut self.rng)).clamp(0, self.width - 2), (who.y + off(&mut self.rng)).clamp(0, self.height - 2));
            self.announce(StrikeKind::ToyBall, Area { from, to: Pos::new(from.x + 1, from.y + 1) }, Dir::Down);
        }
    }

    /// Like the beast, once at a time, however many of its tiles are hit.
    pub(crate) fn hurt_jack(&mut self, is_hit: &impl Fn(Pos, Offset) -> bool, amount: i32) {
        let now = self.now;
        let Some(j) = self.coop.as_mut().and_then(|c| c.jack.as_mut()) else { return };
        if !j.is_out() || j.hurt_at == now || j.health <= 0 || !j.body().tiles().any(|p| is_hit(p, Offset::default())) {
            return;
        }
        j.health = (j.health - amount).max(0);
        j.hurt_at = now;
        self.sound(Sound::JackHurt);
    }
    pub(crate) fn touches_jack(&self, here: Offset) -> bool {
        self.jack().is_some_and(|j| j.is_out() && j.body().tiles().any(|p| crate::smooth::close(here, crate::smooth::spot(p, Offset::default()))))
    }

    /// Nothing can be left on a hatch when it opens.
    pub(crate) fn clear_hatch(&mut self, p: Pos) {
        self.set_off(self.square(p).and_then(|s| s.bomb));
        if self.square(p).is_some_and(|s| s.tile == Tile::Hammered) {
            self.square_mut(p).tile = Tile::Empty;
        }
    }
}
