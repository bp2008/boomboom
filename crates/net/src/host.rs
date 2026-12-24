//! The computer whose round is the real one.

use crate::{
    COMPARE_EVERY, Inputs, PATIENCE, PLAYING_EVERY, PlayerName, WAITING_EVERY, add_presses, has_names, secret, version, without_presses,
    wire::{Device, FromGuest, FromHost, NOBODY, Names, Pick, RoundNews, Seat, THE_HOST, ToGuest, ToHost},
};
use boomboom_rules::{Config, MAX_PLAYERS, PlayerInput, World};
use std::{
    collections::{BTreeMap, VecDeque},
    net::SocketAddr,
};

/// Each of them may bring several players, or just watch.
const MOST_GUESTS: usize = 7;
/// With those that have not answered yet, which may not even exist.
const MOST_KNOWN: usize = 20;
/// Inputs further ahead than this are not kept.
const FURTHEST_AHEAD: u32 = 400;
/// Over how many steps the margin is taken.
const MARGIN_STEPS: usize = 60;
/// Inputs this many steps late and then in time again mean that the guest corrected its clock at once.
const LEAP: u32 = 15;
/// Half an hour. Rounds never take that long, but may be left running.
const LONGEST_HISTORY: usize = 360_000;

struct Guest {
    /// Counts up from the number after [`THE_HOST`].
    id: u8,
    address: SocketAddr,
    nonce: u64,
    token: u64,
    /// Has shown that it gets our messages.
    is_in: bool,
    last_heard: f64,
    last_sent: f64,
    /// Numbers of the last message in both directions.
    read: u32,
    written: u32,
    /// The guest's clock, and when that arrived.
    time: (u32, f64),
    ping: u16,
    people: u8,
    gamepads: u8,
    names: Names,
    next: (u32, u8),
    pick: Option<Pick>,
    // --- In the current round ---
    /// The player of each person there.
    yours: [Option<u8>; MAX_PLAYERS],
    have: u32,
    got: u32,
    /// Inputs for steps still to come, by person.
    early: BTreeMap<u32, Inputs>,
    last: Inputs,
    /// How early inputs were for each of the last steps.
    margins: VecDeque<i32>,
}

struct Round {
    number: u32,
    config: Config,
    seed: u64,
    looks: [u8; 2],
    slots: u8,
    now: u32,
    /// Everything pressed so far. The last entry is that of step `now`.
    history: VecDeque<Inputs>,
    compare: (u32, u64),
}

#[derive(Default)]
pub struct Host {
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
    /// To be sent.
    out: Vec<(SocketAddr, Vec<u8>)>,
}

impl Host {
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
                let answer = ToGuest::Found { nonce, version: version(), players: self.players() as u8, playing: self.round.is_some() };
                self.out.push((from, answer.write()));
            }
            ToHost::Hello { nonce, version: theirs, people } => {
                let answer = if theirs != version() {
                    ToGuest::Refused { nonce, version: true }
                } else {
                    match self.welcome(from, nonce, people, now) {
                        Some(token) => ToGuest::Welcome { nonce, token },
                        None => ToGuest::Refused { nonce, version: false },
                    }
                };
                self.out.push((from, answer.write()));
            }
            ToHost::Update(m) => {
                let round = self.round.as_ref().map(|r| (r.number, r.now));
                let is_full = self.guests() >= MOST_GUESTS;
                let Some(i) = self.guests.iter().position(|g| g.token == m.token) else { return };
                // Routers sometimes give a connection another address, and so does a relay that was restarted.
                if m.number > self.guests[i].read {
                    self.guests[i].address = from;
                }
                if is_full && !self.guests[i].is_in {
                    // Others were faster.
                    let nonce = self.guests.remove(i).nonce;
                    self.out.push((from, ToGuest::Refused { nonce, version: false }.write()));
                } else {
                    self.guests[i].hear(m, round, now);
                }
            }
            ToHost::Bye { token } => self.guests.retain(|g| g.token != token),
        }
    }

    fn welcome(&mut self, address: SocketAddr, nonce: u64, people: u8, now: f64) -> Option<u64> {
        if let Some(known) = self.guests.iter().find(|g| g.address == address && g.nonce == nonce) {
            return Some(known.token);
        }
        // Somebody who starts again, after a crash for example.
        self.guests.retain(|g| g.address != address);
        if self.guests() >= MOST_GUESTS || self.guests.len() >= MOST_KNOWN {
            return None;
        }
        let id = (THE_HOST + 1..).find(|id| self.guests.iter().all(|g| g.id != *id))?;
        let token = secret();
        self.guests.push(Guest {
            id,
            address,
            nonce,
            token,
            is_in: false,
            last_heard: now,
            last_sent: f64::MIN,
            read: 0,
            written: 0,
            time: (0, now),
            ping: 0,
            people,
            gamepads: 0,
            names: Default::default(),
            next: (0, 0),
            pick: None,
            yours: [None; MAX_PLAYERS],
            have: 0,
            got: 0,
            early: BTreeMap::new(),
            last: Inputs::default(),
            margins: VecDeque::new(),
        });
        Some(token)
    }

    /// Gives seats to everybody, for the next round. `own` are those taken at this computer, and come
    /// first. The others keep theirs as long as they can.
    pub fn arrange(&mut self, own: &[bool; MAX_PLAYERS]) {
        let before = std::mem::take(&mut self.seats);
        for (index, i) in (0..MAX_PLAYERS).filter(|i| own[*i]).enumerate() {
            self.seats[i] = Seat { owner: THE_HOST, index: index as u8, device: self.devices[i], ping: 0 };
        }
        for keep in [true, false] {
            for guest in self.guests.iter().filter(|g| g.is_in) {
                for index in 0..guest.people {
                    let is_theirs = |s: &Seat| (s.owner, s.index) == (guest.id, index);
                    if self.seats.iter().any(is_theirs) {
                        continue;
                    }
                    let place = if keep { before.iter().position(is_theirs) } else { self.seats.iter().position(|s| s.owner == NOBODY) };
                    if let Some(i) = place.filter(|i| self.seats[*i].owner == NOBODY) {
                        self.seats[i] = Seat { owner: guest.id, index, device: if guest.gamepads >> index & 1 == 1 { Device::Gamepad } else { Device::Keyboard }, ping: guest.ping };
                    }
                }
            }
        }
        self.name_everybody();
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
            (guest.have, guest.got, guest.last) = (0, 0, Inputs::default());
            guest.early.clear();
            guest.margins.clear();
        }
        self.rounds += 1;
        self.round = Some(Round {
            number: self.rounds,
            config,
            seed,
            looks,
            slots: slots.iter().fold(0, |bits, i| bits | 1 << i),
            now: 0,
            history: VecDeque::new(),
            compare: (0, 0),
        });
        slots
    }

    pub fn end(&mut self) {
        self.round = None;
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
        self.guests.iter().filter(|g| chooser.is_none_or(|c| c == g.id)).find(|g| g.next.0 == round.number).map(|g| g.next.1)
    }

    /// Decides what the next step is played with. `own` is by player, and only counts for those at
    /// this computer.
    pub fn step(&mut self, own: &Inputs) -> Inputs {
        let mut inputs = *own;
        let Some(round) = &mut self.round else { return inputs };
        round.now += 1;
        let slots = (0..MAX_PLAYERS).filter(|i| round.slots >> i & 1 == 1);
        for (player, slot) in slots.enumerate() {
            if self.seats[slot].owner != THE_HOST {
                inputs[player] = PlayerInput::default();
            }
        }
        for guest in &mut self.guests {
            let theirs = guest.play(round.now);
            for (person, player) in guest.yours.iter().enumerate() {
                if let Some(player) = player {
                    inputs[*player as usize] = theirs[person];
                }
            }
        }
        round.history.push_back(inputs);
        if round.history.len() > LONGEST_HISTORY {
            round.history.pop_front();
        }
        inputs
    }

    /// After every step, with its result.
    pub fn stepped(&mut self, world: &World) {
        if let Some(round) = self.round.as_mut().filter(|r| r.now % COMPARE_EVERY == 0) {
            round.compare = (round.now, world.checksum());
        }
    }

    /// Tells everybody the news, if it is time. To be called every frame.
    pub fn tell(&mut self, now: f64, paused: bool, wins: &[u32; MAX_PLAYERS], ties: u32) {
        self.guests.retain(|g| now - g.last_heard < PATIENCE);
        // Somebody who chooses a level is watched by everybody.
        let every = if self.round.is_some() && (!paused || self.pick.is_some()) { PLAYING_EVERY } else { WAITING_EVERY };
        for guest in self.guests.iter_mut().filter(|g| g.is_in && now - g.last_sent >= every) {
            guest.last_sent = now;
            guest.written += 1;
            let mut news = FromHost {
                token: guest.token,
                number: guest.written,
                echo: guest.time.0,
                kept: ((now - guest.time.1) * 1000.0) as u16,
                you: guest.id,
                seats: self.seats,
                names: has_names(guest.written, self.round.is_some()).then_some(self.names),
                wins: *wins,
                ties,
                pick: self.pick,
                only_choice: self.only_choice,
                round: None,
            };
            let mut steps = (0, None);
            if let Some(r) = &self.round {
                news.round = Some(RoundNews {
                    number: r.number,
                    config: r.config,
                    seed: r.seed,
                    looks: r.looks,
                    slots: r.slots,
                    yours: guest.yours,
                    paused,
                    now: r.now,
                    margin: guest.margins.iter().min().map(|m| (*m).clamp(-9999, 9999) as i16),
                    got: guest.got,
                    compare: r.compare,
                    steps: Default::default(),
                });
                let oldest = r.now + 1 - r.history.len() as u32;
                let first = (guest.have + 1).max(oldest);
                steps = (first, Some(r.history.range((first - oldest) as usize..)));
            }
            self.out.push((guest.address, news.write_with(steps.0, steps.1.into_iter().flatten())));
        }
    }

    /// Throws a guest out, and says where they were. Only a relay can keep them from coming back.
    pub fn remove(&mut self, owner: u8) -> Option<SocketAddr> {
        let guest = self.guests.remove(self.guests.iter().position(|g| g.id == owner)?);
        for _ in 0..3 {
            self.out.push((guest.address, ToGuest::Bye { token: guest.token, removed: true }.write()));
        }
        Some(guest.address)
    }

    /// Lets everybody know that it is over.
    pub fn leave(&mut self) {
        for guest in self.guests.drain(..) {
            // There is no answer to this, so it is said more than once.
            for _ in 0..3 {
                self.out.push((guest.address, ToGuest::Bye { token: guest.token, removed: false }.write()));
            }
        }
        self.round = None;
    }

    pub fn take_messages(&mut self) -> Vec<(SocketAddr, Vec<u8>)> {
        std::mem::take(&mut self.out)
    }
}

impl Guest {
    fn hear(&mut self, m: FromGuest, round: Option<(u32, u32)>, now: f64) {
        self.last_heard = now;
        self.is_in = true;
        if m.number <= self.read {
            return; // overtaken by a newer one
        }
        self.read = m.number;
        self.time = (m.time, now);
        (self.ping, self.people, self.gamepads, self.next, self.pick) = (m.ping, m.people, m.gamepads, (m.next_after, m.next_choice), m.pick);
        self.names = m.names.unwrap_or(self.names);
        let Some((_, step)) = round.filter(|r| r.0 == m.round) else { return };
        self.have = self.have.max(m.have.min(step));
        let before = self.got;
        for (i, inputs) in m.steps.list.iter().enumerate() {
            let at = m.steps.first + i as u32;
            if at <= self.got || at > step + FURTHEST_AHEAD {
                continue;
            }
            self.got = at;
            if at > step {
                self.early.insert(at, *inputs);
            } else {
                // Too late, but no press may get lost.
                for (last, input) in self.last.iter_mut().zip(inputs) {
                    let mut input = *input;
                    add_presses(&mut input, last);
                    *last = input;
                }
            }
        }
        // The guest has just jumped ahead, so how late it was before says nothing any more.
        if self.got > step && before + LEAP < step {
            self.margins.clear();
        }
    }

    /// The inputs for this step. If they are not here yet, everything stays held as it was.
    fn play(&mut self, step: u32) -> Inputs {
        if self.got > 0 {
            self.margins.push_back(self.got as i32 - step as i32);
        }
        if self.margins.len() > MARGIN_STEPS {
            self.margins.pop_front();
        }
        let mut now = self.last;
        if let Some(inputs) = self.early.remove(&step) {
            for (now, input) in now.iter_mut().zip(inputs) {
                let late = std::mem::replace(now, input);
                add_presses(now, &late);
                // Of two directions the newer one counts.
                now.tapped = input.tapped.or(late.tapped);
            }
        }
        self.last = now.map(without_presses);
        now
    }
}
