//! Playing on before it is known what everybody presses, as computers do that play one round together.
//!
//! The others are then assumed to go on walking the way they do. That is mostly right, but where they stop is not known
//! until it has happened. So whoever is guessed at only walks. They pick nothing up, slip on nothing, kick nothing and are
//! not hurt, and nothing of what they do can be heard. All of that comes a moment later, once it is certain. Otherwise
//! everybody would see and hear things that then turn out never to have happened.
//!
//! This changes nothing about the rules: in the real round nobody is guessed at.

use crate::{Event, World};

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Guess {
    /// Whose inputs are guesses in this step, a bit for each player.
    pub players: u8,
    /// Whose turn it is.
    pub acts: Option<usize>,
    /// Who would have done something in the last step that has to wait until it is certain.
    pub waiting: u8,
    /// What was to be heard of those players.
    pub doubtful: Vec<(usize, Event)>,
}

impl Guess {
    pub fn clear(&mut self) {
        (self.acts, self.waiting) = (None, 0);
        self.doubtful.clear();
    }
}

impl World {
    /// Says whose inputs are only guesses from the next step on, a bit for each player.
    pub fn set_guessed(&mut self, players: u8) {
        self.guess.players = players;
    }
    /// Those to whom something would have happened in the last step if it had been certain. Once their inputs are known, it
    /// has to be played again, even if the guess was right.
    pub fn waiting(&self) -> u8 {
        self.guess.waiting
    }
    /// What was to be heard in the last step if the guesses about these players are right.
    pub fn doubtful(&self) -> &[(usize, Event)] {
        &self.guess.doubtful
    }

    pub(crate) fn is_guessed(&self, i: usize) -> bool {
        self.guess.players >> i & 1 == 1
    }
    /// Whether something that is about to happen to this player must wait. Remembers that it does.
    pub(crate) fn waits_for(&mut self, i: usize) -> bool {
        let is_guessed = self.is_guessed(i);
        self.guess.waiting |= u8::from(is_guessed) << i;
        is_guessed
    }
}
