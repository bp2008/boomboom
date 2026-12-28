//! A computer that plays along.

use crate::{
    Game, Inputs, KEPT, Ping, Reason, SILENCE, STEPS, WAITING_EVERY, has_names, password, playing_every, relay::Name, secret, to_micros, to_ping, version,
    wire::{Bye, FromGuest, FromHost, Names, Pick, Seat, Steps, ToGuest, ToHost, Want},
};
use boomboom_rules::{Event, MAX_PLAYERS, PlayerInput, World};
use std::{collections::BTreeMap, net::SocketAddr};

const HELLO_EVERY: f64 = 0.25;
/// Nobody answers to the first message for this many seconds.
const HELLO_PATIENCE: f64 = 5.0;

/// A little longer than the host keeps the place, so that it is the host who says that it is over.
const PATIENCE_AFTER: f64 = 5.0;
/// Messages never take longer than this, in seconds. If they seem to, a clock is wrong.
const LONGEST_WAY: f64 = 8.0;
/// How many steps too early inputs should arrive, at the least. Only matters to somebody very far away.
const WANTED_MARGIN: f64 = 4.0;
/// Too far from the right moment for a change of speed, in steps.
const LOST: f64 = 40.0;
/// Presses from so many steps ago are forgotten when time jumps.
const STALE: f64 = 100.0;

enum State {
    /// Since when, and when we last knocked.
    Knocking { since: f64, last: f64 },
    In(u64),
    Over(Reason),
}

pub struct Guest {
    host: SocketAddr,
    nonce: u64,
    /// What the host asks for, and the number that it wants to have mixed into that.
    password: Option<String>,
    salt: Option<u64>,
    /// What the game is called, once we are in.
    name: Option<Name>,
    state: State,
    /// What the host knows us by, even when it is over.
    token: Option<u64>,
    /// See [`Found::host`].
    host_id: Option<u64>,
    /// Those from earlier connections to the same game, to get our players back.
    was: Vec<u64>,
    /// Who plays here, a bit for each person.
    people: u8,
    want: Want,
    /// Which of them have a gamepad, a bit each.
    gamepads: u8,
    last_heard: f64,
    last_sent: f64,
    read: u32,
    written: u32,
    /// Seconds to the host and back, evened out.
    ping: Option<f64>,
    /// The last clock that came back, and how many have.
    echo: (u32, u32),
    /// What the host showed when it sent its messages, less our clock when they arrived, evened out. In steps. And from
    /// how many messages.
    clock: Option<(f64, u32)>,
    /// How many steps further ahead than everybody else, as our inputs would be too late otherwise.
    extra: f64,
    /// Shows the same moment as everybody else, more or less.
    is_settled: bool,
    /// When time was passed on last.
    played: Option<f64>,
    /// What the people here did, by step and person, until the host has it.
    own: BTreeMap<u32, Inputs>,
    got: u32,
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
    /// The password of the game, if it has one.
    current_password: Option<String>,
    game: Option<Game>,
    out: Vec<Vec<u8>>,
}

impl Guest {
    /// `people` has a bit for each person who plays here.
    pub fn new(host: SocketAddr, people: u8, password: Option<String>, now: f64) -> Self {
        Guest {
            host,
            nonce: secret(),
            password,
            salt: None,
            name: None,
            state: State::Knocking { since: now, last: f64::MIN },
            token: None,
            host_id: None,
            was: vec![],
            people,
            want: Want::default(),
            gamepads: 0,
            last_heard: now,
            last_sent: f64::MIN,
            read: 0,
            written: 0,
            ping: None,
            echo: (0, 0),
            clock: None,
            extra: 0.0,
            is_settled: false,
            played: None,
            own: BTreeMap::new(),
            got: 0,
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
            current_password: None,
            game: None,
            out: vec![],
        }
    }

    /// To get back into a game after the connection was lost for good, or the program ended. The host looks for the first of these
    /// that is not in the game any more. See [`Guest::token`].
    pub fn come_back(&mut self, tokens: Vec<u64>) {
        self.was = tokens;
    }
    /// What the host knows us by. Nobody else must get to know it.
    pub fn token(&self) -> Option<u64> {
        self.token
    }

    /// Which game it is, wherever it was found. See [`Found::host`].
    pub fn host_id(&self) -> Option<u64> {
        self.host_id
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
    /// What the game is called.
    pub fn name(&self) -> Option<Name> {
        self.name
    }
    pub fn ping(&self) -> Ping {
        self.ping.map_or(0, to_ping)
    }
    pub fn game(&self) -> Option<&Game> {
        self.game.as_ref()
    }
    /// A bit for each person. Whoever stays has to keep their number.
    pub fn set_people(&mut self, people: u8) {
        self.people = people;
    }
    /// Asks for another slot for somebody here. It is up to the host whether they get it.
    pub fn ask_for_slot(&mut self, person: usize, slot: usize) {
        self.want = Want { number: self.want.number.wrapping_add(1).max(1), person: person as u8, slot: slot as u8 };
        self.last_sent = f64::MIN;
    }
    /// What others have to know to join as well, if anything.
    pub fn password(&self) -> Option<&str> {
        self.current_password.as_deref()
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
            Some(ToGuest::Welcome { nonce, token, host, name }) if is_knocking && nonce == self.nonce => {
                self.state = State::In(token);
                self.name = Some(name);
                (self.token, self.host_id) = (Some(token), Some(host));
                self.last_heard = now;
            }
            Some(ToGuest::Locked { nonce, salt, is_wrong }) if is_knocking && nonce == self.nonce => match (&self.password, self.salt) {
                (None, _) => self.state = State::Over(Reason::NeedsPassword),
                // Our first message had no password, and there may have been several of those.
                (Some(_), None) => {
                    self.salt = Some(salt);
                    if let State::Knocking { last, .. } = &mut self.state {
                        *last = f64::MIN;
                    }
                }
                (Some(_), Some(_)) if is_wrong => self.state = State::Over(Reason::WrongPassword),
                _ => {}
            },
            Some(ToGuest::Refused { nonce, version }) if self.read == 0 && nonce == self.nonce => {
                self.state = State::Over(if version { Reason::Version } else { Reason::Full });
            }
            Some(ToGuest::Bye { token: theirs, why }) if token == Some(theirs) => {
                self.state = State::Over(match why {
                    Bye::HostLeft => Reason::HostLeft,
                    Bye::Removed => Reason::Removed,
                    Bye::TooLate => Reason::TooLate,
                });
            }
            Some(ToGuest::Update(news)) if token == Some(news.token) => {
                self.last_heard = now;
                if news.number > self.read {
                    self.read = news.number;
                    self.hear(*news, now);
                }
            }
            Some(ToGuest::Presses { token: theirs, round, players, steps }) if token == Some(theirs) => {
                if let Some(game) = self.game.as_mut().filter(|g| g.number == round) {
                    game.overhear(&players, &steps);
                }
            }
            _ => {}
        }
    }

    fn hear(&mut self, news: FromHost, now: f64) {
        if news.echo > 0 && news.echo != self.echo.0 {
            self.echo = (news.echo, self.echo.1 + 1);
            let kept = news.kept as f64 / 1e6;
            let took = to_micros(now).wrapping_sub(news.echo) as f64 / 1e6 - kept;
            let took = took.clamp(0.0, LONGEST_WAY);
            // The first ones count more, or one bad one would be seen for long.
            let part = (1.0 / self.echo.1 as f64).max(0.05);
            self.ping = Some(self.ping.map_or(took, |b| b + (took - b) * part));
        }
        (self.you, self.seats, self.wins, self.ties) = (news.you, news.seats, news.wins, news.ties);
        if let Some(names) = news.names {
            self.names = names;
            let old = self.password.as_deref().filter(|_| self.salt.is_some());
            self.current_password = password::unseal(&news.password, old, news.token);
        }
        (self.pick, self.only_choice) = (news.pick, news.only_choice);
        let Some(round) = news.round else {
            self.game = None;
            return;
        };
        if self.game.as_ref().is_none_or(|g| g.number != round.number) {
            self.game = Some(Game::new(round.config, round.seed, round.looks, round.number, round.slots));
            (self.clock, self.is_settled, self.extra, self.got) = (None, false, 0.0, 0);
            self.own.clear();
        }
        let game = self.game.as_mut().expect("just made");
        game.hear(&round);
        self.got = self.got.max(round.got);
        self.own.retain(|step, _| *step > self.got);
        if !game.agrees(round.compare) {
            self.state = State::Over(Reason::Differs);
        }
        if round.paused {
            // Afterwards the right moment has to be found again.
            (self.clock, self.is_settled) = (None, false);
            return;
        }
        let shown = round.shown as f64 + round.part as f64 / 256.0 - now * STEPS;
        self.clock = Some(match self.clock {
            None => (shown, 1),
            Some((mean, count)) => (mean + (shown - mean) * (1.0 / (count + 1) as f64).max(0.05), count + 1),
        });
        if let Some(margin) = round.margin {
            let missing = WANTED_MARGIN - margin as f64;
            // Slowly, as it takes a while until this can be seen. And back even slower, as one bad moment is enough.
            self.extra = (self.extra + if missing > 0.0 { (missing * 0.01).min(1.0) } else { (missing + 10.0).min(0.0) * 0.002 }).clamp(0.0, 200.0);
        }
    }

    /// Lets time pass. `own` is what the people here are doing, by person.
    pub fn play(&mut self, now: f64, own: &Inputs) {
        let seconds = now - self.played.replace(now).unwrap_or(now);
        let (Some(game), State::In(_)) = (&mut self.game, &self.state) else { return };
        let mut by_player = Inputs::default();
        for (person, input) in own.iter().enumerate() {
            if let Some(player) = game.yours(person) {
                by_player[player] = *input;
            }
        }
        game.press(&by_player);
        game.refresh();
        let Some((clock, _)) = self.clock.filter(|_| !game.paused && !game.is_catching_up()) else {
            self.is_settled = false;
            return game.forget_presses();
        };
        // Everybody shows the same step at the same moment.
        let right = clock + (now + self.ping.unwrap_or(0.0) / 2.0) * STEPS + self.extra;
        let error = right - (game.shows() as f64 + game.due);
        if !self.is_settled || error.abs() > LOST {
            self.is_settled = true;
            game.due += error;
            // What was pressed long ago would only surprise everybody.
            self.own.retain(|step, _| *step as f64 + STALE > right);
        } else {
            // Slightly faster or slower until it is right. Nobody sees that.
            let passed = seconds * STEPS;
            game.due += passed + (0.1 * (error - passed)).clamp(-0.1 * passed, 0.1 * passed);
        }
        let yours: [Option<usize>; MAX_PLAYERS] = std::array::from_fn(|person| game.yours(person));
        let sent = &mut self.own;
        game.advance(|_, _| {}, |step, inputs| _ = sent.insert(step, yours.map(|p| p.map_or_else(PlayerInput::default, |p| inputs[p]))));
        game.follow(false);
        game.refresh();
    }

    /// Own inputs that the host does not have yet.
    fn unconfirmed(&self) -> Steps {
        let first = self.own.range(self.got + 1..).next().map_or(self.got + 1, |(step, _)| *step);
        // Without gaps. There is one after a long silence, and then the older ones are too late anyway.
        let list = (first..).map_while(|step| self.own.get(&step)).copied().collect();
        Steps { first, list }
    }

    /// Tells the host the news, if it is time. To be called every frame.
    pub fn tell(&mut self, now: f64) {
        let silence = self.silence(now);
        match self.state {
            State::Over(_) => {}
            State::Knocking { since, .. } if now - since > HELLO_PATIENCE => self.state = State::Over(Reason::NoAnswer),
            State::Knocking { since, last } => {
                if now - last > HELLO_EVERY {
                    self.state = State::Knocking { since, last: now };
                    let proof = self.password.as_ref().zip(self.salt).map(|(password, salt)| password::proof(password, salt, self.nonce));
                    self.out.push(ToHost::Hello { nonce: self.nonce, version: version(), people: self.people, was: self.was.clone(), proof }.write());
                }
            }
            State::In(_) if silence > KEPT[self.game.is_none() as usize] + PATIENCE_AFTER => self.state = State::Over(Reason::Lost),
            State::In(token) => {
                let is_urgent = self.game.as_ref().is_some_and(|g| g.turned & g.own() != 0);
                let is_playing = self.game.as_ref().is_some_and(|g| !g.paused || self.own_pick.is_some());
                let every = if is_playing && silence < SILENCE { playing_every(self.ping(), is_urgent) } else { WAITING_EVERY };
                if now - self.last_sent < every {
                    return;
                }
                self.last_sent = now;
                self.written += 1;
                self.game.iter_mut().for_each(|g| g.turned = 0);
                let game = self.game.as_ref();
                self.out.push(
                    ToHost::Update(FromGuest {
                        token,
                        number: self.written,
                        // Zero means none.
                        time: to_micros(now).max(1),
                        ping: self.ping(),
                        people: self.people,
                        want: self.want,
                        gamepads: self.gamepads,
                        names: has_names(self.written, game.is_some()).then_some(self.own_names),
                        next_after: self.next.0,
                        next_choice: self.next.1,
                        pick: self.own_pick,
                        round: game.map_or(0, |g| g.number),
                        have: game.map_or(0, Game::have),
                        steps: if game.is_some() { self.unconfirmed() } else { Steps::default() },
                    })
                    .write(),
                );
            }
        }
    }

    pub fn leave(&mut self) {
        self.say_goodbye(true);
    }
    /// The program ends, but may be started again. Until it is too late, our players are kept for that.
    pub fn go_away(&mut self) {
        self.say_goodbye(false);
    }
    fn say_goodbye(&mut self, is_final: bool) {
        // Also after an end that only we know of, so that the host does not keep the seats.
        if let Some(token) = self.token {
            for _ in 0..3 {
                self.out.push(ToHost::Bye { token, is_final }.write());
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
