//! One round as a computer has it: as far as it is certain, and from there on as it probably is.
//!
//! Everybody shows the same step at the same moment, also the host. So what somebody else presses is only known a moment
//! after it should have been seen. Until then they are assumed to go on doing what they were doing, but only as far as
//! walking goes, see guess.rs in the rules. When it turns out that they did something else, the last steps are played again.

use crate::{COMPARE_EVERY, Inputs, add_presses, without_presses, wire::{RoundNews, Steps}};
use boomboom_rules::{Config, Event, MAX_PLAYERS, PlayerInput, TICK_MS, World};
use std::collections::VecDeque;

/// How far to run ahead of what is certain, in steps. Beyond this the picture stops.
const FURTHEST_AHEAD: u32 = 200;
/// Further behind than this, there is no point in guessing: first catch up.
const FAR_BEHIND: u32 = 100;
/// The same event within this many steps is taken for the same one.
const SAME_EVENT: u32 = 40;

const GONE: PlayerInput = PlayerInput { tapped: None, held: [false; 4], stick_x: 0, stick_y: 0, face: None, bomb: false, use_item: false, use_held: false, quits: true };

/// The round as this computer knows it.
pub struct Game {
    pub number: u32,
    pub config: Config,
    pub seed: u64,
    /// See [`crate::Host::start`].
    pub looks: [u8; 2],
    /// The slot of each player.
    pub slots: Vec<usize>,
    pub paused: bool,
    /// What is certain, up to the last step whose inputs are decided.
    real: World,
    /// What to show, and one step before that.
    shown: World,
    before: World,
    /// The player of each person here. Only for guests.
    yours: [Option<u8>; MAX_PLAYERS],
    /// The players whose inputs are made at this computer, a bit each.
    own: u8,
    /// Those who have left. Only the host decides that. Everybody else learns it from their inputs.
    gone: u8,
    /// The last step that the host has decided, as far as a guest knows. That can be one that is not shown yet here, and
    /// then it waits.
    decided: u32,
    /// What is known already of the steps after the real ones, by player.
    known: [VecDeque<PlayerInput>; MAX_PLAYERS],
    /// Everybody's inputs for the last real step.
    last: Inputs,
    /// What the steps after the real ones were played with.
    guesses: VecDeque<Inputs>,
    /// From this step on, what is shown has to be played again.
    stale: Option<u32>,
    /// Steps in which something would have happened to these players if they had not been guessed at.
    held: Vec<(u32, u8)>,
    /// What is to be heard of a player if the guess about them in that step was right.
    doubtful: Vec<(u32, usize, Event)>,
    /// What the real steps were played with, until somebody takes it.
    pub(crate) record: Vec<Inputs>,
    /// Pressed since the last step, by player.
    waiting: Inputs,
    /// Steps still to be played, usually less than one.
    pub(crate) due: f64,
    /// Players who did something else than what they were assumed to go on doing, a bit each, until somebody looks. The others
    /// should hear of that at once.
    pub(crate) turned: u8,
    pub(crate) host_now: u32,
    /// What was reported lately, and whether it still happens in the current version of events.
    heard: Vec<(u32, Event, bool)>,
    pub(crate) events: Vec<Event>,
    /// Fingerprints of the last steps that are compared.
    sums: VecDeque<(u32, u64)>,
    /// Whenever steps were played again: what was shown before, and what the same moment looks like now.
    pub(crate) slips: Vec<(World, World)>,
    /// How often that happened.
    pub corrections: u32,
}

fn step_of(world: &World) -> u32 {
    (world.now / TICK_MS) as u32
}

impl Game {
    pub(crate) fn new(config: Config, seed: u64, looks: [u8; 2], number: u32, slots: u8) -> Self {
        let world = World::new(config, seed);
        Game {
            number,
            config,
            seed,
            looks,
            slots: (0..MAX_PLAYERS).filter(|i| slots >> i & 1 == 1).collect(),
            paused: false,
            real: world.clone(),
            shown: world.clone(),
            before: world,
            yours: Default::default(),
            own: 0,
            gone: 0,
            decided: 0,
            known: Default::default(),
            last: Inputs::default(),
            guesses: VecDeque::new(),
            stale: None,
            held: vec![],
            doubtful: vec![],
            record: vec![],
            waiting: Inputs::default(),
            due: 0.0,
            turned: 0,
            host_now: 0,
            heard: vec![],
            events: vec![],
            sums: VecDeque::new(),
            slips: vec![],
            corrections: 0,
        }
    }

    /// What to show now.
    pub fn world(&self) -> &World {
        &self.shown
    }
    /// One step before [`Game::world`], and how much of the way between them has passed.
    pub fn before(&self) -> (&World, f64) {
        (&self.before, self.due.clamp(0.0, 1.0))
    }
    /// What is certain. Whether the round is decided should be judged by this.
    pub fn certain(&self) -> &World {
        &self.real
    }
    /// The player of the nth person here.
    pub fn yours(&self, person: usize) -> Option<usize> {
        self.yours[person].map(usize::from)
    }
    /// Still a long way behind the host, after joining in the middle of a round.
    pub fn is_catching_up(&self) -> bool {
        self.host_now > self.decided + FAR_BEHIND
    }

    /// The last step that is certain.
    pub(crate) fn now(&self) -> u32 {
        step_of(&self.real)
    }
    /// The one that is shown.
    pub(crate) fn shows(&self) -> u32 {
        step_of(&self.shown).max(self.now())
    }
    pub(crate) fn set_own(&mut self, players: u8) {
        self.own = players;
    }
    pub(crate) fn own(&self) -> u8 {
        self.own
    }
    /// For a fingerprint of this step, or of the last one that is compared.
    pub(crate) fn compare(&self) -> (u32, u64) {
        self.sums.back().copied().unwrap_or_default()
    }

    fn players(&self) -> std::ops::Range<usize> {
        0..self.config.players
    }
    fn is_own(&self, player: usize) -> bool {
        self.own >> player & 1 == 1
    }
    fn is_gone(&self, player: usize) -> bool {
        self.gone >> player & 1 == 1
    }

    // --- What everybody presses ------------------------------------------------------------------------

    /// The last step for which the inputs of a player are known.
    pub(crate) fn known_to(&self, player: usize) -> u32 {
        if self.is_gone(player) { u32::MAX } else { self.now() + self.known[player].len() as u32 }
    }

    /// If nobody knows better, everything stays held as it was.
    fn held_by(&self, player: usize) -> PlayerInput {
        without_presses(*self.known[player].back().unwrap_or(&self.last[player]))
    }

    /// What a player does in this step after the real ones, and whether that is known.
    fn input_of(&self, player: usize, step: u32) -> (PlayerInput, bool) {
        match self.known[player].get((step - self.now() - 1) as usize) {
            Some(input) => (*input, true),
            None if self.is_gone(player) => (GONE, true),
            None => (self.held_by(player), false),
        }
    }

    /// The inputs of a player have arrived. They have to come one step after the other.
    pub(crate) fn learn(&mut self, player: usize, step: u32, input: PlayerInput) {
        if self.is_gone(player) || step != self.known_to(player) + 1 {
            return;
        }
        self.turned |= u8::from(input != self.held_by(player)) << player;
        self.known[player].push_back(input);
        if step > self.shows() {
            return;
        }
        let is_right = self.guesses[(step - self.now() - 1) as usize][player] == input;
        if !is_right || self.held.iter().any(|(s, players)| *s == step && players >> player & 1 == 1) {
            self.play_again_from(step);
        } else if self.stale.is_none_or(|s| s > step) {
            self.believe(|(s, p, _)| (*s, *p) == (step, player));
        }
    }

    /// Reports what was doubtful until now.
    fn believe(&mut self, which: impl Fn(&(u32, usize, Event)) -> bool) {
        for (step, _, event) in self.doubtful.extract_if(.., |d| which(d)).collect::<Vec<_>>() {
            self.report(step, event);
        }
    }

    fn play_again_from(&mut self, step: u32) {
        if self.stale.is_none_or(|s| s > step) {
            self.stale = Some(step);
            self.heard.iter_mut().filter(|h| h.0 >= step).for_each(|h| h.2 = false);
            self.held.retain(|h| h.0 < step);
            self.doubtful.retain(|d| d.0 < step);
        }
    }

    /// This player leaves the round after the last step that is known of them.
    pub(crate) fn take_out(&mut self, player: usize) {
        if self.is_gone(player) {
            return;
        }
        let from = self.known_to(player) + 1;
        self.gone |= 1 << player;
        if from <= self.shows() {
            self.play_again_from(from);
        }
    }

    /// The inputs of the next real step, as well as they are known. Whoever is not `here` stands still.
    pub(crate) fn best_inputs(&self, here: u8) -> Inputs {
        let step = self.now() + 1;
        std::array::from_fn(|player| match self.input_of(player, step) {
            (input, true) => input,
            (input, false) if here >> player & 1 == 1 => input,
            _ => PlayerInput::default(),
        })
    }

    /// How much is known of the steps after the real ones, by player, and what.
    pub(crate) fn early(&self) -> ([u8; MAX_PLAYERS], Vec<Inputs>) {
        let present = || self.players().filter(|p| !self.is_gone(*p));
        // Whoever has left is known to press nothing for all time, but nobody needs to know that so early.
        let most = present().map(|p| self.known[p].len()).max().unwrap_or(0).max((self.shows() - self.now()) as usize).min(u8::MAX as usize);
        let mut counts = [0; MAX_PLAYERS];
        for player in self.players() {
            counts[player] = if self.is_gone(player) { most as u8 } else { self.known[player].len().min(most) as u8 };
        }
        let rows = (0..most as u32).map(|k| std::array::from_fn(|p| if p < self.config.players { self.input_of(p, self.now() + 1 + k).0 } else { PlayerInput::default() }));
        (counts, rows.collect())
    }

    // --- Steps -----------------------------------------------------------------------------------------

    /// Plays the next real step.
    pub(crate) fn decide(&mut self, inputs: Inputs) {
        let step = self.now() + 1;
        let was_guessed = self.guesses.pop_front();
        if was_guessed != Some(inputs) || self.held.iter().any(|h| h.0 == step) {
            self.play_again_from(step);
        }
        self.known.iter_mut().for_each(|k| _ = k.pop_front());
        self.real.step(&inputs[..self.config.players]);
        self.last = inputs;
        self.record.push(inputs);
        if self.stale.is_some_and(|s| s <= step) {
            for i in 0..self.real.events.len() {
                self.report(step, self.real.events[i]);
            }
        } else {
            self.believe(|d| d.0 == step);
        }
        self.held.retain(|h| h.0 > step);
        self.doubtful.retain(|d| d.0 > step);
        if step % COMPARE_EVERY == 0 {
            self.sums.push_back((step, self.real.checksum()));
            self.sums.drain(..self.sums.len().saturating_sub(8));
        }
    }

    /// If something was wrong, goes back to what is certain and plays the steps after it anew.
    pub(crate) fn refresh(&mut self) {
        if self.stale.take().is_none() {
            return;
        }
        self.corrections += 1;
        let (real, last) = (self.now(), self.shows());
        self.guesses.clear();
        self.held.clear();
        self.doubtful.clear();
        self.heard.iter_mut().filter(|h| h.0 > real).for_each(|h| h.2 = false);
        let was = std::mem::replace(&mut self.shown, self.real.clone());
        if real == last {
            self.before.clone_from(&self.real);
        }
        for step in real + 1..=last {
            self.guess(step);
        }
        if was.now == self.shown.now {
            self.slips.push((was, self.shown.clone()));
        }
        // Fuses that never were must not go on burning.
        let events = &mut self.events;
        self.heard.retain(|(_, event, still)| {
            if let (Event::FuseLit(bomb), false) = (event, still) {
                events.push(Event::FuseOut(*bomb));
                return false;
            }
            true
        });
        self.forget();
    }

    fn forget(&mut self) {
        let real = self.now();
        self.heard.retain(|h| h.0 + 2 * SAME_EVENT > real);
    }

    /// Plays one step ahead of what is certain.
    fn guess(&mut self, step: u32) {
        let mut inputs = Inputs::default();
        let mut guessed = 0;
        for player in self.players() {
            let (input, is_known) = self.input_of(player, step);
            inputs[player] = input;
            guessed |= u8::from(!is_known) << player;
        }
        self.guesses.push_back(inputs);
        self.before.clone_from(&self.shown);
        self.shown.set_guessed(guessed);
        self.shown.step(&inputs[..self.config.players]);
        for i in 0..self.shown.events.len() {
            self.report(step, self.shown.events[i]);
        }
        self.doubtful.extend(self.shown.doubtful().iter().map(|(player, event)| (step, *player, *event)));
        if self.shown.waiting() != 0 {
            self.held.push((step, self.shown.waiting()));
        }
    }

    /// Passes an event on, unless it was already in an earlier version of what happened.
    fn report(&mut self, step: u32, event: Event) {
        let same = self.heard.iter_mut().filter(|h| !h.2 && h.1 == event && h.0.abs_diff(step) <= SAME_EVENT);
        if let Some(h) = same.min_by_key(|h| h.0.abs_diff(step)) {
            (h.0, h.2) = (step, true);
        } else {
            self.heard.push((step, event, true));
            self.events.push(event);
        }
    }

    // --- What happens at this computer -----------------------------------------------------------------

    /// What the people here are doing now, by player.
    pub(crate) fn press(&mut self, own: &Inputs) {
        for (waiting, now) in self.waiting.iter_mut().zip(own) {
            let earlier = std::mem::replace(waiting, *now);
            add_presses(waiting, &earlier);
            waiting.tapped = now.tapped.or(earlier.tapped);
        }
    }
    /// Nobody can do anything at the moment, and it is not to be made up for later.
    pub(crate) fn forget_presses(&mut self) {
        self.waiting = self.waiting.map(without_presses);
    }

    /// Plays all steps that are due. `think` can change what is pressed before each of them, for bots. `made` gets every
    /// step for which there are own inputs now, with those of all players.
    pub(crate) fn advance(&mut self, mut think: impl FnMut(&World, &mut Inputs), mut made: impl FnMut(u32, &Inputs)) {
        while self.due >= 1.0 {
            let step = self.shows() + 1;
            if step > self.now() + FURTHEST_AHEAD {
                // No news for too long.
                self.due = 1.0;
                break;
            }
            self.due -= 1.0;
            think(&self.shown, &mut self.waiting);
            let own: Vec<usize> = self.players().filter(|p| self.is_own(*p) && !self.is_gone(*p)).collect();
            let Some(from) = own.iter().map(|p| self.known_to(*p)).min() else {
                self.guess(step);
                continue;
            };
            for at in from + 1..=step {
                let mut now = Inputs::default();
                for player in &own {
                    // Steps that have passed already were played like this.
                    now[*player] = if at < step { self.held_by(*player) } else { self.waiting[*player] };
                    self.learn(*player, at, now[*player]);
                }
                made(at, &now);
            }
            self.forget_presses();
            self.guess(step);
        }
        self.forget();
    }

    // --- News from the host ----------------------------------------------------------------------------

    pub(crate) fn hear(&mut self, news: &RoundNews) {
        self.yours = news.yours;
        self.own = news.yours.iter().flatten().fold(0, |bits, p| bits | 1 << p);
        self.host_now = self.host_now.max(news.now);
        self.paused = news.paused;
        let was_behind = self.is_catching_up();
        for (i, inputs) in news.steps.list.iter().enumerate() {
            let step = news.steps.first + i as u32;
            if step <= news.now {
                if step == self.decided + 1 {
                    self.decided = step;
                    let at = (step - self.now() - 1) as usize;
                    for player in self.players() {
                        // Own inputs that came too late count as something else.
                        match self.known[player].get_mut(at) {
                            Some(known) => *known = inputs[player],
                            None => self.known[player].push_back(inputs[player]),
                        }
                    }
                }
                continue;
            }
            for player in self.players() {
                if !self.is_own(player) && step - news.now <= news.early[player] as u32 {
                    self.learn(player, step, inputs[player]);
                }
            }
        }
        self.follow(was_behind);
        if was_behind {
            self.refresh();
            // Nothing of this was meant to be heard now.
            self.events.clear();
        }
    }

    /// What some of the others pressed, straight from their computer. The host may still decide otherwise if it came too late there.
    pub(crate) fn overhear(&mut self, players: &[Option<u8>; MAX_PLAYERS], steps: &Steps) {
        for (i, inputs) in steps.list.iter().enumerate() {
            let step = steps.first + i as u32;
            if step > self.shows() + FURTHEST_AHEAD {
                return;
            }
            for (person, player) in players.iter().enumerate() {
                if let Some(player) = player.map(usize::from).filter(|p| *p < self.config.players && !self.is_own(*p)) {
                    self.learn(player, step, inputs[person]);
                }
            }
        }
    }

    /// Plays the real steps that the host has decided, as far as they are shown already.
    pub(crate) fn follow(&mut self, even_further: bool) {
        while self.now() < self.decided && (even_further || self.now() < self.shows()) {
            self.decide(self.best_inputs(u8::MAX));
        }
    }
    /// Up to where the host need not say anything again.
    pub(crate) fn have(&self) -> u32 {
        self.decided
    }

    /// Compares a fingerprint from the host with our own, if we are that far.
    pub(crate) fn agrees(&self, (step, sum): (u32, u64)) -> bool {
        self.sums.iter().all(|(s, ours)| *s != step || *ours == sum)
    }
}
