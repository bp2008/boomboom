use crate::{
    Bots, Coop, Dir, Experiments, Feast, Floor, Guess, Item, ItemKind, Level, Morsel, Npc, Offset, Player, PlayerInput, Pos, Rates, Rng, Spray, Stopwatch,
    Hazards, Shot, Storm, Strike, TICK_MS, Terrain, Thing, Werewolf, arena, coop, exact_step_delay, path, step_delay,
};

/// How long an explosion stays at each strength on its way down to nothing.
pub const FADE_MS: i64 = 50;
/// Of the flames of a bomb, at their hottest. Their damage goes with it.
pub const MAX_STRENGTH: i32 = 8;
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
    pub experiments: Experiments,
    pub rates: Rates,
    /// Who is no person. That only matters for when a round is over.
    pub bots: Bots,
}

/// How a round ended for somebody.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standing {
    Won,
    Tied,
    Lost,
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
        Config { level: Level::Forest, players: 2, width: 21, height: 11, veteran: false, smooth: false, experiments: Experiments::NONE, rates: Rates::default(), bots: Default::default() }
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
    /// A block that looks back at you. See wolf.rs. In the graveyard, a stone with a curse on it.
    pub has_eyes: bool,
    /// What is left of the ground.
    pub floor: Floor,
    /// When it gives way under somebody, or 0.
    pub gives_way: i64,
    /// Something to eat for a glutton.
    pub morsel: Option<Morsel>,
    /// No part of the board, but only there because that is not a rectangle. For the rules it is a barrier.
    pub is_outside: bool,
    pub terrain: Terrain,
    /// This block has the relic of the level in it.
    pub has_relic: bool,
    /// And this one a piece of the puzzle.
    pub has_piece: bool,
    /// A conveyor belt, and which way it runs. See robots.rs.
    pub belt: Option<Dir>,
    /// Bubbles rise there, on a level under water. See temple.rs.
    pub has_air: bool,
    /// What an arena is built around. No earthquake moves it, and nothing gets through its floor.
    pub is_fixed: bool,
}

impl Square {
    pub(crate) fn new(block_look: u8, barrier_look: u8) -> Self {
        Square {
            tile: Tile::Empty,
            item: Item::new(ItemKind::None, 0),
            banana_peel: false,
            block_look,
            barrier_look,
            bomb: None,
            fires: 0,
            was_burning: false,
            has_eyes: false,
            floor: Floor::Whole,
            gives_way: 0,
            morsel: None,
            is_outside: false,
            terrain: Terrain::Land,
            has_relic: false,
            has_piece: false,
            belt: None,
            has_air: false,
            is_fixed: false,
        }
    }
    pub fn is_burning(&self) -> bool {
        self.fires > 0
    }
    /// Without any bomb or fire.
    pub(crate) fn put_out(&mut self) {
        (self.bomb, self.fires, self.was_burning) = (None, 0, false);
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
    /// A belt moves it, and only as far as the next tile.
    pub(crate) is_carried: bool,
    /// Has a shell, so that nothing from outside sets it off.
    pub shelled: bool,
    /// Goes through the floor.
    pub digs: bool,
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
    pub(crate) next_fade: i64,
    /// All flames of one bomb or shot have the same number.
    burst: u32,
    /// The way they run from where they started, unless it is right there.
    pub way: Option<Dir>,
    /// How many tiles from there.
    pub reach: i32,
}

/// Where a flame comes from. See the same fields of [`Explosion`].
#[derive(Clone, Copy)]
struct Origin {
    burst: u32,
    way: Option<Dir>,
    reach: i32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rocket {
    pub id: u32,
    pub pos: Pos,
    pub offset: Offset,
    pub owner: usize,
    /// Whom it chases while nobody is a werewolf.
    pub target: usize,
    pub heading: Dir,
    pub(crate) move_delay: i64,
    /// How fast it is, in thousandths of the speed it starts with. Only for smooth movement.
    pub pace: i32,
    /// How far it is to where it has to turn, or [`i32::MAX`] if it goes straight on to the end.
    pub(crate) straight: i32,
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
    // Those of the woods.
    Howl,
    Growl,
    Leap,
    Bite,
    Claw,
    /// A block falls to pieces.
    Smash,
    WolfHurt,
    WolfDies,
    /// Somebody becomes a werewolf.
    Transform,
    /// And rushes ahead.
    Dash,
    TorchesOut,
    TorchesLit,
    // Those of the experiments, and of the graveyard.
    TimeStops,
    TimeGoesOn,
    FeastBegins,
    CandyEaten,
    ChiliEaten,
    ImpEaten,
    GluttonCaught,
    FeastEnds,
    FloorCracks,
    FloorBreaks,
    /// Somebody falls into a hole.
    Fall,
    EggLaid,
    EggHatches,
    /// Somebody has a facehugger.
    Caught,
    AlienBorn,
    AlienBites,
    AlienHurt,
    AlienDies,
    Spray,
    Siren,
    Steal,
    MommetPlaced,
    MommetGone,
    /// Something hits a turtle shell.
    Clank,
    DeadRise,
    ZombieMoans,
    ZombieDies,
    // Later ones.
    BusterLaid,
    BusterBlast,
    // Those of the co-op levels.
    /// Some more of them are on their way.
    AliensCome,
    /// Somebody is back.
    Resurrected,
    /// Everybody has got to the end of a stage.
    StageLeft,
    BossRoars,
    BossHurt,
    BossDies,
    /// Nobody is left, and it is over.
    AllDead,
    // Those of the later ones. See maps.rs.
    CannonFires,
    TentacleRises,
    TentacleSlams,
    RockCracks,
    RockFalls,
    DragonBreathesIn,
    DragonBreathes,
    DragonHurt,
    DragonDies,
    TrainWhistles,
    GantryPasses,
    TrainBrakes,
    TargetHit,
    /// There is a way on now.
    WayOpens,
    TimeRunsOut,
    RelicFound,
    HandCannonFires,
    Thunder,
    RevolverFires,
    RevolverLoads,
    FoesCome,
    PirateHurt,
    PirateDies,
    Slash,
    GunAims,
    GunFires,
    BonesHurt,
    BonesFall,
    BonesRise,
    WhelpHurt,
    WhelpDies,
    WhelpSpits,
    RaptorsCall,
    RaptorLeaps,
    RaptorHurt,
    RaptorDies,
    Spits,
    NestHurt,
    NestLost,
    RexSteps,
    RexRoars,
    RexBites,
    BeastSnarls,
    BeastRuns,
    BeastCrashes,
    BeastHurt,
    BeastDies,
    LavaBombFalls,
    LavaBombLands,
    BoomerangFlies,
    KeyPressed,
    WordTyped,
    CatGrowls,
    CatSlams,
    ToysCome,
    CorkPops,
    TinHurt,
    TinDies,
    MouseSqueaks,
    MouseWinds,
    MouseDies,
    PieceFound,
    ToyTrainWhistles,
    ToyTrainRolls,
    ToyTrainHits,
    JackRattles,
    JackPops,
    JackAims,
    JackPunches,
    JackHurt,
    JackDies,
    BallFlies,
    BallLands,
    BubbleBlown,
    BubblePops,
    RobotsCome,
    RobotHurt,
    RobotDies,
    SawTurns,
    SawCuts,
    DroneZaps,
    RamHisses,
    RamSlams,
    LiftCharges,
    CellTaken,
    CellPlaced,
    CellDropped,
    GateBurns,
    RailGunFires,
    CoreOpens,
    CoreSwallows,
    CoreShuts,
    CoreHurt,
    CoreDies,
    BeltsTurn,
    BeamHums,
    SlagBoils,
    SlagFlows,
    WeldAims,
    WeldSparks,
    AirTaken,
    AirLow,
    AirGone,
    MirrorTurns,
    EyeLit,
    TurtleSings,
    TurtleHurt,
    TurtleLost,
    SeaFolkCome,
    CrabPinches,
    CrabHurt,
    CrabDies,
    JellyGlows,
    JellyZaps,
    JellyDies,
    TridentWave,
    CrystalRings,
    AnglerGrowls,
    AnglerRushes,
    AnglerSucks,
    AnglerSnaps,
    AnglerDazzled,
    AnglerFalls,
    AnglerHurt,
    AnglerDies,
    WindRises,
    FireLit,
    FireOut,
    SkyFolkCome,
    GremlinGnaws,
    GremlinHurt,
    GremlinDies,
    BuzzardScreams,
    BuzzardDies,
    EngineStops,
    EngineStarts,
    ShipSinks,
    ShipLost,
    GrapnelFires,
    GrapnelHolds,
    BoltCrackles,
    BoltStrikes,
    RodCharged,
    RocScreams,
    RocBeats,
    RocDives,
    RocFalls,
    RocLands,
    RocHurt,
    RocDies,
    ShowFolkCome,
    DuckQuacks,
    DuckHit,
    GoldDuckHit,
    MusicStops,
    SeatTaken,
    CrowdCheers,
    Buzzer,
    ClownHonks,
    PieFlies,
    PieSplats,
    ClownHurt,
    ClownDies,
    HoundSqueaks,
    BalloonPops,
    RabbitMade,
    RabbitGone,
    WandWaved,
    HatsLand,
    HatsSwap,
    HatEmpty,
    HoopLit,
    HoopRolls,
    CardsFan,
    CardsFly,
    BallsJuggled,
    RingmasterLaughs,
    RingmasterCaught,
    RingmasterHurt,
    RingmasterVanishes,
    RingmasterDies,
    ClawLifted,
    ClawSlams,
    TailSwings,
    TailSweeps,
    WingsSpread,
    WingsBeat,
    CaptainSwings,
    GatlingWinds,
    GatlingFires,
    DynamiteLit,
    RelicDropped,
    HammerSwings,
    HammerSlams,
}

/// Something the player should hear or see, reported once.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Sound(Sound),
    /// This bomb's fuse started burning.
    FuseLit(u32),
    /// This bomb's fuse stopped, by exploding or by turning into a detonator bomb.
    FuseOut(u32),
    /// This player picked something up.
    Picked(usize, ItemKind),
}

pub(crate) const ITEMS: usize = ItemKind::ALL.len();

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

impl Default for Deeds {
    fn default() -> Self {
        Deeds { bombs: 0, picked: [0; ITEMS], used: [0; ITEMS], died_at: None }
    }
}

impl Level {
    pub(crate) fn footstep(self, stage: u8) -> Sound {
        match self {
            Level::Snow => Sound::FootstepsSnow,
            Level::Forest | Level::Woods | Level::Graveyard => Sound::FootstepsGrass,
            Level::Desert | Level::Wasteland | Level::Planet | Level::PlanetCoop => Sound::FootstepsGravel,
            // Sand and rock first, then planks and boards.
            Level::ValleyCoop => if stage == 0 { Sound::FootstepsGrass } else { Sound::FootstepsGravel },
            Level::PirateCoop if stage == 0 => Sound::FootstepsGravel,
            Level::DragonCoop if stage == 1 => Sound::FootstepsGravel,
            // The floor of the abyss is sand.
            Level::TempleCoop if stage == 2 => Sound::FootstepsGravel,
            Level::SkyCoop => [Sound::FootstepsGrass, Sound::FootstepsTile, Sound::FootstepsGravel][stage.min(2) as usize],
            Level::CarnivalCoop => [Sound::FootstepsGravel, Sound::FootstepsTile, Sound::FootstepsGravel][stage.min(2) as usize],
            // On a carpet nothing is to be heard but a rustle.
            Level::ToyCoop if stage == 1 => Sound::FootstepsGrass,
            Level::PirateCoop | Level::DragonCoop | Level::TrainCoop | Level::ToyCoop | Level::FactoryCoop | Level::TempleCoop => Sound::FootstepsTile,
            Level::Temple | Level::Retro | Level::BoomBoom => Sound::FootstepsTile,
            _ => match self.origin() {
                Some((level, stage)) => level.footstep(stage),
                None => Sound::FootstepsTile,
            },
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
    pub wolf: Option<Werewolf>,
    /// What walks by itself, but for the werewolf. See npc.rs.
    pub npcs: Vec<Npc>,
    /// What stands around and has health. See things.rs.
    pub things: Vec<Thing>,
    /// Foam in the air.
    pub sprays: Vec<Spray>,
    /// What is about to hit somewhere. See threats.rs.
    pub strikes: Vec<Strike>,
    pub shots: Vec<Shot>,
    pub storms: Vec<Storm>,
    pub slugs: Vec<crate::Slug>,
    pub waves: Vec<crate::Wave>,
    pub hooks: Vec<crate::Hook>,
    pub spells: Vec<crate::Spell>,
    pub stopwatch: Option<Stopwatch>,
    pub feast: Option<Box<Feast>>,
    /// Who has picked it up during this step.
    pub(crate) next_feast: Option<usize>,
    /// Which stage it is, and what else there is only where everybody is on the same side.
    pub coop: Option<Coop>,
    /// What goes on by itself. See arena.rs.
    pub hazards: Hazards,
    /// So long everything stands still, in milliseconds.
    pub pause: i64,
    pub experiments: Experiments,
    /// How often everything comes out of blocks.
    pub rates: Rates,
    pub bots: Bots,
    pub(crate) next_npc_id: u32,
    /// What happened during the last step.
    pub events: Vec<Event>,
    /// Only where a round is shown before it is certain. See guess.rs.
    pub(crate) guess: Guess,
    pub tally: Tally,
    pub(crate) rng: Rng,
    pub(crate) squares: Vec<Square>,
    /// How many of them have eyes.
    pub(crate) eyes: usize,
    /// The werewolf of the woods has been called. Stays so when it is dead.
    pub was_hunted: bool,
    angel_item_used: bool,
    next_bomb_id: u32,
    next_rocket_id: u32,
    next_burst: u32,
    /// Keeps to the rules of the Java game where they have changed since.
    is_original: bool,
}

impl World {
    pub fn new(config: Config, seed: u64) -> Self {
        let Config { level, players, width, height, veteran, smooth, experiments, rates, bots } = config;
        let (width, height) = level.size().unwrap_or((width, height));
        assert!(width >= 3 && height >= 3 && width % 2 == 1 && height % 2 == 1, "bad board size {width}x{height}");
        let most = most_players(width, height);
        assert!((2..=most).contains(&players), "{players} players on a board for 2 to {most}");
        let mut rng = Rng::new(seed);

        let coop = level.is_coop().then(|| coop::begin(level, players, &mut rng));
        let mut squares = vec![Square::new(0, 0); (width * height) as usize];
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
        let (squares, spawns, coop) = match coop {
            Some((squares, spawns, coop)) => (squares, spawns, Some(coop)),
            None => (squares, spawns, None),
        };
        let mut squares = squares;
        let hazards = match &coop {
            Some(coop) => coop.hazards(0),
            None if level.is_arena() => arena::build(level, &mut squares, (width, height), &spawns, &mut rng),
            None => Hazards::default(),
        };

        let mut world = World {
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
            wolf: None,
            npcs: vec![],
            things: vec![],
            sprays: vec![],
            strikes: vec![],
            shots: vec![],
            storms: vec![],
            slugs: vec![],
            waves: vec![],
            hooks: vec![],
            spells: vec![],
            stopwatch: None,
            feast: None,
            next_feast: None,
            coop,
            hazards,
            pause: 0,
            experiments,
            rates,
            bots,
            next_npc_id: 0,
            events: vec![],
            guess: Guess::default(),
            tally: Tally {
                appeared: [0; ITEMS],
                players: vec![Deeds::default(); players],
            },
            rng,
            squares,
            eyes: 0,
            was_hunted: false,
            angel_item_used: false,
            next_bomb_id: 0,
            next_rocket_id: 0,
            next_burst: 0,
            is_original: false,
        };
        world.open_eyes();
        world.furnish();
        if level.is_arena() {
            world.hide_relics();
        }
        world
    }

    /// Only for the comparison with the Java game: undoes the few changes to its rules.
    #[doc(hidden)]
    pub fn follow_original(&mut self) {
        self.is_original = true;
    }

    /// Moves the game on by [`TICK_MS`]. Missing inputs count as untouched controls.
    pub fn step(&mut self, inputs: &[PlayerInput]) {
        self.now += TICK_MS;
        self.events.clear();
        self.guess.clear();
        for i in 0..self.players.len().min(inputs.len()) {
            if inputs[i].quits && !self.players[i].is_gone && !self.players[i].is_boss() {
                self.take_out(i);
            }
        }
        if self.pause > 0 {
            self.pause -= TICK_MS;
            return self.shift_all(TICK_MS);
        }
        if self.is_howling() {
            self.stand_still(TICK_MS);
            self.update_wolf();
            return;
        }
        if self.feast.is_some() {
            return self.update_feast(inputs);
        }
        if let Some(owner) = self.stopwatch.as_ref().filter(|_| self.is_time_stopped()).map(|w| w.owner) {
            let input = self.input_of(owner, inputs);
            self.update_stopped(&input);
            return self.begin_feast();
        }
        self.update_quake();
        self.clear_burnt_squares();
        self.spread_disease();
        let are_foes_held = self.are_foes_held();
        if are_foes_held {
            self.hold_foes();
        }
        for i in 0..self.players.len() {
            if are_foes_held && self.players[i].is_boss() {
                continue;
            }
            let input = self.input_of(i, inputs);
            self.guess.acts = Some(i);
            self.update_player(i, &input);
            self.guess.acts = None;
        }
        self.update_angel();
        self.update_rockets();
        self.run_belts();
        self.update_bombs();
        self.update_explosions();
        self.update_wolf();
        if self.has_news() {
            self.update_aliens_inside();
            self.update_npcs();
            self.update_things();
            self.update_floor();
            self.update_sprays();
            self.update_shots();
            self.update_strikes();
            self.update_waves();
        }
        self.count_eyes();
        self.begin_feast();
        self.update_coop();
        self.update_hazards();
    }

    /// Whether anything of the graveyard or the experiments can happen at all.
    pub(crate) fn has_news(&self) -> bool {
        matches!(self.level, Level::Graveyard | Level::Planet) || self.level.is_coop() || self.level.is_arena() || self.experiments != Experiments::NONE
    }

    // --- Looking at the board --------------------------------------------------------------------

    /// What it sounds like to walk here.
    pub(crate) fn footstep(&self) -> Sound {
        let (level, stage) = self.place();
        level.footstep(stage)
    }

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
    /// Those who have not died yet, not even once.
    pub fn humans(&self) -> usize {
        self.players.iter().filter(|p| p.is_human()).count()
    }
    /// One player or nobody is left. The game keeps running so the winner can celebrate. Zombies can't win, but as
    /// long as there are any, nobody else has won yet either. Where everybody is on the same side, all of them have
    /// died or the boss has.
    ///
    /// Bots who are left when all people are dead share the round.
    pub fn is_over(&self) -> bool {
        if let Some(coop) = &self.coop {
            return coop.outcome.is_some();
        }
        let humans = self.humans();
        humans == 0 || humans == 1 && self.alive() == 1 || self.is_up_to_bots()
    }
    /// Nobody wants to watch bots who are the only ones left. Unless there was nobody else from the start.
    fn is_up_to_bots(&self) -> bool {
        let mut people = self.players.iter().enumerate().filter(|(i, p)| !self.bots.has(*i) && !p.is_boss()).peekable();
        people.peek().is_some() && people.all(|(_, p)| !p.is_alive())
    }
    /// What a round that is over was for this player. Whoever is left without having won shares it, and if nobody is
    /// left, everybody does.
    pub fn standing(&self, player: usize) -> Standing {
        match self.winner() {
            Some(winner) if winner == player => Standing::Won,
            None if self.players[player].is_human() || self.humans() == 0 => Standing::Tied,
            _ => Standing::Lost,
        }
    }
    /// Only if nobody else is left.
    pub fn winner(&self) -> Option<usize> {
        let mut left = self.players.iter().enumerate().filter(|(_, p)| p.is_human()).map(|(i, _)| i);
        let first = left.next().filter(|_| self.is_over() && self.coop.is_none())?;
        left.next().is_none().then_some(first)
    }

    pub fn is_walkable(&self, p: Pos) -> bool {
        self.square(p).is_some_and(|s| s.tile == Tile::Empty && s.bomb.is_none()) && !self.has_thing(p)
    }
    pub(crate) fn has_bomb(&self, p: Pos) -> bool {
        self.square(p).is_some_and(|s| s.bomb.is_some())
    }
    pub(crate) fn has_fire(&self, p: Pos) -> bool {
        self.square(p).is_some_and(|s| s.fires > 0)
    }
    pub(crate) fn has_player(&self, p: Pos) -> bool {
        self.players.iter().any(|pl| pl.pos == p && !pl.is_gone)
    }
    /// Rolling and line bombs stop at blocks, bombs, players and items.
    pub(crate) fn bomb_can_enter(&self, p: Pos) -> bool {
        self.is_walkable(p) && !self.has_player(p) && !self.has_wolf(p) && !self.has_npc(p) && self.square(p).is_some_and(|s| s.item.kind == ItemKind::None)
    }
    /// Bunker busters don't count.
    pub(crate) fn bombs_of(&self, player: usize) -> i32 {
        self.bombs.iter().filter(|b| b.owner == player && !b.digs).count() as i32
    }

    pub(crate) fn sound(&mut self, sound: Sound) {
        if let Some(i) = self.guess.acts.filter(|i| self.is_guessed(*i)) {
            self.guess.doubtful.push((i, Event::Sound(sound)));
        } else {
            self.events.push(Event::Sound(sound));
        }
    }

    // --- Board -----------------------------------------------------------------------------------

    pub(crate) fn random_item(&mut self) -> Item {
        if self.needs_resurrection() {
            self.tally.appeared[ItemKind::Resurrection as usize] += 1;
            return Item::new(ItemKind::Resurrection, self.now);
        }
        loop {
            let mut kind = self.rates.draw(self.level, self.experiments, &mut self.rng);
            if kind == ItemKind::AngelOfDeath {
                // Only one per round.
                if self.angel_item_used && !self.rates.is_only_angels(self.level, self.experiments) {
                    continue;
                } else if self.angel_item_used {
                    kind = ItemKind::None;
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
                self.squares[i].item = self.item_inside(Pos::new(i as i32 / self.height, i as i32 % self.height));
                self.maybe_lay_egg(i);
            }
            let sq = &mut self.squares[i];
            if burning && sq.item.kind != ItemKind::WerewolfHead && !sq.item.kind.is_precious() && sq.item.kind != ItemKind::None {
                sq.item = Item::new(ItemKind::None, self.now);
            }
            sq.was_burning = burning;
        }
    }

    /// In a co-op level the dead neither have a disease nor catch one, as the others have to get past them.
    fn spread_disease(&mut self) {
        let is_coop = self.level.is_coop();
        for i in 0..self.players.len() {
            if self.players[i].is_sick() && !self.players[i].is_gone {
                for j in 0..self.players.len() {
                    if j != i && self.touching(i, j) && (!is_coop || self.players[j].is_alive()) {
                        self.players[j].infect(self.now);
                    }
                }
            }
        }
    }

    pub(crate) fn take_banana_peel(&mut self, p: Pos) -> bool {
        if self.square(p).is_some_and(|s| s.banana_peel) && self.guess.acts.is_some_and(|i| self.waits_for(i)) {
            return false;
        }
        std::mem::take(&mut self.square_mut(p).banana_peel)
    }

    pub(crate) fn hammer(&mut self, p: Pos) {
        let Some(sq) = self.square(p) else { return };
        if sq.item.kind != ItemKind::None || sq.bomb.is_some() || self.has_player(p) || self.has_wolf(p) || self.has_npc(p) || self.has_thing(p) {
            return;
        }
        if sq.floor == Floor::Hole {
            // Boards across it.
            self.square_mut(p).floor = Floor::Whole;
            return self.sound(Sound::HammerCreate);
        }
        if sq.has_relic || sq.has_piece {
            return self.open_block(p);
        }
        let mut hit_rocket = false;
        while let Some(i) = self.rockets.iter().position(|r| r.pos == p) {
            let rocket = self.rockets.remove(i);
            self.explode_rocket(p, None, Self::rocket_spot(&rocket), None, rocket.owner);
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
        if tile == Tile::Hammered && !self.is_original {
            self.stop_fire(p);
        }
    }

    /// Somebody put a block right into the flames. They end there now, and the block survives, unless
    /// it stands where they started.
    fn stop_fire(&mut self, p: Pos) {
        let cuts: Vec<Origin> = (self.explosions.iter().filter(|e| e.pos == p && e.way.is_some()))
            .map(|e| Origin { burst: e.burst, way: e.way, reach: e.reach })
            .collect();
        let mut list = std::mem::take(&mut self.explosions);
        list.retain(|e| {
            let is_cut = cuts.iter().any(|c| c.burst == e.burst && c.way == e.way && c.reach <= e.reach);
            if is_cut {
                self.square_mut(e.pos).fires -= 1;
            }
            !is_cut
        });
        self.explosions = list;
        let sq = self.square_mut(p);
        sq.was_burning &= sq.fires > 0;
    }

    // --- Players ---------------------------------------------------------------------------------

    pub(crate) fn damage(amount: i32, kind: ExplosionKind) -> i32 {
        match kind {
            ExplosionKind::Angel => amount * 2,
            ExplosionKind::Rocket => amount,
            _ => amount.min(MAX_DAMAGE_AT_ONCE),
        }
    }

    /// `way` is where it was going, if it came from anywhere.
    pub(crate) fn hurt(&mut self, i: usize, amount: i32, kind: ExplosionKind, way: Option<Dir>) {
        let p = &self.players[i];
        let holy = matches!(kind, ExplosionKind::Aura | ExplosionKind::Angel);
        if !p.is_alive() || (holy && p.item.kind == ItemKind::HolyChalice) {
            return;
        }
        self.harm_from(i, Self::damage(amount, kind), way);
    }

    /// The same for flames and rockets, which a turtle shell keeps off if they come from behind.
    fn burn(&mut self, i: usize, amount: i32, kind: ExplosionKind, way: Option<Dir>) {
        if !way.is_some_and(|way| self.shell_stops(i, way)) {
            self.hurt(i, amount, kind, way);
        }
    }

    /// The same for claws and teeth.
    pub(crate) fn strike(&mut self, i: usize, amount: i32, way: Dir) {
        if !self.shell_stops(i, way) {
            self.harm_from(i, amount, Some(way));
        }
    }

    /// Whether a turtle shell is in the way of something that comes that way.
    fn shell_stops(&mut self, i: usize, way: Dir) -> bool {
        let p = &mut self.players[i];
        let stops = p.item.kind == ItemKind::TurtleShell && p.is_alive() && way == p.facing;
        if stops && self.now >= p.clanked + 300 {
            p.clanked = self.now;
            self.sound(Sound::Clank);
        }
        stops
    }

    /// Whatever it was, somebody alive loses this much health.
    pub(crate) fn harm(&mut self, i: usize, amount: i32) {
        self.harm_from(i, amount, None);
    }

    /// The same for something that came that way. If it hits their face, it kills what sits there.
    pub(crate) fn harm_from(&mut self, i: usize, amount: i32, way: Option<Dir>) {
        let now = self.now;
        if self.is_time_stopped() && self.stopwatch.as_ref().is_some_and(|w| w.owner == i) || self.players[i].is_rising(now) || self.is_safe(i) {
            return;
        }
        if self.waits_for(i) {
            return;
        }
        let p = &mut self.players[i];
        if way == Some(p.facing.opposite()) && p.has_hugger(now) {
            p.alien = None;
            self.sound(Sound::AlienDies);
        }
        let p = &mut self.players[i];
        let amount = if p.is_ghostly(now) { p.half_of(amount) } else { amount };
        // Rabbits are small.
        let amount = if p.is_rabbit(now) { 2 * amount } else { amount };
        p.health = (p.health - amount).max(0);
        let sound = match (p.is_werewolf(), p.health) {
            _ if p.is_boss() => Sound::BossHurt,
            (false, _) => Sound::Hurt,
            (true, 0) => Sound::WolfDies,
            (true, _) => Sound::WolfHurt,
        };
        self.sound(sound);
        if self.players[i].health == 0 {
            self.die(i);
        }
    }

    /// Somebody has no health left. In the graveyard that is not the end, but only once.
    pub fn die(&mut self, i: usize) {
        self.players[i].health = 0;
        self.players[i].fell = None;
        if self.feast.is_some() {
            return; // which is dealt with when everything is back
        }
        if self.players[i].alien.take().is_some() {
            self.hatch_alien(i);
        }
        if self.level == Level::Graveyard && self.players[i].undead.is_none() {
            return self.turn_undead(i);
        }
        self.tally.players[i].died_at = Some(self.now);
        self.drop_relic(i);
        self.put_down(i);
        if self.level.is_coop() {
            self.players[i].sick_since = None;
            // Nobody else has their detonator, and the others still need the way.
            for bomb in 0..self.bombs.len() {
                if self.bombs[bomb].owner == i && self.bombs[bomb].explodes_at.is_none() {
                    self.set_fuse(bomb, ItemKind::None);
                }
            }
        }
    }

    /// Somebody has left the game, and so does their player: at once, and without a body. The others get what everybody
    /// may need, and nobody has to wait for bombs that only they could set off.
    pub(crate) fn take_out(&mut self, i: usize) {
        let now = self.now;
        // During a feast, everybody comes back from what was before it.
        if let Some(feast) = &mut self.feast {
            feast.saved.take_out(i);
        }
        let died = &mut self.tally.players[i].died_at;
        *died = died.or(Some(now));
        let p = &mut self.players[i];
        let was_alive = p.is_alive();
        (p.is_gone, p.health, p.fell, p.alien, p.sick_since, p.dash, p.claws, p.undead) = (true, 0, None, None, None, None, None, None);
        p.drop_wishes();
        if was_alive && self.feast.is_none() {
            self.drop_relic(i);
            self.put_down(i);
        }
        for bomb in 0..self.bombs.len() {
            if self.bombs[bomb].owner == i && self.bombs[bomb].explodes_at.is_none() {
                self.set_fuse(bomb, ItemKind::None);
            }
        }
    }

    fn random_enemy(&mut self, of: usize) -> Option<usize> {
        let enemies: Vec<usize> = (0..self.players.len()).filter(|j| *j != of && self.players[*j].is_alive() && !self.are_friends(of, *j)).collect();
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
            // The other one may have been flying.
            for who in [i, other] {
                if self.is_hole(self.players[who].pos) && !self.players[who].has_angel {
                    self.land(who, self.players[who].pos);
                }
            }
        }
    }

    /// Back to the player's own corner, or to an enemy's if already there.
    pub(crate) fn teleport(&mut self, i: usize) {
        let mut to = self.players[i].spawn;
        if self.players[i].pos == to {
            if self.level.is_coop() {
                // All start at the same place, so it leads to somebody.
                let others: Vec<usize> = (0..self.players.len()).filter(|j| *j != i && self.players[*j].is_alive()).collect();
                let friends: Vec<usize> = others.iter().copied().filter(|j| self.are_friends(i, *j)).collect();
                let from = if friends.is_empty() { others } else { friends };
                let Some(other) = from.get(self.rng.below(from.len().max(1) as u32) as usize) else { return };
                to = self.players[*other].pos;
            } else {
                let Some(enemy) = self.random_enemy(i) else { return };
                to = self.players[enemy].spawn;
            }
        }
        self.land(i, to);
    }

    /// Puts a player there, or as close as there is room. Never onto a hole, and onto cracks only if there is
    /// nothing else.
    pub(crate) fn land(&mut self, i: usize, to: Pos) {
        let nearest = |floor: Floor| {
            let is_free = |(p, s): &(Pos, &Square)| s.tile == Tile::Empty && s.floor == floor && !self.has_thing(*p);
            self.squares().filter(is_free).min_by_key(|(p, _)| p.distance(to)).map(|(p, _)| p)
        };
        self.players[i].pos = nearest(Floor::Whole).or_else(|| nearest(Floor::Cracked)).unwrap_or(to);
        (self.players[i].offset, self.players[i].trail) = (Offset::default(), None);
    }

    pub(crate) fn used(&mut self, player: usize, kind: ItemKind) {
        self.tally.players[player].used[kind as usize] += 1;
    }

    // --- Bombs -----------------------------------------------------------------------------------

    pub(crate) fn add_bomb(&mut self, pos: Pos, owner: usize) {
        self.sound(Sound::ItemOther);
        let kind = self.players[owner].item.kind;
        self.put_bomb(pos, owner, false).shelled = kind == ItemKind::BombShell;
        self.set_fuse(self.bombs.len() - 1, kind);
        self.tally.players[owner].bombs += 1;
        if matches!(kind, ItemKind::ShortFuse | ItemKind::RandomFuse | ItemKind::BombShell) {
            self.used(owner, kind);
        }
    }

    /// Lays one that goes through the floor, next to whatever other bombs the player has.
    pub(crate) fn lay_buster(&mut self, owner: usize) -> bool {
        let pos = self.players[owner].pos;
        if self.has_bomb(pos) || self.has_fire(pos) || self.has_thing(pos) || self.is_hole(pos) {
            return false;
        }
        self.players[owner].item.charges -= 1;
        self.sound(Sound::BusterLaid);
        self.put_bomb(pos, owner, true);
        self.set_fuse(self.bombs.len() - 1, ItemKind::BunkerBuster);
        true
    }

    fn put_bomb(&mut self, pos: Pos, owner: usize, digs: bool) -> &mut Bomb {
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
            is_carried: false,
            shelled: false,
            digs,
        });
        self.square_mut(pos).bomb = Some(id);
        self.bombs.last_mut().expect("just made")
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
            // Bunker busters are drilling already, and don't wait for anybody.
            if self.bombs[i].owner == owner && !self.bombs[i].digs && old != new && (old == ItemKind::Detonator || new == ItemKind::Detonator) {
                self.set_fuse(i, new);
            }
        }
    }

    pub(crate) fn kick_bomb(&mut self, at: Pos, dir: Dir, strength: u32) -> bool {
        let Some(id) = self.square(at).and_then(|s| s.bomb) else { return false };
        if !self.bomb_can_enter(at + dir) || self.guess.acts.is_some_and(|i| self.waits_for(i)) {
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

    /// One tile further.
    /// The same for a wave, which rolls it on as if it had been kicked.
    pub(crate) fn push_bomb(&mut self, i: usize, dir: Dir) {
        (self.bombs[i].kick_delay, self.bombs[i].kicked) = (crate::WAVE_MS, Some(dir));
    }
    pub(crate) fn carry_bomb(&mut self, i: usize, dir: Dir, pace: i64) {
        self.bombs[i].kick_delay = pace;
        if self.smooth {
            (self.bombs[i].kicked, self.bombs[i].is_carried) = (Some(dir), true);
        } else {
            self.roll_bomb(i, self.bombs[i].pos + dir);
        }
    }

    fn update_bombs(&mut self) {
        let mut i = 0;
        while i < self.bombs.len() {
            let b = &self.bombs[i];
            if b.explodes_at.is_some_and(|t| t <= self.now) || (self.has_fire(b.pos) && !b.shelled) {
                let bomb = self.bombs.remove(i);
                self.explode_bomb(bomb);
                continue;
            }
            self.roll_on(i);
            i += 1;
        }
    }

    pub(crate) fn roll_on(&mut self, i: usize) {
        let b = &self.bombs[i];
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
    }

    /// Explodes the bomb with this number at once, if there is one.
    pub(crate) fn set_off(&mut self, bomb: Option<u32>) {
        if let Some(i) = bomb.and_then(|id| self.bombs.iter().position(|b| b.id == id)) {
            let bomb = self.bombs.remove(i);
            self.explode_bomb(bomb);
        }
    }

    fn explode_bomb(&mut self, bomb: Bomb) {
        let Player { power, has_angel, .. } = self.players[bomb.owner];
        self.events.push(Event::FuseOut(bomb.id));
        self.sound(match power {
            _ if bomb.digs => Sound::BusterBlast,
            ..5 => Sound::Firecracker,
            _ => Sound::Bomb,
        });
        let kind = if has_angel { ExplosionKind::Blue } else { ExplosionKind::Normal };
        self.explode(bomb.pos, power, kind);
        self.square_mut(bomb.pos).bomb = None;
        if self.smooth {
            self.release_bomb(bomb.id, bomb.pos);
        }
        if bomb.digs {
            self.dig(bomb.pos);
        }
    }

    /// Flames that go from here to all sides.
    pub(crate) fn explode(&mut self, from: Pos, power: i32, kind: ExplosionKind) {
        self.hold_up(from);
        self.derail(from);
        let burst = self.new_burst();
        self.add_explosion(from, power, Shape::Cross, kind, Origin { burst, way: None, reach: 0 });
        for dir in [Dir::Down, Dir::Up, Dir::Left, Dir::Right] {
            let shape = if dir.is_vertical() { Shape::Vertical } else { Shape::Horizontal };
            let (mut at, mut strength) = (from, power);
            loop {
                at = at + dir;
                strength -= 1;
                // In the original, the blast ran on past its flames at zero strength for the rest of this
                // tick. That harmed nobody, but set off younger bombs anywhere along the line, which
                // looked like bombs going off for no reason.
                if strength <= 0 && !self.is_original {
                    break;
                }
                if !self.spread_fire(at, strength, shape, kind, Origin { burst, way: Some(dir), reach: power - strength }) {
                    break;
                }
            }
        }
    }

    // --- Fire ------------------------------------------------------------------------------------

    fn new_burst(&mut self) -> u32 {
        self.next_burst += 1;
        self.next_burst
    }

    fn add_explosion(&mut self, pos: Pos, strength: i32, shape: Shape, kind: ExplosionKind, from: Origin) {
        let strength = strength.min(MAX_STRENGTH);
        let Origin { burst, way, reach } = from;
        self.explosions.push(Explosion { pos, strength, shape, kind, next_fade: self.now + FADE_MS, burst, way, reach });
        let sq = self.square_mut(pos);
        sq.fires += 1;
        if sq.floor == Floor::Cracked && strength > 0 && sq.tile == Tile::Empty {
            self.break_floor(pos);
        }
    }

    /// Sets a tile on fire if possible. True if the fire can carry on to the next one.
    fn spread_fire(&mut self, at: Pos, strength: i32, shape: Shape, kind: ExplosionKind, from: Origin) -> bool {
        let Some((tile, is_deep)) = self.square(at).map(|s| (s.tile, s.terrain == Terrain::Deep)) else { return false };
        if is_deep {
            // Across water and the like.
            self.add_explosion(at, strength, shape, kind, from);
            return true;
        }
        if tile == Tile::Barrier || self.has_shelled_bomb(at) {
            return false;
        }
        self.add_explosion(at, strength, shape, kind, from);
        tile == Tile::Empty && !self.has_fixture(at)
    }

    /// Sets just this tile on fire.
    pub(crate) fn set_fire(&mut self, at: Pos, strength: i32, shape: Shape, kind: ExplosionKind, way: Option<Dir>) {
        let burst = self.new_burst();
        self.spread_fire(at, strength, shape, kind, Origin { burst, way, reach: 1 });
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
                            self.burn(i, e.strength, e.kind, e.way);
                        }
                    }
                    if self.has_wolf(e.pos) {
                        self.hurt_wolf(e.strength, e.kind);
                    }
                    let is_here = |pos: Pos, _: Offset| pos == e.pos;
                    self.hurt_others(is_here, Self::damage(e.strength, e.kind));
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

    pub(crate) fn fire_beam(&mut self, pos: Pos, facing: Dir, laser: bool) -> Blocked {
        let shape = if facing.is_vertical() { Shape::Vertical } else { Shape::Horizontal };
        let kind = if laser { ExplosionKind::Laser } else { ExplosionKind::Flamethrower };
        let mut at = pos + facing;
        if self.square(at).is_none_or(|s| s.tile == Tile::Barrier) {
            return Blocked::AtOnce;
        }
        let burst = self.new_burst();
        for reach in 1..=if laser { 8 } else { 4 } {
            if !self.spread_fire(at, MAX_STRENGTH, shape, kind, Origin { burst, way: Some(facing), reach }) {
                break;
            }
            at = at + facing;
        }
        self.sound(if laser { Sound::Zap } else { Sound::Firecracker });
        Blocked::No
    }

    // --- Rockets ---------------------------------------------------------------------------------

    /// False if there is nobody to aim at.
    pub(crate) fn launch_rocket(&mut self, i: usize) -> bool {
        let target = match self.random_enemy(i) {
            Some(target) => target,
            // It goes for one of those who are no players, whoever is nearest.
            None if self.level.is_coop() && (self.npcs.iter().any(|n| n.kind.is_foe()) || self.beast().is_some()) => i,
            None => return false,
        };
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
            pace: Rocket::SLOWEST,
            straight: 0,
            launched_from: Some(self.players[i].pos),
        });
        true
    }

    /// Where this rocket wants to go. A werewolf on the board comes before everybody else, but whoever became
    /// one is safe from their own.
    pub(crate) fn rocket_goal(&self, r: &Rocket) -> Pos {
        if let Some(w) = self.wolf.as_ref().filter(|w| w.is_on_board()) {
            return w.pos;
        }
        if self.level.is_coop() {
            // Whoever is on the board comes before those who are still on their way.
            let nearest = self.npcs.iter().filter(|n| n.kind.is_foe()).min_by_key(|n| (n.is_entering(self.now), n.pos.distance(r.pos)));
            return match nearest {
                Some(alien) if !self.players[r.owner].is_boss() => alien.pos,
                _ if self.beast().is_some() && !self.players[r.owner].is_boss() => self.beast().map_or(r.pos, |b| b.pos),
                // Nobody is left for it.
                _ if r.target == r.owner => r.pos,
                _ => self.players[r.target].pos,
            };
        }
        if let Some(alien) = self.npcs.iter().find(|n| n.kind == crate::NpcKind::Alien) {
            return alien.pos;
        }
        let is_wolf = |(i, p): &(usize, &Player)| *i != r.owner && p.is_werewolf() && p.is_alive();
        self.players.iter().enumerate().find(is_wolf).map_or(self.players[r.target].pos, |(_, p)| p.pos)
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
            let path = path::find(self, pos, self.rocket_goal(r));
            let Some(next) = path.get(1).copied() else {
                self.explode_rocket(pos, None, Offset::default(), None, owner);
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
            || (0..self.players.len()).any(|j| j != owner && self.players[j].pos == pos && !self.are_friends(owner, j))
            || self.has_wolf(pos);
        let hit = hit || self.has_npc(pos) || self.has_thing(pos);
        let bomb = sq.bomb;
        if hit {
            let heading = self.rockets[i].heading;
            self.explode_rocket(pos, bomb, Offset::default(), Some(heading), owner);
        }
        !hit
    }

    /// Setting off a bomb is only for rockets that ran into one.
    /// `spot` is where exactly the rocket was, for smooth movement, and `way` where it was going.
    pub(crate) fn explode_rocket(&mut self, pos: Pos, bomb: Option<u32>, spot: Offset, way: Option<Dir>, owner: usize) {
        self.sound(Sound::Bomb);
        let sq = self.square(pos).expect("rockets stay on the board");
        let (tile, has_item) = (sq.tile, !matches!(sq.item.kind, ItemKind::None | ItemKind::WerewolfHead) && !sq.item.kind.is_precious());
        if matches!(tile, Tile::Block | Tile::Hammered) {
            let item = self.item_inside(pos);
            let sq = self.square_mut(pos);
            sq.tile = Tile::Empty;
            sq.item = item;
            let i = self.index(pos).expect("on the board");
            self.maybe_lay_egg(i);
            // The block takes all of it, even if somebody is pressed against it.
            return;
        } else if tile == Tile::Empty && has_item {
            self.square_mut(pos).item = Item::new(ItemKind::None, self.now);
        }
        if !self.has_shelled_bomb(pos) {
            self.set_off(bomb);
        }
        for i in 0..self.players.len() {
            // It knows its friends, and whose it is.
            if self.in_rocket_blast(i, pos, spot) && !self.are_friends(owner, i) {
                self.burn(i, ROCKET_DAMAGE, ExplosionKind::Rocket, way);
            }
        }
        if self.has_wolf(pos) || self.wolf_touches(spot) {
            self.hurt_wolf(ROCKET_DAMAGE, ExplosionKind::Rocket);
        }
        let smooth = self.smooth;
        let is_hit = |at: Pos, offset: Offset| at == pos || smooth && crate::smooth::close(spot, crate::smooth::spot(at, offset));
        self.hurt_others(is_hit, ROCKET_DAMAGE);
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
    pub(crate) fn angel_fire(&mut self, target: Pos) {
        self.sound(Sound::AngelFire);
        let burst = self.new_burst();
        for x in (target.x - 2).max(0)..=(target.x + 2).min(self.width - 1) {
            for y in 0..self.height {
                let pos = Pos::new(x, y);
                let empty = Item::new(ItemKind::None, self.now);
                let sq = self.square_mut(pos);
                if sq.terrain != Terrain::Deep {
                    sq.tile = Tile::Empty;
                }
                if sq.item.kind != ItemKind::WerewolfHead {
                    sq.item = empty;
                }
                self.add_explosion(pos, MAX_STRENGTH, Shape::Vertical, ExplosionKind::Angel, Origin { burst, way: None, reach: 0 });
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
        // This one always glides.
        self.wolf.iter_mut().for_each(|w| w.offset = Offset::default());
        self.npcs.iter_mut().for_each(|n| n.offset = Offset::default());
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
                let (ia, ib) = (self.index(a).unwrap(), self.index(b).unwrap());
                if a == b || self.squares[ia].is_fixed || self.squares[ib].is_fixed {
                    continue;
                }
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
                self.wolf.iter_mut().for_each(|e| swap(&mut e.pos));
                self.npcs.iter_mut().for_each(|e| swap(&mut e.pos));
                self.things.iter_mut().for_each(|e| swap(&mut e.pos));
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
        if !self.is_original {
            self.write_wolf(out);
            self.write_news(out);
            self.write_coop(out);
            self.write_hazards(out);
            self.write_threats(out);
        }
    }

    /// For tests and tools: takes away everything that can be broken.
    pub fn clear_blocks(&mut self) {
        for square in self.squares.iter_mut().filter(|s| s.tile != Tile::Barrier) {
            square.tile = Tile::Empty;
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
