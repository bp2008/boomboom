//! A host looks at its messages once per picture. What one guest pressed would wait there for up to a whole picture before the
//! other guests hear of it. So whoever receives the messages passes that on at once, with the help of this.

use crate::{
    Inputs,
    wire::{ToGuest, ToHost},
    without_presses,
};
use boomboom_rules::MAX_PLAYERS;
use std::net::SocketAddr;

/// Who plays with whom. Made by [`crate::Host::shortcut`].
#[derive(Default)]
pub struct Shortcut {
    pub(crate) round: u32,
    /// Their address, their token, and the player of each person there.
    pub(crate) guests: Vec<(SocketAddr, u64, [Option<u8>; MAX_PLAYERS])>,
    /// The last step of each guest that was looked at, and what they did in it.
    pub(crate) passed: Vec<(u64, u32, Inputs)>,
}

impl Shortcut {
    /// Brings this up to date, without passing anything on twice.
    pub fn renew(&mut self, new: Shortcut) {
        let passed = if self.round == new.round { std::mem::take(&mut self.passed) } else { vec![] };
        *self = Shortcut { passed, ..new };
    }

    pub fn addresses(&self) -> impl Iterator<Item = SocketAddr> {
        self.guests.iter().map(|g| g.0)
    }

    /// What the others should hear at once because of this message to the host. Nothing as long as everybody goes on as they did,
    /// which is what the others assume anyway.
    pub fn pass(&mut self, from: SocketAddr, bytes: &[u8]) -> Vec<(SocketAddr, Vec<u8>)> {
        if self.guests.len() < 2 || self.round == 0 {
            return vec![];
        }
        let Some(ToHost::Update(m)) = ToHost::read(bytes) else { return vec![] };
        let Some((_, _, players)) = self.guests.iter().find(|g| (g.0, g.1) == (from, m.token)).copied().filter(|_| m.round == self.round) else { return vec![] };
        let at = self.passed.iter().position(|p| p.0 == m.token).unwrap_or_else(|| {
            self.passed.push((m.token, 0, Inputs::default()));
            self.passed.len() - 1
        });
        let (_, last, before) = &mut self.passed[at];
        let mut has_turned = false;
        let mut steps = m.steps;
        for (i, inputs) in steps.list.iter_mut().enumerate() {
            // Only the host decides who leaves.
            inputs.iter_mut().for_each(|i| i.quits = false);
            let step = steps.first + i as u32;
            if step > *last {
                has_turned |= *inputs != before.map(without_presses);
                (*last, *before) = (step, *inputs);
            }
        }
        if !has_turned {
            return vec![];
        }
        let others = self.guests.iter().filter(|g| g.1 != m.token);
        others.map(|g| (g.0, ToGuest::Presses { token: g.1, round: m.round, players, steps: steps.clone() }.write())).collect()
    }
}
