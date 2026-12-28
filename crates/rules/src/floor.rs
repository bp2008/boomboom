//! Holes. A bunker buster leaves one where it goes off, and cracks all around it. Cracked ground breaks when
//! something explodes on it, or a moment after somebody has stepped on it. Players who fall are hurt a little and
//! come out where they started. Everything else is gone.

use crate::{Dir, Event, Item, ItemKind, NpcKind, Offset, Pos, Sound, Tile, World};

/// Somebody on cracked ground has so long to get off it.
const GIVES_WAY_MS: i64 = 900;
/// What a fall costs, and how long it takes until they can walk on.
const FALL_DAMAGE: i32 = 10;
pub const FALL_MS: i64 = 400;
/// Nothing falls until it is this close to the middle of a hole, in both directions. On the edge of the tile, it
/// looks as if it only touched the hole.
const EDGE: i32 = crate::TILE / 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Floor {
    #[default]
    Whole,
    Cracked,
    Hole,
}

fn is_near_middle(offset: Offset) -> bool {
    offset.x.abs().max(offset.y.abs()) <= EDGE
}

impl World {
    /// A bomb goes through the floor.
    pub(crate) fn dig(&mut self, pos: Pos) {
        if self.square(pos).is_some_and(|s| s.is_fixed) {
            return;
        }
        self.break_floor(pos);
        for dir in Dir::ALL {
            let at = pos + dir;
            let Some(sq) = self.square(at) else { continue };
            match (sq.tile, sq.floor) {
                _ if sq.is_fixed => {}
                (Tile::Barrier, _) | (_, Floor::Hole) => {}
                (Tile::Empty, Floor::Cracked) => self.break_floor(at),
                _ => self.square_mut(at).floor = Floor::Cracked,
            }
        }
    }

    /// Everything that lies there is gone, except for what nothing can destroy.
    pub(crate) fn break_floor(&mut self, pos: Pos) {
        let now = self.now;
        let sq = self.square_mut(pos);
        (sq.floor, sq.gives_way, sq.banana_peel) = (Floor::Hole, 0, false);
        let item = std::mem::replace(&mut sq.item, Item::new(ItemKind::None, now));
        if item.kind == ItemKind::WerewolfHead {
            self.drop_head(pos);
        }
        self.sound(Sound::FloorBreaks);
    }

    /// Lets ground give way, and whatever is above a hole fall into it.
    pub(crate) fn update_floor(&mut self) {
        let now = self.now;
        if self.squares.iter().all(|s| s.floor == Floor::Whole) {
            return;
        }
        for i in 0..self.squares.len() {
            let sq = &self.squares[i];
            if sq.floor != Floor::Cracked || sq.tile != Tile::Empty {
                continue;
            }
            let pos = Pos::new(i as i32 / self.height, i as i32 % self.height);
            if sq.gives_way > 0 {
                if now >= sq.gives_way {
                    self.break_floor(pos);
                }
            } else if (0..self.players.len()).any(|i| self.players[i].pos == pos && self.players[i].is_alive() && !self.players[i].has_angel && self.is_well_on(i)) {
                self.squares[i].gives_way = now + GIVES_WAY_MS;
                self.sound(Sound::FloorCracks);
            }
        }

        for i in 0..self.players.len() {
            let p = &self.players[i];
            // Angels fly, and whoever dashes is over it before they fall.
            if !p.is_alive() || p.has_angel || p.dash.is_some() || p.is_rising(now) || !self.is_hole(p.pos) || !self.is_well_on(i) {
                continue;
            }
            let hole = p.pos;
            if self.waits_for(i) {
                continue;
            }
            self.sound(Sound::Fall);
            self.harm(i, FALL_DAMAGE);
            // If this is how they became a zombie, they have climbed out beside it already.
            if self.players[i].pos != hole {
                continue;
            }
            if self.players[i].is_alive() {
                self.land(i, self.players[i].spawn);
                self.players[i].freeze(now, FALL_MS);
                self.players[i].slipping = None;
            }
            self.players[i].fell = Some((now, hole));
        }
        let mut i = 0;
        while i < self.bombs.len() {
            let b = &self.bombs[i];
            if self.is_hole(b.pos) && is_near_middle(b.offset) {
                let bomb = self.bombs.remove(i);
                self.release_bomb(bomb.id, bomb.pos);
                self.events.push(Event::FuseOut(bomb.id));
                self.sound(Sound::Fall);
            } else {
                i += 1;
            }
        }
        // Zombies do not look where they go. The others climb, or know better.
        let falls: Vec<bool> = self.npcs.iter().map(|n| n.kind == NpcKind::Zombie && !n.is_rising(now) && self.is_hole(n.pos) && is_near_middle(n.offset)).collect();
        if falls.contains(&true) {
            let mut falls = falls.into_iter();
            self.npcs.retain(|_| !falls.next().unwrap_or(false));
            self.sound(Sound::Fall);
        }
        let gone: Vec<bool> = self.things.iter().map(|t| self.is_hole(t.pos)).collect();
        let mut gone = gone.into_iter();
        self.things.retain(|_| !gone.next().unwrap_or(false));
    }

    /// Whether a player is on their tile, and not only on its edge. Those who move in steps get there halfway
    /// through a step.
    fn is_well_on(&self, i: usize) -> bool {
        let p = &self.players[i];
        if self.smooth { is_near_middle(p.offset) } else { 2 * (p.next_move - self.now) <= self.delay_of(i) }
    }

    pub(crate) fn is_hole(&self, pos: Pos) -> bool {
        self.square(pos).is_some_and(|s| s.floor == Floor::Hole)
    }

    /// For tests and tools.
    pub fn set_floor(&mut self, pos: Pos, floor: Floor) {
        self.square_mut(pos).floor = floor;
    }
}
