//! A computer that plays along.

use crate::{
    COMPARE_EVERY, Inputs, PATIENCE, PLAYING_EVERY, Reason, WAITING_EVERY, add_presses, secret, version, without_presses, has_names,
    wire::{FromGuest, FromHost, Names, Pick, RoundNews, Seat, Steps, ToGuest, ToHost},
};
use boomboom_rules::{Config, Event, MAX_PLAYERS, TICK_MS, World};
use std::{
    collections::{BTreeMap, VecDeque},
    net::SocketAddr,
};

const HELLO_EVERY: f64 = 0.25;
/// Nobody answers to the first message for this many seconds.
const HELLO_PATIENCE: f64 = 5.0;

/// How far to run ahead of what is certain, in steps. Beyond this the picture stops.
const FURTHEST_AHEAD: u32 = 120;
/// How many steps too early inputs should arrive, to have some room when messages take longer.
const WANTED_MARGIN: f64 = 2.0;
/// Further behind than this, there is no point in guessing: first catch up.
const FAR_BEHIND: u32 = 100;
/// The same event within this many steps is taken for the same one.
const SAME_EVENT: u32 = 40;

enum State {
    /// Since when, and when we last knocked.
    Knocking { since: f64, last: f64 },
    In(u64),
    Over(Reason),
}

pub struct Guest {
    host: SocketAddr,
    nonce: u64,
    state: State,
    /// What the host knows us by, even when it is over.
    token: Option<u64>,
    /// How many people play here.
    people: u8,
    /// Which of them have a gamepad, a bit each.
    gamepads: u8,
    last_heard: f64,
    last_sent: f64,
    read: u32,
    written: u32,
    /// Seconds to the host and back, evened out.
    ping: Option<f64>,
    seats: [Seat; MAX_PLAYERS],
    names: Names,
    /// Of the people here.
    own_names: Names,
    you: u8,
    wins: [u32; MAX_PLAYERS],
    ties: u32,
    /// After which round to go on, and with what.
    next: (u32, u8),
    own_pick: Option<Pick>,
    pick: Option<Pick>,
    only_choice: Option<u8>,
    game: Option<Game>,
    out: Vec<Vec<u8>>,
}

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
    /// What is certain, up to the last step whose inputs have arrived.
    real: World,
    /// What to show, and one step before that.
    shown: World,
    before: World,
    /// The player of each person here.
    yours: [Option<u8>; MAX_PLAYERS],
    /// What the real steps were played with, until somebody takes it.
    record: Vec<Inputs>,
    /// What the steps after the real ones were played with.
    guesses: VecDeque<Inputs>,
    /// Everybody's inputs for the last real step.
    last: Inputs,
    /// What the people here did, by step.
    own: BTreeMap<u32, Inputs>,
    /// Pressed since the last step.
    waiting: Inputs,
    /// Steps still to be played, usually less than one.
    due: f64,
    /// Runs as far ahead of the host as it should, more or less.
    is_settled: bool,
    host_now: u32,
    /// See [`RoundNews::margin`].
    margin: Option<f64>,
    got: u32,
    /// What was reported lately, and whether it still happens in the current version of events.
    heard: Vec<(u32, Event, bool)>,
    events: Vec<Event>,
    /// Fingerprints of the last steps that are compared.
    sums: VecDeque<(u32, u64)>,
    /// Whenever steps were played again: what was shown before, and what the same moment looks like now.
    slips: Vec<(World, World)>,
    /// How often that happened.
    pub corrections: u32,
}

fn step_of(world: &World) -> u32 {
    (world.now / TICK_MS) as u32
}

impl Guest {
    pub fn new(host: SocketAddr, people: usize, now: f64) -> Self {
        Guest {
            host,
            nonce: secret(),
            state: State::Knocking { since: now, last: f64::MIN },
            token: None,
            people: people as u8,
            gamepads: 0,
            last_heard: now,
            last_sent: f64::MIN,
            read: 0,
            written: 0,
            ping: None,
            seats: Default::default(),
            names: Default::default(),
            own_names: Default::default(),
            you: 0,
            wins: Default::default(),
            ties: 0,
            next: (0, 0),
            own_pick: None,
            pick: None,
            only_choice: None,
            game: None,
            out: vec![],
        }
    }

    pub fn host(&self) -> SocketAddr {
        self.host
    }
    pub fn is_in(&self) -> bool {
        matches!(self.state, State::In(_)) && self.read > 0
    }
    /// Why it is over, once it is.
    pub fn is_over(&self) -> Option<Reason> {
        if let State::Over(reason) = self.state { Some(reason) } else { None }
    }
    pub fn seats(&self) -> &[Seat; MAX_PLAYERS] {
        &self.seats
    }
    /// Of everybody, by slot. The host sees to it that no two are the same.
    pub fn names(&self) -> &Names {
        &self.names
    }
    /// By person.
    pub fn set_names(&mut self, names: Names) {
        self.own_names = names;
    }
    /// The owner of the seats of this computer.
    pub fn you(&self) -> u8 {
        self.you
    }
    pub fn wins(&self) -> (&[u32; MAX_PLAYERS], u32) {
        (&self.wins, self.ties)
    }
    /// Milliseconds.
    pub fn ping(&self) -> u16 {
        self.ping.map_or(0, |p| (p * 1000.0).max(1.0) as u16)
    }
    pub fn game(&self) -> Option<&Game> {
        self.game.as_ref()
    }
    pub fn set_people(&mut self, people: usize) {
        self.people = people as u8;
    }
    /// Which of them have a gamepad, a bit each.
    pub fn set_gamepads(&mut self, gamepads: u8) {
        self.gamepads = gamepads;
    }
    /// Asks the host for the next round, which it only begins when this one is decided.
    pub fn ask_for_next(&mut self, choice: u8) {
        self.next = (self.game.as_ref().map_or(0, |g| g.number), choice);
        self.last_sent = f64::MIN;
    }
    /// Who chooses the next round, according to the host.
    pub fn pick(&self) -> Option<Pick> {
        self.pick
    }
    /// The only thing to choose, if there is no more than that.
    pub fn only_choice(&self) -> Option<u8> {
        self.only_choice
    }
    /// Somebody here is choosing, or would like to.
    pub fn set_pick(&mut self, pick: Option<Pick>) {
        if pick.is_some() != self.own_pick.is_some() {
            // The sooner the better, as somebody else may want to as well.
            self.last_sent = f64::MIN;
        }
        self.own_pick = pick;
    }

    pub fn receive(&mut self, from: SocketAddr, bytes: &[u8], now: f64) {
        if from != self.host {
            return;
        }
        let token = if let State::In(token) = self.state { Some(token) } else { None };
        let is_knocking = matches!(self.state, State::Knocking { .. });
        match ToGuest::read(bytes) {
            Some(ToGuest::Welcome { nonce, token }) if is_knocking && nonce == self.nonce => {
                self.state = State::In(token);
                self.token = Some(token);
                self.last_heard = now;
            }
            Some(ToGuest::Refused { nonce, version }) if self.read == 0 && nonce == self.nonce => {
                self.state = State::Over(if version { Reason::Version } else { Reason::Full });
            }
            Some(ToGuest::Bye { token: theirs, removed }) if token == Some(theirs) => {
                self.state = State::Over(if removed { Reason::Removed } else { Reason::HostLeft });
            }
            Some(ToGuest::Update(news)) if token == Some(news.token) => {
                self.last_heard = now;
                if news.number > self.read {
                    self.read = news.number;
                    self.hear(*news, now);
                }
            }
            _ => {}
        }
    }

    fn hear(&mut self, news: FromHost, now: f64) {
        if news.echo > 0 {
            let took = ((now * 1000.0) as u32).wrapping_sub(news.echo) as f64 / 1000.0 - news.kept as f64 / 1000.0;
            let took = took.clamp(0.0, PATIENCE);
            self.ping = Some(self.ping.map_or(took, |before| before + (took - before) * 0.05));
        }
        (self.you, self.seats, self.wins, self.ties) = (news.you, news.seats, news.wins, news.ties);
        self.names = news.names.unwrap_or(self.names);
        (self.pick, self.only_choice) = (news.pick, news.only_choice);
        let Some(round) = news.round else {
            self.game = None;
            return;
        };
        if self.game.as_ref().is_none_or(|g| g.number != round.number) {
            self.game = Some(Game::new(&round));
        }
        let game = self.game.as_mut().expect("just made");
        game.hear(&round, self.ping.unwrap_or_default());
        if !game.agrees(round.compare) {
            self.state = State::Over(Reason::Differs);
        }
    }

    /// Lets time pass. `own` is what the people here are doing, by person.
    pub fn play(&mut self, seconds: f64, own: &Inputs) {
        if let (Some(game), State::In(_)) = (&mut self.game, &self.state) {
            game.play(seconds, own);
        }
    }

    /// Tells the host the news, if it is time. To be called every frame.
    pub fn tell(&mut self, now: f64) {
        match self.state {
            State::Over(_) => {}
            State::Knocking { since, .. } if now - since > HELLO_PATIENCE => self.state = State::Over(Reason::NoAnswer),
            State::Knocking { since, last } => {
                if now - last > HELLO_EVERY {
                    self.state = State::Knocking { since, last: now };
                    self.out.push(ToHost::Hello { nonce: self.nonce, version: version(), people: self.people }.write());
                }
            }
            State::In(_) if now - self.last_heard > PATIENCE => self.state = State::Over(Reason::Lost),
            State::In(token) => {
                let every = if self.game.as_ref().is_some_and(|g| !g.paused || self.own_pick.is_some()) { PLAYING_EVERY } else { WAITING_EVERY };
                if now - self.last_sent < every {
                    return;
                }
                self.last_sent = now;
                self.written += 1;
                let game = self.game.as_ref();
                self.out.push(
                    ToHost::Update(FromGuest {
                        token,
                        number: self.written,
                        // Zero means none.
                        time: ((now * 1000.0) as u32).max(1),
                        ping: self.ping(),
                        people: self.people,
                        gamepads: self.gamepads,
                        names: has_names(self.written, game.is_some()).then_some(self.own_names),
                        next_after: self.next.0,
                        next_choice: self.next.1,
                        pick: self.own_pick,
                        round: game.map_or(0, |g| g.number),
                        have: game.map_or(0, |g| step_of(&g.real)),
                        steps: game.map(Game::unconfirmed).unwrap_or_default(),
                    })
                    .write(),
                );
            }
        }
    }

    pub fn leave(&mut self) {
        // Also after an end that only we know of, so that the host does not keep the seats.
        if let Some(token) = self.token {
            for _ in 0..3 {
                self.out.push(ToHost::Bye { token }.write());
            }
        }
    }

    pub fn take_messages(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.out)
    }
    /// The corrections since the last call, to be able to hide them.
    pub fn take_slips(&mut self) -> Vec<(World, World)> {
        self.game.as_mut().map(|g| std::mem::take(&mut g.slips)).unwrap_or_default()
    }
    /// Seconds without a word from the host.
    pub fn silence(&self, now: f64) -> f64 {
        now - self.last_heard
    }
    /// What the steps that became certain since the last call were played with.
    pub fn take_record(&mut self) -> Vec<Inputs> {
        self.game.as_mut().map(|g| std::mem::take(&mut g.record)).unwrap_or_default()
    }
    /// What happened since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        self.game.as_mut().map(|g| std::mem::take(&mut g.events)).unwrap_or_default()
    }
}

impl Game {
    fn new(news: &RoundNews) -> Self {
        let world = World::new(news.config, news.seed);
        Game {
            number: news.number,
            config: news.config,
            seed: news.seed,
            looks: news.looks,
            slots: (0..MAX_PLAYERS).filter(|i| news.slots >> i & 1 == 1).collect(),
            paused: false,
            real: world.clone(),
            shown: world.clone(),
            before: world,
            yours: news.yours,
            record: vec![],
            guesses: VecDeque::new(),
            last: Inputs::default(),
            own: BTreeMap::new(),
            waiting: Inputs::default(),
            due: 0.0,
            is_settled: false,
            host_now: 0,
            margin: None,
            got: 0,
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
        self.host_now > step_of(&self.real) + FAR_BEHIND
    }

    fn hear(&mut self, news: &RoundNews, ping: f64) {
        self.yours = news.yours;
        self.host_now = self.host_now.max(news.now);
        self.got = self.got.max(news.got);
        self.margin = news.margin.map(f64::from);
        if news.paused {
            // How far ahead to be has to be found again afterwards.
            self.is_settled = false;
        }
        self.paused = news.paused;

        let was_behind = self.is_catching_up();
        // From where the guesses were wrong, everything is played again.
        let mut wrong = false;
        for (i, inputs) in news.steps.list.iter().enumerate() {
            let step = news.steps.first + i as u32;
            if step != step_of(&self.real) + 1 {
                continue;
            }
            if self.guesses.pop_front() != Some(*inputs) && !wrong {
                wrong = true;
                self.heard.iter_mut().filter(|h| h.0 >= step).for_each(|h| h.2 = false);
            }
            self.real.step(&inputs[..self.config.players]);
            self.last = *inputs;
            self.record.push(*inputs);
            if wrong {
                for i in 0..self.real.events.len() {
                    self.report(step, self.real.events[i]);
                }
            }
            if step % COMPARE_EVERY == 0 {
                self.sums.push_back((step, self.real.checksum()));
                self.sums.truncate_front(8);
            }
        }
        let real = step_of(&self.real);
        self.own.retain(|step, _| *step > real.min(self.got));
        if wrong {
            self.corrections += 1;
            self.play_again();
        }

        if was_behind {
            // Nothing of this was meant to be heard now.
            self.events.clear();
        }
        if self.is_catching_up() {
            self.is_settled = false;
        } else if !self.paused {
            let ahead = ping / (TICK_MS as f64 / 1000.0) + WANTED_MARGIN + 2.0;
            let jump = self.host_now as f64 + ahead - step_of(&self.shown) as f64;
            // Much too late, so a change of speed would take too long.
            let is_lost = self.margin.is_some_and(|m| m < -30.0) && jump > 30.0;
            if !self.is_settled || is_lost {
                self.is_settled = true;
                self.due = self.due.max(jump);
                self.margin = None;
            }
        }
    }

    /// Goes back to what is certain and guesses the steps after it anew.
    fn play_again(&mut self) {
        let steps = self.guesses.len() as u32;
        let first = step_of(&self.real) + 1;
        self.guesses.clear();
        let was = std::mem::replace(&mut self.shown, self.real.clone());
        if steps == 0 {
            self.before.clone_from(&self.real);
        }
        for step in first..first + steps {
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
        self.heard.retain(|h| h.0 + 2 * SAME_EVENT > first);
    }

    /// Plays one step ahead of what is certain.
    fn guess(&mut self, step: u32) {
        let mut inputs = self.last.map(without_presses);
        for (person, player) in self.yours.iter().enumerate() {
            if let (Some(player), Some(own)) = (player, self.own.get(&step)) {
                inputs[*player as usize] = own[person];
            }
        }
        self.guesses.push_back(inputs);
        self.before.clone_from(&self.shown);
        self.shown.step(&inputs[..self.config.players]);
        for i in 0..self.shown.events.len() {
            self.report(step, self.shown.events[i]);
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

    fn play(&mut self, seconds: f64, own: &Inputs) {
        for (waiting, now) in self.waiting.iter_mut().zip(own) {
            let earlier = std::mem::replace(waiting, *now);
            add_presses(waiting, &earlier);
            waiting.tapped = now.tapped.or(earlier.tapped);
        }
        if self.paused || !self.is_settled {
            self.waiting = self.waiting.map(without_presses);
            return;
        }
        // Slightly faster or slower than real time, until inputs arrive just in time.
        let error = self.margin.map_or(0.0, |m| WANTED_MARGIN - m);
        let hurry = if error > 0.0 { error / 150.0 } else { (error + 1.0).min(0.0) / 300.0 };
        self.due += seconds * 1000.0 / TICK_MS as f64 * (1.0 + hurry.clamp(-0.1, 0.2));
        while self.due >= 1.0 {
            let step = step_of(&self.shown) + 1;
            if step > step_of(&self.real) + FURTHEST_AHEAD {
                // No news for too long.
                self.due = 1.0;
                break;
            }
            self.due -= 1.0;
            self.own.insert(step, self.waiting);
            self.waiting = self.waiting.map(without_presses);
            self.guess(step);
        }
        // Once in a while without corrections.
        let oldest = step_of(&self.real);
        self.heard.retain(|h| h.0 + 2 * SAME_EVENT > oldest);
    }

    /// Own inputs that the host does not have yet.
    fn unconfirmed(&self) -> Steps {
        let first = self.got + 1;
        let first = self.own.range(first..).next().map_or(first, |(step, _)| *step);
        // Without gaps. There is one after a long silence, and then the older ones are too late anyway.
        let list = (first..).map_while(|step| self.own.get(&step)).copied().collect();
        Steps { first, list }
    }

    /// Compares a fingerprint from the host with our own, if we are that far.
    fn agrees(&self, (step, sum): (u32, u64)) -> bool {
        self.sums.iter().all(|(s, ours)| *s != step || *ours == sum)
    }
}

trait TruncateFront {
    fn truncate_front(&mut self, most: usize);
}
impl<T> TruncateFront for VecDeque<T> {
    fn truncate_front(&mut self, most: usize) {
        self.drain(..self.len().saturating_sub(most));
    }
}
