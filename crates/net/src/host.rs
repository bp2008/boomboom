//! The computer whose round is the real one.

use crate::{
    Game, Inputs, KEPT, Ping, PlayerName, SILENCE, STEPS, Shortcut, WAITING_EVERY, add_presses, has_names,
    password::{self, Guesses, Proof},
    playing_every,
    relay::Name,
    secret, to_micros, version, without_presses,
    wire::{Bye, Device, Found, FromGuest, FromHost, NOBODY, Names, Pick, RoundNews, Seat, THE_HOST, ToGuest, ToHost, Want},
};
use boomboom_rules::{Config, Event, MAX_PLAYERS, World};
use std::{
    collections::VecDeque,
    hash::{BuildHasher, RandomState},
    net::SocketAddr,
};

/// Each of them may bring several players, or just watch.
const MOST_GUESTS: usize = 7;
/// With those that have not answered yet, which may not even exist.
const MOST_KNOWN: usize = 20;
/// Inputs further ahead than this are not kept.
const FURTHEST_AHEAD: u32 = 400;
/// So many steps after everybody has shown one, it is decided without waiting for inputs any longer. Nobody has to wait
/// for that, so it can be plenty.
const LATEST: u32 = 80;
/// Whoever has not been heard of for this many seconds stands still.
const HOLDS_ON: f64 = 0.6;
/// Presses that are later than this, in steps, would only surprise everybody.
const STALE: u32 = 100;
/// Over how many pictures it is looked at how late inputs come.
const LATENESS: usize = 120;
/// Half an hour. Rounds never take that long, but may be left running.
const LONGEST_HISTORY: usize = 360_000;

struct Guest {
    /// Counts up from the number after [`THE_HOST`].
    id: u8,
    address: SocketAddr,
    nonce: u64,
    token: u64,
    /// The password that was right when they came in.
    password: Option<String>,
    /// Has shown that it gets our messages.
    is_in: bool,
    last_heard: f64,
    /// Whether nothing comes from there any more, and for how long we have waited for them to come back.
    is_lost: bool,
    lost_for: f64,
    /// The program there has ended. Whatever still comes from it was under way before that.
    is_away: bool,
    last_sent: f64,
    /// Somebody else has just pressed something, which this one should hear of at once.
    is_owed: bool,
    /// Numbers of the last message in both directions.
    read: u32,
    written: u32,
    /// The guest's clock, and when that arrived.
    time: (u32, f64),
    ping: Ping,
    people: u8,
    /// The number of the last wish that was looked at.
    wanted: u8,
    want: Option<Want>,
    gamepads: u8,
    names: Names,
    next: (u32, u8),
    pick: Option<Pick>,
    // --- In the current round ---
    /// The player of each person there.
    yours: [Option<u8>; MAX_PLAYERS],
    /// The program was started anew during the round, and may count its people in another way.
    is_back: bool,
    have: u32,
    got: u32,
    /// When new ones came last.
    got_at: f64,
    /// What came too late, by person, to be made up for.
    late: Inputs,
    /// How many steps behind what we showed their inputs were lately.
    lateness: VecDeque<f32>,
}

struct Round {
    game: Game,
    slots: u8,
    /// Everything pressed so far. The last entry is that of the last step that is decided.
    history: VecDeque<Inputs>,
}

pub struct Host {
    /// See [`Found::host`].
    id: u64,
    name: Name,
    password: Option<String>,
    guesses: Guesses,
    /// Makes the numbers that go into proofs. Nobody outside can know it.
    salts: RandomState,
    /// Who has asked what kind of game this is, with what number and when.
    asked: Vec<(SocketAddr, u64, f64)>,
    guests: Vec<Guest>,
    seats: [Seat; MAX_PLAYERS],
    round: Option<Round>,
    rounds: u32,
    /// What the people at this computer have, by slot.
    devices: [Device; MAX_PLAYERS],
    own_names: Names,
    /// Of everybody who has a seat, by slot.
    names: Names,
    /// Who chooses the next round.
    pick: Option<Pick>,
    /// The only thing they can choose, if there is no more than that.
    only_choice: Option<u8>,
    reserved: [bool; MAX_PLAYERS],
    /// When everybody was told the news last.
    told: f64,
    /// To be sent.
    out: Vec<(SocketAddr, Vec<u8>)>,
}

impl Default for Host {
    fn default() -> Self {
        Host {
            id: secret(),
            name: default(),
            password: None,
            guesses: Guesses::new(),
            salts: RandomState::new(),
            asked: vec![],
            guests: vec![],
            seats: default(),
            round: None,
            rounds: 0,
            devices: default(),
            own_names: default(),
            names: default(),
            pick: None,
            only_choice: None,
            reserved: Default::default(),
            told: 0.0,
            out: vec![],
        }
    }
}

fn default<T: Default>() -> T {
    T::default()
}

impl Host {
    /// What the game is called.
    pub fn set_name(&mut self, name: Name) {
        self.name = name;
    }
    /// Others need it to get in from now on. Those who are in stay.
    pub fn set_password(&mut self, password: Option<String>) {
        self.password = password;
    }
    pub fn is_locked(&self) -> bool {
        self.password.is_some()
    }
    pub fn password(&self) -> Option<&str> {
        self.password.as_deref()
    }
    /// Slots that somebody at this computer has taken during a round, so that no newcomer gets them.
    pub fn reserve(&mut self, own: &[bool; MAX_PLAYERS]) {
        self.reserved = *own;
    }
    pub fn seats(&self) -> &[Seat; MAX_PLAYERS] {
        &self.seats
    }
    /// By slot. No two are the same.
    pub fn names(&self) -> &Names {
        &self.names
    }
    pub fn players(&self) -> usize {
        self.seats.iter().filter(|s| s.owner != NOBODY).count()
    }
    /// Computers that have joined, with players or without.
    pub fn guests(&self) -> usize {
        self.guests.iter().filter(|g| g.is_in).count()
    }

    pub fn receive(&mut self, from: SocketAddr, bytes: &[u8], now: f64) {
        let Some(message) = ToHost::read(bytes) else { return };
        match message {
            ToHost::Ask { nonce } => {
                // Answered in a moment. More than this at once are not from friends.
                if self.asked.len() < 200 {
                    self.asked.push((from, nonce, now));
                }
            }
            ToHost::Hello { nonce, version: theirs, people, was, proof } => {
                let answer = if theirs != version() {
                    ToGuest::Refused { nonce, version: true }
                } else if let Some(is_wrong) = self.keeps_out(from, nonce, proof, now) {
                    let Some(is_wrong) = is_wrong else { return };
                    ToGuest::Locked { nonce, salt: self.salt(from, nonce), is_wrong }
                } else {
                    match self.welcome(from, nonce, people, &was, now) {
                        Some(token) => ToGuest::Welcome { nonce, token, host: self.id, name: self.name },
                        None => ToGuest::Refused { nonce, version: false },
                    }
                };
                self.out.push((from, answer.write()));
            }
            ToHost::Update(m) => {
                let is_full = self.guests() >= MOST_GUESTS;
                let Some(i) = self.guests.iter().position(|g| g.token == m.token) else {
                    // Somebody whose place we have not kept until now.
                    self.out.push((from, ToGuest::Bye { token: m.token, why: Bye::TooLate }.write()));
                    return;
                };
                if self.guests[i].is_away {
                    return;
                }
                // Routers sometimes give a connection another address, and so does a relay that was restarted.
                if m.number > self.guests[i].read {
                    self.guests[i].address = from;
                }
                if is_full && !self.guests[i].is_in {
                    // Others were faster.
                    let nonce = self.guests.remove(i).nonce;
                    self.out.push((from, ToGuest::Refused { nonce, version: false }.write()));
                } else {
                    if self.guests[i].is_back {
                        self.find_players(i, m.people);
                    }
                    self.guests[i].hear(m, self.round.as_mut().map(|r| &mut r.game), now);
                }
            }
            ToHost::Bye { token, is_final } => {
                let Some(i) = self.guests.iter().position(|g| g.token == token) else { return };
                if is_final {
                    self.let_go(i);
                } else {
                    // Nobody need wait to find that out.
                    let guest = &mut self.guests[i];
                    guest.is_away = true;
                    guest.last_heard = guest.last_heard.min(now - SILENCE);
                }
            }
        }
    }

    /// Whoever plays at a computer that has come back takes over the players there, even if they have another number now.
    /// Otherwise somebody who had used another keyboard or gamepad first would stand beside their own player.
    fn find_players(&mut self, guest: usize, people: u8) {
        let guest = &mut self.guests[guest];
        for new in (0..MAX_PLAYERS).filter(|p| people >> p & 1 == 1) {
            let has_seat = |p: usize, seats: &[Seat; MAX_PLAYERS]| seats.iter().any(|s| (s.owner, s.index as usize) == (guest.id, p));
            if has_seat(new, &self.seats) {
                continue;
            }
            let Some(old) = (0..MAX_PLAYERS).find(|p| people >> p & 1 == 0 && has_seat(*p, &self.seats)) else { return };
            guest.yours.swap(old, new);
            self.seats.iter_mut().filter(|s| (s.owner, s.index as usize) == (guest.id, old)).for_each(|s| s.index = new as u8);
        }
    }

    /// Somebody is gone for good. Their seats are free, and their players leave the round.
    fn let_go(&mut self, guest: usize) -> Guest {
        let guest = self.guests.remove(guest);
        if let Some(round) = &mut self.round {
            guest.yours.iter().flatten().for_each(|player| round.game.take_out(*player as usize));
        }
        self.seats.iter_mut().filter(|s| s.owner == guest.id).for_each(|s| *s = Seat::default());
        self.name_everybody();
        guest
    }

    fn salt(&self, address: SocketAddr, nonce: u64) -> u64 {
        self.salts.hash_one((address, nonce))
    }

    /// Whether somebody has to stay outside, and then whether their password was wrong. If there have been too
    /// many of those, that is not even said.
    fn keeps_out(&mut self, address: SocketAddr, nonce: u64, proof: Option<Proof>, now: f64) -> Option<Option<bool>> {
        let password = self.password.as_ref()?;
        if self.guests.iter().any(|g| g.address == address && g.nonce == nonce) {
            return None; // our answer got lost
        }
        let Some(proof) = proof else { return Some(Some(false)) };
        if !self.guesses.may(now) {
            return Some(None);
        }
        if proof == password::proof(password, self.salt(address, nonce), nonce) {
            return None;
        }
        self.guesses.miss();
        Some(Some(true))
    }

    fn welcome(&mut self, address: SocketAddr, nonce: u64, people: u8, was: &[u64], now: f64) -> Option<u64> {
        if let Some(known) = self.guests.iter().find(|g| g.address == address && g.nonce == nonce) {
            return Some(known.token);
        }
        let token = secret();
        // Somebody who starts again, after a crash for example. They get everything back that was theirs.
        // But nobody can take the place of another copy of the game that is still there.
        let is_theirs = |g: &Guest| g.address == address || was.contains(&g.token) && now - g.last_heard > HOLDS_ON;
        if let Some(guest) = self.guests.iter_mut().find(|g| is_theirs(g)) {
            (guest.address, guest.nonce, guest.token, guest.password) = (address, nonce, token, self.password.clone());
            (guest.last_heard, guest.lost_for, guest.last_sent, guest.read, guest.have) = (now, 0.0, f64::MIN, 0, 0);
            (guest.time, guest.ping, guest.wanted) = ((0, now), 0, 0);
            (guest.is_back, guest.is_away) = (true, false);
            return Some(token);
        }
        if self.guests() >= MOST_GUESTS || self.guests.len() >= MOST_KNOWN {
            return None;
        }
        let id = (THE_HOST + 1..).find(|id| self.guests.iter().all(|g| g.id != *id))?;
        self.guests.push(Guest {
            id,
            address,
            nonce,
            token,
            password: self.password.clone(),
            is_in: false,
            last_heard: now,
            is_lost: false,
            lost_for: 0.0,
            is_away: false,
            last_sent: f64::MIN,
            is_owed: false,
            read: 0,
            written: 0,
            time: (0, now),
            ping: 0,
            people,
            wanted: 0,
            want: None,
            gamepads: 0,
            names: Default::default(),
            next: (0, 0),
            pick: None,
            yours: [None; MAX_PLAYERS],
            is_back: false,
            have: 0,
            got: 0,
            got_at: f64::MIN,
            late: Inputs::default(),
            lateness: VecDeque::new(),
        });
        Some(token)
    }

    /// Gives seats to everybody, for the next round. `own` are those taken at this computer, and come first. The others
    /// keep theirs as long as they can. Not to be called during a round.
    pub fn arrange(&mut self, own: &[bool; MAX_PLAYERS]) {
        let before = std::mem::take(&mut self.seats);
        for i in (0..MAX_PLAYERS).filter(|i| own[*i]) {
            self.seats[i] = Seat { owner: THE_HOST, index: i as u8, device: self.devices[i], ..Seat::default() };
        }
        for g in 0..self.guests.len() {
            for person in self.guests[g].present() {
                let old = before.iter().position(|s| (s.owner, s.index) == (self.guests[g].id, person));
                self.seat(g, person, old);
            }
        }
        for g in 0..self.guests.len() {
            // Whoever asks for a slot gets it if nobody has it.
            if let Some(want) = self.guests[g].want.take()
                && self.guests[g].present().any(|p| p == want.person)
                && self.seats[want.slot as usize].owner == NOBODY
            {
                let id = self.guests[g].id;
                self.seats.iter_mut().filter(|s| (s.owner, s.index) == (id, want.person)).for_each(|s| *s = Seat::default());
                self.seat(g, want.person, Some(want.slot as usize));
            }
        }
        self.seat_newcomers();
        self.name_everybody();
    }

    /// Gives a seat to those who have none yet. During a round that is for the next one, so whoever plays keeps theirs.
    fn seat_newcomers(&mut self) {
        let playing = self.round.as_ref().map_or(0, |r| r.slots);
        for g in 0..self.guests.len() {
            for person in self.guests[g].present() {
                let id = self.guests[g].id;
                if !self.seats.iter().any(|s| (s.owner, s.index) == (id, person)) {
                    // Better one that did not just belong to somebody else.
                    let is_free = |i: &usize| self.seats[*i].owner == NOBODY && !(self.reserved[*i] && self.round.is_some());
                    let free = (0..MAX_PLAYERS).filter(is_free).min_by_key(|i| playing >> i & 1);
                    self.seat(g, person, free);
                }
            }
        }
    }

    fn seat(&mut self, guest: usize, person: u8, slot: Option<usize>) {
        let guest = &self.guests[guest];
        if let Some(i) = slot.filter(|i| self.seats[*i].owner == NOBODY) {
            self.seats[i] = guest.seat(person);
        }
    }

    /// Two slots change places, with whoever is there. Own players also have to change places in `own` of [`Host::arrange`]. Not to be
    /// called while a round goes on.
    pub fn swap(&mut self, a: usize, b: usize) {
        self.seats.swap(a, b);
    }

    /// The people here come first, so it is others who get a number behind theirs. Bots are all the same.
    fn name_everybody(&mut self) {
        self.names = Names::default();
        for is_here in [true, false] {
            for i in (0..MAX_PLAYERS).filter(|i| (self.seats[*i].owner == THE_HOST) == is_here) {
                let Seat { owner, index, device, .. } = self.seats[i];
                let own = if is_here {
                    self.own_names[i]
                } else {
                    self.guests.iter().find(|g| g.id == owner).map_or(PlayerName::default(), |g| g.names[index as usize])
                };
                self.names[i] = if device == Device::Bot { own } else { own.apart_from(&self.names) };
            }
        }
    }

    /// Begins a round for everybody who has a seat. `config` must be for exactly that many, and
    /// `looks` is passed on as it is. Returns the slot of each player.
    pub fn start(&mut self, config: Config, seed: u64, looks: [u8; 2]) -> Vec<usize> {
        let slots: Vec<usize> = (0..MAX_PLAYERS).filter(|i| self.seats[*i].owner != NOBODY).collect();
        assert_eq!(slots.len(), config.players);
        for guest in &mut self.guests {
            guest.yours = std::array::from_fn(|person| {
                let is_theirs = |i: &usize| (self.seats[*i].owner, self.seats[*i].index as usize) == (guest.id, person);
                slots.iter().position(is_theirs).map(|p| p as u8)
            });
            (guest.have, guest.got, guest.late) = (0, 0, Inputs::default());
            guest.lateness.clear();
            guest.is_back = false;
        }
        self.rounds += 1;
        let bits = slots.iter().fold(0, |bits, i| bits | 1 << i);
        let mut game = Game::new(config, seed, looks, self.rounds, bits);
        let own = slots.iter().enumerate().filter(|(_, slot)| self.seats[**slot].owner == THE_HOST);
        game.set_own(own.fold(0, |bits, (player, _)| bits | 1 << player));
        self.round = Some(Round { game, slots: bits, history: VecDeque::new() });
        slots
    }

    pub fn end(&mut self) {
        self.round = None;
    }

    pub fn game(&self) -> Option<&Game> {
        self.round.as_ref().map(|r| &r.game)
    }

    /// What the people at this computer have, by slot. Counts from the next [`Host::arrange`] on.
    pub fn set_devices(&mut self, devices: [Device; MAX_PLAYERS]) {
        self.devices = devices;
    }
    /// The same for their names.
    pub fn set_names(&mut self, names: Names) {
        self.own_names = names;
    }

    /// Guests who are choosing the next round, or would like to.
    pub fn picks(&self) -> impl Iterator<Item = Pick> {
        // Nobody can speak for others.
        let is_theirs = |g: &&Guest, p: &Pick| self.seats.get(p.slot as usize).is_some_and(|s| s.owner == g.id);
        self.guests.iter().filter_map(move |g| g.pick.filter(|p| is_theirs(&g, p)))
    }
    /// Lets everybody see who chooses, and what.
    pub fn set_pick(&mut self, pick: Option<Pick>) {
        self.pick = pick;
    }
    /// Tells everybody that there is nothing else to choose, or that there is.
    pub fn set_only_choice(&mut self, choice: Option<u8>) {
        self.only_choice = choice;
    }

    /// What a guest wants to go on with after the current round. The one who chooses comes first, and
    /// while there is one, nobody else counts.
    pub fn wanted_next(&self) -> Option<u8> {
        let round = self.round.as_ref()?;
        let chooser = self.pick.map(|p| self.seats.get(p.slot as usize).map_or(THE_HOST, |s| s.owner));
        self.guests.iter().filter(|g| chooser.is_none_or(|c| c == g.id)).find(|g| g.next.0 == round.game.number).map(|g| g.next.1)
    }

    /// Lets time pass. `own` is what the people here are doing, by player. Before every step, `think` can change that for
    /// bots, and gets to see the round as it is shown.
    pub fn play(&mut self, now: f64, seconds: f64, own: &Inputs, think: impl FnMut(&World, &mut Inputs)) {
        let Some(round) = &mut self.round else { return };
        round.game.press(own);
        settle(round, &mut self.guests, now);
        round.game.refresh();
        round.game.due += seconds * STEPS;
        round.game.advance(think, |_, _| {});
        settle(round, &mut self.guests, now);
        round.game.refresh();
        if seconds > 0.0 {
            self.watch_lateness(now);
        }
    }

    /// Finds out how late the inputs of guests are, for them to know whether they come early enough to count.
    fn watch_lateness(&mut self, now: f64) {
        let Some(round) = &self.round else { return };
        let shown = round.game.shows() as f32;
        for guest in &mut self.guests {
            if guest.yours.iter().all(Option::is_none) || guest.got == 0 || now - guest.got_at > HOLDS_ON {
                // Not just late, but not there.
                guest.lateness.clear();
                continue;
            }
            guest.lateness.push_back(shown - guest.got as f32);
            guest.lateness.drain(..guest.lateness.len().saturating_sub(LATENESS));
        }
    }

    /// What happened since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        self.round.as_mut().map(|r| std::mem::take(&mut r.game.events)).unwrap_or_default()
    }
    /// The corrections since the last call, to be able to hide them.
    pub fn take_slips(&mut self) -> Vec<(World, World)> {
        self.round.as_mut().map(|r| std::mem::take(&mut r.game.slips)).unwrap_or_default()
    }
    /// What the steps that were decided since the last call were played with.
    pub fn take_record(&mut self) -> Vec<Inputs> {
        self.round.as_mut().map(|r| std::mem::take(&mut r.game.record)).unwrap_or_default()
    }

    /// Tells everybody the news, if it is time. To be called every frame.
    pub fn tell(&mut self, now: f64, paused: bool, wins: &[u32; MAX_PLAYERS], ties: u32) {
        let passed = now - std::mem::replace(&mut self.told, now);
        let kept = KEPT[self.round.is_none() as usize];
        for i in (0..self.guests.len()).rev() {
            let guest = &mut self.guests[i];
            guest.is_lost = guest.is_in && now - guest.last_heard > SILENCE;
            if now - guest.last_heard < SILENCE {
                guest.lost_for = 0.0;
            } else if !paused || self.round.is_none() {
                // While everything stands still, there is time to look for the cable.
                guest.lost_for += passed.min(1.0);
            }
            if guest.lost_for > kept {
                let guest = self.let_go(i);
                self.out.push((guest.address, ToGuest::Bye { token: guest.token, why: Bye::TooLate }.write()));
            }
        }
        if self.round.is_some() {
            self.seat_newcomers();
            self.name_everybody();
        }
        for seat in &mut self.seats {
            if let Some(guest) = self.guests.iter().find(|g| g.id == seat.owner) {
                *seat = guest.seat(seat.index);
            }
        }
        // Somebody who chooses a level is watched by everybody.
        let is_playing = self.round.is_some() && (!paused || self.pick.is_some());
        let turned = self.round.as_mut().map_or(0, |r| std::mem::take(&mut r.game.turned));
        let (early, known) = self.round.as_ref().map(|r| r.game.early()).unwrap_or_default();
        for guest in self.guests.iter_mut().filter(|g| g.is_in) {
            guest.is_owed |= turned & !guest.players() != 0;
            let every = if is_playing && now - guest.last_heard < SILENCE { playing_every(guest.ping, guest.is_owed) } else { WAITING_EVERY };
            if now - guest.last_sent < every {
                continue;
            }
            guest.last_sent = now;
            guest.written += 1;
            guest.is_owed = false;
            let names = has_names(guest.written, self.round.is_some()).then_some(self.names);
            let secret = self.password.as_ref().filter(|_| names.is_some());
            let mut news = FromHost {
                token: guest.token,
                number: guest.written,
                echo: guest.time.0,
                kept: to_micros((now - guest.time.1).max(0.0)),
                you: guest.id,
                seats: self.seats,
                names,
                wins: *wins,
                ties,
                pick: self.pick,
                only_choice: self.only_choice,
                password: secret.map(|p| password::seal(p, guest.password.as_deref(), guest.token)).unwrap_or_default(),
                round: None,
            };
            let mut steps = (0, None);
            if let Some(Round { game, slots, history, .. }) = &self.round {
                let late = guest.lateness.iter().copied().reduce(f32::max);
                news.round = Some(RoundNews {
                    number: game.number,
                    config: game.config,
                    seed: game.seed,
                    looks: game.looks,
                    slots: *slots,
                    yours: guest.yours,
                    paused,
                    now: game.now(),
                    shown: game.shows(),
                    part: (game.due.clamp(0.0, 1.0) * 255.0) as u8,
                    margin: late.map(|late| (LATEST as f32 - late).clamp(-9999.0, 9999.0) as i16),
                    got: guest.got,
                    compare: game.compare(),
                    early,
                    steps: Default::default(),
                });
                let oldest = game.now() + 1 - history.len() as u32;
                let first = (guest.have + 1).max(oldest);
                steps = (first, Some(history.range((first - oldest) as usize..)));
            }
            let steps = (steps.0, steps.1.into_iter().flatten().chain(&known).copied());
            self.out.push((guest.address, news.write_with(steps.0, steps.1)));
        }
    }

    /// Throws a guest out, and says where they were. Only a relay can keep them from coming back.
    pub fn remove(&mut self, owner: u8) -> Option<SocketAddr> {
        let guest = self.let_go(self.guests.iter().position(|g| g.id == owner)?);
        for _ in 0..3 {
            self.out.push((guest.address, ToGuest::Bye { token: guest.token, why: Bye::Removed }.write()));
        }
        Some(guest.address)
    }

    /// Lets everybody know that it is over.
    pub fn leave(&mut self) {
        for guest in self.guests.drain(..) {
            // There is no answer to this, so it is said more than once.
            for _ in 0..3 {
                self.out.push((guest.address, ToGuest::Bye { token: guest.token, why: Bye::HostLeft }.write()));
            }
        }
        self.round = None;
    }

    /// Whether anybody else can come in. While somebody is lost there has to be, or they could not come back.
    pub fn has_room(&self) -> bool {
        self.players() < MAX_PLAYERS && self.guests() < MOST_GUESTS || self.guests.iter().any(|g| g.is_lost)
    }

    /// Who presses at once may be passed on to. See [`Shortcut`].
    pub fn shortcut(&self) -> Shortcut {
        let is_playing = |g: &&Guest| g.is_in && !g.is_lost;
        let guests = self.guests.iter().filter(is_playing).map(|g| (g.address, g.token, g.yours)).collect();
        Shortcut { round: self.round.as_ref().map_or(0, |r| r.game.number), guests, passed: vec![] }
    }

    /// What has to be sent now.
    pub fn take_messages(&mut self, now: f64) -> Vec<(SocketAddr, Vec<u8>)> {
        for (from, nonce, at) in std::mem::take(&mut self.asked) {
            let players = self.players();
            let found = Found {
                host: self.id,
                name: self.name,
                same_version: true,
                players: players as u8,
                has_room: self.has_room(),
                playing: self.round.is_some(),
                is_locked: self.is_locked(),
                kept: (now - at).max(0.0),
            };
            self.out.push((from, ToGuest::Found { nonce, version: version(), found }.write()));
        }
        std::mem::take(&mut self.out)
    }
}

/// Decides all steps for which it is known what everybody presses, and those that can't wait any longer.
fn settle(round: &mut Round, guests: &mut [Guest], now: f64) {
    // Who is waited for. Others are not there at the moment.
    let mut here = u8::MAX;
    for guest in guests.iter().filter(|g| now - g.last_heard > HOLDS_ON) {
        guest.yours.iter().flatten().for_each(|player| here &= !(1 << player));
    }
    let game = &mut round.game;
    while game.now() < game.shows() {
        let step = game.now() + 1;
        let is_known = |player: usize| here >> player & 1 == 0 || game.known_to(player) >= step;
        if !(0..game.config.players).all(is_known) && game.shows() - step < LATEST {
            break;
        }
        let mut inputs = game.best_inputs(here);
        for guest in guests.iter_mut() {
            for (person, player) in guest.yours.iter().enumerate() {
                // No press may get lost.
                if let Some(player) = player.map(usize::from).filter(|p| game.known_to(*p) < step) {
                    add_late(&mut inputs[player], &mut guest.late[person]);
                }
            }
        }
        game.decide(inputs);
        round.history.push_back(inputs);
        if round.history.len() > LONGEST_HISTORY {
            round.history.pop_front();
        }
    }
}

fn add_late(input: &mut crate::PlayerInput, late: &mut crate::PlayerInput) {
    let newer = input.tapped;
    add_presses(input, &std::mem::take(late));
    // Of two directions the newer one counts.
    input.tapped = newer.or(input.tapped);
}

impl Guest {
    /// The players there, a bit each.
    fn players(&self) -> u8 {
        self.yours.iter().flatten().fold(0, |bits, p| bits | 1 << p)
    }

    /// The numbers of the people there.
    fn present(&self) -> impl Iterator<Item = u8> + use<> {
        let people = if self.is_in { self.people } else { 0 };
        (0..MAX_PLAYERS as u8).filter(move |p| people >> p & 1 == 1)
    }

    fn seat(&self, person: u8) -> Seat {
        let device = if self.gamepads >> person & 1 == 1 { Device::Gamepad } else { Device::Keyboard };
        Seat { owner: self.id, index: person, device, ping: self.ping, is_lost: self.is_lost }
    }

    fn hear(&mut self, m: FromGuest, game: Option<&mut Game>, now: f64) {
        self.last_heard = now;
        self.is_in = true;
        if m.number <= self.read {
            return; // overtaken by a newer one
        }
        self.read = m.number;
        self.time = (m.time, now);
        (self.ping, self.people, self.gamepads, self.next, self.pick) = (m.ping, m.people, m.gamepads, (m.next_after, m.next_choice), m.pick);
        self.names = m.names.unwrap_or(self.names);
        if m.want.number != 0 && m.want.number != self.wanted {
            (self.wanted, self.want) = (m.want.number, Some(m.want));
        }
        let Some(game) = game.filter(|g| g.number == m.round) else { return };
        let step = game.now();
        self.have = self.have.max(m.have.min(step));
        for (i, inputs) in m.steps.list.iter().enumerate() {
            let at = m.steps.first + i as u32;
            if at <= self.got || at > game.shows() + FURTHEST_AHEAD {
                continue;
            }
            (self.got, self.got_at) = (at, now);
            for (person, player) in self.yours.iter().enumerate() {
                let Some(player) = player.map(usize::from) else { continue };
                let mut input = inputs[person];
                input.quits = false;
                if at <= step {
                    if at + STALE > step {
                        add_presses(&mut self.late[person], &input);
                    }
                    continue;
                }
                // Some are missing after a long silence.
                while game.known_to(player) + 1 < at {
                    game.learn(player, game.known_to(player) + 1, without_presses(input));
                }
                add_late(&mut input, &mut self.late[person]);
                game.learn(player, at, input);
            }
        }
    }
}
