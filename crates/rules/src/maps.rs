//! What the stages of the co-op levels look like, and what has to be done on them.
//!
//! Most are drawn, row by row from the top:
//!
//! | | |
//! |---|---|
//! | space | no part of the board |
//! | `.` | floor where nothing stands |
//! | `,` | floor, or a block |
//! | `#` | a barrier |
//! | `O` | part of something large that fire does not get through |
//! | `~` | water, lava or an abyss: nobody can walk there, but flames and shots get across |
//! | `=` | a bridge |
//! | `D` | a bridge that is not there until the way is open |
//! | `T` | a target |
//! | `C` | a block with the relic of the level in it |
//! | `X` | where the boss starts |
//! | `H` | the middle of a hatch, which is three tiles wide |
//! | `R` | the rails of a toy train, all the way round |
//! | `b`, `o`, ... | the key with that letter |
//! | `N` | part of what everybody has to look after |
//! | `<`, `>`, `^`, `V` | a conveyor belt, and which way it runs |
//! | `P` | the middle of a ram, at the edge |
//! | `L` | a gate of light |
//! | `Q`, `U` | where a power cell may lie, and where one belongs |
//! | `M` | part of the machine in the middle of its hall |
//! | `A` | where air rises out of the floor |
//! | `Z` | a mirror |
//! | `I`, `G` | where light comes in, and the eye that waits for it |
//! | `W` | the way of the turtle |
//! | `K` | a crystal that shines when it is hit |
//! | `F`, `Y`, `J` | a signal fire, an engine, and a lightning rod |
//! | `@` | where a hat of the ringmaster may stand, which is three tiles wide |
//! | `S`, `E` | entrance and exit |

use crate::{Area, ItemKind, Level, NpcKind, Pos};

/// What ends a stage.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    /// Everybody who is alive has to get to the exit.
    Exit,
    /// All targets have to be hit. If there is an exit, that opens it, or else the round is won.
    Targets,
    /// The boss, who is on the board like a player, has to die.
    Boss,
    /// The dragon looks on from outside of the board, and every target that is hit shoots at it.
    Dragon,
    /// What everybody looks after has to be there for so long. Then the way on opens. See ward.rs.
    Guard,
    /// The boss walks on the board, and is larger than a tile. See beast.rs.
    Beast,
    /// Two words have to be typed by stepping on the keys. Then the way on opens. See toys.rs.
    Spell,
    /// The pieces of a puzzle have to be found in the blocks, which opens the way on as well.
    Find,
    /// The boss jumps out of hatches. See jack.rs.
    Jack,
    /// The lift has to be charged, by standing on it. It is the way on as well. See robots.rs.
    Hold,
    /// Power cells have to be carried to where they belong. Then the way on opens.
    Carry,
    /// The boss is a machine that only suffers from what it swallows. See overseer.rs.
    Core,
    /// Light has to reach an eye, which opens the way on. See temple.rs.
    Light,
    /// A turtle has to get to the end of its way, and whatever wants to eat it must not.
    Escort,
    /// The boss stays out of sight until there is enough light.
    Abyss,
    /// Signal fires have to burn, enough of them at the same time. Then the way on opens. See harbor.rs.
    Beacons,
    /// An airship has to get to where it is going, for which its engines have to run.
    Fly,
    /// The boss is a bird that has to be brought down with its own lightning.
    Roc,
    /// So many points at a shooting gallery. Then the way on opens. See carnival.rs.
    Gallery,
    /// Everybody needs a seat when the music stops, so many times.
    Chairs,
    /// The boss hides below one of his hats.
    Hats,
}

/// What else can hurt people there. See threats.rs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Threat {
    None,
    /// Every target that has not been hit yet shoots at somebody.
    Guns,
    Tentacles,
    Stalactites,
    Breath,
    /// Something low above the tracks.
    Gantry,
    /// Burning rocks out of a volcano.
    Volcano,
    /// Something huge follows them along the whole stage. See chase.rs.
    Chase,
    /// A cat strikes at whoever is close to the upper edge.
    Cat,
    /// A toy train. See toys.rs.
    Train,
    /// Rams come out of the walls, always in the same places. See robots.rs.
    Rams,
    /// Gates of light, which burn in turns.
    Gates,
    Lightning,
    /// Raiders on the railway beside this one.
    Raid,
    /// Burning hoops that roll across the ring.
    Hoops,
}

/// What a stage looks like. Without a drawing, whatever is in none of the areas is no part of it.
pub(crate) struct Map {
    pub size: (i32, i32),
    /// With barriers and blocks, as on any other level.
    pub field: Area,
    /// Where everybody starts. Nothing stands there.
    pub start: Area,
    /// What of the field is empty as well.
    pub clear: Area,
    /// Where it goes on. Nothing stands there either.
    pub exit: Option<Area>,
    /// So many of a hundred tiles have a block, and up to ten more.
    pub blocks: u32,
    /// Where the boss starts.
    pub boss: Option<Pos>,
    pub art: &'static [&'static str],
    pub goal: Goal,
    pub threat: Threat,
    /// So many milliseconds there are to do it, or it has to be held for so long.
    pub limit: Option<i64>,
    /// Who comes: the usual ones, and those that are harder to deal with.
    pub foes: [NpcKind; 2],
    /// Who flies in among them.
    pub flyer: Option<NpcKind>,
}

const PLANET: Map = Map {
    size: (0, 0),
    field: Area::new(0, 0, 0, 0),
    start: Area::new(0, 0, 0, 0),
    clear: Area::new(0, 0, 0, 0),
    exit: None,
    blocks: 0,
    boss: None,
    art: &[],
    goal: Goal::Exit,
    threat: Threat::None,
    limit: None,
    foes: [NpcKind::Raider, NpcKind::Brute],
    flyer: None,
};
/// Where the dragon is, on the last stage of its keep.
pub(crate) const DRAGON_LIES: Area = Area::new(9, 9, 17, 16);

/// One that is drawn. `start` and `exit` are where the drawing says so, which a test checks.
const fn drawn(art: &'static [&'static str], start: Area, exit: Option<Area>, blocks: u32, goal: Goal, threat: Threat, foes: [NpcKind; 2]) -> Map {
    let size = (art[0].len() as i32, art.len() as i32);
    Map { size, field: Area::new(0, 0, size.0 - 1, size.1 - 1), start, clear: start, exit, blocks, art, goal, threat, foes, ..PLANET }
}

const PLANET_COOP: [Map; 3] = [
    // The place where the players have landed is left of the field, and the mouth of the cave above its right corner.
    Map { size: (25, 23), field: Area::new(4, 0, 24, 20), start: Area::new(0, 0, 3, 3), clear: Area::new(0, 0, 3, 3), exit: Some(Area::new(22, 21, 24, 22)), blocks: 75, ..PLANET },
    // Inside of it, a long way from left to right.
    Map { size: (53, 11), field: Area::new(0, 0, 50, 10), start: Area::new(0, 2, 2, 8), clear: Area::new(0, 0, 3, 10), exit: Some(Area::new(51, 4, 52, 6)), blocks: 48, ..PLANET },
    // They come in at the top, and the boss is at the bottom.
    Map { size: (15, 17), field: Area::new(0, 0, 14, 14), start: Area::new(5, 15, 9, 16), clear: Area::new(4, 13, 10, 14), blocks: 70, boss: Some(Pos::new(7, 0)), goal: Goal::Boss, ..PLANET },
];

const PIRATE_COOP: [Map; 3] = [
    // The beach. A river runs through it, a wreck lies on it, and the planks on the right lead to a ship.
    drawn(
        &[
            "  ,,,,,,,,,,~~,,,,,,,,     ",
            " ,#,#,#T#,,,~~,#,#,#,,,    ",
            ",,,,,,,,,,,,==,,,,,,,,,    ",
            ",#,#,OOOO,#,~~,#,#,OO,,,   ",
            ",,,,,OOOO,,,~~,,,,,OO,,,   ",
            ",#,#,OOOO,#~~~,#,#,,,#,,   ",
            ",,,,,,,,,,,~~,,,,,,,,,,DDEE",
            ",#,#,#,#,#~~~#,OOO,#,#,DDEE",
            ",,,,,,,,,,==,,,OOO,,,T,DDEE",
            "....,#,#,#~~,#,OOO,#,#,,   ",
            "SSSS,,,,,~~~,,,,,,,,,,,,   ",
            "SSSS,#,#C#~~,#,#,#,OO,,    ",
            "SSSS,,,,,,~~,,,,,,,OO,     ",
            "....,#,#,,==,#,T,#,,,,     ",
            " .,,,,,,,~~~,,,,,,,,,      ",
        ],
        Area::new(0, 2, 3, 4), Some(Area::new(25, 6, 26, 8)), 62, Goal::Targets, Threat::None, [NpcKind::Pirate, NpcKind::Gunner],
    ),
    // Their own ship is the lower one, with planks to the other, whose guns have to be silenced.
    drawn(
        &[
            "   #,,,,,,,,,,,,,,,,,#     ",
            " ,,,,#,,,#,,,#,,,#,,,,,,   ",
            ",,#,,,,OO,,,,,,OO,,,#,,,   ",
            ",,,,#,,OO,,#,,,OO,,#,,,,DEE",
            ",,#,,,,,,,,,,,,,,,,,,#,,DEE",
            " ,,,,T,,,,T,,,,T,,,,T,,,   ",
            "~~~=~~~~~~~~~=~~~~~~~~=~~~~",
            "~~~=~~~~~~~~~=~~~~~~~~=~~~~",
            "~~~=~~~~~~~~~=~~~~~~~~=~~~~",
            " ,,,,,,,,,,,,,,,,,,,,,,,   ",
            ",#,,#,,OO,,#,#,,OO,,#,,#,, ",
            "SSS,,,,OO,,,,,,,OO,,,,,,,, ",
            "SSS#,#,,,,#,,,#,,,,#,#,,#,,",
            "SSS,,,,#,,,,,,,,#,,,,,,,,  ",
            "  ,,#,,,,#,,#,,,,,#,,,#    ",
        ],
        Area::new(0, 1, 2, 3), Some(Area::new(25, 10, 26, 11)), 48, Goal::Targets, Threat::Guns, [NpcKind::Pirate, NpcKind::Gunner],
    ),
    // The captain's ship, and something large around it.
    Map {
        boss: Some(Pos::new(10, 16)),
        ..drawn(
            &[
                "      ,,,.X.,,,      ",
                "    ,,,,,...,,,,,    ",
                "   ,,#,,#...#,,#,,   ",
                "  ,,,,,,,,.,,,,,,,,  ",
                " ,,#,#,,#,,,#,,#,#,, ",
                " ,,,,,,,,,,,,,,,,,,, ",
                ",,#,,#,,,OOO,,,#,,#,,",
                ",,,,,,,#,OOO,#,,,,,,,",
                ",#,,#,,,,OOO,,,,#,,#,",
                ",,,,,,#,,,,,,,#,,,,,,",
                ",,#,#,,,,#,#,,,,#,#,,",
                " ,,,,,,#,,,,,#,,,,,, ",
                " ,,#,,#,,,,,,,#,,#,, ",
                "  ,,,,,,#...#,,,,,,  ",
                "   ,,#,,.SSS.,,#,,   ",
                "     ,,..SSS..,,     ",
                "         SSS         ",
            ],
            Area::new(9, 0, 11, 2), None, 55, Goal::Boss, Threat::Tentacles, [NpcKind::Pirate, NpcKind::Gunner],
        )
    },
];

const DRAGON_COOP: [Map; 3] = [
    // Before the castle. The winches of the drawbridge are on this side of the moat.
    drawn(
        &[
            "          EEEEE          ",
            "~~~~~~~~~~DDDDD~~~~~~~~~~",
            "~~~~~~~~~~DDDDD~~~~~~~~~~",
            "~~~~~~~~~~DDDDD~~~~~~~~~~",
            ",,,,,,,,,,,,,,,,,,,,,,,,,",
            ",#,#,OO,#,,,,,,,#,OO,#,#,",
            ",,,,,OO,,,,#,#,,,,OO,,,,,",
            ",#,T,,,,#,,,,,,,#,,,,T,#,",
            ",,,,,,#,,,#,C,#,,,#,,,,,,",
            ",#,#,,,,#,,,,,,,#,,,,#,#,",
            ",,,,,#,,,,OOOOO,,,,#,,,,,",
            ",,,,,,,#,,OOOOO,,#,,,,,,,",
            ",#,#,,,,,,,,T,,,,,,,,#,#,",
            ",,,,,#,#,,#,,,#,,#,#,,,,,",
            " ,#,,,,,,,SSSSS,,,,,,,#, ",
            "  ,,,#,#,,SSSSS,,#,#,,,  ",
            "     ,,,,,SSSSS,,,,,     ",
        ],
        Area::new(10, 0, 14, 2), Some(Area::new(10, 16, 14, 16)), 60, Goal::Targets, Threat::None, [NpcKind::Skeleton, NpcKind::Whelp],
    ),
    // Below it, where rivers of lava are in the way.
    drawn(
        &[
            "  ,,,,,~~,,,,,,,,   ,,,,,,,~~~,,,,,,,,   ",
            " ,,#,#,~~,#,#,#,,, ,,#,#,,,~~~,#,#,#,,,  ",
            ",,,,,,,==,,,,,,,,,,,,,,,,,,===,,,,,,,,,, ",
            ",#,OO#,~~,#,OOO,#,~~,#,OO,#~~,#,OOO,#,,, ",
            ",,,OO,,~~,,,OOO,,,~~,,,OO,,~~,,,OOO,,,,, ",
            "..,,,,#~~~#,,,,,#~~~~#,,,,,~~~#,,,,,#,,EE",
            "SS,#,,,===,,,#,,,====,,,#,,===,,,#,,,,,EE",
            "SS,,,#,~~~,#,,,#,~~~~,#,,,#~~~,#,,,#,,,EE",
            "SS,#,,,~~,,,,,,,,~~,,,,,,,,~~,,,,,,,#,,EE",
            "..,,,#,~~,#,,,,#,,~~#,,,,,#~~~,#,,,,,,,EE",
            ",,,#,,,==,,,OO,,,,==,,OOO,,===,,OO,#,,,, ",
            ",#,,,#,~~,#,OO,#,,~~,,OOO,#~~,#,OO,,,#,, ",
            ",,,,,,~~~,,,,,,,,~~~,,,,,,,~~,,,,,,,,,,  ",
            " ,,#,,~~,#,#,,,   ~~~#,,#,,~~~,#,,#,,,   ",
            "  ,,,,~~,,,,,      ~~,,,,,,,~~,,,,,,     ",
        ],
        Area::new(0, 6, 1, 8), Some(Area::new(39, 5, 40, 9)), 46, Goal::Exit, Threat::Stalactites, [NpcKind::Skeleton, NpcKind::Whelp],
    ),
    // The dragon lies in the middle of its lair, and there is a shore on three sides of it. The targets are ballistas.
    drawn(
        &[
            ",,,,,,,,~~~~~~~~~~~,,,,,,,,",
            ",#,#,,,,~~~~~~~~~~~,,,,#,#,",
            ",,,,,#,,~~~~~~~~~~~,,#,,,,,",
            ",#T,,,,,~~~~~~~~~~~,,,,,T#,",
            ",,,#,#,,~~~~~~~~~~~,,#,#,,,",
            ",#,,,,,,~~~~~~~~~~~,,,,,,#,",
            ",,,#,#,,~~~~~~~~~~~,,#,#,,,",
            ",#,,,,,,,~~~~~~~~~,,,,,,,#,",
            ",,,#,,#,,,~~~~~~~,,,#,,#,,,",
            ",OO,,,,,,,,,,,,,,,,,,,,,OO,",
            ",OO,#,#,,#,,,,,,,#,,#,#,OO,",
            ",,,,,,,,,,,,#,#,,,,,,,,,,,,",
            ",#,#,OO,#,,,,,,,,,#,OO,#,#,",
            ",,,,,OO,,,,#T,T#,,,,OO,,,,,",
            ",#,#,,,#,,,,,,,,,,,#,,,#,#,",
            " ,,,,,,,.SSSSSSSSS.,,,,,,, ",
            "  ,,,,,,.SSSSSSSSS.,,,,,,  ",
        ],
        Area::new(9, 0, 17, 1), None, 45, Goal::Dragon, Threat::Breath, [NpcKind::Skeleton, NpcKind::Whelp],
    ),
];

const TRAIN_COOP: [Map; 3] = [
    // The last cars, from the back to the front. Vultures come with whoever is after the train.
    Map { flyer: Some(NpcKind::Buzzard), ..drawn(
        &[
            ",,,,,,,,,,,,,,  ,,,,,,,,,,,,,  ,,,,,,,,,,,,,,",
            ",#,#,,#,#,,#,,  ,#,OO,#,OO,#,  ,,#,,#,#,,#,#,",
            ",,,,,,,,,,,,,,  ,,,OO,,,OO,,,  ,,,,,,,,,,,,,,",
            "SS,#,OOO,#,#,,==,#,,,,C,,,,#,==,,#,OOOO,#,,EE",
            "SS,,,,,,,,,,,,==,,,#,,#,,#,,,==,,,,,,,,,,,,EE",
            "SS,#,OOO,#,#,,==,#,,,,,,,,,#,==,,#,OOOO,#,,EE",
            ",,,,,,,,,,,,,,  ,,,OO,,,OO,,,  ,,,,,,,,,,,,,,",
            ",#,#,,#,#,,#,,  ,#,OO,#,OO,#,  ,,#,,#,#,,#,#,",
            ",,,,,,,,,,,,,,  ,,,,,,,,,,,,,  ,,,,,,,,,,,,,,",
        ],
        Area::new(0, 3, 1, 5), Some(Area::new(43, 3, 44, 5)), 52, Goal::Exit, Threat::None, [NpcKind::Outlaw, NpcKind::Bandit],
    ) },
    // On the roofs, where one has to look out for what is above the tracks.
    Map { flyer: Some(NpcKind::Buzzard), ..drawn(
        &[
            ",,,,,,,,,,,,,,, ,,,,,,,,,,,,, ,,,,,,,,,,,,,,,",
            ",#,,O,,#,,O,,#, ,#,,O,,,O,,#, ,#,,O,,#,,O,,#,",
            "SS,,,,,,,,,,,,,=,,,,,,,,,,,,,=,,,,,,,,,,,,,EE",
            "SS,#,,OOO,,#,,,=,,#,,OOO,,#,,=,,#,,OOO,,,#,EE",
            "SS,,,,,,,,,,,,,=,,,,,,,,,,,,,=,,,,,,,,,,,,,EE",
            ",#,,O,,#,,O,,#, ,#,,O,,,O,,#, ,#,,O,,#,,O,,#,",
            ",,,,,,,,,,,,,,, ,,,,,,,,,,,,, ,,,,,,,,,,,,,,,",
        ],
        Area::new(0, 2, 1, 4), Some(Area::new(43, 2, 44, 4)), 34, Goal::Exit, Threat::Gantry, [NpcKind::Outlaw, NpcKind::Bandit],
    ) },
    // The engine. The targets are its brakes, and the bridge ahead is broken. The raiders have a train of their own now.
    Map {
        flyer: Some(NpcKind::Buzzard),
        limit: Some(150_000),
        ..drawn(
            &[
                " ,,,,,,,,,,  ,,,,,,,,,,,,,,,   ",
                ",,#,#,#,#,,  ,T,#,#,#,#,#,T,,  ",
                ",,,,,,,,,,,==,,,,,,,,,,,,,,,,, ",
                "SS,#,OO,#,,==,#,OOOOOOOOOOO,#,,",
                "SS,,,OO,,,,==,,,OOOOOOOOOOO,,,,",
                "SS,#,OO,#,,==,#,OOOOOOOOOOO,#,,",
                "SS,,,OO,,,,==,,,OOOOOOOOOOO,,,,",
                "SS,#,OO,#,,==,#,OOOOOOOOOOO,#,,",
                ",,,,,,,,,,,==,,,,,,,,,,,,,,,,, ",
                ",,#,#,#,#,,  ,T,#,#,#,#,#,T,,  ",
                " ,,,,,,,,,,  ,,,,,,,,,,,,,,,   ",
            ],
            Area::new(0, 3, 1, 7), None, 50, Goal::Targets, Threat::Raid, [NpcKind::Outlaw, NpcKind::Bandit],
        )
    },
];

const VALLEY_COOP: [Map; 3] = [
    // A clearing in the jungle with a nest in it. What leads on is a tree over the ravine, once it has fallen.
    Map {
        limit: Some(100_000),
        ..drawn(
            &[
                "   ,,,,,,,,,,,,,,,,,,,~~   ",
                "  ,,#,,OO,,#,#,,OO,,#,~~   ",
                " ,,,,,,OO,,,,,,,OO,,,,~~   ",
                " ,#,#,,,,,#,,,#,,,,,#,~~   ",
                ",,,,,,#,,,,,,,,,#,,,,,~~   ",
                ",#,OO,,,#,,,,,#,,,,#,,~~   ",
                ",,,OO,#,,,.....,,,#,,,~~   ",
                ",#,,,,,,,..NNN..,,,,#,DDEEE",
                ",,,,#,,#,..NNN..,#,,,,DDEEE",
                ",#,,,,,,,..NNN..,,,,#,DDEEE",
                ",,,#,,#,,,.....,,,#,,,~~   ",
                ",#,,,,,,#,,,,,#,,,OO,,~~   ",
                ",,,,,#,,,,,,,,,,#,OO,,~~   ",
                " ,#C,,,,#,,,,,#,,,,,#,~~   ",
                " ,,,#,#,,.SSSSS.,#,,,,~~   ",
                "  ,,,,,,,.SSSSS.,,,,,,~~   ",
                "    ,,,,,,,,,,,,,,,,,,~~   ",
            ],
            Area::new(10, 1, 14, 2), Some(Area::new(24, 7, 26, 9)), 58, Goal::Guard, Threat::None, [NpcKind::Raptor, NpcKind::Spitter],
        )
    },
    // A canyon with two rivers, and what comes along it from the left.
    drawn(
        &[
            "  ,,,,,,,,,,,~~,,,,,,,,,,,,,,~~,,,,,,,,,,,,  ",
            " ,,#,,#,,#,#,~~,#,,OO,,#,#,,,~~,#,OO,,#,,,,  ",
            ",,,,,,,,,,,,,==,,,,OO,,,,,,,,~~,,,OO,,,,,,,, ",
            ",,#,#,OO,#,,,~~,#,,,,,#,,,#,,==,#,,,,#,,#,,EE",
            "SS,,,,OO,,,#,~~,,,#,,,,,,#,,,~~,,,#,,,,,,,,EE",
            "SS,#,,,,,,,,,~~,#,,,,,#,,,,#,~~,#,,,OO,#,,,EE",
            "SS,,,,#,,#,,,~~,,,#,,,,,,,#,,~~,,,#,OO,,,,,EE",
            ",,#,,,,,,,#,,==,#,,,OO,,,#,,,~~,#,,,,,,,#,,EE",
            ",,,,#,,OO,,,,~~,,,#,OO,,,,,#,==,,,OO,,,,,,,, ",
            " ,,,,,#OO,,#,~~,#,,,,,,#,,,,,~~,#,OO,#,,#,,  ",
            "  ,,,,,,,,,,,~~,,,,,,,,,,,,,,~~,,,,,,,,,,,,  ",
        ],
        Area::new(0, 4, 1, 6), Some(Area::new(43, 3, 44, 7)), 40, Goal::Exit, Threat::Chase, [NpcKind::Raptor, NpcKind::Spitter],
    ),
    // Below the volcano, with rocks that do not give way to anything.
    drawn(
        &[
            "   ,,,,,,,...,,,,,,,   ",
            " ,,,,,,,,,.X.,,,,,,,,, ",
            ",,#,,#,,,,...,,,,#,,#,,",
            ",,,,,,,#,,,,,,,#,,,,,,,",
            ",#,OO,,,,,#,#,,,,,OO,#,",
            ",,,OO,#,,,,,,,,,#,OO,,,",
            ",,,,,,,,#,,,,,#,,,,,,,,",
            ",#,,#,,,,,OOO,,,,,#,,#,",
            ",,,,,,#,,,OOO,,,#,,,,,,",
            ",,#,,,,,#,,,,,#,,,,,#,,",
            ",,,OO,,,,,,,,,,,,,OO,,,",
            " ,#OO,#,,,#,#,,,#,OO#, ",
            "  ,,,,,,.SSSSS.,,,,,,  ",
            "   ,,,,,.SSSSS.,,,,,   ",
            "      ,,,,,,,,,,,      ",
        ],
        Area::new(9, 1, 13, 2), None, 42, Goal::Beast, Threat::Volcano, [NpcKind::Raptor, NpcKind::Spitter],
    ),
];

const TOY_COOP: [Map; 3] = [
    // On the desk. What leads on is a ruler over the gap, once the words are there.
    drawn(
        &[
            "  ,,,,,,,,,,,,,,,,,,,,~~   ",
            " ,#,OOO,#,,#,,#,,OO,#,~~   ",
            ",,,,OOO,,,b,,,,,,OO,,,~~   ",
            ",#,#OOO#,,#,#,,,#OO,#,~~   ",
            ",,,,,,,,,,,,,,,,,,,,,,~~   ",
            ",#,t,#,,OOOOO,#,,#,s,#~~   ",
            ",,,,,,,,OOOOO,,,,,,,,,DDEEE",
            ",#,#,,#,OOOOO,#,C,#,,,DDEEE",
            ",,,,,,,,,,,,,,,,,,,,,,DDEEE",
            "...#,#,,#,,#,,#OOO,,#,~~   ",
            "SSS,,,,,,,,o,,,OOO,,,,~~   ",
            "SSS#,#,#,,#,,#,OOO,#,,~~   ",
            "SSS,,,,,,,,,,,,,,,,,r,~~   ",
            "...,#,m,#,#,#,,#,#,,#,~~   ",
            "  ,,,,,,,,,,,,,,,,,,,,~~   ",
        ],
        Area::new(0, 2, 2, 4), Some(Area::new(24, 6, 26, 8)), 56, Goal::Spell, Threat::Cat, [NpcKind::Soldier, NpcKind::Mouse],
    ),
    // On the carpet, where somebody has spilled their milk. The puzzle is a bridge over it.
    drawn(
        &[
            "   ,,,,,,,,,,,,,,,,,,,,,,,  ~~   ",
            "  ,#,,#,,#,,OOO,,#,,#,,#,,  ~~   ",
            " ,,,,,,,,,,,OOO,,,,,,,,,,,, ~~   ",
            ",#,RRRRRRRRRRRRRRRRRRRR,,#,,~~   ",
            ",,,R,,,,,,,,,,,,,,,,,,R,,,,,~~   ",
            ",#,R,#,OO,#,,#,#,,OO,,R,,#,,~~   ",
            ",,,R,,,OO,,,,,,,,,OO,,R,,,,,~~   ",
            "SSSR,#,,,,#,RRRRRR,,#,R,#,,,DDEEE",
            "SSSR,,,,,,,,R,,,,R,,,,R,,,,,DDEEE",
            "SSSR,#,#,,#,R,OO,R,#,,R,,#,,DDEEE",
            ",,,R,,,,,,,,R,OO,R,,,,R,,,,,~~   ",
            ",#,R,OOO,#,#R,,,,R#,#,R,#,,,~~   ",
            ",,,R,OOO,,,,R,,,,R,,,,R,,,,,~~   ",
            ",#,RRRRRRRRRR,#,,RRRRRR,,#,,~~   ",
            " ,,,,,,,,,,,,,,,,,,,,,,,,,, ~~   ",
            "  ,#,,#,,OO,,,#,,#,,#,,#,,  ~~   ",
            "   ,,,,,,OO,,,,,,,,,,,,,,,  ~~   ",
        ],
        Area::new(0, 7, 2, 9), Some(Area::new(30, 7, 32, 9)), 50, Goal::Find, Threat::Train, [NpcKind::Soldier, NpcKind::Mouse],
    ),
    // In the toy box.
    drawn(
        &[
            "   ,,,,,,...,,,,,,   ",
            " ,,,#,,,.H..,,,#,,,  ",
            ",,#,,,#,...,#,,,,#,, ",
            ",,,,,,,,,,,,,,,,,,,,,",
            ",#...,#,,,,,,,#,...#,",
            ",,.H.,,,#,,,#,,,.H.,,",
            ",,...,,,,,,,,,,,...,,",
            ",#,,,#,,,OOO,,,#,,,#,",
            ",,,,,,,,,OOO,,,,,,,,,",
            ",,...,,#,,,,,#,,...,,",
            ",,.H.,,,,,,,,,,,.H.,,",
            ",#...,#,,#,#,,#,...#,",
            " ,,,,,,.SSSSS.,,,,,, ",
            "  ,,,,,.SSSSS.,,,,,  ",
            "    ,,,,,,,,,,,,,    ",
        ],
        Area::new(8, 1, 12, 2), None, 46, Goal::Jack, Threat::None, [NpcKind::Mouse, NpcKind::Soldier],
    ),
];

const FACTORY_COOP: [Map; 3] = [
    // The loading bay. The lift is in the middle, and rams come out of the walls to the left and the right.
    drawn(
        &[
            "   ,,,,,,,,,,,,,,,,,,,   ",
            " ,,#,,#,C#,,,,,#,,#,,#,, ",
            ",,,,,,,,,,,#,#,,,,,,,,,,,",
            "P,,,,,,,,,,,,,,,,,,,,,,,P",
            ",,,,,,,,,,,,,,,,,,,,,,,,,",
            ",#,,#,#,,.EEEEE.,,#,#,,#,",
            ",,OO,,,#,.EEEEE.,#,,,OO,,",
            ",#OO,#,,,.EEEEE.,,,#,OO#,",
            ",,OO,,,#,.EEEEE.,#,,,OO,,",
            ",#,,#,#,,.EEEEE.,,#,#,,#,",
            ",,,,,,,,,,,,,,,,,,,,,,,,,",
            "P,,,,,,,,,#,,,#,,,,,,,,,P",
            ",,,,,,,,,,,,,,,,,,,,,,,,,",
            " ,#,,#,,..SSSSS..,,#,,#, ",
            "   ,,,,,..SSSSS..,,,,,   ",
        ],
        Area::new(10, 0, 14, 1), Some(Area::new(10, 5, 14, 9)), 58, Goal::Hold, Threat::Rams, [NpcKind::Sawbot, NpcKind::Drone],
    ),
    // The assembly line, with a river of steel at its end.
    drawn(
        &[
            "  ,,,,,,,,#,,,,,,,,#,,,,,,~~   ",
            " ,#,,#Q,#,L,#,,Q,#,L,#,,#,~~   ",
            ",,,,,,,,,,L,,,,,,,,L,,,,.U~~   ",
            ",#,#.<<<<<L<<<<<<<<L<<<<..~~   ",
            ",,,,,,,,,.L.,OOO,,.L.,,,.U~~   ",
            ",#,OO,#,#.L.#OOO#,.L.#,#..~~   ",
            "SSSOO,,,,.L.,OOO,,.L.,,,.UDDEEE",
            "SSS......Q#.......Q#......DDEEE",
            "SSSOO,,,,.L.,OOO,,.L.,,,.UDDEEE",
            ",#,OO,#,#.L.#OOO#,.L.#,#..~~   ",
            ",,,,,,,,,.L.,OOO,,.L.,,,.U~~   ",
            ",#,#.>>>>>L>>>>>>>>L>>>>..~~   ",
            ",,,,,,,,,,L,,,,,,,,L,,,,.U~~   ",
            " ,#,,#Q,#,L,#,,Q,#,L,#,,#,~~   ",
            "  ,,,,,,,,#,,,,,,,,#,,,,,,~~   ",
        ],
        Area::new(0, 6, 2, 8), Some(Area::new(28, 6, 30, 8)), 54, Goal::Carry, Threat::Gates, [NpcKind::Sawbot, NpcKind::Drone],
    ),
    // The hall of the machine that runs it all.
    drawn(
        &[
            "     ,,,,,,,,,,,,,     ",
            "  ,,,#,,,,.V.,,,,#,,,  ",
            " ,,#,,,#,,.V.,,#,,,#,, ",
            ",,,,OO,,,#.V.#,,,OO,,,,",
            ",#,,OO,,,,.V.,,,,OO,,#,",
            ",,,,,,#,...V...,#,,,,,,",
            ",,#,,,,,.MMMMM.,,,,,#,,",
            ",#,,,,,,.MMMMM.,,,,,,#,",
            ",.>>>>>>>MMMMM<<<<<<<.,",
            ",#,,,,,,.MMMMM.,,,,,,#,",
            ",,#,,,,,.MMMMM.,,,,,#,,",
            ",,,,,,#,...^...,#,,,,,,",
            ",#,,OO,,,,.^.,,,,OO,,#,",
            ",,,,OO,,,#.^.#,,,OO,,,,",
            " ,,#,,,#,,.^.,,#,,,#,, ",
            "  ,,,#,,,SSSSS,,,#,,,  ",
            "     ,,,,SSSSS,,,,     ",
        ],
        Area::new(9, 0, 13, 1), None, 44, Goal::Core, Threat::None, [NpcKind::Drone, NpcKind::Sawbot],
    ),
];

const TEMPLE_COOP: [Map; 3] = [
    // In front of the gate, whose eye waits for the sun. Mirrors lead there on two ways.
    drawn(
        &[
            "  ,,,,,,,,,,Z,,,,,,,Z,~~     ",
            " #,#,#,#OOO#,C,#,#,#,,~~     ",
            ",,OO,,,,OOO,,,,,A,,,,,~~     ",
            ",#OO,#,#,#,#,#,#,#,#,#~~     ",
            ",,,,,,Z,,,,,Z,,,,,,,,,~~     ",
            ",#,#,#,#,#,#,#,OOO,#..DDEEEE ",
            "SSS.,,,,,,,,,,,OOO,,Z.DDEEEEG",
            "SSS.,#,#,A,,,#,#,#,#..DDEEEE ",
            "SSS.,,,,,,,,,,,A,,,,,,~~     ",
            ",#,#,,,#OO,#,#,#,,,#,#~~     ",
            ",,,,,,,,OO,,Z,,,,,,,Z,~~     ",
            ",#,#,#,#OO,#,,,#,#,,,,~~     ",
            "I.,,,,Z,,,,,,,,,,,OOO,~~     ",
            " #,#,#,#,#,#,#,#,#OOO#~~     ",
            "  ,,,,,,,,,,,,,,,,,,,,~~     ",
        ],
        Area::new(0, 6, 2, 8), Some(Area::new(24, 7, 27, 9)), 46, Goal::Light, Threat::None, [NpcKind::Crab, NpcKind::Jelly],
    ),
    // The halls, and the way that the turtle knows.
    drawn(
        &[
            "  ,,,,,,,,,,,,,,,     ,,,,,,,,,,,  ",
            "  OOO#,#,#,#,#,#,,,,,#,#,#,#,#,#,  ",
            ",,OOO,,,,,,,,,,,,,OOO,,,,,,,,,,,,,,",
            ",#,#,#,,WWWWWWWW,#OOO#,,,,,,,,,,EEE",
            ",,,,,,,,W,,,,,,W,,,,,,,WWWWWWWW,EEE",
            "SSS#,#,,W,,#,#,W,#A#,#,W,,,,,,,,EEE",
            "SSS...,,W,OOO,,W,,OOO,,W,,,,,,,,EEE",
            "SSS.WWWWW,OOO#,W,#OOO#,W,#,#,#,#,#,",
            "SSS...,,,,OOO,,W,,OOO,,W,,OOO,,,,,,",
            "SSS#,#,#,#OOO#,W,#,#,#,W,#OOO#,A,#,",
            ",,,,,,,,,,,,,,,W,,,,,,,W,,OOO,,,,,,",
            ",#,OOO,#,#,#,#,WWWWWWWWW,#OOO#,#,#,",
            ",,,OOOA,,,,,,,,,,,,,,,,,,,,,,,,,   ",
            "  ,#,#,#,#,#,#,#,#,#,#,#,#,#,#,#   ",
            "  ,,,,,,,,   ,,,,,,,,,,,,     ,,   ",
        ],
        Area::new(0, 5, 2, 9), Some(Area::new(32, 8, 34, 11)), 42, Goal::Escort, Threat::None, [NpcKind::Crab, NpcKind::Jelly],
    ),
    // The abyss below them.
    drawn(
        &[
            "      ,,,,,,,,,,,,,      ",
            "    ,#,#,#,#,#,#,#,#,    ",
            "  ,,,,,,,,,,,,,,,,,,,,,  ",
            " #,#,#,OO#,#A#,#,#,#,#,# ",
            " ,,,K,,OO,,,,,,,,,,,K,,, ",
            ",#,#,#,#,#,#,#,#,#,#,#,#,",
            ",,,,,,,,,.......,,,,,,,,,",
            ",#,#,#,#,.......,#OO,#,#,",
            ",,A,,OO,,...X...,,OO,,A,,",
            ",#,#,OO#,.......,#,#,#,#,",
            ",,,,,,,,,.......,,,,,,,,,",
            ",#,#,#,#,#,#,#,#,#,#,#,#,",
            " ,,,K,,,,,,,,,,,OO,,K,,, ",
            " #,#,#,#,#,#,#,#OO,#,#,# ",
            "  ,,,,,,,.......,,,,,,,  ",
            "    ,#,#,#SSSSS#,#,#,    ",
            "      ,,,,SSSSS,,,,      ",
        ],
        Area::new(10, 0, 14, 1), None, 44, Goal::Abyss, Threat::None, [NpcKind::Jelly, NpcKind::Crab],
    ),
];

const SKY_COOP: [Map; 3] = [
    // Two islands with bridges between them, and the airship that nobody sees without a signal.
    drawn(
        &[
            "  ,,,,,,,~~~,,,,,,,,,~~~   ",
            " ,,#F,#,,~~~,#,#F#,#,~~~   ",
            ",,,,,,,,,===,,,,,,,,,~~~   ",
            ",#,#OO,#,~~~,#OOO,#,,~~~   ",
            ",,,,OO,,,~~~,,OOO,,,,~~~   ",
            "SSS,#,#,,~~~,#OOO,#C,~~~EEE",
            "SSS,,,,,,===,,,,,,,,.DDDEEE",
            "SSS,,#,#,===,,,#F#,,.DDDEEE",
            "SSS,,,,,,~~~,,,,,,,,.DDDEEE",
            ",,,,OOO,,~~~,#,#,OO#,~~~EEE",
            ",#,#OOO,#~~~,,,,,OO,,~~~   ",
            ",,,,,,,,,===,,,,,,,,,~~~   ",
            " ,#,#F#,,~~~,#,#,#F#,~~~   ",
            " ,,,,,,,,===,,,,,,,,,~~~   ",
            "  ,,,,,,,~~~,,,,,,,,,~~~   ",
        ],
        Area::new(0, 6, 2, 9), Some(Area::new(24, 5, 26, 9)), 44, Goal::Beacons, Threat::None, [NpcKind::Gremlin, NpcKind::Buzzard],
    ),
    // Its deck, in the middle of a storm.
    drawn(
        &[
            "         ,,,,,,,,,,,,,             ",
            "     ,,,,,#,#,#,#,#,#,,,,          ",
            "  ,,,,#,,,Y,,,,,,,,Y,,,,,#,,~~     ",
            " ,,#,,,#,#,#OOO#,#,#,#,,,,#,~~     ",
            ",,,,,,,,,,,,OOO,,,,,,,,,,,,,~~     ",
            "SSS,#,#,#,#,,,,,#,#,#,#,#,#.DDEEEEE",
            "SSS,,,,,,,,,,,,,,,,,,,,,,,,.DDEEEEE",
            "SSS,#,#,#,#,,,,,#,#,#,#,#,#.DDEEEEE",
            ",,,,,,,,,,,,OOO,,,,,,,,,,,,,~~     ",
            " ,,#,,,#,#,#OOO#,#,#,#,,,,#,~~     ",
            "  ,,,,#,,,Y,,,,,,,,Y,,,,,#,,~~     ",
            "     ,,,,,#,#,#,#,#,#,,,,          ",
            "         ,,,,,,,,,,,,,             ",
        ],
        Area::new(0, 5, 2, 7), Some(Area::new(30, 5, 34, 7)), 40, Goal::Fly, Threat::Lightning, [NpcKind::Gremlin, NpcKind::Buzzard],
    ),
    // The peak where the storm has its nest.
    drawn(
        &[
            "        ,,,,,,,,,        ",
            "     ,,#,#,#,#,#,#,,     ",
            "  ,,,,,,,,,,,,,,,,,,,,,  ",
            "  ,#,J,#,#,#,#,#,#,J,#,  ",
            " ,,,,,,,,,,,,,,,,,,,,,,, ",
            ",#,#,OO,#,#,#,#,#,OO,#,#,",
            ",,,,,OO,,.......,,OO,,,,,",
            ",#,#,,,,,.......,,,,,#,#,",
            ",,J,,,,,,...X...,,,,,,J,,",
            ",#,#,,,,,.......,,,,,#,#,",
            ",,,,,OO,,.......,,OO,,,,,",
            ",#,#,OO,#,#,#,#,#,OO,#,#,",
            " ,,,,,,,,,,,,,,,,,,,,,,, ",
            "  ,#,J,#,#,#,#,#,#,J,#,  ",
            "  ,,,,,,,.......,,,,,,,  ",
            "     ,,#,#SSSSS#,#,,     ",
            "        ,,SSSSS,,        ",
        ],
        Area::new(10, 0, 14, 1), None, 40, Goal::Roc, Threat::None, [NpcKind::Buzzard, NpcKind::Gremlin],
    ),
];

const CARNIVAL_COOP: [Map; 3] = [
    // Between the booths. Three belts with tin ducks run across it, and there is a canal at its end.
    drawn(
        &[
            "    ,,,,,,,,,,,,,,,,,~~~   ",
            "  ,#,#,#,#,#,#,#,#,#,~~~   ",
            "OO,,,,,,,,,,,,,,,,,,,~~~   ",
            "OO>>>>>>>>>>>>>>>>>>>~~~   ",
            "OO,,,,,,,,,,,,,,,,,,,~~~   ",
            " ,,#,#,#C#,#,OOO,#,#,~~~   ",
            "OO,,,,,,,,,,,,,,,,,,,DDDEEE",
            "OO<<<<<<<<<<<<<<<<<<<DDDEEE",
            "OO,,,,,,,,,,,,,,,,,,,DDDEEE",
            " ,,#,OOO,#,#,#,#,#,#,~~~   ",
            "OO,,,,,,,,,,,,,,,,,,,~~~   ",
            "OO>>>>>>>>>>>>>>>>>>>~~~   ",
            "OO,,,,,,,,,,,,,,,,,,,~~~   ",
            "  ,#,#,,SSSS,,,#,#,#,~~~   ",
            "    ,,,,SSSS,,,,,,,,,~~~   ",
        ],
        Area::new(8, 0, 11, 1), Some(Area::new(24, 6, 26, 8)), 42, Goal::Gallery, Threat::None, [NpcKind::Clown, NpcKind::Hound],
    ),
    // A carousel: two rings that turn, one against the other.
    drawn(
        &[
            "       ,,,,,,,             ",
            "    ,#,#,#,#,#,#,          ",
            "   ,,,>>>>>>>>V,,,         ",
            "  ,#,>^#,#,#,#>V,#,        ",
            " ,,,>^,,,,,,,,,>V,,,       ",
            " #,>^#,V<<<<<<,#>V,#       ",
            "SS,^,,V<,,,,,^<,,V,,,      ",
            "SS,^,#V#,OOO,#^#,V,#,DDDEEE",
            "SS,^,,V,,OOO,,^,,V,,,DDDEEE",
            "SS,^,#V#,OOO,#^#,V,#,DDDEEE",
            ",,,^,,>V,,,,,>^,,V,,,      ",
            " #,^<#,>>>>>>^,#V<,#       ",
            " ,,,^<,,,,,,,,,V<,,,       ",
            "  ,#,^<#,#,#,#V<,#,        ",
            "   ,,,^<<<<<<<<,,,         ",
            "    ,#,#,#,#,#,#,          ",
            "       ,,,,,,,             ",
        ],
        Area::new(0, 7, 1, 10), Some(Area::new(24, 7, 26, 9)), 38, Goal::Chairs, Threat::None, [NpcKind::Clown, NpcKind::Hound],
    ),
    // The ring below the big top.
    drawn(
        &[
            "       ,,,,,,,,,,,       ",
            "    ,,,#,#,#,#,#,#,,,    ",
            "  ,,,,,,,,,,,,,,,,,,,,,  ",
            " ,,,...,,#,#,#,#,,...,,, ",
            ",,,,.@.,,,,,,,,,,,.@.,,,,",
            ",#,,...,,#,#,#,#,,...,,#,",
            ",,,,,,,,,,,,,,,,,,,,,,,,,",
            ",#,#,#,#,,,...,,,#,#,#,#,",
            ",,,,,,,,,,,.@.,,,,,,,,,,,",
            ",#,#,#,#,,,...,,,#,#,#,#,",
            ",,,,,,,,,,,,,,,,,,,,,,,,,",
            ",#,,...,,#,#,#,#,,...,,#,",
            ",,,,.@.,,,,,,,,,,,.@.,,,,",
            " ,,,...,,#,#,#,#,,...,,, ",
            "  ,,,,,,,,,,,,,,,,,,,,,  ",
            "    ,,,#,#SSSSS#,#,,,    ",
            "       ,,,SSSSS,,,       ",
        ],
        Area::new(10, 0, 14, 1), None, 40, Goal::Hats, Threat::Hoops, [NpcKind::Clown, NpcKind::Hound],
    ),
];

impl Level {
    /// The stages of a level where everybody is on the same side, and none for any other.
    pub(crate) const fn maps(self) -> &'static [Map] {
        match self {
            Level::PlanetCoop => &PLANET_COOP,
            Level::PirateCoop => &PIRATE_COOP,
            Level::DragonCoop => &DRAGON_COOP,
            Level::TrainCoop => &TRAIN_COOP,
            Level::ValleyCoop => &VALLEY_COOP,
            Level::ToyCoop => &TOY_COOP,
            Level::FactoryCoop => &FACTORY_COOP,
            Level::TempleCoop => &TEMPLE_COOP,
            Level::SkyCoop => &SKY_COOP,
            Level::CarnivalCoop => &CARNIVAL_COOP,
            _ => &[],
        }
    }
    pub const fn stages(self) -> u8 {
        self.maps().len() as u8
    }
    /// What there is only here, and never comes out of an ordinary block.
    pub const fn relic(self) -> Option<ItemKind> {
        match self {
            Level::PirateCoop => Some(ItemKind::HandCannon),
            Level::DragonCoop => Some(ItemKind::StormHammer),
            Level::TrainCoop => Some(ItemKind::Revolver),
            Level::ValleyCoop => Some(ItemKind::Boomerang),
            Level::ToyCoop => Some(ItemKind::BubbleBlaster),
            Level::FactoryCoop => Some(ItemKind::RailGun),
            Level::TempleCoop => Some(ItemKind::Trident),
            Level::SkyCoop => Some(ItemKind::Grapnel),
            Level::CarnivalCoop => Some(ItemKind::MagicWand),
            _ => match self.origin() {
                Some((level, _)) => level.relic(),
                None => None,
            },
        }
    }
}

impl Map {
    /// What the drawing says about a tile. `y` points up, but the first row is the top one.
    pub fn sign(&self, p: Pos) -> Option<char> {
        let row = self.art.get((self.size.1 - 1 - p.y) as usize)?;
        row.as_bytes().get(p.x as usize).map(|b| *b as char)
    }
    pub fn tiles(&self) -> impl Iterator<Item = Pos> + use<> {
        Area::new(0, 0, self.size.0 - 1, self.size.1 - 1).tiles()
    }
    pub fn all(&self, sign: char) -> impl Iterator<Item = Pos> + '_ {
        self.tiles().filter(move |p| self.sign(*p) == Some(sign))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dir;
    use std::collections::VecDeque;

    fn stages() -> impl Iterator<Item = (String, &'static Map)> {
        let drawn = |l: Level| l.maps().iter().enumerate().filter(|(_, m)| !m.art.is_empty()).map(move |(i, m)| (format!("{l:?} {}", i + 1), m));
        Level::ALL.into_iter().flat_map(drawn)
    }

    #[test]
    fn the_drawings_say_the_same_as_the_numbers() {
        for (name, map) in stages() {
            assert!(map.art.iter().all(|row| row.len() as i32 == map.size.0), "{name}: {:?}", map.art.iter().map(|r| r.len()).collect::<Vec<_>>());
            assert!(map.size.0 % 2 == 1 && map.size.1 % 2 == 1, "{name}: {:?}", map.size);
            assert!(map.art.iter().all(|row| row.chars().all(|c| " .,#O~=DTCXNHRSE<>^VPLQUMAZIGWKFYJ@".contains(c) || c.is_ascii_lowercase())), "{name}");
            for (sign, area) in [('S', Some(map.start)), ('E', map.exit)] {
                let drawn: Vec<Pos> = map.all(sign).collect();
                assert_eq!(drawn, area.into_iter().flat_map(Area::tiles).collect::<Vec<_>>(), "{name} {sign}");
            }
            assert_eq!(map.all('X').next(), map.boss.or(map.all('X').next().filter(|_| matches!(map.goal, Goal::Beast | Goal::Abyss | Goal::Roc))), "{name}");
            assert_eq!(map.all('H').count() > 1, map.goal == Goal::Jack, "{name}");
            // Large things are found by their lower left corners.
            let is_rock = |p: Pos| map.sign(p) == Some('O');
            let covered: i32 = (map.tiles().filter(|p| is_rock(*p) && !is_rock(*p + Dir::Left) && !is_rock(*p + Dir::Down)))
                .map(|p| (0..).take_while(|k| is_rock(Pos::new(p.x + k, p.y))).count() as i32 * (0..).take_while(|k| is_rock(Pos::new(p.x, p.y + k))).count() as i32)
                .sum();
            assert_eq!(covered, map.all('O').count() as i32, "{name}: rocks have to be rectangles");
            let rails: Vec<Pos> = map.all('R').collect();
            assert_eq!(!rails.is_empty(), map.threat == Threat::Train, "{name}");
            assert!(rails.iter().all(|p| Dir::ALL.iter().filter(|d| rails.contains(&(*p + **d))).count() == 2), "{name}: the rails have to go round");
            assert_eq!(crate::toys::rails(&rails).len(), rails.len(), "{name}: one line of rails");
            assert_eq!(map.all('N').count() > 0, map.goal == Goal::Guard, "{name}");
            assert_eq!(map.all('M').count() > 0, map.goal == Goal::Core, "{name}");
            assert_eq!((map.all('Q').count(), map.all('U').count()), if map.goal == Goal::Carry { (6, 6) } else { (0, 0) }, "{name}");
            assert_eq!((map.all('P').count() > 0, map.all('L').count() > 0), (map.threat == Threat::Rams, map.threat == Threat::Gates), "{name}");
            let has = |sign: char| map.all(sign).count() > 0;
            assert_eq!([has('I'), has('G'), has('Z'), has('W'), has('K')], [Goal::Light, Goal::Light, Goal::Light, Goal::Escort, Goal::Abyss].map(|g| map.goal == g), "{name}");
            assert_eq!(has('C'), name.ends_with(" 1"), "{name}: there is one relic, on the first stage");
            assert_eq!([has('F'), has('Y'), has('J')], [Goal::Beacons, Goal::Fly, Goal::Roc].map(|g| map.goal == g), "{name}");
            assert_eq!(map.all('@').count(), if map.goal == Goal::Hats { 5 } else { 0 }, "{name}");
            assert!(map.all('@').all(|p| crate::beast::body(p).tiles().all(|q| map.sign(q).is_some_and(|c| ".@".contains(c)))), "{name}: hats need room");
            assert!(map.all('W').all(|p| crate::temple::body(p).tiles().all(|q| map.sign(q).is_some_and(|c| "W.,S".contains(c)))), "{name}: the turtle needs room");
            assert_eq!(map.all('T').count() > 0, matches!(map.goal, Goal::Targets | Goal::Dragon), "{name}");
        }
    }

    #[test]
    fn everything_that_matters_can_be_reached() {
        for (name, map) in stages() {
            // Blocks can be broken, but nothing else gives way. Before the bridges are there, and after that.
            let reach = |is_open: bool| {
                let is_way = |p: Pos| matches!(map.sign(p), Some(c) if ".,=CXHRSE<>^VPLQUAIWK@".contains(c) || matches!(map.sign(p), Some(c) if c.is_ascii_lowercase()) || c == 'D' && is_open);
                let mut seen: Vec<Pos> = map.start.tiles().take(1).collect();
                let mut open = VecDeque::from(seen.clone());
                while let Some(p) = open.pop_front() {
                    for next in Dir::ALL.map(|d| p + d) {
                        if next.x >= 0 && next.y >= 0 && next.y < map.size.1 && is_way(next) && !seen.contains(&next) {
                            seen.push(next);
                            open.push_back(next);
                        }
                    }
                }
                seen
            };
            let first = reach(false);
            for (what, sign) in [("floor", ','), ("relic", 'C'), ("boss", 'X'), ("bridge", '='), ("hatch", 'H'), ("rails", 'R'), ("keys", 'b'), ("keys", 'r'), ("cells", 'Q'), ("sockets", 'U'), ("air", 'A'), ("ray", 'I'), ("turtle", 'W'), ("crystals", 'K'), ("hats", '@')] {
                assert!(map.all(sign).all(|p| first.contains(&p)), "{name}: {what} at {:?}", map.all(sign).find(|p| !first.contains(p)));
            }
            assert!("TZFYJ".chars().flat_map(|c| map.all(c).collect::<Vec<_>>()).all(|p| Dir::ALL.iter().any(|d| first.contains(&(p + *d)))), "{name}: targets");
            let all = reach(true);
            assert!(map.all('E').all(|p| all.contains(&p)), "{name}: exit");
            assert!(map.all('D').next().is_none() || !map.all('E').any(|p| first.contains(&p)), "{name}: the exit has to be closed at first");
        }
    }
}
