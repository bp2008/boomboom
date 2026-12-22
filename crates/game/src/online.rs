//! Playing with other computers: sockets, and what the menus show about them. How rounds stay the
//! same everywhere is in crates/net.

use crate::{
    input::Input,
    players::Sources,
    menu::{Menu, Screen},
    round::Round,
    settings::Scores,
};
use bevy::prelude::*;
use boomboom_net::{Device, Found, Guest, Host, NOBODY, PORT, PORTS, Reason, THE_HOST, ask, found, secret};
use boomboom_rules::MAX_PLAYERS;
use std::{
    io::ErrorKind,
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
};

/// Seconds between looking for games, and until one that no longer answers disappears.
const LOOK_EVERY: f64 = 1.0;
const FORGET_AFTER: f64 = 3.5;
/// More messages than this in one frame are not from friends.
const MOST_MESSAGES: usize = 2000;

/// Tests stay inside this computer. Otherwise they would wake up the firewall.
const STAYS_HERE: bool = cfg!(any(test, feature = "capture"));
const OWN_ADDRESS: Ipv4Addr = if STAYS_HERE { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };

#[derive(Default)]
enum Role {
    #[default]
    Alone,
    Host(Wire, Box<Host>),
    Guest(Wire, Box<Guest>),
}

/// Looks for games on this network.
struct Seeker {
    wire: Wire,
    nonce: u64,
    last: f64,
}

/// A game somebody hosts on this network.
pub struct Game {
    pub address: SocketAddr,
    pub found: Found,
    seen: f64,
}

#[derive(Resource, Default)]
pub struct Online {
    role: Role,
    seeker: Option<Seeker>,
    /// What was won before this computer joined others, for afterwards.
    kept: Scores,
    now: f64,
}

/// What the menus need to know.
#[derive(Default)]
pub struct Party {
    pub is_host: bool,
    pub is_guest: bool,
    /// Whether the host has let us in.
    pub is_in: bool,
    /// That of the host, for everybody to see.
    pub address: String,
    /// Who has which slot.
    pub seats: [Option<String>; MAX_PLAYERS],
    /// At a guest, the slots that the host has given to those here, by the slot they have here.
    pub own: [Option<usize>; MAX_PLAYERS],
    /// Has no player in the current round.
    pub is_watching: bool,
    pub is_catching_up: bool,
    /// The host has not been heard of for a while.
    pub is_waiting: bool,
    pub games: Vec<Game>,
    /// What went wrong last.
    pub trouble: Option<String>,
}

impl Party {
    pub fn is_online(&self) -> bool {
        self.is_host || self.is_guest
    }
    /// What to say on top of the round, if anything.
    pub fn note(&self, paused: bool) -> Option<&'static str> {
        match self {
            Party { is_guest: false, .. } => None,
            Party { is_waiting: true, .. } => Some("Waiting for the host..."),
            Party { is_catching_up: true, .. } => Some("Catching up..."),
            _ if paused => Some("The host has paused the game."),
            _ => None,
        }
    }
    pub fn players(&self) -> usize {
        self.seats.iter().flatten().count()
    }
}

fn explain(reason: Reason) -> &'static str {
    match reason {
        Reason::Version => "The other computer has another version of BoomBoom.",
        Reason::Full => "There is no more room in that game.",
        Reason::NoAnswer => "There is no answer from that address.",
        Reason::Lost => "The connection was lost.",
        Reason::HostLeft => "The host has left.",
        Reason::Removed => "The host has removed you from the game.",
        Reason::Differs => "The game was not the same on both computers any more.",
    }
}

/// An address as people type it, with or without a port.
pub fn parse_address(text: &str) -> Option<SocketAddr> {
    let address: SocketAddrV4 = text.parse().ok().or_else(|| Some(SocketAddrV4::new(text.parse().ok()?, PORT)))?;
    (address.port() != 0 && !address.ip().is_unspecified()).then_some(address.into())
}

/// Without the usual port.
pub fn show_address(address: SocketAddr) -> String {
    if address.port() == PORT { address.ip().to_string() } else { address.to_string() }
}

/// Where others on the network can reach this computer. Nothing is sent to find out.
fn own_ip() -> Option<IpAddr> {
    if STAYS_HERE {
        return Some(OWN_ADDRESS.into());
    }
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // Reserved for examples, so nobody has it. This only asks which way it would go.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    socket.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified())
}

struct Wire {
    socket: UdpSocket,
    #[cfg(feature = "capture")]
    slow: crate::capture::Slow,
}

impl Wire {
    fn open(port: u16) -> std::io::Result<Self> {
        let socket = UdpSocket::bind((OWN_ADDRESS, port))?;
        socket.set_nonblocking(true)?;
        Ok(Wire {
            socket,
            #[cfg(feature = "capture")]
            slow: default(),
        })
    }

    fn receive(&mut self) -> Vec<(SocketAddr, Vec<u8>)> {
        #[cfg(feature = "capture")]
        self.send_late_ones();
        let mut messages = vec![];
        let mut buffer = [0; 2048];
        for _ in 0..MOST_MESSAGES {
            match self.socket.recv_from(&mut buffer) {
                Ok((length, from)) => messages.push((from, buffer[..length].to_vec())),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                // Windows reports here that an earlier message did not find anybody.
                Err(_) => {}
            }
        }
        messages
    }

    fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        #[cfg(feature = "capture")]
        {
            self.slow.pass(to, bytes);
            self.send_late_ones();
        }
        // Whatever gets lost is said again anyway.
        #[cfg(not(feature = "capture"))]
        {
            _ = self.socket.send_to(bytes, to);
        }
    }

    #[cfg(feature = "capture")]
    fn send_late_ones(&mut self) {
        for (to, bytes) in self.slow.due() {
            _ = self.socket.send_to(&bytes, to);
        }
    }
}

impl Online {
    pub fn is_hosting(&self) -> bool {
        matches!(self.role, Role::Host(..))
    }
    pub fn host(&mut self) -> Option<&mut Host> {
        if let Role::Host(_, host) = &mut self.role { Some(host) } else { None }
    }
    pub fn guest(&mut self) -> Option<&mut Guest> {
        if let Role::Guest(_, guest) = &mut self.role { Some(guest) } else { None }
    }

    /// Lets others join from now on.
    pub fn open(&mut self, party: &mut Party, session: &mut Scores) -> bool {
        let wire = (PORT..PORT + PORTS).find_map(|port| Wire::open(port).ok());
        let Some(wire) = wire else {
            party.trouble = Some("The network cannot be used.".into());
            return false;
        };
        let port = wire.socket.local_addr().map_or(PORT, |a| a.port());
        let address = own_ip().map_or("unknown address".into(), |ip| show_address((ip, port).into()));
        info!("Hosting on port {port}");
        self.role = Role::Host(wire, default());
        self.settle_in(session);
        *party = Party { is_host: true, is_in: true, address, ..default() };
        true
    }

    pub fn join(&mut self, address: SocketAddr, people: usize, party: &mut Party, session: &mut Scores) -> bool {
        let Ok(wire) = Wire::open(0) else {
            party.trouble = Some("The network cannot be used.".into());
            return false;
        };
        self.role = Role::Guest(wire, Box::new(Guest::new(address, people, self.now)));
        self.settle_in(session);
        *party = Party { is_guest: true, address: show_address(address), ..default() };
        true
    }

    fn settle_in(&mut self, session: &mut Scores) {
        self.kept = std::mem::take(session);
        self.seeker = None;
    }

    /// Says goodbye.
    pub fn leave(&mut self, party: &mut Party, session: &mut Scores) {
        match &mut self.role {
            Role::Alone => return,
            Role::Host(wire, host) => {
                host.leave();
                host.take_messages().iter().for_each(|(to, bytes)| wire.send(*to, bytes));
            }
            Role::Guest(wire, guest) => {
                guest.leave();
                guest.take_messages().iter().for_each(|bytes| wire.send(guest.host(), bytes));
            }
        }
        self.role = Role::Alone;
        *session = std::mem::take(&mut self.kept);
        *party = default();
    }

    fn look_around(&mut self, party: &mut Party) {
        let now = self.now;
        if self.seeker.is_none() {
            let wire = Wire::open(0).and_then(|w| w.socket.set_broadcast(true).map(|()| w));
            self.seeker = wire.ok().map(|wire| Seeker { wire, nonce: secret(), last: f64::MIN });
        }
        let Some(seeker) = &mut self.seeker else { return };
        if now - seeker.last > LOOK_EVERY {
            seeker.last = now;
            let everybody = if STAYS_HERE { OWN_ADDRESS } else { Ipv4Addr::BROADCAST };
            for port in PORT..PORT + PORTS {
                seeker.wire.send((everybody, port).into(), &ask(seeker.nonce));
            }
        }
        for (address, bytes) in seeker.wire.receive() {
            let Some(found) = found(&bytes, seeker.nonce) else { continue };
            let game = Game { address, found, seen: now };
            if let Some(known) = party.games.iter_mut().find(|g| g.address == address) {
                *known = game;
            } else if party.games.len() < 4 {
                // As many as fit on the screen.
                party.games.push(game);
            }
        }
        party.games.retain(|g| now - g.seen < FORGET_AFTER);
    }
}

/// Takes in what others sent, and moves the menu along with it.
pub fn listen(
    mut online: ResMut<Online>,
    mut menu: ResMut<Menu>,
    mut round: ResMut<Round>,
    mut session: ResMut<Scores>,
    mut input: ResMut<Input>,
    time: Res<Time<Real>>,
) {
    let online = &mut *online;
    online.now = time.elapsed_secs_f64();
    let now = online.now;
    if menu.screen == Screen::Network {
        online.look_around(&mut menu.party);
    } else if online.seeker.take().is_some() {
        menu.party.games.clear();
    }
    let people = input.seats.map(|s| s.is_some());
    input.guests = default();
    match &mut online.role {
        Role::Alone => {}
        Role::Host(wire, host) => {
            for (from, bytes) in wire.receive() {
                host.receive(from, &bytes, now);
            }
            if round.rules.is_none() {
                host.set_devices(devices(&input.seats));
                host.arrange(&people);
            }
            menu.party.seats = labels(host.seats(), THE_HOST);
            input.guests = host.seats().each_ref().map(|s| s.owner != NOBODY && s.owner != THE_HOST);
        }
        Role::Guest(wire, guest) => {
            for (from, bytes) in wire.receive() {
                guest.receive(from, &bytes, now);
            }
            if let Some(reason) = guest.is_over() {
                online.leave(&mut menu.party, &mut session);
                round.leave();
                menu.open(Screen::Network);
                menu.party.trouble = Some(explain(reason).into());
                return;
            }
            guest.set_people(people.iter().filter(|p| **p).count());
            let pads = input.seats.iter().flatten().enumerate();
            guest.set_gamepads(pads.fold(0, |bits, (person, source)| bits | (source.is_pad() as u8) << person));
            let (wins, ties) = guest.wins();
            (session.wins, session.ties) = (*wins, ties);
            let party = &mut menu.party;
            party.is_in = guest.is_in();
            party.seats = labels(guest.seats(), guest.you());
            let mut person = 0u8;
            party.own = people.map(|is_here| {
                let slot = guest.seats().iter().position(|s| is_here && s.owner == guest.you() && s.index == person);
                person += is_here as u8;
                slot
            });
            party.is_waiting = guest.silence(now) > 1.0;
            let game = guest.game();
            party.is_watching = game.is_some_and(|g| (0..MAX_PLAYERS).all(|i| g.yours(i).is_none()));
            party.is_catching_up = game.is_some_and(|g| g.is_catching_up());
            // The host decides when everybody plays, and when nobody does.
            match (game.is_some(), round.rules.is_some()) {
                (true, false) => menu.open(Screen::Playing),
                (false, true) => menu.open(Screen::Lobby),
                _ => {}
            }
        }
    }
}

fn labels(seats: &[boomboom_net::Seat; MAX_PLAYERS], you: u8) -> [Option<String>; MAX_PLAYERS] {
    seats.map(|seat| match seat.owner {
        NOBODY => None,
        owner if owner == you => Some("You".into()),
        THE_HOST => Some("Host".into()),
        // Not measured yet.
        _ if seat.ping == 0 => Some("...".into()),
        _ => Some(format!("{} ms", seat.ping.min(999))),
    })
}

/// Sends everybody the news, after the round has moved on.
pub fn tell(mut online: ResMut<Online>, round: Res<Round>, session: Res<Scores>) {
    let now = online.now;
    match &mut online.role {
        Role::Alone => {}
        Role::Host(wire, host) => {
            host.tell(now, round.paused, &session.wins, session.ties);
            host.take_messages().iter().for_each(|(to, bytes)| wire.send(*to, bytes));
        }
        Role::Guest(wire, guest) => {
            guest.tell(now);
            guest.take_messages().iter().for_each(|bytes| wire.send(guest.host(), bytes));
        }
    }
}

/// The game is being closed.
pub fn quit(mut exit: MessageReader<AppExit>, mut online: ResMut<Online>, mut menu: ResMut<Menu>, mut session: ResMut<Scores>) {
    if exit.read().count() > 0 {
        online.leave(&mut menu.party, &mut session);
    }
}

/// The host's part in starting a round: seats for everybody.
pub fn arrange(host: &mut Host, input: &mut Input) -> usize {
    input.sources = input.seats;
    host.set_devices(devices(&input.seats));
    host.arrange(&input.sources.map(|s| s.is_some()));
    host.players()
}

fn devices(seats: &Sources) -> [Device; MAX_PLAYERS] {
    seats.map(|s| match s {
        None => Device::Unknown,
        Some(source) if source.is_pad() => Device::Gamepad,
        Some(_) => Device::Keyboard,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_can_be_typed_with_or_without_a_port() {
        let show = |text| parse_address(text).map(show_address);
        assert_eq!(show("192.168.1.5").as_deref(), Some("192.168.1.5"));
        assert_eq!(show("192.168.1.5:26260").as_deref(), Some("192.168.1.5"));
        assert_eq!(show("192.168.1.5:7").as_deref(), Some("192.168.1.5:7"));
        for bad in ["", "192.168.1", "1.2.3.400", "0.0.0.0", "1.2.3.4:0", "1.2.3.4:99999", "home"] {
            assert_eq!(show(bad), None, "{bad}");
        }
    }
}
