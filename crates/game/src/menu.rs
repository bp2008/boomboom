//! The menus, laid out as in the original.

use crate::{
    canvas::{Atlas, Canvas, Font, Picture, Rgba, WHITE, rainbow},
    classic::{BAR, Look, draw_person, item_frame},
    input::{Input, Press, Reach},
    levels::{self, CHOICES, Hold, Selector, Show},
    licences,
    online::{self, Online, Party, parse_address, show_address},
    players::{Hand, Verdict},
    pointers::{Points, Roster, colour, draw_hand},
    round::{Dice, Round},
    settings::{Display, GRIDS, Quality, SIDES, Scores, Settings, side},
};
use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*, window::CursorOptions};
use boomboom_net::{Pick, relay::show_name};
use boomboom_rules::{Dir, ItemKind, Level, MAX_PLAYERS, most_players};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Main,
    Players,
    Options,
    Grid,
    Graphics,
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
    /// On top of a round, which stands still meanwhile. That of somebody else goes on.
    Pause,
    /// No menu.
    Playing,
}

impl Screen {
    /// Where "back" leads. `home` is the main menu or what takes its place.
    fn parent(self, home: Screen) -> Screen {
        match self {
            Screen::Grid | Screen::Graphics => Screen::Options,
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
    Veteran,
    /// Smooth movement or steps.
    Movement,
    /// The classic look or 3D.
    Look,
    Quality,
    Hdr,
    Overscan,
    ShowScores,
    Display,
    /// One of [`GRIDS`].
    Preset(usize),
    Width,
    Height,
    Back,
    PreviousPage,
    NextPage,
    /// The next ones on the server, and after the last ones the first again.
    MoreGames,
    About(ItemKind),
    Visit(&'static str),
    /// Shows the licences of everything in the game.
    Licences,
}

impl Act {
    /// Left and right change it, and so does choosing it.
    fn is_option(self) -> bool {
        use Act::*;
        matches!(self, Public | Veteran | Movement | Look | Quality | Hdr | Overscan | ShowScores | Display | Width | Height)
    }
    fn is_number(self) -> bool {
        matches!(self, Act::Width | Act::Height)
    }
    fn is_typed(self) -> bool {
        self.is_number() || matches!(self, Act::Address | Act::Number)
    }
}

enum Cell {
    Blank,
    /// Empty, but keeps its column at least this wide.
    Gap,
    Text(String),
    Choice(String, Act),
    Icon(ItemKind),
    /// Everybody in the lobby. Takes up the row below as well.
    People([Option<String>; MAX_PLAYERS]),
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
    /// Where the lines that can be chosen were last drawn.
    lines: Vec<Rect>,
}

impl Default for Menu {
    fn default() -> Self {
        Menu { screen: Screen::Main, selected: 0, page: 0, hue: 0.0, logo_hue: 0.0, typed: String::new(), is_writing: false, number: String::new(), party: default(), levels: default(), roster: default(), is_on_the_way: false, lines: vec![] }
    }
}

const GUIDE: [[ItemKind; 5]; 5] = {
    use ItemKind::*;
    [
        [Bomb, Power, Foot, Rollerskates, Pizza],
        [Disease, AngelOfDeath, Hammer, AutoHammer, Detonator],
        [Heatseeker, Flamethrower, Laser, Teleporter, HolyChalice],
        [HealthMedicine, DoubleHealthMedicine, LineBomb, RandomFuse, ShortFuse],
        [Popsicle, TwinPop, Banana, SwapPortal, Earthquake],
    ]
};

fn describe(kind: ItemKind) -> (&'static str, &'static str) {
    match kind {
        ItemKind::None => ("None", "No item."),
        ItemKind::AngelOfDeath => ("Angel of Death", "???"),
        ItemKind::Banana => ("Banana", "Heals a small amount when eaten.  Please do not litter."),
        ItemKind::Bomb => ("Extra Bomb", "+1 Bomb Limit"),
        ItemKind::Detonator => ("Detonator", "Remote bomb detonator."),
        ItemKind::Disease => ("Disease", "It is highly contagious."),
        ItemKind::Earthquake => ("Earthquake", "Rock'n'roll baby!"),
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
            ("Heat-Seeking Missiles", "Smart missiles that chase an enemy.  Has a limited number of charges.")
        }
        ItemKind::HolyChalice => ("Holy Chalice", "???"),
        ItemKind::Laser => (
            "Laser",
            "Shoots a long range laser in the direction you are facing.  Has a limited number of charges.",
        ),
        ItemKind::LineBomb => ("Line Bomb", "Causes a line of bombs to extend in the direction you are facing."),
        ItemKind::Pizza => {
            ("Pizza", "A small heal that does not destroy your current item.  Contains no preservatives.")
        }
        ItemKind::Popsicle => ("Popsicle", "The next player you touch is frozen for a short amount of time."),
        ItemKind::Power => ("Power", "+1 Bomb Power"),
        ItemKind::RandomFuse => ("Cheap Bombs", "Made in China"),
        ItemKind::Teleporter => ("Teleporter", "Single-use emergency teleporter."),
        ItemKind::Rollerskates => ("Rollerskates", "Increases your movement speed."),
        ItemKind::ShortFuse => ("Short Fuse", "Causes your bombs to have a short fuse time."),
        ItemKind::SwapPortal => ("Portal", "You and a random living player swap positions on the map."),
        ItemKind::TwinPop => ("Twin Pop", "The next player you touch is frozen for a medium amount of time."),
    }
}

/// Breaks at the first space after 50 letters.
fn wrap(text: &str) -> String {
    let mut length = 0;
    let wrapped = text.chars().map(|c| {
        length += 1;
        if length > 50 && c == ' ' {
            length = 0;
            return '\n';
        }
        c
    });
    wrapped.collect()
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
    pub fn is_choosing(&self) -> bool {
        self.screen == Screen::Levels
    }
    fn open_levels(&mut self, settings: &Settings) {
        self.open(Screen::Levels);
        self.levels.open();
        self.selected = levels::choice(settings.level);
    }
    fn open_players(&mut self, input: &mut Input) {
        self.is_on_the_way = self.is_choosing();
        self.open(Screen::Players);
        self.roster.open();
        // Everybody at once.
        input.control.forget();
    }
    /// Leaves this screen, for the line that led to it.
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
        self.is_writing || self.chosen().is_some_and(Act::is_typed)
    }
    /// And so do letters.
    pub fn is_writing(&self) -> bool {
        self.is_writing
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

    fn rows(&self, settings: &Settings, session: &Scores, input: &Input) -> Vec<Vec<Cell>> {
        use Cell::*;
        let text = |t: &str| Text(t.into());
        let choice = |t: &str, act| Choice(t.into(), act);
        let back = || Choice(if self.party.is_online() { "Back to Lobby" } else { "Back to Main Menu" }.into(), Act::Back);
        match self.screen {
            Screen::Playing => vec![],
            Screen::Main => {
                let play = format!("Play ({})", players(input.seated()));
                vec![
                    vec![Blank],
                    vec![Blank],
                    vec![Choice(play, Act::Play)],
                    vec![choice("Network Game", Act::Open(Screen::Network))],
                    vec![choice("Players", Act::Open(Screen::Players))],
                    vec![choice("Options", Act::Open(Screen::Options))],
                    vec![choice("Item Guide", Act::Open(Screen::ItemGuide))],
                    vec![choice("Credits", Act::Open(Screen::Credits))],
                    vec![choice("Scores", Act::Open(Screen::Scores))],
                    vec![choice("Exit", Act::Exit)],
                ]
            }
            Screen::Network => {
                let mut rows = vec![vec![text("Network Game")], vec![Blank], vec![choice("Host a Game", Act::Host)]];
                rows.extend(self.party.games.iter().enumerate().map(|(i, game)| {
                    let state = match (game.found.same_version, game.found.playing) {
                        (false, _) => "has another version".into(),
                        (true, true) => format!("{}, playing", players(game.found.players as usize)),
                        (true, false) => format!("{}, waiting", players(game.found.players as usize)),
                    };
                    vec![Choice(format!("Join {}:   ", show_address(game.address)), Act::Join(i)), Text(state)]
                }));
                let is_typing = !self.typed.is_empty();
                let address = match (is_typing, settings.address.is_empty()) {
                    (true, _) => format!("{}_", self.typed),
                    (false, true) => "...".into(),
                    (false, false) => settings.address.clone(),
                };
                rows.push(vec![choice("Join Address:   ", Act::Address), Text(address)]);
                rows.push(vec![choice("Online Games", Act::Open(Screen::Online))]);
                rows.push(vec![Blank]);
                rows.push(vec![back()]);
                rows
            }
            Screen::Online => {
                let listed = if settings.is_public { "Everybody" } else { "Only with its number" };
                let mut rows = vec![
                    vec![text("Online Games")],
                    vec![choice("Host a Game", Act::HostOnline)],
                    vec![choice("Who Can Join:   ", Act::Public), text(listed)],
                ];
                let games = &self.party.listed;
                rows.extend(games.iter().skip(self.page * LISTED).take(LISTED).map(|g| {
                    let state = match (g.status.is_playing, g.status.has_room) {
                        (_, false) => "full",
                        (true, _) => "playing",
                        (false, _) => "waiting",
                    };
                    vec![
                        Choice(format!("Join {}:   ", show_name(g.name)), Act::JoinOnline(g.id)),
                        Text(format!("{}, {state}", players(g.status.players as usize))),
                    ]
                }));
                // One line for both directions, as there is no room for more.
                if games.len() > LISTED {
                    rows.push(vec![choice("More Games", Act::MoreGames)]);
                }
                let shown = |act, kept: &str| {
                    if self.chosen_online(act) && !self.typed.is_empty() || act == Act::Server && self.is_writing {
                        format!("{}_", self.typed)
                    } else if kept.is_empty() {
                        "...".into()
                    } else {
                        kept.into()
                    }
                };
                rows.push(vec![choice("Join Number:   ", Act::Number), Text(shown(Act::Number, &self.number))]);
                rows.push(vec![choice("Server:   ", Act::Server), Text(shown(Act::Server, settings.relay()))]);
                rows.push(vec![choice("Back", Act::Back)]);
                rows
            }
            Screen::Lobby => {
                let party = &self.party;
                let first = match (party.is_host, party.is_in, party.is_relayed) {
                    (true, _, true) => match &party.number {
                        Some(number) => format!("{}, Number {number}", party.address),
                        None => format!("{} ...", party.address),
                    },
                    (true, ..) => format!("Your game at {}", party.address),
                    (false, true, true) => party.address.clone(),
                    (false, true, false) => format!("The game at {}", party.address),
                    (false, false, _) => format!("Connecting to {} ...", party.address),
                };
                let mut rows = vec![vec![Text(first)], vec![Blank], vec![People(party.seats.clone())], vec![Blank], vec![Blank]];
                rows.push(vec![if party.is_host {
                    Choice(format!("Play ({})", players(party.players())), Act::Play)
                } else {
                    text(if party.is_in { "The host starts the round." } else { "" })
                }]);
                rows.push(vec![choice("Players", Act::Open(Screen::Players))]);
                rows.push(vec![choice("Options", Act::Open(Screen::Options))]);
                if party.is_host && party.is_relayed {
                    let who = if settings.is_public { "Everybody Can Join" } else { "Only with the Number" };
                    rows.push(vec![choice(who, Act::Public)]);
                }
                rows.push(vec![choice(if party.is_host { "Stop Hosting" } else { "Leave" }, Act::Leave)]);
                rows
            }
            // Has pointers instead of lines. See pointers.rs.
            Screen::Players => vec![vec![choice("Done", Act::Back)]],
            Screen::Levels => {
                let mut rows: Vec<_> = (0..CHOICES).map(|i| vec![choice(levels::name(i), Act::Pick(i))]).collect();
                if !self.party.is_guest {
                    // Whatever else changes the next round belongs here.
                    rows.push(vec![Choice(format!("Veteran Mode: {}", if settings.veteran { "ON" } else { "OFF" }), Act::Veteran)]);
                    rows.push(vec![choice("Players", Act::Open(Screen::Players))]);
                }
                rows.push(vec![choice("Menu", Act::Back)]);
                rows
            }
            Screen::Grid => {
                let number = |act, now: i32| {
                    let typing = !self.typed.is_empty() && self.chosen_is(act);
                    Text(if typing { format!("{}_", self.typed) } else { now.to_string() })
                };
                let mut rows = vec![vec![Text(format!("Grid Size: {} x {}", settings.width, settings.height))]];
                rows.extend(GRIDS.iter().enumerate().map(|(i, (name, w, h))| {
                    vec![choice(name, Act::Preset(i)), Text(format!("{w} x {h}"))]
                }));
                rows.push(vec![choice("Width: ", Act::Width), number(Act::Width, settings.width)]);
                rows.push(vec![choice("Height: ", Act::Height), number(Act::Height, settings.height)]);
                rows.push(vec![choice("Back to Options", Act::Back)]);
                rows
            }
            Screen::Options => {
                let gap = || vec![Gap, Gap];
                let pick = |yes: bool, a: &str, b: &str| Text(if yes { a } else { b }.into());
                let mut rows = vec![
                    gap(),
                    gap(),
                    gap(),
                    gap(),
                    vec![choice("Veteran Mode: ", Act::Veteran), pick(settings.veteran, "ON", "OFF")],
                    vec![choice("Movement: ", Act::Movement), pick(settings.smooth, "Smooth", "Steps")],
                    vec![
                        choice("Grid Size: ", Act::Open(Screen::Grid)),
                        Text(format!("{} x {}", settings.width, settings.height)),
                    ],
                    vec![choice("Graphics: ", Act::Open(Screen::Graphics)), pick(settings.scene, "3D", "Classic")],
                    vec![choice("Show Scores During Game: ", Act::ShowScores), pick(settings.show_scores, "Yes", "No")],
                    vec![back()],
                ];
                if self.party.is_guest {
                    // The rest is up to the host.
                    rows.drain(4..7);
                }
                rows
            }
            Screen::Graphics => {
                let pick = |yes: bool, a: &str, b: &str| Text(if yes { a } else { b }.into());
                vec![
                    vec![choice("Graphics: ", Act::Look), pick(settings.scene, "3D", "Classic")],
                    vec![choice("3D Quality: ", Act::Quality), pick(settings.quality == Quality::High, "High", "Low")],
                    vec![choice("3D HDR: ", Act::Hdr), pick(settings.hdr, "ON", "OFF")],
                    vec![choice("Screen: ", Act::Display), text(settings.display.name())],
                    vec![choice("Overscan Compensation: ", Act::Overscan), Text(settings.overscan.to_string())],
                    vec![choice("Back to Options", Act::Back)],
                ]
            }
            Screen::ItemGuide => {
                let mut rows = vec![vec![Blank, back()]];
                if self.page > 0 {
                    rows.push(vec![Blank, choice("Previous Page", Act::PreviousPage)]);
                }
                rows.extend(GUIDE[self.page].map(|kind| {
                    vec![Icon(kind), Choice(format!("   {}", describe(kind).0), Act::About(kind))]
                }));
                if self.page + 1 < GUIDE.len() {
                    rows.push(vec![Blank, choice("Next Page", Act::NextPage)]);
                }
                rows
            }
            Screen::Credits => vec![
                vec![text("BoomBoom created by")],
                vec![choice("Brian <briansgames.com>", Act::Visit("http://www.briansgames.com/"))],
                vec![Blank],
                vec![text("Theme and Retro Level Music by")],
                vec![choice("Souleye <souleye.se>", Act::Visit("http://www.souleye.se/"))],
                vec![Blank],
                vec![text("Other Levels Music by")],
                vec![choice("Eric Skiff <ericskiff.com>", Act::Visit("http://www.ericskiff.com/"))],
                vec![Blank],
                vec![choice("Open-Source Licences", Act::Licences)],
                vec![back()],
            ],
            Screen::Scores => {
                let all = &settings.scores;
                let both = |now: u32, all: u32| Text(format!("{now} / {all}"));
                // Four players as in the original, unless more have played.
                let has_played = |i: &usize| all.wins[*i] + all.losses[*i] + all.tied[*i] > 0;
                let most = (0..MAX_PLAYERS).rfind(has_played).map_or(4, |last| (last + 1).max(4));
                let mut rows = vec![vec![text("Session / Overall"), text("Won"), text("Lost"), text("Tied")]];
                rows.extend((0..most).map(|i| {
                    vec![
                        Text(format!("Player {}:", i + 1)),
                        both(session.wins[i], all.wins[i]),
                        both(session.losses[i], all.losses[i]),
                        both(session.tied[i], all.tied[i]),
                    ]
                }));
                rows.push(vec![text("Rounds nobody won:"), both(session.ties, all.ties)]);
                rows.push(vec![back()]);
                rows
            }
            Screen::Pause => {
                let movement = if settings.smooth { "Movement: Smooth" } else { "Movement: Steps" };
                let look = if settings.scene { "Graphics: 3D" } else { "Graphics: Classic" };
                let end = if self.party.is_guest { "Leave" } else if self.party.is_host { "End Round" } else { "End Game" };
                let lines = [("Resume", Act::Resume), (look, Act::Look), (movement, Act::Movement), (end, Act::EndGame)];
                // Everybody has to move the same way, so with other computers that stays as it began.
                let lines = lines.into_iter().filter(|(_, act)| *act != Act::Movement || !self.party.is_online());
                lines.map(|(t, act)| vec![choice(t, act)]).collect()
            }
        }
    }

    /// Without going through [`Menu::rows`], which needs to know this.
    fn chosen_is(&self, act: Act) -> bool {
        let first = GRIDS.len();
        self.screen == Screen::Grid && self.selected == if act == Act::Width { first } else { first + 1 }
    }

    /// The same for the last lines of [`Screen::Online`].
    fn chosen_online(&self, act: Act) -> bool {
        let games = self.party.listed.len().saturating_sub(self.page * LISTED);
        let first = 2 + games.min(LISTED) + usize::from(self.party.listed.len() > LISTED);
        self.screen == Screen::Online && self.selected == if act == Act::Number { first } else { first + 1 }
    }

    /// The paragraph at the bottom.
    fn below(&self, settings: &Settings) -> Option<String> {
        match (self.screen, self.chosen()?) {
            (Screen::ItemGuide, Act::About(kind)) => Some(wrap(describe(kind).1)),
            (Screen::ItemGuide, _) => Some(String::new()),
            (Screen::Network, act) => Some(match (&self.party.trouble, act) {
                (Some(trouble), _) => trouble.clone(),
                (None, Act::Address) => "Type the address that the host sees in the lobby,\nthen press Enter.".into(),
                (None, _) if self.party.games.is_empty() => "Looking for games on this network...".into(),
                _ => String::new(),
            }),
            (Screen::Online, act) => Some(match (&self.party.trouble, act) {
                (Some(trouble), _) => trouble.clone(),
                (None, _) if self.is_writing => "Type its address, such as play.example.com, then press Enter.".into(),
                (None, Act::Number) => "Type the six digits that the host sees, then press Enter.".into(),
                _ => self.party.server_note.clone(),
            }),
            (Screen::Lobby, _) if self.party.is_host && self.party.is_relayed => Some(match (&self.party.server_note, settings.is_public) {
                (note, _) if !note.is_empty() => format!("{note}\nOn this network others find the game anyway."),
                (_, true) => "Others find your game under \"Online Games\",\nor join with its number.".into(),
                (_, false) => "Tell the number to those you want to play with.\nThey type it under \"Online Games\".".into(),
            }),
            (Screen::Lobby, _) if self.party.is_host => {
                Some("Others on this network find your game under\n\"Network Game\", or type the address above.".into())
            }
            (Screen::Graphics, _) => Some("F2 swaps the classic look and 3D at any time.".into()),
            (Screen::Grid, act) if act.is_number() => {
                Some(format!("Type an odd number from {} to {},\nor press left and right.", SIDES.start(), SIDES.end()))
            }
            (Screen::Grid, _) => {
                let most = most_players(settings.width, settings.height);
                let note = format!("Has room for {most} players.");
                Some(if most < MAX_PLAYERS { note + "\nGets wider when there are more." } else { note })
            }
            _ => None,
        }
    }

    /// What can be chosen, from top to bottom.
    fn acts(&self) -> Vec<Act> {
        let rows = self.rows(&Settings::default(), &Scores::default(), &Input::default());
        rows.into_iter().flatten().filter_map(|c| if let Cell::Choice(_, act) = c { Some(act) } else { None }).collect()
    }
}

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

/// Opens a website or a file with whatever is usual for it.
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

/// Changes an option. Everything but the overscan setting goes round in circles.
fn adjust(settings: &mut Settings, act: Act, up: bool) {
    match act {
        Act::Public => settings.is_public = !settings.is_public,
        Act::Veteran => settings.veteran = !settings.veteran,
        Act::Movement => settings.smooth = !settings.smooth,
        Act::Look => settings.scene = !settings.scene,
        Act::Hdr => settings.hdr = !settings.hdr,
        Act::Quality => settings.quality = if settings.quality == Quality::High { Quality::Low } else { Quality::High },
        Act::Overscan if up => settings.overscan = (settings.overscan + 1).min(100),
        Act::Overscan => settings.overscan = settings.overscan.saturating_sub(1),
        Act::ShowScores => settings.show_scores = !settings.show_scores,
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
fn begin(menu: &mut Menu, round: &mut Round, settings: &Settings, input: &mut Input, dice: &mut Dice, online: &mut Online) {
    if let Some(host) = online.host() {
        let players = online::arrange(host, input);
        if players < 2 {
            // Everybody else has left.
            host.end();
            round.leave();
            menu.open(Screen::Lobby);
            return;
        }
        let plan = round.plan(settings, players, dice);
        round.begin(plan, host.start(plan.config, plan.seed));
    } else if input.seated() < 2 {
        menu.open_players(input);
        menu.is_on_the_way = true;
        return;
    } else {
        input.sources = input.seats;
        round.start(settings, &input.sources, dice);
    }
    menu.open(Screen::Playing);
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
        Some(source) => input.control.give(Hand::Source(source), now),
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
        menu.roster.point(at - canvas.corner());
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
    if menu.is_choosing()
        && round.rules.is_some()
        && let Some(choice) = online.host().and_then(|h| h.wanted_next())
    {
        settings.level = levels::level(choice as usize);
        settings.save();
        begin(menu, &mut round, &settings, input, &mut dice, &mut online);
    }
    if menu.screen == Screen::Players {
        menu.roster.update(input, now, seconds);
    }
    if menu.is_choosing() && hold_on(menu, input, now, seconds) {
        let choice = menu.selected;
        settings.level = levels::level(choice);
        settings.save();
        menu.levels.hold = None;
        if let Some(guest) = online.guest() {
            guest.ask_for_next(choice as u8);
            menu.levels.is_asked = true;
        } else {
            begin(menu, &mut round, &settings, input, &mut dice, &mut online);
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
        if menu.screen == Screen::Players {
            let is_done = menu.roster.press(input, &menu.party, hand, press, now);
            if let Some(slot) = menu.roster.removed.take() {
                online.remove(slot);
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
                if menu.typed.len() < 2 {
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
            Press::Item => input.control.release(),
            Press::Move(dir) if menu.is_choosing() => {
                menu.levels.tapped = None;
                menu.selected = levels::step(menu.selected, dir, acts.len() - CHOICES);
            }
            Press::Move(Dir::Down) => menu.selected = (menu.selected + 1) % acts.len(),
            Press::Move(Dir::Up) => menu.selected = (menu.selected + acts.len() - 1) % acts.len(),
            Press::Move(dir) => change(dir == Dir::Right),
            Press::Wheel(up) => change(up),
            Press::Digit(_) | Press::Erase | Press::Mark(_) | Press::Join => {}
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
                    if online.join(address, input.seated(), &mut menu.party, &mut session) {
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
                    if online.join_online(id, input.seated(), &mut menu.party, &mut session) {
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
                    round.settle(&mut settings, &mut session, online.is_hosting());
                    round.leave();
                    if let Some(host) = online.host() {
                        host.end();
                    }
                    let home = menu.home();
                    menu.open(home);
                }
                Act::PreviousPage | Act::NextPage => {
                    menu.page = if chosen == Act::NextPage { menu.page + 1 } else { menu.page - 1 };
                    menu.open(Screen::ItemGuide);
                }
                Act::MoreGames => {
                    let pages = menu.party.listed.len().div_ceil(LISTED).max(1);
                    menu.page = (menu.page + 1) % pages;
                    // Stays on this line, which may be further up now.
                    menu.selected = menu.acts().iter().position(|a| *a == Act::MoreGames).unwrap_or(0);
                }
                Act::Preset(i) => {
                    (settings.width, settings.height) = (GRIDS[i].1, GRIDS[i].2);
                    settings.save();
                }
                Act::Visit(address) => visit(address),
                Act::Licences => match licences::save(&std::env::temp_dir()) {
                    Ok(path) => visit(&path.to_string_lossy()),
                    Err(e) => warn!("Could not write the licences to a file: {e}"),
                },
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

const PERSON_WIDTH: f32 = 230.0;

// --- Drawing -------------------------------------------------------------------------------------

/// Centres the rows as a table, with an optional paragraph below. Returns where the choices are.
fn draw_table(
    canvas: &mut Canvas,
    atlas: &Atlas,
    font: &Font,
    rows: &[Vec<Cell>],
    below: Option<&str>,
    selected: usize,
    hue: f32,
) -> Vec<Rect> {
    let row_height = font.height("");
    let mut widths = [0f32; 4];
    for (column, cell) in rows.iter().flat_map(|r| r.iter().enumerate()) {
        let width = match cell {
            Cell::Text(t) | Cell::Choice(t, _) => font.width(t),
            Cell::Icon(_) => 20.0,
            Cell::Gap => 460.0,
            Cell::People(_) => PERSON_WIDTH * MAX_PLAYERS as f32,
            Cell::Blank => 0.0,
        };
        widths[column] = widths[column].max(width);
    }
    let below_height = below.map_or(0.0, |t| font.height(t));
    let mut top = (canvas.size.y + row_height * rows.len() as f32 + below_height) / 2.0;
    // Columns of numbers are all the same width, with some room between them.
    if widths[2] > 0.0 {
        widths[0] += 80.0;
        let widest = widths[1..].iter().fold(0.0, |a: f32, b| a.max(*b)) + 60.0;
        widths[1..].fill(widest);
    }
    let left = (canvas.size.x - widths.iter().sum::<f32>()) / 2.0;
    let mut lines = vec![];
    // Something wide elsewhere in the column doesn't make the choices wider.
    let longest = rows.iter().filter_map(|r| r.first()).map(|c| if let Cell::Choice(t, _) = c { font.width(t) } else { 0.0 }).fold(0.0, f32::max);
    let grey = [0.5, 0.5, 0.5, 1.0];
    let mut choice = 0;
    for row in rows {
        let middle = top - row_height / 2.0;
        for (column, cell) in row.iter().enumerate() {
            let start = left + widths[..column].iter().sum::<f32>();
            let centred = |t: &str| start + (widths[column] - font.width(t)) / 2.0;
            let cap_top = middle + font.cap / 2.0;
            match cell {
                Cell::Blank | Cell::Gap => {}
                Cell::Text(t) => font.draw(canvas, t, centred(t), cap_top, WHITE),
                Cell::Choice(t, act) => {
                    let x = if matches!(act, Act::About(_)) { start } else { centred(t) };
                    let colour: Rgba = if choice == selected { rainbow(hue) } else { grey };
                    font.draw(canvas, t, x, cap_top, colour);
                    choice += 1;
                    // The value next to it belongs to it as well.
                    let has_value = matches!(row.get(column + 1), Some(Cell::Text(_)));
                    let end = if has_value { left + widths[0] + widths[1] } else { start + widths[column] };
                    let begin = if column == 0 && x > start { start + (widths[0] - longest) / 2.0 } else { start };
                    let end = if has_value { end } else { end - (begin - start) };
                    lines.push(Rect::new(begin, top - row_height, end, top));
                }
                Cell::People(seats) => {
                    for (slot, name) in seats.iter().enumerate() {
                        let centre = start + widths[column] / 2.0 + PERSON_WIDTH * (slot as f32 + 0.5 - MAX_PLAYERS as f32 / 2.0);
                        let name = if let Some(name) = name {
                            draw_person(canvas, atlas, Look::posing(slot), Vec2::new(centre - 60.0, middle - 40.0), Vec2::splat(120.0));
                            name
                        } else {
                            "-"
                        };
                        font.draw(canvas, name, centre - font.width(name) / 2.0, cap_top - row_height, if name == "-" { grey } else { WHITE });
                    }
                }
                Cell::Icon(kind) => {
                    let region = atlas.frame("Items", item_frame(*kind));
                    canvas.draw(region, start + widths[column] / 2.0 - 40.0, middle - 40.0, 80.0, 80.0, WHITE);
                }
            }
        }
        top -= row_height;
    }
    if let Some(text) = below {
        let first = top - (font.height("") - font.cap) / 2.0;
        font.draw(canvas, text, (canvas.size.x - font.width(text)) / 2.0, first, WHITE);
    }
    lines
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
    font: Res<Font>,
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
            canvas.fill(0.0, 0.0, width, height - BAR, [0.0, 0.0, 0.0, 0.72]);
        } else {
            canvas.backdrop();
            draw_lights(&mut canvas, &lights);
            canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.5]);
        }
        let rest: Vec<String> = menu.rows(&settings, &session, &input).into_iter().skip(CHOICES).flatten().filter_map(|c| if let Cell::Choice(t, _) = c { Some(t) } else { None }).collect();
        let show = Show {
            selected: menu.selected,
            rest: &rest,
            who: mark.clone(),
            idle: rainbow(menu.hue),
            result: has_round.then(|| round.winner()),
            now: real.elapsed_secs(),
            top: if has_round { BAR } else { 0.0 },
        };
        menu.lines = levels::draw(&mut menu.levels, &mut canvas, &atlas, &font, &settings, show);
        if let (Some((slot, name)), Some(line)) = (mark, menu.lines.get(menu.selected)) {
            // On the picture, or on the button below.
            let at = if menu.selected < CHOICES { Vec2::new(line.min.x + 96.0, line.max.y - 60.0) } else { Vec2::new(line.center().x, line.min.y + 26.0) };
            draw_hand(&mut canvas, &font, at, Points::Up, colour(slot), &name, 1.0);
        }
        return;
    }
    if menu.screen == Screen::Players {
        if round.rules.is_none() {
            canvas.backdrop();
            draw_lights(&mut canvas, &lights);
        }
        canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.6]);
        menu.roster.draw(&mut canvas, &atlas, &font, &input, &settings, &menu.party, real.elapsed_secs());
        return;
    }
    let rows = menu.rows(&settings, &session, &input);
    let point = |canvas: &mut Canvas, menu: &Menu| {
        if let (Some((slot, name)), Some(line)) = (&mark, menu.lines.get(menu.selected)) {
            draw_hand(canvas, &font, Vec2::new(line.min.x - 12.0, line.center().y), Points::Right, colour(*slot), name, 1.0);
        }
    };
    if let Some(rules) = &round.rules {
        if rules.level == Level::BoomBoom && !settings.scene {
            draw_lights(&mut canvas, &lights);
        }
        if menu.is_paused() {
            canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.65]);
            menu.lines = draw_table(&mut canvas, &atlas, &font, &rows, None, menu.selected, menu.hue);
            point(&mut canvas, &menu);
        } else if let Some(note) = menu.party.note(round.paused) {
            canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.45]);
            draw_table(&mut canvas, &atlas, &font, &[vec![Cell::Text(note.into())]], None, usize::MAX, 0.0);
        } else if menu.party.is_watching {
            let text = "You play from the next round on.";
            font.draw(&mut canvas, text, (width - font.width(text)) / 2.0, font.height(""), WHITE);
        }
        return;
    }

    canvas.backdrop();
    let below = menu.below(&settings);
    menu.lines = draw_table(&mut canvas, &atlas, &font, &rows, below.as_deref(), menu.selected, menu.hue);
    if matches!(menu.screen, Screen::Main | Screen::Options) {
        // Swells and shrinks to the beat.
        let beat = (time.elapsed().as_millis() % 435) as f32 / 435.0;
        let size = 1.0 - (beat - 0.5).abs() * 0.1;
        let (w, h) = (1265.0 * size, 571.0 * size);
        let at = canvas.corner() + Vec2::new(10.0 + (1265.0 - w) / 2.0, 499.0 + (571.0 - h) / 2.0);
        canvas.whole(Picture::Logo, at.x, at.y, w, h, rainbow(menu.logo_hue));
    }
    draw_lights(&mut canvas, &lights);
    point(&mut canvas, &menu);
}

/// Who has the menus: their slot if they have one, and what to call them.
fn marker(menu: &Menu, input: &Input) -> Option<(Option<usize>, String)> {
    let named = |slot: usize| (Some(slot), format!("Player {}", slot + 1));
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
        for screen in [Screen::Main, Screen::Players, Screen::Options, Screen::Grid, Screen::Graphics, Screen::ItemGuide, Screen::Credits, Screen::Scores, Screen::Pause, Screen::Network, Screen::Lobby, Screen::Levels] {
            for page in 0..GUIDE.len() {
                assert!(!Menu { screen, page, ..default() }.acts().is_empty(), "{screen:?}");
            }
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
                    assert!(menu.chosen_online(act), "{count} games, page {page}");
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
        let shown: Vec<ItemKind> = GUIDE.into_iter().flatten().collect();
        for kind in &ItemKind::ALL[1..] {
            assert_eq!(shown.iter().filter(|k| *k == kind).count(), 1, "{kind:?}");
        }
    }

    #[test]
    fn wraps_like_the_original() {
        let wrapped = wrap(describe(ItemKind::Pizza).1);
        assert_eq!(wrapped, "A small heal that does not destroy your current item.\n Contains no preservatives.");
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
                .add_systems(Update, (input::read, point, online::listen, control, round::play, online::tell).chain());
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
        for screen in [Screen::Network, Screen::Players, Screen::Options, Screen::ItemGuide, Screen::Credits, Screen::Scores] {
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
        p.mouse(3, MouseButton::Left);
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

        // The first one hosts.
        {
            let mut settings = all[0].0.world_mut().resource_mut::<Settings>();
            (settings.veteran, settings.width, settings.height) = (true, 9, 7);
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
        all[1].press(ArrowDown);
        all[1].press(Enter);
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
        let wins = |p: &Player| p.scores().wins;
        wait(&mut all, "wins", |a| a.iter().all(|p| wins(p) == [0, 0, 1, 0, 0, 0, 0, 0]));
        assert_eq!(all[0].settings().scores, Scores::default(), "only counts for now");

        // One leaves, and has to watch when they come back.
        let end_round = |p: &mut Player| {
            p.press(Escape);
            p.press(ArrowDown);
            p.press(ArrowDown);
            p.press(Enter);
        };
        end_round(&mut all[2]);
        assert_eq!((all[2].screen(), all[2].players(), wins(&all[2])), (Screen::Main, 0, [0; 8]));
        let join = |all: &mut [Player; 3], i: usize| {
            all[i].open(Screen::Network);
            wait(all, "game in the list", |a| !a[i].menu().party.games.is_empty());
            all[i].press(ArrowDown);
            all[i].press(Enter);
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
