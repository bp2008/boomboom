//! Playing with other computers: sockets, and what the menus show about them. How rounds stay the
//! same everywhere is in crates/net.

use crate::{
    adapters::{Adapter, Watch},
    input::Input,
    lan::{self, Reception, Seeker, show_address},
    line::Line,
    lounge::Target,
    menu::{Menu, Screen},
    players::{Source, Sources},
    relays::{Health, Pinger},
    round::Round,
    settings::{Scores, Settings},
    visits::{Visit, Visits},
    wire::{Letter, Wire, now},
};
use bevy::{
    prelude::*,
    winit::{UpdateMode, WinitSettings},
};
use boomboom_net::{
    Device, Game, Guest, Host, NOBODY, Names, Ping, Reason, Seat, THE_HOST,
    relay::{Listed, Name, Status, is_behind, show_name, the_host},
};
use boomboom_rules::MAX_PLAYERS;
use std::net::SocketAddr;

/// Tests with several computers share the ports.
#[cfg(test)]
pub static PORTS_IN_USE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Default)]
enum Role {
    #[default]
    Alone,
    /// Perhaps also with guests from the internet.
    Host(Reception, Box<Host>, Option<Box<Line>>),
    Guest(Way, Box<Guest>),
}

/// How a guest reaches the host.
enum Way {
    Direct(Wire),
    Relay(Box<Line>),
}

impl Way {
    fn receive(&mut self) -> Vec<Letter> {
        match self {
            Way::Direct(wire) => wire.receive(),
            Way::Relay(line) => line.receive(),
        }
    }
    fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        match self {
            Way::Direct(wire) => wire.send(to, bytes),
            Way::Relay(line) => line.send(to, bytes),
        }
    }
}

fn send_as_host(reception: &mut Reception, line: &mut Option<Box<Line>>, host: &mut Host) {
    for (to, bytes) in host.take_messages(now()) {
        match line {
            Some(line) if is_behind(to) => line.send(to, &bytes),
            _ if is_behind(to) => {}
            _ => reception.send(to, &bytes),
        }
    }
}

#[derive(Resource, Default)]
pub struct Online {
    role: Role,
    seeker: Option<Seeker>,
    /// To the server whose games are on the screen.
    line: Option<Box<Line>>,
    pinger: Option<Pinger>,
    /// The adapters, while somebody chooses among them before there is a game.
    watch: Option<Watch>,
    /// What was won before this computer joined others, for afterwards.
    kept: Scores,
    /// The game that we are guests of, as it was chosen, and where it is.
    key: u64,
    place: String,
    /// To know it again.
    pub visits: Visits,
    /// What was noted there last, and the password.
    noted: (Option<Visit>, Option<String>),
}

/// How long messages take between a player's computer and the host.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Latency {
    /// Nobody is there, or nobody has to send anything.
    #[default]
    None,
    /// At the host's own computer.
    Host,
    /// Not measured yet.
    Unknown,
    Known(Ping),
    /// Nothing comes from there any more. Their place is kept for a while.
    Lost,
}

impl Latency {
    pub fn text(self) -> String {
        match self {
            Latency::None => String::new(),
            Latency::Host => "Host".into(),
            Latency::Unknown => "...".into(),
            Latency::Lost => "Reconnecting".into(),
            Latency::Known(ping) => show_ping(ping as f64 / 10_000.0),
        }
    }
}

/// For people, from seconds.
pub fn show_ping(seconds: f64) -> String {
    match seconds * 1000.0 {
        ms if ms < 0.95 => "<1 ms".into(),
        ms if ms < 9999.0 => format!("{ms:.0} ms"),
        _ => ">9 s".into(),
    }
}

/// Why something did not work, or why it is over.
#[derive(Clone, PartialEq, Debug)]
pub enum Trouble {
    /// That game takes a password. Whether we had one that was wrong.
    Password(bool),
    Other(String),
}

/// What the menus need to know.
#[derive(Default)]
pub struct Party {
    pub is_host: bool,
    pub is_guest: bool,
    /// Whether the host has let us in.
    pub is_in: bool,
    /// What the game is called.
    pub name: String,
    /// Where the host is, if that is on this network.
    pub address: String,
    /// Who has which slot.
    pub seats: [Seat; MAX_PLAYERS],
    /// Who of them we are.
    pub you: u8,
    /// Those who are there but not in the current round, by slot, with what they are called.
    pub waiting: Vec<(usize, String)>,
    /// What others need to know to get in, if anything.
    pub password: Option<String>,
    /// And what they are called.
    pub names: Names,
    /// And how far away they are.
    pub latencies: [Latency; MAX_PLAYERS],
    /// At a guest, the slots that the host has given to those here, by the slot they have here.
    pub own: [Option<usize>; MAX_PLAYERS],
    /// Has no player in the current round.
    pub is_watching: bool,
    pub is_catching_up: bool,
    /// The host has not been heard of for a while.
    pub is_waiting: bool,
    /// Games on this network.
    pub games: Vec<lan::Game>,
    /// Games on the server. Like the others in an order that does not change while somebody chooses.
    pub listed: Vec<Listed>,
    /// What the server says about that.
    pub server_note: String,
    /// The game goes through a server, or is there as well.
    pub is_relayed: bool,
    /// The one that is used at the moment.
    pub relay: Health,
    /// All that can be chosen, in the order of [`Settings::relays`].
    pub relays: Vec<Health>,
    pub adapters: Vec<Adapter>,
    /// Where others find our game.
    pub port: u16,
    /// What went wrong last.
    pub trouble: Option<Trouble>,
}

impl Party {
    pub fn is_online(&self) -> bool {
        self.is_host || self.is_guest
    }
    /// What to say on top of the round, if anything.
    pub fn note(&self, paused: bool) -> Option<&'static str> {
        match self {
            Party { is_guest: false, .. } => None,
            Party { is_waiting: true, .. } => Some("The connection is interrupted. Trying to get it back ..."),
            Party { is_catching_up: true, .. } => Some("Catching up..."),
            _ if paused => Some("The host has paused the game."),
            _ => None,
        }
    }
    pub fn players(&self) -> usize {
        self.seats.iter().filter(|s| s.owner != NOBODY).count()
    }
}

fn explain(reason: Reason) -> Trouble {
    let text = match reason {
        Reason::NeedsPassword => return Trouble::Password(false),
        Reason::WrongPassword => return Trouble::Password(true),
        Reason::Version => "The other computer has another version of BoomBoom.",
        Reason::Full => "There is no more room in that game.",
        Reason::NoAnswer => "There is no answer from that computer.",
        Reason::Lost => "The connection was lost.",
        Reason::HostLeft => "The host has left.",
        Reason::Removed => "The host has removed you from the game.",
        Reason::TooLate => "You were away for too long, so your place was given up. You can join again.",
        Reason::Differs => "The game was not the same on both computers any more.",
    };
    Trouble::Other(text.into())
}

const NO_NETWORK: &str = "The network cannot be used.";

impl Online {
    pub fn new(visits: Visits) -> Self {
        Online { visits, ..default() }
    }
    pub fn is_guest(&self) -> bool {
        matches!(self.role, Role::Guest(..))
    }
    pub fn host(&mut self) -> Option<&mut Host> {
        if let Role::Host(_, host, _) = &mut self.role { Some(host) } else { None }
    }
    /// The round that is played with others.
    pub fn game(&self) -> Option<&Game> {
        match &self.role {
            Role::Alone => None,
            Role::Host(_, host, _) => host.game(),
            Role::Guest(_, guest) => guest.game(),
        }
    }
    pub fn guest(&mut self) -> Option<&mut Guest> {
        if let Role::Guest(_, guest) = &mut self.role { Some(guest) } else { None }
    }

    /// Lets others join from now on, those on this network and perhaps also people elsewhere.
    pub fn open(&mut self, name: Name, is_online: bool, settings: &Settings, party: &mut Party, session: &mut Scores) -> bool {
        let line = if is_online { self.line.take().or_else(|| Line::open(settings.relay()).map(Box::new)) } else { None };
        let reception = Reception::open(&settings.adapters_off);
        let Some(reception) = reception.filter(|_| line.is_some() == is_online) else {
            self.line = line;
            party.trouble = Some(Trouble::Other(NO_NETWORK.into()));
            return false;
        };
        info!("Hosting on port {}", reception.port);
        let mut host = Host::default();
        host.set_name(name);
        host.set_password(settings.host_password());
        let line = line.map(|mut line| {
            line.client.host(name, now());
            line
        });
        *party = Party { is_host: true, is_in: true, is_relayed: is_online, name: show_name(name), port: reception.port, ..default() };
        self.role = Role::Host(reception, Box::new(host), line);
        self.settle_in(session);
        true
    }

    /// Who is in already stays.
    pub fn set_password(&mut self, password: Option<String>) {
        if let Some(host) = self.host() {
            host.set_password(password);
        }
    }

    pub fn join(&mut self, target: &Target, key: u64, name: &str, password: Option<String>, people: u8, party: &mut Party, session: &mut Scores) -> bool {
        let time = now();
        let (way, address) = match target {
            Target::Direct { to, own } => {
                // Through the same adapter through which it was found.
                let wire = own.map_or_else(|| Wire::toward(to.ip()), |own| Wire::open(own));
                (wire.ok().map(Way::Direct), *to)
            }
            Target::Relay(id) => {
                let line = self.line.take().map(|mut line| {
                    line.client.join(*id, time);
                    Way::Relay(line)
                });
                (line, the_host())
            }
        };
        let Some(way) = way else {
            party.trouble = Some(Trouble::Other(NO_NETWORK.into()));
            return false;
        };
        let is_relayed = matches!(way, Way::Relay(_));
        let mut guest = Guest::new(address, people, password, time);
        let place = place_of(target);
        // Whoever was there a moment ago gets their players back.
        guest.come_back(self.visits.tokens(key, &place));
        self.role = Role::Guest(way, Box::new(guest));
        (self.key, self.place, self.noted) = (key, place, default());
        self.settle_in(session);
        // The list stays, as it is still to be seen behind the message that this takes a moment.
        let (games, listed) = (std::mem::take(&mut party.games), std::mem::take(&mut party.listed));
        let address = if is_relayed { String::new() } else { show_address(address) };
        *party = Party { is_guest: true, is_relayed, address, name: name.into(), games, listed, ..default() };
        true
    }

    /// Throws out whoever has this slot, with everybody at the same computer.
    pub fn remove(&mut self, slot: usize) {
        if let Role::Host(reception, host, line) = &mut self.role
            && !matches!(host.seats()[slot].owner, NOBODY | THE_HOST)
            && let Some(address) = host.remove(host.seats()[slot].owner)
        {
            send_as_host(reception, line, host);
            if let Some(line) = line.as_mut().filter(|_| is_behind(address)) {
                line.client.remove(address);
            }
        }
    }

    /// Takes another way to a game on this network, or the best one again.
    pub fn choose_way(&mut self, game: u64, way: Option<(std::net::IpAddr, SocketAddr)>) {
        if let Some(seeker) = &mut self.seeker {
            seeker.choose(game, way);
        }
    }

    fn settle_in(&mut self, session: &mut Scores) {
        self.kept = std::mem::take(session);
        (self.seeker, self.line, self.pinger, self.watch) = (None, None, None, None);
    }

    /// Says goodbye.
    pub fn leave(&mut self, party: &mut Party, session: &mut Scores) {
        if let Role::Guest(_, guest) = &mut self.role {
            guest.leave();
            if let Some(token) = guest.token() {
                self.visits.forget(token);
            }
        }
        self.close(party, session);
    }

    /// The program ends. Somebody may just want to start it again, and then their place is still theirs.
    fn go_away(&mut self, party: &mut Party, session: &mut Scores) {
        if let Role::Guest(_, guest) = &mut self.role {
            guest.go_away();
        }
        self.close(party, session);
    }

    fn close(&mut self, party: &mut Party, session: &mut Scores) {
        match &mut self.role {
            Role::Alone => return,
            Role::Host(reception, host, line) => {
                host.leave();
                send_as_host(reception, line, host);
                line.iter_mut().for_each(|l| l.leave());
            }
            Role::Guest(way, guest) => {
                guest.take_messages().iter().for_each(|bytes| way.send(guest.host(), bytes));
                if let Way::Relay(line) = way {
                    line.leave();
                }
            }
        }
        self.role = Role::Alone;
        *session = std::mem::take(&mut self.kept);
        *party = Party { games: std::mem::take(&mut party.games), listed: std::mem::take(&mut party.listed), ..default() };
    }

    /// Finds out whatever the current screen shows about games of others.
    fn look_around(&mut self, menu: &mut Menu, settings: &Settings) {
        let party = &mut menu.party;
        let is_alone = matches!(self.role, Role::Alone);
        if is_alone && menu.screen == Screen::Network && !settings.is_online_tab {
            let seeker = self.seeker.get_or_insert_with(Seeker::new);
            seeker.look();
            party.games = seeker.games();
        } else if self.seeker.take().is_some() && is_alone {
            party.games.clear();
        }

        if is_alone && settings.is_online_tab && matches!(menu.screen, Screen::Network | Screen::Hosting | Screen::Relays) {
            self.look_online(settings.relay(), party);
        } else if self.line.take().is_some() && is_alone {
            party.listed.clear();
        }

        if menu.screen == Screen::Relays {
            let servers = || settings.all_relays();
            let line = self.line.as_ref();
            let is_measured = |server: &str| line.is_some_and(|l| l.server == server);
            let pinger = self.pinger.get_or_insert_default();
            pinger.look(servers().filter(|s| !is_measured(s)));
            // Whatever is known already need not be asked again.
            party.relays = servers().map(|s| line.filter(|_| is_measured(s)).map_or_else(|| pinger.health(s), |l| l.health())).collect();
        } else {
            self.pinger = None;
        }

        match &mut self.role {
            Role::Host(reception, ..) => party.adapters = reception.adapters().to_vec(),
            Role::Alone if matches!(menu.screen, Screen::Hosting | Screen::Adapters) => {
                let is_new = self.watch.is_none();
                let watch = self.watch.get_or_insert_with(|| Watch::new(now()));
                if watch.look(now()) || is_new {
                    party.adapters = watch.all.clone();
                }
            }
            _ => self.watch = None,
        }
    }

    /// Keeps the list of games on the server up to date.
    fn look_online(&mut self, server: &str, party: &mut Party) {
        if self.line.as_ref().is_some_and(|l| l.server != server) {
            (self.line, party.listed) = (None, vec![]);
        }
        if self.line.is_none() {
            self.line = Line::open(server).map(Box::new);
        }
        let Some(line) = &mut self.line else {
            party.server_note = NO_NETWORK.into();
            return;
        };
        line.receive();
        line.tell();
        (party.server_note, party.relay) = (line.describe(), line.health());
        if line.trouble().is_some() {
            party.listed.clear();
        } else if let Some(list) = line.client.list() {
            // Those that were there before stay where they are.
            party.listed.retain_mut(|old| list.games.iter().find(|g| g.id == old.id).inspect(|g| *old = **g).is_some());
            let new: Vec<Listed> = list.games.iter().filter(|g| party.listed.iter().all(|old| old.id != g.id)).copied().collect();
            party.listed.extend(new);
        }
    }
}

/// To know a game again, also after the program was started anew.
pub fn place_of(target: &Target) -> String {
    match target {
        Target::Direct { to, .. } => to.to_string(),
        Target::Relay(id) => format!("relay:{id}"),
    }
}

/// Takes in what others sent, and moves the menu along with it.
#[allow(clippy::too_many_arguments)]
pub fn listen(
    mut online: ResMut<Online>,
    mut menu: ResMut<Menu>,
    mut round: ResMut<Round>,
    mut session: ResMut<Scores>,
    mut input: ResMut<Input>,
    settings: Res<Settings>,
) {
    let online = &mut *online;
    let menu = &mut *menu;
    online.look_around(menu, &settings);
    if online.is_guest() {
        // It is up to the host who plays, and their computer plays the bots.
        input.seats.iter_mut().for_each(|s| *s = s.filter(|s| s.is_person()));
    }
    let people = input.seats.map(|s| s.is_some());
    input.guests = default();
    match &mut online.role {
        Role::Alone => {}
        Role::Host(reception, host, line) => {
            reception.look(now(), &settings.adapters_off);
            for (door, letter) in reception.receive() {
                reception.let_in(door, letter.from);
                host.receive(letter.from, &letter.bytes, letter.at);
                // At once, as the next one may ask from the same place at another door.
                send_as_host(reception, line, host);
            }
            if let Some(line) = line {
                for letter in line.receive() {
                    host.receive(letter.from, &letter.bytes, letter.at);
                }
                menu.party.server_note = line.trouble().map(|t| t.0.into()).unwrap_or_default();
                menu.party.relay = line.health();
            }
            if round.can_change_seats() {
                host.set_devices(devices(&input.seats));
                host.set_names(input.names());
                host.arrange(&people);
            } else {
                host.reserve(&people);
            }
            menu.party.seats = *host.seats();
            menu.party.names = *host.names();
            menu.party.latencies = latencies(host.seats());
            menu.party.password = host.password().map(String::from);
            input.guests = host.seats().each_ref().map(|s| s.owner != NOBODY && s.owner != THE_HOST);
        }
        Role::Guest(way, guest) => {
            for letter in way.receive() {
                guest.receive(letter.from, &letter.bytes, letter.at);
            }
            // The server knows better what is wrong than somebody who only hears nothing.
            let trouble = match way {
                Way::Relay(line) => line.trouble().filter(|t| !t.1 || guest.is_over().is_some()).map(|t| Trouble::Other(t.0.into())),
                Way::Direct(_) => None,
            };
            if let Some(trouble) = trouble.filter(|_| !matches!(guest.is_over(), Some(Reason::NeedsPassword | Reason::WrongPassword))).or(guest.is_over().map(explain)) {
                if guest.is_over() == Some(Reason::WrongPassword) {
                    online.visits.forget_password(online.key, &online.place);
                }
                online.leave(&mut menu.party, &mut session);
                round.leave();
                menu.party.trouble = Some(trouble);
                if menu.screen != Screen::Network {
                    menu.open(Screen::Network);
                }
                return;
            }
            // Everybody here is known by the slot that they have here. The host says which one that is there.
            guest.set_people(bits(&people));
            guest.set_gamepads(bits(&input.seats.map(|s| s.is_some_and(Source::is_pad))));
            guest.set_names(input.names());
            if let Some((token, game)) = guest.token().zip(guest.host_id()).filter(|_| guest.is_in()) {
                let visit = Visit { game, place: online.place.clone(), token, people: input.seats };
                let password = guest.password().map(String::from);
                if online.noted.0.as_ref() != Some(&visit) {
                    online.visits.note(&visit);
                }
                if let Some(password) = password.as_ref().filter(|p| online.noted.1.as_ref() != Some(*p)) {
                    online.visits.note_password(game, &online.place, password);
                }
                online.noted = (Some(visit), password);
            }
            let (wins, ties) = guest.wins();
            (session.wins, session.ties) = (*wins, ties);
            let party = &mut menu.party;
            party.is_in = guest.is_in();
            (party.seats, party.you) = (*guest.seats(), guest.you());
            party.password = guest.password().map(String::from);
            party.names = *guest.names();
            party.latencies = latencies(guest.seats());
            for (latency, seat) in party.latencies.iter_mut().zip(guest.seats()) {
                if seat.owner == guest.you() && !seat.is_lost && guest.ping() > 0 {
                    // Nobody knows that better.
                    *latency = Latency::Known(guest.ping());
                }
            }
            if let Some(name) = guest.name() {
                party.name = show_name(name);
            }
            party.own = std::array::from_fn(|person| guest.seats().iter().position(|s| people[person] && (s.owner, s.index as usize) == (guest.you(), person)));
            party.is_waiting = guest.silence(now()) > 1.0;
            let game = guest.game();
            party.is_watching = game.is_some_and(|g| (0..MAX_PLAYERS).all(|i| g.yours(i).is_none()));
            party.is_catching_up = game.is_some_and(|g| g.is_catching_up());
            if party.is_in && menu.screen == Screen::Network {
                menu.open(Screen::Lobby);
            }
            // The host decides when everybody plays, and when nobody does.
            match (game.is_some(), round.rules.is_some()) {
                (true, false) => menu.open(Screen::Playing),
                (false, true) => menu.open(Screen::Lobby),
                _ => {}
            }
        }
    }
    let round = &*round;
    let is_there = |slot: usize| menu.party.seats[slot].owner != NOBODY || !menu.party.is_guest && people[slot];
    menu.party.waiting = match &round.rules {
        Some(rules) if !round.is_replay && !round.is_settled => {
            let plays = |slot: usize| round.slots.iter().zip(&rules.players).any(|(s, p)| *s == slot && !p.is_gone);
            (0..MAX_PLAYERS).filter(|slot| is_there(*slot) && !plays(*slot)).map(|slot| (slot, menu.name(slot, &input))).collect()
        }
        _ => vec![],
    };
}

/// A bit for each slot.
pub fn bits(all: &[bool; MAX_PLAYERS]) -> u8 {
    all.iter().enumerate().fold(0, |bits, (i, is)| bits | (*is as u8) << i)
}

fn latencies(seats: &[Seat; MAX_PLAYERS]) -> [Latency; MAX_PLAYERS] {
    seats.map(|seat| match seat.owner {
        NOBODY => Latency::None,
        // Bots play at the host, too.
        THE_HOST if seat.device == Device::Bot => Latency::None,
        THE_HOST => Latency::Host,
        _ if seat.is_lost => Latency::Lost,
        _ if seat.ping == 0 => Latency::Unknown,
        _ => Latency::Known(seat.ping),
    })
}

/// A window behind others is usually shown less often. But others may depend on this computer.
pub fn stay_awake(online: Res<Online>, mut settings: ResMut<WinitSettings>, mut usual: Local<Option<UpdateMode>>) {
    let usual = *usual.get_or_insert(settings.unfocused_mode);
    let mode = if matches!(online.role, Role::Alone) { usual } else { UpdateMode::Continuous };
    if settings.unfocused_mode != mode {
        settings.unfocused_mode = mode;
    }
}

/// Sends everybody the news, after the round has moved on.
pub fn tell(mut online: ResMut<Online>, round: Res<Round>, session: Res<Scores>) {
    let now = now();
    match &mut online.role {
        Role::Alone => {}
        Role::Host(reception, host, line) => {
            let wins = std::array::from_fn(|slot| session.wins_of(slot, &host.names()[slot]));
            host.tell(now, round.paused, &wins, session.ties);
            send_as_host(reception, line, host);
            reception.pass_on(host.shortcut());
            if let Some(line) = line {
                let players = host.players();
                line.client.set_status(Status {
                    players: players as u8,
                    has_room: host.has_room(),
                    is_playing: round.rules.is_some(),
                    is_locked: host.is_locked(),
                    ping: 0,
                });
                line.tell();
            }
        }
        Role::Guest(way, guest) => {
            guest.tell(now);
            guest.take_messages().iter().for_each(|bytes| way.send(guest.host(), bytes));
            if let Way::Relay(line) = way {
                line.tell();
            }
        }
    }
}

/// The game is being closed.
pub fn quit(mut exit: MessageReader<AppExit>, mut online: ResMut<Online>, mut menu: ResMut<Menu>, mut session: ResMut<Scores>) {
    if exit.read().count() > 0 {
        online.go_away(&mut menu.party, &mut session);
    }
}

/// The host's part in starting a round: seats for everybody.
pub fn arrange(host: &mut Host, input: &mut Input) -> usize {
    input.sources = input.seats;
    host.set_devices(devices(&input.seats));
    host.set_names(input.names());
    host.arrange(&input.sources.map(|s| s.is_some()));
    host.players()
}

fn devices(seats: &Sources) -> [Device; MAX_PLAYERS] {
    seats.map(|s| match s {
        None => Device::Unknown,
        Some(Source::Pad(_)) => Device::Gamepad,
        Some(Source::Keys(_)) => Device::Keyboard,
        Some(Source::Bot(..)) => Device::Bot,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latency_is_shown_as_precisely_as_it_matters() {
        assert_eq!([0.0, 0.0004, 0.00096, 0.0124, 0.0126, 0.25, 12.0].map(show_ping), ["<1 ms", "<1 ms", "1 ms", "12 ms", "13 ms", "250 ms", ">9 s"]);
        assert_eq!([Latency::None, Latency::Host, Latency::Unknown, Latency::Known(3), Latency::Known(123)].map(Latency::text), ["", "Host", "...", "<1 ms", "12 ms"]);
    }
}
