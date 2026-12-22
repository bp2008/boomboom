//! The connection to a relay server, which lists games and passes messages on. How they talk is in
//! crates/net/src/relay.rs, and the server itself in crates/relay.

use crate::online::{STAYS_HERE, Wire};
use boomboom_net::relay::{Client, Denial, List, RELAY_PORT, Release, Trouble, is_behind};
use std::{
    net::{SocketAddr, ToSocketAddrs},
    sync::{Arc, OnceLock},
};

pub struct Line {
    wire: Wire,
    /// As it was typed.
    pub server: String,
    state: State,
    pub client: Client,
}

enum State {
    /// Asking for the address of that name takes a while, so another thread does it.
    Searching(Arc<OnceLock<Option<SocketAddr>>>),
    Unknown,
    Found(SocketAddr),
}

/// The address of a server by its name, which may have a port. This waits for the answer.
fn find(server: &str) -> Option<SocketAddr> {
    let has_port = server.rsplit_once(':').is_some_and(|(_, port)| port.parse::<u16>().is_ok_and(|p| p != 0));
    let full = if has_port { server.to_string() } else { format!("{server}:{RELAY_PORT}") };
    full.to_socket_addrs().ok()?.find(|a| a.is_ipv4() && !a.ip().is_unspecified() && (a.ip().is_loopback() || !STAYS_HERE))
}

impl Line {
    /// Looks for games at first.
    pub fn open(server: &str, now: f64) -> Option<Self> {
        let wire = Wire::open(0).ok()?;
        let answer = Arc::new(OnceLock::new());
        let (name, place) = (server.to_string(), answer.clone());
        std::thread::Builder::new().name("lookup".into()).spawn(move || place.set(find(&name))).ok()?;
        Some(Line { wire, server: server.into(), state: State::Searching(answer), client: Client::new(now) })
    }

    /// What the host or the guests of our game say.
    pub fn receive(&mut self, now: f64) -> Vec<(SocketAddr, Vec<u8>)> {
        if let State::Searching(answer) = &self.state {
            self.state = match answer.get() {
                None => return vec![],
                Some(None) => State::Unknown,
                Some(Some(address)) => {
                    // Its patience begins now.
                    self.client.restart(now);
                    State::Found(*address)
                }
            };
        }
        let State::Found(server) = self.state else { return vec![] };
        let messages = self.wire.receive().into_iter().filter(|(from, _)| *from == server);
        messages.filter_map(|(_, bytes)| self.client.receive(&bytes, now).map(|(from, bytes)| (from, bytes.to_vec()))).collect()
    }

    /// Only for addresses that [`is_behind`] is true for.
    pub fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        debug_assert!(is_behind(to));
        self.client.send(to, bytes);
    }

    /// Sends everything. To be called every frame.
    pub fn tell(&mut self, now: f64) {
        if let State::Found(server) = self.state {
            self.client.tell(now);
            self.pass_on(server);
        }
    }

    pub fn leave(&mut self) {
        if let State::Found(server) = self.state {
            self.client.leave();
            self.pass_on(server);
        }
    }

    fn pass_on(&mut self, server: SocketAddr) {
        for bytes in self.client.take_messages() {
            self.wire.send(server, &bytes);
        }
    }

    /// What is wrong, and whether there is hope that it goes away by itself.
    pub fn trouble(&self) -> Option<(&'static str, bool)> {
        if matches!(self.state, State::Unknown) {
            return Some(("There is no server of that name.", false));
        }
        self.client.trouble().map(|t| (explain(t), t == Trouble::NoAnswer))
    }

    /// For the menu, while looking for games.
    pub fn describe(&self) -> String {
        match (self.trouble(), self.client.list()) {
            (Some((trouble, _)), _) => trouble.into(),
            (None, None) => "Asking the server...".into(),
            (None, Some(list)) => describe(list),
        }
    }
}

fn describe(list: &List) -> String {
    let mut text = match list.total {
        0 => "Nobody is waiting for players at the moment.".to_string(),
        1 => "1 game.".into(),
        n => format!("{n} games."),
    };
    if list.others > 0 {
        // One line, as there may be no room for more.
        let games = if list.others == 1 { "1 more needs".into() } else { format!("{} more need", list.others) };
        text += &format!("  {games} another version, such as {}.", show_release(list.newest));
    }
    text
}

fn show_release([major, minor, patch]: Release) -> String {
    format!("{major}.{minor}.{patch}")
}

fn explain(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::NoAnswer => "The server does not answer.",
        Trouble::ServerIsNewer => "The server needs a newer version of BoomBoom.",
        Trouble::ServerIsOlder => "The server is too old for this version of BoomBoom.",
        Trouble::Denied(Denial::NoGame) => "There is no game with that number.",
        Trouble::Denied(Denial::Version) => "That game needs another version of BoomBoom.",
        Trouble::Denied(Denial::GameFull) => "There is no more room in that game.",
        Trouble::Denied(Denial::ServerFull) => "The server is full at the moment.",
        Trouble::Denied(Denial::TooMany) => "Too many games on the server come from here.",
        Trouble::Denied(Denial::Removed) => "The host has removed you from the game.",
        Trouble::Denied(Denial::Closed) => "The host has left.",
    }
}

/// The number of a game, easier to read out.
pub fn show_number(id: u32) -> String {
    format!("{:03} {:03}", id / 1000, id % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_can_have_a_port() {
        let show = |text: &str| find(text).map(|a| a.to_string());
        assert_eq!(show("127.0.0.1").as_deref(), Some("127.0.0.1:26270"));
        assert_eq!(show("127.0.0.1:7").as_deref(), Some("127.0.0.1:7"));
        assert_eq!(show("localhost:7").as_deref(), Some("127.0.0.1:7"));
        for bad in ["", "10.0.0.1", "0.0.0.0", "127.0.0.1:0", "127.0.0.1:x", ":7"] {
            assert_eq!(show(bad), None, "{bad}");
        }
    }

    #[test]
    fn numbers_are_easy_to_read() {
        assert_eq!((show_number(123_456), show_number(100_007)), ("123 456".into(), "100 007".into()));
    }
}
