//! The menus.
//!
//! Every screen has a list of lines and below it a panel with help. Where everything is depends on
//! the screen alone, and never on what is selected, typed or found on the network: a mouse that lies
//! still must stay on its line.

use crate::{
    canvas::{Atlas, Canvas, Font, Fonts, Picture, Rgba, WHITE, rainbow},
    classic::{BAR, EGG_FRAME, Look, draw_person, item_frame},
    conditions::{Conditions, Hour, Kind, Weather},
    input::{Input, Press, Reach},
    levels::{self, CHOICES, Hold, Selector, Show},
    online::{self, Online, Party, parse_address, show_address},
    players::{Hand, Verdict},
    pointers::{Points, Roster, colour, draw_hand},
    names::{self, Answer},
    round::{Dice, Round, bots, call, people},
    theater::{self, Library},
    settings::{CoopLevels, Display, GRIDS, Quality, SIDES, Scores, Settings, side},
};
use std::ops::Range;
use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*, window::CursorOptions};
use boomboom_net::{Pick, relay::show_name};
use boomboom_rules::{Dir, Experiment, ItemKind, Level, Loot, MAX_PLAYERS, MOST_TICKETS, Rates, most_players};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Main,
    Players,
    Options,
    Grid,
    Graphics,
    /// What "Random" may pick.
    Random,
    /// Ideas to try out, each with a switch.
    Experiments,
    /// How often every item comes out of blocks.
    Rates,
    ItemGuide,
    Credits,
    Scores,
    /// To host a game or join one.
    Network,
    /// The same over the internet, by way of a server.
    Online,
    /// Takes the place of the main menu while other computers take part.
    Lobby,
    /// To choose a level and start. After a round it is on top of that, which goes on behind it.
    Levels,
    /// Rounds that were recorded.
    Replays,
    /// One of them runs. See theater.rs.
    Watching,
    /// On top of a round, which stands still meanwhile. That of somebody else goes on.
    Pause,
    /// No menu.
    Playing,
}

impl Screen {
    /// Where "back" leads. `home` is the main menu or what takes its place.
    fn parent(self, home: Screen) -> Screen {
        match self {
            Screen::Grid | Screen::Graphics | Screen::Random | Screen::Experiments | Screen::Rates => Screen::Options,
            Screen::Pause => Screen::Playing,
            Screen::Online if home == Screen::Main => Screen::Network,
            _ => home,
        }
    }
}

/// What choosing a line does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Play,
    Open(Screen),
    Exit,
    Resume,
    /// Ends the round, or leaves that of another computer.
    EndGame,
    Host,
    /// One of the games found.
    Join(usize),
    /// Types the address of a host, and joins it.
    Address,
    HostOnline,
    /// Joins the game with this number on the server.
    JoinOnline(u32),
    /// Types such a number.
    Number,
    /// Types the server.
    Server,
    /// Whether our game is on the server's list.
    Public,
    /// Goes on without other computers.
    Leave,
    /// A level or a random one. See levels.rs.
    Pick(usize),
    /// One level after the other.
    Sequential,
    /// The time of day.
    Hour,
    Weather,
    /// Whether "Random" may pick this one.
    Allow(Kind, usize),
    /// Whether this one is part of the game.
    Try(Experiment),
    /// How often this comes out of blocks. Left and right change it, and choosing it resets it.
    Rate(Loot),
    /// Puts all of them back to what is usual.
    ResetRates,
    MoreRates,
    Veteran,
    /// Smooth movement or steps.
    Movement,
    /// The classic look or 3D.
    Look,
    Quality,
    Hdr,
    Overscan,
    /// Whether levels where all are on the same side can be chosen.
    CoopLevels,
    ShowScores,
    ShowItems,
    ShowPickups,
    /// Boxes around what nothing can break.
    Outlines,
    Display,
    /// One of [`GRIDS`].
    Preset(usize),
    Width,
    Height,
    Back,
    /// The next ones on the server, and after the last ones the first again.
    MoreGames,
    /// The next ones of the scores, and after the last ones the first again.
    MoreScores,
    /// Shows this recording of the page.
    Watch(usize),
    MoreReplays,
    About(ItemKind),
    Visit(&'static str),
}

impl Act {
    /// Left and right change it, and so does choosing it.
    fn is_option(self) -> bool {
        use Act::*;
        matches!(self, Public | Sequential | Hour | Weather | Veteran | Movement | Look | Quality | Hdr | Overscan | CoopLevels | ShowScores | ShowItems | ShowPickups | Outlines | Display | Width | Height | Try(_))
    }
    fn is_number(self) -> bool {
        matches!(self, Act::Width | Act::Height | Act::Rate(_))
    }
    fn is_typed(self) -> bool {
        self.is_number() || matches!(self, Act::Address | Act::Number)
    }
}

/// Something in the list of a screen.
enum Row {
    /// Half a line of nothing.
    Gap,
    /// A place for something that is not there now, and what to say about that.
    Free(&'static str),
    Heading(String),
    /// Can be chosen. The value has a column of its own.
    Line(String, Option<String>, Act),
    /// A line of a table.
    Cells([String; 4]),
    /// What the columns of the rates are.
    Captions,
}

#[derive(Resource)]
pub struct Menu {
    pub screen: Screen,
    pub selected: usize,
    pub page: usize,
    pub hue: f32,
    pub logo_hue: f32,
    /// Digits typed so far for the selected number or address.
    typed: String,
    /// The name of the server is being typed, so letters are only letters.
    is_writing: bool,
    /// The number of a game that was typed last.
    number: String,
    pub party: Party,
    pub levels: Selector,
    roster: Roster,
    /// The players' screen came up on the way to the levels, and leads there.
    is_on_the_way: bool,
    /// The scores take more than one page.
    has_more_scores: bool,
    pub library: Library,
    /// Where the lines that can be chosen were last drawn.
    lines: Vec<Rect>,
    /// What of a line with a rate the mouse is on.
    part: Option<Part>,
}

impl Default for Menu {
    fn default() -> Self {
        Menu { screen: Screen::Main, selected: 0, page: 0, hue: 0.0, logo_hue: 0.0, typed: String::new(), is_writing: false, number: String::new(), party: default(), levels: default(), roster: default(), is_on_the_way: false, has_more_scores: false, library: default(), lines: vec![], part: None }
    }
}

const GUIDE: [ItemKind; 45] = {
    use ItemKind::*;
    [
        Bomb, Power, Foot, Rollerskates, Pizza, Disease, AngelOfDeath, Hammer, AutoHammer, Detonator, Heatseeker, Flamethrower,
        Laser, Teleporter, HolyChalice, HealthMedicine, DoubleHealthMedicine, LineBomb, RandomFuse, ShortFuse, Popsicle,
        TwinPop, Banana, SwapPortal, Earthquake,
        WerewolfHead, Stopwatch, Glutton, TurtleShell, BombShell, Mommet, Firefighters, Extinguisher, Ghost, BunkerBuster,
        Resurrection, HandCannon, StormHammer, Revolver, Boomerang, BubbleBlaster, RailGun, Trident, Grapnel, MagicWand,
    ]
};
/// The guide has as many lines in each of its columns.
const GUIDE_LINES: usize = 16;

/// Where left and right lead in the guide. "Back" is the last one of the last column.
fn aside(from: usize, right: bool) -> usize {
    const PLACES: usize = 3 * GUIDE_LINES;
    let place = if from == GUIDE.len() { PLACES - 1 } else { from };
    match (place + if right { GUIDE_LINES } else { PLACES - GUIDE_LINES }) % PLACES {
        place if place == PLACES - 1 => GUIDE.len(),
        place => place.min(GUIDE.len() - 1),
    }
}

/// Two columns, with captions above and two or three other lines below.
const RATE_LINES: usize = 12;
const RATES_LEFT: usize = RATE_LINES - 2;
/// Those that fit on the screen.
const RATES: usize = RATES_LEFT + RATE_LINES - 3;

/// What has a rate, in the order of the guide.
fn all_loot() -> impl Iterator<Item = Loot> {
    std::iter::once(ItemKind::None).chain(GUIDE).map(Loot::Item).chain([Loot::Egg]).filter(|l| l.has_rate())
}
fn rate_pages() -> usize {
    all_loot().count().div_ceil(RATES)
}

fn name_of(what: Loot) -> &'static str {
    match what {
        Loot::Item(ItemKind::None) => "Empty Block",
        Loot::Item(kind) => describe(kind).0,
        Loot::Egg => "Alien Egg",
    }
}

/// What a click on a line with a rate means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Less,
    More,
    Reset,
}

/// Where everything is in such a line, in pixels from its left end: the number with its arrows, the share of all
/// blocks, the usual number, and the button.
const NUMBER: (f32, f32) = (390.0, 548.0);
const SHARE: (f32, f32) = (556.0, 656.0);
const USUAL: (f32, f32) = (664.0, 752.0);
const RESET: (f32, f32) = (762.0, 868.0);

fn part_at(x: f32) -> Option<Part> {
    let is_in = |(from, to): (f32, f32)| (from..to).contains(&x);
    let middle = (NUMBER.0 + NUMBER.1) / 2.0;
    match x {
        _ if is_in(RESET) => Some(Part::Reset),
        _ if is_in((NUMBER.0, middle)) => Some(Part::Less),
        _ if is_in((middle, NUMBER.1)) => Some(Part::More),
        _ => None,
    }
}

/// Every step makes about a tenth of a difference, whatever the rate is.
fn next_rate(rate: u16, up: bool) -> u16 {
    const STEPS: [u16; 43] = [
        0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 30, 40, 50, 60, 70, 75, 80, 90, 100, 110, 125, 150, 175, 200, 225, 250, 300, 350,
        400, 500, 600, 700, 850, 1000, 1250, 1500, 2000, 3000, 4000, MOST_TICKETS,
    ];
    if up { STEPS.into_iter().find(|s| *s > rate).unwrap_or(MOST_TICKETS) } else { STEPS.into_iter().rfind(|s| *s < rate).unwrap_or(0) }
}

/// In percent, for people.
fn percent(share: f32) -> String {
    match share * 100.0 {
        0.0 => "0%".into(),
        p if p < 0.05 => "<0.1%".into(),
        p => format!("{p:.1}%"),
    }
}

/// How many blocks have this in them, in most levels.
fn share_of(rates: &Rates, what: Loot, settings: &Settings) -> f32 {
    rates.share(what, Level::Temple, settings.experiments)
}

/// The columns of the screen for "Random" have this many lines, with a heading each.
const POOL_LINES: usize = 12;

/// Those columns: the co-op levels have one of their own.
fn pool_columns() -> [(&'static str, Kind, Range<usize>); 4] {
    let versus = boomboom_rules::Level::ALL.iter().take_while(|l| !l.is_coop()).count();
    let all = |kind: Kind| (kind.title(), kind, 0..kind.count());
    [(Kind::Level.title(), Kind::Level, 0..versus), ("Co-op Levels", Kind::Level, versus..Kind::Level.count()), all(Kind::Hour), all(Kind::Weather)]
}

/// Where left and right lead there. "Back" is the last one of the last column.
fn beside(from: usize, right: bool) -> usize {
    let mut columns = pool_columns().map(|c| c.2.len());
    columns[3] += 1;
    let (mut column, mut row) = (0, from);
    while row >= columns[column] {
        row -= columns[column];
        column += 1;
    }
    column = (column + if right { 1 } else { 3 }) % 4;
    columns[..column].iter().sum::<usize>() + row.min(columns[column] - 1)
}

/// Its name, and what it does.
pub fn describe(kind: ItemKind) -> (&'static str, &'static str) {
    match kind {
        ItemKind::None => ("None", "No item."),
        ItemKind::AngelOfDeath => ("Angel of Death", "The Angel of Death destroys part of the level and the player who picked up the item becomes blessed, no longer taking damage from their own bombs, and damaging enemies just by touching them."),
        ItemKind::Banana => ("Banana", "Heals a small amount when eaten.  Please do not litter."),
        ItemKind::Bomb => ("Extra Bomb", "+1 Bomb Limit"),
        ItemKind::Detonator => ("Detonator", "Remote bomb detonator."),
        ItemKind::Disease => ("Disease", "It is highly contagious."),
        ItemKind::Earthquake => ("Earthquake", "Rock'n'roll!  Scrambles the level layout."),
        ItemKind::Flamethrower => (
            "Hairspray & Lighter",
            "Shoots a short burst of flame in the direction you are facing.  Has a limited number of charges.",
        ),
        ItemKind::Foot => ("Bomb Kicker", "Gives you the ability to kick bombs."),
        ItemKind::Hammer => ("Hammer", "Allows you to create and destroy standard blocks."),
        ItemKind::AutoHammer => (
            "Auto Hammer",
            "While activated, blocks are automatically created behind you as you move.  Be careful!",
        ),
        ItemKind::HealthMedicine => (
            "Health Medicine",
            "Instantly heals you to full, but destroys any item you are currently holding.",
        ),
        ItemKind::DoubleHealthMedicine => (
            "Double Health Medicine",
            "Instantly heals you to full, but destroys any item you are currently holding.  Comes with one additional dose that can be used later.",
        ),
        ItemKind::Heatseeker => {
            ("Heat-Seeking Missiles", "Smart missiles that chase an enemy, above all a werewolf.  On co-op levels, they chase only your common enemies.  They speed up on straight stretches, and slow down again to make a turn.  Has a limited number of charges.")
        }
        ItemKind::HolyChalice => ("Holy Chalice", "The holder is immune to damage from Angel of Death arrival or physical contact with a blessed player."),
        ItemKind::Laser => (
            "Laser",
            "Shoots a long range laser in the direction you are facing.  Has a limited number of charges.",
        ),
        ItemKind::LineBomb => ("Line Bomb", "Causes a line of bombs to extend in the direction you are facing."),
        ItemKind::Pizza => {
            ("Pizza", "A small heal that does not destroy your current item.  Contains no preservatives.  The longer a pizza sits uneaten, the higher the chance of food poisoning.")
        }
        ItemKind::Popsicle => ("Popsicle", "The next player or werewolf you touch is frozen for a short amount of time.  On co-op levels, the next enemy."),
        ItemKind::Power => ("Power", "+1 Bomb Power"),
        ItemKind::RandomFuse => ("Cheap Bombs", "Your bombs have random fuse length."),
        ItemKind::Teleporter => ("Teleporter", "Single-use emergency teleporter."),
        ItemKind::Rollerskates => ("Rollerskates", "Increases your movement speed."),
        ItemKind::ShortFuse => ("Short Fuse", "Causes your bombs to have a short fuse time."),
        ItemKind::SwapPortal => ("Portal", "You and a random living player swap positions on the map."),
        ItemKind::WerewolfHead => (
            "Werewolf Head",
            "Turns you into a werewolf, for good.  Attack with the bomb button, and dash three tiles ahead with the item button.",
        ),
        ItemKind::TwinPop => ("Twin Pop", "The next player or werewolf you touch is frozen for a medium amount of time.  On co-op levels, the next enemy."),
        ItemKind::Stopwatch => (
            "Stopwatch",
            "Experiment.  Time stands still for everybody but you, for five seconds.  You can move, use and collect items, and nothing can hurt you until time resumes.  On co-op levels it stops only your enemies, and your whole team goes on.",
        ),
        ItemKind::Glutton => (
            "Glutton",
            "Experiment.  For 15 seconds you are a ball with fangs, and all others are imps.  Eat candy to heal.  A red imp kills you with a touch, but a chili turns them blue, and then you can eat them.",
        ),
        ItemKind::HandCannon => (
            "Hand Cannon",
            "Treasure of Skull Cove Coop.  Fires a cannonball that explodes at the first thing it hits, as often as you like, with a moment to load it.  Nothing can take its place, and if you die, it lies there for somebody else.",
        ),
        ItemKind::StormHammer => (
            "Storm Hammer",
            "Treasure of Dragon's Keep Coop.  Breaks the blocks around you, and sends lightning to the enemies that are close, as often as you like, with a few seconds in between.  Nothing can take its place, and if you die, it lies there for somebody else.",
        ),
        ItemKind::Revolver => (
            "Silver Revolver",
            "Treasure of Midnight Express Coop.  Six quick shots straight ahead, then it has to be loaded, and never runs out.  Nothing can take its place, and if you die, it lies there for somebody else.",
        ),
        ItemKind::Boomerang => (
            "Boomerang",
            "Treasure of Lost Valley Coop.  Flies seven tiles ahead and back again, through everybody in its way, and opens the first block it hits.  Catch it, and throw it again.  Nothing can take its place, and if you die, it lies there for somebody else.",
        ),
        ItemKind::BubbleBlaster => (
            "Bubble Blaster",
            "Treasure of Toy Room Coop.  Catches the first enemy ahead of you in a bubble.  Touch it, or let anything hit it, and it bursts together with whoever is in there.  Never runs out.  Nothing can take its place, and if you die, it lies there for somebody else.",
        ),
        ItemKind::RailGun => (
            "Rail Gun",
            "Treasure of Robot Works Coop.  Shoots through enemies and blocks up to the next wall, and never runs out.  Nothing can take its place, and if you die, it lies there for somebody else.",
        ),
        ItemKind::Trident => (
            "Trident",
            "Treasure of Sunken Temple Coop.  Sends out a wave that sweeps away enemies, blocks and bombs, and never runs out.  Nothing can take its place, and if you die, it lies there for somebody else.",
        ),
        ItemKind::Grapnel => (
            "Grapnel",
            "Treasure of Sky Harbor Coop.  Its hook pulls enemies and items to you, and you to whatever it holds on to, even over an abyss.  Never runs out.  Nothing can take its place, and if you die, it lies there for somebody else.",
        ),
        ItemKind::MagicWand => (
            "Magic Wand",
            "Treasure of Crooked Carnival Coop.  Turns the first enemy ahead of you into a rabbit that hurts nobody, and a block into an item.  Never runs out.  Nothing can take its place, and if you die, it lies there for somebody else.",
        ),
        ItemKind::PowerCell => ("Power Cell", "Has to be carried to a socket on the assembly line of Robot Works Coop."),
        ItemKind::PuzzlePiece => ("Puzzle Piece", "Part of the bridge on the carpet of Toy Room Coop."),
        ItemKind::TurtleShell => ("Turtle Shell", "Experiment.  As long as you hold it, flames, lasers, rockets and claws from behind do nothing to you."),
        ItemKind::BombShell => ("Armored Bombs", "Experiment.  Bombs that you lay while you hold it are plated in silver metal.  Flames, lasers and rockets can't set them off, or get past them."),
        ItemKind::Mommet => ("Mommet", "Experiment.  Put it down and hurt it.  40% of that hurts the nearest player but you."),
        ItemKind::Firefighters => ("Firefighters", "Experiment.  They run from bomb to bomb for ten seconds, and put out all that they can reach.  Nothing is left of those bombs."),
        ItemKind::Extinguisher => ("Fire Extinguisher", "Experiment.  Removes the bombs ahead of you before they go off.  Reaches as far as hairspray."),
        ItemKind::Ghost => ("Ghost", "Experiment.  Steals the item of a random player, and for a few seconds you take only half damage."),
        ItemKind::BunkerBuster => ("Bunker Busters", "Experiment.  A drill item with 3 charges.  Using it leaves a hole in the ground.  Whoever falls in is hurt, and teleports to their spawn point."),
        ItemKind::Resurrection => ("Resurrection", "Only on co-op levels.  Brings a dead player back to life.  As long as anybody is dead, the next block has one in it."),
    }
}

/// What an experiment adds, for its switch. Up to three lines.
fn explain(experiment: Experiment) -> &'static str {
    match experiment {
        Experiment::Holes => "Bunker busters blow holes into the floor.  Whoever falls in is hurt a little, and comes out where they started.  Cracks around a hole break when they burn or soon after a step.  A hammer mends them.",
        Experiment::Stopwatch => "An item that stops time for everybody but whoever uses it.",
        Experiment::Glutton => "A rare item that turns whoever finds it into a glutton with sharp fangs for a while, and everybody else into imps.  Whoever is caught or eaten is dead at once.",
        Experiment::Facehugger => "Rarely there is an egg in a block.  Destroy it before it hatches.  A hit from the front gets a facehugger off your face, and a full healing potion cures what it leaves behind.  The Alien Planet always has eggs, even if this is off.",
        Experiment::TurtleShell => "An item that keeps off everything that comes from behind.",
        Experiment::BombShells => "An item that plates the bombs you lay in metal, so that nobody else can set them off.",
        Experiment::Mommet => "A doll to put down.  Some of what hurts it hurts the nearest other player.",
        Experiment::Firefighters => "An item that calls firefighters, who remove bombs before they go off.",
        Experiment::Extinguisher => "An item that removes the bombs ahead of you.",
        Experiment::Ghost => "An item that steals what somebody else holds, and makes you hard to hurt for a moment.",
    }
}

impl Menu {
    pub fn is_playing(&self) -> bool {
        self.screen == Screen::Playing
    }
    pub fn is_paused(&self) -> bool {
        self.screen == Screen::Pause
    }
    pub fn open(&mut self, screen: Screen) {
        (self.screen, self.selected) = (screen, 0);
        self.typed.clear();
        self.is_writing = false;
        self.lines.clear();
    }
    /// The next level is being chosen.
    /// How much darker the round is behind the choice of the next level, and when it has just ended. That goes
    /// below the cards of the players.
    pub fn shade(&self, round: &Round) -> f32 {
        if self.is_choosing() && !(self.party.is_waiting && self.party.is_guest) {
            return 0.72;
        }
        let is_seen = self.screen != Screen::Players && !self.is_paused() && !self.party.is_waiting;
        ending(round).filter(|_| is_seen).map_or(0.0, |(_, ms)| 0.42 * appears(ms))
    }
    pub fn is_choosing(&self) -> bool {
        self.screen == Screen::Levels
    }
    fn open_levels(&mut self, settings: &Settings) {
        self.open(Screen::Levels);
        self.levels.open();
        self.selected = self.levels.only.unwrap_or(levels::choice(settings.chosen_level()));
    }
    fn open_players(&mut self, input: &mut Input) {
        self.is_on_the_way = self.is_choosing();
        self.open(Screen::Players);
        self.roster.open();
        // Everybody at once.
        input.control.forget();
    }
    /// Leaves this screen, for the line that led to it.
    /// After one of them, at the same place in the list.
    pub fn open_replays_again(&mut self) {
        self.open(Screen::Replays);
        self.selected = self.acts().iter().position(|a| *a == Act::Watch(self.library.line)).unwrap_or(0);
    }
    fn back(&mut self) {
        let from = self.screen;
        self.page = 0;
        self.open(from.parent(self.home()));
        self.selected = self.acts().iter().position(|a| *a == Act::Open(from)).unwrap_or(0);
    }
    fn home(&self) -> Screen {
        if self.party.is_online() { Screen::Lobby } else { Screen::Main }
    }
    fn chosen(&self) -> Option<Act> {
        self.acts().get(self.selected).copied()
    }
    /// Digits go into a number instead of moving around.
    pub fn is_typing(&self) -> bool {
        self.is_writing() || self.chosen().is_some_and(Act::is_typed)
    }
    /// And so do letters.
    pub fn is_writing(&self) -> bool {
        self.is_writing || self.is_naming()
    }
    /// Somebody says who they are.
    pub fn is_naming(&self) -> bool {
        self.screen == Screen::Players && self.roster.naming.is_some()
    }
    /// What to call whoever has this slot.
    fn name(&self, slot: usize, input: &Input) -> String {
        let names = if self.party.is_online() { self.party.names } else { input.names() };
        call(slot, &names[slot])
    }
    /// Keeps the same line selected while the lines around it come and go.
    pub fn keep_place(&mut self, change: impl FnOnce(&mut Party)) {
        let before = self.chosen();
        change(&mut self.party);
        self.page = self.page.min(self.party.listed.len().saturating_sub(1) / LISTED);
        let acts = self.acts();
        if before != acts.get(self.selected).copied() {
            let is_game = |a: &Act| matches!(a, Act::JoinOnline(_));
            // The one below it if the game has gone.
            self.selected = acts.iter().position(|a| Some(*a) == before).unwrap_or(self.selected.min(acts.len() - 1));
            if before.as_ref().is_some_and(is_game) && acts.iter().all(|a| Some(*a) != before) {
                self.selected = 0; // Nobody should join another one by accident.
            }
        }
    }

    fn rows(&self, settings: &Settings, session: &Scores, input: &Input) -> Vec<Row> {
        use Row::{Free, Gap, Heading};
        let line = |t: &str, act| Row::Line(t.into(), None, act);
        let with = |t: &str, value: &str, act| Row::Line(t.into(), Some(value.into()), act);
        let pick = |t: &str, yes: bool, a: &str, b: &str, act| with(t, if yes { a } else { b }, act);
        let back = || line(if self.party.is_online() { "Back to Lobby" } else { "Back to Main Menu" }, Act::Back);
        // What is being typed, or what was before.
        let typed = |t: &str, kept: &str, act: Act| {
            let is_typing = self.chosen_is(act) && (self.is_writing || !self.typed.is_empty());
            let value = if is_typing { format!("{}_", self.typed) } else if kept.is_empty() { "...".into() } else { kept.into() };
            Row::Line(t.into(), Some(value), act)
        };
        // As many places as there can be games, whether there are any or not.
        let places = |games: Vec<Row>, none: &'static str| {
            let free = (games.len()..LISTED).map(move |i| Free(if i == 0 { none } else { "" }));
            games.into_iter().chain(free)
        };
        match self.screen {
            Screen::Playing | Screen::Watching => vec![],
            Screen::Replays => {
                let mut rows: Vec<Row> = self.library.lines().enumerate().map(|(i, (what, who))| with(&what, &who, Act::Watch(i))).collect();
                if rows.is_empty() {
                    rows.push(Free("There are none yet. Every round is recorded by itself."));
                }
                rows.resize_with(theater::LISTED, || Free(""));
                rows.push(if self.library.len() > theater::LISTED { with("More Replays", &format!("Page {} of {}", self.page + 1, self.library.pages()), Act::MoreReplays) } else { Free("") });
                rows.push(back());
                rows
            }
            Screen::Main => vec![
                with("Play", &players(input.seated()), Act::Play),
                line("Network Game", Act::Open(Screen::Network)),
                line("Players", Act::Open(Screen::Players)),
                line("Replays", Act::Open(Screen::Replays)),
                line("Options", Act::Open(Screen::Options)),
                line("Item Guide", Act::Open(Screen::ItemGuide)),
                line("Credits", Act::Open(Screen::Credits)),
                line("Scores", Act::Open(Screen::Scores)),
                line("Exit", Act::Exit),
            ],
            Screen::Network => {
                let games = self.party.games.iter().take(LISTED).enumerate().map(|(i, game)| {
                    let people = players(game.found.players as usize);
                    let state = match (game.found.same_version, game.found.playing) {
                        (false, _) => "has another version".into(),
                        (true, true) => format!("{people}, playing"),
                        (true, false) => format!("{people}, waiting"),
                    };
                    with(&format!("Join {}", show_address(game.address)), &state, Act::Join(i))
                });
                let mut rows = vec![
                    line("Host a Game", Act::Host),
                    typed("Join Address", &settings.address, Act::Address),
                    line("Online Games", Act::Open(Screen::Online)),
                    Gap,
                    Heading("Games on this network".into()),
                ];
                rows.extend(places(games.collect(), "Looking for games..."));
                rows.extend([Gap, back()]);
                rows
            }
            Screen::Online => {
                let all = &self.party.listed;
                let games = all.iter().skip(self.page * LISTED).take(LISTED).map(|g| {
                    let state = match (g.status.is_playing, g.status.has_room) {
                        (_, false) => "full",
                        (true, _) => "playing",
                        (false, _) => "waiting",
                    };
                    let state = format!("{}, {state}", players(g.status.players as usize));
                    with(&format!("Join {}", show_name(g.name)), &state, Act::JoinOnline(g.id))
                });
                let mut rows = vec![
                    line("Host a Game", Act::HostOnline),
                    pick("Who Can Join", settings.is_public, "Everybody", "Only with its number", Act::Public),
                    typed("Join Number", &self.number, Act::Number),
                    typed("Server", settings.relay(), Act::Server),
                    Heading("Games on the server".into()),
                ];
                rows.extend(places(games.collect(), "None"));
                rows.push(if all.len() > LISTED {
                    with("More Games", &format!("Page {} of {}", self.page + 1, all.len().div_ceil(LISTED)), Act::MoreGames)
                } else {
                    Free("")
                });
                rows.push(line("Back", Act::Back));
                rows
            }
            Screen::Lobby => {
                let party = &self.party;
                let mut rows = vec![
                    if party.is_host {
                        with("Play", &players(party.players()), Act::Play)
                    } else {
                        Free(if party.is_in { "The host starts the round." } else { "" })
                    },
                    line("Players", Act::Open(Screen::Players)),
                    line("Options", Act::Open(Screen::Options)),
                ];
                if party.is_host && party.is_relayed {
                    rows.push(pick("Who Can Join", settings.is_public, "Everybody", "Only with its number", Act::Public));
                }
                rows.push(line(if party.is_host { "Stop Hosting" } else { "Leave" }, Act::Leave));
                rows
            }
            // Has pointers instead of lines. See pointers.rs.
            Screen::Players => vec![line("Done", Act::Back)],
            // Has pictures. See levels.rs.
            Screen::Levels => {
                let mut rows: Vec<_> = (0..CHOICES).map(|i| line(levels::name(i), Act::Pick(i))).collect();
                if !self.party.is_guest {
                    // Whatever else changes the next round belongs here.
                    rows.push(pick("Sequential", settings.sequential, "ON", "OFF", Act::Sequential));
                    rows.push(with("Time", settings.hour.map_or("Random", Hour::name), Act::Hour));
                    rows.push(with("Weather", settings.weather.map_or("Random", Weather::name), Act::Weather));
                    rows.push(pick("Veteran Mode", settings.veteran, "ON", "OFF", Act::Veteran));
                    rows.push(line("Players", Act::Open(Screen::Players)));
                }
                rows.push(line("Menu", Act::Back));
                rows
            }
            Screen::Grid => {
                let mut rows: Vec<_> =
                    GRIDS.iter().enumerate().map(|(i, (name, w, h))| with(name, &format!("{w} x {h}"), Act::Preset(i))).collect();
                rows.extend([
                    Gap,
                    typed("Width", &settings.width.to_string(), Act::Width),
                    typed("Height", &settings.height.to_string(), Act::Height),
                    Gap,
                    line("Back to Options", Act::Back),
                ]);
                rows
            }
            Screen::Options => {
                let mut rows = vec![
                    pick("Veteran Mode", settings.veteran, "ON", "OFF", Act::Veteran),
                    pick("Movement", settings.smooth, "Smooth", "Steps", Act::Movement),
                    with("Grid Size", &format!("{} x {}", settings.width, settings.height), Act::Open(Screen::Grid)),
                    line("Random Choices", Act::Open(Screen::Random)),
                    with("Co-op Levels", settings.coop_levels.name(), Act::CoopLevels),
                    with("Experiments", &match settings.experiments.count() {
                        0 => "OFF".into(),
                        n => format!("{n} ON"),
                    }, Act::Open(Screen::Experiments)),
                    with("Item Drop Rates", &match settings.rates.changes().count() {
                        0 => "Default".into(),
                        n => format!("{n} changed"),
                    }, Act::Open(Screen::Rates)),
                    pick("Graphics", settings.scene, "3D", "Classic", Act::Open(Screen::Graphics)),
                    pick("Show Scores During Game", settings.show_scores, "Yes", "No", Act::ShowScores),
                    pick("Show Held Items", settings.show_items, "Yes", "No", Act::ShowItems),
                    pick("Show Names of New Items", settings.show_pickups, "Yes", "No", Act::ShowPickups),
                    Gap,
                    back(),
                ];
                if self.party.is_guest {
                    // The rest is up to the host.
                    rows.drain(..7);
                }
                rows
            }
            Screen::Graphics => vec![
                pick("Graphics", settings.scene, "3D", "Classic", Act::Look),
                pick("3D Quality", settings.quality == Quality::High, "High", "Low", Act::Quality),
                pick("3D HDR", settings.hdr, "ON", "OFF", Act::Hdr),
                with("Screen", settings.display.name(), Act::Display),
                pick("Outline Unbreakable Blocks", settings.show_outlines, "ON", "OFF", Act::Outlines),
                with("Overscan Compensation", &settings.overscan.to_string(), Act::Overscan),
                Gap,
                line("Back to Options", Act::Back),
            ],
            Screen::Random => {
                let mut rows = vec![];
                for (title, kind, all) in pool_columns() {
                    rows.push(Heading(title.into()));
                    rows.extend(all.map(|i| pick(kind.name(i), settings.pool.has(kind, i), "Yes", "No", Act::Allow(kind, i))));
                    if kind != Kind::Weather {
                        rows.resize_with(rows.len().next_multiple_of(POOL_LINES), || Free(""));
                    }
                }
                rows.push(line("Back to Options", Act::Back));
                rows
            }
            Screen::Experiments => {
                let mut rows: Vec<_> = Experiment::ALL.iter().map(|e| pick(e.name(), settings.experiments.has(*e), "ON", "OFF", Act::Try(*e))).collect();
                rows.extend([Gap, line("Back to Options", Act::Back)]);
                rows
            }
            Screen::Rates => {
                let mut rows: Vec<_> = (all_loot().skip(self.page * RATES).take(RATES))
                    .map(|what| typed(name_of(what), &settings.rates.of(what).to_string(), Act::Rate(what)))
                    .collect();
                rows.resize_with(RATES, || Free(""));
                rows.insert(RATES_LEFT, with("More Items", &format!("Page {} of {}", self.page + 1, rate_pages()), Act::MoreRates));
                rows.insert(RATES_LEFT + 1, Row::Captions);
                rows.insert(0, Row::Captions);
                rows.extend([line("Reset All to Default", Act::ResetRates), line("Back to Options", Act::Back)]);
                rows
            }
            Screen::ItemGuide => {
                let mut rows: Vec<_> = GUIDE.map(|kind| line(describe(kind).0, Act::About(kind))).into();
                rows.push(back());
                rows
            }
            Screen::Credits => vec![
                Heading("BoomBoom created by".into()),
                with("Brian", "briansgames.com", Act::Visit("http://www.briansgames.com/")),
                Gap,
                Heading("Theme and Retro level music by".into()),
                with("Souleye", "souleye.se", Act::Visit("http://www.souleye.se/")),
                Gap,
                Heading("Music of the other levels by".into()),
                with("Eric Skiff", "ericskiff.com", Act::Visit("http://www.ericskiff.com/")),
                Gap,
                Heading("Font of the menus: Fira Sans, (c) The Mozilla Foundation and Telefonica S.A.".into()),
                Gap,
                back(),
            ],
            Screen::Scores => {
                let both = |[now, all]: [u32; 2]| format!("{now} / {all}");
                let list = standings(settings, session);
                let pages = list.len().div_ceil(STANDINGS);
                let page = self.page.min(pages.saturating_sub(1));
                let mut rows = vec![Row::Cells(["Session / Overall", "Won", "Lost", "Tied"].map(String::from))];
                let shown = list.iter().skip(page * STANDINGS).take(STANDINGS);
                rows.extend(shown.map(|s| Row::Cells([s.name.clone(), both(s.wins), both(s.losses), both(s.tied)])));
                rows.resize_with(1 + STANDINGS, || Free(""));
                rows.push(Row::Cells(["Rounds nobody won".into(), String::new(), String::new(), both([session.ties, settings.scores.ties])]));
                rows.push(if self.has_more_scores { with("More Players", &format!("Page {} of {pages}", page + 1), Act::MoreScores) } else { Free("") });
                rows.push(back());
                rows
            }
            Screen::Pause => {
                let end = if self.party.is_guest { "Leave" } else if self.party.is_host { "End Round" } else { "End Game" };
                let mut rows = vec![line("Resume", Act::Resume), pick("Graphics", settings.scene, "3D", "Classic", Act::Look)];
                // Everybody has to move the same way, so with other computers that stays as it began.
                if !self.party.is_online() {
                    rows.push(pick("Movement", settings.smooth, "Smooth", "Steps", Act::Movement));
                }
                rows.push(pick("Outline Unbreakable Blocks", settings.show_outlines, "ON", "OFF", Act::Outlines));
                rows.push(line(end, Act::EndGame));
                rows
            }
        }
    }

    /// Whether this line, which can be typed on, is selected. Without going through
    /// [`Menu::rows`], which needs to know this.
    fn chosen_is(&self, act: Act) -> bool {
        let place = match (self.screen, act) {
            (Screen::Network, Act::Address) => 1,
            (Screen::Online, Act::Number) => 2,
            (Screen::Online, Act::Server) => 3,
            (Screen::Grid, Act::Width) => GRIDS.len(),
            (Screen::Grid, Act::Height) => GRIDS.len() + 1,
            // After those of the left column comes the line for the next page.
            (Screen::Rates, Act::Rate(what)) => {
                let place = all_loot().skip(self.page * RATES).position(|l| l == what).unwrap_or(usize::MAX - 1);
                place + (place >= RATES_LEFT) as usize
            }
            _ => return false,
        };
        self.selected == place
    }

    fn title(&self) -> String {
        let party = &self.party;
        match self.screen {
            Screen::Main | Screen::Playing => "",
            Screen::Players => "Players",
            Screen::Options => "Options",
            Screen::Grid => "Grid Size",
            Screen::Graphics => "Graphics",
            Screen::Random => "Random Choices",
            Screen::Experiments => "Experiments",
            Screen::Rates => "Item Drop Rates",
            Screen::ItemGuide => "Item Guide",
            Screen::Credits => "Credits",
            Screen::Scores => "Scores",
            Screen::Replays => "Replays",
            Screen::Watching => "",
            Screen::Network => "Network Game",
            Screen::Online => "Online Games",
            Screen::Levels => "Choose a Level",
            Screen::Pause => "Paused",
            Screen::Lobby => {
                return match (party.is_host, party.is_in, party.is_relayed) {
                    (true, _, true) => match &party.number {
                        Some(number) => format!("{}, Number {number}", party.address),
                        None => format!("{} ...", party.address),
                    },
                    (true, ..) => format!("Your game at {}", party.address),
                    (false, true, true) => party.address.clone(),
                    (false, true, false) => format!("The game at {}", party.address),
                    (false, false, _) => format!("Connecting to {} ...", party.address),
                };
            }
        }
        .into()
    }

    /// What the panel at the bottom says about the selected line. It has room for three lines.
    fn help(&self, settings: &Settings) -> String {
        let Some(act) = self.chosen() else { return String::new() };
        let party = &self.party;
        let is_network = matches!(self.screen, Screen::Network | Screen::Online);
        if let Some(trouble) = party.trouble.as_ref().filter(|_| is_network) {
            return trouble.clone();
        }
        if let Some(trouble) = self.library.trouble.as_ref().filter(|_| self.screen == Screen::Replays) {
            return format!("This round can't be shown: {trouble}.");
        }
        // How others get in is what matters here, whatever is selected.
        if self.screen == Screen::Lobby && party.is_host {
            return match (&party.server_note, party.is_relayed, settings.is_public) {
                (_, false, _) => "Others on this network find your game under \"Network Game\", or type the address above.".into(),
                (note, ..) if !note.is_empty() => format!("{note}\nOn this network others find the game anyway."),
                (_, _, true) => "Others find your game under \"Online Games\", or join with its number.".into(),
                (_, _, false) => "Tell the number to those you want to play with. They type it under \"Online Games\".".into(),
            };
        }
        match act {
            Act::About(kind) => describe(kind).1,
            Act::Try(experiment) => explain(experiment),
            Act::Open(Screen::Experiments) => "New ideas for items and more, to switch on one by one.  All of them count from the next round on.",
            Act::Open(Screen::Rates) => "How often every item comes out of blocks.  Counts from the next round on.",
            Act::Rate(what) => {
                let usual = percent(share_of(&Rates::default(), what, settings));
                let first = match what {
                    Loot::Item(ItemKind::None) => "How many blocks are empty for every hundred that are not.".into(),
                    Loot::Egg if !settings.experiments.has(Experiment::Facehugger) => "Its experiment is off, so for now only the Alien Planet has any.".into(),
                    Loot::Egg => format!("By default {usual} of all blocks have one, and six times as many on the Alien Planet."),
                    _ if what.experiment().is_some_and(|e| !settings.experiments.has(e)) => "Its experiment is off, so for now it never turns up.".into(),
                    Loot::Item(ItemKind::AngelOfDeath) => format!("By default {usual} of all blocks have it, and six times as many in the desert.  Only one per round."),
                    Loot::Item(ItemKind::WerewolfHead) => "By default only a werewolf leaves it behind.".into(),
                    _ => format!("By default {usual} of all blocks have it.  The higher the number, the more there are."),
                };
                return format!("{first}\nLeft and right change the number, or type one.  Enter or the bomb button resets it.");
            }
            Act::ResetRates => "Every item turns up as often as it usually does.",
            Act::MoreRates => "The other items.",
            Act::Play => "Choose a level and start.  Everybody joins by pressing a button.",
            Act::Open(Screen::Network) => "Play with other computers, on this network or over the internet.",
            Act::Open(Screen::Players) => "Who plays, with which controller or keys, and as which character.",
            Act::Open(Screen::Options) => "How the game plays and looks.",
            Act::Open(Screen::ItemGuide) => "What all the items do.",
            Act::Open(Screen::Credits) => "Who made this game and its music.",
            Act::Open(Screen::Scores) => "How often everybody has won and lost.",
            Act::Open(Screen::Replays) => "Watch rounds again. The game records all of them.",
            Act::Watch(_) => "Watch this round.",
            Act::Open(Screen::Graphics) => "Classic or 3D, full screen or in a window, and more.",
            Act::Open(Screen::Random) => "Which levels, times of day and weather \"Random\" may pick.  \"Sequential\" plays the same levels.",
            Act::Open(Screen::Grid) => "How large the board is.",
            Act::Open(Screen::Online) => "Play over the internet, by way of a server.",
            Act::Host => "Others on this network can join your game.",
            Act::Address => "Type the address that the host sees in the lobby, then press Enter.",
            Act::Server if self.is_writing => "Type its address, such as play.example.com, then press Enter.",
            Act::Number => "Type the six digits that the host sees, then press Enter.",
            Act::Public if settings.is_public => "Everybody who uses this server sees your game in the list.",
            Act::Public => "Your game is not in the list.  Others need its number to join.",
            _ if self.screen == Screen::Online => &party.server_note,
            Act::Allow(Kind::Level, i) if settings.pool.has(Kind::Level, i) && !settings.pool.is_last(Kind::Level, i) => "\"Random\" and \"Sequential\" may pick this.",
            Act::Allow(Kind::Level, i) if !settings.pool.has(Kind::Level, i) => "\"Random\" and \"Sequential\" leave this out.  You can still choose it yourself.",
            Act::Allow(kind, i) if settings.pool.is_last(kind, i) => "\"Random\" needs something to pick, so this one has to stay.",
            Act::Allow(kind, i) if settings.pool.has(kind, i) => "\"Random\" may pick this.",
            Act::Allow(..) => "\"Random\" never picks this.  You can still choose it yourself.",
            Act::Sequential => "One level after the other, and then from the start.  \"Random Choices\" under \"Options\" says which ones.",
            Act::Hour | Act::Weather if !settings.scene => "Only shows in the 3D look.  The classic one stays as it is.",
            Act::Hour if settings.hour == Some(Hour::Midnight) => "Pitch black, but for torches, lamps, bombs and fire.",
            Act::Hour => "How bright it is, and where the light comes from.",
            Act::Weather => "Only changes how the level looks, not how it plays.",
            Act::Veteran => "Everybody starts fast and with two bombs, but with hardly any health.",
            Act::Movement => "Smooth glides from tile to tile.  Steps jumps, as in the first version.",
            Act::Look => "F2 swaps the classic look and 3D at any time.",
            Act::Quality => "Low is for graphics cards that are not made for games.",
            Act::CoopLevels => match settings.coop_levels {
                CoopLevels::Shown => "Levels where you play together against others have a place of their own beside the rest.",
                CoopLevels::Hidden => "Levels where you play together against others can't be chosen, and never turn up.",
                CoopLevels::Only => "There are only levels where you play together against others.",
            },
            Act::Hdr => "Brighter lights and fire on HDR displays, if HDR is on in Windows.",
            Act::Display => "A window, a window that covers the whole screen, or full screen for the game alone.",
            Act::Overscan => "Makes the picture smaller, for televisions that cut off its edges.",
            Act::ShowScores => "How often everybody has won, next to their health.",
            Act::ShowItems => "What you hold, below your health.  Players at other computers never see it.",
            Act::ShowPickups => "Whenever you pick something up, a message above you says what it is.",
            Act::Outlines => "Draws a box around everything that no bomb can break.",
            Act::Visit(_) => "Opens the website in your browser.",
            Act::Width | Act::Height => {
                return format!("Type an odd number from {} to {}, or press left and right.", SIDES.start(), SIDES.end());
            }
            _ if self.screen == Screen::Grid => {
                let most = most_players(settings.width, settings.height);
                let more = if most < MAX_PLAYERS { "  Gets wider when there are more." } else { "" };
                return format!("Now {} x {}, with room for {most} players.{more}", settings.width, settings.height);
            }
            _ => "",
        }
        .into()
    }

    /// What can be chosen, from top to bottom.
    fn acts(&self) -> Vec<Act> {
        let rows = self.rows(&Settings::default(), &Scores::default(), &Input::default());
        rows.into_iter().filter_map(|r| if let Row::Line(.., act) = r { Some(act) } else { None }).collect()
    }
}

/// Somebody's line in the scores: this session and overall.
struct Standing {
    name: String,
    wins: [u32; 2],
    losses: [u32; 2],
    tied: [u32; 2],
}

/// Everybody who has played, whoever has won most first. Those without a name go by their slot.
fn standings(settings: &Settings, session: &Scores) -> Vec<Standing> {
    let all = &settings.scores;
    let has_played = |s: &Standing| s.wins[1] + s.losses[1] + s.tied[1] > 0;
    let mut list: Vec<Standing> = vec![];
    for r in &all.named {
        let now = session.named.iter().find(|n| n.name.is_same(&r.name)).copied().unwrap_or_default();
        list.push(Standing { name: r.name.to_string(), wins: [now.wins, r.wins], losses: [now.losses, r.losses], tied: [now.tied, r.tied] });
    }
    for i in 0..MAX_PLAYERS {
        let pair = |f: fn(&Scores) -> &[u32; MAX_PLAYERS]| [f(session)[i], f(all)[i]];
        list.push(Standing { name: call(i, &default()), wins: pair(|s| &s.wins), losses: pair(|s| &s.losses), tied: pair(|s| &s.tied) });
    }
    list.retain(has_played);
    list.sort_by_key(|s| (std::cmp::Reverse(s.wins[1]), s.losses[1]));
    list
}

/// Those that fit on the screen.
const STANDINGS: usize = 8;

fn players(n: usize) -> String {
    if n == 1 { "1 player".into() } else { format!("{n} players") }
}

/// Games on the server that fit on the screen.
const LISTED: usize = 4;

fn type_address(menu: &mut Menu, c: char) {
    menu.party.trouble = None;
    let most = match menu.chosen() {
        Some(Act::Number) => 6,
        Some(Act::Server) => 40,
        _ => "255.255.255.255:65535".len(),
    };
    if menu.typed.len() < most {
        menu.typed.push(c);
    }
}

fn visit(address: &str) {
    let (program, first): (_, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    if let Err(e) = std::process::Command::new(program).args(first).arg(address).spawn() {
        warn!("Could not open {address}: {e}");
    }
}

/// The next one of all of them, or the one before. Random comes first.
fn turn<T: Copy + PartialEq>(now: &mut Option<T>, all: &[T], up: bool) {
    let at = now.map_or(0, |now| 1 + all.iter().position(|t| *t == now).unwrap_or(0));
    let next = (at + if up { 1 } else { all.len() }) % (all.len() + 1);
    *now = next.checked_sub(1).map(|i| all[i]);
}

/// All that can be chosen for something on the screen with the levels, in the order of [`turn`], and
/// which of them it is.
fn options(settings: &Settings, act: Act) -> Option<(Vec<&'static str>, usize)> {
    let (names, now): (Vec<_>, _) = match act {
        Act::Hour => (Hour::ALL.map(Hour::name).into(), settings.hour.map(|h| h as usize)),
        Act::Weather => (Weather::ALL.map(Weather::name).into(), settings.weather.map(|w| w as usize)),
        _ => return None,
    };
    Some((std::iter::once("Random").chain(names).collect(), now.map_or(0, |i| i + 1)))
}

/// Changes an option. Everything but the overscan setting goes round in circles.
fn adjust(settings: &mut Settings, act: Act, up: bool) {
    match act {
        Act::Public => settings.is_public = !settings.is_public,
        Act::Sequential => settings.sequential = !settings.sequential,
        Act::Hour => turn(&mut settings.hour, &Hour::ALL, up),
        Act::Weather => turn(&mut settings.weather, &Weather::ALL, up),
        Act::Allow(kind, i) => settings.pool.toggle(kind, i),
        Act::Try(experiment) => settings.experiments.toggle(experiment),
        Act::Rate(what) => settings.rates.set(what, next_rate(settings.rates.of(what), up)),
        Act::Veteran => settings.veteran = !settings.veteran,
        Act::Movement => settings.smooth = !settings.smooth,
        Act::Look => settings.scene = !settings.scene,
        Act::Hdr => settings.hdr = !settings.hdr,
        Act::Quality => settings.quality = if settings.quality == Quality::High { Quality::Low } else { Quality::High },
        Act::Overscan if up => settings.overscan = (settings.overscan + 1).min(100),
        Act::Overscan => settings.overscan = settings.overscan.saturating_sub(1),
        Act::CoopLevels => {
            let step = if up { 1 } else { CoopLevels::ALL.len() - 1 };
            settings.coop_levels = CoopLevels::ALL[(settings.coop_levels as usize + step) % CoopLevels::ALL.len()];
        }
        Act::ShowScores => settings.show_scores = !settings.show_scores,
        Act::ShowItems => settings.show_items = !settings.show_items,
        Act::ShowPickups => settings.show_pickups = !settings.show_pickups,
        Act::Outlines => settings.show_outlines = !settings.show_outlines,
        Act::Display => {
            let step = if up { 1 } else { Display::ALL.len() - 1 };
            settings.display = Display::ALL[(settings.display as usize + step) % Display::ALL.len()];
        }
        Act::Width => settings.width = side(settings.width + if up { 2 } else { -2 }),
        Act::Height => settings.height = side(settings.height + if up { 2 } else { -2 }),
        _ => return,
    }
    settings.save();
}

/// Starts a round, or shows who is missing.
fn begin(menu: &mut Menu, round: &mut Round, settings: &mut Settings, input: &mut Input, dice: &mut Dice, online: &mut Online) {
    if let Some(host) = online.host() {
        let players = online::arrange(host, input);
        if players < 2 {
            // Everybody else has left.
            host.end();
            round.leave();
            menu.open(Screen::Lobby);
            return;
        }
        let mut plan = round.plan(settings, players, dice);
        let slots: Vec<usize> = (0..MAX_PLAYERS).filter(|i| host.seats()[*i].owner != boomboom_net::NOBODY).collect();
        plan.config.bots = bots(&slots, &input.sources);
        round.begin(plan, host.start(plan.config, plan.seed, plan.conditions.bytes()), *host.names(), people(&input.sources));
    } else if input.seated() < 2 {
        menu.open_players(input);
        menu.is_on_the_way = true;
        return;
    } else {
        input.sources = input.seats;
        round.start(settings, &input.sources, input.names(), dice);
    }
    if settings.sequential {
        settings.advance_sequence();
        settings.save();
    }
    menu.open(Screen::Playing);
}

/// Remembers what was chosen, unless there was no choice.
fn choose(settings: &mut Settings, choice: usize) {
    if !settings.sequential {
        settings.level = levels::level(choice);
        settings.save();
    }
}

/// Goes to the choice of levels, if there is anybody to play with.
fn prepare(menu: &mut Menu, settings: &Settings, input: &mut Input) {
    if menu.party.is_host {
        if menu.party.players() > 1 {
            menu.open_levels(settings);
        }
    } else if input.seated() < 2 {
        menu.open_players(input);
        menu.is_on_the_way = true;
    } else {
        menu.open_levels(settings);
    }
}

/// The slot of whoever has the menus, as everybody in the round knows it.
fn chooser(menu: &Menu, input: &Input) -> Option<usize> {
    let slot = input.control.holder()?.slot(&input.seats)?;
    if menu.party.is_guest { menu.party.own[slot] } else { Some(slot) }
}

/// After a round, the winner may choose first.
fn after_round(menu: &mut Menu, round: &mut Round, settings: &mut Settings, session: &mut Scores, input: &mut Input, now: f32) {
    round.settle(settings, session, menu.party.is_online());
    menu.open_levels(settings);
    if menu.levels.given == round.number {
        return; // only the first time
    }
    menu.levels.given = round.number;
    menu.levels.reserved = 0.0;
    input.control.forget();
    let Some(winner) = round.winner() else { return };
    let seat = if menu.party.is_guest { menu.party.own.iter().position(|s| *s == Some(winner)) } else { Some(winner) };
    match seat.and_then(|s| input.sources[s]) {
        Some(source) if source.is_person() => input.control.give(Hand::Source(source), now),
        // A bot leaves that to whoever is first.
        Some(_) => {}
        None if menu.party.is_host => menu.levels.reserved = now + crate::players::PATIENCE,
        None => {}
    }
}

/// With other computers, the host says who chooses the next round, and everybody sees what.
fn referee(menu: &mut Menu, round: &Round, input: &mut Input, online: &mut Online, now: f32) {
    let is_between = menu.is_choosing() && round.rules.is_some();
    let hold = (menu.levels.hold.map_or(0.0, |h| h.seconds / levels::HOLD).min(1.0) * 255.0) as u8;
    let own = |menu: &Menu, input: &Input| {
        let slot = match (input.control.holder(), chooser(menu, input)) {
            (None, _) => None,
            (_, Some(slot)) => Some(slot as u8),
            (_, None) => menu.party.is_host.then_some(Pick::HOST),
        }?;
        Some(Pick { slot, choice: menu.selected.min(CHOICES - 1) as u8, hold })
    };
    let before = menu.levels.other;
    if let Some(host) = online.host() {
        if !is_between {
            host.set_pick(None);
            return;
        }
        let goes_on = host.picks().find(|p| before.is_some_and(|b| b.slot == p.slot));
        menu.levels.other = if goes_on.is_some() {
            menu.levels.reserved = 0.0;
            goes_on
        } else if now < menu.levels.reserved {
            before.or(round.winner().map(|w| Pick { slot: w as u8, choice: menu.selected as u8, hold: 0 }))
        } else if input.control.holder().is_some() {
            None
        } else {
            host.picks().next()
        };
        host.set_pick(menu.levels.other.or_else(|| own(menu, input)));
    } else if let Some(guest) = online.guest() {
        if !is_between {
            guest.set_pick(None);
            return;
        }
        let is_ours = |p: &Pick| menu.party.own.contains(&Some(p.slot as usize));
        menu.levels.other = guest.pick().filter(|p| !is_ours(p));
        let pick = own(menu, input).filter(|_| menu.levels.other.is_none());
        guest.set_pick(pick);
    }
    if let Some(other) = menu.levels.other {
        input.control.forget();
        menu.levels.hold = None;
        menu.selected = (other.choice as usize).min(CHOICES - 1);
    }
}

/// When levels are played one after the other, there is only one to start. The host says which.
fn keep_to_sequence(menu: &mut Menu, settings: &Settings, online: &mut Online) {
    menu.levels.only = match online.guest() {
        Some(guest) => guest.only_choice().map(usize::from).filter(|c| *c < CHOICES),
        None => settings.sequential.then(|| levels::choice(Some(settings.next_in_sequence()))),
    };
    if let Some(host) = online.host() {
        host.set_only_choice(menu.levels.only.map(|c| c as u8));
    }
    if menu.is_choosing() && menu.levels.is_disabled(menu.selected) {
        menu.selected = menu.levels.only.unwrap_or(0);
        menu.levels.hold = None;
    }
}

/// Holding a button on a level starts it. True once it has been held for long enough.
fn hold_on(menu: &mut Menu, input: &mut Input, now: f32, seconds: f32) -> bool {
    let Some(mut hold) = menu.levels.hold else { return false };
    let holder = input.control.holder().map(|h| h.owner(&input.seats));
    let is_down = |r: &Reach| Some(r.hand.owner(&input.seats)) == holder && if hold.is_item { r.item } else { r.bomb };
    if hold.on == menu.selected && input.reaches.iter().any(is_down) {
        hold.seconds += seconds;
        menu.levels.hold = Some(hold);
        return hold.seconds >= levels::HOLD;
    }
    menu.levels.hold = None;
    if hold.is_item && hold.seconds < levels::TAP {
        input.control.release();
    } else {
        menu.levels.tapped = Some(now);
    }
    false
}

/// Lets the mouse choose lines.
pub fn point(
    mut menu: ResMut<Menu>,
    mut input: ResMut<Input>,
    canvas: Res<Canvas>,
    settings: Res<Settings>,
    buttons: Res<ButtonInput<MouseButton>>,
    wheel: Res<AccumulatedMouseScroll>,
    window: Single<(&Window, &mut CursorOptions)>,
    time: Res<Time<Real>>,
    mut last: Local<Option<Vec2>>,
) {
    let (window, mut cursor) = window.into_inner();
    let visible = !menu.is_playing();
    if cursor.visible != visible {
        cursor.visible = visible;
    }
    let now = window.physical_cursor_position();
    // Appearing is not moving.
    let moved = last.is_some() && now != *last;
    *last = now;
    let Some(now) = now.filter(|_| !menu.is_playing()) else { return };
    let at = canvas.point_at(now, window.physical_size().as_vec2());
    if menu.screen == Screen::Players {
        menu.roster.point(at - canvas.corner(), &input, &settings);
        if buttons.just_pressed(MouseButton::Left) {
            input.presses.push((Hand::Desk, Press::Click));
        }
        return;
    }
    if moved || buttons.pressed(MouseButton::Left) {
        let input = &mut *input;
        input.control.keep(Hand::Desk, &input.seats, time.elapsed_secs());
        if buttons.pressed(MouseButton::Left) {
            input.reaches.push(Reach { hand: Hand::Desk, push: Vec2::ZERO, bomb: true, item: false });
        }
    }
    let Some(line) = menu.lines.iter().position(|l| l.contains(at)) else { return };
    menu.part = part_at(at.x - menu.lines[line].min.x);
    if menu.is_choosing() && menu.levels.is_disabled(line) {
        return;
    }
    let (left, right) = (buttons.just_pressed(MouseButton::Left), buttons.just_pressed(MouseButton::Right));
    let scrolled = wheel.delta.y != 0.0;
    // A mouse that lies still must not get in the way of the keyboard.
    if (moved || left || right || scrolled) && menu.selected != line {
        // Only if nobody else is at it.
        let input = &mut *input;
        if (menu.is_choosing() && menu.levels.other.is_some()) || input.control.ask(Hand::Desk, &input.seats, time.elapsed_secs()) == Verdict::No {
            return;
        }
        finish_typing(&mut menu, None);
        menu.selected = line;
    }
    let mut press = |press| input.presses.push((Hand::Desk, press));
    if left {
        press(Press::Click);
    }
    if right {
        press(Press::RightClick);
    }
    if scrolled {
        press(Press::Wheel(wheel.delta.y > 0.0));
    }
}

/// Takes over the number typed so far, if any. Without settings it is dropped.
fn finish_typing(menu: &mut Menu, settings: Option<&mut Settings>) -> bool {
    let typed = std::mem::take(&mut menu.typed);
    if std::mem::take(&mut menu.is_writing) {
        if let Some(settings) = settings {
            // Nothing means the usual one.
            settings.server = typed;
            settings.save();
        }
        return true;
    }
    if menu.chosen() == Some(Act::Number) {
        if settings.is_some() && !typed.is_empty() {
            menu.number = typed;
        }
        // Enter also joins.
        return false;
    }
    if menu.chosen() == Some(Act::Address) {
        if let Some(settings) = settings.filter(|_| !typed.is_empty()) {
            settings.address = typed;
            settings.save();
        }
        // Enter also joins.
        return false;
    }
    let (Ok(number), Some(settings)) = (typed.parse(), settings) else { return false };
    match menu.chosen() {
        Some(Act::Width) => settings.width = side(number),
        Some(Act::Height) => settings.height = side(number),
        Some(Act::Rate(what)) => settings.rates.set(what, number as u16),
        _ => return false,
    }
    settings.save();
    true
}

#[allow(clippy::too_many_arguments)]
pub fn control(
    mut menu: ResMut<Menu>,
    mut round: ResMut<Round>,
    mut settings: ResMut<Settings>,
    mut session: ResMut<Scores>,
    mut dice: ResMut<Dice>,
    mut input: ResMut<Input>,
    mut online: ResMut<Online>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (now, seconds) = (time.elapsed_secs(), time.delta_secs());
    let menu = &mut *menu;
    let input = &mut *input;
    if round.rules.is_some() && menu.is_choosing() && !round.is_over() {
        menu.open(Screen::Playing); // the host has begun the next one
    }
    if menu.is_playing() && round.is_decided() {
        after_round(menu, &mut round, &mut settings, &mut session, input, now);
    }
    referee(menu, &round, input, &mut online, now);
    keep_to_sequence(menu, &settings, &mut online);
    if menu.is_choosing()
        && round.rules.is_some()
        && let Some(choice) = online.host().and_then(|h| h.wanted_next())
    {
        choose(&mut settings, choice as usize);
        begin(menu, &mut round, &mut settings, input, &mut dice, &mut online);
    }
    if menu.screen == Screen::Players {
        menu.roster.update(input, now, seconds);
    }
    if menu.is_choosing() && hold_on(menu, input, now, seconds) {
        let choice = menu.selected;
        choose(&mut settings, choice);
        menu.levels.hold = None;
        if let Some(guest) = online.guest() {
            guest.ask_for_next(choice as u8);
            menu.levels.is_asked = true;
        } else {
            begin(menu, &mut round, &mut settings, input, &mut dice, &mut online);
        }
    }
    for (hand, press) in std::mem::take(&mut input.presses) {
        if menu.is_playing() {
            if round.rules.is_some() && press == Press::Menu {
                menu.open(Screen::Pause);
                input.control.forget();
                input.control.give(hand, now);
            }
            continue;
        }

        // Presses made for a menu must not also drop a bomb when it closes.
        input.players = default();
        if let Some(naming) = menu.roster.naming.as_mut().filter(|_| menu.screen == Screen::Players) {
            let source = naming.source;
            match naming.press(input, &settings, hand, press, now) {
                None => continue,
                Some(Answer::Cancel) => {}
                Some(Answer::Name(name)) => names::give(input, &mut settings, source, name),
            }
            menu.roster.naming = None;
            continue;
        }
        if menu.screen == Screen::Players {
            let is_done = menu.roster.press(input, &settings, &menu.party, hand, press, now);
            if let Some(slot) = menu.roster.removed.take() {
                online.remove(slot);
            }
            if std::mem::take(&mut menu.roster.is_swapped) {
                names::swap_owner(input, &mut settings);
            }
            if is_done {
                menu.back();
                input.control.forget();
                if std::mem::take(&mut menu.is_on_the_way) && (round.rules.is_some() || input.seated() > 1) {
                    menu.open_levels(&settings);
                }
            }
            continue;
        }
        if menu.is_choosing() && press != Press::Menu {
            // Somebody else's turn, or it has been decided. And who only watches has no say.
            let watches = menu.party.is_guest && hand.slot(&input.seats).and_then(|s| menu.party.own[s]).is_none();
            if menu.levels.other.is_some() || menu.levels.is_asked || watches {
                continue;
            }
        }
        let is_choice = matches!(press, Press::Bomb | Press::Enter | Press::Click | Press::RightClick);
        match input.control.ask(hand, &input.seats, now) {
            Verdict::No => continue,
            // Levels have to be held anyway.
            Verdict::Careful if is_choice && !menu.is_choosing() => continue,
            _ => {}
        }
        if press == Press::Join {
            continue;
        }
        let acts = menu.acts();
        let chosen = acts[menu.selected.min(acts.len() - 1)];
        match press {
            Press::Digit(d) if chosen.is_number() => {
                if menu.typed.len() < if matches!(chosen, Act::Rate(_)) { 4 } else { 2 } {
                    menu.typed.push((b'0' + d) as char);
                }
                continue;
            }
            Press::Digit(d) if matches!(chosen, Act::Address | Act::Number) || menu.is_writing => {
                type_address(menu, (b'0' + d) as char);
                continue;
            }
            Press::Mark(c) => {
                if chosen == Act::Address && matches!(c, '.' | ':') || menu.is_writing {
                    type_address(menu, c);
                }
                continue;
            }
            // Leaves it as it was.
            Press::Menu if menu.is_writing => {
                menu.is_writing = false;
                menu.typed.clear();
                continue;
            }
            Press::Erase => {
                if chosen == Act::Number && menu.typed.is_empty() {
                    menu.typed = menu.number.clone();
                }
                if chosen == Act::Address && menu.typed.is_empty() {
                    menu.typed = settings.address.clone();
                }
                menu.typed.pop();
                continue;
            }
            _ => {}
        }
        // Any other press ends typing, and choosing the line does no more than that.
        let typed = finish_typing(menu, Some(&mut settings));
        if typed && is_choice {
            continue;
        }

        let mut change = |up: bool| adjust(&mut settings, chosen, up);
        match press {
            Press::Bomb | Press::Enter | Press::Click | Press::Item if matches!(chosen, Act::Pick(_)) => {
                menu.levels.hold = Some(Hold { on: menu.selected, is_item: press == Press::Item, seconds: 0.0 });
            }
            Press::Click if matches!(chosen, Act::Rate(_)) && menu.part != Some(Part::Reset) => match menu.part {
                Some(part) => change(part == Part::More),
                None => {}
            },
            Press::Bomb | Press::Enter | Press::Click if matches!(chosen, Act::Rate(_)) => {
                if let Act::Rate(what) = chosen {
                    settings.rates.set(what, what.usual_rate());
                    settings.save();
                }
            }
            Press::Item => input.control.release(),
            Press::Move(dir) if menu.is_choosing() => {
                menu.levels.tapped = None;
                menu.selected = levels::step(menu.selected, dir, acts.len() - CHOICES, menu.levels.only, settings.coop_levels);
            }
            Press::Move(Dir::Down) => menu.selected = (menu.selected + 1) % acts.len(),
            Press::Move(Dir::Up) => menu.selected = (menu.selected + acts.len() - 1) % acts.len(),
            Press::Move(dir) if menu.screen == Screen::ItemGuide => menu.selected = aside(menu.selected, dir == Dir::Right),
            Press::Move(dir) if menu.screen == Screen::Random => menu.selected = beside(menu.selected, dir == Dir::Right),
            Press::Move(_) | Press::Wheel(_) if menu.screen == Screen::Replays => {
                let pages = menu.library.pages();
                let is_next = matches!(press, Press::Move(Dir::Right) | Press::Wheel(false));
                menu.page = (menu.page + if is_next { 1 } else { pages - 1 }) % pages;
                menu.library.turn_to(menu.page);
                menu.selected = menu.selected.min(menu.acts().len() - 1);
            }
            Press::Move(dir) => change(dir == Dir::Right),
            Press::Wheel(up) => change(up),
            Press::Digit(_) | Press::Erase | Press::Mark(_) | Press::Text(_) | Press::Join => {}
            // Between rounds the menu is the one of the round.
            Press::Menu if menu.is_choosing() && round.rules.is_some() => menu.open(Screen::Pause),
            // The start button starts.
            Press::Menu if menu.screen == menu.home() => {
                if hand != Hand::Desk && !menu.party.is_guest {
                    prepare(menu, &settings, input);
                }
            }
            Press::Menu => menu.back(),
            Press::RightClick if chosen.is_option() => change(false),
            Press::Bomb | Press::Enter | Press::Click if chosen.is_option() => change(true),
            Press::Bomb | Press::Enter | Press::Click | Press::RightClick if matches!(chosen, Act::Allow(..)) => change(true),
            Press::RightClick => {}
            Press::Bomb | Press::Enter | Press::Click => match chosen {
                Act::Play => prepare(menu, &settings, input),
                Act::Host => {
                    if online.open(&mut menu.party, &mut session) {
                        input.seat_somebody();
                        menu.open(Screen::Lobby);
                    }
                }
                Act::Join(_) | Act::Address => {
                    let address = match chosen {
                        Act::Join(i) => menu.party.games.get(i).map(|g| g.address),
                        _ => parse_address(&settings.address),
                    };
                    let Some(address) = address else {
                        menu.party.trouble = Some("An address looks like 192.168.1.5".into());
                        continue;
                    };
                    input.seat_somebody();
                    if online.join(address, input.people(), &mut menu.party, &mut session) {
                        menu.open(Screen::Lobby);
                    }
                }
                Act::HostOnline => {
                    menu.party.trouble = None;
                    // Without a server its note says what to do.
                    if online.open_online(&mut menu.party, &mut session) {
                        input.seat_somebody();
                        menu.open(Screen::Lobby);
                    }
                }
                Act::JoinOnline(_) | Act::Number => {
                    let id = match chosen {
                        Act::JoinOnline(id) => Some(id),
                        _ => menu.number.parse().ok().filter(|n| (100_000..1_000_000).contains(n)),
                    };
                    let Some(id) = id else {
                        menu.party.trouble = Some("The number of a game has six digits.".into());
                        continue;
                    };
                    input.seat_somebody();
                    menu.party.trouble = None;
                    if online.join_online(id, input.people(), &mut menu.party, &mut session) {
                        menu.open(Screen::Lobby);
                    }
                }
                Act::Server => {
                    menu.party.trouble = None;
                    menu.is_writing = true;
                    menu.typed = settings.relay().into();
                }
                Act::Leave => {
                    online.leave(&mut menu.party, &mut session);
                    menu.open(Screen::Main);
                }
                Act::Open(Screen::Players) => menu.open_players(input),
                Act::Open(screen) => {
                    menu.party.trouble = None;
                    menu.has_more_scores = standings(&settings, &session).len() > STANDINGS;
                    if screen == Screen::Replays {
                        menu.page = 0;
                        menu.library.open();
                        menu.library.turn_to(0);
                    }
                    menu.open(screen);
                }
                Act::Back if menu.is_choosing() && round.rules.is_some() => menu.open(Screen::Pause),
                Act::Back | Act::Resume => menu.back(),
                Act::Exit => {
                    exit.write(AppExit::Success);
                }
                Act::EndGame if online.guest().is_some() => {
                    online.leave(&mut menu.party, &mut session);
                    round.leave();
                    menu.open(Screen::Main);
                }
                Act::EndGame => {
                    round.settle(&mut settings, &mut session, menu.party.is_online());
                    round.leave();
                    if let Some(host) = online.host() {
                        host.end();
                    }
                    let home = menu.home();
                    menu.open(home);
                }
                Act::MoreGames => {
                    let pages = menu.party.listed.len().div_ceil(LISTED).max(1);
                    menu.page = (menu.page + 1) % pages;
                    // Stays on this line, which may be further up now among those that can be chosen.
                    menu.selected = menu.acts().iter().position(|a| *a == Act::MoreGames).unwrap_or(0);
                }
                Act::MoreRates => {
                    menu.page = (menu.page + 1) % rate_pages();
                    menu.selected = menu.acts().iter().position(|a| *a == Act::MoreRates).unwrap_or(0);
                }
                Act::ResetRates => {
                    settings.rates = default();
                    settings.save();
                }
                Act::Watch(i) => menu.library.choose(i),
                Act::MoreReplays => {
                    menu.page = (menu.page + 1) % menu.library.pages();
                    menu.library.turn_to(menu.page);
                    menu.selected = menu.acts().iter().position(|a| *a == Act::MoreReplays).unwrap_or(0);
                }
                Act::MoreScores => {
                    let pages = standings(&settings, &session).len().div_ceil(STANDINGS);
                    menu.page = (menu.page + 1) % pages.max(1);
                }
                Act::Preset(i) => {
                    (settings.width, settings.height) = (GRIDS[i].1, GRIDS[i].2);
                    settings.save();
                }
                Act::Visit(address) => visit(address),
                _ => {}
            },
        }
    }
}

// --- Coloured lights that wander over the menus --------------------------------------------------

const LIGHT_SIZE: f32 = 512.0;

struct Light {
    from: Vec2,
    to: Vec2,
    /// Milliseconds.
    since: f32,
    length: f32,
    hue: f32,
}

impl Light {
    fn place(dice: &mut Dice, area: Vec2) -> Vec2 {
        let mut anywhere = |span: f32| dice.unit() * (span + LIGHT_SIZE) - LIGHT_SIZE;
        Vec2::new(anywhere(area.x), anywhere(area.y))
    }
    fn new(from: Vec2, hue: f32, dice: &mut Dice, area: Vec2) -> Self {
        let to = Self::place(dice, area);
        Light { from, to, since: 0.0, length: (from.distance(to) * 2.0).max(20.0), hue }
    }
    /// Slow at both ends.
    fn position(&self) -> Vec2 {
        let t = (self.since / self.length).min(1.0);
        let eased = if t < 0.5 { 2.0 * t * t } else { 1.0 - 2.0 * (1.0 - t) * (1.0 - t) };
        self.from.lerp(self.to, eased)
    }
}

#[derive(Resource, Default)]
pub struct Lights(Vec<Light>);

#[cfg(feature = "capture")]
impl Lights {
    pub fn hide(&mut self) {
        self.0.clear();
    }
}

pub fn move_lights(mut lights: ResMut<Lights>, mut dice: ResMut<Dice>, canvas: Res<Canvas>, time: Res<Time>) {
    while lights.0.len() < 5 {
        let light = Light::new(Light::place(&mut dice, canvas.size), dice.unit(), &mut dice, canvas.size);
        lights.0.push(light);
    }
    for light in &mut lights.0 {
        light.since += time.delta_secs() * 1000.0;
        light.hue = (light.hue + time.delta_secs() / 8.0).fract();
        if light.since > light.length {
            *light = Light::new(light.to, light.hue, &mut dice, canvas.size);
        }
    }
}

fn draw_lights(canvas: &mut Canvas, lights: &Lights) {
    for light in &lights.0 {
        let at = light.position();
        canvas.whole(Picture::Light, at.x, at.y, LIGHT_SIZE, LIGHT_SIZE, rainbow(light.hue));
    }
}

// --- Drawing -------------------------------------------------------------------------------------

/// The height of a line.
const LINE: f32 = 58.0;
/// Room between a panel and its lines.
const PAD: f32 = 16.0;
/// Of the letters.
const TEXT: f32 = 0.5;
const SMALL: f32 = 0.42;

const PALE: Rgba = [0.78, 0.79, 0.87, 1.0];
const DIM: Rgba = [0.55, 0.57, 0.7, 1.0];
/// A number that is not as usual.
const CHANGED: Rgba = [1.0, 0.78, 0.3, 1.0];

/// The help is always here, within the 1920 x 1080 in the middle. That goes for everything below.
const HELP: Rect = Rect { min: Vec2::new(340.0, 40.0), max: Vec2::new(1580.0, 188.0) };
/// Everybody in the lobby.
const PEOPLE: Rect = Rect { min: Vec2::new(40.0, 690.0), max: Vec2::new(1880.0, 930.0) };

/// The room for the list of a screen, and where the values begin, from 0 to 1.
fn room(screen: Screen) -> (Rect, f32) {
    match screen {
        Screen::Main => (Rect::new(1210.0, 228.0, 1820.0, 1040.0), 0.6),
        Screen::ItemGuide => (Rect::new(60.0, 210.0, 1860.0, 940.0), 1.0),
        Screen::Random => (Rect::new(60.0, 228.0, 1860.0, 940.0), 0.76),
        Screen::Rates => (Rect::new(60.0, 210.0, 1860.0, 940.0), 0.5),
        Screen::Lobby => (Rect::new(440.0, 228.0, 1480.0, 650.0), 0.5),
        Screen::Pause => (Rect::new(560.0, 228.0, 1360.0, 840.0), 0.5),
        Screen::Network | Screen::Online => (Rect::new(340.0, 210.0, 1580.0, 940.0), 0.4),
        Screen::Credits => (Rect::new(340.0, 210.0, 1580.0, 940.0), 0.5),
        Screen::Replays => (Rect::new(60.0, 210.0, 1860.0, 940.0), 0.37),
        _ => (Rect::new(400.0, 210.0, 1520.0, 940.0), 0.6),
    }
}

/// The panel of the list, and the place of every row in it.
fn lay_out(screen: Screen, rows: &[Row]) -> (Rect, Vec<Rect>) {
    let room = room(screen).0;
    let lines = match screen {
        Screen::ItemGuide => GUIDE_LINES,
        Screen::Random => POOL_LINES,
        Screen::Rates => RATE_LINES,
        _ => rows.len(),
    };
    let columns = rows.len().div_ceil(lines.max(1)).max(1);
    // The longest lists need all the room there is.
    let line = match screen {
        Screen::ItemGuide => 43.0,
        Screen::Random => 56.0,
        Screen::Options => 55.0,
        _ => LINE,
    };
    let height = |row: &Row| if matches!(row, Row::Gap) { line / 2.0 } else { line };
    let total = if columns > 1 { lines as f32 * line } else { rows.iter().map(height).sum() };
    let panel = Rect::from_center_size(room.center(), Vec2::new(room.width(), total + 2.0 * PAD));
    let width = (panel.width() - 2.0 * PAD) / columns as f32;
    let mut top = panel.max.y - PAD;
    let places = rows.iter().enumerate().map(|(i, row)| {
        if i % lines == 0 {
            top = panel.max.y - PAD;
        }
        let left = panel.min.x + PAD + width * (i / lines) as f32;
        let place = Rect::new(left, top - height(row), left + width, top);
        top = place.min.y;
        place
    });
    (panel, places.collect())
}

/// Something dark to read on, with a line around it.
fn panel(canvas: &mut Canvas, area: Rect) {
    const EDGE: f32 = 3.0;
    let (at, size, edge) = (area.min, area.size(), [0.35, 0.36, 0.5, 1.0]);
    canvas.fill(at.x, at.y, size.x, size.y, [0.04, 0.04, 0.1, 0.84]);
    canvas.fill(at.x, at.y, size.x, EDGE, edge);
    canvas.fill(at.x, area.max.y - EDGE, size.x, EDGE, edge);
    canvas.fill(at.x, at.y, EDGE, size.y, edge);
    canvas.fill(area.max.x - EDGE, at.y, EDGE, size.y, edge);
}

/// Up to three lines in the panel at the bottom.
fn draw_help(canvas: &mut Canvas, font: &Font, text: &str) {
    if text.is_empty() {
        return;
    }
    let area = shifted(HELP, canvas.corner());
    panel(canvas, area);
    let text = font.wrap(text, (area.width() - 60.0) / SMALL);
    let top = area.center().y + (font.cap * SMALL + 42.0 * (text.lines().count() - 1) as f32) / 2.0;
    for (i, line) in text.lines().enumerate() {
        let x = area.center().x - font.width(line) * SMALL / 2.0;
        font.draw_scaled(canvas, line, x, top - 42.0 * i as f32, SMALL, WHITE);
    }
}

fn shifted(area: Rect, by: Vec2) -> Rect {
    Rect { min: area.min + by, max: area.max + by }
}

/// The list of a screen, with its title and help. Returns where the lines are that can be chosen.
fn draw_list(canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, menu: &Menu, rows: &[Row], settings: &Settings) -> Vec<Rect> {
    let corner = canvas.corner();
    let font = &fonts.plain;
    let (list, places) = lay_out(menu.screen, rows);
    let title = menu.title();
    let scale = fonts.fancy.fit(&title, 1840.0, 1.0);
    // Below the health meters.
    let top = if menu.is_paused() { 930.0 } else { 1034.0 };
    fonts.fancy.draw_scaled(canvas, &title, corner.x + 960.0 - fonts.fancy.width(&title) * scale / 2.0, corner.y + top, scale, WHITE);
    panel(canvas, shifted(list, corner));

    let split = room(menu.screen).1;
    let mut lines = vec![];
    for (row, place) in rows.iter().zip(places) {
        let place = shifted(place, corner);
        let middle = place.center().y;
        let (left, right) = (place.min.x + 24.0, place.max.x - 20.0);
        let values = place.min.x + place.width() * split;
        // Shrinks what is too long, so that it stays in its column.
        let write = |canvas: &mut Canvas, text: &str, x: f32, width: f32, along: f32, scale: f32, colour: Rgba| {
            let scale = font.fit(text, width, scale);
            let x = x + (width - font.width(text) * scale) * along;
            font.draw_scaled(canvas, text, x, middle + font.cap * scale / 2.0, scale, colour);
        };
        match row {
            Row::Gap => {}
            Row::Free(text) => write(canvas, text, left, right - left, 0.0, TEXT, DIM),
            Row::Heading(text) => write(canvas, text, left, right - left, 0.0, SMALL, DIM),
            Row::Cells(cells) => {
                let width = (right - left) * 0.21;
                write(canvas, &cells[0], left, right - left - 3.0 * width, 0.0, TEXT, PALE);
                for (i, cell) in cells[1..].iter().enumerate() {
                    write(canvas, cell, right - width * (3 - i) as f32, width - 12.0, 0.5, TEXT, WHITE);
                }
            }
            Row::Captions => {
                for (text, (from, to)) in [("Rate", NUMBER), ("Of Blocks", SHARE), ("Default", USUAL)] {
                    write(canvas, text, place.min.x + from, to - from, 0.5, 0.36, DIM);
                }
            }
            Row::Line(label, value, act @ Act::Rate(what)) => {
                let is_selected = lines.len() == menu.selected;
                let is_usual = settings.rates.is_usual(*what);
                let is_off = what.experiment().is_some_and(|e| !settings.experiments.has(e));
                let colour = if is_selected { WHITE } else if is_off { DIM } else { PALE };
                if is_selected {
                    let [r, g, b, _] = rainbow(menu.hue);
                    canvas.fill(place.min.x, place.min.y, place.width(), place.height(), [r, g, b, 0.3]);
                    canvas.fill(place.min.x, place.min.y, 8.0, place.height(), [r, g, b, 1.0]);
                }
                let picture = match what {
                    Loot::Item(ItemKind::None) => None,
                    Loot::Item(kind) => Some(item_frame(*kind)),
                    Loot::Egg => Some(EGG_FRAME),
                };
                if let Some(frame) = picture {
                    canvas.draw(atlas.frame("Items", frame), left - 6.0, middle - 22.0, 44.0, 44.0, WHITE);
                }
                write(canvas, label, left + 48.0, NUMBER.0 - 24.0 - 48.0 - 14.0, 0.0, 0.44, colour);
                let x = place.min.x;
                let button = |canvas: &mut Canvas, (from, to): (f32, f32), fill: Rgba| canvas.fill(x + from, place.min.y + 6.0, to - from, LINE - 12.0, fill);
                button(canvas, NUMBER, [0.0, 0.0, 0.0, 0.6]);
                write(canvas, "\u{2039}", x + NUMBER.0 + 10.0, 20.0, 0.0, TEXT, colour);
                write(canvas, "\u{203a}", x + NUMBER.1 - 30.0, 20.0, 1.0, TEXT, colour);
                // What somebody has changed stands out.
                let changed = if is_usual { colour } else { CHANGED };
                write(canvas, value.as_deref().unwrap_or_default(), x + NUMBER.0 + 30.0, NUMBER.1 - NUMBER.0 - 60.0, 0.5, 0.46, changed);
                let share = if is_off { "off".into() } else { percent(share_of(&settings.rates, *what, settings)) };
                write(canvas, &share, x + SHARE.0, SHARE.1 - SHARE.0, 0.5, SMALL, colour);
                write(canvas, &what.usual_rate().to_string(), x + USUAL.0, USUAL.1 - USUAL.0, 0.5, SMALL, DIM);
                button(canvas, RESET, if is_usual { [0.2, 0.2, 0.3, 0.35] } else { [0.45, 0.32, 0.12, 0.9] });
                write(canvas, "Reset", x + RESET.0 + 8.0, RESET.1 - RESET.0 - 16.0, 0.5, SMALL, if is_usual { DIM } else { WHITE });
                debug_assert!(act.is_typed());
                lines.push(place);
            }
            Row::Line(label, value, act) => {
                let is_selected = lines.len() == menu.selected;
                let is_out = matches!(act, Act::Allow(..)) && value.as_deref() == Some("No");
                let colour = if is_selected { WHITE } else if is_out { DIM } else { PALE };
                if is_selected {
                    let [r, g, b, _] = rainbow(menu.hue);
                    canvas.fill(place.min.x, place.min.y, place.width(), place.height(), [r, g, b, 0.3]);
                    canvas.fill(place.min.x, place.min.y, 8.0, place.height(), [r, g, b, 1.0]);
                }
                let mut left = left;
                if let Act::About(kind) = act {
                    canvas.draw(atlas.frame("Items", item_frame(*kind)), left, middle - 24.0, 48.0, 48.0, WHITE);
                    left += 66.0;
                }
                let end = if value.is_some() { values - 16.0 } else { right };
                write(canvas, label, left, end - left, 0.0, TEXT, colour);
                if let Some(value) = value {
                    let is_field = act.is_typed() || *act == Act::Server;
                    if is_field {
                        canvas.fill(values - 14.0, place.min.y + 6.0, right - values + 28.0, LINE - 12.0, [0.0, 0.0, 0.0, 0.6]);
                    }
                    if act.is_option() && !is_field {
                        write(canvas, "\u{2039}", values, 20.0, 0.0, TEXT, if is_selected { WHITE } else { DIM });
                        write(canvas, "\u{203a}", right - 20.0, 20.0, 1.0, TEXT, if is_selected { WHITE } else { DIM });
                    }
                    let is_centred = act.is_option() || matches!(act, Act::Open(_) | Act::Allow(..));
                    write(canvas, value, values + 28.0 * is_centred as u8 as f32, right - values - 56.0 * is_centred as u8 as f32, 0.5 * is_centred as u8 as f32, TEXT, colour);
                }
                lines.push(place);
            }
        }
    }
    draw_help(canvas, font, &menu.help(settings));
    lines
}

fn draw_people(canvas: &mut Canvas, atlas: &Atlas, font: &Font, party: &Party) {
    let area = shifted(PEOPLE, canvas.corner());
    panel(canvas, area);
    let width = area.width() / MAX_PLAYERS as f32;
    for (slot, seat) in party.seats.iter().enumerate() {
        let centre = area.min.x + width * (slot as f32 + 0.5);
        let write = |canvas: &mut Canvas, text: &str, top: f32, scale: f32, colour: Rgba| {
            let scale = font.fit(text, width - 16.0, scale);
            font.draw_scaled(canvas, text, centre - font.width(text) * scale / 2.0, area.min.y + top, scale, colour);
        };
        let Some(seat) = seat else {
            write(canvas, "-", 82.0, TEXT, DIM);
            continue;
        };
        write(canvas, &call(slot, &party.names[slot]), 82.0, TEXT, WHITE);
        write(canvas, seat, 40.0, 0.4, DIM);
        draw_person(canvas, atlas, Look::posing(slot), Vec2::new(centre - 64.0, area.min.y + 100.0), Vec2::splat(128.0));
    }
}

/// Where one is, on the paused screen: the level, and its time and weather if they show.
fn draw_place(canvas: &mut Canvas, font: &Font, level: Level, conditions: Option<Conditions>) {
    let corner = canvas.corner();
    let mut centred = |text: &str, top: f32, scale: f32, colour: Rgba| {
        font.draw_scaled(canvas, text, corner.x + 960.0 - font.width(text) * scale / 2.0, corner.y + top, scale, colour);
    };
    centred(level.name(), 820.0, 0.72, WHITE);
    let Some(Conditions { hour, weather }) = conditions else { return };
    // "Level's Own" would say nothing here.
    let known = [(hour != Hour::Usual).then(|| hour.name()), (weather != Weather::Usual).then(|| weather.name())];
    centred(&known.into_iter().flatten().collect::<Vec<_>>().join(", "), 762.0, 0.5, PALE);
}

/// How much there is to be seen of the end of a round, this long after it.
fn appears(ms: i64) -> f32 {
    (ms as f32 / 350.0).min(1.0)
}

/// Between the end of a round and the next choice. Whoever is left can still lose, so one has to see
/// what goes on.
/// What is written over a round that has just ended, and for how long that has been there.
fn ending(round: &Round) -> Option<(&'static str, i64)> {
    // Nothing gets in the way of the boss as it falls.
    const FALLS_MS: i64 = 2200;
    let ms = round.over_for()?;
    if round.is_won() == Some(true) { (ms > FALLS_MS).then_some(("Victory!", ms - FALLS_MS)) } else { Some(("Game Over", ms)) }
}

fn draw_ending(canvas: &mut Canvas, font: &Font, (text, ms): (&str, i64)) {
    let part = appears(ms);
    let Vec2 { x: width, y: height } = canvas.size;
    let scale = font.fit(text, width * 0.86, 2.6);
    let (left, top) = ((width - font.width(text) * scale) / 2.0, height * 0.64 + font.cap * scale / 2.0);
    font.draw_scaled(canvas, text, left + 6.0, top - 6.0, scale, [0.0, 0.0, 0.0, 0.7 * part]);
    font.draw_scaled(canvas, text, left, top, scale, [0.92, 0.92, 0.95, 0.95 * part]);
}

/// A line of text on top of a round.
fn draw_note(canvas: &mut Canvas, font: &Font, text: &str, middle: f32) {
    let size = Vec2::new(font.width(text) * 0.6 + 80.0, 90.0);
    let area = Rect::from_center_size(Vec2::new(canvas.size.x / 2.0, middle), size);
    panel(canvas, area);
    font.draw_scaled(canvas, text, area.min.x + 40.0, middle + font.cap * 0.3, 0.6, WHITE);
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut canvas: ResMut<Canvas>,
    mut menu: ResMut<Menu>,
    round: Res<Round>,
    settings: Res<Settings>,
    session: Res<Scores>,
    input: Res<Input>,
    lights: Res<Lights>,
    atlas: Res<Atlas>,
    fonts: Res<Fonts>,
    time: Res<Time>,
    real: Res<Time<Real>>,
) {
    canvas.zoom_out = 1.0 + 0.005 * settings.overscan as f32;
    let delta = time.delta_secs().min(1.0 / 30.0);
    menu.hue = (menu.hue + delta / 2.0).fract();
    menu.logo_hue = (menu.logo_hue + delta).fract();

    let Vec2 { x: width, y: height } = canvas.size;
    let mark = marker(&menu, &input);
    if menu.is_choosing() && !(menu.party.is_waiting && menu.party.is_guest) {
        let menu = &mut *menu;
        let has_round = round.rules.is_some();
        if has_round {
            // See Menu::shade.
        } else {
            canvas.backdrop();
            draw_lights(&mut canvas, &lights);
            canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.5]);
        }
        let rest: Vec<String> = menu.rows(&settings, &session, &input).into_iter().skip(CHOICES).filter_map(|row| match row {
            Row::Line(t, Some(value), _) => Some(format!("{t}: {value}")),
            Row::Line(t, None, _) => Some(t),
            _ => None,
        }).collect();
        let show = Show {
            selected: menu.selected,
            rest: &rest,
            note: if menu.selected < CHOICES { String::new() } else { menu.help(&settings) },
            options: menu.chosen().and_then(|act| options(&settings, act)),
            who: mark.clone(),
            idle: rainbow(menu.hue),
            result: has_round.then(|| round.winner().map(|slot| (slot, round.name(slot)))),
            have_bots_won: has_round && round.have_bots_won(),
            is_won: round.is_won().filter(|_| has_round),
            level: round.rules.as_ref().map(|r| r.level),
            now: real.elapsed_secs(),
            top: if has_round { BAR } else { 0.0 },
        };
        menu.lines = levels::draw(&mut menu.levels, &mut canvas, &atlas, &fonts, &settings, show);
        if let (Some((slot, name)), Some(line)) = (mark, menu.lines.get(menu.selected)) {
            // On the picture, or on the button below.
            let at = if menu.selected < CHOICES { Vec2::new(line.min.x + 96.0, line.max.y - 60.0) } else { Vec2::new(line.center().x, line.min.y + 26.0) };
            draw_hand(&mut canvas, &fonts.plain, at, Points::Up, colour(slot), &name, 1.0);
        }
        return;
    }
    if menu.screen == Screen::Players {
        if round.rules.is_none() {
            canvas.backdrop();
            draw_lights(&mut canvas, &lights);
        }
        canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.6]);
        menu.roster.draw(&mut canvas, &atlas, &fonts, &input, &settings, &menu.party, real.elapsed_secs());
        return;
    }
    let rows = menu.rows(&settings, &session, &input);
    let point = |canvas: &mut Canvas, menu: &Menu| {
        if let (Some((slot, name)), Some(line)) = (&mark, menu.lines.get(menu.selected)) {
            // Between columns is only room for the hand itself.
            let name = if matches!(menu.screen, Screen::ItemGuide | Screen::Random | Screen::Rates) { "" } else { name };
            draw_hand(canvas, &fonts.plain, Vec2::new(line.min.x - 12.0, line.center().y), Points::Right, colour(*slot), name, 1.0);
        }
    };
    if let Some(rules) = &round.rules {
        if rules.level == Level::BoomBoom && !settings.scene {
            draw_lights(&mut canvas, &lights);
        }
        if menu.is_paused() {
            canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.65]);
            menu.lines = draw_list(&mut canvas, &atlas, &fonts, &menu, &rows, &settings);
            point(&mut canvas, &menu);
            draw_place(&mut canvas, &fonts.plain, rules.level, settings.scene.then_some(round.conditions.on(rules.level)));
        } else if let Some(end) = ending(&round).filter(|_| !menu.party.is_waiting) {
            draw_ending(&mut canvas, &fonts.fancy, end);
        } else if let Some(note) = menu.party.note(round.paused) {
            canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.45]);
            draw_note(&mut canvas, &fonts.plain, note, height / 2.0);
        } else if menu.party.is_watching {
            draw_note(&mut canvas, &fonts.plain, "You play from the next round on.", 70.0);
        }
        return;
    }

    canvas.backdrop();
    draw_lights(&mut canvas, &lights);
    if menu.screen == Screen::Main {
        // Swells and shrinks to the beat.
        let beat = (time.elapsed().as_millis() % 435) as f32 / 435.0;
        let size = 0.8 * (1.0 - (beat - 0.5).abs() * 0.1);
        let at = canvas.corner() + Vec2::new(530.0, 634.0) - Vec2::new(1265.0, 571.0) * size / 2.0;
        canvas.whole(Picture::Logo, at.x, at.y, 1265.0 * size, 571.0 * size, rainbow(menu.logo_hue));
    }
    if menu.screen == Screen::Lobby {
        draw_people(&mut canvas, &atlas, &fonts.plain, &menu.party);
    }
    menu.lines = draw_list(&mut canvas, &atlas, &fonts, &menu, &rows, &settings);
    point(&mut canvas, &menu);
}

/// Who has the menus: their slot if they have one, and what to call them.
fn marker(menu: &Menu, input: &Input) -> Option<(Option<usize>, String)> {
    let named = |slot: usize| (Some(slot), menu.name(slot, input));
    if let Some(other) = menu.levels.other.filter(|_| menu.is_choosing()) {
        return Some(if (other.slot as usize) < MAX_PLAYERS { named(other.slot as usize) } else { (None, "The host".into()) });
    }
    let holder = input.control.holder()?;
    Some(chooser(menu, input).map_or_else(|| (None, holder.owner(&input.seats).name()), named))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_has_something_to_choose() {
        for screen in [Screen::Main, Screen::Players, Screen::Options, Screen::Grid, Screen::Graphics, Screen::Random, Screen::Experiments, Screen::Rates, Screen::ItemGuide, Screen::Credits, Screen::Scores, Screen::Pause, Screen::Network, Screen::Lobby, Screen::Levels] {
            assert!(!Menu { screen, ..default() }.acts().is_empty(), "{screen:?}");
        }
    }

    #[test]
    fn long_lists_of_games_have_pages() {
        use boomboom_net::relay::{Listed, Status};
        let game = |id| Listed { id, name: [0, 0], status: Status::default() };
        let mut menu = Menu { screen: Screen::Online, ..default() };
        let line = |m: &Menu, act| m.acts().iter().position(|a| *a == act);
        for (count, pages) in [(0, 1), (3, 1), (4, 1), (5, 2), (8, 2), (11, 3)] {
            menu.party.listed = (0..count).map(game).collect();
            let mut seen = 0;
            for page in 0..pages {
                menu.page = page;
                seen += menu.acts().iter().filter(|a| matches!(a, Act::JoinOnline(_))).count();
                assert_eq!(line(&menu, Act::MoreGames).is_some(), pages > 1);
                for act in [Act::Number, Act::Server] {
                    menu.selected = line(&menu, act).unwrap();
                    assert!(menu.chosen_is(act), "{count} games, page {page}");
                }
            }
            assert_eq!(seen, count as usize);
        }
        // What is selected stays selected, unless it has gone.
        menu.page = 0;
        menu.selected = line(&menu, Act::JoinOnline(2)).unwrap();
        menu.keep_place(|p| _ = p.listed.remove(0));
        assert_eq!(menu.chosen(), Some(Act::JoinOnline(2)));
        menu.keep_place(|p| p.listed.retain(|g| g.id != 2));
        assert_eq!(menu.chosen(), Some(Act::HostOnline));
        // Pages can disappear.
        (menu.page, menu.selected) = (2, 0);
        menu.keep_place(|p| p.listed.truncate(5));
        assert_eq!(menu.page, 1);
    }

    #[test]
    fn the_guide_explains_every_item_once() {
        let shown: Vec<ItemKind> = GUIDE.into();
        for kind in &ItemKind::ALL[1..] {
            // These are not there to be used.
            let count = usize::from(!matches!(kind, ItemKind::PuzzlePiece | ItemKind::PowerCell));
            assert_eq!(shown.iter().filter(|k| *k == kind).count(), count, "{kind:?}");
        }
    }

    /// Every screen, in all states that change what is on it.
    fn states() -> Vec<(String, Menu)> {
        use boomboom_net::{Found, relay::{Listed, Status}};
        let mut all = vec![];
        for screen in [Screen::Main, Screen::Options, Screen::Grid, Screen::Graphics, Screen::Random, Screen::Experiments, Screen::Rates, Screen::ItemGuide, Screen::Credits, Screen::Scores, Screen::Pause, Screen::Network, Screen::Online, Screen::Lobby] {
            for (name, is_host, is_guest) in [("alone", false, false), ("host", true, false), ("guest", false, true)] {
                if screen == Screen::Lobby && name == "alone" {
                    continue;
                }
                for (count, page) in [(0, 0), (1, 0), (4, 0), (11, 0), (11, 2)] {
                    for (trouble, is_public) in [(None, true), (Some("An address looks like 192.168.1.5"), false)] {
                        let game = |i: usize| online::Game { address: ([192, 168, 100, 100 + i as u8], 65535).into(), found: Found { players: 8, playing: true, same_version: i > 0 }, seen: 0.0 };
                        let listed = |id| Listed { id, name: [3, 5], status: Status { players: 8, is_playing: true, has_room: true, ..default() } };
                        let party = Party {
                            is_host, is_guest, is_in: true, is_relayed: is_public,
                            address: "a-server-with-a-long-name.example.com:65535".into(),
                            number: Some("123 456".into()),
                            games: (0..count.min(LISTED)).map(game).collect(),
                            listed: (0..count as u32).map(listed).collect(),
                            server_note: "Games over the internet need a server.  Choose \"Server\",\ntype the address of one that you know, and press Enter.".into(),
                            trouble: trouble.map(String::from),
                            seats: std::array::from_fn(|i| (i % 3 > 0).then(|| "Computer 8, 1234 ms".into())),
                            ..default()
                        };
                        all.push((format!("{screen:?} {name} {count} {page} {trouble:?}"), Menu { screen, page, party, ..default() }));
                    }
                }
            }
        }
        all
    }

    /// Draws a screen and returns the lines, and all texts and pictures but the help.
    fn shown(menu: &Menu, settings: &Settings, fonts: &Fonts, atlas: &Atlas) -> (Vec<Rect>, Vec<(Picture, Rect)>) {
        let mut canvas = Canvas::default();
        let rows = menu.rows(settings, &Scores::default(), &Input::default());
        if menu.screen == Screen::Lobby {
            draw_people(&mut canvas, atlas, &fonts.plain, &menu.party);
        }
        let lines = draw_list(&mut canvas, atlas, fonts, menu, &rows, settings);
        let drawn = canvas.drawn();
        let whole = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        assert!(drawn.iter().all(|(_, r)| whole.contains(r.min) && whole.contains(r.max)), "off the screen");
        for (_, r) in drawn.iter().filter(|(p, r)| *p == Picture::Print && HELP.contains(r.center())) {
            assert!(HELP.contains(r.min) && HELP.contains(r.max), "too much help");
        }
        let rest = drawn.into_iter().filter(|(p, r)| *p != Picture::Plain && !HELP.contains(r.center()));
        (lines, rest.collect())
    }

    #[test]
    fn nothing_moves_when_it_is_pointed_at() {
        let (fonts, atlas) = (Fonts::new(), Atlas::parse(include_str!(crate::canvas::asset!("pictures/sprites.pack"))));
        for server in ["", "a-server-with-a-long-name.example.com:65535"] {
            let settings = Settings { server: server.into(), address: "192.168.100.100:65535".into(), ..default() };
            for (name, mut menu) in states() {
                let before = shown(&menu, &settings, &fonts, &atlas);
                assert_eq!(before.0.len(), menu.acts().len(), "{name}");
                let list = lay_out(menu.screen, &menu.rows(&settings, &Scores::default(), &Input::default())).0;
                assert!(list.min.y > HELP.max.y && room(menu.screen).0.contains(list.center()) && list.height() <= room(menu.screen).0.height(), "{name} has no room");
                for i in 0..menu.acts().len() {
                    menu.selected = i;
                    assert_eq!(shown(&menu, &settings, &fonts, &atlas), before, "{name}, line {i}");
                    // Typing may only change the text itself.
                    for typed in ["1", "255.255.255.255:65535"] {
                        if menu.is_typing() {
                            menu.typed = typed.into();
                            assert_eq!(shown(&menu, &settings, &fonts, &atlas).0, before.0, "{name}, typing in line {i}");
                            menu.typed.clear();
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_moves_when_an_option_changes_or_a_game_appears() {
        let (fonts, atlas) = (Fonts::new(), Atlas::parse(include_str!(crate::canvas::asset!("pictures/sprites.pack"))));
        // Changes are saved, so not `adjust`, but by hand.
        let other = Settings { veteran: true, smooth: false, scene: true, hdr: true, show_scores: false, show_items: false, show_pickups: false, is_public: false, overscan: 100, width: 99, height: 99, display: Display::Window, quality: Quality::Low, pool: crate::conditions::Pool::parse("level:forest time:midnight weather:storm"), experiments: boomboom_rules::Experiments::ALL, ..default() };
        for (name, menu) in states() {
            assert_eq!(shown(&menu, &default(), &fonts, &atlas).0, shown(&menu, &other, &fonts, &atlas).0, "{name}");
        }
        for screen in [Screen::Network, Screen::Online] {
            let place = |menu: &Menu, act| {
                let at = menu.acts().iter().position(|a| *a == act).unwrap();
                shown(menu, &default(), &fonts, &atlas).0[at]
            };
            let all: Vec<Menu> = states().into_iter().map(|s| s.1).filter(|m| m.screen == screen).collect();
            assert!(all.iter().all(|m| place(m, Act::Back) == place(&all[0], Act::Back)), "{screen:?}");
        }
    }

    #[test]
    fn left_and_right_lead_through_the_guide() {
        let last = GUIDE.len();
        for from in 0..=last {
            assert!(aside(from, true) <= last && aside(from, false) <= last);
        }
        assert_eq!((aside(0, true), aside(16, true), aside(32, true), aside(0, false)), (16, 32, 0, 32));
        assert_eq!((aside(31, true), aside(last, false), aside(last, true), aside(28, true)), (last, 31, 15, 44.min(last - 1)));
    }

    #[test]
    fn left_and_right_lead_through_what_random_may_pick() {
        // Ten levels, those for co-op, six times of day, eight kinds of weather and "Back".
        let (coop, hours) = (10, Kind::Level.count());
        let weather = hours + 6;
        let to = |from| (beside(from, true), beside(from, false));
        assert_eq!([0, coop, hours, weather].map(to), [(coop, weather), (hours, 0), (weather, coop), (0, hours)]);
        assert_eq!((to(9), to(weather + 8)), ((hours - 1, weather + 8), (8, hours + 5)));
    }

    // --- Playing through the menus ---

    use crate::{input, players::{Keys, Source}, round};
    use KeyCode::*;
    use bevy::input::{InputPlugin, gamepad::*};

    struct Player(App);

    impl Player {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, InputPlugin))
                .init_resource::<Settings>()
                .init_resource::<Scores>()
                .init_resource::<Input>()
                .init_resource::<Round>()
                .init_resource::<Menu>()
                .init_resource::<Online>()
                .insert_resource(Dice(boomboom_rules::Rng::new(7)))
                .init_resource::<Canvas>()
                .add_systems(Update, (input::read, names::keep, point, online::listen, control, round::play, online::tell).chain());
            app.world_mut().spawn((Window::default(), CursorOptions::default()));
            Player(app)
        }
        /// `read` looks at what was just pressed, so keys are set by hand between frames.
        fn press(&mut self, key: KeyCode) {
            self.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
            self.0.world_mut().run_system_cached(input::read).unwrap();
            self.0.world_mut().run_system_cached(control).unwrap();
            self.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset(key);
        }
        /// Holds a key for a while, in frames of a twentieth of a second.
        fn hold(&mut self, key: KeyCode, frames: usize) {
            let world = self.0.world_mut();
            world.resource_mut::<ButtonInput<KeyCode>>().press(key);
            for _ in 0..frames {
                self.wait(0.05);
                self.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
            }
            self.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset(key);
            self.wait(0.0);
        }
        /// Lets time pass for the menus.
        fn wait(&mut self, seconds: f32) {
            let world = self.0.world_mut();
            world.resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_secs_f32(seconds));
            world.run_system_cached(input::read).unwrap();
            world.run_system_cached(control).unwrap();
        }
        /// Two at one keyboard start a round.
        fn begin(&mut self) {
            self.press(KeyQ);
            self.press(Numpad7);
            self.open(Screen::Levels);
            self.hold(KeyQ, 20);
            assert_eq!((self.screen(), self.players()), (Screen::Playing, 2));
        }
        /// Plays on until the result is final.
        fn finish_round(&mut self) {
            let world = self.0.world_mut();
            for _ in 0..25 {
                world.resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_millis(100));
                world.run_system_cached(input::read).unwrap();
                world.run_system_cached(round::play).unwrap();
            }
            world.run_system_cached(control).unwrap();
        }
        fn input(&self) -> &Input {
            self.0.world().resource()
        }
        fn scores(&self) -> &Scores {
            self.0.world().resource()
        }
        fn plug_in(&mut self) -> Entity {
            let gamepad = self.0.world_mut().spawn_empty().id();
            let connection = GamepadConnection::Connected { name: "test".into(), vendor_id: None, product_id: None };
            self.send(GamepadConnectionEvent { gamepad, connection }.into());
            gamepad
        }
        fn send(&mut self, event: RawGamepadEvent) {
            if let RawGamepadEvent::Connection(c) = &event {
                self.0.world_mut().write_message(c.clone());
            }
            self.0.world_mut().write_message(event);
            self.0.update();
        }
        fn push(&mut self, gamepad: Entity, button: GamepadButton) {
            for value in [1.0, 0.0] {
                self.send(RawGamepadButtonChangedEvent { gamepad, button, value }.into());
            }
        }
        fn open(&mut self, screen: Screen) {
            self.0.world_mut().resource_mut::<Menu>().open(screen);
        }
        fn settings(&self) -> &Settings {
            self.0.world().resource()
        }
        /// Clicks the nth line that can be chosen.
        fn mouse(&mut self, line: usize, button: MouseButton) {
            let world = self.0.world_mut();
            let lines = world.resource::<Menu>().acts().len();
            // Stands in for drawing: lines of 100 x 10, the first at the top.
            let rect = |i: usize| Rect::new(0.0, 1070.0 - 10.0 * i as f32, 100.0, 1080.0 - 10.0 * i as f32);
            world.resource_mut::<Menu>().lines = (0..lines).map(rect).collect();
            let mut window = world.query::<&mut Window>().single_mut(world).unwrap();
            window.resolution.set_physical_resolution(960, 540);
            window.set_physical_cursor_position(Some(bevy::math::DVec2::new(20.0, line as f64 * 5.0 + 2.0)));
            world.resource_mut::<ButtonInput<MouseButton>>().press(button);
            world.run_system_cached(input::read).unwrap();
            world.run_system_cached(point).unwrap();
            world.run_system_cached(control).unwrap();
            world.resource_mut::<ButtonInput<MouseButton>>().reset(button);
        }
        fn menu(&self) -> &Menu {
            self.0.world().resource()
        }
        /// Presses a key during a round.
        fn act(&mut self, key: KeyCode) {
            let world = self.0.world_mut();
            world.resource_mut::<ButtonInput<KeyCode>>().press(key);
            world.run_system_cached(input::read).unwrap();
            world.run_system_cached(round::play).unwrap();
            world.resource_mut::<ButtonInput<KeyCode>>().reset(key);
        }
        fn type_letter(&mut self, c: char) {
            let key = bevy::input::keyboard::Key::Character(c.to_string().into());
            let world = self.0.world_mut();
            world.resource_mut::<ButtonInput<bevy::input::keyboard::Key>>().press(key.clone());
            world.run_system_cached(input::read).unwrap();
            world.run_system_cached(control).unwrap();
            world.resource_mut::<ButtonInput<bevy::input::keyboard::Key>>().reset(key);
        }
        /// As the window tells it, instead of which keys are down.
        fn type_text(&mut self, text: &str) {
            let world = self.0.world_mut();
            let window = world.query_filtered::<Entity, With<Window>>().single(world).unwrap();
            for c in text.chars() {
                let text: bevy::input::keyboard::Key = bevy::input::keyboard::Key::Character(c.to_string().into());
                world.write_message(bevy::input::keyboard::KeyboardInput {
                    key_code: KeyA,
                    logical_key: text,
                    state: bevy::input::ButtonState::Pressed,
                    text: Some(c.to_string().into()),
                    repeat: false,
                    window,
                });
            }
            world.run_system_cached(input::read).unwrap();
            world.run_system_cached(control).unwrap();
        }
        fn screen(&self) -> Screen {
            self.0.world().resource::<Menu>().screen
        }
        fn players(&self) -> usize {
            self.0.world().resource::<Round>().rules.as_ref().map_or(0, |r| r.players.len())
        }
        fn kill(&mut self, player: usize) {
            let mut round = self.0.world_mut().resource_mut::<Round>();
            round.rules.as_mut().unwrap().players[player].health = 0;
        }
    }

    #[test]
    fn everything_can_be_reached_with_the_keyboard() {
        let mut p = Player::new();
        for screen in [Screen::Network, Screen::Players, Screen::Replays, Screen::Options, Screen::ItemGuide, Screen::Credits, Screen::Scores] {
            // Coming back leads to the line one left from.
            p.press(ArrowDown);
            p.press(Enter);
            assert_eq!(p.screen(), screen);
            p.press(Escape);
            assert_eq!(p.screen(), Screen::Main);
        }
        p.press(ArrowDown);
        p.press(Enter);
        assert!(!p.0.world().resource::<Messages<AppExit>>().is_empty(), "Exit is last");
    }

    #[test]
    fn options_change_both_ways() {
        let mut p = Player::new();
        p.open(Screen::Graphics);
        p.0.world_mut().resource_mut::<Menu>().selected = 3;
        for (key, display) in [(ArrowRight, Display::Fullscreen), (ArrowRight, Display::Window), (ArrowLeft, Display::Fullscreen), (Enter, Display::Window)] {
            p.press(key);
            assert_eq!(p.settings().display, display);
        }
    }

    #[test]
    fn experiments_are_off_until_somebody_wants_them() {
        let mut p = Player::new();
        assert_eq!(p.settings().experiments.count(), 0);
        p.open(Screen::Experiments);
        p.press(ArrowDown);
        p.press(Enter);
        assert!(p.settings().experiments.has(Experiment::Stopwatch) && p.settings().experiments.count() == 1);
        p.press(Escape);
        assert_eq!(p.menu().chosen(), Some(Act::Open(Screen::Experiments)));
    }

    #[test]
    fn time_and_weather_are_chosen_with_the_level() {
        let mut p = Player::new();
        p.press(KeyQ);
        p.press(Numpad7);
        p.open(Screen::Levels);
        p.0.world_mut().resource_mut::<Menu>().selected = CHOICES + 1;
        assert_eq!((p.menu().chosen(), p.settings().hour), (Some(Act::Hour), Some(Hour::Usual)));
        for _ in 0..Hour::ALL.len() - 1 {
            p.press(KeyQ);
        }
        assert_eq!(p.settings().hour, Some(Hour::Midnight));
        p.press(KeyQ);
        assert_eq!(p.settings().hour, None, "random");
        p.press(KeyD);
        p.0.world_mut().resource_mut::<Input>().control.forget();
        p.mouse(CHOICES + 2, MouseButton::Right);
        assert_eq!((p.menu().chosen(), p.settings().weather), (Some(Act::Weather), None));
        p.mouse(CHOICES + 2, MouseButton::Right);
        assert_eq!(p.settings().weather, Some(Weather::Blizzard));

        // Nothing but midnight is left for random.
        p.open(Screen::Random);
        let line = |p: &Player, i| p.menu().acts().iter().position(|a| *a == Act::Allow(Kind::Hour, i)).unwrap();
        for i in 0..Hour::ALL.len() {
            let line = line(&p, i);
            p.mouse(line, MouseButton::Left);
        }
        assert_eq!((0..Hour::ALL.len()).filter(|i| p.settings().pool.has(Kind::Hour, *i)).collect::<Vec<_>>(), [5]);
        p.press(Escape);
        assert_eq!(p.menu().chosen(), Some(Act::Open(Screen::Random)));
        p.0.world_mut().resource_mut::<Input>().control.forget();
        p.open(Screen::Levels);
        p.hold(KeyQ, 20);
        let conditions = p.0.world().resource::<Round>().conditions;
        assert_eq!((p.screen(), conditions.hour, conditions.weather), (Screen::Playing, Hour::Midnight, Weather::Blizzard));
    }

    #[test]
    fn levels_can_be_played_one_after_the_other() {
        let mut p = Player::new();
        p.0.world_mut().resource_mut::<Settings>().level = Some(5);
        p.press(KeyQ);
        p.press(Numpad7);
        p.open(Screen::Levels);
        p.0.world_mut().resource_mut::<Menu>().selected = CHOICES;
        p.press(KeyQ);
        assert_eq!((p.menu().chosen(), p.settings().sequential), (Some(Act::Sequential), true));
        // Without the desert.
        p.0.world_mut().resource_mut::<Settings>().pool.toggle(Kind::Level, 1);
        let level = |p: &Player| p.0.world().resource::<Round>().rules.as_ref().map(|r| r.level);
        for (i, next) in [0, 2, 3, 4, 5, 6, 7, 8, 9, 0].into_iter().enumerate() {
            // Up from the row below leads to the only one. The others cannot be reached, nor clicked.
            p.wait(0.0);
            if i == 0 {
                p.press(KeyW);
            }
            assert_eq!((p.screen(), p.menu().selected), (Screen::Levels, next + 1));
            p.press(KeyD);
            p.press(KeyA);
            p.press(KeyA);
            assert_eq!(p.menu().selected, next + 1);
            p.0.world_mut().resource_mut::<Input>().control.forget();
            for other in (0..CHOICES).filter(|c| *c != next + 1) {
                p.mouse(other, MouseButton::Left);
                assert_eq!((p.menu().selected, p.menu().levels.hold), (next + 1, None));
            }
            p.0.world_mut().resource_mut::<Input>().control.forget();
            p.hold(KeyQ, 20);
            assert_eq!((p.screen(), level(&p)), (Screen::Playing, Some(Level::ALL[next])));
            p.kill(1);
            p.finish_round();
        }
        // Afterwards everything can be reached again, and what was chosen before is not forgotten.
        assert_eq!((p.settings().level, p.menu().selected), (Some(5), 3));
        p.0.world_mut().resource_mut::<Settings>().sequential = false;
        p.wait(0.0);
        p.press(KeyA);
        assert_eq!(p.menu().selected, 2);
    }

    #[test]
    fn grids_can_be_picked_and_typed() {
        let mut p = Player::new();
        p.open(Screen::Grid);
        let size = |p: &Player| (p.settings().width, p.settings().height);
        p.press(Enter);
        assert_eq!(size(&p), (13, 7));
        for _ in 0..GRIDS.len() {
            p.press(ArrowDown);
        }
        p.press(ArrowRight);
        assert_eq!(size(&p), (15, 7));
        // Boards have odd sides, so 40 becomes 41. The numpad types too.
        for key in [Digit3, Backspace, Digit4, Numpad0, Digit7, Enter] {
            p.press(key);
        }
        assert_eq!(size(&p), (41, 7));
        for key in [ArrowDown, Digit9, Digit9, ArrowUp] {
            p.press(key);
        }
        assert_eq!(size(&p), (41, 99));
        p.press(Digit1);
        p.press(Escape);
        assert_eq!((size(&p), p.screen()), ((5, 99), Screen::Options));
        assert_eq!(p.0.world().resource::<Menu>().chosen(), Some(Act::Open(Screen::Grid)));
    }

    #[test]
    fn held_directions_repeat() {
        let mut p = Player::new();
        p.open(Screen::Grid);
        p.0.world_mut().resource_mut::<Menu>().selected = GRIDS.len();
        p.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(ArrowRight);
        for ms in [0, 300, 200, 100] {
            p.0.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_millis(ms));
            p.0.world_mut().run_system_cached(input::read).unwrap();
            p.0.world_mut().run_system_cached(control).unwrap();
            p.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
        }
        assert_eq!(p.settings().width, 21 + 2 * 3, "the press itself and two repeats");
    }

    #[test]
    fn the_mouse_chooses_changes_and_starts() {
        let mut p = Player::new();
        p.mouse(4, MouseButton::Left);
        assert_eq!(p.screen(), Screen::Options);
        p.mouse(0, MouseButton::Left);
        assert!(p.settings().veteran);
        p.mouse(0, MouseButton::Right);
        assert!(!p.settings().veteran);
        p.press(Escape);
        p.mouse(0, MouseButton::Right);
        assert_eq!(p.screen(), Screen::Main);
        p.mouse(0, MouseButton::Left);
        assert_eq!(p.screen(), Screen::Players, "nobody is there yet");
    }

    #[test]
    fn rounds_are_won_counted_and_followed_by_the_next() {
        let mut p = Player::new();
        p.begin();
        p.press(Escape);
        assert_eq!(p.screen(), Screen::Pause);
        p.press(Escape);
        assert_eq!(p.screen(), Screen::Playing);
        p.kill(1);
        p.press(Numpad7);
        assert_eq!((p.screen(), p.scores().wins[0]), (Screen::Playing, 0), "too early to tell");
        p.finish_round();
        assert_eq!((p.screen(), p.scores().wins[0], p.scores().losses[1], p.settings().scores.wins[0]), (Screen::Levels, 1, 1, 1));
        assert_eq!(p.menu().selected, 0, "random, as before");
        // The winner chooses, and the loser cannot.
        assert_eq!(p.input().control.holder(), Some(Hand::Source(Source::Keys(Keys::Wasd))));
        p.press(Numpad6);
        assert_eq!(p.menu().selected, 0);
        p.press(KeyD);
        p.press(KeyD);
        assert_eq!(p.menu().selected, 2);
        // Letting go too early only shows how to do it.
        p.hold(KeyQ, 8);
        assert_eq!((p.screen(), p.menu().levels.tapped.is_some(), p.menu().levels.progress()), (Screen::Levels, true, 0.0));
        p.hold(KeyE, 20);
        assert_eq!((p.screen(), p.settings().level), (Screen::Playing, Some(1)));
        assert_eq!(p.0.world().resource::<Round>().rules.as_ref().unwrap().level, Level::Desert);
        // An unfinished round does not count.
        p.press(Escape);
        p.press(ArrowUp);
        p.press(Enter);
        assert_eq!((p.screen(), p.players()), (Screen::Main, 0));
        assert_eq!((p.scores().wins[0], p.scores().losses[1]), (1, 1));
        // The choice is remembered.
        p.press(ArrowUp);
        p.press(ArrowDown);
        p.press(Enter);
        assert_eq!((p.screen(), p.menu().selected), (Screen::Levels, 2));
    }

    #[test]
    fn who_does_nothing_loses_the_menu() {
        let mut p = Player::new();
        p.begin();
        p.kill(1);
        p.finish_round();
        let holder = |p: &Player| p.input().control.holder();
        let (wasd, numpad) = (Some(Hand::Source(Source::Keys(Keys::Wasd))), Some(Hand::Source(Source::Keys(Keys::Numpad))));
        p.wait(3.0);
        p.press(Numpad6);
        assert_eq!((holder(&p), p.menu().selected), (wasd, 0));
        p.wait(1.5);
        assert_eq!(holder(&p), None);
        p.press(Numpad6);
        assert_eq!((holder(&p), p.menu().selected), (numpad, 1));
        // A tap of the item button gives it back at once.
        p.hold(Numpad9, 2);
        assert_eq!((holder(&p), p.screen()), (None, Screen::Levels));
        p.press(KeyA);
        assert_eq!((holder(&p), p.menu().selected), (wasd, 0));
        // Pausing, going on and coming back does not start over.
        p.press(KeyR);
        assert_eq!(p.screen(), Screen::Pause);
        p.press(KeyR);
        p.wait(0.0);
        assert_eq!((p.screen(), p.scores().wins[0]), (Screen::Levels, 1));
    }

    #[test]
    fn taking_over_does_not_choose_anything() {
        let mut p = Player::new();
        let pad = p.plug_in();
        p.push(pad, GamepadButton::South);
        assert_eq!((p.screen(), p.input().seats[0]), (Screen::Main, Some(Source::Pad(0))));
        p.press(ArrowUp);
        assert_eq!(p.menu().selected, 0, "the gamepad has the menus");
        p.push(pad, GamepadButton::DPadUp);
        assert_eq!(p.menu().chosen(), Some(Act::Exit));
        p.push(pad, GamepadButton::West);
        p.press(Enter);
        assert!(p.0.world().resource::<Messages<AppExit>>().is_empty(), "that only took over");
        p.press(Enter);
        assert!(!p.0.world().resource::<Messages<AppExit>>().is_empty());
    }

    #[test]
    fn movement_can_be_changed_during_a_round() {
        let mut p = Player::new();
        p.begin();
        p.press(Escape);
        p.press(ArrowDown);
        p.press(Enter);
        assert_eq!((p.screen(), p.settings().scene), (Screen::Pause, false));
        p.press(ArrowDown);
        p.press(Enter);
        assert_eq!((p.screen(), p.settings().smooth), (Screen::Pause, false));
        p.press(Escape);
        p.0.update();
        assert!(!p.0.world().resource::<Round>().rules.as_ref().unwrap().is_smooth());
    }

    #[test]
    fn wins_go_to_the_slot_that_played() {
        let mut p = Player::new();
        {
            let mut input = p.0.world_mut().resource_mut::<Input>();
            input.keys = vec![Keys::Wasd, Keys::Ijkl];
            (input.seats[2], input.seats[5]) = (Some(Source::Keys(Keys::Wasd)), Some(Source::Keys(Keys::Ijkl)));
        }
        p.open(Screen::Levels);
        p.hold(KeyU, 20);
        assert_eq!((p.players(), &p.0.world().resource::<Round>().slots), (2, &vec![2, 5]));
        p.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyU);
        p.0.world_mut().run_system_cached(input::read).unwrap();
        assert!(p.input().players[5].bomb);
        p.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset(KeyU);
        p.kill(0);
        p.finish_round();
        assert_eq!((p.settings().scores.wins, p.settings().scores.losses), ([0, 0, 0, 0, 0, 1, 0, 0], [0, 0, 1, 0, 0, 0, 0, 0]));
    }

    #[test]
    fn people_say_who_they_are() {
        let mut p = Player::new();
        p.press(KeyQ);
        p.open(Screen::Players);
        p.wait(0.0);
        let is_naming = |p: &Player| p.menu().is_naming();
        // Only the button on their own place leads there. Then letters are only letters, and Space is no Enter.
        p.press(KeyQ);
        assert!(!is_naming(&p));
        p.0.world_mut().resource_mut::<Menu>().roster.go_to_name(Source::Keys(Keys::Wasd), 0);
        p.press(KeyQ);
        assert!(is_naming(&p));
        p.type_text("Zoë W");
        p.press(Space);
        p.press(KeyR);
        assert_eq!((is_naming(&p), p.input().seated()), (true, 1));
        p.press(Enter);
        let name = |p: &Player| p.input().names()[0].to_string();
        assert_eq!((is_naming(&p), p.screen(), name(&p).as_str()), (false, Screen::Players, "Zoë W"));
        assert_eq!(p.settings().slot_names[0].to_string(), "Zoë W");
        // Escape only leaves the name, not the screen.
        p.press(KeyQ);
        p.type_text("x");
        p.press(Escape);
        assert_eq!((is_naming(&p), p.screen(), name(&p).as_str()), (false, Screen::Players, "Zoë W"));

        // The results go to the names, and to the slots of those without one.
        p.press(Numpad7);
        assert_eq!(p.input().seated(), 2);
        p.press(Escape);
        p.press(KeyR);
        p.open(Screen::Levels);
        p.hold(KeyQ, 20);
        p.kill(1);
        p.finish_round();
        let all = &p.settings().scores;
        assert_eq!((all.named.len(), all.named[0].wins, all.named[0].is_local, all.wins, all.losses[1]), (1, 1, true, [0; 8], 1));
        assert_eq!(marker(p.menu(), p.input()).unwrap().1, "Zoë W");
        assert_eq!(p.0.world().resource::<Round>().name(1), "Player 2");
        assert_eq!(standings(p.settings(), p.scores()).iter().map(|s| (s.name.as_str(), s.wins, s.losses)).collect::<Vec<_>>(), [("Zoë W", [1, 1], [0, 0]), ("Player 2", [0, 0], [1, 1])]);
    }

    #[test]
    fn a_name_from_last_time_goes_along_after_a_round() {
        let mut p = Player::new();
        let anna = boomboom_net::PlayerName::new("Anna");
        let names = |p: &Player| p.input().names()[..3].iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        let change = |p: &mut Player, from: usize, to: usize| {
            p.0.world_mut().resource_mut::<Input>().seats.swap(from, to);
            p.0.update();
        };
        p.0.world_mut().resource_mut::<Input>().slot_names[0] = anna;
        p.press(KeyQ);
        p.press(Numpad7);
        assert_eq!(names(&p), "Anna,,");
        // It belongs to the place at first, but not once it was played with.
        change(&mut p, 0, 2);
        assert_eq!((names(&p).as_str(), p.settings().slot_names[0]), (",,", anna));
        change(&mut p, 0, 2);
        p.open(Screen::Levels);
        p.hold(KeyQ, 20);
        p.0.update();
        p.kill(1);
        p.finish_round();
        change(&mut p, 0, 2);
        assert_eq!((names(&p).as_str(), p.settings().slot_names[0].is_empty(), p.settings().slot_names[2]), (",,Anna", true, anna));
    }

    #[test]
    fn scores_have_pages() {
        let mut p = Player::new();
        for i in 0..20 {
            p.0.world_mut().resource_mut::<Settings>().scores.meet(boomboom_net::PlayerName::new(&format!("N{i}")), true).wins = i;
        }
        for _ in 0..2 {
            p.press(ArrowUp);
        }
        p.press(Enter);
        assert_eq!((p.screen(), p.menu().acts()), (Screen::Scores, vec![Act::MoreScores, Act::Back]));
        let first = |p: &Player| p.menu().rows(p.settings(), p.scores(), p.input()).into_iter().find_map(|r| if let Row::Cells(c) = r { Some(c).filter(|c| c[0].starts_with('N')) } else { None }).unwrap()[0].clone();
        let mut seen = vec![];
        for _ in 0..4 {
            seen.push(first(&p));
            p.press(Enter);
        }
        // N0 has not finished any round.
        assert_eq!(seen, ["N19", "N11", "N3", "N19"]);
    }

    /// Tests with several computers share the ports.
    static PORTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn wait(all: &mut [Player], what: &str, until: impl std::ops::Fn(&[Player]) -> bool) {
        for _ in 0..3000 {
            for p in all.iter_mut() {
                p.0.update();
            }
            if until(all) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("still no {what}: {:?}", all.iter().map(|p| (p.screen(), &p.menu().party.trouble)).collect::<Vec<_>>());
    }

    /// Types with the keys above the letters, and letters.
    fn write(p: &mut Player, text: &str) {
        const DIGITS: [KeyCode; 10] = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
        for c in text.chars() {
            match c.to_digit(10) {
                Some(d) => p.press(DIGITS[d as usize]),
                None => p.type_letter(c),
            }
        }
    }

    /// By way of a real server on this computer.
    #[test]
    fn plays_over_a_server() {
        let _ports = PORTS.lock().unwrap_or_else(|e| e.into_inner());
        let server = boomboom_relay::Settings { address: std::net::Ipv4Addr::LOCALHOST, port: 0, ..default() };
        let server = boomboom_relay::Server::bind(&server).unwrap();
        let (address, stop) = (server.address().unwrap().to_string(), server.stop_flag());
        let running = std::thread::spawn(|| server.run().unwrap());
        fn choose(p: &mut Player, act: Act) {
            let line = p.menu().acts().iter().position(|a| *a == act).unwrap_or_else(|| panic!("no {act:?}"));
            p.0.world_mut().resource_mut::<Menu>().selected = line;
        }
        let note = |p: &Player| p.menu().party.server_note.clone();

        // Everybody types the server first.
        let mut all = [Player::new(), Player::new(), Player::new()];
        for p in &mut all {
            p.open(Screen::Online);
            p.0.update();
            assert!(note(p).contains("need a server"));
            choose(p, Act::Server);
            p.press(Enter);
            // Letters are no players, and Escape forgets what was typed.
            p.press(KeyW);
            p.press(KeyQ);
            write(p, "wrong-1.example");
            assert_eq!((p.input().seated(), p.menu().typed.as_str()), (0, "wrong-1.example"));
            p.press(Escape);
            assert_eq!((p.screen(), p.settings().relay()), (Screen::Online, ""));
            p.press(Enter);
            write(p, &format!("{address}x"));
            p.press(Backspace);
            p.press(Enter);
            assert_eq!((p.settings().relay(), p.screen()), (address.as_str(), Screen::Online));
        }
        wait(&mut all, "answer from the server", |a| a.iter().all(|p| note(p).starts_with("Nobody")));

        choose(&mut all[0], Act::HostOnline);
        all[0].press(Enter);
        assert_eq!(all[0].screen(), Screen::Lobby);
        wait(&mut all, "game in the list", |a| a[0].menu().party.number.is_some() && !a[1].menu().party.listed.is_empty());
        let id = all[1].menu().party.listed[0].id;
        choose(&mut all[1], Act::JoinOnline(id));
        all[1].press(Enter);
        wait(&mut all, "first guest", |a| a[0].menu().party.players() == 2 && a[1].menu().party.players() == 2);
        assert_eq!(all[0].menu().party.address, all[1].menu().party.address, "both call it by its name");

        // Nobody else sees it any more, but the number works.
        choose(&mut all[0], Act::Public);
        all[0].press(Enter);
        assert!(!all[0].settings().is_public);
        wait(&mut all, "empty list", |a| a[2].menu().party.listed.is_empty());
        choose(&mut all[2], Act::Number);
        let type_number = |p: &mut Player| {
            choose(p, Act::Number);
            write(p, &id.to_string());
            p.press(Enter);
        };
        all[2].press(Enter);
        assert!(all[2].menu().party.trouble.is_some());
        write(&mut all[2], if id == 555_555 { "555556" } else { "555555" });
        all[2].press(Enter);
        wait(&mut all, "refusal", |a| a[2].screen() == Screen::Online && a[2].menu().party.trouble.is_some());
        assert_eq!(all[2].menu().party.trouble.as_deref(), Some("There is no game with that number."));
        wait(&mut all, "server", |a| note(&a[2]).starts_with("Nobody"));
        type_number(&mut all[2]);
        wait(&mut all, "second guest", |a| a.iter().all(|p| p.menu().party.players() == 3));

        // A round.
        choose(&mut all[0], Act::Play);
        all[0].press(Enter);
        assert_eq!(all[0].screen(), Screen::Levels);
        all[0].hold(Enter, 20);
        wait(&mut all, "round", |a| a.iter().all(|p| p.players() == 3 && p.screen() == Screen::Playing));

        // The host does not want the last one any more, wherever they try.
        all[0].0.world_mut().resource_mut::<Online>().remove(2);
        wait(&mut all, "removal", |a| a[2].screen() == Screen::Online);
        assert_eq!(all[2].menu().party.trouble.as_deref(), Some("The host has removed you from the game."));
        wait(&mut all, "server", |a| note(&a[2]).starts_with("Nobody"));
        type_number(&mut all[2]);
        wait(&mut all, "refusal", |a| a[2].screen() == Screen::Online && a[2].menu().party.trouble.is_some());
        assert_eq!(all[2].menu().party.trouble.as_deref(), Some("The host has removed you from the game."));
        assert_eq!((all[1].players(), all[1].screen()), (3, Screen::Playing), "the others go on");

        // The host leaves.
        all[0].0.world_mut().run_system_cached(|mut o: ResMut<Online>, mut m: ResMut<Menu>, mut s: ResMut<Scores>| o.leave(&mut m.party, &mut s)).unwrap();
        wait(&mut all, "end", |a| a[1].screen() == Screen::Online);
        assert_eq!(all[1].menu().party.trouble.as_deref(), Some("The host has left."));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        running.join().unwrap();
        // Without the server this takes a few seconds to notice.
        wait(&mut all, "trouble", |a| note(&a[2]).contains("does not answer"));
    }

    /// Three computers, really connected, but all inside this one.
    #[test]
    fn plays_with_other_computers() {
        let _ports = PORTS.lock().unwrap_or_else(|e| e.into_inner());
        let mut all = [Player::new(), Player::new(), Player::new()];
        let checksum = |p: &Player| p.0.world().resource::<Round>().rules.as_ref().map(|r| r.level);

        all[2].0.world_mut().resource_mut::<Input>().set_name(Source::Keys(Keys::Wasd), boomboom_net::PlayerName::new("Zoë"));
        // The first one hosts.
        {
            let mut settings = all[0].0.world_mut().resource_mut::<Settings>();
            (settings.veteran, settings.width, settings.height) = (true, 9, 7);
            (settings.hour, settings.weather) = (Some(Hour::Night), Some(Weather::Fog));
        }
        all[0].press(ArrowDown);
        all[0].press(Enter);
        assert_eq!(all[0].screen(), Screen::Network);
        assert_eq!(all[0].input().seated(), 0);
        all[0].press(Enter);
        assert_eq!(all[0].screen(), Screen::Lobby);
        all[0].press(Escape);
        assert_eq!(all[0].screen(), Screen::Lobby, "leaving takes more than one key");
        wait(&mut all, "host in the lobby", |a| a[0].menu().party.players() == 1);
        // Alone there is nothing to play.
        all[0].press(Enter);
        assert_eq!((all[0].screen(), all[0].players()), (Screen::Lobby, 0));

        // The second finds the game, the third types its address.
        all[1].open(Screen::Network);
        wait(&mut all, "game in the list", |a| !a[1].menu().party.games.is_empty());
        for key in [ArrowDown, ArrowDown, ArrowDown, Enter] {
            all[1].press(key);
        }
        all[2].open(Screen::Network);
        all[2].press(ArrowDown);
        all[2].press(Digit9);
        all[2].press(Enter);
        assert_eq!((all[2].screen(), all[2].menu().party.trouble.is_some()), (Screen::Network, true));
        all[2].press(Backspace);
        let address = all[0].menu().party.address.clone();
        for c in address.chars() {
            let digits = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
            match c.to_digit(10) {
                Some(d) => all[2].press(digits[d as usize]),
                None => all[2].type_letter(c),
            }
        }
        all[2].press(Enter);
        assert_eq!((all[2].settings().address.clone(), all[2].screen()), (address, Screen::Lobby));
        wait(&mut all, "players", |a| a.iter().all(|p| p.menu().party.players() == 3));
        assert_eq!(all[1].menu().party.seats[1].as_deref(), Some("You"));
        assert_eq!(all[2].menu().party.seats[0].as_deref(), Some("Host"));

        // Everybody plays, and a guest's menu does not stop the round.
        all[0].press(Enter);
        assert_eq!(all[0].screen(), Screen::Levels);
        all[0].hold(Enter, 20);
        wait(&mut all, "round", |a| a.iter().all(|p| p.screen() == Screen::Playing && p.players() == 3));
        assert!(all.iter().all(|p| checksum(p) == checksum(&all[0])));
        let looks = crate::conditions::Conditions { hour: Hour::Night, weather: Weather::Fog };
        assert!(all.iter().all(|p| p.0.world().resource::<Round>().conditions == looks));
        // What somebody holds is only known where they play.
        for (i, p) in all.iter().enumerate() {
            let round = p.0.world().resource::<Round>();
            let known: Vec<usize> = (0..3).filter(|player| round.hand(*player).is_some()).map(|player| round.slots[player]).collect();
            assert_eq!(known, [i], "computer {i}");
        }
        all[1].press(Escape);
        assert_eq!(all[1].screen(), Screen::Pause);
        let now = |p: &Player| p.0.world().resource::<Round>().rules.as_ref().unwrap().now;
        let before = now(&all[1]);
        wait(&mut all, "progress", |a| now(&a[1]) > before + 300 && now(&a[0]) > before + 200);
        all[1].press(Escape);
        all[0].press(Escape);
        wait(&mut all, "pause", |a| a[1..].iter().all(|p| p.0.world().resource::<Round>().paused));
        assert_eq!(all[1].menu().party.note(true), Some("The host has paused the game."));
        all[0].press(Escape);
        wait(&mut all, "resumed round", |a| a[1..].iter().all(|p| !p.0.world().resource::<Round>().paused));

        // Two stay with their bombs. The third wins, and chooses the next level while the others watch.
        all[0].act(KeyQ);
        all[1].act(KeyQ);
        wait(&mut all, "winner", |a| a.iter().all(|p| p.screen() == Screen::Levels));
        let number = |p: &Player| p.0.world().resource::<Round>().number;
        let rounds = number(&all[0]);
        let shown = |p: &Player| marker(p.menu(), p.input()).map(|m| m.0);
        wait(&mut all, "chooser", |a| a.iter().all(|p| shown(p) == Some(Some(2))));
        all[0].press(KeyD);
        all[1].press(KeyD);
        all[2].press(KeyS);
        wait(&mut all, "choice", |a| a.iter().all(|p| p.menu().selected == 4));
        // Others may once the winner lets go.
        all[2].hold(KeyE, 1);
        all[2].press(KeyE);
        all[2].wait(0.0);
        wait(&mut all, "free menu", |a| a.iter().all(|p| shown(p).is_none()));
        all[1].press(KeyD);
        wait(&mut all, "other chooser", |a| a.iter().all(|p| shown(p) == Some(Some(1)) && p.menu().selected == 5));
        all[2].press(KeyA);
        assert_eq!(all[2].menu().selected, 5);
        all[1].hold(KeyQ, 20);
        wait(&mut all, "next round", |a| number(&a[0]) == rounds + 1 && a.iter().all(|p| p.screen() == Screen::Playing && !p.0.world().resource::<Round>().is_over()));
        assert!(all.iter().all(|p| checksum(p) == Some(Level::Retro)));
        let wins = |p: &Player| -> [u32; 8] { std::array::from_fn(|slot| p.0.world().resource::<Round>().wins(p.scores(), slot)) };
        wait(&mut all, "wins", |a| a.iter().all(|p| wins(p) == [0, 0, 1, 0, 0, 0, 0, 0]));
        // For those without a name it only counts for now.
        for (i, p) in all.iter().enumerate() {
            let named = vec![crate::settings::Record { name: boomboom_net::PlayerName::new("Zoë"), wins: 1, losses: 0, tied: 0, is_local: i == 2 }];
            assert_eq!(p.settings().scores, Scores { named, ..default() }, "computer {i}");
            assert_eq!(p.0.world().resource::<Round>().name(2), "Zoë");
        }

        // The host lets levels follow one another, and the winner can only start the next one.
        {
            let mut settings = all[0].0.world_mut().resource_mut::<Settings>();
            (settings.sequential, settings.next_level) = (true, 2);
        }
        let rounds = number(&all[0]);
        all[0].act(KeyQ);
        all[1].act(KeyQ);
        wait(&mut all, "winner", |a| a.iter().all(|p| p.screen() == Screen::Levels && shown(p) == Some(Some(2)) && p.menu().selected == 3));
        all[2].press(KeyD);
        assert_eq!((all[2].menu().selected, all[2].settings().sequential), (3, false));
        all[2].hold(KeyE, 20);
        wait(&mut all, "sequence", |a| number(&a[0]) == rounds + 1 && a.iter().all(|p| p.screen() == Screen::Playing && !p.0.world().resource::<Round>().is_over()));
        assert!(all.iter().all(|p| checksum(p) == Some(Level::ALL[2])));
        assert_eq!(all[0].settings().next_level, 3);

        // One leaves, and has to watch when they come back.
        let end_round = |p: &mut Player| {
            p.press(Escape);
            (0..3).for_each(|_| p.press(ArrowDown));
            p.press(Enter);
        };
        end_round(&mut all[2]);
        assert_eq!((all[2].screen(), all[2].players(), wins(&all[2])), (Screen::Main, 0, [0; 8]));
        let join = |all: &mut [Player; 3], i: usize| {
            all[i].open(Screen::Network);
            wait(all, "game in the list", |a| !a[i].menu().party.games.is_empty());
            for key in [ArrowDown, ArrowDown, ArrowDown, Enter] {
                all[i].press(key);
            }
        };
        join(&mut all, 2);
        wait(&mut all, "watcher", |a| a[2].players() == 3 && a[2].menu().party.is_watching);

        // Something that is not in the rules happens, and everybody notices.
        all[0].kill(1);
        wait(&mut all, "difference", |a| a[1..].iter().all(|p| p.screen() == Screen::Network));
        assert!(all[1..].iter().all(|p| p.menu().party.trouble.as_ref().is_some_and(|t| t.contains("not the same"))));
        end_round(&mut all[0]);
        assert_eq!((all[0].screen(), all[0].players()), (Screen::Lobby, 0));
        join(&mut all, 1);
        join(&mut all, 2);
        wait(&mut all, "players", |a| a.iter().all(|p| p.menu().party.players() == 3));

        // The host goes.
        all[0].press(ArrowUp);
        all[0].press(Enter);
        assert_eq!((all[0].screen(), all[0].0.world().resource::<Scores>().wins), (Screen::Main, [0; 8]));
        wait(&mut all, "goodbye", |a| a[1..].iter().all(|p| p.screen() == Screen::Network));
        assert!(all[1..].iter().all(|p| p.menu().party.trouble.as_deref() == Some("The host has left.")));
    }

    #[test]
    fn nobody_plays_alone() {
        let mut p = Player::new();
        p.press(KeyQ);
        p.press(Enter);
        assert_eq!((p.screen(), p.players()), (Screen::Players, 0));
        // Everybody has their own pointer, so they do not get in each other's way.
        p.press(Numpad7);
        assert_eq!(p.input().seated(), 2);
        p.press(Enter);
        assert_eq!(p.screen(), Screen::Levels, "that is where they were going");
    }

    #[test]
    fn gamepads_join_with_their_first_press() {
        let mut p = Player::new();
        let _keyboard_in_disguise = p.plug_in();
        let pads: [Entity; 8] = std::array::from_fn(|_| p.plug_in());
        assert_eq!((p.input().connected, p.input().seated()), ([false; 8], 0));
        for pad in pads {
            p.push(pad, GamepadButton::South);
        }
        assert_eq!((p.screen(), p.input().connected, p.input().seated()), (Screen::Main, [true; 8], 8));
        // The start button starts, for whoever has the menus.
        p.push(pads[1], GamepadButton::Start);
        assert_eq!(p.screen(), Screen::Main);
        p.push(pads[0], GamepadButton::Start);
        assert_eq!(p.screen(), Screen::Levels);
        p.send(RawGamepadButtonChangedEvent { gamepad: pads[0], button: GamepadButton::South, value: 1.0 }.into());
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            p.0.update();
        }
        assert_eq!((p.screen(), p.players()), (Screen::Playing, 8));
        p.push(pads[7], GamepadButton::Start);
        assert_eq!(p.screen(), Screen::Pause);
    }

    #[test]
    fn gamepads_come_back_to_their_slot() {
        let mut p = Player::new();
        let pads = [p.plug_in(), p.plug_in()];
        for pad in pads {
            p.push(pad, GamepadButton::South);
        }
        p.0.world_mut().resource_mut::<Input>().seats.swap(0, 6);
        p.send(GamepadConnectionEvent { gamepad: pads[0], connection: GamepadConnection::Disconnected }.into());
        p.0.update();
        assert_eq!((p.input().seated(), p.input().control.holder()), (1, None));
        let connection = GamepadConnection::Connected { name: "test".into(), vendor_id: None, product_id: None };
        p.send(GamepadConnectionEvent { gamepad: pads[0], connection }.into());
        p.0.update();
        assert_eq!(p.input().seats[6], Some(Source::Pad(0)));
    }
}
