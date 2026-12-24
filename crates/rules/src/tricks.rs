//! The smaller items of the experiments: foam, and the ghost.

use crate::{Dir, Event, Item, ItemKind, Pos, Sound, Tile, World};

/// As far as hairspray.
const FOAM_REACH: i32 = 4;
const FOAM_RELOAD_MS: i64 = 500;
/// How long whoever has used the ghost stays half a ghost.
const GHOSTLY_MS: i64 = 4_000;

/// Foam from a fire extinguisher. It only shows where that went.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Spray {
    pub pos: Pos,
    pub dir: Dir,
    /// How many tiles.
    pub reach: i32,
    pub since: i64,
}

impl Spray {
    pub const LASTS_MS: i64 = 450;
}

impl World {
    /// Puts out all bombs in front of this player.
    pub(crate) fn spray_foam(&mut self, i: usize) -> bool {
        let p = &self.players[i];
        let (now, pos, dir) = (self.now, p.pos, p.facing);
        if now < p.last_spray + FOAM_RELOAD_MS {
            return false;
        }
        let (mut at, mut reach, mut bombs) = (pos + dir, 0, vec![]);
        while reach < FOAM_REACH && self.square(at).is_some_and(|s| s.tile == Tile::Empty) {
            bombs.extend(self.square(at).and_then(|s| s.bomb));
            reach += 1;
            at = at + dir;
        }
        if reach == 0 {
            return false;
        }
        let p = &mut self.players[i];
        p.last_spray = now;
        p.item.charges -= 1;
        self.sprays.push(Spray { pos, dir, reach, since: now });
        self.sound(Sound::Spray);
        bombs.into_iter().for_each(|id| self.put_out(id));
        true
    }

    /// Takes a bomb away before it goes off. There is nothing left of it.
    pub(crate) fn put_out(&mut self, bomb: u32) {
        let Some(k) = self.bombs.iter().position(|b| b.id == bomb) else { return };
        let bomb = self.bombs.remove(k);
        self.release_bomb(bomb.id, bomb.pos);
        self.events.push(Event::FuseOut(bomb.id));
    }

    pub(crate) fn update_sprays(&mut self) {
        let now = self.now;
        self.sprays.retain(|s| now < s.since + Spray::LASTS_MS);
    }

    pub(crate) fn has_shelled_bomb(&self, pos: Pos) -> bool {
        let id = self.square(pos).and_then(|s| s.bomb);
        id.is_some() && self.bombs.iter().any(|b| Some(b.id) == id && b.shelled)
    }

    /// Takes what somebody else holds, with all that is left of it.
    pub(crate) fn become_ghostly(&mut self, i: usize) -> bool {
        let now = self.now;
        self.players[i].ghostly_until = now + GHOSTLY_MS;
        self.players[i].item.charges -= 1;
        self.sound(Sound::Steal);
        let holds = |j: &usize| *j != i && self.players[*j].is_alive() && self.players[*j].item.is_useful();
        let others: Vec<usize> = (0..self.players.len()).filter(holds).collect();
        if !others.is_empty() {
            let victim = others[self.rng.below(others.len() as u32) as usize];
            let loot = std::mem::replace(&mut self.players[victim].item, Item::new(ItemKind::None, now));
            self.players[i].item = loot;
            self.convert_bombs(victim);
            self.convert_bombs(i);
            self.events.push(Event::Picked(i, loot.kind));
        }
        true
    }

    /// Everything of the graveyard and the experiments.
    pub(crate) fn write_news(&self, out: &mut impl FnMut(i64)) {
        if !self.has_news() {
            return;
        }
        for p in &self.players {
            for v in [
                p.undead.map_or(-1, |u| u.since),
                p.undead.map_or(-1, |u| u.delay),
                p.alien.unwrap_or(-1),
                p.ghostly_until,
                p.last_spray,
                p.fell.map_or(-1, |f| f.0),
            ] {
                out(v);
            }
        }
        for s in self.squares.iter().filter(|s| s.floor != crate::Floor::Whole) {
            out(s.floor as i64);
            out(s.gives_way);
        }
        self.bombs.iter().for_each(|b| out(b.shelled as i64 * 2 + b.digs as i64));
        out(self.npcs.len() as i64);
        self.npcs.iter().for_each(|n| n.write_state(out));
        out(self.things.len() as i64);
        self.things.iter().for_each(|t| t.write_state(out));
        out(self.pause);
        match &self.stopwatch {
            None => out(-1),
            Some(w) => {
                out(w.owner as i64);
                out(w.left);
                out(w.shot.map_or(-1, |(p, d, laser)| (p.x * 1000 + p.y) as i64 * 8 + d as i64 * 2 + laser as i64));
            }
        }
        self.write_feast(out);
    }
}
