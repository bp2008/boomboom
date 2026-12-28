//! The screens for playing with other computers: finding games on this network and on the internet, hosting one,
//! and the lobby where everybody waits. Each is a list of widgets that depends on what there is to show, and
//! the mouse, the keyboard and gamepads all work with the same list. How they look is in ui.rs.

use crate::{
    canvas::{Atlas, Canvas, Fonts, WHITE, rainbow},
    classic::{Look as Person, draw_person},
    clipboard,
    field::TextField,
    input::{Input, Press},
    lan::{self, parse_address, show_address},
    menu::{Menu, Screen, prepare},
    online::{Latency, Online, Party, Trouble, bits, place_of},
    players::{Hand, Source},
    pointers::{Points, colour, draw_hand},
    relays::{Lookup, find_computer, is_server},
    round::call,
    settings::{MOST_RELAYS, Scores, Settings},
    ui::{self, DIM, Entry, FAINT, Look, PALE, SMALL, State, TEXT, TINY, Tone, WARN, Widget, Writing, button, widget, write},
};
use bevy::prelude::*;
use boomboom_net::{
    LONGEST_PASSWORD, NOBODY, PORT, is_password, random_password,
    relay::{Name, random_name, show_name},
};
use boomboom_rules::{Dir, MAX_PLAYERS};
use std::net::{IpAddr, SocketAddr, SocketAddrV6};

/// Where a game is.
#[derive(Clone, PartialEq, Debug)]
pub enum Target {
    /// And the address of this computer to go there from, if that matters.
    Direct { to: SocketAddr, own: Option<SocketAddr> },
    /// The number of a game on the server.
    Relay(u32),
}

/// Everything that can be chosen on these screens.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Id {
    // --- Finding games ---
    LocalTab,
    OnlineTab,
    Host,
    Filter,
    Game(u64),
    /// The ways to that game.
    Ways(u64),
    ByAddress,
    Advanced,
    Bar,
    Back,
    // --- Hosting ---
    NewName,
    Locked,
    Password,
    NewPassword,
    Adapters,
    ChangeRelay,
    Start,
    // --- The lobby ---
    Play,
    Players,
    Options,
    Leave,
    ChangePassword,
    AllAddresses,
    // --- Adapters and relays ---
    Adapter(usize),
    Copy(usize, usize),
    Relay(usize),
    Remove(usize),
    NewRelay,
    Add,
    // --- Messages on top of all that ---
    Secret,
    Address,
    Join,
    Cancel,
    Way(usize),
    Save,
    NoPassword,
    // --- Letters for those without a keyboard ---
    Key(char),
    Erase,
    Done,
}

impl Id {
    fn is_field(self) -> bool {
        matches!(self, Id::Filter | Id::Password | Id::NewRelay | Id::Secret | Id::Address)
    }
    /// Lines of the list, which can be further up or down than what is seen.
    fn is_line(self) -> bool {
        matches!(self, Id::Game(_) | Id::Adapter(_) | Id::Copy(..))
    }
}

/// Something on top of a screen that has to be answered first.
#[derive(Clone, PartialEq, Debug)]
enum Dialog {
    /// What the game is called, and whether there was a wrong password already.
    Password { game: String, is_wrong: bool },
    Address { is_wrong: bool },
    /// How to get to this game.
    Ways(u64),
    Joining,
    Message(String),
    /// That of the own game.
    ChangePassword,
}

/// A game that somebody wants to join.
struct Attempt {
    /// To know it again.
    key: u64,
    name: String,
    /// Not known yet while somebody looks for the computer of that name.
    target: Option<Target>,
    password: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Text(Id),
    /// How far from its middle somebody holds the bar.
    Bar(f32),
}

pub struct Lounge {
    focus: Id,
    /// Before the dialog came up, and before the letters did.
    focus_below: Id,
    /// Letters go into the text field that has the focus.
    is_editing: bool,
    /// Somebody moves around without the mouse, and has to see where they are.
    has_ring: bool,
    /// Who did something last.
    hand: Hand,
    dialog: Option<Dialog>,
    /// The field that letters on the screen are for.
    letters: Option<Id>,
    filter: TextField,
    password: TextField,
    secret: TextField,
    address: TextField,
    new_relay: TextField,
    /// When there was something typed or moved in a field last.
    typed: f32,
    /// What our next game is called.
    name: Name,
    /// The first line of the list that is seen.
    first: usize,
    mouse: Option<Vec2>,
    drag: Option<Drag>,
    clicked: (f32, Vec2),
    /// Where the letters of every field are, as they were drawn last: the first of them, and the place of each.
    places: Vec<(Id, usize, Vec<f32>)>,
    attempt: Option<Attempt>,
    lookup: Option<Lookup>,
    /// Where the screens for adapters and relays lead back to.
    came_from: Screen,
    copied: Option<(Id, f32)>,
    /// What is wrong with what was typed.
    note: Option<&'static str>,
}

fn is_plain(c: char) -> bool {
    !c.is_control()
}
fn is_of_address(c: char) -> bool {
    c.is_ascii_alphanumeric() || ".:-_[]%".contains(c)
}

impl Default for Lounge {
    fn default() -> Self {
        Lounge {
            focus: Id::Host,
            focus_below: Id::Host,
            is_editing: false,
            has_ring: true,
            hand: Hand::Desk,
            dialog: None,
            letters: None,
            filter: TextField::new(40, is_plain),
            password: TextField::new(LONGEST_PASSWORD, is_plain),
            secret: TextField::new(LONGEST_PASSWORD, is_plain),
            address: TextField::new(70, is_of_address),
            new_relay: TextField::new(70, is_of_address),
            typed: 0.0,
            name: random_name(),
            first: 0,
            mouse: None,
            drag: None,
            clicked: (f32::MIN, Vec2::ZERO),
            places: vec![],
            attempt: None,
            lookup: None,
            came_from: Screen::Network,
            copied: None,
            note: None,
        }
    }
}

// --- What is where -------------------------------------------------------------------------------

/// From the left, from the bottom, and how large.
const fn at(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect { min: Vec2::new(x, y), max: Vec2::new(x + width, y + height) }
}

const FIND: Rect = at(260.0, 150.0, 1400.0, 740.0);
const GAMES: Rect = at(290.0, 246.0, 1310.0, 496.0);
const GAME_LINES: usize = 8;

const HOSTING: Rect = at(460.0, 170.0, 1000.0, 770.0);

const LOBBY: Rect = at(260.0, 650.0, 1400.0, 290.0);
const PEOPLE: Rect = at(260.0, 340.0, 1400.0, 290.0);

const ADAPTERS: Rect = at(360.0, 150.0, 1200.0, 790.0);
const ADAPTER_LIST: Rect = at(400.0, 190.0, 1090.0, 620.0);
const ADAPTER_LINES: usize = 11;

const RELAYS: Rect = at(360.0, 170.0, 1200.0, 770.0);

/// How many ways fit into the message about them.
const MOST_WAYS: usize = 6;

const LETTERS: Rect = at(440.0, 150.0, 1040.0, 720.0);
const LETTER_KEYS: &str = "1234567890qwertyuiopasdfghjkl-zxcvbnm.:_";

/// One of the lines of a list, with a little room below each.
fn line(list: Rect, lines: usize, i: usize) -> Rect {
    let height = list.height() / lines as f32;
    at(list.min.x, (list.max.y - height * (i + 1) as f32).round() + 6.0, list.width(), height.round() - 6.0)
}
fn bar(list: Rect) -> Rect {
    at(list.max.x + 14.0, list.min.y + 6.0, 14.0, list.height() - 6.0)
}

fn dialog_area(dialog: &Dialog, ways: usize) -> Rect {
    let height = match dialog {
        Dialog::Ways(_) => 290.0 + 66.0 * (ways + 1) as f32,
        Dialog::Joining | Dialog::Message(_) => 300.0,
        _ => 390.0,
    };
    let width = if matches!(dialog, Dialog::Ways(_)) { 1160.0 } else { 860.0 };
    Rect::from_center_size(Vec2::new(960.0, 560.0), Vec2::new(width, height))
}

/// One of the games in the list, wherever it is.
struct Shown {
    key: u64,
    target: Target,
    entry: Entry,
    has_ways: bool,
}

enum Line {
    Adapter(usize),
    Address(usize, usize),
}

fn adapter_lines(party: &Party) -> Vec<Line> {
    party.adapters.iter().enumerate().flat_map(|(i, a)| std::iter::once(Line::Adapter(i)).chain((0..a.addresses.len()).map(move |k| Line::Address(i, k)))).collect()
}

fn of_way(way: &lan::Way) -> Target {
    let own = match (way.own, way.to) {
        // Such an address only counts together with its adapter.
        (IpAddr::V6(ip), SocketAddr::V6(to)) if ip.is_unicast_link_local() => SocketAddrV6::new(ip, 0, 0, to.scope_id()).into(),
        (ip, _) => (ip, 0).into(),
    };
    Target::Direct { to: way.to, own: Some(own) }
}

fn state(same_version: bool, has_room: bool, is_playing: bool) -> &'static str {
    match (same_version, has_room, is_playing) {
        (false, ..) => "Other Version",
        (_, false, _) => "Full",
        (.., true) => "Playing",
        _ => "In Lobby",
    }
}

impl Lounge {
    /// All games, or those that somebody looks for by name.
    fn games(&self, party: &Party, settings: &Settings) -> Vec<Shown> {
        let filter = self.filter.text();
        let players = |n: u8| format!("{n} / {MAX_PLAYERS}");
        let mut all: Vec<Shown> = if settings.is_online_tab {
            let here = party.relay.ping;
            let listed = party.listed.iter().map(|g| Shown {
                key: g.id as u64,
                target: Target::Relay(g.id),
                entry: Entry {
                    name: show_name(g.name),
                    is_locked: g.status.is_locked,
                    address: None,
                    players: players(g.status.players),
                    state: state(true, g.status.has_room, g.status.is_playing),
                    is_open: g.status.has_room,
                    // All the way: to the server, and from there to the host.
                    ping: here.filter(|_| g.status.ping > 0).map(|p| p + g.status.ping as f64 / 10_000.0),
                },
                has_ways: false,
            });
            listed.collect()
        } else {
            let found = party.games.iter().map(|g| {
                let (f, way) = (&g.found, g.way());
                Shown {
                    key: g.host,
                    target: of_way(way),
                    entry: Entry {
                        // Older versions don't say.
                        name: if f.host == 0 { "BoomBoom".into() } else { show_name(f.name) },
                        is_locked: f.is_locked,
                        address: Some(show_address(way.to)),
                        players: players(f.players),
                        state: state(f.same_version, f.has_room || !f.same_version, f.playing),
                        is_open: f.same_version && f.has_room,
                        ping: way.ping,
                    },
                    has_ways: g.routes.len() > 1,
                }
            });
            found.collect()
        };
        all.retain(|g| ui::matches(&filter, &g.entry.name));
        all
    }

    /// How many lines the list of this screen has, and how many of them are seen at once.
    fn list(&self, screen: Screen, party: &Party, settings: &Settings) -> (usize, usize) {
        match screen {
            Screen::Network => (self.games(party, settings).len(), GAME_LINES),
            Screen::Adapters => (adapter_lines(party).len(), ADAPTER_LINES),
            _ => (0, 1),
        }
    }

    /// What can be used now: what is on top.
    fn widgets(&self, screen: Screen, party: &Party, settings: &Settings) -> Vec<Widget<Id>> {
        if self.letters.is_some() {
            self.letter_keys()
        } else if let Some(dialog) = &self.dialog {
            self.dialog(dialog, party)
        } else {
            self.page(screen, party, settings)
        }
    }

    fn page(&self, screen: Screen, party: &Party, settings: &Settings) -> Vec<Widget<Id>> {
        use Tone::{Danger, Main, Plain};
        let field = |id, area, hint| widget(id, area, Look::Field { hint, is_search: false });
        let mut all = vec![];
        match screen {
            Screen::Network => {
                let is_online = settings.is_online_tab;
                all.push(widget(Id::LocalTab, at(614.0, 906.0, 340.0, 66.0), Look::Tab { text: "Local Network", is_on: !is_online }));
                all.push(widget(Id::OnlineTab, at(966.0, 906.0, 340.0, 66.0), Look::Tab { text: "Online Games", is_on: is_online }));
                all.push(button(Id::Host, at(290.0, 800.0, 360.0, 66.0), "Host a Game", Main));
                all.push(widget(Id::Filter, at(1090.0, 800.0, 540.0, 66.0), Look::Field { hint: "Filter by name", is_search: true }));
                let games = self.games(party, settings);
                if games.len() > GAME_LINES {
                    all.push(widget(Id::Bar, bar(GAMES), Look::Bar { all: games.len(), first: self.first, seen: GAME_LINES }));
                }
                for (i, game) in games.into_iter().skip(self.first).take(GAME_LINES).enumerate() {
                    let area = line(GAMES, GAME_LINES, i);
                    if !is_online {
                        let (row, ways) = (at(area.min.x, area.min.y, 1200.0, area.height()), at(area.max.x - 104.0, area.min.y + 5.0, 104.0, area.height() - 10.0));
                        all.push(widget(Id::Game(game.key), row, Look::Entry(game.entry)));
                        if game.has_ways {
                            all.push(button(Id::Ways(game.key), ways, "Route", Plain));
                        }
                    } else {
                        all.push(widget(Id::Game(game.key), area, Look::Entry(game.entry)));
                    }
                }
                let lower = at(260.0, 56.0, 380.0, 66.0);
                all.push(if is_online { button(Id::Advanced, lower, "Advanced Options", Plain) } else { button(Id::ByAddress, lower, "Join by Address", Plain) });
                all.push(button(Id::Back, at(1400.0, 56.0, 260.0, 66.0), "Back", Plain));
            }
            Screen::Hosting => {
                all.push(button(Id::NewName, at(1160.0, 800.0, 260.0, 62.0), "New Name", Plain));
                all.push(widget(Id::Locked, at(500.0, 654.0, 920.0, 66.0), Look::Switch { text: "Require a Password".into(), note: "", is_on: settings.is_locked }));
                all.push(field(Id::Password, at(500.0, 540.0, 640.0, 66.0), "Type a password").off(!settings.is_locked));
                all.push(button(Id::NewPassword, at(1160.0, 540.0, 260.0, 66.0), "New Password", Plain).off(!settings.is_locked));
                let more = at(1160.0, 376.0, 260.0, 62.0);
                all.push(if settings.is_online_tab { button(Id::ChangeRelay, more, "Change", Plain) } else { button(Id::Adapters, more, "Choose", Plain) });
                let is_ready = !settings.is_locked || is_password(&settings.password);
                all.push(button(Id::Start, at(500.0, 206.0, 600.0, 76.0), "Start Hosting", Main).off(!is_ready));
                all.push(button(Id::Back, at(1120.0, 206.0, 300.0, 76.0), "Cancel", Plain));
            }
            Screen::Lobby => {
                if party.is_host {
                    all.push(button(Id::ChangePassword, at(760.0, 764.0, 300.0, 52.0), if settings.host_password().is_some() { "Change" } else { "Add a Password" }, Plain));
                    all.push(button(Id::AllAddresses, at(1220.0, 764.0, 300.0, 52.0), "All Addresses", Plain));
                    all.push(button(Id::Play, at(260.0, 226.0, 440.0, 80.0), "Play", if party.players() > 1 { Main } else { Plain }));
                }
                for (i, (id, text, tone)) in [(Id::Players, "Players", Plain), (Id::Options, "Options", Plain), (Id::Leave, if party.is_host { "Stop Hosting" } else { "Leave Game" }, Danger)].into_iter().enumerate() {
                    let left = if party.is_host { 716.0 } else { 496.0 };
                    all.push(button(id, at(left + 318.0 * i as f32, 226.0, 308.0, 80.0), text, tone));
                }
            }
            Screen::Adapters => {
                let lines = adapter_lines(party);
                if lines.len() > ADAPTER_LINES {
                    all.push(widget(Id::Bar, bar(ADAPTER_LIST), Look::Bar { all: lines.len(), first: self.first, seen: ADAPTER_LINES }));
                }
                for (i, l) in lines.iter().skip(self.first).take(ADAPTER_LINES).enumerate() {
                    let area = line(ADAPTER_LIST, ADAPTER_LINES, i);
                    all.push(match *l {
                        Line::Adapter(i) => {
                            let a = &party.adapters[i];
                            let note = if a.has_gateway { "Default Gateway" } else { "" };
                            widget(Id::Adapter(i), area, Look::Switch { text: a.name.clone(), note, is_on: !settings.adapters_off.contains(&a.key) })
                        }
                        Line::Address(i, k) => {
                            let (a, id) = (&party.adapters[i], Id::Copy(i, k));
                            let look = Look::Copy { text: self.address_of(party, i, k), is_copied: self.copied.is_some_and(|c| c.0 == id) };
                            widget(id, area, look).off(settings.adapters_off.contains(&a.key))
                        }
                    });
                }
                all.push(button(Id::Back, at(830.0, 56.0, 260.0, 66.0), "Back", Plain));
            }
            Screen::Relays => {
                for (i, server) in std::iter::once("").chain(settings.relays.iter().map(String::as_str)).enumerate() {
                    let area = at(400.0, 708.0 - 72.0 * i as f32, 1120.0, 64.0);
                    let health = party.relays.get(i).copied().unwrap_or_default();
                    let text = if i == 0 { crate::settings::DEFAULT_RELAY } else { server };
                    let look = Look::Choice { text: text.into(), note: String::new(), is_on: settings.server == server, ping: health.ping, trouble: health.trouble };
                    let wide = if i == 0 { area } else { at(area.min.x, area.min.y, 940.0, area.height()) };
                    all.push(widget(Id::Relay(i), wide, look));
                    if i > 0 {
                        all.push(button(Id::Remove(i), at(1360.0, area.min.y + 4.0, 160.0, 56.0), "Remove", Plain));
                    }
                }
                let is_full = settings.relays.len() >= MOST_RELAYS;
                all.push(field(Id::NewRelay, at(400.0, 228.0, 920.0, 66.0), "Address, such as play.example.com").off(is_full));
                all.push(button(Id::Add, at(1340.0, 228.0, 180.0, 66.0), "Add", Plain).off(is_full));
                all.push(button(Id::Back, at(830.0, 56.0, 260.0, 66.0), "Back", Plain));
            }
            _ => {}
        }
        all
    }

    fn dialog(&self, dialog: &Dialog, party: &Party) -> Vec<Widget<Id>> {
        use Tone::{Main, Plain};
        let ways = if let Dialog::Ways(host) = dialog { party.games.iter().find(|g| g.host == *host) } else { None };
        let area = dialog_area(dialog, ways.map_or(0, |g| g.routes.len().min(MOST_WAYS)));
        let (left, right, low) = (area.min.x + 40.0, area.max.x - 40.0, area.min.y + 36.0);
        let wide = right - left;
        let field = |id, hint| widget(id, at(left, low + 146.0, wide, 68.0), Look::Field { hint, is_search: false });
        let half = (wide - 20.0) / 2.0;
        let (first, second) = (at(left, low, half, 70.0), at(right - half, low, half, 70.0));
        match dialog {
            Dialog::Password { .. } => vec![
                field(Id::Secret, "Password"),
                button(Id::Join, first, "Join", Main).off(!is_password(&self.secret.text())),
                button(Id::Cancel, second, "Cancel", Plain),
            ],
            Dialog::Address { .. } => vec![
                field(Id::Address, "Such as 192.168.1.5"),
                button(Id::Join, first, "Join", Main).off(self.address.is_empty()),
                button(Id::Cancel, second, "Cancel", Plain),
            ],
            Dialog::ChangePassword => {
                let third = (wide - 40.0) / 3.0;
                let place = |i: usize| at(left + (third + 20.0) * i as f32, low, third, 70.0);
                vec![
                    field(Id::Secret, "Type a password"),
                    button(Id::Save, place(0), "Save", Main).off(!is_password(&self.secret.text())),
                    button(Id::NoPassword, place(1), "No Password", Plain),
                    button(Id::Cancel, place(2), "Cancel", Plain),
                ]
            }
            Dialog::Joining => vec![button(Id::Cancel, Rect::from_center_size(Vec2::new(960.0, low + 35.0), Vec2::new(300.0, 70.0)), "Cancel", Plain)],
            Dialog::Message(_) => vec![button(Id::Cancel, Rect::from_center_size(Vec2::new(960.0, low + 35.0), Vec2::new(300.0, 70.0)), "OK", Main)],
            Dialog::Ways(_) => {
                let place = |i: usize| at(left, area.max.y - 210.0 - 66.0 * i as f32, wide, 58.0);
                let mut all = vec![];
                if let Some(game) = ways {
                    let best = Look::Choice { text: "Automatic".into(), note: "The best one".into(), is_on: !game.is_chosen_by_hand, ping: None, trouble: Some("") };
                    all.push(widget(Id::Way(0), place(0), best));
                    for (i, way) in game.routes.iter().take(MOST_WAYS).enumerate() {
                        let is_on = game.is_chosen_by_hand && game.chosen == i;
                        all.push(widget(Id::Way(i + 1), place(i + 1), Look::Choice { text: way.adapter.clone(), note: show_address(way.to), is_on, ping: way.ping, trouble: None }));
                    }
                }
                all.push(button(Id::Cancel, Rect::from_center_size(Vec2::new(960.0, low + 33.0), Vec2::new(300.0, 66.0)), "Close", Plain));
                all
            }
        }
    }

    fn letter_keys(&self) -> Vec<Widget<Id>> {
        let place = |i: usize, wide: usize| at(480.0 + 97.0 * (i % 10) as f32, 580.0 - 88.0 * (i / 10) as f32, 97.0 * wide as f32 - 9.0, 80.0);
        let mut all: Vec<_> = LETTER_KEYS.chars().enumerate().map(|(i, c)| button(Id::Key(c), place(i, 1), &c.to_string(), Tone::Plain)).collect();
        all.push(button(Id::Key(' '), place(40, 3), "Space", Tone::Plain));
        all.push(button(Id::Erase, place(43, 3), "Backspace", Tone::Plain));
        all.push(button(Id::Done, place(46, 4), "Done", Tone::Main));
        all
    }

    fn address_of(&self, party: &Party, adapter: usize, address: usize) -> String {
        let port = if party.port == 0 { PORT } else { party.port };
        show_address(party.adapters[adapter].addresses[address].with_port(port))
    }

    fn field(&mut self, id: Id) -> Option<&mut TextField> {
        match id {
            Id::Filter => Some(&mut self.filter),
            Id::Password => Some(&mut self.password),
            Id::Secret => Some(&mut self.secret),
            Id::Address => Some(&mut self.address),
            Id::NewRelay => Some(&mut self.new_relay),
            _ => None,
        }
    }

    pub fn is_editing(&self) -> bool {
        self.is_editing && self.focus.is_field() && self.letters.is_none()
    }

    /// A message that waits for an answer.
    #[cfg(any(test, feature = "capture"))]
    pub fn message(&self) -> Option<&str> {
        if let Some(Dialog::Message(text)) = &self.dialog { Some(text) } else { None }
    }
    #[cfg(test)]
    pub fn area(&self, id: Id, screen: Screen, party: &Party, settings: &Settings) -> Option<Rect> {
        self.widgets(screen, party, settings).into_iter().find(|w| w.id == id).map(|w| w.area)
    }
    #[cfg(any(test, feature = "capture"))]
    pub fn aim(&mut self, id: Id) {
        self.focus = id;
    }
    /// Types a password if one is asked for. Returns whether that is so.
    #[cfg(feature = "capture")]
    pub fn answer(&mut self, password: &str) -> bool {
        let is_asked = matches!(self.dialog, Some(Dialog::Password { .. }));
        if is_asked {
            self.secret.set(password);
            self.aim(Id::Join);
        }
        is_asked
    }
    /// For pictures of a screen in some state.
    #[cfg(feature = "capture")]
    pub fn pose(&mut self, what: &str) {
        self.name = [3, 5];
        match what {
            "password" => {
                self.secret.set("tiger4");
                self.dialog = Some(Dialog::Password { game: "Fearless Badgers".into(), is_wrong: true });
                (self.focus, self.is_editing) = (Id::Secret, true);
            }
            "address" => {
                self.address.set("192.168.1.35");
                self.address.select_all();
                self.dialog = Some(Dialog::Address { is_wrong: false });
                (self.focus, self.is_editing) = (Id::Address, true);
            }
            "ways" => (self.dialog, self.focus) = (Some(Dialog::Ways(1)), Id::Way(0)),
            "change" => {
                self.secret.set("tiger482");
                (self.dialog, self.focus) = (Some(Dialog::ChangePassword), Id::Save);
            }
            "message" => (self.dialog, self.focus) = (Some(Dialog::Message("The host has left.".into())), Id::Cancel),
            "letters" => (self.letters, self.focus) = (Some(Id::Filter), Id::Key('g')),
            "filter" => {
                self.filter.set("b");
                (self.focus, self.is_editing) = (Id::Filter, true);
            }
            "empty" => {
                self.filter.set("nobody");
                (self.focus, self.is_editing) = (Id::Filter, true);
            }
            _ => {}
        }
    }

    /// The menu goes to one of these screens.
    pub fn open(&mut self, screen: Screen, from: Screen) {
        (self.dialog, self.letters, self.drag, self.note) = (None, None, None, None);
        (self.is_editing, self.first) = (false, 0);
        match screen {
            Screen::Network => {
                self.focus = match from {
                    Screen::Relays => Id::Advanced,
                    _ => Id::Host,
                }
            }
            Screen::Hosting => {
                self.focus = match from {
                    Screen::Relays => Id::ChangeRelay,
                    Screen::Adapters => Id::Adapters,
                    _ => {
                        self.name = random_name();
                        Id::Start
                    }
                }
            }
            Screen::Lobby => {
                self.attempt = None;
                self.focus = match from {
                    Screen::Players => Id::Players,
                    Screen::Options => Id::Options,
                    Screen::Adapters => Id::AllAddresses,
                    _ => Id::Play,
                }
            }
            Screen::Adapters | Screen::Relays => {
                self.came_from = from;
                self.focus = Id::Back;
                self.new_relay.set("");
            }
            _ => {}
        }
    }

    fn show(&mut self, dialog: Dialog) {
        if self.dialog.is_none() {
            self.focus_below = self.focus;
        }
        self.focus = match dialog {
            Dialog::Password { .. } | Dialog::ChangePassword => Id::Secret,
            Dialog::Address { .. } => Id::Address,
            Dialog::Ways(_) => Id::Way(0),
            Dialog::Joining | Dialog::Message(_) => Id::Cancel,
        };
        self.dialog = Some(dialog);
        self.letters = None;
        self.begin_editing(self.focus);
    }
    fn close(&mut self) {
        self.dialog = None;
        (self.focus, self.is_editing) = (self.focus_below, false);
    }

    /// Gets a field ready for typing. With a gamepad that needs letters to choose from.
    fn begin_editing(&mut self, id: Id) {
        if !id.is_field() {
            return;
        }
        (self.focus, self.is_editing) = (id, true);
        if let Some(field) = self.field(id) {
            // Whatever is typed replaces what was there.
            field.select_all();
        }
        if matches!(self.hand, Hand::Source(Source::Pad(_))) {
            (self.letters, self.focus) = (Some(id), Id::Key('g'));
        }
    }

    /// `at` counts from the corner of the 1920 x 1080 in the middle. Returns whether the mouse is over text.
    pub fn point(&mut self, at: Vec2, is_down: bool, screen: Screen, party: &Party, settings: &Settings) -> bool {
        self.mouse = Some(at);
        if !is_down {
            self.drag = None;
        }
        match self.drag {
            Some(Drag::Text(id)) => {
                let to = self.letter_at(id, at.x);
                if let Some(field) = self.field(id) {
                    field.go(to, true);
                }
            }
            Some(Drag::Bar(held)) => {
                let (all, seen) = self.list(screen, party, settings);
                let list = if screen == Screen::Adapters { ADAPTER_LIST } else { GAMES };
                self.first = ui::scroll_to(bar(list), all, seen, at.y - held);
            }
            None => {}
        }
        self.under(at, screen, party, settings).is_some_and(|w| w.is_field() && !w.is_off)
    }

    fn under(&self, at: Vec2, screen: Screen, party: &Party, settings: &Settings) -> Option<Widget<Id>> {
        self.widgets(screen, party, settings).into_iter().find(|w| w.area.contains(at))
    }

    /// The gap between letters that is the nearest.
    fn letter_at(&self, id: Id, x: f32) -> usize {
        let Some((_, first, places)) = self.places.iter().find(|p| p.0 == id) else { return 0 };
        let nearest = (0..places.len()).min_by(|a, b| (places[*a] - x).abs().total_cmp(&(places[*b] - x).abs()));
        first + nearest.unwrap_or(0)
    }

    /// Scrolls to where the line with the focus is.
    fn follow(&mut self, screen: Screen, party: &Party, settings: &Settings) {
        let (all, seen) = self.list(screen, party, settings);
        let line = match (screen, self.focus) {
            (Screen::Network, Id::Game(key)) => self.games(party, settings).iter().position(|g| g.key == key),
            (Screen::Adapters, id) => adapter_lines(party).iter().position(|l| of_line(l) == id),
            _ => None,
        };
        if let Some(line) = line {
            self.first = self.first.clamp((line + 1).saturating_sub(seen), line);
        }
        self.first = self.first.min(all.saturating_sub(seen));
    }

    fn walk(&mut self, dir: Dir, screen: Screen, party: &Party, settings: &Settings) {
        let is_page = self.dialog.is_none() && self.letters.is_none();
        // Through a list line by line, also through what is not seen yet.
        if is_page && self.focus.is_line() && matches!(dir, Dir::Up | Dir::Down) {
            let lines: Vec<Id> = match screen {
                Screen::Adapters => adapter_lines(party).iter().map(of_line).filter(|id| !matches!(id, Id::Copy(i, _) if settings.adapters_off.contains(&party.adapters[*i].key))).collect(),
                _ => self.games(party, settings).iter().map(|g| Id::Game(g.key)).collect(),
            };
            let now = lines.iter().position(|l| *l == self.focus);
            let next = now.and_then(|n| if dir == Dir::Down { lines.get(n + 1) } else { lines.get(n.checked_sub(1)?) });
            self.follow(screen, party, settings);
            if let Some(next) = next {
                self.focus = *next;
                self.follow(screen, party, settings);
                return;
            }
        }
        let widgets = self.widgets(screen, party, settings);
        self.focus = match (self.focus, dir) {
            // Beside each other in the same line.
            (Id::Ways(key), Dir::Left) => Id::Game(key),
            (id, dir) => ui::step(&widgets, id, dir).unwrap_or(id),
        };
        if is_page && self.focus.is_line() {
            self.follow(screen, party, settings);
        }
    }

    /// Everybody who types nothing any more has what they typed, and it is not marked any more.
    fn stop_editing(&mut self) {
        if std::mem::take(&mut self.is_editing)
            && let Some(field) = self.field(self.focus)
        {
            field.go(usize::MAX, false);
        }
    }

    /// The focus must always be on something that is there.
    fn settle(&mut self, screen: Screen, party: &Party, settings: &Settings) {
        let (all, seen) = self.list(screen, party, settings);
        self.first = self.first.min(all.saturating_sub(seen));
        let widgets = self.widgets(screen, party, settings);
        let is_there = |id: Id| widgets.iter().any(|w| w.id == id && w.has_focus());
        if is_there(self.focus) {
            return;
        }
        // A line that has only been scrolled away.
        let is_known = match self.focus {
            Id::Game(key) => self.games(party, settings).iter().any(|g| g.key == key),
            id if id.is_line() => screen == Screen::Adapters && adapter_lines(party).iter().any(|l| of_line(l) == id),
            _ => false,
        };
        if is_known && self.dialog.is_none() && self.letters.is_none() {
            return;
        }
        self.is_editing = false;
        // Nobody should join another game by accident.
        self.focus = [Id::Host, Id::Play, Id::Start, Id::Players, Id::Back, Id::Cancel, Id::Done].into_iter().find(|id| is_there(*id)).or(widgets.iter().find(|w| w.has_focus()).map(|w| w.id)).unwrap_or(self.focus);
    }
}

fn of_line(line: &Line) -> Id {
    match *line {
        Line::Adapter(i) => Id::Adapter(i),
        Line::Address(i, k) => Id::Copy(i, k),
    }
}

// --- What happens --------------------------------------------------------------------------------

/// Everything that the screens can change.
pub struct World<'a> {
    pub menu: &'a mut Menu,
    pub online: &'a mut Online,
    pub settings: &'a mut Settings,
    pub session: &'a mut Scores,
    pub input: &'a mut Input,
    pub now: f32,
}

impl World<'_> {
    fn lounge(&mut self) -> &mut Lounge {
        &mut self.menu.lounge
    }
    fn go(&mut self, screen: Screen) {
        self.settings.save();
        self.menu.open(screen);
    }
    fn back(&mut self) {
        match self.menu.screen {
            Screen::Network => {
                self.settings.save();
                self.menu.back();
            }
            Screen::Adapters | Screen::Relays => self.go(self.menu.lounge.came_from),
            Screen::Hosting => self.go(Screen::Network),
            _ => {}
        }
    }

    /// Between presses: whatever others have said.
    pub fn update(&mut self) {
        if !self.menu.screen.is_lounge() {
            return;
        }
        if let Some(trouble) = self.menu.party.trouble.take() {
            let now = self.now;
            let lounge = self.lounge();
            match (trouble, &lounge.attempt) {
                (Trouble::Password(is_wrong), Some(attempt)) => {
                    let game = attempt.name.clone();
                    if !is_wrong {
                        lounge.secret.set("");
                    }
                    lounge.show(Dialog::Password { game, is_wrong });
                    lounge.typed = now;
                }
                (Trouble::Password(_), None) => {}
                (Trouble::Other(text), _) => {
                    lounge.attempt = None;
                    lounge.show(Dialog::Message(text));
                }
            }
        }
        if let Some(answer) = self.menu.lounge.lookup.as_ref().and_then(Lookup::answer) {
            self.lounge().lookup = None;
            match answer {
                Some(to) => {
                    if let Some(attempt) = &mut self.lounge().attempt {
                        attempt.target = Some(Target::Direct { to, own: None });
                    }
                    self.join();
                }
                None => {
                    self.lounge().attempt = None;
                    self.lounge().show(Dialog::Message("There is no computer of that name.".into()));
                }
            }
        }
        let menu = &mut *self.menu;
        if menu.lounge.dialog == Some(Dialog::Joining) && !menu.party.is_guest && menu.lounge.lookup.is_none() {
            menu.lounge.close();
        }
        if let Some(Dialog::Ways(host)) = menu.lounge.dialog
            && !menu.party.games.iter().any(|g| g.host == host)
        {
            menu.lounge.close();
        }
        menu.lounge.copied.take_if(|c| self.now - c.1 > 1.6);
        menu.lounge.settle(menu.screen, &menu.party, self.settings);
    }

    /// Goes on with the game that somebody wants to join.
    fn join(&mut self) {
        let Some(attempt) = &self.menu.lounge.attempt else { return };
        let Some(target) = attempt.target.clone() else { return };
        let (key, name, place) = (attempt.key, attempt.name.clone(), place_of(&target));
        // Nobody has to type it again if it was right the last time.
        let password = attempt.password.clone().or_else(|| self.online.visits.password(key, &place));
        if let Some(people) = self.online.visits.people(key, &place) {
            self.input.sit_again(&people);
        }
        self.input.seat_somebody();
        let people = bits(&self.input.seats.map(|s| s.is_some_and(Source::is_person)));
        if self.online.join(&target, key, &name, password, people, &mut self.menu.party, self.session) {
            self.lounge().show(Dialog::Joining);
        }
    }

    fn try_to_join(&mut self, key: u64, name: String, target: Target, is_locked: bool) {
        let password = self.online.visits.password(key, &place_of(&target));
        let lounge = self.lounge();
        let is_missing = is_locked && password.is_none();
        lounge.attempt = Some(Attempt { key, name: name.clone(), target: Some(target), password });
        if is_missing {
            lounge.secret.set("");
            lounge.show(Dialog::Password { game: name, is_wrong: false });
        } else {
            self.join();
        }
    }

    fn join_address(&mut self) {
        let text = self.menu.lounge.address.text();
        let Some((host, port)) = parse_address(&text) else {
            self.lounge().dialog = Some(Dialog::Address { is_wrong: true });
            return;
        };
        self.settings.address = text.clone();
        self.settings.save();
        let key = {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            text.to_lowercase().hash(&mut hasher);
            hasher.finish()
        };
        let lounge = self.lounge();
        lounge.attempt = Some(Attempt { key, name: text, target: None, password: None });
        lounge.lookup = Some(Lookup::start(move || find_computer(&host, port)));
        lounge.show(Dialog::Joining);
    }

    /// Something in a field is not as it was.
    fn changed(&mut self, id: Id) {
        self.lounge().note = None;
        match id {
            Id::Filter => self.lounge().first = 0,
            Id::Password => self.settings.password = self.menu.lounge.password.text(),
            Id::Address => self.lounge().dialog = Some(Dialog::Address { is_wrong: false }),
            Id::Secret => {
                if let Some(Dialog::Password { is_wrong, .. }) = &mut self.lounge().dialog {
                    *is_wrong = false;
                }
            }
            _ => {}
        }
    }

    pub fn press(&mut self, hand: Hand, press: Press) {
        let now = self.now;
        let screen = self.menu.screen;
        let was_pad = matches!(self.menu.lounge.hand, Hand::Source(Source::Pad(_)));
        self.lounge().hand = hand;
        // Somebody at a keyboard does not need the letters.
        if was_pad && matches!(press, Press::Edit(_)) && self.menu.lounge.letters.is_some() {
            self.finish_letters();
        }
        if !matches!(press, Press::Click | Press::RightClick | Press::Wheel(_)) {
            self.lounge().has_ring = true;
        }
        match press {
            Press::Edit(edit) if self.menu.lounge.is_editing() => {
                let id = self.menu.lounge.focus;
                self.lounge().typed = now;
                if self.lounge().field(id).is_some_and(|f| f.edit(edit)) {
                    self.changed(id);
                }
            }
            Press::Tab(back) => {
                self.lounge().stop_editing();
                let widgets = self.menu.lounge.widgets(screen, &self.menu.party, self.settings);
                let all: Vec<Id> = widgets.iter().filter(|w| w.has_focus()).map(|w| w.id).collect();
                let at = all.iter().position(|id| *id == self.menu.lounge.focus);
                let next = match (at, back) {
                    (None, _) => 0,
                    (Some(i), false) => (i + 1) % all.len(),
                    (Some(i), true) => (i + all.len() - 1) % all.len(),
                };
                if let Some(id) = all.get(next) {
                    self.lounge().focus = *id;
                    self.lounge().begin_editing(*id);
                    self.lounge().typed = now;
                }
            }
            Press::Move(dir) => {
                self.lounge().stop_editing();
                let menu = &mut *self.menu;
                menu.lounge.walk(dir, screen, &menu.party, self.settings);
                // The keys of a player still walk on from there.
                if hand == Hand::Desk {
                    let focus = menu.lounge.focus;
                    menu.lounge.begin_editing(focus);
                    menu.lounge.typed = now;
                }
            }
            Press::Enter if self.menu.lounge.is_editing() => {
                let next = match self.menu.lounge.focus {
                    Id::Filter => {
                        let first = self.menu.lounge.games(&self.menu.party, self.settings).first().map(|g| g.key);
                        self.lounge().stop_editing();
                        self.lounge().first = 0;
                        if let Some(key) = first {
                            self.lounge().focus = Id::Game(key);
                        }
                        return;
                    }
                    Id::Password => Id::Start,
                    Id::NewRelay => Id::Add,
                    _ if self.menu.lounge.dialog == Some(Dialog::ChangePassword) => Id::Save,
                    _ => Id::Join,
                };
                self.choose_if_there(next);
            }
            Press::Bomb | Press::Enter => self.choose_if_there(self.menu.lounge.focus),
            Press::Item if self.menu.lounge.letters.is_some() => self.choose(Id::Erase),
            Press::Item => self.input.control.release(),
            Press::Click => self.click(),
            Press::Wheel(up) if self.menu.lounge.dialog.is_none() && self.menu.lounge.letters.is_none() => {
                let (all, seen) = self.menu.lounge.list(screen, &self.menu.party, self.settings);
                let first = self.menu.lounge.first;
                self.lounge().first = if up { first.saturating_sub(1) } else { (first + 1).min(all.saturating_sub(seen)) };
            }
            Press::Menu if self.menu.lounge.letters.is_some() => self.finish_letters(),
            Press::Menu if self.menu.lounge.dialog.is_some() => self.choose(Id::Cancel),
            Press::Menu if self.menu.lounge.is_editing() && self.menu.lounge.focus == Id::Filter && !self.menu.lounge.filter.is_empty() => {
                self.lounge().filter.set("");
                self.changed(Id::Filter);
            }
            // The start button starts. Leaving takes more than one key.
            Press::Menu if screen == Screen::Lobby => {
                if hand != Hand::Desk && self.menu.party.is_host {
                    prepare(self.menu, self.settings, self.input);
                }
            }
            Press::Menu => self.back(),
            _ => {}
        }
        let menu = &mut *self.menu;
        if menu.screen.is_lounge() {
            menu.lounge.settle(menu.screen, &menu.party, self.settings);
        }
    }

    fn finish_letters(&mut self) {
        let lounge = self.lounge();
        if let Some(id) = lounge.letters.take() {
            (lounge.focus, lounge.is_editing) = (id, false);
        }
    }

    fn click(&mut self) {
        let Some(at) = self.menu.lounge.mouse else { return };
        self.lounge().has_ring = false;
        let under = self.menu.lounge.under(at, self.menu.screen, &self.menu.party, self.settings);
        let Some(w) = under.filter(|w| !w.is_off) else {
            self.lounge().stop_editing();
            return;
        };
        let now = self.now;
        let lounge = self.lounge();
        let is_double = now - lounge.clicked.0 < 0.4 && lounge.clicked.1.distance(at) < 8.0;
        lounge.clicked = (now, at);
        if w.id == Id::Bar {
            let Look::Bar { all, first, seen } = w.look else { return };
            let thumb = ui::thumb(w.area, all, first, seen);
            let held = if thumb.contains(at) { at.y - thumb.center().y } else { 0.0 };
            lounge.first = ui::scroll_to(w.area, all, seen, at.y - held);
            lounge.drag = Some(Drag::Bar(held));
            return;
        }
        if w.is_field() {
            if lounge.focus != w.id {
                lounge.stop_editing();
            }
            let to = lounge.letter_at(w.id, at.x);
            (lounge.focus, lounge.is_editing, lounge.typed) = (w.id, true, now);
            if let Some(field) = lounge.field(w.id) {
                if is_double { field.select_word(to) } else { field.go(to, false) }
            }
            if !is_double {
                lounge.drag = Some(Drag::Text(w.id));
            }
            return;
        }
        lounge.stop_editing();
        if lounge.letters.is_none() {
            lounge.focus = w.id;
        }
        self.choose(w.id);
    }

    fn choose_if_there(&mut self, id: Id) {
        let widgets = self.menu.lounge.widgets(self.menu.screen, &self.menu.party, self.settings);
        if widgets.iter().any(|w| w.id == id && !w.is_off) {
            self.choose(id);
        }
    }

    fn choose(&mut self, id: Id) {
        let now = self.now;
        self.lounge().typed = now;
        match id {
            Id::Filter | Id::Password | Id::Secret | Id::Address | Id::NewRelay => self.lounge().begin_editing(id),
            Id::LocalTab | Id::OnlineTab => {
                self.settings.is_online_tab = id == Id::OnlineTab;
                self.settings.save();
                self.lounge().first = 0;
            }
            Id::Host => {
                if !is_password(&self.settings.password) {
                    self.settings.password = random_password();
                }
                let password = self.settings.password.clone();
                self.lounge().password.set(&password);
                self.go(Screen::Hosting);
            }
            Id::Game(key) => {
                let game = self.menu.lounge.games(&self.menu.party, self.settings).into_iter().find(|g| g.key == key);
                match game {
                    Some(g) if g.entry.is_open => self.try_to_join(key, g.entry.name, g.target, g.entry.is_locked),
                    Some(g) => {
                        let text = if g.entry.state == "Full" { "There is no more room in that game." } else { "That game needs another version of BoomBoom." };
                        self.lounge().show(Dialog::Message(text.into()));
                    }
                    None => {}
                }
            }
            Id::Ways(host) => self.lounge().show(Dialog::Ways(host)),
            Id::Way(i) => {
                let Some(Dialog::Ways(host)) = self.menu.lounge.dialog else { return };
                let game = self.menu.party.games.iter().find(|g| g.host == host);
                let way = i.checked_sub(1).and_then(|i| game?.routes.get(i)).map(|w| (w.own, w.to));
                self.online.choose_way(host, way);
            }
            Id::ByAddress => {
                let address = self.settings.address.clone();
                self.lounge().address.set(&address);
                self.lounge().show(Dialog::Address { is_wrong: false });
            }
            Id::Advanced | Id::ChangeRelay => self.go(Screen::Relays),
            Id::Adapters | Id::AllAddresses => self.go(Screen::Adapters),
            Id::Back => self.back(),
            Id::Bar => {}

            Id::NewName => {
                let old = self.menu.lounge.name;
                self.lounge().name = std::iter::repeat_with(random_name).find(|n| *n != old).unwrap_or(old);
            }
            Id::Locked => {
                self.settings.is_locked = !self.settings.is_locked;
                self.settings.save();
            }
            Id::NewPassword => {
                self.settings.password = random_password();
                let password = self.settings.password.clone();
                self.lounge().password.set(&password);
            }
            Id::Start => {
                self.settings.save();
                if self.online.open(self.menu.lounge.name, self.settings.is_online_tab, self.settings, &mut self.menu.party, self.session) {
                    self.input.seat_somebody();
                    self.menu.open(Screen::Lobby);
                }
            }

            Id::Play => prepare(self.menu, self.settings, self.input),
            Id::Players => self.menu.open_players(self.input),
            Id::Options => self.go(Screen::Options),
            Id::Leave => {
                self.online.leave(&mut self.menu.party, self.session);
                self.go(Screen::Network);
            }
            Id::ChangePassword => {
                if !is_password(&self.settings.password) {
                    self.settings.password = random_password();
                }
                let password = self.settings.password.clone();
                self.lounge().secret.set(&password);
                self.lounge().show(Dialog::ChangePassword);
            }
            Id::Save | Id::NoPassword => {
                self.settings.is_locked = id == Id::Save;
                if id == Id::Save {
                    self.settings.password = self.menu.lounge.secret.text().trim().into();
                }
                self.settings.save();
                self.online.set_password(self.settings.host_password());
                self.lounge().close();
            }

            Id::Adapter(i) => {
                let Some(key) = self.menu.party.adapters.get(i).map(|a| a.key.clone()) else { return };
                let off = &mut self.settings.adapters_off;
                if let Some(at) = off.iter().position(|k| *k == key) {
                    off.remove(at);
                } else {
                    off.push(key);
                }
                self.settings.save();
            }
            Id::Copy(i, k) => {
                if clipboard::copy(&self.menu.lounge.address_of(&self.menu.party, i, k)) {
                    self.lounge().copied = Some((id, now));
                }
            }
            Id::Relay(i) => {
                self.settings.server = i.checked_sub(1).and_then(|i| self.settings.relays.get(i)).cloned().unwrap_or_default();
                self.settings.save();
            }
            Id::Remove(i) => {
                let gone = self.settings.relays.remove(i - 1);
                self.menu.party.relays.clear();
                if self.settings.server == gone {
                    self.settings.server.clear();
                }
                self.settings.save();
                self.lounge().focus = Id::Relay(i - 1);
            }
            Id::Add => {
                let new = self.menu.lounge.new_relay.text().to_lowercase();
                if !is_server(&new) {
                    self.lounge().note = Some("A server has a name such as play.example.com, or an address such as 192.168.1.5.");
                    self.lounge().begin_editing(Id::NewRelay);
                    return;
                }
                if !self.settings.relays.contains(&new) {
                    self.settings.relays.push(new.clone());
                    self.menu.party.relays.clear();
                }
                // Whoever adds one wants to use it.
                self.settings.server = new;
                self.settings.save();
                self.lounge().new_relay.set("");
                self.lounge().stop_editing();
                self.lounge().focus = Id::Relay(self.settings.relays.iter().position(|r| *r == self.settings.server).map_or(0, |i| i + 1));
            }

            Id::Join if matches!(self.menu.lounge.dialog, Some(Dialog::Address { .. })) => self.join_address(),
            Id::Join => {
                let password = self.menu.lounge.secret.text();
                if let Some(attempt) = &mut self.lounge().attempt {
                    attempt.password = Some(password);
                }
                self.join();
            }
            Id::Cancel => {
                if self.menu.lounge.dialog == Some(Dialog::Joining) && self.menu.party.is_guest {
                    self.online.leave(&mut self.menu.party, self.session);
                }
                (self.lounge().attempt, self.lounge().lookup) = (None, None);
                self.lounge().close();
            }

            Id::Key(_) | Id::Erase => {
                let Some(field) = self.menu.lounge.letters else { return };
                let edit = if let Id::Key(c) = id { crate::field::Edit::Insert(c) } else { crate::field::Edit::Backspace { word: false } };
                if self.lounge().field(field).is_some_and(|f| f.edit(edit)) {
                    self.changed(field);
                }
            }
            Id::Done => {
                let field = self.menu.lounge.letters;
                self.finish_letters();
                // Straight on to what comes after it.
                self.lounge().focus = match field {
                    Some(Id::Filter) => Id::Filter,
                    Some(Id::Password) => Id::Start,
                    Some(Id::NewRelay) => Id::Add,
                    _ if self.menu.lounge.dialog == Some(Dialog::ChangePassword) => Id::Save,
                    _ => Id::Join,
                };
            }
        }
    }
}

// --- Drawing -------------------------------------------------------------------------------------

impl Lounge {
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, screen: Screen, party: &Party, settings: &Settings, hue: f32, who: Option<(Option<usize>, String)>, now: f32) {
        let size = canvas.size;
        canvas.fill(0.0, 0.0, size.x, size.y, [0.0, 0.0, 0.0, 0.5]);
        self.places.clear();
        self.draw_page(canvas, atlas, fonts, screen, party, settings);
        let page = self.page(screen, party, settings);
        let is_top = self.dialog.is_none() && self.letters.is_none();
        self.draw_widgets(canvas, fonts, &page, is_top, hue, now);
        if let Some(dialog) = self.dialog.clone() {
            canvas.fill(0.0, 0.0, size.x, size.y, [0.0, 0.0, 0.0, 0.6]);
            self.draw_dialog(canvas, fonts, &dialog, party);
            let widgets = self.dialog(&dialog, party);
            self.draw_widgets(canvas, fonts, &widgets, self.letters.is_none(), hue, now);
        }
        if let Some(id) = self.letters {
            canvas.fill(0.0, 0.0, size.x, size.y, [0.0, 0.0, 0.0, 0.7]);
            let corner = canvas.corner();
            ui::panel(canvas, shifted(LETTERS, corner));
            let text = widget(id, at(480.0, 730.0, 960.0, 84.0), Look::Field { hint: "", is_search: false });
            if let Some(field) = self.field(id) {
                ui::draw_field(canvas, &fonts.plain, &text, field, corner, Writing { state: State::default(), caret: Some(true) });
            }
            let help = "Bomb button: choose.   Item button: erase.   Menu button: done.";
            write(canvas, &fonts.plain, help, corner.x + 480.0, 960.0, corner.y + 690.0, 0.5, TINY, DIM);
            let keys = self.letter_keys();
            self.draw_widgets(canvas, fonts, &keys, true, hue, now);
        }
        // Whoever has a gamepad sees that it is theirs.
        if let (Hand::Source(_), Some((slot, name))) = (self.hand, who)
            && let Some(w) = self.widgets(screen, party, settings).iter().find(|w| w.id == self.focus)
        {
            let tip = canvas.corner() + Vec2::new(w.area.max.x - 46.0, w.area.min.y + 16.0);
            draw_hand(canvas, &fonts.plain, tip, Points::Up, colour(slot), &name, 1.0);
        }
    }

    fn draw_widgets(&mut self, canvas: &mut Canvas, fonts: &Fonts, widgets: &[Widget<Id>], is_top: bool, hue: f32, now: f32) {
        let corner = canvas.corner();
        let hot = self.mouse.filter(|_| is_top).and_then(|m| widgets.iter().find(|w| w.area.contains(m))).map(|w| w.id);
        for w in widgets {
            let has_focus = is_top && w.id == self.focus;
            let is_held = w.id == Id::Bar && matches!(self.drag, Some(Drag::Bar(_)));
            let state = State { is_hot: hot == Some(w.id) || is_held, ring: (has_focus && self.has_ring).then(|| rainbow(hue)) };
            if w.is_field() {
                let is_seen = (now - self.typed).rem_euclid(1.06) < 0.56;
                let caret = (has_focus && self.is_editing).then_some(is_seen);
                let Some(field) = self.field(w.id) else { continue };
                let places = ui::draw_field(canvas, &fonts.plain, w, field, corner, Writing { state, caret });
                let first = field.first;
                self.places.push((w.id, first, places));
            } else {
                ui::draw(canvas, &fonts.plain, w, corner, state);
            }
        }
    }

    fn title(&self, screen: Screen, settings: &Settings) -> &'static str {
        match screen {
            Screen::Network => "Network Game",
            Screen::Hosting if settings.is_online_tab => "Host an Online Game",
            Screen::Hosting => "Host a Local Game",
            Screen::Lobby => "Lobby",
            Screen::Adapters => "Network Adapters",
            Screen::Relays => "Advanced Options",
            _ => "",
        }
    }

    fn draw_page(&self, canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, screen: Screen, party: &Party, settings: &Settings) {
        let corner = canvas.corner();
        let font = &fonts.plain;
        let title = self.title(screen, settings);
        fonts.fancy.draw(canvas, title, corner.x + 960.0 - fonts.fancy.width(title) / 2.0, corner.y + 1050.0, WHITE);
        // Around this height, from the left, and at most this wide.
        let say = |canvas: &mut Canvas, text: &str, x: f32, y: f32, width: f32, along: f32, scale: f32, colour| write(canvas, font, text, corner.x + x, width, corner.y + y, along, scale, colour);
        match screen {
            Screen::Network => {
                ui::panel(canvas, shifted(FIND, corner));
                let is_online = settings.is_online_tab;
                let games = self.games(party, settings);
                let columns = ui::columns(!is_online);
                let head = |canvas: &mut Canvas, text: &str, (from, to): (f32, f32), along: f32| say(canvas, text, GAMES.min.x + from, 766.0, to - from, along, TINY, FAINT);
                head(canvas, "Game", columns.name, 0.0);
                if !is_online {
                    head(canvas, "Address", columns.address, 0.0);
                }
                head(canvas, "Players", columns.players, 0.5);
                head(canvas, "Status", columns.state, 0.0);
                head(canvas, "Latency", columns.ping, 1.0);
                let all = if is_online { party.listed.len() } else { party.games.len() };
                let has_trouble = party.relay.trouble.is_some() && is_online;
                if games.is_empty() {
                    let text = match (all, is_online) {
                        (1.., _) => "No game has a name like that.".to_string(),
                        (_, true) => party.server_note.clone(),
                        _ => "Looking for games on this network ...".into(),
                    };
                    say(canvas, &text, GAMES.min.x, GAMES.center().y + 30.0, GAMES.width(), 0.5, TEXT, if has_trouble { WARN } else { DIM });
                    let more = match (all, is_online) {
                        (0, true) if has_trouble => "It is asked again all the time.",
                        (0, true) => "Why not host one yourself?",
                        (0, false) => "Somebody has to choose \"Host a Game\" on another computer.",
                        _ => "",
                    };
                    say(canvas, more, GAMES.min.x, GAMES.center().y - 24.0, GAMES.width(), 0.5, SMALL, FAINT);
                }
                ui::divide(canvas, corner.x + 290.0, corner.x + 1630.0, corner.y + 226.0);
                if is_online {
                    if !games.is_empty() {
                        say(canvas, &party.server_note, 290.0, 188.0, 700.0, 0.0, SMALL, DIM);
                    }
                    say(canvas, settings.relay_name(), 1010.0, 188.0, 470.0, 1.0, SMALL, DIM);
                    match party.relay.trouble {
                        Some(trouble) => _ = say(canvas, trouble, 1490.0, 188.0, 140.0, 1.0, SMALL, WARN),
                        None => ui::latency(canvas, font, party.relay.ping, corner.x + 1630.0, corner.y + 188.0, SMALL),
                    }
                } else {
                    let count = match all {
                        0 => String::new(),
                        1 => "1 game on this network".into(),
                        n => format!("{n} games on this network"),
                    };
                    say(canvas, &count, 290.0, 188.0, 700.0, 0.0, SMALL, DIM);
                }
            }
            Screen::Hosting => {
                ui::panel(canvas, shifted(HOSTING, corner));
                say(canvas, "Game Name", 500.0, 890.0, 640.0, 0.0, SMALL, DIM);
                say(canvas, &show_name(self.name), 500.0, 836.0, 640.0, 0.0, 0.72, WHITE);
                say(canvas, "Others find your game in the list by this name.", 500.0, 782.0, 640.0, 0.0, TINY, FAINT);
                ui::divide(canvas, corner.x + 500.0, corner.x + 1420.0, corner.y + 748.0);
                say(canvas, "Password", 500.0, 626.0, 640.0, 0.0, SMALL, if settings.is_locked { DIM } else { FAINT });
                let help = if !settings.is_locked {
                    "Everybody who sees your game can join."
                } else if is_password(&settings.password) {
                    "Tell it to those who are to join. Capital letters make no difference."
                } else {
                    "Type a password, or switch it off."
                };
                say(canvas, help, 500.0, 512.0, 920.0, 0.0, TINY, if settings.is_locked && !is_password(&settings.password) { WARN } else { FAINT });
                ui::divide(canvas, corner.x + 500.0, corner.x + 1420.0, corner.y + 478.0);
                if settings.is_online_tab {
                    say(canvas, "Relay Server", 500.0, 438.0, 640.0, 0.0, SMALL, DIM);
                    say(canvas, settings.relay_name(), 500.0, 394.0, 470.0, 0.0, TEXT, WHITE);
                    match party.relay.trouble {
                        Some(trouble) => _ = say(canvas, trouble, 980.0, 394.0, 150.0, 1.0, SMALL, WARN),
                        None => ui::latency(canvas, font, party.relay.ping, corner.x + 1130.0, corner.y + 394.0, SMALL),
                    }
                    say(canvas, "Your game is listed under \"Online Games\", and on your own network too.", 500.0, 346.0, 920.0, 0.0, TINY, FAINT);
                } else {
                    let (all, used) = (party.adapters.len(), party.adapters.iter().filter(|a| !settings.adapters_off.contains(&a.key)).count());
                    let text = match (used, all) {
                        (0, _) => "None, so nobody can join".to_string(),
                        (1, 1) => party.adapters[0].name.clone(),
                        (u, a) if u == a => format!("All {a}"),
                        (u, a) => format!("{u} of {a} switched on"),
                    };
                    say(canvas, "Network Adapters", 500.0, 438.0, 640.0, 0.0, SMALL, DIM);
                    say(canvas, &text, 500.0, 394.0, 640.0, 0.0, TEXT, if used == 0 { WARN } else { WHITE });
                    say(canvas, "Others can join through these. All of them is fine if you are not sure.", 500.0, 346.0, 920.0, 0.0, TINY, FAINT);
                }
            }
            Screen::Lobby => self.draw_lobby(canvas, atlas, fonts, party, settings),
            Screen::Adapters => {
                ui::panel(canvas, shifted(ADAPTERS, corner));
                say(canvas, "Others can join through every adapter that is switched on.", 400.0, 896.0, 1120.0, 0.0, TEXT, PALE);
                say(canvas, "Those with the best connection to the rest of the network come first. Choose an address to copy it.", 400.0, 846.0, 1120.0, 0.0, TINY, FAINT);
                if party.adapters.is_empty() {
                    say(canvas, "This computer is not connected to any network.", 400.0, 500.0, 1120.0, 0.5, TEXT, WARN);
                }
            }
            Screen::Relays => {
                ui::panel(canvas, shifted(RELAYS, corner));
                say(canvas, "Relay Server", 400.0, 898.0, 1120.0, 0.0, 0.6, WHITE);
                say(canvas, "Online games go through a relay server, so that nobody has to change anything at their router.", 400.0, 846.0, 1120.0, 0.0, TINY, FAINT);
                say(canvas, "Only games on the same server find each other.", 400.0, 810.0, 1120.0, 0.0, TINY, FAINT);
                say(canvas, "Add a Relay Server", 400.0, 316.0, 1120.0, 0.0, SMALL, DIM);
                let note = match self.note {
                    _ if settings.relays.len() >= MOST_RELAYS => Some(("There is no room for more. Remove one first.", FAINT)),
                    Some(note) => Some((note, WARN)),
                    None => None,
                };
                if let Some((note, colour)) = note {
                    say(canvas, note, 400.0, 202.0, 1120.0, 0.0, TINY, colour);
                }
            }
            _ => {}
        }
    }

    fn draw_lobby(&self, canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, party: &Party, settings: &Settings) {
        let corner = canvas.corner();
        let font = &fonts.plain;
        let say = |canvas: &mut Canvas, text: &str, x: f32, y: f32, width: f32, along: f32, scale: f32, colour| write(canvas, font, text, corner.x + x, width, corner.y + y, along, scale, colour);
        ui::panel(canvas, shifted(LOBBY, corner));
        let mut cell = |x: f32, title: &str, value: &str, colour| {
            say(canvas, title, x, 900.0, 420.0, 0.0, SMALL, DIM);
            say(canvas, value, x, 852.0, 420.0, 0.0, 0.62, colour);
        };
        cell(300.0, "Game Name", &party.name, WHITE);
        if party.is_host {
            match settings.host_password() {
                Some(password) => cell(760.0, "Password", &password, WHITE),
                None => cell(760.0, "Password", "None", PALE),
            }
            let used = party.adapters.iter().enumerate().find(|(_, a)| !settings.adapters_off.contains(&a.key));
            match used {
                Some((i, _)) => cell(1220.0, "Local Address", &self.address_of(party, i, 0), WHITE),
                None => cell(1220.0, "Local Address", "None", WARN),
            }
        } else {
            match &party.password {
                Some(password) => cell(760.0, "Password", password, WHITE),
                None => cell(760.0, "Password", "None", PALE),
            }
            if party.is_relayed {
                cell(1220.0, "Connection", "Relay server", PALE);
            } else {
                cell(1220.0, "Address of the Host", &party.address, PALE);
            }
        }
        ui::divide(canvas, corner.x + 300.0, corner.x + 1620.0, corner.y + 740.0);
        let (text, colour) = match (party.is_host, party.is_relayed) {
            (true, true) if !party.server_note.is_empty() => (format!("{}  Others can only join on this network for now.", party.server_note), WARN),
            (true, true) => ("Others find this game under \"Online Games\", and on this network also under \"Local Network\".".into(), PALE),
            (true, false) => ("Others on this network find this game under \"Network Game\", or join by the address above.".into(), PALE),
            _ => ("The host starts the round. Until then you can change your name or character under \"Players\".".into(), PALE),
        };
        say(canvas, &text, 300.0, 694.0, 1320.0, 0.0, SMALL, colour);
        if party.is_host && party.is_relayed {
            let wide = say(canvas, "Relay Server", 300.0, 790.0, 220.0, 0.0, SMALL, DIM);
            match party.relay.trouble {
                Some(trouble) => _ = say(canvas, trouble, 316.0 + wide, 790.0, 200.0, 0.0, SMALL, WARN),
                None => ui::latency(canvas, font, party.relay.ping, corner.x + 300.0 + wide + 130.0, corner.y + 790.0, SMALL),
            }
        }

        ui::panel(canvas, shifted(PEOPLE, corner));
        let width = PEOPLE.width() / MAX_PLAYERS as f32;
        for slot in 0..MAX_PLAYERS {
            let left = PEOPLE.min.x + width * slot as f32 + 8.0;
            let seat = party.seats[slot];
            if seat.owner == NOBODY {
                say(canvas, "Free", left, 440.0, width - 16.0, 0.5, SMALL, FAINT);
                continue;
            }
            let person = Vec2::new(left + width / 2.0 - 8.0 - 64.0, PEOPLE.min.y + 136.0);
            draw_person(canvas, atlas, Person::posing(slot), corner + person, Vec2::splat(128.0));
            say(canvas, &call(slot, &party.names[slot]), left, 440.0, width - 16.0, 0.5, TEXT, WHITE);
            if party.is_guest && seat.owner == party.you {
                say(canvas, "You", left, 402.0, width - 16.0, 0.5, TINY, ui::GOOD);
            }
            let y = 368.0;
            match party.latencies[slot] {
                Latency::Known(ping) => {
                    let (text, scale) = (party.latencies[slot].text(), SMALL);
                    let wide = font.width(&text) * scale + 20.0;
                    let from = left + (width - 16.0 - wide) / 2.0;
                    ui::latency(canvas, font, Some(ping as f64 / 10_000.0), corner.x + from + wide, corner.y + y, scale);
                }
                Latency::None => _ = say(canvas, "Computer", left, y, width - 16.0, 0.5, SMALL, DIM),
                other => _ = say(canvas, &other.text(), left, y, width - 16.0, 0.5, SMALL, if other == Latency::Lost { WARN } else { DIM }),
            }
        }
        if party.is_host && party.players() < 2 {
            say(canvas, "Waiting for others to join ...", 260.0, 176.0, 1400.0, 0.5, SMALL, DIM);
        }
    }

    fn draw_dialog(&self, canvas: &mut Canvas, fonts: &Fonts, dialog: &Dialog, party: &Party) {
        let corner = canvas.corner();
        let font = &fonts.plain;
        let ways = if let Dialog::Ways(host) = dialog { party.games.iter().find(|g| g.host == *host) } else { None };
        let area = shifted(dialog_area(dialog, ways.map_or(0, |g| g.routes.len().min(MOST_WAYS))), corner);
        ui::panel(canvas, area);
        let (left, wide) = (area.min.x + 40.0, area.width() - 80.0);
        let title = |canvas: &mut Canvas, text: &str| write(canvas, font, text, left, wide, area.max.y - 56.0, 0.0, 0.62, WHITE);
        // Below the text field.
        let note = |canvas: &mut Canvas, text: &str, colour| write(canvas, font, text, left, wide, area.min.y + 146.0, 0.0, SMALL, colour);
        let line = |canvas: &mut Canvas, text: &str| write(canvas, font, text, left, wide, area.max.y - 112.0, 0.0, SMALL, DIM);
        match dialog {
            Dialog::Password { game, is_wrong } => {
                title(canvas, game);
                line(canvas, "This game needs a password. The host can tell you.");
                if *is_wrong {
                    note(canvas, "That is not the right password.", WARN);
                }
            }
            Dialog::Address { is_wrong } => {
                title(canvas, "Join by Address");
                line(canvas, "The address or name of the computer that hosts the game.");
                if *is_wrong {
                    note(canvas, "An address looks like 192.168.1.5, and may end with a port such as :26261.", WARN);
                }
            }
            Dialog::ChangePassword => {
                title(canvas, "Password");
                line(canvas, "Whoever has joined already can stay.");
            }
            Dialog::Ways(_) => {
                title(canvas, "Route");
                line(canvas, "This game can be reached in several ways. Which one should be used?");
            }
            Dialog::Joining => {
                let name = self.attempt.as_ref().map_or("", |a| &a.name);
                write(canvas, font, &format!("Joining {name} ..."), left, wide, area.max.y - 96.0, 0.5, 0.56, WHITE);
            }
            Dialog::Message(text) => {
                let text = font.wrap(text, wide / TEXT);
                let lines = text.lines().count() as f32;
                for (i, l) in text.lines().enumerate() {
                    write(canvas, font, l, left, wide, area.max.y - 96.0 - 46.0 * (i as f32 - (lines - 1.0) / 2.0), 0.5, TEXT, WHITE);
                }
            }
        }
    }
}

fn shifted(area: Rect, by: Vec2) -> Rect {
    Rect { min: area.min + by, max: area.max + by }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        canvas::asset,
        menu::tests::{Player, wait},
        online::PORTS_IN_USE,
        relays::Health,
    };
    use bevy::input::{gamepad::GamepadButton, keyboard::Key};
    use boomboom_net::{
        Found,
        relay::{Listed, Status},
    };

    fn adapter(i: usize) -> crate::adapters::Adapter {
        let ips = ["192.168.100.105", "2003:cf12:8f3a:5500:1c2e:77ff:fe10:aabb", "fe80::1c2e:77ff:fe10:aabb"];
        crate::adapters::Adapter {
            key: format!("key{i}"),
            name: format!("A virtual network adapter with a really long name {i}"),
            has_gateway: i == 0,
            addresses: ips.map(|ip| crate::adapters::Address { ip: ip.parse().unwrap(), prefix: 24, scope: 12 }).into(),
        }
    }

    fn game(i: usize) -> lan::Game {
        let way = |k: u8| lan::Way { own: [10, k, 0, 1].into(), to: ([192, 168, 100, 100 + k], 65535).into(), adapter: format!("An adapter with a long name {k}"), has_gateway: k == 0, ping: (k != 1).then_some(0.0123) };
        let found = Found { host: i as u64 + 1, name: [i as u8, 5], same_version: i != 1, players: 8, has_room: i != 2, playing: i % 2 == 0, is_locked: i % 3 == 0, ..Default::default() };
        lan::Game { host: i as u64 + 1, found, routes: (0..1 + (i as u8 * 3) % 9).map(way).collect(), chosen: 0, is_chosen_by_hand: i == 3 }
    }

    /// With this many of everything.
    fn party(count: usize) -> Party {
        let status = Status { players: 8, is_playing: true, has_room: true, is_locked: true, ping: 1234 };
        Party {
            name: "Breathtaking Hippopotamuses".into(),
            address: "[2003:cf12:8f3a:5500:1c2e:77ff:fe10:aabb]:26260".into(),
            seats: std::array::from_fn(|i| boomboom_net::Seat { owner: (i % 3) as u8, ..Default::default() }),
            you: 2,
            latencies: std::array::from_fn(|i| if i == 1 { Latency::Host } else { Latency::Known(60_000) }),
            games: (0..count).map(game).collect(),
            listed: (0..count).map(|i| Listed { id: i as u32, name: [i as u8, 3], status }).collect(),
            server_note: "11 games   3 more need another version, such as 12.10.110.".into(),
            relay: Health { ping: Some(0.0234), trouble: None },
            relays: vec![Health { ping: None, trouble: Some("Other version") }; count],
            adapters: (0..count).map(adapter).collect(),
            ..Default::default()
        }
    }

    const SCREENS: [Screen; 5] = [Screen::Network, Screen::Hosting, Screen::Lobby, Screen::Adapters, Screen::Relays];

    /// Everything stays on the screen and within the panels, nothing lies on top of something else, and every widget
    /// can be reached with the arrow keys.
    #[test]
    fn everything_has_its_place() {
        let (fonts, atlas) = (Fonts::new(), Atlas::parse(include_str!(asset!("pictures/sprites.pack"))));
        for screen in SCREENS {
            for count in [0, 1, 3, 12] {
                for (is_online_tab, is_host) in [(false, true), (true, true), (false, false), (true, false)] {
                    let party = Party { is_host, is_guest: !is_host, is_relayed: is_online_tab, ..party(count) };
                    let relays = vec!["a-server-with-a-long-name.example.com:65535".to_string(); count.min(MOST_RELAYS)];
                    let settings = Settings { is_online_tab, is_locked: is_host, password: "W".repeat(LONGEST_PASSWORD), server: relays.first().cloned().unwrap_or_default(), relays, adapters_off: vec!["key1".into()], ..Default::default() };
                    let dialogs = [
                        None,
                        Some(Dialog::Password { game: party.name.clone(), is_wrong: true }),
                        Some(Dialog::Address { is_wrong: true }),
                        Some(Dialog::Ways(1)),
                        Some(Dialog::Ways(3)),
                        Some(Dialog::Joining),
                        Some(Dialog::Message("The relay server is too old for this version of BoomBoom.".into())),
                        Some(Dialog::ChangePassword),
                    ];
                    for (dialog, letters) in dialogs.into_iter().flat_map(|d| [(d.clone(), None), (d, Some(Id::Filter))]) {
                        let what = format!("{screen:?} {count} {is_online_tab} {is_host} {dialog:?} {letters:?}");
                        let mut lounge = Lounge { dialog, letters, mouse: Some(Vec2::new(900.0, 500.0)), note: Some("A server has a name such as play.example.com, or an address such as 192.168.1.5."), ..Default::default() };
                        lounge.address.set(&"9".repeat(70));
                        lounge.settle(screen, &party, &settings);
                        let widgets = lounge.widgets(screen, &party, &settings);
                        for (i, a) in widgets.iter().enumerate() {
                            assert!(widgets[..i].iter().all(|b| a.area.intersect(b.area).is_empty()), "{what}: {:?} is in the way", a.id);
                        }
                        let mut canvas = Canvas::default();
                        lounge.draw(&mut canvas, &atlas, &fonts, screen, &party, &settings, 0.5, None, 0.0);
                        let whole = Rect::new(0.0, 0.0, 1920.0, 1080.0);
                        for (_, r) in canvas.drawn() {
                            assert!(whole.contains(r.min) && whole.contains(r.max), "{what}: {r:?} is off the screen");
                        }
                        // From one to all others.
                        let mut seen = vec![lounge.focus];
                        let mut next = 0;
                        while next < seen.len() {
                            for dir in Dir::ALL {
                                (lounge.focus, lounge.first) = (seen[next], 0);
                                lounge.walk(dir, screen, &party, &settings);
                                if !seen.contains(&lounge.focus) {
                                    seen.push(lounge.focus);
                                }
                            }
                            next += 1;
                        }
                        for w in widgets.iter().filter(|w| w.has_focus()) {
                            assert!(seen.contains(&w.id), "{what}: nothing leads to {:?}", w.id);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nobody_sees_where_the_usual_server_is() {
        let settings = Settings { is_online_tab: true, ..Default::default() };
        let lounge = Lounge::default();
        for screen in SCREENS {
            let all = format!("{:?}", lounge.page(screen, &party(1), &settings));
            assert!(!all.contains(settings.relay()), "{screen:?}");
        }
        assert!(format!("{:?}", lounge.page(Screen::Relays, &party(1), &settings)).contains(crate::settings::DEFAULT_RELAY));
    }

    #[test]
    fn games_are_filtered_while_somebody_types() {
        let mut p = Player::new();
        p.0.world_mut().resource_mut::<Settings>().is_online_tab = true;
        p.open(Screen::Network);
        let names: Vec<Listed> = (0..12).map(|i| Listed { id: i, name: [i as u8, i as u8], status: Status { has_room: true, ..Default::default() } }).collect();
        let first = show_name(names[4].name);
        // Not by update, as there is no server.
        let shown = |p: &mut Player| {
            p.0.world_mut().resource_mut::<Menu>().party.listed = names.clone();
            let menu = p.menu();
            menu.lounge.games(&menu.party, p.settings()).len()
        };
        assert_eq!(shown(&mut p), 12);
        p.click(Id::Filter);
        assert!(p.menu().is_editing());
        p.write(&first.to_lowercase());
        assert_eq!((p.input().seated(), p.menu().lounge.filter.text()), (0, first.to_lowercase()));
        assert_eq!(shown(&mut p), 1);
        // Escape first empties it, then stops typing and leads back.
        p.tap(KeyCode::Escape, Key::Escape, None);
        assert_eq!((shown(&mut p), p.screen()), (12, Screen::Network));
        p.tap(KeyCode::Escape, Key::Escape, None);
        assert_eq!(p.screen(), Screen::Main);
    }

    /// All that went wrong with the fields that there were before.
    #[test]
    fn what_is_typed_stays() {
        let _clipboard = clipboard::IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let _ports = PORTS_IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let mut p = Player::new();
        p.open(Screen::Network);
        p.click(Id::ByAddress);
        p.write("play.exampxl");
        let arrow = |p: &mut Player, key| p.tap(KeyCode::F24, key, None);
        arrow(&mut p, Key::ArrowLeft);
        arrow(&mut p, Key::Backspace);
        arrow(&mut p, Key::End);
        p.write("e.com");
        assert_eq!(p.menu().lounge.address.text(), "play.example.com");
        // Clicking somewhere else, or going on with Tab, loses nothing.
        let text = p.menu().lounge.address.text();
        p.move_mouse(Vec2::new(960.0, 690.0), true);
        p.move_mouse(Vec2::new(960.0, 690.0), false);
        assert!(!p.menu().is_editing());
        assert_eq!((p.menu().lounge.address.text(), p.screen()), (text.clone(), Screen::Network));
        p.lounge().aim(Id::Address);
        p.tap(KeyCode::Tab, Key::Tab, None);
        assert_eq!((p.menu().lounge.focus, p.menu().lounge.address.text()), (Id::Join, text.clone()));
        // Copied from here, and pasted there.
        p.click(Id::Address);
        p.shortcut('a');
        p.shortcut('c');
        arrow(&mut p, Key::Backspace);
        assert_eq!(p.menu().lounge.address.text(), "", "it does not come back by itself");
        p.shortcut('v');
        p.shortcut('v');
        assert_eq!(p.menu().lounge.address.text(), text.repeat(2));
        assert_eq!(clipboard::paste(), Some(text));
    }

    #[test]
    fn the_mouse_marks_text() {
        let (fonts, atlas) = (Fonts::new(), Atlas::parse(include_str!(asset!("pictures/sprites.pack"))));
        let mut p = Player::new();
        p.0.world_mut().resource_mut::<Settings>().address = "play.example.com".into();
        p.open(Screen::Network);
        p.choose(Id::ByAddress);
        // Where the letters are is known once they are drawn.
        let world = p.0.world_mut();
        let settings = world.resource::<Settings>().clone();
        let menu = &mut *world.resource_mut::<Menu>();
        menu.lounge.draw(&mut Canvas::default(), &atlas, &fonts, Screen::Network, &menu.party, &settings, 0.0, None, 0.0);
        let (_, _, places) = menu.lounge.places.iter().find(|p| p.0 == Id::Address).unwrap().clone();
        let y = menu.lounge.area(Id::Address, Screen::Network, &menu.party, &settings).unwrap().center().y;
        let at = |i: usize| Vec2::new(places[i] + 1.0, y);
        assert_eq!(places.len(), 17);
        p.move_mouse(at(5), true);
        p.move_mouse(at(9), true);
        p.move_mouse(at(12), true);
        p.move_mouse(at(12), false);
        p.move_mouse(at(2), false);
        assert_eq!(p.menu().lounge.address.marked(), 5..12);
        p.write("w");
        assert_eq!(p.menu().lounge.address.text(), "play.w.com");
        // Twice for a word.
        for is_down in [true, false, true, false] {
            p.move_mouse(at(1), is_down);
        }
        assert_eq!(p.menu().lounge.address.marked(), 0..4);
    }

    #[test]
    fn gamepads_can_type() {
        let _ports = PORTS_IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let mut p = Player::new();
        let pad = p.plug_in();
        p.push(pad, GamepadButton::South);
        p.open(Screen::Network);
        p.lounge().aim(Id::ByAddress);
        p.push(pad, GamepadButton::South);
        assert_eq!((p.menu().lounge.letters, p.menu().lounge.focus), (Some(Id::Address), Id::Key('g')));
        for button in [GamepadButton::South, GamepadButton::DPadRight, GamepadButton::South, GamepadButton::South, GamepadButton::West] {
            p.push(pad, button);
        }
        assert_eq!(p.menu().lounge.address.text(), "gh");
        p.push(pad, GamepadButton::Start);
        assert_eq!((p.menu().lounge.letters, p.menu().lounge.dialog.is_some()), (None, true));
        p.push(pad, GamepadButton::Start);
        assert_eq!((p.menu().lounge.dialog.is_some(), p.screen()), (false, Screen::Network));
    }

    #[test]
    fn games_on_this_network_can_have_a_password() {
        let _ports = PORTS_IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let visits = crate::visits::TestFile::new("password");
        let mut all = [0; 2].map(|_| Player::with_visits(&visits.0));
        all[0].open(Screen::Network);
        all[0].click(Id::Host);
        assert_eq!((all[0].screen(), all[0].settings().is_locked), (Screen::Hosting, false));
        let usual = all[0].settings().password.clone();
        assert!(is_password(&usual), "there is one to begin with");
        all[0].click(Id::Locked);
        all[0].click(Id::NewPassword);
        assert_ne!(all[0].settings().password, usual);
        all[0].click(Id::Password);
        all[0].shortcut('a');
        all[0].tap(KeyCode::Backspace, Key::Backspace, None);
        // Not without one.
        all[0].click(Id::Start);
        assert_eq!(all[0].screen(), Screen::Hosting);
        all[0].click(Id::Password);
        all[0].write("open sesame");
        all[0].click(Id::Start);
        assert_eq!((all[0].screen(), all[0].settings().host_password().as_deref()), (Screen::Lobby, Some("open sesame")));

        all[1].open(Screen::Network);
        wait(&mut all, "game in the list", |a| !a[1].menu().party.games.is_empty());
        let (key, is_locked) = (all[1].menu().party.games[0].host, all[1].menu().party.games[0].found.is_locked);
        assert!(is_locked);
        all[1].click(Id::Game(key));
        let asks = |p: &Player, wrong: bool| matches!(p.menu().lounge.dialog, Some(Dialog::Password { is_wrong, .. }) if is_wrong == wrong);
        assert!(asks(&all[1], false));
        all[1].write("sesame");
        all[1].tap(KeyCode::Enter, Key::Enter, None);
        wait(&mut all, "refusal", |a| asks(&a[1], true));
        assert_eq!(all[1].menu().lounge.secret.text(), "sesame", "perhaps only one letter is wrong");
        all[1].shortcut('a');
        all[1].write("Open Sesame");
        all[1].click(Id::Join);
        wait(&mut all, "guest", |a| a[1].screen() == Screen::Lobby && a[0].menu().party.players() == 2);
        wait(&mut all, "latency", |a| a.iter().all(|p| matches!(p.menu().party.latencies, [Latency::Host, Latency::Known(1..), ..])));

        // Next time it is known already, also after the game was closed and started again.
        all[1].click(Id::Leave);
        assert_eq!(all[1].screen(), Screen::Network);
        all[1] = Player::with_visits(&visits.0);
        all[1].open(Screen::Network);
        wait(&mut all, "game in the list", |a| !a[1].menu().party.games.is_empty() && a[0].menu().party.players() == 1);
        all[1].click(Id::Game(key));
        wait(&mut all, "guest", |a| a[1].screen() == Screen::Lobby);
        // Unless it is another one now. Who is in already stays.
        all[0].click(Id::ChangePassword);
        all[0].write("tiger 5");
        all[0].tap(KeyCode::Enter, Key::Enter, None);
        assert_eq!((all[0].screen(), all[0].settings().password.as_str()), (Screen::Lobby, "tiger 5"));
        wait(&mut all, "guest", |a| a[0].menu().party.players() == 2);
        all[1].click(Id::Leave);
        wait(&mut all, "game in the list", |a| !a[1].menu().party.games.is_empty());
        all[1].click(Id::Game(key));
        wait(&mut all, "refusal", |a| asks(&a[1], true));
        all[1].press(KeyCode::Escape);
        assert!(all[1].menu().lounge.dialog.is_none());
        all[0].click(Id::ChangePassword);
        all[0].click(Id::NoPassword);
        wait(&mut all, "open game", |a| a[1].menu().party.games.first().is_some_and(|g| !g.found.is_locked));
        all[1].click(Id::Game(key));
        wait(&mut all, "guest", |a| a[1].screen() == Screen::Lobby);
    }

    #[test]
    fn joining_can_be_given_up() {
        let _ports = PORTS_IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let mut all = [Player::new()];
        all[0].open(Screen::Network);
        let join = |all: &mut [Player; 1], address: &str| {
            all[0].choose(Id::ByAddress);
            all[0].write(address);
            all[0].press(KeyCode::Enter);
        };
        // Nobody is there.
        join(&mut all, "127.0.0.1:9");
        wait(&mut all, "attempt", |a| a[0].menu().party.is_guest);
        all[0].press(KeyCode::Escape);
        assert_eq!((all[0].menu().party.is_guest, all[0].menu().lounge.dialog.is_some(), all[0].screen()), (false, false, Screen::Network));
        join(&mut all, "nobody.example");
        wait(&mut all, "answer", |a| a[0].message().is_some());
        assert_eq!(all[0].message(), Some("There is no computer of that name."));
        all[0].press(KeyCode::Enter);
        assert_eq!(all[0].message(), None);
    }

    /// By way of a real server on this computer.
    #[test]
    fn plays_over_a_server() {
        let _ports = PORTS_IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let server = boomboom_relay::Settings { address: std::net::Ipv4Addr::LOCALHOST, port: 0, ..Default::default() };
        let server = boomboom_relay::Server::bind(&server).unwrap();
        let (address, stop) = (server.address().unwrap().to_string(), server.stop_flag());
        let running = std::thread::spawn(|| server.run().unwrap());
        let note = |p: &Player| p.menu().party.server_note.clone();

        // Everybody adds the server first.
        let mut all = [Player::new(), Player::new(), Player::new()];
        for p in &mut all {
            p.open(Screen::Network);
            p.click(Id::OnlineTab);
            p.click(Id::Advanced);
            assert_eq!(p.screen(), Screen::Relays);
            p.click(Id::NewRelay);
            p.write("not a server!");
            assert_eq!(p.menu().lounge.new_relay.text(), "notaserver");
            p.shortcut('a');
            p.write("a..b");
            p.click(Id::Add);
            assert!(p.menu().lounge.note.is_some() && p.settings().relays.is_empty());
            p.shortcut('a');
            p.write(&address);
            p.tap(KeyCode::Enter, Key::Enter, None);
            assert_eq!((p.settings().relay(), p.settings().relays.len()), (address.as_str(), 1));
        }
        wait(&mut all, "latencies", |a| a.iter().all(|p| p.menu().party.relays.get(1).is_some_and(|h| h.ping.is_some())));
        // The usual one is not asked in tests.
        assert_eq!(all[0].menu().party.relays[0].trouble, Some("Not found"));
        all[2].click(Id::Relay(0));
        assert_eq!(all[2].settings().server, "");
        all[2].click(Id::Relay(1));
        for p in &mut all {
            p.click(Id::Back);
            assert_eq!(p.screen(), Screen::Network);
        }
        wait(&mut all, "answer from the server", |a| a.iter().all(|p| note(p).starts_with("Nobody")));

        all[0].click(Id::Host);
        all[0].click(Id::Locked);
        let password = all[0].settings().password.clone();
        let name = show_name(all[0].menu().lounge.name);
        all[0].click(Id::Start);
        assert_eq!(all[0].screen(), Screen::Lobby);
        wait(&mut all, "game in the list", |a| a[1..].iter().all(|p| p.menu().party.listed.first().is_some_and(|g| g.status.is_locked)));
        let id = all[1].menu().party.listed[0].id;
        assert_eq!(show_name(all[1].menu().party.listed[0].name), name);
        for p in &mut all[1..] {
            p.click(Id::Game(id as u64));
            p.write(&password);
            p.tap(KeyCode::Enter, Key::Enter, None);
        }
        wait(&mut all, "guests", |a| a.iter().all(|p| p.menu().party.players() == 3 && p.screen() == Screen::Lobby && p.menu().party.name == name));

        // A round.
        all[0].choose(Id::Play);
        assert_eq!(all[0].screen(), Screen::Levels);
        all[0].hold(KeyCode::Enter, 20);
        wait(&mut all, "round", |a| a.iter().all(|p| p.players() == 3 && p.screen() == Screen::Playing));

        // The host does not want the last one any more, wherever they try.
        all[0].0.world_mut().resource_mut::<Online>().remove(2);
        wait(&mut all, "removal", |a| a[2].message().is_some() || a[1].message().is_some());
        let gone = if all[2].message().is_some() { 2 } else { 1 };
        assert_eq!((all[gone].message(), all[gone].screen()), (Some("The host has removed you from the game."), Screen::Network));
        all[gone].press(KeyCode::Enter);
        wait(&mut all, "game in the list", |a| !a[gone].menu().party.listed.is_empty());
        all[gone].click(Id::Game(id as u64));
        wait(&mut all, "refusal", |a| a[gone].message().is_some());
        assert_eq!(all[gone].message(), Some("The host has removed you from the game."));
        let other = 3 - gone;
        assert_eq!((all[other].players(), all[other].screen()), (3, Screen::Playing), "the others go on");

        // The host leaves.
        all[0].0.world_mut().run_system_cached(|mut o: ResMut<Online>, mut m: ResMut<Menu>, mut s: ResMut<Scores>| o.leave(&mut m.party, &mut s)).unwrap();
        wait(&mut all, "end", |a| a[other].message().is_some());
        assert_eq!(all[other].message(), Some("The host has left."));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        running.join().unwrap();
        // Without the server this takes a few seconds to notice.
        wait(&mut all, "trouble", |a| note(&a[gone]).contains("does not answer"));
    }
}
