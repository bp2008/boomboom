//! Something that everybody has to look after for a while, like a nest that raptors want to plunder. If it is still
//! there when the time is over, the way on opens.

use crate::{Area, Coop, Npc, Pos, Sound, Terrain, Tile, World, maps::Goal};

/// Whoever gets this close to one of them is what it goes for instead.
const ANNOYING: i32 = 2;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ward {
    pub area: Area,
    pub health: i32,
    pub max_health: i32,
    pub hurt_at: i64,
}

impl Ward {
    pub(crate) fn new(area: Area, people: i32) -> Self {
        let health = 360 + 30 * people;
        Ward { area, health, max_health: health, hurt_at: -10_000 }
    }
}

impl Coop {
    /// What has to be looked after, as long as that is not over.
    pub fn ward(&self) -> Option<&Ward> {
        self.ward.as_ref().filter(|w| matches!(self.goal(), Goal::Guard | Goal::Escort) && self.opened.is_none() && w.health > 0)
    }
}

impl World {
    /// The tile from where this one gets at what the players look after, unless it is after one of them. Not all of
    /// them go there, or nobody would have to be afraid.
    pub(crate) fn raids(&self, n: &Npc, crowd: &[(u32, Pos)]) -> Option<Pos> {
        let ward = self.coop.as_ref()?.ward()?;
        let is_annoyed = self.players.iter().any(|p| p.is_alive() && p.pos.distance(n.pos) <= ANNOYING);
        if n.id % 4 == 3 || is_annoyed && ward.area.distance(n.pos) > 1 {
            return None;
        }
        let is_taken = |p: Pos| crowd.iter().any(|(other, at)| *other != n.id && *at == p);
        let is_open = |p: &Pos| self.square(*p).is_some_and(|s| s.tile != Tile::Barrier && s.terrain == Terrain::Land) && !is_taken(*p);
        let area = ward.area;
        let ring = Area::new(area.from.x - 1, area.from.y - 1, area.to.x + 1, area.to.y + 1);
        ring.tiles().filter(|p| area.distance(*p) == 1 && is_open(p)).min_by_key(|p| p.distance(n.pos))
    }

    pub(crate) fn plunder(&mut self, damage: i32) {
        let now = self.now;
        let Some(ward) = self.coop.as_mut().and_then(|c| c.ward.as_mut()) else { return };
        ward.health = (ward.health - damage).max(0);
        ward.hurt_at = now;
        self.sound(if self.turtle().is_some() { Sound::TurtleHurt } else { Sound::NestHurt });
    }
}
