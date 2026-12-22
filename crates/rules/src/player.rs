use crate::{Dir, ExplosionKind, Item, ItemKind, Offset, Pos, Sound, World, step_delay, world::Blocked};

const DISEASE_MS: i64 = 15_000;
const SLIP_MS: i64 = 2_500;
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
    /// The item button is being held.
    pub use_held: bool,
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
    /// Only for smooth movement: the way last walked, how far without a break, and the tile left last.
    pub(crate) heading: Dir,
    pub(crate) walked: i32,
    pub(crate) trail: Option<Pos>,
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
            heading: Dir::Down,
            walked: 0,
            trail: None,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.health > 0
    }
    /// Cannot walk, whatever the reason.
    pub fn is_frozen(&self, now: i64) -> bool {
        now < self.frozen_until
    }
    pub fn is_sick(&self) -> bool {
        self.sick_since.is_some()
    }

    pub(crate) fn infect(&mut self, now: i64) {
        self.sick_since.get_or_insert(now);
    }
    fn freeze(&mut self, now: i64, ms: i64) {
        self.iced = false;
        self.frozen_until = now + ms;
    }
    pub(crate) fn heal(&mut self, amount: i32) {
        if !self.has_angel {
            self.health = (self.health + amount).min(MAX_HEALTH);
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
        if self.smooth {
            self.squeeze(i);
        }
        if !self.players[i].is_alive() {
            return;
        }

        // The angel's aura burns anyone sharing the tile.
        if self.players[i].has_angel && now >= self.players[i].next_aura {
            self.players[i].next_aura = now + AURA_MS;
            for other in 0..self.players.len() {
                if other != i && self.touching(i, other) {
                    self.hurt(other, 2, ExplosionKind::Aura);
                }
            }
        }
        if matches!(self.players[i].item.kind, ItemKind::Popsicle | ItemKind::TwinPop) && self.touch_with_popsicle(i) {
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
        let helpless = frozen && (p.iced || p.slipping.is_some());
        if helpless {
            p.use_item = false;
            p.bomb = false;
            p.tapped = None;
        }

        if !helpless && (p.bomb || p.is_sick()) {
            p.bomb = false;
            self.drop_bombs(i);
        }

        if self.smooth {
            self.walk_smoothly(i, input, frozen);
        } else {
            self.walk(i, input, frozen);
        }

        if !helpless && let Some(dir) = input.face {
            self.players[i].facing = dir;
        }
        self.pick_up(i);
        if std::mem::take(&mut self.players[i].use_item) {
            self.use_item(i);
        }
    }

    fn drop_bombs(&mut self, i: usize) {
        let (pos, facing, max) = (self.players[i].pos, self.players[i].facing, self.players[i].max_bombs);
        if self.bombs_of(i) >= max || self.has_fire(pos) {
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
                let p = &mut self.players[i];
                p.next_move = now + step_delay(p.speed_ups);
            }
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
            let p = &mut self.players[i];
            p.next_move = now + step_delay(p.speed_ups);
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
        self.sound(self.level.footstep());
        let to = self.players[i].pos + dir;
        let kick = self.players[i].kick;
        if !self.is_walkable(to) && !(kick > 0 && self.kick_bomb(to, dir, kick)) {
            return false;
        }
        let now = self.now;
        let p = &mut self.players[i];
        p.pos = to;
        p.next_move = now + step_delay(p.speed_ups);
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

    /// Freezes one other player on the same tile. True if there was one.
    fn touch_with_popsicle(&mut self, i: usize) -> bool {
        let here = |j: &usize| *j != i && self.touching(i, *j) && self.players[*j].is_alive();
        let touching: Vec<usize> = (0..self.players.len()).filter(here).collect();
        if touching.is_empty() {
            return false;
        }
        let victim = touching[self.rng.below(touching.len() as u32) as usize];
        let ms = if self.players[i].item.kind == ItemKind::Popsicle { 2_500 } else { 4_000 };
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
        if item.kind == ItemKind::None {
            return;
        }
        self.square_mut(pos).item = Item::new(ItemKind::None, now);
        self.tally.players[i].picked[item.kind as usize] += 1;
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
            | ItemKind::Banana => {
                p.item = item;
                self.convert_bombs(i);
            }
            ItemKind::DoubleHealthMedicine => {
                p.heal(MAX_HEALTH);
                p.sick_since = None;
                p.item = item;
                self.convert_bombs(i);
                return self.sound(Sound::ItemHeal);
            }
            ItemKind::HealthMedicine => {
                p.heal(MAX_HEALTH);
                p.sick_since = None;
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
            ItemKind::SwapPortal => return self.swap_places(i),
            ItemKind::Earthquake => return self.start_quake(),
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
                if self.fire_beam(i, laser) != Blocked::AtOnce {
                    self.players[i].item.charges -= 1;
                    self.players[i].freeze(now, BEAM_MS);
                    self.used(i, if laser { ItemKind::Laser } else { ItemKind::Flamethrower });
                }
            }
            ItemKind::Heatseeker if loaded && now >= p.last_rocket + ROCKET_RELOAD_MS => {
                p.last_rocket = now;
                p.item.charges -= 1;
                self.launch_rocket(i);
                self.used(i, ItemKind::Heatseeker);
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
            ItemKind::DoubleHealthMedicine if loaded && (p.health < MAX_HEALTH || p.is_sick()) => {
                p.heal(MAX_HEALTH);
                p.sick_since = None;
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
            _ => {}
        }
    }
}
