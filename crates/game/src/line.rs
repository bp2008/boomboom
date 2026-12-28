//! The connection to a relay server, which lists games and passes messages on. How they talk is in
//! crates/net/src/relay.rs, and the server itself in crates/relay.

use crate::{
    relays::{Health, Lookup},
    wire::{Letter, Wire, now},
};
use boomboom_net::relay::{Client, Denial, List, Release, Trouble, is_behind};
use std::net::{Ipv4Addr, SocketAddr};

pub struct Line {
    wire: Wire,
    /// As it was typed. Nobody gets to see that of the usual one.
    pub server: String,
    lookup: Lookup,
    /// Once it is known.
    address: Option<SocketAddr>,
    pub client: Client,
}

impl Line {
    /// Looks for games at first.
    pub fn open(server: &str) -> Option<Self> {
        let wire = Wire::toward(Ipv4Addr::UNSPECIFIED.into()).ok()?;
        Some(Line { wire, server: server.into(), lookup: Lookup::relay(server), address: None, client: Client::new(now()) })
    }

    /// What the host or the guests of our game say.
    pub fn receive(&mut self) -> Vec<Letter> {
        let Some(server) = self.address else {
            let time = now();
            if self.lookup.is_old(time) {
                self.lookup = Lookup::relay(&self.server);
            } else if let Some(Some(address)) = self.lookup.answer() {
                // Its patience begins now.
                self.client.restart(time);
                self.address = Some(address);
            }
            return vec![];
        };
        let letters = self.wire.receive().into_iter().filter(|l| l.from == server);
        letters.filter_map(|l| self.client.receive(&l.bytes, l.at).map(|(from, bytes)| Letter { from, bytes: bytes.to_vec(), at: l.at })).collect()
    }

    /// Only for addresses that [`is_behind`] is true for.
    pub fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        debug_assert!(is_behind(to));
        self.client.send(to, bytes);
    }

    /// Sends everything. To be called every frame.
    pub fn tell(&mut self) {
        if let Some(server) = self.address {
            self.client.tell(now());
            self.pass_on(server);
        }
    }

    pub fn leave(&mut self) {
        if let Some(server) = self.address {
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
        if self.address.is_none() {
            return (self.lookup.answer() == Some(None)).then_some(("The relay server can't be found.", true));
        }
        self.client.trouble().map(|t| (explain(t), t == Trouble::NoAnswer))
    }

    pub fn health(&self) -> Health {
        let trouble = match self.client.trouble() {
            _ if self.address.is_none() => self.trouble().map(|_| "Not found"),
            Some(Trouble::NoAnswer) => Some("No answer"),
            Some(Trouble::ServerIsNewer | Trouble::ServerIsOlder) => Some("Other version"),
            _ => None,
        };
        Health { ping: Some(self.client.ping()).filter(|p| *p > 0 && trouble.is_none()).map(|p| p as f64 / 10_000.0), trouble }
    }

    /// For the menu, while looking for games.
    pub fn describe(&self) -> String {
        match (self.trouble(), self.client.list()) {
            (Some((trouble, _)), _) => trouble.into(),
            (None, None) => "Asking the relay server ...".into(),
            (None, Some(list)) => describe(list),
        }
    }
}

fn describe(list: &List) -> String {
    let mut text = match list.total {
        0 => "Nobody hosts a game at the moment.".to_string(),
        1 => "1 game".into(),
        n => format!("{n} games"),
    };
    if list.others > 0 {
        // One line, as there may be no room for more.
        let games = if list.others == 1 { "1 more needs".into() } else { format!("{} more need", list.others) };
        text += &format!("   {games} another version, such as {}.", show_release(list.newest));
    }
    text
}

fn show_release([major, minor, patch]: Release) -> String {
    format!("{major}.{minor}.{patch}")
}

fn explain(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::NoAnswer => "The relay server does not answer.",
        Trouble::ServerIsNewer => "The relay server needs a newer version of BoomBoom.",
        Trouble::ServerIsOlder => "The relay server is too old for this version of BoomBoom.",
        Trouble::Denied(Denial::NoGame) => "That game is not there any more.",
        Trouble::Denied(Denial::Version) => "That game needs another version of BoomBoom.",
        Trouble::Denied(Denial::GameFull) => "There is no more room in that game.",
        Trouble::Denied(Denial::ServerFull) => "The relay server is full at the moment.",
        Trouble::Denied(Denial::TooMany) => "Too many games on the relay server come from here.",
        Trouble::Denied(Denial::Removed) => "The host has removed you from the game.",
        Trouble::Denied(Denial::Closed) => "The host has left.",
    }
}
