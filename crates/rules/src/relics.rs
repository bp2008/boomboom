//! What there is only one of on a co-op level, or two if many play. Whoever holds a relic keeps it, whatever else they
//! find, and can use it again and again. It falls to the ground when they die, and nothing destroys it.

use crate::{Item, ItemKind, Player, Pos, Sound, Tile, World, shots::ShotKind};

/// From one shot to the next, or until the storm has gathered again.
const CANNON_MS: i64 = 1_700;
const STORM_MS: i64 = 4_200;
const SHOT_MS: i64 = 260;
const THROW_MS: i64 = 1_150;
const BUBBLE_MS: i64 = 460;
const RAIL_MS: i64 = 2_600;
const TRIDENT_MS: i64 = 1_700;
const GRAPNEL_MS: i64 = 1_300;
const WAND_MS: i64 = 4_000;
/// How many shots there are in a revolver, and how long it takes to load it.
pub const CHAMBERS: i32 = 6;
const LOADS_MS: i64 = 1_500;
/// How long both buttons have to be held to let go of one, and how long nobody takes back what they have let go of.
const LETS_GO_MS: i64 = 900;
const HANDS_OFF_MS: i64 = 1_500;
/// How far the lightning gets, how many it hits, and how hard.
const STORM_REACH: i32 = 5;
const STORM_HITS: usize = 7;
const STORM: i32 = 16;
/// So long it can be seen.
pub const STORM_LASTS_MS: i64 = 650;
/// From when the hammer is lifted until it comes down.
pub const SLAM_MS: i64 = 260;

impl ItemKind {
    pub const fn is_relic(self) -> bool {
        matches!(self, ItemKind::HandCannon | ItemKind::StormHammer | ItemKind::Revolver | ItemKind::Boomerang | ItemKind::BubbleBlaster | ItemKind::RailGun | ItemKind::Trident | ItemKind::Grapnel | ItemKind::MagicWand)
    }
    /// How long until it can be used again, at most.
    pub const fn recharge(self) -> i64 {
        match self {
            ItemKind::HandCannon => CANNON_MS,
            ItemKind::StormHammer => STORM_MS,
            ItemKind::Revolver => LOADS_MS,
            ItemKind::Boomerang => THROW_MS,
            ItemKind::BubbleBlaster => BUBBLE_MS,
            ItemKind::RailGun => RAIL_MS,
            ItemKind::Trident => TRIDENT_MS,
            ItemKind::Grapnel => GRAPNEL_MS,
            ItemKind::MagicWand => WAND_MS,
            _ => 0,
        }
    }
}

impl Player {
    /// How far a relic is from being ready again, from 1 when it has just been used to 0.
    pub fn relic_wait(&self, now: i64) -> f32 {
        let whole = self.relic_ready - self.relic_used;
        if !self.item.kind.is_relic() || whole <= 0 { 0.0 } else { ((self.relic_ready - now) as f32 / whole as f32).clamp(0.0, 1.0) }
    }
    /// How many shots are in their revolver, or `None` if they have none. There is none while it is being loaded.
    pub fn chambers(&self, now: i64) -> Option<i32> {
        (self.item.kind == ItemKind::Revolver).then(|| match self.shots_fired {
            0 if now < self.relic_ready => 0,
            _ if now >= self.relic_ready + LOADS_MS => CHAMBERS,
            fired => CHAMBERS - fired,
        })
    }
    /// How long ago they have used their relic for the last time.
    pub fn since_relic(&self, now: i64) -> i64 {
        now - self.relic_used
    }
    /// How far they are with letting go of a relic, from 0 to 1.
    pub fn letting_go(&self, now: i64) -> Option<f32> {
        self.lets_go.map(|since| ((now - since) as f32 / LETS_GO_MS as f32).clamp(0.0, 1.0))
    }
}

/// Lightning from the hammer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Storm {
    pub from: Pos,
    pub hits: Vec<Pos>,
    pub since: i64,
}

impl World {
    /// How many of them are on such a level.
    pub(crate) fn relics(&self) -> usize {
        1 + usize::from(self.people() > 4)
    }

    pub(crate) fn use_relic(&mut self, i: usize) {
        let now = self.now;
        let p = &self.players[i];
        if now < p.relic_ready {
            return;
        }
        let (kind, pos, offset, facing) = (p.item.kind, p.pos, p.offset, p.facing);
        let pause = match kind {
            ItemKind::HandCannon => {
                self.shoot(ShotKind::Cannonball, pos, offset, facing, Some(i));
                self.players[i].freeze(now, 160);
                self.sound(Sound::HandCannonFires);
                CANNON_MS
            }
            ItemKind::Revolver => {
                self.shoot(ShotKind::Bullet, pos, offset, facing, Some(i));
                self.sound(Sound::RevolverFires);
                // Whoever has not fired for a while has loaded it meanwhile.
                let p = &mut self.players[i];
                p.shots_fired = if now >= p.relic_ready + LOADS_MS { 1 } else { p.shots_fired + 1 };
                if p.shots_fired >= CHAMBERS {
                    p.shots_fired = 0;
                    self.sound(Sound::RevolverLoads);
                    LOADS_MS
                } else {
                    SHOT_MS
                }
            }
            ItemKind::Boomerang => {
                self.shoot(ShotKind::Boomerang, pos, offset, facing, Some(i));
                self.sound(Sound::BoomerangFlies);
                THROW_MS
            }
            ItemKind::BubbleBlaster => {
                self.shoot(ShotKind::Bubble, pos, offset, facing, Some(i));
                self.sound(Sound::BubbleBlown);
                BUBBLE_MS
            }
            ItemKind::RailGun => {
                self.fire_slug(i, pos, facing);
                self.players[i].freeze(now, 180);
                self.sound(Sound::RailGunFires);
                RAIL_MS
            }
            ItemKind::Trident => {
                self.make_wave(i, pos, facing);
                self.players[i].freeze(now, 120);
                self.sound(Sound::TridentWave);
                TRIDENT_MS
            }
            ItemKind::Grapnel => {
                self.throw_hook(i, pos, facing);
                GRAPNEL_MS
            }
            ItemKind::MagicWand => {
                self.cast(i, pos, facing);
                self.players[i].freeze(now, 100);
                self.sound(Sound::WandWaved);
                WAND_MS
            }
            ItemKind::StormHammer => {
                // It takes a moment until it comes down.
                self.players[i].hammer_falls = Some(now + SLAM_MS);
                self.players[i].freeze(now, SLAM_MS);
                self.sound(Sound::HammerSwings);
                STORM_MS
            }
            _ => return,
        };
        (self.players[i].relic_used, self.players[i].relic_ready) = (now, now + pause);
        self.used(i, kind);
    }

    /// The hammer comes down, if it is time.
    pub(crate) fn slam(&mut self, i: usize) {
        if self.players[i].hammer_falls.is_some_and(|at| self.now >= at) {
            self.players[i].hammer_falls = None;
            self.call_storm(i, self.players[i].pos);
        }
    }
    /// Everything around breaks, and lightning goes from there to whoever is close.
    fn call_storm(&mut self, i: usize, pos: Pos) {
        let now = self.now;
        self.sound(Sound::HammerSlams);
        self.players[i].freeze(now, 300);
        for x in -1..=1 {
            for y in -1..=1 {
                let at = Pos::new(pos.x + x, pos.y + y);
                if self.square(at).is_some_and(|s| matches!(s.tile, Tile::Block | Tile::Hammered)) {
                    self.open_block(at);
                }
            }
        }
        let is_foe = |j: &usize| *j != i && self.players[*j].is_alive() && !self.are_friends(i, *j);
        let mut near: Vec<Pos> = (0..self.players.len()).filter(is_foe).map(|j| self.players[j].pos).collect();
        near.extend(self.npcs.iter().filter(|n| !n.is_entering(now)).map(|n| n.pos));
        near.extend(self.things.iter().filter(|t| t.is_waiting_target()).map(|t| t.pos));
        near.retain(|p| p.distance(pos) <= STORM_REACH);
        near.sort_by_key(|p| (p.distance(pos), p.x, p.y));
        near.dedup();
        near.truncate(STORM_HITS);
        for at in &near {
            for j in 0..self.players.len() {
                if self.players[j].pos == *at && self.players[j].is_alive() && !self.are_friends(i, j) && j != i {
                    self.harm(j, STORM);
                }
            }
            self.hurt_others(|p, _| p == *at, STORM);
        }
        self.storms.push(Storm { from: pos, hits: near, since: now });
    }

    /// Holding both buttons for a moment puts it down, for somebody else or for something else. Neither of the buttons
    /// does anything else meanwhile, so that only the one that was pressed first has done what it usually does.
    pub(crate) fn let_go(&mut self, i: usize, are_held: bool) {
        let now = self.now;
        let p = &mut self.players[i];
        if !are_held || !p.item.kind.is_relic() || !p.is_alive() || p.is_boss() || p.is_frozen(now) || p.is_rabbit(now) {
            p.lets_go = None;
            return;
        }
        p.drop_wishes();
        if now < *p.lets_go.get_or_insert(now) + LETS_GO_MS {
            return;
        }
        let (kind, behind) = (p.item.kind, p.pos + p.facing.opposite());
        p.item = Item::new(ItemKind::None, now);
        (p.lets_go, p.hands_off) = (None, now + HANDS_OFF_MS);
        self.lay_relic(kind, behind);
        self.sound(Sound::RelicDropped);
    }

    /// Whoever has just died loses it. It lies where nobody can miss it.
    pub(crate) fn drop_relic(&mut self, i: usize) {
        let item = self.players[i].item;
        if !item.kind.is_relic() || self.players[i].is_boss() {
            return;
        }
        self.players[i].item = Item::new(ItemKind::None, self.now);
        self.lay_relic(item.kind, self.players[i].pos);
    }

    /// On the closest tile with nothing else on it.
    pub(crate) fn lay_relic(&mut self, kind: ItemKind, near: Pos) {
        // And not on a belt, which only carries bombs and people.
        let is_free = |s: &crate::Square| s.tile == Tile::Empty && s.item.kind == ItemKind::None && s.belt.is_none();
        let place = self.squares().filter(|(p, s)| is_free(s) && !self.has_thing(*p) && !self.is_lost(*p)).min_by_key(|(p, _)| p.distance(near)).map(|(p, _)| p);
        if let Some(p) = place {
            self.square_mut(p).item = Item::new(kind, self.now);
        }
    }

    /// Those that nobody holds, which go along to the next stage.
    pub(crate) fn loose_relics(&self) -> Vec<ItemKind> {
        self.squares().map(|(_, s)| s.item.kind).filter(|k| k.is_relic()).collect()
    }

    /// Breaks a block, with whatever is in it left behind.
    pub(crate) fn open_block(&mut self, at: Pos) {
        let item = self.item_inside(at);
        let sq = self.square_mut(at);
        (sq.tile, sq.item) = (Tile::Empty, item);
        self.sound(Sound::Smash);
    }

    /// What comes out of this block.
    pub(crate) fn item_inside(&mut self, at: Pos) -> Item {
        if std::mem::take(&mut self.square_mut(at).has_piece) {
            return Item::new(ItemKind::PuzzlePiece, self.now);
        }
        if !std::mem::take(&mut self.square_mut(at).has_relic) {
            return self.random_item();
        }
        let kind = self.level.relic().unwrap_or_default();
        self.tally.appeared[kind as usize] += 1;
        self.sound(Sound::RelicFound);
        Item::new(kind, self.now)
    }
}
