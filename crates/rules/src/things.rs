//! What stands on a tile and has health: the eggs of the aliens, and the mommet.

use crate::{Item, ItemKind, Offset, Pos, Sound, Terrain, Tile, World, smooth::spot};

/// How much of the damage to a mommet gets to somebody, in percent. All of it counts for the mommet itself.
const SHARE: i32 = 40;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ThingKind {
    /// A facehugger comes out of it.
    Egg,
    /// Whatever hurts it hurts somebody else as well.
    Mommet,
    /// Has to be hit on some co-op stages, and stays where it is. See maps.rs.
    Target,
    /// Sends light another way. Whatever hits it turns it. See temple.rs.
    Mirror,
    /// Shines for a while once it has been hit.
    Crystal,
    /// A signal fire, an engine of the airship, and a lightning rod. See harbor.rs.
    Fire,
    Engine,
    Rod,
}

impl ThingKind {
    pub const fn health(self) -> i32 {
        match self {
            ThingKind::Egg => 12,
            // A player and a quarter.
            ThingKind::Mommet => 125,
            ThingKind::Engine => crate::ENGINE,
            ThingKind::Target | ThingKind::Mirror | ThingKind::Crystal | ThingKind::Fire | ThingKind::Rod => 1,
        }
    }
    /// Nothing gets rid of it, and no fire gets past it, as with a barrier.
    pub const fn is_fixed(self) -> bool {
        !matches!(self, ThingKind::Egg | ThingKind::Mommet)
    }
    const fn lasts(self) -> i64 {
        match self {
            ThingKind::Egg => 12_000,
            ThingKind::Mommet => 8_000,
            _ => i64::MAX / 4,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Thing {
    pub id: u32,
    pub kind: ThingKind,
    pub pos: Pos,
    pub health: i32,
    pub since: i64,
    /// When it hatches or is gone.
    pub until: i64,
    /// Who put it there.
    pub owner: Option<usize>,
    /// When a target was hit, unless it waits for that. For a mirror, when it was turned. For an engine, when it stopped.
    pub hit_at: Option<i64>,
    /// How a mirror stands, and whether the light would get further if it stood the other way.
    pub is_turned: bool,
    pub(crate) is_wrong: bool,
    /// Damage that is not enough yet to be passed on, in hundredths.
    pub(crate) owed: i32,
}

impl Thing {
    /// How much of its time has passed, from 0 to 1.
    pub fn age(&self, now: i64) -> f32 {
        ((now - self.since) as f32 / (self.until - self.since) as f32).clamp(0.0, 1.0)
    }
    /// How much of the work it takes to get an engine going again is done, from 0 to 1.
    pub fn mended(&self) -> f32 {
        if self.kind == ThingKind::Engine { self.owed as f32 / crate::MENDS_MS as f32 } else { 0.0 }
    }
    /// Whether somebody still has to hit it.
    pub fn is_waiting_target(&self) -> bool {
        match self.kind {
            ThingKind::Target | ThingKind::Crystal | ThingKind::Fire => self.hit_at.is_none(),
            ThingKind::Mirror => self.is_wrong,
            _ => false,
        }
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        for v in [
            self.id as i64, self.kind as i64, self.pos.x as i64, self.pos.y as i64, self.health as i64, self.since, self.until,
            self.owner.map_or(-1, |o| o as i64), self.owed as i64 + self.hit_at.unwrap_or(0) * 100,
        ] {
            out(v);
        }
    }
}

impl World {
    pub(crate) fn has_thing(&self, pos: Pos) -> bool {
        self.things.iter().any(|t| t.pos == pos) || self.has_turtle(pos)
    }

    pub(crate) fn has_fixture(&self, pos: Pos) -> bool {
        self.things.iter().any(|t| t.pos == pos && t.kind.is_fixed())
    }

    /// Whether something stands there that nothing can break.
    pub fn is_permanent(&self, pos: Pos) -> bool {
        self.square(pos).is_some_and(|s| !s.is_outside && s.tile == Tile::Barrier && s.terrain != Terrain::Deep) || self.has_fixture(pos)
    }

    pub(crate) fn put_thing(&mut self, kind: ThingKind, pos: Pos, owner: Option<usize>) {
        self.next_npc_id += 1;
        let (id, now) = (self.next_npc_id, self.now);
        self.things.push(Thing { id, kind, pos, health: kind.health(), since: now, until: now + kind.lasts(), owner, hit_at: None, is_turned: false, is_wrong: false, owed: 0 });
    }

    /// A block on this tile is gone. Once in a while there is an egg in it, and nothing else.
    pub(crate) fn maybe_lay_egg(&mut self, tile: usize) {
        let inside = self.squares[tile].item.kind;
        // Whoever is dead waits for that one.
        if inside.is_precious() || inside == ItemKind::Resurrection || !self.rates.has_egg(self.level, self.experiments, &mut self.rng) {
            return;
        }
        let pos = Pos::new(tile as i32 / self.height, tile as i32 % self.height);
        self.squares[tile].item = Item::new(ItemKind::None, self.now);
        self.put_thing(ThingKind::Egg, pos, None);
        self.sound(Sound::EggLaid);
    }

    /// Puts it where the player stands, or in front of them if there is a bomb already.
    pub(crate) fn place_mommet(&mut self, i: usize) -> bool {
        let p = &self.players[i];
        let ahead = p.pos + p.facing;
        let pos = if !self.has_bomb(p.pos) && !self.has_thing(p.pos) {
            p.pos
        } else if self.is_walkable(ahead) {
            ahead
        } else {
            return false;
        };
        self.players[i].item.charges -= 1;
        self.put_thing(ThingKind::Mommet, pos, Some(i));
        self.sound(Sound::MommetPlaced);
        true
    }

    /// Damages whatever stands on this tile.
    pub(crate) fn hurt_things(&mut self, pos: Pos, amount: i32) {
        self.hurt_things_at(|at, _| at == pos, amount);
    }

    pub(crate) fn hurt_things_at(&mut self, is_hit: impl Fn(Pos, Offset) -> bool, amount: i32) {
        for k in 0..self.things.len() {
            let t = &mut self.things[k];
            if t.health <= 0 || !is_hit(t.pos, Offset::default()) {
                continue;
            }
            match t.kind {
                ThingKind::Target => self.hit_target(k),
                ThingKind::Mirror => self.turn_mirror(k),
                ThingKind::Crystal => self.light_crystal(k),
                ThingKind::Fire => self.light_fire(k),
                ThingKind::Egg | ThingKind::Mommet | ThingKind::Engine | ThingKind::Rod => {}
            }
            let t = &mut self.things[k];
            if !matches!(t.kind, ThingKind::Egg | ThingKind::Mommet) {
                continue;
            }
            let taken = amount.min(t.health);
            t.health -= taken;
            let (kind, is_gone, owner, pos) = (t.kind, t.health <= 0, t.owner, t.pos);
            match kind {
                ThingKind::Egg => self.sound(if is_gone { Sound::AlienDies } else { Sound::AlienHurt }),
                ThingKind::Mommet => {
                    t.owed += taken * SHARE;
                    let passed_on = t.owed / 100;
                    t.owed %= 100;
                    if is_gone {
                        self.sound(Sound::MommetGone);
                    }
                    if passed_on > 0 && let Some(victim) = self.nearest_player(pos, |i| Some(i) != owner) {
                        self.harm(victim, passed_on);
                    }
                }
                _ => {}
            }
        }
        self.things.retain(|t| t.health > 0);
    }

    /// The closest living player that `counts`.
    pub(crate) fn nearest_player(&self, pos: Pos, counts: impl Fn(usize) -> bool) -> Option<usize> {
        let here = spot(pos, Offset::default());
        let far = |i: &usize| {
            let p = &self.players[*i];
            let there = spot(p.pos, p.offset);
            (there.x - here.x).abs() + (there.y - here.y).abs()
        };
        (0..self.players.len()).filter(|i| self.players[*i].is_alive() && counts(*i)).min_by_key(far)
    }

    pub(crate) fn update_things(&mut self) {
        let now = self.now;
        while let Some(k) = self.things.iter().position(|t| now >= t.until) {
            let thing = self.things.remove(k);
            match thing.kind {
                ThingKind::Egg => self.hatch_egg(thing.pos),
                ThingKind::Mommet => self.sound(Sound::MommetGone),
                _ => {}
            }
        }
    }
}
