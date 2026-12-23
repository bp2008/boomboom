use crate::{
    Dir, Item, ItemKind, Level, Offset, Player, PlayerInput, Pos, Rng, TICK_MS, exact_step_delay, path, step_delay,
};

/// How long an explosion stays at each strength on its way down to nothing.
pub const FADE_MS: i64 = 50;
const MAX_STRENGTH: i32 = 8;
const ROCKET_DAMAGE: i32 = 20;
const MAX_DAMAGE_AT_ONCE: i32 = 3;
const QUAKE_MS: i64 = 1_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Config {
    pub level: Level,
    /// From 2 to [`most_players`] for this size of board.
    pub players: usize,
    /// Both must be odd and at least 3.
    pub width: i32,
    pub height: i32,
    /// One hit kills, but everybody starts fast and with two bombs.
    pub veteran: bool,
    /// Glide between tiles instead of jumping. See docs/smooth-movement.md.
    pub smooth: bool,
}

/// Everybody has a colour and controls of their own, which is all that keeps this from being higher.
pub const MAX_PLAYERS: usize = 8;

/// How many players a board has room for. The first four get the corners. The others share the two
/// longer sides, never closer than four tiles to the next player.
pub fn most_players(width: i32, height: i32) -> usize {
    (((width.max(height) - 1) / 4 + 1).max(2) as usize * 2).min(MAX_PLAYERS)
}

/// Where everybody starts, in player order.
pub fn spawns(width: i32, height: i32, players: usize) -> Vec<Pos> {
    let corners = [(0, height - 1), (width - 1, 0), (0, 0), (width - 1, height - 1)];
    let mut spawns: Vec<Pos> = corners.iter().take(players).map(|(x, y)| Pos::new(*x, *y)).collect();
    // The fifth player starts at the top, the sixth at the bottom and so on, spread out evenly.
    let extra = players.saturating_sub(4) as i32;
    let (long, short) = (width.max(height), width.min(height));
    for i in 0..extra {
        let on_this_side = (extra + 1 - i % 2) / 2;
        // Only even tiles have a way out in two directions.
        let share = 2 * (on_this_side + 1);
        let along = ((long - 1) * (i / 2 + 1) * 2 + share) / (share * 2) * 2;
        let across = if i % 2 == 0 { short - 1 } else { 0 };
        spawns.push(if width >= height { Pos::new(along, across) } else { Pos::new(across, along) });
    }
    spawns
}

impl Default for Config {
    fn default() -> Self {
        Config { level: Level::Forest, players: 2, width: 21, height: 11, veteran: false, smooth: false }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tile {
    /// Cannot be destroyed, except by the angel.
    Barrier,
    Block,
    Empty,
    /// Made with a hammer.
    Hammered,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Square {
    pub tile: Tile,
    pub item: Item,
    pub banana_peel: bool,
    /// 0 to 2. Which picture this block or barrier uses. Has no effect on play.
    pub block_look: u8,
    pub barrier_look: u8,
    /// Id of the bomb here.
    pub(crate) bomb: Option<u32>,
    pub(crate) fires: i32,
    was_burning: bool,
}

impl Square {
    pub fn is_burning(&self) -> bool {
        self.fires > 0
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bomb {
    pub id: u32,
    pub pos: Pos,
    pub offset: Offset,
    pub owner: usize,
    pub kind: ItemKind,
    pub placed_at: i64,
    /// `None` for bombs that wait for the detonator.
    pub explodes_at: Option<i64>,
    pub kicked: Option<Dir>,
    pub(crate) kick_delay: i64,
    pub(crate) next_kick_move: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ExplosionKind {
    Normal,
    Angel,
    /// From the bombs of someone who found the angel.
    Blue,
    Laser,
    Flamethrower,
    Rocket,
    Aura,
}

/// Which way the flames run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Shape {
    Horizontal,
    Vertical,
    Cross,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Explosion {
    pub pos: Pos,
    /// Up to 8, falling by one every [`FADE_MS`].
    pub strength: i32,
    pub shape: Shape,
    pub kind: ExplosionKind,
    next_fade: i64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rocket {
    pub id: u32,
    pub pos: Pos,
    pub offset: Offset,
    pub owner: usize,
    pub target: usize,
    pub heading: Dir,
    pub(crate) move_delay: i64,
    pub(crate) last_move: i64,
    /// Until it has left that tile. Only for smooth movement.
    pub(crate) launched_from: Option<Pos>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AngelPhase {
    Arriving,
    Waiting,
    Fired,
    Leaving,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Angel {
    pub target: Pos,
    pub phase: AngelPhase,
    /// Start of the phase when arriving or leaving, otherwise its end.
    pub since: i64,
}

impl Angel {
    pub const ARRIVE_MS: i64 = 1_500;
    pub const LEAVE_MS: i64 = 1_500;
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Quake {
    pub since: i64,
    /// False while the shaking builds up, true once the board has been shuffled.
    pub shuffled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Sound {
    FootstepsTile,
    FootstepsSnow,
    FootstepsGravel,
    FootstepsGrass,
    Bomb,
    Firecracker,
    HammerCreate,
    HammerDestroy,
    HammerDestroyBlock,
    Hurt,
    ItemHeal,
    UseHeal,
    ItemOther,
    Zap,
    AngelArrive,
    AngelFire,
    Freeze,
    Slip,
    Earthquake,
}

/// Something the player should hear or see, reported once.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Sound(Sound),
    /// This bomb's fuse started burning.
    FuseLit(u32),
    /// This bomb's fuse stopped, by exploding or by turning into a detonator bomb.
    FuseOut(u32),
}

const ITEMS: usize = ItemKind::ALL.len();

/// What has happened so far, for statistics and replays. Nothing in the game depends on it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tally {
    /// How many of each item came out of blocks, by [`ItemKind`].
    pub appeared: [u16; ITEMS],
    /// By player.
    pub players: Vec<Deeds>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Deeds {
    pub bombs: u16,
    pub picked: [u16; ITEMS],
    /// Only items that do something when the player wants them to.
    pub used: [u16; ITEMS],
    pub died_at: Option<i64>,
}

impl Level {
    pub(crate) fn footstep(self) -> Sound {
        match self {
            Level::Snow => Sound::FootstepsSnow,
            Level::Forest => Sound::FootstepsGrass,
            Level::Desert | Level::Wasteland => Sound::FootstepsGravel,
            Level::Temple | Level::Retro | Level::BoomBoom => Sound::FootstepsTile,
        }
    }
}

#[derive(PartialEq)]
pub(crate) enum Blocked {
    /// Something solid was right in front: nothing was fired.
    AtOnce,
    No,
}

/// One round in progress. Copy it to save the game, change it only through [`World::step`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct World {
    pub level: Level,
    pub width: i32,
    pub height: i32,
    pub(crate) smooth: bool,
    /// Milliseconds since the round started.
    pub now: i64,
    pub players: Vec<Player>,
    /// Oldest first, as are the other lists.
    pub bombs: Vec<Bomb>,
    pub rockets: Vec<Rocket>,
    pub explosions: Vec<Explosion>,
    pub angel: Option<Angel>,
    pub quake: Option<Quake>,
    /// What happened during the last step.
    pub events: Vec<Event>,
    pub tally: Tally,
    pub(crate) rng: Rng,
    squares: Vec<Square>,
    angel_item_used: bool,
    next_bomb_id: u32,
    next_rocket_id: u32,
}

impl World {
    pub fn new(config: Config, seed: u64) -> Self {
        let Config { level, players, width, height, veteran, smooth } = config;
        assert!(width >= 3 && height >= 3 && width % 2 == 1 && height % 2 == 1, "bad board size {width}x{height}");
        let most = most_players(width, height);
        assert!((2..=most).contains(&players), "{players} players on a board for 2 to {most}");
        let mut rng = Rng::new(seed);

        let mut squares: Vec<Square> = vec![
            Square {
                tile: Tile::Empty,
                item: Item::new(ItemKind::None, 0),
                banana_peel: false,
                block_look: 0,
                barrier_look: 0,
                bomb: None,
                fires: 0,
                was_burning: false,
            };
            (width * height) as usize
        ];
        // Column by column, in this and all other loops over the board, as in the original.
        for sq in &mut squares {
            sq.block_look = rng.below(3) as u8;
            sq.barrier_look = rng.below(3) as u8;
        }

        let spawns = spawns(width, height, players);

        // 70 to 90% of the tiles get a block. The middle row and column always do, to keep players
        // apart at first, and there is always room to step out of the corner.
        let block_chance = 70 + rng.below(21);
        for x in 0..width {
            for y in 0..height {
                let sq = &mut squares[(x * height + y) as usize];
                if x % 2 == 1 && y % 2 == 1 {
                    sq.tile = Tile::Barrier;
                } else if spawns.iter().skip(4).any(|s| s.distance(Pos::new(x, y)) <= 1) {
                    // Players at the sides may start in the middle row or column.
                } else if x == width / 2
                    || y == height / 2
                    || (rng.below(1_000_000) <= block_chance * 10_000
                        && spawns.iter().all(|s| s.distance(Pos::new(x, y)) > 1))
                {
                    sq.tile = Tile::Block;
                }
            }
        }

        World {
            level,
            width,
            height,
            smooth,
            now: 0,
            players: spawns.iter().map(|s| Player::new(*s, veteran)).collect(),
            bombs: vec![],
            rockets: vec![],
            explosions: vec![],
            angel: None,
            quake: None,
            events: vec![],
            tally: Tally {
                appeared: [0; ITEMS],
                players: vec![Deeds { bombs: 0, picked: [0; ITEMS], used: [0; ITEMS], died_at: None }; players],
            },
            rng,
            squares,
            angel_item_used: false,
            next_bomb_id: 0,
            next_rocket_id: 0,
        }
    }

    /// Moves the game on by [`TICK_MS`]. Missing inputs count as untouched controls.
    pub fn step(&mut self, inputs: &[PlayerInput]) {
        self.now += TICK_MS;
        self.events.clear();
        self.update_quake();
        self.clear_burnt_squares();
        self.spread_disease();
        for i in 0..self.players.len() {
            self.update_player(i, inputs.get(i).unwrap_or(&PlayerInput::default()));
        }
        self.update_angel();
        self.update_rockets();
        self.update_bombs();
        self.update_explosions();
    }

    // --- Looking at the board --------------------------------------------------------------------

    fn index(&self, p: Pos) -> Option<usize> {
        (p.x >= 0 && p.y >= 0 && p.x < self.width && p.y < self.height).then(|| (p.x * self.height + p.y) as usize)
    }
    pub fn square(&self, p: Pos) -> Option<&Square> {
        self.index(p).map(|i| &self.squares[i])
    }
    pub(crate) fn square_mut(&mut self, p: Pos) -> &mut Square {
        let i = self.index(p).expect("on the board");
        &mut self.squares[i]
    }
    /// Every tile of the board with its position.
    pub fn squares(&self) -> impl Iterator<Item = (Pos, &Square)> {
        let h = self.height;
        self.squares.iter().enumerate().map(move |(i, s)| (Pos::new(i as i32 / h, i as i32 % h), s))
    }
    pub fn alive(&self) -> usize {
        self.players.iter().filter(|p| p.is_alive()).count()
    }
    /// One player or nobody is left. The game keeps running so the winner can celebrate.
    pub fn is_over(&self) -> bool {
        self.alive() < 2
    }
    pub fn winner(&self) -> Option<usize> {
        if self.alive() == 1 { self.players.iter().position(|p| p.is_alive()) } else { None }
    }

    pub(crate) fn is_walkable(&self, p: Pos) -> bool {
        self.square(p).is_some_and(|s| s.tile == Tile::Empty && s.bomb.is_none())
    }
    pub(crate) fn has_bomb(&self, p: Pos) -> bool {
        self.square(p).is_some_and(|s| s.bomb.is_some())
    }
    pub(crate) fn has_fire(&self, p: Pos) -> bool {
        self.square(p).is_some_and(|s| s.fires > 0)
    }
    fn has_player(&self, p: Pos) -> bool {
        self.players.iter().any(|pl| pl.pos == p)
    }
    /// Rolling and line bombs stop at blocks, bombs, players and items.
    pub(crate) fn bomb_can_enter(&self, p: Pos) -> bool {
        self.is_walkable(p) && !self.has_player(p) && self.square(p).is_some_and(|s| s.item.kind == ItemKind::None)
    }
    pub(crate) fn bombs_of(&self, player: usize) -> i32 {
        self.bombs.iter().filter(|b| b.owner == player).count() as i32
    }

    pub(crate) fn sound(&mut self, sound: Sound) {
        self.events.push(Event::Sound(sound));
    }

    // --- Board -----------------------------------------------------------------------------------

    fn random_item(&mut self) -> Item {
        loop {
            let kind = ItemKind::random(self.level, &mut self.rng);
            if kind == ItemKind::AngelOfDeath {
                if self.angel_item_used {
                    continue; // only one per round
                }
                self.angel_item_used = true;
            }
            self.tally.appeared[kind as usize] += 1;
            return Item::new(kind, self.now);
        }
    }

    fn clear_burnt_squares(&mut self) {
        for i in 0..self.squares.len() {
            let sq = &self.squares[i];
            let burning = sq.fires > 0;
            if sq.was_burning && !burning && matches!(sq.tile, Tile::Block | Tile::Hammered) {
                self.squares[i].tile = Tile::Empty;
                self.squares[i].item = self.random_item();
            }
            let sq = &mut self.squares[i];
            if burning && sq.item.kind != ItemKind::None {
                sq.item = Item::new(ItemKind::None, self.now);
            }
            sq.was_burning = burning;
        }
    }

    fn spread_disease(&mut self) {
        for i in 0..self.players.len() {
            if self.players[i].is_sick() {
                for j in 0..self.players.len() {
                    if j != i && self.touching(i, j) {
                        self.players[j].infect(self.now);
                    }
                }
            }
        }
    }

    pub(crate) fn take_banana_peel(&mut self, p: Pos) -> bool {
        std::mem::take(&mut self.square_mut(p).banana_peel)
    }

    pub(crate) fn hammer(&mut self, p: Pos) {
        let Some(sq) = self.square(p) else { return };
        if sq.item.kind != ItemKind::None || sq.bomb.is_some() || self.has_player(p) {
            return;
        }
        let mut hit_rocket = false;
        while let Some(i) = self.rockets.iter().position(|r| r.pos == p) {
            let rocket = self.rockets.remove(i);
            self.explode_rocket(p, None, Self::rocket_spot(&rocket));
            hit_rocket = true;
        }
        if hit_rocket {
            let item = self.random_item();
            self.square_mut(p).item = item;
            return;
        }
        let (tile, sound) = match self.square_mut(p).tile {
            Tile::Empty => (Tile::Hammered, Sound::HammerCreate),
            Tile::Hammered => (Tile::Empty, Sound::HammerDestroy),
            Tile::Block => (Tile::Empty, Sound::HammerDestroyBlock),
            Tile::Barrier => return,
        };
        self.square_mut(p).tile = tile;
        self.sound(sound);
    }

    // --- Players ---------------------------------------------------------------------------------

    pub(crate) fn hurt(&mut self, i: usize, mut amount: i32, kind: ExplosionKind) {
        let p = &mut self.players[i];
        let holy = matches!(kind, ExplosionKind::Aura | ExplosionKind::Angel);
        if !p.is_alive() || (holy && p.item.kind == ItemKind::HolyChalice) {
            return;
        }
        match kind {
            ExplosionKind::Angel => amount *= 2,
            ExplosionKind::Rocket => {}
            _ => amount = amount.min(MAX_DAMAGE_AT_ONCE),
        }
        p.health = (p.health - amount).max(0);
        if p.health == 0 {
            self.tally.players[i].died_at = Some(self.now);
        }
        self.sound(Sound::Hurt);
    }

    fn random_enemy(&mut self, of: usize) -> Option<usize> {
        let enemies: Vec<usize> = (0..self.players.len()).filter(|j| *j != of && self.players[*j].is_alive()).collect();
        if enemies.is_empty() {
            return None;
        }
        Some(enemies[self.rng.below(enemies.len() as u32) as usize])
    }

    pub(crate) fn swap_places(&mut self, i: usize) {
        let here = self.players[i].pos;
        let others: Vec<usize> = (0..self.players.len())
            .filter(|j| *j != i && self.players[*j].pos != here && self.players[*j].is_alive())
            .collect();
        if !others.is_empty() {
            let other = others[self.rng.below(others.len() as u32) as usize];
            let offset = self.players[i].offset;
            (self.players[i].pos, self.players[i].offset) = (self.players[other].pos, self.players[other].offset);
            (self.players[other].pos, self.players[other].offset) = (here, offset);
            (self.players[i].trail, self.players[other].trail) = (None, None);
        }
    }

    /// Back to the player's own corner, or to an enemy's if already there.
    pub(crate) fn teleport(&mut self, i: usize) {
        let mut to = self.players[i].spawn;
        if self.players[i].pos == to {
            let Some(enemy) = self.random_enemy(i) else { return };
            to = self.players[enemy].spawn;
        }
        let nearest = self.squares().filter(|(_, s)| s.tile == Tile::Empty).min_by_key(|(p, _)| p.distance(to));
        self.players[i].pos = nearest.map_or(to, |(p, _)| p);
        (self.players[i].offset, self.players[i].trail) = (Offset::default(), None);
    }

    pub(crate) fn used(&mut self, player: usize, kind: ItemKind) {
        self.tally.players[player].used[kind as usize] += 1;
    }

    // --- Bombs -----------------------------------------------------------------------------------

    pub(crate) fn add_bomb(&mut self, pos: Pos, owner: usize) {
        self.sound(Sound::ItemOther);
        let id = self.next_bomb_id;
        self.next_bomb_id += 1;
        self.bombs.push(Bomb {
            id,
            pos,
            offset: Offset::default(),
            owner,
            kind: ItemKind::None,
            placed_at: self.now,
            explodes_at: None,
            kicked: None,
            kick_delay: 0,
            next_kick_move: 0,
        });
        let kind = self.players[owner].item.kind;
        self.set_fuse(self.bombs.len() - 1, kind);
        self.tally.players[owner].bombs += 1;
        if matches!(kind, ItemKind::ShortFuse | ItemKind::RandomFuse) {
            self.used(owner, kind);
        }
        self.square_mut(pos).bomb = Some(id);
    }

    fn set_fuse(&mut self, bomb: usize, kind: ItemKind) {
        let ms = match kind {
            ItemKind::RandomFuse => Some(750 + self.rng.below(2251) as i64),
            ItemKind::ShortFuse => Some(1_500),
            ItemKind::Detonator => None,
            _ => Some(3_000),
        };
        let b = &mut self.bombs[bomb];
        b.kind = kind;
        b.explodes_at = ms.map(|ms| self.now + ms);
        self.events.push(if ms.is_some() { Event::FuseLit(b.id) } else { Event::FuseOut(b.id) });
    }

    /// Bombs already on the board change when their owner gains or loses the detonator.
    pub(crate) fn convert_bombs(&mut self, owner: usize) {
        let new = self.players[owner].item.kind;
        for i in 0..self.bombs.len() {
            let old = self.bombs[i].kind;
            if self.bombs[i].owner == owner && old != new && (old == ItemKind::Detonator || new == ItemKind::Detonator) {
                self.set_fuse(i, new);
            }
        }
    }

    pub(crate) fn kick_bomb(&mut self, at: Pos, dir: Dir, strength: u32) -> bool {
        let Some(id) = self.square(at).and_then(|s| s.bomb) else { return false };
        if !self.bomb_can_enter(at + dir) {
            return false;
        }
        let i = self.bombs.iter().position(|b| b.id == id).expect("the board only refers to live bombs");
        self.bombs[i].kick_delay = step_delay(strength);
        self.bombs[i].kicked = Some(dir);
        self.roll_bomb(i, at + dir);
        true
    }

    fn roll_bomb(&mut self, i: usize, to: Pos) {
        let b = &mut self.bombs[i];
        let (id, from) = (b.id, b.pos);
        b.pos = to;
        b.next_kick_move = self.now + b.kick_delay;
        self.square_mut(from).bomb = None;
        self.square_mut(to).bomb = Some(id);
    }

    fn update_bombs(&mut self) {
        let mut i = 0;
        while i < self.bombs.len() {
            let b = &self.bombs[i];
            if b.explodes_at.is_some_and(|t| t <= self.now) || self.has_fire(b.pos) {
                let bomb = self.bombs.remove(i);
                self.explode_bomb(bomb);
                continue;
            }
            if self.smooth {
                self.roll_smoothly(i);
            } else if let Some(dir) = b.kicked
                && b.next_kick_move <= self.now
            {
                let to = b.pos + dir;
                if self.bomb_can_enter(to) {
                    self.roll_bomb(i, to);
                } else {
                    self.bombs[i].kicked = None;
                }
            }
            i += 1;
        }
    }

    fn explode_bomb(&mut self, bomb: Bomb) {
        let Player { power, has_angel, .. } = self.players[bomb.owner];
        self.events.push(Event::FuseOut(bomb.id));
        self.sound(if power < 5 { Sound::Firecracker } else { Sound::Bomb });
        let kind = if has_angel { ExplosionKind::Blue } else { ExplosionKind::Normal };
        self.add_explosion(bomb.pos, power, Shape::Cross, kind);
        for dir in [Dir::Down, Dir::Up, Dir::Left, Dir::Right] {
            let shape = if dir.is_vertical() { Shape::Vertical } else { Shape::Horizontal };
            let (mut at, mut strength) = (bomb.pos, power);
            loop {
                at = at + dir;
                strength -= 1;
                // Faithful to the original: past the visible flames the blast runs on at zero
                // strength for the rest of this tick. That harms nobody, but it does set off
                // younger bombs anywhere along the line.
                if !self.spread_fire(at, strength, shape, kind) {
                    break;
                }
            }
        }
        self.square_mut(bomb.pos).bomb = None;
        if self.smooth {
            self.release_bomb(bomb.id, bomb.pos);
        }
    }

    // --- Fire ------------------------------------------------------------------------------------

    fn add_explosion(&mut self, pos: Pos, strength: i32, shape: Shape, kind: ExplosionKind) {
        let strength = strength.min(MAX_STRENGTH);
        self.explosions.push(Explosion { pos, strength, shape, kind, next_fade: self.now + FADE_MS });
        self.square_mut(pos).fires += 1;
    }

    /// Sets a tile on fire if possible. True if the fire can carry on to the next one.
    fn spread_fire(&mut self, at: Pos, strength: i32, shape: Shape, kind: ExplosionKind) -> bool {
        let Some(tile) = self.square(at).map(|s| s.tile) else { return false };
        if tile == Tile::Barrier {
            return false;
        }
        self.add_explosion(at, strength, shape, kind);
        tile == Tile::Empty
    }

    fn update_explosions(&mut self) {
        let mut list = std::mem::take(&mut self.explosions);
        list.retain_mut(|e| {
            if self.now >= e.next_fade {
                e.next_fade = self.now + FADE_MS;
                if e.strength > 0 {
                    for i in 0..self.players.len() {
                        let p = &self.players[i];
                        let immune = p.has_angel && matches!(e.kind, ExplosionKind::Angel | ExplosionKind::Blue);
                        if p.pos == e.pos && !immune {
                            self.hurt(i, e.strength, e.kind);
                        }
                    }
                }
                e.strength -= 1;
            }
            if e.strength <= 0 {
                self.square_mut(e.pos).fires -= 1;
            }
            e.strength > 0
        });
        self.explosions = list;
    }

    pub(crate) fn fire_beam(&mut self, i: usize, laser: bool) -> Blocked {
        let Player { pos, facing, .. } = self.players[i];
        let shape = if facing.is_vertical() { Shape::Vertical } else { Shape::Horizontal };
        let kind = if laser { ExplosionKind::Laser } else { ExplosionKind::Flamethrower };
        let mut at = pos + facing;
        if self.square(at).is_none_or(|s| s.tile == Tile::Barrier) {
            return Blocked::AtOnce;
        }
        for _ in 0..if laser { 8 } else { 4 } {
            if !self.spread_fire(at, MAX_STRENGTH, shape, kind) {
                break;
            }
            at = at + facing;
        }
        self.sound(if laser { Sound::Zap } else { Sound::Firecracker });
        Blocked::No
    }

    // --- Rockets ---------------------------------------------------------------------------------

    pub(crate) fn launch_rocket(&mut self, i: usize) {
        let Some(target) = self.random_enemy(i) else { return };
        self.next_rocket_id += 1;
        self.rockets.push(Rocket {
            id: self.next_rocket_id,
            pos: self.players[i].pos,
            offset: self.players[i].offset,
            owner: i,
            target,
            heading: Dir::Up,
            // Half the speed of whoever fired it.
            move_delay: (exact_step_delay(self.players[i].speed_ups) * 2.0).ceil() as i64,
            last_move: -1000,
            launched_from: Some(self.players[i].pos),
        });
    }

    fn update_rockets(&mut self) {
        let mut i = 0;
        while i < self.rockets.len() {
            let flying = if self.smooth { self.fly_smoothly(i) } else { self.update_rocket(i) };
            if flying { i += 1 } else { drop(self.rockets.remove(i)) }
        }
    }

    /// False once the rocket has exploded.
    fn update_rocket(&mut self, i: usize) -> bool {
        let r = &self.rockets[i];
        let (mut pos, owner) = (r.pos, r.owner);
        if self.now >= r.last_move + r.move_delay {
            let path = path::find(self, pos, self.players[r.target].pos);
            let Some(next) = path.get(1).copied() else {
                self.explode_rocket(pos, None, Offset::default());
                return false;
            };
            let r = &mut self.rockets[i];
            r.last_move = self.now;
            r.heading = Dir::ALL.into_iter().find(|d| pos + *d == next).expect("paths go tile by tile");
            r.pos = next;
            pos = next;
        }
        let sq = self.square(pos).expect("paths stay on the board");
        let hit = sq.bomb.is_some()
            || sq.fires > 0
            || matches!(sq.tile, Tile::Block | Tile::Hammered)
            || (sq.tile == Tile::Empty && sq.item.kind != ItemKind::None)
            || (0..self.players.len()).any(|j| j != owner && self.players[j].pos == pos);
        let bomb = sq.bomb;
        if hit {
            self.explode_rocket(pos, bomb, Offset::default());
        }
        !hit
    }

    /// Setting off a bomb is only for rockets that ran into one.
    /// `spot` is where exactly the rocket was, for smooth movement.
    pub(crate) fn explode_rocket(&mut self, pos: Pos, bomb: Option<u32>, spot: Offset) {
        self.sound(Sound::Bomb);
        let sq = self.square(pos).expect("rockets stay on the board");
        let (tile, has_item) = (sq.tile, sq.item.kind != ItemKind::None);
        if matches!(tile, Tile::Block | Tile::Hammered) {
            let item = self.random_item();
            let sq = self.square_mut(pos);
            sq.tile = Tile::Empty;
            sq.item = item;
        } else if tile == Tile::Empty && has_item {
            self.square_mut(pos).item = Item::new(ItemKind::None, self.now);
        }
        if let Some(i) = bomb.and_then(|id| self.bombs.iter().position(|b| b.id == id)) {
            let bomb = self.bombs.remove(i);
            self.explode_bomb(bomb);
        }
        for i in 0..self.players.len() {
            if self.in_rocket_blast(i, pos, spot) {
                self.hurt(i, ROCKET_DAMAGE, ExplosionKind::Rocket);
            }
        }
    }

    // --- Angel of Death --------------------------------------------------------------------------

    pub(crate) fn summon_angel(&mut self, i: usize) {
        self.players[i].has_angel = true;
        self.sound(Sound::AngelArrive);
        if let Some(enemy) = self.random_enemy(i) {
            self.angel =
                Some(Angel { target: self.players[enemy].pos, phase: AngelPhase::Arriving, since: self.now });
        }
    }

    fn update_angel(&mut self) {
        let now = self.now;
        let Some(angel) = &mut self.angel else { return };
        match angel.phase {
            AngelPhase::Arriving if now - angel.since >= Angel::ARRIVE_MS => {
                angel.phase = AngelPhase::Waiting;
                angel.since += Angel::ARRIVE_MS + 1_000;
            }
            AngelPhase::Waiting if now >= angel.since => {
                angel.phase = AngelPhase::Fired;
                angel.since += 1_000;
                let target = angel.target;
                self.angel_fire(target);
            }
            AngelPhase::Fired if now >= angel.since => angel.phase = AngelPhase::Leaving,
            AngelPhase::Leaving if now - angel.since > Angel::LEAVE_MS => self.angel = None,
            _ => {}
        }
    }

    /// Clears a strip five tiles wide from top to bottom, barriers included.
    fn angel_fire(&mut self, target: Pos) {
        self.sound(Sound::AngelFire);
        for x in (target.x - 2).max(0)..=(target.x + 2).min(self.width - 1) {
            for y in 0..self.height {
                let pos = Pos::new(x, y);
                let empty = Item::new(ItemKind::None, self.now);
                let sq = self.square_mut(pos);
                sq.tile = Tile::Empty;
                sq.item = empty;
                self.add_explosion(pos, MAX_STRENGTH, Shape::Vertical, ExplosionKind::Angel);
            }
        }
    }

    // --- Earthquake ------------------------------------------------------------------------------

    pub(crate) fn start_quake(&mut self) {
        self.rockets.clear();
        if self.quake.is_none() {
            self.quake = Some(Quake { since: self.now, shuffled: false });
            self.sound(Sound::Earthquake);
        }
    }

    fn update_quake(&mut self) {
        let now = self.now;
        let Some(quake) = &mut self.quake else { return };
        if now - quake.since < QUAKE_MS {
            return;
        }
        if quake.shuffled {
            self.quake = None;
            return;
        }
        *quake = Quake { since: now, shuffled: true };
        if self.smooth {
            self.settle();
        }
        // Try again if the living players ended up walled off from each other.
        for _ in 0..25 {
            self.shuffle();
            if self.living_players_connected() {
                break;
            }
        }
    }

    fn shuffle(&mut self) {
        for x in 0..self.width {
            for y in 0..self.height {
                let a = Pos::new(x, y);
                let tx = self.rng.below(self.width as u32) as i32;
                let b = Pos::new(tx, self.rng.below(self.height as u32) as i32);
                if a == b {
                    continue;
                }
                let (ia, ib) = (self.index(a).unwrap(), self.index(b).unwrap());
                self.squares.swap(ia, ib);
                let swap = |p: &mut Pos| {
                    if *p == a {
                        *p = b;
                    } else if *p == b {
                        *p = a;
                    }
                };
                self.bombs.iter_mut().for_each(|e| swap(&mut e.pos));
                self.explosions.iter_mut().for_each(|e| swap(&mut e.pos));
                self.players.iter_mut().for_each(|e| swap(&mut e.pos));
            }
        }
    }

    fn living_players_connected(&self) -> bool {
        let mut living = self.players.iter().filter(|p| p.is_alive());
        let Some(first) = living.next() else { return true };
        living.all(|p| path::find(self, first.pos, p.pos).len() > 1)
    }

    // --- Comparing games -------------------------------------------------------------------------

    /// A fingerprint of the game state. Two machines playing together must always agree on it.
    pub fn checksum(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        self.write_state(&mut |v| {
            for byte in v.to_le_bytes() {
                hash = (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3);
            }
        });
        hash
    }

    /// Feeds everything that matters to `out`. The checksums in tests/java_games.txt are of the same list from the original.
    pub fn write_state(&self, out: &mut impl FnMut(i64)) {
        out(self.now);
        out(self.rng.state() as i64);
        for p in &self.players {
            p.write_state(out);
        }
        for s in &self.squares {
            out(s.tile as i64);
            out(s.item.kind as i64);
            out(s.item.charges as i64);
            out(s.fires as i64);
            out(s.banana_peel as i64);
            out(s.bomb.is_some() as i64);
            out(s.block_look as i64 * 3 + s.barrier_look as i64);
        }
        out(self.bombs.len() as i64);
        for b in &self.bombs {
            for v in [b.pos.x as i64, b.pos.y as i64, b.owner as i64, b.explodes_at.unwrap_or(-1)] {
                out(v);
            }
        }
        out(self.rockets.len() as i64);
        for r in &self.rockets {
            for v in [r.pos.x as i64, r.pos.y as i64, r.owner as i64, r.target as i64] {
                out(v);
            }
        }
        out(self.explosions.len() as i64);
        for e in &self.explosions {
            for v in [e.pos.x as i64, e.pos.y as i64, e.strength as i64, e.shape as i64, e.kind as i64] {
                out(v);
            }
        }
        out(self.angel.as_ref().map_or(-1, |a| a.phase as i64));
        out(self.quake.as_ref().map_or(-1, |q| q.shuffled as i64));
        if self.smooth {
            self.write_offsets(out);
        }
    }

    /// For tests and tools: puts an item on an empty tile that has none.
    pub fn place_item(&mut self, pos: Pos, kind: ItemKind) {
        let now = self.now;
        if self.is_walkable(pos) && self.square(pos).is_some_and(|s| s.item.kind == ItemKind::None) {
            self.square_mut(pos).item = Item::new(kind, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes() -> impl Iterator<Item = (i32, i32)> {
        (5..=99).step_by(2).flat_map(|w| (5..=99).step_by(2).map(move |h| (w, h)))
    }

    #[test]
    fn everybody_starts_apart_with_somewhere_to_hide() {
        for (width, height) in sizes() {
            for players in 2..=most_players(width, height) {
                let spawns = spawns(width, height, players);
                assert_eq!(spawns.len(), players);
                for (i, a) in spawns.iter().enumerate() {
                    assert!(a.x >= 0 && a.y >= 0 && a.x < width && a.y < height, "{width}x{height}: {a:?}");
                    assert!(a.x % 2 == 0 && a.y % 2 == 0, "{width}x{height}: {a:?} has only one way out");
                    for b in &spawns[..i] {
                        assert!(a.distance(*b) >= 4, "{width}x{height}, {players} players: {a:?} and {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn starts_are_clear_of_blocks() {
        for seed in 0..50 {
            let world = World::new(Config { players: 8, width: 13, height: 7, ..Config::default() }, seed);
            for p in &world.players {
                assert_eq!(world.square(p.pos).unwrap().tile, Tile::Empty);
                let free = |d: &&Dir| world.square(p.pos + **d).is_some_and(|s| s.tile == Tile::Empty);
                let ways: Vec<_> = Dir::ALL.iter().filter(free).collect();
                assert!(ways.iter().any(|d| matches!(d, Dir::Up | Dir::Down)), "{:?}: {ways:?}", p.pos);
                assert!(ways.iter().any(|d| matches!(d, Dir::Left | Dir::Right)), "{:?}: {ways:?}", p.pos);
            }
        }
    }

    #[test]
    fn small_boards_take_fewer_players() {
        assert_eq!([(5, 5), (7, 7), (9, 5), (5, 13), (21, 11)].map(|(w, h)| most_players(w, h)), [4, 4, 6, 8, 8]);
    }
}
