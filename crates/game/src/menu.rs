//! The menus, laid out as in the original.

use crate::{
    canvas::{Atlas, Canvas, Font, Picture, Rgba, WHITE, rainbow},
    classic::{Look, draw_person, item_frame},
    input::{Input, Press},
    online::{self, Online, Party, parse_address, show_address},
    players::{Control, Source, assign, next},
    round::{Dice, Round},
    settings::{Display, GRIDS, Quality, SIDES, Session, Settings, side},
};
use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*, window::CursorOptions};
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
    /// Takes the place of the main menu while other computers take part.
    Lobby,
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
    /// Goes on without other computers.
    Leave,
    Level,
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
    /// Who controls this player.
    Slot(usize),
    Back,
    PreviousPage,
    NextPage,
    About(ItemKind),
    Visit(&'static str),
}

impl Act {
    /// Left and right change it, and so does choosing it.
    fn is_option(self) -> bool {
        use Act::*;
        matches!(self, Level | Veteran | Movement | Look | Quality | Hdr | Overscan | ShowScores | Display | Width | Height | Slot(_))
    }
    fn is_number(self) -> bool {
        matches!(self, Act::Width | Act::Height)
    }
    fn is_typed(self) -> bool {
        self.is_number() || self == Act::Address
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
    pub party: Party,
    /// Where the lines that can be chosen were last drawn.
    lines: Vec<Rect>,
}

impl Default for Menu {
    fn default() -> Self {
        Menu { screen: Screen::Main, selected: 0, page: 0, hue: 0.0, logo_hue: 0.0, typed: String::new(), party: default(), lines: vec![] }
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
        self.lines.clear();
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
        self.chosen().is_some_and(Act::is_typed)
    }

    fn rows(&self, settings: &Settings, session: &Session, input: &Input) -> Vec<Vec<Cell>> {
        use Cell::*;
        let text = |t: &str| Text(t.into());
        let choice = |t: &str, act| Choice(t.into(), act);
        let back = || Choice(if self.party.is_online() { "Back to Lobby" } else { "Back to Main Menu" }.into(), Act::Back);
        match self.screen {
            Screen::Playing => vec![],
            Screen::Main => {
                let play = format!("Play ({} players)", input.sources.iter().flatten().count());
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
                rows.push(vec![Blank]);
                rows.push(vec![back()]);
                rows
            }
            Screen::Lobby => {
                let party = &self.party;
                let first = match (party.is_host, party.is_in) {
                    (true, _) => format!("Your game at {}", party.address),
                    (false, true) => format!("The game at {}", party.address),
                    (false, false) => format!("Connecting to {} ...", party.address),
                };
                let mut rows = vec![vec![Text(first)], vec![Blank], vec![People(party.seats.clone())], vec![Blank], vec![Blank]];
                rows.push(vec![if party.is_host {
                    Choice(format!("Play ({})", players(party.players())), Act::Play)
                } else {
                    text(if party.is_in { "The host starts the round." } else { "" })
                }]);
                rows.push(vec![choice("Players", Act::Open(Screen::Players))]);
                rows.push(vec![choice("Options", Act::Open(Screen::Options))]);
                rows.push(vec![choice(if party.is_host { "Stop Hosting" } else { "Leave" }, Act::Leave)]);
                rows
            }
            Screen::Players => {
                let name = |s: Source| match s {
                    Source::Keys(k) => k.name().into(),
                    Source::Pad(n) => format!("Gamepad {}", n + 1),
                };
                let line = |i: usize| {
                    let who = match (settings.controls[i], input.sources[i]) {
                        (Control::Auto, Some(source)) => format!("Automatic: {}", name(source)),
                        (Control::Auto, None) => "Automatic: Not Playing".into(),
                        (Control::Nobody, _) => "Not Playing".into(),
                        (Control::Fixed(source), Some(_)) => name(source),
                        (Control::Fixed(source), None) => format!("{} (missing)", name(source)),
                    };
                    vec![Choice(format!("Player {}:   ", i + 1), Act::Slot(i)), Text(who)]
                };
                let mut rows: Vec<_> = (0..MAX_PLAYERS).map(line).collect();
                rows.push(vec![back()]);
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
                    vec![choice("Level Select: ", Act::Level), text(settings.level_name())],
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
                    rows.drain(4..8);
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
                vec![back()],
            ],
            Screen::Scores => {
                let line = |name: &str, now: u32, all: u32| vec![text(name), Text(format!("{now} / {all}"))];
                // Four players as in the original, unless more have won something.
                let most = settings.wins.iter().rposition(|w| *w > 0).map_or(4, |last| (last + 1).max(4));
                let gap = || (most == 4).then(|| vec![Gap, Gap]);
                let mut rows = vec![vec![text("Scores"), text("Session / Overall")]];
                rows.extend(gap());
                rows.extend((0..most).map(|i| line(&format!("Player {}:", i + 1), session.wins[i], settings.wins[i])));
                rows.push(line("Ties:", session.ties, settings.ties));
                rows.extend(gap());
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

    /// The paragraph at the bottom.
    fn below(&self, settings: &Settings) -> Option<String> {
        match (self.screen, self.chosen()?) {
            (Screen::ItemGuide, Act::About(kind)) => Some(wrap(describe(kind).1)),
            (Screen::ItemGuide, _) => Some(String::new()),
            (Screen::Players, _) => Some(
                "Choose a player, then press the bomb button of the\ngamepad or keys to use. Left and right change it too.".into(),
            ),
            (Screen::Network, act) => Some(match (&self.party.trouble, act) {
                (Some(trouble), _) => trouble.clone(),
                (None, Act::Address) => "Type the address that the host sees in the lobby,\nthen press Enter.".into(),
                (None, _) if self.party.games.is_empty() => "Looking for games on this network...".into(),
                _ => String::new(),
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
        let rows = self.rows(&Settings::default(), &Session::default(), &Input::default());
        rows.into_iter().flatten().filter_map(|c| if let Cell::Choice(_, act) = c { Some(act) } else { None }).collect()
    }
}

fn players(n: usize) -> String {
    if n == 1 { "1 player".into() } else { format!("{n} players") }
}

fn type_address(menu: &mut Menu, c: char) {
    menu.party.trouble = None;
    if menu.typed.len() < "255.255.255.255:65535".len() {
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

/// Changes an option. Everything but the overscan setting goes round in circles.
fn adjust(settings: &mut Settings, act: Act, up: bool) {
    match act {
        Act::Level => {
            // Random comes before the first level.
            let places = Level::ALL.len() + 1;
            let now = settings.level.map_or(0, |l| l + 1);
            let next = (now + if up { 1 } else { places - 1 }) % places;
            settings.level = next.checked_sub(1);
        }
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
        let players = online::arrange(host, input, settings);
        if players < 2 {
            // Everybody else has left.
            host.end();
            round.rules = None;
            menu.open(Screen::Lobby);
            return;
        }
        let (config, seed) = Round::plan(settings, players, dice);
        round.begin(config, seed, host.start(config, seed));
        menu.open(Screen::Playing);
        return;
    }
    input.find_sources(settings);
    if input.sources.iter().flatten().count() < 2 {
        menu.open(Screen::Players);
    } else {
        round.start(settings, &input.sources, dice);
        menu.open(Screen::Playing);
    }
}

/// Lets the mouse choose lines.
pub fn point(
    mut menu: ResMut<Menu>,
    mut input: ResMut<Input>,
    canvas: Res<Canvas>,
    buttons: Res<ButtonInput<MouseButton>>,
    wheel: Res<AccumulatedMouseScroll>,
    window: Single<(&Window, &mut CursorOptions)>,
    round: Res<Round>,
    mut last: Local<Option<Vec2>>,
) {
    let (window, mut cursor) = window.into_inner();
    let over = round.is_over();
    let visible = !menu.is_playing() || over;
    if cursor.visible != visible {
        cursor.visible = visible;
    }
    let now = window.physical_cursor_position();
    let moved = now != *last;
    *last = now;
    let Some(now) = now else { return };
    if menu.is_playing() {
        if buttons.just_pressed(MouseButton::Left) {
            input.presses.push(Press::Click);
        }
        return;
    }
    let at = canvas.point_at(now, window.physical_size().as_vec2());
    let Some(line) = menu.lines.iter().position(|l| l.contains(at)) else { return };
    let (left, right) = (buttons.just_pressed(MouseButton::Left), buttons.just_pressed(MouseButton::Right));
    let scrolled = wheel.delta.y != 0.0;
    // A mouse that lies still must not get in the way of the keyboard.
    if (moved || left || right || scrolled) && menu.selected != line {
        finish_typing(&mut menu, None);
        menu.selected = line;
    }
    if left {
        input.presses.push(Press::Click);
    }
    if right {
        input.presses.push(Press::RightClick);
    }
    if scrolled {
        input.presses.push(Press::Wheel(wheel.delta.y > 0.0));
    }
}

/// Takes over the number typed so far, if any. Without settings it is dropped.
fn finish_typing(menu: &mut Menu, settings: Option<&mut Settings>) -> bool {
    let typed = std::mem::take(&mut menu.typed);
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
    mut session: ResMut<Session>,
    mut dice: ResMut<Dice>,
    mut input: ResMut<Input>,
    mut online: ResMut<Online>,
    mut exit: MessageWriter<AppExit>,
) {
    if online.host().is_some_and(|h| h.is_next_wanted()) && menu.is_playing() && round.is_over() {
        round.end(&mut settings, &mut session, true);
        begin(&mut menu, &mut round, &settings, &mut input, &mut dice, &mut online);
    }
    for press in std::mem::take(&mut input.presses) {
        if menu.is_playing() {
            let Some(rules) = &round.rules else { continue };
            // Between rounds the losers' menu buttons, Enter or a click start the next one.
            let next = round.is_over()
                && match press {
                    Press::Enter | Press::Click => true,
                    Press::Menu(Some(slot)) => {
                        let player = match online.guest() {
                            Some(guest) => {
                                let person = input.sources[..slot].iter().flatten().count();
                                guest.game().and_then(|g| g.yours(person))
                            }
                            None => round.slots.iter().position(|s| *s == slot),
                        };
                        player.is_some_and(|i| !rules.players[i].is_alive())
                    }
                    _ => false,
                };
            if next {
                if let Some(guest) = online.guest() {
                    guest.ask_for_next();
                    continue;
                }
                round.end(&mut settings, &mut session, online.is_hosting());
                begin(&mut menu, &mut round, &settings, &mut input, &mut dice, &mut online);
            } else if matches!(press, Press::Menu(who) if who.is_none() || !round.is_over()) {
                menu.open(Screen::Pause);
            }
            continue;
        }

        // Presses made for a menu must not also drop a bomb when it closes.
        input.players = default();
        let acts = menu.acts();
        let chosen = acts[menu.selected.min(acts.len() - 1)];
        match press {
            Press::Digit(d) if chosen.is_number() => {
                if menu.typed.len() < 2 {
                    menu.typed.push((b'0' + d) as char);
                }
                continue;
            }
            Press::Digit(d) if chosen == Act::Address => {
                type_address(&mut menu, (b'0' + d) as char);
                continue;
            }
            Press::Mark(c) => {
                if chosen == Act::Address {
                    type_address(&mut menu, c);
                }
                continue;
            }
            Press::Erase => {
                if chosen == Act::Address && menu.typed.is_empty() {
                    menu.typed = settings.address.clone();
                }
                menu.typed.pop();
                continue;
            }
            _ => {}
        }
        // Any other press ends typing, and choosing the line does no more than that.
        let typed = finish_typing(&mut menu, Some(&mut settings));
        let choosing = matches!(press, Press::Bomb(_) | Press::Item(_) | Press::Enter | Press::Click | Press::RightClick);
        if typed && choosing {
            continue;
        }

        let mut change = |up: bool| match chosen {
            Act::Slot(i) => {
                let control = next(&settings.controls, i, &input.connected, up);
                assign(&mut settings.controls, i, control);
                settings.save();
            }
            _ => adjust(&mut settings, chosen, up),
        };
        match press {
            Press::Move(Dir::Down) => menu.selected = (menu.selected + 1) % acts.len(),
            Press::Move(Dir::Up) => menu.selected = (menu.selected + acts.len() - 1) % acts.len(),
            Press::Move(dir) => change(dir == Dir::Right),
            Press::Wheel(up) => change(up),
            Press::Digit(_) | Press::Erase | Press::Mark(_) => {}
            Press::Menu(_) => {
                if menu.screen != menu.home() {
                    menu.back();
                }
            }
            // On the players' screen the bomb button says "me", and the item button "nobody".
            Press::Bomb(source) if matches!(chosen, Act::Slot(_)) => {
                let Act::Slot(i) = chosen else { continue };
                assign(&mut settings.controls, i, Control::Fixed(source));
                settings.save();
            }
            Press::Item(_) if matches!(chosen, Act::Slot(_)) => {
                let Act::Slot(i) = chosen else { continue };
                settings.controls[i] = Control::Nobody;
                settings.save();
            }
            Press::Item(_) | Press::RightClick if chosen.is_option() => change(false),
            Press::Bomb(_) | Press::Enter | Press::Click if chosen.is_option() => change(true),
            Press::RightClick => {}
            Press::Bomb(_) | Press::Enter | Press::Click | Press::Item(_) => match chosen {
                Act::Play => begin(&mut menu, &mut round, &settings, &mut input, &mut dice, &mut online),
                Act::Host => {
                    if online.open(&mut menu.party, &mut session) {
                        input.set_online(true, &settings);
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
                    input.set_online(true, &settings);
                    let people = input.sources.iter().flatten().count();
                    if online.join(address, people, &mut menu.party, &mut session) {
                        menu.open(Screen::Lobby);
                    } else {
                        input.set_online(false, &settings);
                    }
                }
                Act::Leave => {
                    online.leave(&mut menu.party, &mut session);
                    menu.open(Screen::Main);
                }
                Act::Open(screen) => {
                    menu.party.trouble = None;
                    menu.open(screen);
                }
                Act::Back | Act::Resume => menu.back(),
                Act::Exit => {
                    exit.write(AppExit::Success);
                }
                Act::EndGame if online.guest().is_some() => {
                    online.leave(&mut menu.party, &mut session);
                    round.rules = None;
                    menu.open(Screen::Main);
                }
                Act::EndGame => {
                    round.end(&mut settings, &mut session, online.is_hosting());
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
    let mut widths = [0f32; 2];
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
    let left = (canvas.size.x - widths[0] - widths[1]) / 2.0;
    let mut lines = vec![];
    let grey = [0.5, 0.5, 0.5, 1.0];
    let mut choice = 0;
    for row in rows {
        let middle = top - row_height / 2.0;
        for (column, cell) in row.iter().enumerate() {
            let start = left + if column == 1 { widths[0] } else { 0.0 };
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
                    lines.push(Rect::new(start, top - row_height, end, top));
                    if let Act::Slot(slot) = act {
                        let size = Vec2::splat(80.0);
                        draw_person(canvas, atlas, Look::posing(*slot), Vec2::new(start - 100.0, middle - 40.0), size);
                    }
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
    session: Res<Session>,
    input: Res<Input>,
    lights: Res<Lights>,
    atlas: Res<Atlas>,
    font: Res<Font>,
    time: Res<Time>,
) {
    canvas.zoom_out = 1.0 + 0.005 * settings.overscan as f32;
    let delta = time.delta_secs().min(1.0 / 30.0);
    menu.hue = (menu.hue + delta / 2.0).fract();
    menu.logo_hue = (menu.logo_hue + delta).fract();

    let rows = menu.rows(&settings, &session, &input);
    let Vec2 { x: width, y: height } = canvas.size;
    if let Some(rules) = &round.rules {
        if rules.level == Level::BoomBoom && !settings.scene {
            draw_lights(&mut canvas, &lights);
        }
        if menu.is_paused() {
            canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.65]);
            menu.lines = draw_table(&mut canvas, &atlas, &font, &rows, None, menu.selected, menu.hue);
        } else if let Some(note) = menu.party.note(round.paused) {
            canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.45]);
            draw_table(&mut canvas, &atlas, &font, &[vec![Cell::Text(note.into())]], None, usize::MAX, 0.0);
        } else if round.is_over() {
            canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.45]);
            let message = ["Dead players may start the next round", "by pressing the menu button..."];
            let rows = message.map(|t| vec![Cell::Text(t.into())]);
            draw_table(&mut canvas, &atlas, &font, &rows, None, usize::MAX, 0.0);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_has_something_to_choose() {
        for screen in [Screen::Main, Screen::Players, Screen::Options, Screen::Grid, Screen::Graphics, Screen::ItemGuide, Screen::Credits, Screen::Scores, Screen::Pause, Screen::Network, Screen::Lobby] {
            for page in 0..GUIDE.len() {
                assert!(!Menu { screen, page, ..default() }.acts().is_empty(), "{screen:?}");
            }
        }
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

    use crate::{input, round};
    use KeyCode::*;
    use bevy::input::{InputPlugin, gamepad::*};

    struct Player(App);

    impl Player {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, InputPlugin))
                .init_resource::<Settings>()
                .init_resource::<Session>()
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
        p.open(Screen::Options);
        for (key, level) in [(ArrowRight, Some(0)), (ArrowLeft, None), (ArrowLeft, Some(6)), (KeyE, Some(5)), (KeyQ, Some(6))] {
            p.press(key);
            assert_eq!(p.settings().level, level);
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
        p.mouse(2, MouseButton::Left);
        assert_eq!(p.screen(), Screen::Players);
        p.mouse(3, MouseButton::Left);
        assert_eq!(p.settings().controls[3], Control::Nobody);
        p.mouse(3, MouseButton::Right);
        assert_eq!(p.settings().controls[3], Control::Auto);
        p.mouse(MAX_PLAYERS, MouseButton::Left);
        assert_eq!(p.screen(), Screen::Main);
        p.mouse(0, MouseButton::Right);
        assert_eq!(p.screen(), Screen::Main);
        p.mouse(0, MouseButton::Left);
        assert_eq!(p.screen(), Screen::Playing);
    }

    #[test]
    fn rounds_are_won_counted_and_restarted() {
        let mut p = Player::new();
        p.press(Enter);
        assert_eq!((p.screen(), p.players()), (Screen::Playing, 2));
        p.press(Escape);
        assert_eq!(p.screen(), Screen::Pause);
        p.press(Escape);
        assert_eq!(p.screen(), Screen::Playing);
        // Only the loser's menu button starts the next round.
        p.kill(1);
        p.press(KeyR);
        assert_eq!(p.0.world().resource::<Session>().wins[..2], [0, 0]);
        p.press(NumpadAdd);
        assert_eq!(p.0.world().resource::<Session>().wins[..2], [1, 0]);
        assert!(!p.0.world().resource::<Round>().rules.as_ref().unwrap().is_over());
        // An unfinished round does not count.
        p.press(Escape);
        p.press(ArrowUp);
        p.press(Enter);
        assert_eq!((p.screen(), p.players()), (Screen::Main, 0));
        assert_eq!(p.settings().wins[..2], [1, 0]);
    }

    #[test]
    fn movement_can_be_changed_during_a_round() {
        let mut p = Player::new();
        p.press(Enter);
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
        p.open(Screen::Players);
        // Slot 3 for WASD and slot 6 for IJKL. The others are left out.
        for (slot, key) in [(2, KeyQ), (5, KeyU)] {
            p.0.world_mut().resource_mut::<Menu>().selected = slot;
            p.press(key);
        }
        p.press(Escape);
        p.press(ArrowUp);
        p.press(ArrowUp);
        p.press(Enter);
        assert_eq!((p.players(), &p.0.world().resource::<Round>().slots), (2, &vec![2, 5]));
        p.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyU);
        p.0.world_mut().run_system_cached(input::read).unwrap();
        assert!(p.0.world().resource::<Input>().players[5].bomb);
        p.kill(0);
        p.press(KeyR);
        assert_eq!(p.settings().wins, [0, 0, 0, 0, 0, 1, 0, 0]);
    }

    /// Three computers, really connected, but all inside this one. In one test, because they share the ports.
    #[test]
    fn plays_with_other_computers() {
        let mut all = [Player::new(), Player::new(), Player::new()];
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
        let checksum = |p: &Player| p.0.world().resource::<Round>().rules.as_ref().map(|r| r.level);

        // The first one hosts.
        {
            let mut settings = all[0].0.world_mut().resource_mut::<Settings>();
            (settings.veteran, settings.width, settings.height) = (true, 9, 7);
        }
        all[0].press(ArrowDown);
        all[0].press(Enter);
        assert_eq!(all[0].screen(), Screen::Network);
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

        // Two stay with their bombs. The host is told that one of them wants the next round.
        all[0].act(KeyQ);
        all[1].act(KeyQ);
        wait(&mut all, "winner", |a| a.iter().all(|p| p.0.world().resource::<Round>().is_over()));
        let number = |p: &Player| p.0.world().resource::<Round>().number;
        let rounds = number(&all[0]);
        all[2].press(KeyR);
        assert_eq!(all[2].screen(), Screen::Playing, "the winner's button does nothing");
        all[1].press(KeyR);
        wait(&mut all, "next round", |a| number(&a[0]) == rounds + 1 && a.iter().all(|p| !p.0.world().resource::<Round>().is_over()));
        let wins = |p: &Player| p.0.world().resource::<Session>().wins;
        wait(&mut all, "wins", |a| a.iter().all(|p| wins(p) == [0, 0, 1, 0, 0, 0, 0, 0]));
        assert_eq!(all[0].settings().wins, [0; 8], "only counts for now");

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
        assert_eq!((all[0].screen(), all[0].0.world().resource::<Session>().wins), (Screen::Main, [0; 8]));
        wait(&mut all, "goodbye", |a| a[1..].iter().all(|p| p.screen() == Screen::Network));
        assert!(all[1..].iter().all(|p| p.menu().party.trouble.as_deref() == Some("The host has left.")));
    }

    #[test]
    fn nobody_plays_alone() {
        let mut p = Player::new();
        p.0.world_mut().resource_mut::<Settings>().controls[1..].fill(Control::Nobody);
        p.press(Enter);
        assert_eq!((p.screen(), p.players()), (Screen::Players, 0));
    }

    #[test]
    fn gamepads_join_with_their_first_press() {
        let mut p = Player::new();
        let _keyboard_in_disguise = p.plug_in();
        let pads: [Entity; 8] = std::array::from_fn(|_| p.plug_in());
        assert_eq!(p.0.world().resource::<Input>().connected, [false; 8]);
        for pad in pads {
            p.push(pad, GamepadButton::South);
        }
        assert_eq!((p.screen(), p.0.world().resource::<Input>().connected), (Screen::Main, [true; 8]));
        p.push(pads[0], GamepadButton::South);
        assert_eq!((p.screen(), p.players()), (Screen::Playing, 8));
        p.push(pads[7], GamepadButton::Start);
        assert_eq!(p.screen(), Screen::Pause);
    }

    #[test]
    fn a_gamepad_can_take_any_slot() {
        let mut p = Player::new();
        let pads = [p.plug_in(), p.plug_in()];
        p.open(Screen::Players);
        // The first press joins and takes the selected slot at once.
        for (slot, pad) in [(4, pads[0]), (0, pads[1])] {
            p.0.world_mut().resource_mut::<Menu>().selected = slot;
            p.push(pad, GamepadButton::South);
            assert_eq!(p.0.world().resource::<Settings>().controls[slot], Control::Fixed(Source::Pad(4 - slot.max(3))));
        }
        p.push(pads[1], GamepadButton::West);
        assert_eq!(p.settings().controls[0], Control::Nobody);
    }
}
