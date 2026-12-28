use crate::{Claws, Dash, Dir, Event, ExplosionKind, FALL_MS, HUG_MS, Item, ItemKind, Offset, Pos, Sound, World, smooth::{close, heading, spot}, step_delay, wolf, world::Blocked};

const DISEASE_MS: i64 = 15_000;
pub(crate) const SLIP_MS: i64 = 2_500;
const AURA_MS: i64 = 50;
const ROCKET_RELOAD_MS: i64 = 3_000;
/// Firing a flamethrower or laser roots you to the spot for as long as the beam burns.
const BEAM_MS: i64 = crate::world::FADE_MS * 8 + 1;
const BEAM_RELOAD_MS: i64 = 250;
const MAX_HEALTH: i32 = 100;

/// What one player's controls are doing during one tick.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct PlayerInput {
    /// A direction was just pressed. Remembered until the player can next move, so quick taps count.
    pub tapped: Option<Dir>,
    /// Directions being held, indexed by `Dir as usize`.
    pub held: [bool; 4],
    /// Analogue stick, -100 to 100, zero inside the dead zone. Up is positive.
    pub stick_x: i8,
    pub stick_y: i8,
    /// Turn to look this way without moving.
    pub face: Option<Dir>,
    /// The bomb button was just pressed.
    pub bomb: bool,
    /// The item button was just pressed.
    pub use_item: bool,
    /// The button that goes on doing something is being held: the bomb button if they are a werewolf, which keeps
    /// attacking, both of them if they have a relic, which makes them let go of it, and otherwise the item button.
    pub use_held: bool,
    /// Whoever pressed all of this has left the game, for good. That is an input like any other, so that everybody's
    /// round and every recording takes the player out at the same moment. See [`World::take_out`].
    pub quits: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Player {
    /// The tile the player is on. All rules about tiles go by this one.
    pub pos: Pos,
    /// Where on it. Always the middle, unless movement is smooth.
    pub offset: Offset,
    pub spawn: Pos,
    pub health: i32,
    pub item: Item,
    pub facing: Dir,
    /// Step of the walk animation: 0, 1 or 2, where 1 is standing.
    pub stride: u8,
    stride_back: bool,
    /// Blast strength of this player's bombs.
    pub power: i32,
    pub max_bombs: i32,
    pub kick: u32,
    pub speed_ups: u32,
    pub has_angel: bool,
    pub sick_since: Option<i64>,
    /// Frozen by a popsicle (only while [`Player::is_frozen`]).
    pub iced: bool,
    /// Slipped on a banana peel, sliding this way (only while [`Player::is_frozen`]).
    pub slipping: Option<Dir>,
    pub(crate) frozen_until: i64,
    pub(crate) next_move: i64,
    next_aura: i64,
    last_rocket: i64,
    pub(crate) tapped: Option<Dir>,
    bomb: bool,
    use_item: bool,
    /// Is a werewolf. See wolf.rs.
    pub claws: Option<Claws>,
    pub(crate) wants_attack: bool,
    /// Dashes ahead as a werewolf.
    pub dash: Option<Dash>,
    pub(crate) wants_dash: bool,
    /// When the next one is possible.
    pub(crate) dash_ready: i64,
    /// Has died in the graveyard, and walks again.
    pub undead: Option<Undead>,
    /// Since when they have had a facehugger, or what it left inside.
    pub alien: Option<i64>,
    /// Until when they are half a ghost.
    pub ghostly_until: i64,
    /// Half a point of damage that is still to come.
    half: i32,
    pub(crate) last_spray: i64,
    /// When their turtle shell was last hit.
    pub clanked: i64,
    /// When they last fell into a hole, and where. For the dead, only if that is what killed them.
    pub fell: Option<(i64, Pos)>,
    /// Only for smooth movement: the way last walked, how far without a break, and the tile left last.
    pub(crate) heading: Dir,
    pub(crate) walked: i32,
    pub(crate) trail: Option<Pos>,
    /// The last one on a co-op level. See coop.rs.
    pub(crate) is_boss: bool,
    /// As much as healing can get them to.
    pub max_health: i32,
    /// What they had at first, and have again when they come back.
    pub(crate) first_health: i32,
    /// Until then nothing can hurt them, as they have only just come back.
    pub safe_until: i64,
    /// When a relic can be used again, since when it can't, and how many shots of a revolver are gone.
    pub relic_ready: i64,
    pub(crate) relic_used: i64,
    pub(crate) shots_fired: i32,
    /// Since when they have been about to let go of it, and until when they leave it alone after that.
    pub(crate) lets_go: Option<i64>,
    pub(crate) hands_off: i64,
    /// When the hammer that they have lifted comes down.
    pub(crate) hammer_falls: Option<i64>,
    /// So long they have cream in their face. See carnival.rs.
    pub creamed_until: i64,
    /// Floats in a bubble, or hops about as a rabbit, and can do nothing but that. So long after that nobody can do it to
    /// them again. All of this only happens where everybody is against everybody.
    pub bubbled_until: i64,
    pub rabbit_until: i64,
    pub(crate) spared_until: i64,
    /// Has a power cell in their hands, and can use nothing else until they put it down.
    pub carries: bool,
    /// So long they can still do without fresh air, on a level under water. See temple.rs.
    pub air: i64,
    /// Nobody plays them any more, and nothing is left of them. They count as dead and can't be brought back.
    pub is_gone: bool,
}

/// A player who came back as a zombie.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Undead {
    pub since: i64,
    /// Milliseconds per tile.
    pub(crate) delay: i64,
}

impl Undead {
    /// So long it takes them to get out of the ground, when nothing can hurt them.
    pub const RISE_MS: i64 = 1_600;
}

impl Player {
    pub(crate) fn new(spawn: Pos, veteran: bool) -> Self {
        Player {
            pos: spawn,
            offset: Offset::default(),
            spawn,
            health: if veteran { 1 } else { MAX_HEALTH },
            item: Item::new(ItemKind::None, 0),
            facing: Dir::Down,
            stride: 1,
            stride_back: false,
            power: 3,
            max_bombs: if veteran { 2 } else { 1 },
            kick: 0,
            speed_ups: if veteran { 4 } else { 0 },
            has_angel: false,
            sick_since: None,
            iced: false,
            slipping: None,
            frozen_until: 0,
            next_move: 0,
            next_aura: 0,
            last_rocket: 0,
            tapped: None,
            bomb: false,
            use_item: false,
            claws: None,
            wants_attack: false,
            dash: None,
            wants_dash: false,
            dash_ready: 0,
            undead: None,
            alien: None,
            ghostly_until: 0,
            half: 0,
            last_spray: -1_000,
            clanked: -1_000,
            fell: None,
            heading: Dir::Down,
            walked: 0,
            trail: None,
            is_boss: false,
            max_health: MAX_HEALTH,
            first_health: if veteran { 1 } else { MAX_HEALTH },
            safe_until: 0,
            relic_ready: 0,
            relic_used: 0,
            lets_go: None,
            hammer_falls: None,
            hands_off: 0,
            creamed_until: 0,
            bubbled_until: 0,
            rabbit_until: 0,
            spared_until: 0,
            shots_fired: 0,
            carries: false,
            air: crate::FULL_AIR,
            is_gone: false,
        }
    }

    pub fn is_boss(&self) -> bool {
        self.is_boss
    }

    pub fn is_alive(&self) -> bool {
        self.health > 0
    }
    /// Alive, and not as a zombie. Nor is the boss.
    pub fn is_human(&self) -> bool {
        self.is_alive() && self.undead.is_none() && !self.is_boss
    }
    /// A zombie that is still on its way out of the ground.
    pub fn is_rising(&self, now: i64) -> bool {
        self.undead.is_some_and(|u| now < u.since + Undead::RISE_MS)
    }
    /// Has a facehugger on their face.
    pub fn has_hugger(&self, now: i64) -> bool {
        self.alien.is_some_and(|since| now < since + HUG_MS)
    }
    /// It is gone, but has left something inside.
    pub fn is_brooding(&self, now: i64) -> bool {
        self.alien.is_some_and(|since| now >= since + HUG_MS)
    }
    pub fn is_ghostly(&self, now: i64) -> bool {
        now < self.ghostly_until
    }
    /// Half of this damage. What can't be halved is kept for the next time.
    pub(crate) fn half_of(&mut self, amount: i32) -> i32 {
        let all = amount + self.half;
        self.half = all % 2;
        all / 2
    }
    /// Cannot walk, whatever the reason.
    pub fn is_frozen(&self, now: i64) -> bool {
        now < self.frozen_until
    }
    pub fn is_rabbit(&self, now: i64) -> bool {
        now < self.rabbit_until
    }
    pub fn is_bubbled(&self, now: i64) -> bool {
        now < self.bubbled_until
    }
    pub fn is_sick(&self) -> bool {
        self.sick_since.is_some()
    }

    /// How much of the pause between two dashes is left, from 1 to 0.
    pub fn dash_pause(&self, now: i64) -> f32 {
        ((self.dash_ready - now) as f32 / wolf::DASH_PAUSE_MS as f32).clamp(0.0, 1.0)
    }

    pub fn is_werewolf(&self) -> bool {
        self.claws.is_some()
    }

    pub(crate) fn infect(&mut self, now: i64) {
        if !self.is_werewolf() {
            self.sick_since.get_or_insert(now);
        }
    }
    pub(crate) fn become_werewolf(&mut self, now: i64) {
        self.claws = Some(Claws::new(now));
        self.dash_ready = now;
        self.health = MAX_HEALTH;
        self.sick_since = None;
        self.item = Item::new(ItemKind::None, now);
    }
    /// Everything that is meant to happen at a certain time, or has.
    pub(crate) fn shift_times(&mut self, shift: impl Fn(&mut i64)) {
        for t in [&mut self.frozen_until, &mut self.next_move, &mut self.next_aura, &mut self.last_rocket, &mut self.dash_ready, &mut self.item.since, &mut self.ghostly_until, &mut self.last_spray, &mut self.clanked, &mut self.safe_until, &mut self.relic_ready, &mut self.relic_used, &mut self.hands_off, &mut self.creamed_until, &mut self.bubbled_until, &mut self.rabbit_until, &mut self.spared_until] {
            shift(t);
        }
        self.sick_since.iter_mut().for_each(&shift);
        self.lets_go.iter_mut().for_each(&shift);
        self.hammer_falls.iter_mut().for_each(&shift);
        self.alien.iter_mut().for_each(&shift);
        self.fell.iter_mut().for_each(|f| shift(&mut f.0));
        self.undead.iter_mut().for_each(|u| shift(&mut u.since));
        self.claws.iter_mut().for_each(|c| {
            shift(&mut c.since);
            shift(&mut c.last);
        });
        self.dash.iter_mut().for_each(|d| {
            shift(&mut d.since);
            shift(&mut d.until);
        });
    }
    /// Forgets what the buttons were pressed for.
    pub(crate) fn drop_wishes(&mut self) {
        (self.bomb, self.use_item) = (false, false);
    }
    pub(crate) fn freeze(&mut self, now: i64, ms: i64) {
        self.iced = false;
        self.frozen_until = now + ms;
    }
    /// Still on the way down, and not yet to be seen where they come out.
    pub fn is_falling(&self, now: i64) -> bool {
        self.is_alive() && self.fell.is_some_and(|(since, _)| now < since + FALL_MS)
    }
    pub(crate) fn heal(&mut self, amount: i32) {
        if !self.has_angel {
            self.health = (self.health + amount).min(self.max_health);
        }
    }
    /// What a full healing potion does. It can't get a facehugger off, but it kills what one has left inside.
    fn cure(&mut self, now: i64) {
        // The boss has so much that this would take forever otherwise.
        self.heal(if self.is_boss { MAX_HEALTH / 2 } else { MAX_HEALTH });
        self.sick_since = None;
        if self.is_brooding(now) {
            self.alien = None;
        }
    }
    pub(crate) fn animate(&mut self) {
        if self.stride_back {
            self.stride -= 1;
        } else {
            self.stride += 1;
        }
        if self.stride != 1 {
            self.stride_back = !self.stride_back;
        }
    }

    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        for v in [
            self.pos.x as i64,
            self.pos.y as i64,
            self.health as i64,
            self.item.kind as i64,
            self.item.charges as i64,
            self.facing as i64,
            self.stride as i64,
            self.power as i64,
            self.max_bombs as i64,
            self.kick as i64,
            step_delay(self.speed_ups),
            self.has_angel as i64,
            self.is_sick() as i64,
            self.iced as i64,
            self.slipping.map_or(-1, |d| d as i64),
            self.frozen_until,
            self.next_move,
        ] {
            out(v);
        }
    }
}

impl World {
    pub(crate) fn update_player(&mut self, i: usize, input: &PlayerInput) {
        let now = self.now;
        {
            let p = &mut self.players[i];
            if input.tapped.is_some() && !p.is_frozen(now) {
                p.tapped = input.tapped;
            }
            p.bomb |= input.bomb;
            p.use_item |= input.use_item;
        }
        self.let_go(i, input.use_held);
        if self.smooth {
            self.squeeze(i);
        }
        if !self.players[i].is_alive() {
            self.players[i].hammer_falls = None;
            return;
        }
        self.slam(i);

        if self.players[i].undead.is_some() {
            return self.update_undead(i, input);
        }

        // The angel's aura burns anyone sharing the tile, unless time stands still.
        if self.players[i].has_angel && !self.is_time_stopped() && now >= self.players[i].next_aura {
            self.players[i].next_aura = now + AURA_MS;
            for other in 0..self.players.len() {
                if other != i && self.touching(i, other) {
                    let (from, to) = (&self.players[i], &self.players[other]);
                    let way = heading(spot(from.pos, from.offset), spot(to.pos, to.offset));
                    self.hurt(other, 2, ExplosionKind::Aura, way);
                }
            }
            if self.wolf_touches(spot(self.players[i].pos, self.players[i].offset)) {
                self.hurt_wolf(2, ExplosionKind::Aura);
            }
            let here = spot(self.players[i].pos, self.players[i].offset);
            self.hurt_others(|pos, offset| close(here, spot(pos, offset)), 2);
        }
        let is_near_somebody = |w: &World| w.wolf.is_some() || !w.npcs.is_empty() || (0..w.players.len()).any(|j| j != i && w.touching(i, j));
        if matches!(self.players[i].item.kind, ItemKind::Popsicle | ItemKind::TwinPop) && is_near_somebody(self) && !self.waits_for(i) && self.touch_with_popsicle(i) {
            self.used(i, self.players[i].item.kind);
            self.players[i].item = Item::new(ItemKind::None, now);
        }
        if self.players[i].sick_since.is_some_and(|t| now >= t + DISEASE_MS) {
            self.players[i].sick_since = None;
        }

        let p = &mut self.players[i];
        let frozen = p.is_frozen(now);
        if !frozen {
            p.iced = false;
            p.slipping = None;
        }
        if frozen || p.dash.is_some_and(|d| now > d.until) {
            p.dash = None;
        }
        let dashes = p.dash.is_some();
        // Paws can hold nothing.
        let has_paws = p.is_rabbit(now);
        let helpless = frozen && (p.iced || p.slipping.is_some() || p.is_bubbled(now));
        if helpless || has_paws {
            p.use_item = false;
            p.bomb = false;
        }
        if helpless {
            p.tapped = None;
        }

        if p.is_werewolf() {
            // Walks and turns first, further down.
        } else if !helpless && !has_paws && (p.bomb || p.is_sick()) {
            // The other button is looked at further down, also for whoever is sick and drops bombs all the time.
            let has_put_down = std::mem::take(&mut p.bomb) && self.put_down(i);
            if !has_put_down && !self.players[i].carries {
                self.drop_bombs(i);
            }
        }

        if self.smooth {
            self.walk_smoothly(i, input, frozen);
        } else {
            self.walk(i, input, frozen);
        }
        self.drift(i);

        if !helpless && !dashes && let Some(dir) = input.face {
            self.players[i].facing = dir;
        }
        self.pick_up(i);
        if self.players[i].is_werewolf() {
            let p = &mut self.players[i];
            let (attacks, dashes) = (std::mem::take(&mut p.bomb), std::mem::take(&mut p.use_item));
            // They may have slipped just now.
            if p.is_frozen(now) {
                (p.dash, p.wants_dash) = (None, false);
            } else {
                self.dash_as_werewolf(i, dashes);
            }
            if !helpless {
                self.attack_as_werewolf(i, attacks, input.use_held);
            }
            return;
        }
        if std::mem::take(&mut self.players[i].use_item) && !self.put_down(i) {
            self.use_item(i);
        }
    }

    /// Walks and turns, and that is all.
    pub(crate) fn only_walk(&mut self, i: usize, input: &PlayerInput) {
        let frozen = self.players[i].is_frozen(self.now);
        let p = &mut self.players[i];
        if !frozen {
            (p.iced, p.slipping) = (false, None);
            p.tapped = input.tapped.or(p.tapped);
        }
        if self.smooth {
            self.squeeze(i);
            self.walk_smoothly(i, input, frozen);
        } else {
            self.walk(i, input, frozen);
        }
        if !frozen && let Some(dir) = input.face {
            self.players[i].facing = dir;
        }
    }

    fn drop_bombs(&mut self, i: usize) {
        let (pos, facing, max) = (self.players[i].pos, self.players[i].facing, self.players[i].max_bombs);
        if self.bombs_of(i) >= max || self.has_fire(pos) || self.has_thing(pos) {
            return;
        }
        if !self.has_bomb(pos) {
            self.add_bomb(pos, i);
        }
        if self.players[i].item.kind == ItemKind::LineBomb {
            self.used(i, ItemKind::LineBomb);
            let mut at = pos;
            while self.bombs_of(i) < max {
                at = at + facing;
                if !self.bomb_can_enter(at) || self.has_fire(at) {
                    break;
                }
                self.add_bomb(at, i);
            }
        }
    }

    fn walk(&mut self, i: usize, input: &PlayerInput, frozen: bool) {
        let now = self.now;
        let p = &self.players[i];
        if now < p.next_move {
            return;
        }
        if frozen {
            // Keep sliding until something is in the way.
            if let Some(dir) = p.slipping {
                if self.try_step(i, dir) && self.take_banana_peel(self.players[i].pos) {
                    self.slip(i, dir);
                }
                self.players[i].next_move = now + self.delay_of(i);
            }
            return;
        }
        if let Some(dash) = p.dash {
            self.players[i].tapped = None;
            if self.try_step(i, dash.dir) && self.take_banana_peel(self.players[i].pos) {
                self.slip(i, dash.dir);
            }
            self.players[i].next_move = now + dash.step();
            return;
        }

        let from = p.pos;
        let next_move = p.next_move;
        let stick = [input.stick_y, -input.stick_y, -input.stick_x, input.stick_x];
        let wants = |d: Dir| {
            let push = stick[d as usize] as i64;
            // A half-pushed stick walks slower.
            input.held[d as usize] || (push > 0 && now >= next_move + 500 - 5 * push)
        };
        let tapped = self.players[i].tapped.take();
        let mut tried = None;
        let mut moved = false;
        for dir in tapped.into_iter().chain(Dir::ALL.into_iter().filter(|d| wants(*d))) {
            tried.get_or_insert(dir);
            moved = self.try_step(i, dir);
            if moved {
                break;
            }
        }
        let Some(tried) = tried else { return };
        if !moved {
            // Walk on the spot against the wall.
            let delay = self.delay_of(i);
            let p = &mut self.players[i];
            p.next_move = now + delay;
            p.animate();
            p.facing = tried;
            return;
        }
        if self.players[i].item.kind == ItemKind::AutoHammer && input.use_held {
            self.hammer(from);
        }
        if self.take_banana_peel(self.players[i].pos) {
            // Slides the way first asked for, even if a second held direction is the one that worked.
            self.slip(i, tried);
        }
    }

    fn try_step(&mut self, i: usize, dir: Dir) -> bool {
        self.sound(self.footstep());
        let to = self.players[i].pos + dir;
        let kick = self.players[i].kick;
        if !self.is_walkable(to) && !(kick > 0 && self.kick_bomb(to, dir, kick)) {
            return false;
        }
        let next_move = self.now + self.delay_of(i);
        let p = &mut self.players[i];
        p.pos = to;
        p.next_move = next_move;
        p.animate();
        p.facing = dir;
        true
    }

    pub(crate) fn slip(&mut self, i: usize, dir: Dir) {
        self.sound(Sound::Slip);
        let now = self.now;
        self.players[i].freeze(now, SLIP_MS);
        self.players[i].slipping = Some(dir);
    }

    /// Freezes the werewolf, or else one other player on the same tile. True if there was one.
    fn touch_with_popsicle(&mut self, i: usize) -> bool {
        let ms = if self.players[i].item.kind == ItemKind::Popsicle { 2_500 } else { 4_000 };
        if self.freeze_wolf(spot(self.players[i].pos, self.players[i].offset), ms) {
            self.sound(Sound::Freeze);
            return true;
        }
        if self.level.is_coop() && !self.players[i].is_boss && self.freeze_npc(spot(self.players[i].pos, self.players[i].offset), ms) {
            self.sound(Sound::Freeze);
            return true;
        }
        let here = |j: &usize| *j != i && self.touching(i, *j) && self.players[*j].is_alive() && !self.are_friends(i, *j) && !self.is_safe(*j);
        let touching: Vec<usize> = (0..self.players.len()).filter(here).collect();
        if touching.is_empty() {
            return false;
        }
        let victim = touching[self.rng.below(touching.len() as u32) as usize];
        self.sound(Sound::Freeze);
        let now = self.now;
        self.players[victim].freeze(now, ms);
        self.players[victim].iced = true;
        true
    }

    fn pick_up(&mut self, i: usize) {
        let now = self.now;
        let pos = self.players[i].pos;
        let item = self.square(pos).expect("players stay on the board").item;
        if item.kind == ItemKind::None || (self.players[i].is_werewolf() && item.kind != ItemKind::Rollerskates) {
            return;
        }
        if matches!(item.kind, ItemKind::Resurrection | ItemKind::Stopwatch | ItemKind::PuzzlePiece) && self.players[i].is_boss {
            return; // It knows better.
        }
        // Nobody puts a relic down for anything. What heals helps at once.
        let has_relic = self.players[i].item.kind.is_relic();
        if has_relic && (item.kind.is_held() && item.kind != ItemKind::DoubleHealthMedicine || self.players[i].is_boss) {
            return;
        }
        if item.kind.is_relic() && now < self.players[i].hands_off {
            return;
        }
        if item.kind == ItemKind::PowerCell && !self.can_take_cell(i, &item) {
            return;
        }
        if self.waits_for(i) {
            return;
        }
        self.square_mut(pos).item = Item::new(ItemKind::None, now);
        self.tally.players[i].picked[item.kind as usize] += 1;
        self.events.push(Event::Picked(i, item.kind));
        let p = &mut self.players[i];
        match item.kind {
            ItemKind::None => unreachable!(),
            // Someone who found the angel has no use for a detonator.
            ItemKind::Detonator if p.has_angel => {}
            ItemKind::Detonator
            | ItemKind::Flamethrower
            | ItemKind::Laser
            | ItemKind::Heatseeker
            | ItemKind::Hammer
            | ItemKind::HolyChalice
            | ItemKind::Teleporter
            | ItemKind::ShortFuse
            | ItemKind::RandomFuse
            | ItemKind::LineBomb
            | ItemKind::AutoHammer
            | ItemKind::Popsicle
            | ItemKind::TwinPop
            | ItemKind::Banana
            | ItemKind::Stopwatch
            | ItemKind::TurtleShell
            | ItemKind::Mommet
            | ItemKind::Firefighters
            | ItemKind::Extinguisher
            | ItemKind::Ghost
            | ItemKind::BombShell
            | ItemKind::BunkerBuster
            | ItemKind::HandCannon
            | ItemKind::StormHammer
            | ItemKind::Revolver
            | ItemKind::Boomerang
            | ItemKind::BubbleBlaster
            | ItemKind::RailGun
            | ItemKind::Trident
            | ItemKind::Grapnel
            | ItemKind::MagicWand => {
                p.item = item;
                self.convert_bombs(i);
            }
            ItemKind::DoubleHealthMedicine if !has_relic => {
                p.cure(now);
                p.item = item;
                self.convert_bombs(i);
                return self.sound(Sound::ItemHeal);
            }
            ItemKind::HealthMedicine | ItemKind::DoubleHealthMedicine => {
                p.cure(now);
                if has_relic {
                    return self.sound(Sound::ItemHeal);
                }
                p.item = Item::new(ItemKind::None, now);
                self.convert_bombs(i);
                return self.sound(Sound::ItemHeal);
            }
            ItemKind::Pizza => {
                p.heal(20);
                p.sick_since = None;
                // Food poisoning: 1% when fresh, and 1% more for every 6 seconds on the floor.
                if self.rng.below(100) as i64 <= (now - item.since) / 6000 {
                    p.infect(now);
                }
                return self.sound(Sound::ItemHeal);
            }
            ItemKind::PuzzlePiece => return self.find_piece(),
            ItemKind::PowerCell => {
                p.carries = true;
                return self.sound(Sound::CellTaken);
            }
            ItemKind::Bomb => p.max_bombs += 1,
            ItemKind::Power => p.power += 1,
            ItemKind::Foot => p.kick += 1,
            ItemKind::Rollerskates => p.speed_ups += 1,
            ItemKind::Disease => p.infect(now),
            ItemKind::AngelOfDeath => {
                self.summon_angel(i);
                if self.players[i].item.kind == ItemKind::Detonator {
                    self.players[i].item.kind = ItemKind::None;
                }
                return self.convert_bombs(i);
            }
            ItemKind::Resurrection => return self.resurrect(),
            ItemKind::SwapPortal => return self.swap_places(i),
            ItemKind::Earthquake => return self.start_quake(),
            ItemKind::WerewolfHead => {
                self.end_stopwatch();
                return self.become_werewolf(i);
            }
            ItemKind::Glutton => {
                self.end_stopwatch();
                return self.next_feast = Some(i);
            }
        }
        self.sound(Sound::ItemOther);
    }

    fn use_item(&mut self, i: usize) {
        let now = self.now;
        let p = &mut self.players[i];
        let loaded = p.item.charges > 0;
        match p.item.kind {
            ItemKind::Detonator => {
                if self.bombs.iter().any(|b| b.owner == i) {
                    self.used(i, ItemKind::Detonator);
                }
                for b in self.bombs.iter_mut().filter(|b| b.owner == i) {
                    b.explodes_at = Some(now);
                }
            }
            ItemKind::Flamethrower | ItemKind::Laser if loaded && now >= p.frozen_until + BEAM_RELOAD_MS => {
                let laser = p.item.kind == ItemKind::Laser;
                let (pos, facing) = (p.pos, p.facing);
                if self.is_time_stopped() {
                    if self.fire_later(pos, facing, laser) {
                        self.players[i].item.charges -= 1;
                        self.used(i, if laser { ItemKind::Laser } else { ItemKind::Flamethrower });
                    }
                    return;
                }
                if self.fire_beam(pos, facing, laser) != Blocked::AtOnce {
                    self.players[i].item.charges -= 1;
                    self.players[i].freeze(now, BEAM_MS);
                    self.used(i, if laser { ItemKind::Laser } else { ItemKind::Flamethrower });
                }
            }
            ItemKind::Heatseeker if loaded && now >= p.last_rocket + ROCKET_RELOAD_MS => {
                if self.launch_rocket(i) || !self.level.is_coop() {
                    let p = &mut self.players[i];
                    p.last_rocket = now;
                    p.item.charges -= 1;
                    self.used(i, ItemKind::Heatseeker);
                }
            }
            ItemKind::Hammer => {
                let target = p.pos + p.facing;
                self.hammer(target);
                self.used(i, ItemKind::Hammer);
            }
            ItemKind::Teleporter if loaded => {
                p.item.charges -= 1;
                self.teleport(i);
                self.used(i, ItemKind::Teleporter);
            }
            ItemKind::DoubleHealthMedicine if loaded && (p.health < p.max_health || p.is_sick() || p.is_brooding(now)) => {
                p.cure(now);
                p.item.charges -= 1;
                self.sound(Sound::UseHeal);
                self.used(i, ItemKind::DoubleHealthMedicine);
            }
            ItemKind::Banana if loaded => {
                p.heal(20);
                p.sick_since = None;
                p.item.charges -= 1;
                let pos = p.pos;
                self.sound(Sound::UseHeal);
                self.square_mut(pos).banana_peel = true;
                self.used(i, ItemKind::Banana);
            }
            kind @ (ItemKind::Stopwatch | ItemKind::Mommet | ItemKind::Firefighters | ItemKind::Ghost | ItemKind::Extinguisher | ItemKind::BunkerBuster) if loaded => {
                let works = match kind {
                    ItemKind::Stopwatch => self.stop_time(i),
                    ItemKind::Mommet => self.place_mommet(i),
                    ItemKind::Firefighters => self.call_firefighters(i),
                    ItemKind::Ghost => self.become_ghostly(i),
                    ItemKind::BunkerBuster => self.lay_buster(i),
                    _ => self.spray_foam(i),
                };
                if works {
                    self.used(i, kind);
                }
            }
            kind if kind.is_relic() => self.use_relic(i),
            _ => {}
        }
    }
}
