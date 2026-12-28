//! Those who walk by themselves, but for the werewolf: zombies, what comes from the eggs, and firefighters.
//!
//! They always glide from the middle of one tile to that of the next, even if the players move in steps.

use crate::{
    Coop, Dir, ENTER_MS, Floor, Item, ItemKind, Offset, PlayerInput, Pos, ShotKind, Sound, TILE, Terrain, Tile, Undead, World, exact_step_delay, path,
    smooth::{close, glide, heading, speed, spot, to_next_middle},
    wolf::in_reach,
};

/// Zombies do as much damage as somebody with an angel does.
const BITE_MS: i64 = 50;
const BITE: i32 = 2;
/// Zombies come out of the ground at least this far from everybody, if there is room.
const ZOMBIE_GAP: i32 = 5;
/// A facehugger holds on for so long, and after as much time again it begins to hurt.
pub const HUG_MS: i64 = 10_000;
pub const BROOD_MS: i64 = 20_000;
/// Then one point of health is gone every time.
const BROOD_HURT_MS: i64 = 125;
/// How long an alien lies there after slipping on a banana peel.
const LIES_MS: i64 = 2_000;
/// How long it sticks to whom it hunts.
const ALIEN_STICKS_MS: i64 = 4_000;
/// How far those with guns see.
const SEES: i32 = 7;
/// How long a skeleton takes to fall apart, when nothing can hurt it, and until it gets up again.
pub const FALLS_MS: i64 = 700;
pub const LIES_AS_BONES_MS: i64 = 6_500;
/// How long a raptor crouches before it leaps, how fast it is then, how far it gets, and how long until it can again.
pub const CROUCHES_MS: i64 = 420;
/// How long it is in the air.
pub const LEAPS_FOR_MS: i64 = LEAP * LEAPS_MS;
const LEAPS_MS: i64 = 75;
const LEAP: i64 = 3;
const LEAPS_AGAIN_MS: i64 = 3_200;
/// How often one of them hurts what the players look after, and how much.
const PLUNDERS_MS: i64 = 1_250;
const PLUNDERS: i32 = 4;
/// How long a mouse runs, how long it takes until its spring is wound up again, and how often it bites.
const RUNS_MS: i64 = 4_300;
pub const WINDS_MS: i64 = 1_700;
const NIPS_MS: i64 = 800;
/// How hard somebody falls who was in a bubble.
const DROPS: i32 = 12;
const FIREFIGHTERS: i64 = 3;
/// How long they stay, and how long they need for a bomb.
const SHIFT_MS: i64 = 10_000;
const FOAM_MS: i64 = 300;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum NpcKind {
    Zombie,
    Facehugger,
    /// What becomes of it.
    Alien,
    Firefighter,
    /// Those that come over the border of a co-op level: a small one, and one that is as large as they get.
    Raider,
    Brute,
    /// Those of the pirates: one with a cutlass, and one with a musket.
    Pirate,
    Gunner,
    /// Falls apart, and gets up again unless somebody hits its bones.
    Skeleton,
    /// A small dragon, which flies over everything.
    Whelp,
    /// Those on the train: one with his fists, and one with a gun.
    Outlaw,
    Bandit,
    /// Those of the valley: one that leaps at whoever is close, and one that spits.
    Raptor,
    Spitter,
    /// Toys: a tin soldier with a cork in his gun, and a mouse that runs straight on until it has to be wound up.
    Soldier,
    Mouse,
    /// Those of the factory: one with saws that runs straight on, and one that flies and has a spark gun.
    Sawbot,
    Drone,
    /// Those of the sea: one that is fast sideways and holds on to people, and one that floats and gives shocks.
    Crab,
    Jelly,
    /// Those of the sky: one that takes engines apart, and a bird that comes down on people.
    Gremlin,
    Buzzard,
    /// Those of the carnival: one that throws pies, a dog made of balloons that bursts, and what a wand makes of them.
    Clown,
    Hound,
    Rabbit,
}

impl NpcKind {
    /// Runs after the players, and attacks them.
    pub const fn is_foe(self) -> bool {
        !matches!(self, NpcKind::Zombie | NpcKind::Facehugger | NpcKind::Firefighter | NpcKind::Rabbit)
    }
    /// Aims from afar.
    pub const fn has_gun(self) -> bool {
        matches!(self, NpcKind::Gunner | NpcKind::Bandit | NpcKind::Spitter | NpcKind::Soldier | NpcKind::Clown)
    }
    /// How long it aims, for everybody to see.
    pub const fn aims_ms(self) -> i64 {
        match self {
            NpcKind::Whelp | NpcKind::Drone | NpcKind::Clown => 600,
            NpcKind::Soldier | NpcKind::Buzzard => 700,
            _ => 850,
        }
    }
    const fn has_claws(self) -> bool {
        matches!(self, NpcKind::Alien | NpcKind::Raider | NpcKind::Brute | NpcKind::Raptor | NpcKind::Spitter | NpcKind::Gremlin)
    }
    pub const fn health(self) -> i32 {
        match self {
            NpcKind::Zombie => 25,
            NpcKind::Facehugger => 5,
            NpcKind::Alien => 60,
            NpcKind::Firefighter => 1,
            NpcKind::Raider => 8,
            NpcKind::Brute => 20,
            NpcKind::Pirate | NpcKind::Outlaw => 9,
            NpcKind::Gunner | NpcKind::Bandit => 8,
            NpcKind::Skeleton => 10,
            NpcKind::Whelp => 10,
            NpcKind::Raptor => 8,
            NpcKind::Spitter => 9,
            NpcKind::Soldier => 9,
            NpcKind::Mouse => 6,
            NpcKind::Sawbot => 14,
            NpcKind::Drone => 8,
            NpcKind::Crab => 11,
            NpcKind::Jelly => 7,
            NpcKind::Gremlin => 9,
            NpcKind::Buzzard => 8,
            NpcKind::Clown => 14,
            NpcKind::Hound => 5,
            NpcKind::Rabbit => 1,
        }
    }
    /// Milliseconds per tile. A player without rollerskates takes 200. Zombies have three quarters of that speed.
    const fn delay(self) -> i64 {
        match self {
            NpcKind::Zombie => 267,
            NpcKind::Facehugger => 170,
            NpcKind::Alien => 190,
            NpcKind::Firefighter => 90,
            NpcKind::Raider => 270,
            NpcKind::Brute => 250,
            NpcKind::Pirate => 260,
            NpcKind::Outlaw => 245,
            NpcKind::Gunner | NpcKind::Bandit => 300,
            NpcKind::Skeleton => 290,
            NpcKind::Whelp => 245,
            NpcKind::Raptor => 225,
            NpcKind::Spitter => 290,
            NpcKind::Soldier => 290,
            NpcKind::Mouse => 120,
            NpcKind::Sawbot => 170,
            NpcKind::Drone => 300,
            NpcKind::Crab => 290,
            NpcKind::Jelly => 380,
            NpcKind::Gremlin => 240,
            NpcKind::Buzzard => 290,
            NpcKind::Clown => 280,
            NpcKind::Hound => 215,
            NpcKind::Rabbit => 210,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Npc {
    pub id: u32,
    pub kind: NpcKind,
    pub pos: Pos,
    pub offset: Offset,
    pub facing: Dir,
    pub health: i32,
    pub since: i64,
    /// The player it is after, or the bomb.
    pub goal: Option<u32>,
    /// When it looks for another one, or leaves.
    pub(crate) until: i64,
    /// When it last attacked, or began to spray.
    pub last: i64,
    pub attacks: u32,
    /// How much stronger it is than the first ones of its kind.
    pub grade: i32,
    /// What it had at first.
    pub max_health: i32,
    /// Climbs over the border when it comes, the way it faces.
    enters: bool,
    /// Until when a popsicle keeps it frozen, and until when it lies there after slipping on a banana peel.
    pub iced_until: i64,
    pub slipped_until: i64,
    /// When it will fire, while it aims.
    pub aims_until: Option<i64>,
    /// Since when a skeleton is only a heap of bones.
    pub fallen: Option<i64>,
    /// Until when a raptor is in the air.
    pub leaps_until: i64,
    /// Until when it floats in a bubble.
    pub bubbled: Option<i64>,
}

impl Npc {
    fn new(id: u32, kind: NpcKind, pos: Pos, now: i64) -> Self {
        Npc { id, kind, pos, offset: Offset::default(), facing: Dir::Down, health: kind.health(), since: now, goal: None, until: now, last: now, attacks: 0, grade: 0, max_health: kind.health(), enters: false, iced_until: now, slipped_until: now, aims_until: None, fallen: None, leaps_until: now, bubbled: None }
    }
    /// What there is to see of a player who has been turned into a rabbit.
    pub fn as_rabbit(player: &crate::Player, index: usize) -> Self {
        // Nobody else ever gets such a number.
        let id = u32::MAX / 2 + index as u32;
        Npc { offset: player.offset, facing: player.facing, ..Npc::new(id, NpcKind::Rabbit, player.pos, player.rabbit_until - crate::carnival::RABBIT_MS) }
    }
    /// Still on its way out of the ground.
    pub fn is_rising(&self, now: i64) -> bool {
        self.kind == NpcKind::Zombie && now < self.since + Undead::RISE_MS
    }
    /// How far it has got over the border, from 0 to 1, or `None` if it is on the board.
    pub fn entered(&self, now: i64) -> Option<f32> {
        self.is_entering(now).then(|| ((now - self.since) as f32 / ENTER_MS as f32).max(0.0))
    }
    pub fn is_entering(&self, now: i64) -> bool {
        self.enters && now < self.since + ENTER_MS
    }
    pub fn is_iced(&self, now: i64) -> bool {
        now < self.iced_until
    }
    pub fn is_slipping(&self, now: i64) -> bool {
        now < self.slipped_until
    }
    /// Nothing can hurt it yet.
    fn is_safe(&self, now: i64) -> bool {
        matches!(self.kind, NpcKind::Firefighter | NpcKind::Rabbit) || self.is_rising(now) || self.is_entering(now) || self.fallen.is_some_and(|t| now < t + FALLS_MS)
    }
    pub fn is_leaping(&self, now: i64) -> bool {
        now < self.leaps_until
    }
    /// Milliseconds per tile.
    fn delay(&self, now: i64) -> i64 {
        let quicker = i64::from(self.grade.max(0));
        match self.kind {
            NpcKind::Raptor if self.is_leaping(now) => LEAPS_MS,
            NpcKind::Raptor => (self.kind.delay() - 5 * quicker).max(180),
            NpcKind::Raider => (self.kind.delay() - 9 * quicker).max(185),
            // Sideways it is another matter.
            NpcKind::Crab if !self.facing.is_vertical() => (190 - 4 * quicker).max(160),
            NpcKind::Brute => (self.kind.delay() - 6 * quicker).max(195),
            NpcKind::Pirate | NpcKind::Outlaw | NpcKind::Skeleton | NpcKind::Gremlin => (self.kind.delay() - 7 * quicker).max(190),
            kind => kind.delay(),
        }
    }
    /// How often it attacks, in milliseconds, and how hard.
    fn attack(&self) -> (i64, i32) {
        match self.kind {
            NpcKind::Raider => (1_000, (5 + self.grade / 2).clamp(4, 12)),
            NpcKind::Brute => (900, (8 + self.grade / 2).clamp(7, 18)),
            NpcKind::Pirate | NpcKind::Outlaw | NpcKind::Raptor | NpcKind::Gremlin => (950, (6 + self.grade / 2).clamp(5, 13)),
            NpcKind::Crab => (1_200, (6 + self.grade / 2).clamp(5, 12)),
            NpcKind::Skeleton => (1_100, (7 + self.grade / 2).clamp(6, 14)),
            NpcKind::Gunner | NpcKind::Bandit => ((2_600 - 60 * i64::from(self.grade)).clamp(1_700, 2_600), 0),
            NpcKind::Whelp => ((2_100 - 70 * i64::from(self.grade)).clamp(1_400, 2_100), 0),
            NpcKind::Drone => ((1_900 - 60 * i64::from(self.grade)).clamp(1_300, 1_900), 0),
            NpcKind::Soldier => ((2_700 - 60 * i64::from(self.grade)).clamp(1_800, 2_700), 0),
            NpcKind::Clown => ((1_900 - 60 * i64::from(self.grade)).clamp(1_300, 1_900), 0),
            NpcKind::Mouse => (NIPS_MS, (6 + self.grade / 2).clamp(5, 12)),
            NpcKind::Spitter => ((2_900 - 60 * i64::from(self.grade)).clamp(1_900, 2_900), 7),
            _ => (700, 10),
        }
    }
    /// The same for whoever is right beside it. Those with guns do not need them for that.
    fn blow(&self) -> (i64, i32) {
        if self.kind.has_gun() { (1_300, (4 + self.grade / 2).clamp(3, 9)) } else { self.attack() }
    }
    pub(crate) fn shift_times(&mut self, shift: impl Fn(&mut i64)) {
        [&mut self.since, &mut self.until, &mut self.last, &mut self.iced_until, &mut self.slipped_until, &mut self.leaps_until].into_iter().for_each(&shift);
        self.aims_until.iter_mut().chain(&mut self.fallen).chain(&mut self.bubbled).for_each(shift);
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        for v in [
            self.id as i64, self.kind as i64, self.pos.x as i64, self.pos.y as i64, self.offset.x as i64, self.offset.y as i64,
            self.facing as i64, self.health as i64, self.since, self.goal.map_or(-1, |g| g as i64), self.until, self.last, self.attacks as i64,
            self.grade as i64, self.iced_until, self.slipped_until, self.aims_until.unwrap_or(-1), self.fallen.unwrap_or(-1),
            self.leaps_until, self.bubbled.unwrap_or(-1),
        ] {
            out(v);
        }
    }
}

/// How many tiles the fire of a small dragon gets.
const FLAME: i32 = 3;

/// The first step to somewhere, through blocks if that is much shorter.
fn breach(world: &World, here: Pos, to: Pos) -> Option<Dir> {
    let cost = |p: Pos, s: &crate::Square| match s.tile {
        Tile::Barrier => None,
        _ if world.has_fixture(p) => None,
        Tile::Block | Tile::Hammered => Some(4),
        Tile::Empty => Some(1),
    };
    let next = path::find_at(world, here, to, cost).get(1).copied()?;
    Dir::ALL.into_iter().find(|d| here + *d == next)
}

impl World {
    pub(crate) fn has_npc(&self, pos: Pos) -> bool {
        self.npcs.iter().any(|n| n.pos == pos && !matches!(n.kind, NpcKind::Firefighter | NpcKind::Rabbit))
    }

    fn add_npc(&mut self, kind: NpcKind, pos: Pos, goal: Option<u32>) -> &mut Npc {
        self.next_npc_id += 1;
        self.npcs.push(Npc { goal, ..Npc::new(self.next_npc_id, kind, pos, self.now) });
        self.npcs.last_mut().expect("just made")
    }

    /// One of those that come over the border, onto this tile.
    pub(crate) fn add_enemy(&mut self, kind: NpcKind, pos: Pos, facing: Dir, grade: i32, since: i64) {
        let n = self.add_npc(kind, pos, None);
        n.health = (n.health + grade * if kind == NpcKind::Brute { 4 } else { 3 }).max(6);
        (n.max_health, n.grade, n.facing, n.since, n.enters) = (n.health, grade, facing, since, true);
    }

    /// Fire and the like, for everything that is no player and no werewolf.
    pub(crate) fn hurt_others(&mut self, is_hit: impl Fn(Pos, Offset) -> bool, amount: i32) {
        self.hurt_dragon(&is_hit, amount);
        self.hurt_beast(&is_hit, amount);
        self.hurt_jack(&is_hit, amount);
        self.hurt_angler(&is_hit, amount);
        self.hurt_roc(&is_hit, amount);
        self.hurt_carnival(&is_hit, amount);
        self.hurt_npcs(&is_hit, amount);
        self.hurt_things_at(is_hit, amount);
    }

    pub(crate) fn hurt_npcs(&mut self, is_hit: &impl Fn(Pos, Offset) -> bool, amount: i32) {
        let now = self.now;
        for k in 0..self.npcs.len() {
            let n = &mut self.npcs[k];
            // Firefighters are dressed for it.
            if n.is_safe(now) || !is_hit(n.pos, n.offset) {
                continue;
            }
            n.health = (n.health - amount).max(0);
            if n.kind == NpcKind::Skeleton && n.health == 0 && n.fallen.is_none() {
                (n.health, n.fallen) = (1, Some(now));
                self.sound(Sound::BonesFall);
                continue;
            }
            let sound = match (n.kind, n.health > 0) {
                (NpcKind::Pirate | NpcKind::Gunner | NpcKind::Outlaw | NpcKind::Bandit, true) => Sound::PirateHurt,
                (NpcKind::Pirate | NpcKind::Gunner | NpcKind::Outlaw | NpcKind::Bandit, false) => Sound::PirateDies,
                (NpcKind::Skeleton, _) => Sound::BonesHurt,
                (NpcKind::Raptor | NpcKind::Spitter, true) => Sound::RaptorHurt,
                (NpcKind::Raptor | NpcKind::Spitter, false) => Sound::RaptorDies,
                (NpcKind::Soldier | NpcKind::Mouse, true) => Sound::TinHurt,
                (NpcKind::Soldier, false) => Sound::TinDies,
                (NpcKind::Mouse, false) => Sound::MouseDies,
                (NpcKind::Sawbot | NpcKind::Drone, true) => Sound::RobotHurt,
                (NpcKind::Sawbot | NpcKind::Drone, false) => Sound::RobotDies,
                (NpcKind::Crab, true) => Sound::CrabHurt,
                (NpcKind::Crab, false) => Sound::CrabDies,
                (NpcKind::Jelly, _) => Sound::JellyDies,
                (NpcKind::Gremlin, true) => Sound::GremlinHurt,
                (NpcKind::Gremlin, false) => Sound::GremlinDies,
                (NpcKind::Buzzard, _) => Sound::BuzzardDies,
                (NpcKind::Clown, true) => Sound::ClownHurt,
                (NpcKind::Clown, false) => Sound::ClownDies,
                (NpcKind::Hound, _) => Sound::BalloonPops,
                (NpcKind::Whelp, true) => Sound::WhelpHurt,
                (NpcKind::Whelp, false) => Sound::WhelpDies,
                (NpcKind::Zombie, true) => Sound::ZombieMoans,
                (NpcKind::Zombie, false) => Sound::ZombieDies,
                (_, true) => Sound::AlienHurt,
                (_, false) => Sound::AlienDies,
            };
            self.sound(sound);
        }
        self.npcs.retain(|n| n.health > 0);
    }

    /// Whether a rocket there has run into one of them.
    pub(crate) fn touches_other(&self, here: Offset) -> bool {
        let is_solid = |n: &&crate::Npc| !n.is_safe(self.now);
        self.npcs.iter().filter(is_solid).any(|n| close(here, spot(n.pos, n.offset))) || self.touches_dragon(here) || self.touches_beast(here) || self.touches_jack(here) || self.touches_angler(here) || self.touches_roc(here) || self.touches_carnival(here)
    }

    pub(crate) fn update_npcs(&mut self) {
        if self.npcs.is_empty() {
            return;
        }
        let mut list = std::mem::take(&mut self.npcs);
        let taken: Vec<(u32, Option<u32>)> = list.iter().map(|n| (n.id, n.goal)).collect();
        // Those who came first go first, and nobody walks into them.
        let crowd: Vec<(u32, Pos)> = list.iter().filter(|n| n.kind.is_foe() && !n.kind.flies() && !n.is_entering(self.now) && n.fallen.is_none()).map(|n| (n.id, n.pos)).collect();
        let are_foes_held = self.are_foes_held();
        for n in &mut list {
            match n.kind {
                kind if are_foes_held && kind != NpcKind::Firefighter => n.shift_times(|t| *t += crate::TICK_MS),
                NpcKind::Zombie => self.update_zombie(n),
                NpcKind::Facehugger => self.update_facehugger(n),
                NpcKind::Firefighter => self.update_firefighter(n, &taken),
                NpcKind::Rabbit => self.update_rabbit(n),
                _ => self.update_foe(n, &crowd),
            }
        }
        list.retain(|n| n.health > 0);
        // Those that have come meanwhile.
        list.append(&mut self.npcs);
        self.npcs = list;
    }

    /// The way to something that can be broken, for those that are shut in.
    pub(crate) fn block_beside(&self, here: Pos) -> Option<Dir> {
        Dir::ALL.into_iter().find(|d| self.square(here + *d).is_some_and(|s| !s.is_outside && matches!(s.tile, Tile::Block | Tile::Hammered)))
    }

    /// Goes on, and asks for the way whenever it is in the middle of a tile. `None` is to stay there. Gives the way
    /// that something is in, if there is anything.
    pub(crate) fn stroll(&mut self, n: &mut Npc, way: impl Fn(&World, Pos) -> Option<Dir>) -> Option<Dir> {
        let mut left = speed(n.delay(self.now));
        while left > 0 {
            if n.offset == Offset::default() {
                n.facing = way(self, n.pos)?;
                if !self.is_walkable(n.pos + n.facing) {
                    return Some(n.facing);
                }
            } else if n.offset.along(n.facing) > 0 && !self.is_walkable(n.pos + n.facing) {
                // Something is there now.
                n.facing = n.facing.opposite();
            }
            let by = left.min(to_next_middle(n.offset, n.facing));
            left -= by;
            glide(&mut n.pos, &mut n.offset, n.facing, by);
        }
        None
    }

    // --- Zombies ---------------------------------------------------------------------------------

    /// The last cursed stone is gone, and everybody gets a zombie of their own.
    pub(crate) fn raise_the_dead(&mut self) {
        let prey: Vec<usize> = (0..self.players.len()).filter(|i| self.players[*i].is_human()).collect();
        for i in prey {
            let free: Vec<Pos> = self.squares().map(|(p, _)| p).filter(|p| self.is_walkable(*p) && !self.has_npc(*p) && !self.is_hole(*p)).collect();
            let gap = |p: &Pos| self.players.iter().filter(|q| q.is_human()).map(|q| q.pos.distance(*p)).min().unwrap_or(0);
            let far: Vec<Pos> = free.iter().copied().filter(|p| gap(p) >= ZOMBIE_GAP).collect();
            // On a tiny board they are close.
            let from = if far.is_empty() { free } else { far };
            if from.is_empty() {
                continue;
            }
            let pos = from[self.rng.below(from.len() as u32) as usize];
            self.add_npc(NpcKind::Zombie, pos, Some(i as u32));
        }
        self.sound(Sound::DeadRise);
    }

    /// A player who has died here.
    pub(crate) fn turn_undead(&mut self, i: usize) {
        let now = self.now;
        if self.is_hole(self.players[i].pos) {
            // Climbs out beside it.
            let here = self.players[i].pos;
            let free = |p: &Pos| self.is_walkable(*p) && !self.is_hole(*p);
            let nearest = self.squares().map(|(p, _)| p).filter(free).min_by_key(|p| p.distance(here));
            let p = &mut self.players[i];
            (p.pos, p.offset, p.trail) = (nearest.unwrap_or(here), Offset::default(), None);
        }
        let p = &mut self.players[i];
        p.undead = Some(Undead { since: now, delay: (exact_step_delay(p.speed_ups) / 0.75) as i64 });
        p.health = NpcKind::Zombie.health();
        p.item = Item::new(ItemKind::None, now);
        (p.has_angel, p.iced, p.kick, p.ghostly_until) = (false, false, 0, now);
        (p.sick_since, p.slipping, p.fell) = (None, None, None);
        (p.claws, p.dash) = (None, None);
        p.frozen_until = now + Undead::RISE_MS;
        self.convert_bombs(i);
        self.tally.players[i].died_at = Some(now);
        self.sound(Sound::DeadRise);
    }

    /// What a player does who is a zombie: walk, and hurt those they get hold of.
    pub(crate) fn update_undead(&mut self, i: usize, input: &PlayerInput) {
        if self.players[i].is_rising(self.now) {
            return;
        }
        self.only_walk(i, input);
        self.players[i].drop_wishes();
        if self.bites_now(i as i64) {
            let p = &self.players[i];
            self.bite(spot(p.pos, p.offset));
        }
    }

    /// All in step with the clock, so nobody has to remember when they last did.
    fn bites_now(&self, _who: i64) -> bool {
        self.now % BITE_MS == 0
    }

    /// Hurts all the living there. Angels take half of it.
    fn bite(&mut self, here: Offset) {
        for i in 0..self.players.len() {
            let p = &mut self.players[i];
            if !p.is_human() || p.item.kind == ItemKind::HolyChalice || !close(here, spot(p.pos, p.offset)) {
                continue;
            }
            let amount = if p.has_angel { p.half_of(BITE) } else { BITE };
            let way = heading(here, spot(p.pos, p.offset));
            self.harm_from(i, amount, way);
        }
    }

    fn update_zombie(&mut self, n: &mut Npc) {
        let now = self.now;
        if n.is_rising(now) {
            return;
        }
        let lives = |i: usize| self.players[i].is_human();
        if n.goal.is_none_or(|g| !lives(g as usize)) {
            n.goal = self.nearest_player(n.pos, lives).map(|i| i as u32);
        }
        if let Some(prey) = n.goal.map(|g| self.players[g as usize].pos) {
            self.stroll(n, |world, here| path::toward(world, here, prey, |p| world.is_walkable(p) || p == prey));
        }
        if self.bites_now(n.id as i64) {
            self.bite(spot(n.pos, n.offset));
        }
        if (now + n.id as i64 * 1_730) % 5_000 == 0 {
            self.sound(Sound::ZombieMoans);
        }
    }

    // --- Aliens ----------------------------------------------------------------------------------

    pub(crate) fn hatch_egg(&mut self, pos: Pos) {
        let prey = self.nearest_player(pos, |i| self.players[i].is_human()).map(|i| i as u32);
        self.add_npc(NpcKind::Facehugger, pos, prey);
        self.sound(Sound::EggHatches);
    }

    fn update_facehugger(&mut self, n: &mut Npc) {
        let lives = |i: usize| self.players[i].is_human();
        if n.goal.is_none_or(|g| !lives(g as usize)) {
            n.goal = self.nearest_player(n.pos, lives).map(|i| i as u32);
        }
        if let Some(prey) = n.goal.map(|g| self.players[g as usize].pos) {
            // It does not think of what is in the way, and stops when it gets there.
            self.stroll(n, |world, here| {
                let next = path::find_by(world, here, prey, |s| (s.tile != Tile::Barrier).then_some(1)).get(1).copied()?;
                Dir::ALL.into_iter().find(|d| here + *d == next)
            });
        }
        let here = spot(n.pos, n.offset);
        let now = self.now;
        let can_be_caught = |p: &&mut crate::Player| p.is_human() && p.alien.is_none() && !p.has_angel && close(here, spot(p.pos, p.offset));
        if let Some(p) = self.players.iter_mut().find(can_be_caught) {
            p.alien = Some(now);
            n.health = 0;
            self.sound(Sound::Caught);
        }
    }

    /// Those who have had a facehugger do not feel well after a while.
    pub(crate) fn update_aliens_inside(&mut self) {
        let now = self.now;
        for i in 0..self.players.len() {
            let Some(age) = self.players[i].alien.filter(|_| self.players[i].is_alive()).map(|t| now - t) else { continue };
            if age >= BROOD_MS && (age - BROOD_MS) % BROOD_HURT_MS == 0 {
                self.harm(i, 1);
            }
        }
    }

    /// It comes out of whoever has just died.
    pub(crate) fn hatch_alien(&mut self, i: usize) {
        let here = self.players[i].pos;
        self.add_npc(NpcKind::Alien, here, None);
        self.sound(Sound::AlienBorn);
    }

    fn update_foe(&mut self, n: &mut Npc, crowd: &[(u32, Pos)]) {
        let now = self.now;
        if n.enters {
            if !n.is_entering(now) {
                // Lands on whatever is there.
                n.enters = false;
                self.break_through(n.pos);
                n.last = now;
            }
            return;
        }
        if n.kind == NpcKind::Alien && now < n.since + 1_000 {
            return; // for everybody to see what they are in for
        }
        if n.bubbled.is_some_and(|t| now >= t) {
            (n.bubbled, n.health) = (None, n.health - DROPS);
            self.sound(Sound::BubblePops);
        }
        if n.is_iced(now) || n.is_slipping(now) {
            return;
        }
        if let Some(since) = n.fallen {
            if now >= since + LIES_AS_BONES_MS {
                (n.fallen, n.health, n.last) = (None, (n.max_health / 2).max(1), now);
                self.sound(Sound::BonesRise);
            }
            return;
        }
        if n.kind == NpcKind::Buzzard {
            return self.update_buzzard(n);
        }
        if !matches!(n.kind, NpcKind::Mouse | NpcKind::Sawbot) && (now >= n.until || n.goal.is_none_or(|g| !self.players[g as usize].is_alive())) {
            n.goal = self.nearest_player(n.pos, |i| self.players[i].is_human()).or_else(|| self.nearest_player(n.pos, |_| true)).map(|i| i as u32);
            n.until = now + ALIEN_STICKS_MS;
        }
        if n.kind.flies() {
            return if n.kind == NpcKind::Jelly { self.update_jelly(n) } else { self.update_whelp(n) };
        }
        if self.level.is_coop() && self.take_banana_peel(n.pos) {
            n.slipped_until = now + LIES_MS;
            return self.sound(Sound::Slip);
        }
        match n.kind {
            // Whom it is after makes no difference to these, and they need the time for something else.
            NpcKind::Mouse => return self.update_mouse(n),
            NpcKind::Sawbot => return self.update_sawbot(n),
            _ => {}
        }
        if n.kind == NpcKind::Hound && !self.has_stopped() && self.hound_squeaks(n) {
            return;
        }
        if let Some(at) = self.seat_to_steal(n) {
            n.aims_until = None;
            self.stroll(n, |world, here| (here != at).then(|| breach(world, here, at)).flatten());
            return;
        }
        if self.has_stopped() {
            return;
        }
        if n.kind.has_gun() && self.aims(n) || self.clown_waits(n) || n.kind == NpcKind::Raptor && self.leaps(n) {
            return;
        }
        if let Some(at) = self.engine_to_gnaw(n, crowd) {
            return self.raid(n, at);
        }
        if let Some(at) = self.raids(n, crowd) {
            return self.raid(n, at);
        }
        let Some(prey) = n.goal.map(|g| &self.players[g as usize]) else { return };
        let (to, there) = (prey.pos, spot(prey.pos, prey.offset));
        let here = spot(n.pos, n.offset);
        let gap = (here.x - there.x).abs() + (here.y - there.y).abs();
        let (mut in_the_way, id, (pause, damage)) = (None, n.id, n.blow());
        if gap > TILE * 7 / 10 {
            in_the_way = self.stroll(n, |world, here| {
                let is_taken = |next: Pos| crowd.iter().any(|(other, at)| *other < id && *at == next);
                breach(world, here, to).filter(|d| !is_taken(here + *d))
            });
        }
        let here = spot(n.pos, n.offset);
        let gets = |world: &World, d: Dir| world.players.iter().any(|p| p.is_alive() && in_reach(here, d, spot(p.pos, p.offset)));
        let way = in_the_way.or_else(|| std::iter::once(n.facing).chain(Dir::ALL).find(|d| gets(self, *d)));
        let Some(way) = way.filter(|_| now >= n.last + pause) else { return };
        if n.offset == Offset::default() || in_the_way.is_none() {
            // It strikes to the side without turning away from where it goes.
            if n.offset == Offset::default() {
                n.facing = way;
            }
            (n.last, n.attacks) = (now, n.attacks + 1);
            self.sound(match n.kind {
                NpcKind::Crab => Sound::CrabPinches,
                kind if kind.has_claws() => Sound::AlienBites,
                _ => Sound::Slash,
            });
            self.break_through(n.pos + way);
            for i in 0..self.players.len() {
                let p = &self.players[i];
                if p.is_alive() && in_reach(here, way, spot(p.pos, p.offset)) {
                    self.strike(i, damage, way);
                    if n.kind == NpcKind::Crab {
                        self.players[i].freeze(now, crate::temple::PINCH_MS);
                    }
                }
            }
        }
    }

    // --- Those with guns, and those with wings -----------------------------------------------------

    /// The way in which somebody stands, with nothing in between.
    pub(crate) fn sees_someone(&self, from: Pos, reach: i32) -> Option<Dir> {
        self.looks_for_someone(from, reach, |s| s.tile == Tile::Empty)
    }
    /// The same for those who look over blocks.
    fn sees_from_above(&self, from: Pos, reach: i32) -> Option<Dir> {
        self.looks_for_someone(from, reach, |s| s.tile != Tile::Barrier)
    }
    fn looks_for_someone(&self, from: Pos, reach: i32, is_low: impl Fn(&crate::Square) -> bool) -> Option<Dir> {
        Dir::ALL.into_iter().find(|dir| {
            let mut at = from;
            for _ in 0..reach {
                at = at + *dir;
                let is_open = |s: &crate::Square| !s.is_outside && is_low(s) || s.terrain == Terrain::Deep;
                if !self.square(at).is_some_and(is_open) || self.has_thing(at) {
                    return false;
                }
                if self.players.iter().any(|p| p.pos == at && p.is_alive() && !p.is_boss()) {
                    return true;
                }
            }
            false
        })
    }

    /// Stands still to aim, and then fires that way, whether anybody is still there or not. False if it has nothing
    /// to aim at.
    fn aims(&mut self, n: &mut Npc) -> bool {
        let now = self.now;
        if let Some(until) = n.aims_until {
            if now >= until {
                (n.aims_until, n.last, n.attacks) = (None, now, n.attacks + 1);
                if n.kind == NpcKind::Clown {
                    // Nobody gets away from a pie that easily.
                    n.facing = self.sees_someone(n.pos, SEES).unwrap_or(n.facing);
                }
                let (shot, sound) = match n.kind {
                    NpcKind::Spitter => (ShotKind::Acid, Sound::Spits),
                    NpcKind::Soldier => (ShotKind::Cork, Sound::CorkPops),
                    NpcKind::Clown => (ShotKind::Pie, Sound::PieFlies),
                    _ => (ShotKind::Lead, Sound::GunFires),
                };
                self.shoot(shot, n.pos, n.offset, n.facing, None);
                self.sound(sound);
            }
            return true;
        }
        if n.offset != Offset::default() || now < n.last + n.attack().0 {
            return false;
        }
        let Some(dir) = self.sees_someone(n.pos, SEES) else { return false };
        (n.facing, n.aims_until) = (dir, Some(now + n.kind.aims_ms()));
        match n.kind {
            NpcKind::Spitter => {}
            NpcKind::Clown => self.sound(Sound::ClownHonks),
            _ => self.sound(Sound::GunAims),
        }
        true
    }

    /// To what the players look after, and then at it. `at` is right beside that.
    fn raid(&mut self, n: &mut Npc, at: Pos) {
        let area = self.coop.as_ref().and_then(Coop::ward).map(|w| w.area);
        let mut in_the_way = None;
        if n.pos != at || n.offset != Offset::default() {
            in_the_way = self.stroll(n, |world, here| (here != at).then(|| breach(world, here, at)).flatten());
        }
        if self.now < n.last + PLUNDERS_MS || n.offset != Offset::default() {
            return;
        }
        let Some(area) = area else { return self.sabotage(n, at, in_the_way, PLUNDERS + n.grade.max(0) / 3) };
        let to_it = Dir::ALL.into_iter().find(|d| area.has(n.pos + *d));
        let Some(way) = in_the_way.or(to_it.filter(|_| n.pos == at)) else { return };
        (n.facing, n.last, n.attacks) = (way, self.now, n.attacks + 1);
        if in_the_way.is_some() {
            self.break_through(n.pos + way);
        } else {
            self.plunder(PLUNDERS + n.grade.max(0) / 3);
        }
    }

    /// It crouches when somebody is in line with it, and then it is there at once. True while it crouches.
    fn leaps(&mut self, n: &mut Npc) -> bool {
        let now = self.now;
        if let Some(until) = n.aims_until {
            if now < until {
                return true;
            }
            (n.aims_until, n.leaps_until) = (None, now + LEAPS_FOR_MS);
            n.last = n.last.min(now - n.attack().0 + LEAP * LEAPS_MS / 2);
            self.sound(Sound::RaptorLeaps);
            return false;
        }
        if n.offset != Offset::default() || now < n.leaps_until + LEAPS_AGAIN_MS {
            return false;
        }
        let Some(dir) = self.sees_someone(n.pos, LEAP as i32).filter(|d| !self.players.iter().any(|p| p.is_alive() && p.pos == n.pos + *d)) else { return false };
        (n.facing, n.aims_until) = (dir, Some(now + CROUCHES_MS));
        true
    }

    /// Straight on as fast as it can, until there is something in its way or somebody to its side. It bites whoever it
    /// runs into, and stands still every now and then, until its spring is wound up again.
    fn update_mouse(&mut self, n: &mut Npc) {
        let now = self.now;
        if let Some(until) = n.aims_until {
            if now < until {
                return;
            }
            (n.aims_until, n.until) = (None, now + RUNS_MS);
            self.sound(Sound::MouseSqueaks);
        }
        if now >= n.until && n.offset == Offset::default() {
            n.aims_until = Some(now + WINDS_MS);
            return self.sound(Sound::MouseWinds);
        }
        let facing = n.facing;
        let prey = self.nearest_player(n.pos, |i| !self.players[i].is_boss()).map(|i| self.players[i].pos);
        let in_the_way = self.stroll(n, |world, here| {
            let is_open = |d: &Dir| world.is_walkable(here + *d);
            let seen = world.sees_someone(here, SEES).filter(|d| *d != facing.opposite() && is_open(d));
            let onward = seen.or(Some(facing).filter(is_open));
            let aside = || Dir::ALL.into_iter().filter(|d| *d != facing.opposite() && is_open(d)).min_by_key(|d| prey.map_or(0, |p| p.distance(here + *d)));
            onward.or_else(aside).or(Some(facing.opposite()).filter(is_open)).or_else(|| world.block_beside(here)).or(Some(facing.opposite()))
        });
        let here = spot(n.pos, n.offset);
        let (pause, damage) = n.attack();
        if now < n.last + pause {
            return;
        }
        if let Some(way) = in_the_way {
            // Shut in, it gnaws.
            (n.last, n.attacks) = (now, n.attacks + 1);
            return self.break_through(n.pos + way);
        }
        if let Some(i) = (0..self.players.len()).find(|i| self.players[*i].is_alive() && close(here, spot(self.players[*i].pos, self.players[*i].offset))) {
            (n.last, n.attacks) = (now, n.attacks + 1);
            self.sound(Sound::MouseSqueaks);
            self.strike(i, damage, n.facing);
        }
    }

    /// Over blocks and whatever else is there until it is in line with somebody. It spits fire at them, or sparks if
    /// it is a drone, and then circles around them until it can do so again. It never stands still.
    fn update_whelp(&mut self, n: &mut Npc) {
        let now = self.now;
        if let Some(until) = n.aims_until {
            if now >= until {
                (n.aims_until, n.last, n.attacks) = (None, now, n.attacks + 1);
                if n.kind == NpcKind::Drone {
                    self.shoot(ShotKind::Zap, n.pos, n.offset, n.facing, None);
                    return self.sound(Sound::DroneZaps);
                }
                self.spit_fire(n.pos, n.facing);
            }
            return;
        }
        let Some(prey) = n.goal.map(|g| self.players[g as usize].pos) else { return };
        let pace = n.delay(now);
        if n.offset != Offset::default() {
            return self.fly(n, n.facing, pace);
        }
        let is_ready = now >= n.last + n.attack().0;
        let (x, y) = (prey.x - n.pos.x, prey.y - n.pos.y);
        if is_ready {
            // Both get over blocks: sparks fly above them, and fire burns its way through.
            let seen = self.sees_from_above(n.pos, if n.kind == NpcKind::Drone { SEES } else { FLAME });
            if let Some(dir) = seen {
                (n.facing, n.aims_until) = (dir, Some(now + n.kind.aims_ms()));
                return;
            }
        }
        let along = if x > 0 { Dir::Right } else { Dir::Left };
        let up = if y > 0 { Dir::Up } else { Dir::Down };
        // Half of them go round the other way.
        let round = |d: Dir| if n.id % 2 == 0 { d.clockwise() } else { d.clockwise().opposite() };
        let toward = if x.abs() > y.abs() { along } else { up };
        let wish = match prey.distance(n.pos) {
            0..=1 => toward.opposite(),
            2..=4 if !is_ready => round(toward),
            _ if is_ready && x != 0 && y != 0 => if x.abs() <= y.abs() { along } else { up },
            _ => toward,
        };
        let is_board = |d: &Dir| self.square(n.pos + *d).is_some_and(|s| !s.is_outside);
        // Not over the edge.
        if let Some(way) = [wish, round(wish), round(wish).opposite(), wish.opposite()].into_iter().find(is_board) {
            self.fly(n, way, pace);
        }
    }

    /// As far as it gets.
    fn spit_fire(&mut self, from: Pos, way: Dir) {
        for k in 1..=FLAME {
            let at = from.step(way, k);
            if self.square(at).is_none_or(|s| s.is_outside || s.tile == Tile::Barrier && s.terrain != Terrain::Deep) {
                break;
            }
            let shape = if way.is_vertical() { crate::Shape::Vertical } else { crate::Shape::Horizontal };
            self.set_fire(at, 6 - k, shape, crate::ExplosionKind::Flamethrower, Some(way));
            if self.has_fixture(at) {
                break;
            }
        }
        self.sound(Sound::WhelpSpits);
    }

    /// Slowly towards somebody, until they are close enough for a shock.
    fn update_jelly(&mut self, n: &mut Npc) {
        if self.jelly_shocks(n) {
            return;
        }
        let Some(prey) = n.goal.map(|g| self.players[g as usize].pos) else { return };
        if n.offset == Offset::default() {
            let (x, y) = (prey.x - n.pos.x, prey.y - n.pos.y);
            let along = if x > 0 { Dir::Right } else { Dir::Left };
            let up = if y > 0 { Dir::Up } else { Dir::Down };
            let is_board = |d: &Dir| self.square(n.pos + *d).is_some_and(|s| !s.is_outside);
            let ways = if x.abs() > y.abs() { [along, up] } else { [up, along] };
            let Some(way) = ways.into_iter().find(is_board).filter(|_| prey != n.pos) else { return };
            return self.fly(n, way, n.delay(self.now));
        }
        self.fly(n, n.facing, n.delay(self.now));
    }

    // --- Firefighters ----------------------------------------------------------------------------

    pub(crate) fn call_firefighters(&mut self, i: usize) -> bool {
        let (pos, now) = (self.players[i].pos, self.now);
        self.players[i].item.charges -= 1;
        for k in 0..FIREFIGHTERS {
            // One after the other.
            let n = self.add_npc(NpcKind::Firefighter, pos, None);
            n.since = now + 250 * k;
            n.until = now + SHIFT_MS;
            n.last = now - FOAM_MS;
        }
        self.sound(Sound::Siren);
        true
    }

    fn update_firefighter(&mut self, n: &mut Npc, taken: &[(u32, Option<u32>)]) {
        let now = self.now;
        if now < n.since {
            return;
        }
        let is_there = |id: u32| self.bombs.iter().any(|b| b.id == id);
        if n.goal.is_some_and(|g| !is_there(g)) {
            n.goal = None;
        }
        if n.attacks % 2 == 1 {
            // In the middle of it.
            if now >= n.last + FOAM_MS {
                n.attacks += 1;
                n.goal.take().into_iter().for_each(|id| self.put_out(id));
            }
            return;
        }
        if now >= n.until {
            n.health = 0;
            return;
        }
        let bomb = |id: u32| self.bombs.iter().find(|b| b.id == id).map(|b| b.pos);
        if n.goal.is_none() {
            // The nearest one that nobody else takes care of, or else the nearest one.
            let is_taken = |id: u32| taken.iter().any(|(who, goal)| *who != n.id && *goal == Some(id));
            let near = |free: bool| (self.bombs.iter()).filter(|b| !(free && is_taken(b.id)) && self.can_get_to(n.pos, b.pos)).min_by_key(|b| b.pos.distance(n.pos));
            n.goal = near(true).or_else(|| near(false)).map(|b| b.id);
        }
        let Some(at) = n.goal.and_then(bomb) else { return };
        if n.offset == Offset::default() && n.pos.distance(at) <= 1 {
            n.facing = Dir::ALL.into_iter().find(|d| n.pos + *d == at).unwrap_or(n.facing);
            (n.last, n.attacks) = (now, n.attacks + 1);
            let (pos, dir) = (n.pos, n.facing);
            self.sprays.push(crate::Spray { pos, dir, reach: 1, since: now });
            return self.sound(Sound::Spray);
        }
        let blocked = self.stroll(n, |world, here| path::nearest(world, here, |p| world.is_walkable(p) && !world.is_hole(p), |p| p.distance(at) <= 1));
        if blocked.is_some() || n.offset == Offset::default() && n.pos.distance(at) > 1 && !self.can_get_to(n.pos, at) {
            n.goal = None;
        }
    }

    /// Freezes one that somebody with a popsicle touches. True if there was one.
    pub(crate) fn freeze_npc(&mut self, who: Offset, ms: i64) -> bool {
        let now = self.now;
        let touches = |n: &&mut Npc| n.kind.is_foe() && !n.is_safe(now) && !n.is_iced(now) && {
            let here = spot(n.pos, n.offset);
            // They don't come much closer than this themselves.
            (here.x - who.x).abs() + (here.y - who.y).abs() < TILE * 8 / 10
        };
        let Some(n) = self.npcs.iter_mut().find(touches) else { return false };
        n.iced_until = now + ms;
        true
    }

    /// Whether somebody who walks can get next to it.
    fn can_get_to(&self, from: Pos, bomb: Pos) -> bool {
        from.distance(bomb) <= 1 || path::nearest(self, from, |p| self.is_walkable(p) && !self.is_hole(p), |p| p.distance(bomb) <= 1).is_some()
    }

    /// For tests and tools: takes the cracks and holes away.
    pub fn mend_floor(&mut self) {
        self.squares.iter_mut().for_each(|s| (s.floor, s.gives_way) = (Floor::Whole, 0));
    }
}

/// For tests and tools.
impl World {
    pub fn send_npc(&mut self, kind: NpcKind, pos: Pos, goal: Option<u32>) {
        self.add_npc(kind, pos, goal);
    }
    pub fn lay_egg(&mut self, pos: Pos) {
        self.put_thing(crate::ThingKind::Egg, pos, None);
    }
}
