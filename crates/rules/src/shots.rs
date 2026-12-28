//! What flies straight on until it hits something: the balls of the hand cannon, and bullets.

use crate::{
    Dir, ExplosionKind, Offset, Pos, Sound, TICK_MS, TILE, Tile, World,
    smooth::{close, glide, spot, to_next_middle},
    threats::Terrain,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ShotKind {
    Cannonball,
    /// From the revolver of a player.
    Bullet,
    /// From one of their enemies.
    Lead,
    /// Goes back where it came from, and hits everybody on its way both times.
    Boomerang,
    /// Spat by an enemy.
    Acid,
    /// From a toy gun of an enemy.
    Cork,
    /// Catches enemies, and bursts after a few tiles.
    Bubble,
    /// Sparks from a drone, which fly over blocks.
    Zap,
    /// Whoever gets it into their face can't do anything for a moment.
    Pie,
}

/// How far a boomerang gets, how often it hurts whoever it goes through, and how hard.
const THROW: i32 = 7;
const WHIRLS_MS: i64 = 20;
const WHIRL: i32 = 4;
/// The same for other players, whom it hits once on its way out and once on its way back.
const KNOCK: i32 = 14;

impl ShotKind {
    /// How far it gets in a step.
    const fn speed(self) -> i32 {
        TILE * TICK_MS as i32
            / match self {
                ShotKind::Cannonball => 50,
                ShotKind::Bullet => 25,
                // Slow enough to be seen.
                ShotKind::Lead => 85,
                ShotKind::Boomerang => 50,
                ShotKind::Acid => 105,
                ShotKind::Cork => 90,
                ShotKind::Bubble => 80,
                ShotKind::Zap => 95,
                ShotKind::Pie => 100,
            }
    }
    const fn damage(self) -> i32 {
        match self {
            ShotKind::Cannonball => 22,
            ShotKind::Bullet => 7,
            ShotKind::Lead => 11,
            ShotKind::Boomerang => WHIRL,
            ShotKind::Acid => 13,
            ShotKind::Cork => 10,
            ShotKind::Bubble => 8,
            ShotKind::Zap => 9,
            ShotKind::Pie => 10,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Shot {
    pub id: u32,
    pub kind: ShotKind,
    pub pos: Pos,
    pub offset: Offset,
    pub dir: Dir,
    /// The player who has fired it.
    pub owner: Option<usize>,
    pub since: i64,
    /// How many tiles a boomerang or a bubble still has to go before it turns round, and then until it is back.
    pub left: i32,
    pub is_back: bool,
    /// The players it has hit since it last turned round.
    struck: Vec<usize>,
}

impl Shot {
    /// From an enemy of the players.
    pub const fn is_hostile(&self) -> bool {
        matches!(self.kind, ShotKind::Lead | ShotKind::Acid | ShotKind::Cork | ShotKind::Zap | ShotKind::Pie)
    }
}

impl World {
    pub(crate) fn shoot(&mut self, kind: ShotKind, pos: Pos, offset: Offset, dir: Dir, owner: Option<usize>) {
        self.next_npc_id += 1;
        // It flies along the middle of the tiles.
        let offset = if dir.is_vertical() { Offset { x: 0, ..offset } } else { Offset { y: 0, ..offset } };
        self.shots.push(Shot { id: self.next_npc_id, kind, pos, offset, dir, owner, since: self.now, left: THROW, is_back: false, struck: vec![] });
    }

    pub(crate) fn update_shots(&mut self) {
        if self.shots.is_empty() {
            return;
        }
        let are_foes_held = self.are_foes_held();
        let mut list = std::mem::take(&mut self.shots);
        list.retain_mut(|shot| shot.is_hostile() && are_foes_held || self.fly_on(shot));
        list.append(&mut self.shots);
        self.shots = list;
    }

    /// False once it has hit something.
    fn fly_on(&mut self, shot: &mut Shot) -> bool {
        let mut left = shot.kind.speed();
        while left > 0 {
            let by = left.min(to_next_middle(shot.offset, shot.dir));
            left -= by;
            glide(&mut shot.pos, &mut shot.offset, shot.dir, by);
            if shot.kind == ShotKind::Boomerang {
                if !self.whirl(shot) {
                    return false;
                }
                continue;
            }
            if self.meets_something(shot) {
                return false;
            }
            if shot.kind == ShotKind::Bubble && shot.offset == Offset::default() {
                shot.left -= 1;
                if shot.left <= 0 {
                    self.sound(Sound::BubblePops);
                    return false;
                }
            }
        }
        true
    }

    /// Goes on until something is in its way, and comes back. False once it has.
    fn whirl(&mut self, shot: &mut Shot) -> bool {
        let here = spot(shot.pos, shot.offset);
        if (self.now - shot.since) % WHIRLS_MS == 0 {
            let is_hit = |pos: Pos, offset: Offset| close(here, spot(pos, offset));
            self.hurt_others(is_hit, WHIRL);
        }
        self.knock(shot);
        if shot.offset != Offset::default() {
            return true;
        }
        shot.left -= 1;
        if shot.is_back {
            return shot.left > 0;
        }
        let ahead = shot.pos + shot.dir;
        let next = self.square(ahead).filter(|s| !s.is_outside).map(|s| (s.tile, s.tile == Tile::Empty || s.terrain == Terrain::Deep));
        let is_open = next.is_some_and(|(_, is_open)| is_open);
        if shot.left > 0 && is_open {
            return true;
        }
        if shot.left > 0 && next.is_some_and(|(tile, _)| tile != Tile::Barrier) {
            self.open_block(ahead);
        }
        shot.struck.clear();
        (shot.is_back, shot.dir, shot.left) = (true, shot.dir.opposite(), THROW - shot.left);
        shot.left > 0
    }

    /// Hits every other player there who has not been hit yet.
    fn knock(&mut self, shot: &mut Shot) {
        let here = spot(shot.pos, shot.offset);
        for i in 0..self.players.len() {
            let p = &self.players[i];
            let is_foe = p.is_alive() && shot.owner.is_some_and(|o| o != i && !self.are_friends(o, i));
            if is_foe && !shot.struck.contains(&i) && close(here, spot(p.pos, p.offset)) {
                shot.struck.push(i);
                self.strike(i, KNOCK, shot.dir);
            }
        }
    }

    fn meets_something(&mut self, shot: &Shot) -> bool {
        let (at, dir, damage) = (shot.pos, shot.dir, shot.kind.damage());
        let Some(sq) = self.square(at).filter(|s| !s.is_outside) else { return true };
        let is_above = shot.kind == ShotKind::Zap && sq.tile != Tile::Barrier;
        let (tile, is_open) = (sq.tile, sq.tile == Tile::Empty || sq.terrain == Terrain::Deep || is_above);
        if !is_open {
            if tile != Tile::Barrier && !shot.is_hostile() {
                self.open_block(at);
            }
            if shot.kind == ShotKind::Cannonball {
                self.sound(Sound::Smash);
            }
            return true;
        }
        let here = spot(shot.pos, shot.offset);
        let is_foe = |w: &World, i: usize| shot.owner.is_none_or(|o| !w.are_friends(o, i)) && !(shot.owner.is_none() && w.players[i].is_boss());
        let touches = |w: &World, i: usize| w.players[i].is_alive() && Some(i) != shot.owner && close(here, spot(w.players[i].pos, w.players[i].offset));
        if let Some(i) = (0..self.players.len()).find(|i| touches(self, *i) && is_foe(self, *i)) {
            self.strike(i, damage, dir);
            match shot.kind {
                ShotKind::Pie => self.cream(i),
                ShotKind::Bubble => self.bubble(i),
                _ => {}
            }
            self.burst_of(shot);
            return true;
        }
        if shot.owner.is_some_and(|o| !self.players[o].is_boss()) {
            if shot.kind == ShotKind::Bubble && self.catch_in_bubble(here) {
                return true;
            }
            if self.touches_other(here) {
                self.hurt_others(|pos, offset| close(here, spot(pos, offset)), damage);
                self.burst_of(shot);
                return true;
            }
            if self.has_thing(at) {
                self.hurt_things(at, damage);
                self.burst_of(shot);
                return true;
            }
        } else if self.has_thing(at) {
            return true;
        }
        false
    }

    /// Flames around the place where a cannonball ends, unless whoever fired it would stand in them.
    fn burst_of(&mut self, shot: &Shot) {
        if shot.kind == ShotKind::Cannonball {
            let is_close = shot.owner.is_some_and(|o| self.players[o].pos.distance(shot.pos) <= 2);
            self.sound(Sound::Bomb);
            self.explode(shot.pos, if is_close { 1 } else { 3 }, ExplosionKind::Normal);
        }
    }
}
