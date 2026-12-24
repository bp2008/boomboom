//! Plays rounds over connections of every quality, all inside this one program.

use boomboom_net::{Pick, Guest, Host, Inputs, NOBODY, Reason, THE_HOST};
use boomboom_rules::{Bots, Brain, Config, Event, Level, MAX_PLAYERS, Offset, Player, PlayerInput, Pos, Rng, Skill, World};
use std::{collections::HashMap, net::SocketAddr};

#[path = "../../rules/tests/common/mod.rs"]
#[allow(dead_code)]
mod games;

/// What a connection does to messages.
#[derive(Clone, Copy)]
struct Line {
    /// One way, in milliseconds.
    delay: u32,
    /// On top of that, at random.
    jitter: u32,
    /// Percent.
    lost: u32,
    doubled: u32,
}

const CABLE: Line = Line { delay: 0, jitter: 1, lost: 0, doubled: 0 };
const NEARBY: Line = Line { delay: 15, jitter: 4, lost: 1, doubled: 1 };
const FAR: Line = Line { delay: 60, jitter: 15, lost: 3, doubled: 2 };
const AWFUL: Line = Line { delay: 90, jitter: 60, lost: 15, doubled: 5 };

/// Everything on its way, by when it arrives.
struct Net {
    rng: Rng,
    under_way: Vec<(f64, SocketAddr, SocketAddr, Vec<u8>)>,
    lines: HashMap<SocketAddr, Line>,
    bytes: usize,
}

impl Net {
    fn send(&mut self, now: f64, from: SocketAddr, to: SocketAddr, bytes: Vec<u8>) {
        assert!(bytes.len() <= 1200, "{} bytes", bytes.len());
        self.bytes += bytes.len();
        let line = self.lines[if from == host_address() { &to } else { &from }];
        for _ in 0..1 + (self.rng.below(100) < line.doubled) as usize {
            if self.rng.below(100) >= line.lost {
                let ms = line.delay + self.rng.below(line.jitter + 1);
                self.under_way.push((now + ms as f64 / 1000.0, from, to, bytes.clone()));
            }
        }
    }
    fn arrived(&mut self, now: f64, to: SocketAddr) -> Vec<(SocketAddr, Vec<u8>)> {
        let mut here: Vec<_> = self.under_way.extract_if(.., |m| m.0 <= now && m.2 == to).collect();
        here.sort_by(|a, b| a.0.total_cmp(&b.0));
        here.into_iter().map(|m| (m.1, m.3)).collect()
    }
}

fn host_address() -> SocketAddr {
    "10.0.0.1:26260".parse().unwrap()
}

type Place = (Pos, Offset);
fn place(player: &Player) -> Place {
    (player.pos, player.offset)
}

struct Friend {
    guest: Guest,
    address: SocketAddr,
    /// Seconds per picture, and when the next one is due.
    every: f64,
    next: f64,
    /// One for each person.
    pads: Vec<games::Pad>,
    dice: Rng,
    /// Bomb buttons pressed while playing.
    pressed: usize,
    heard: Vec<Event>,
    /// Where their own first player and somebody else were shown, by step.
    seen: HashMap<i64, [Place; 2]>,
    is_gone: bool,
}

struct Party {
    now: f64,
    net: Net,
    host: Host,
    world: Option<World>,
    host_every: f64,
    host_next: f64,
    host_due: f64,
    host_pads: Vec<games::Pad>,
    dice: Rng,
    friends: Vec<Friend>,
    /// The real round after every step.
    sums: Vec<u64>,
    history: Vec<Inputs>,
    places: Vec<Vec<Place>>,
    /// Nobody presses anything any more.
    is_quiet: bool,
    heard: Vec<Event>,
    slots: Vec<usize>,
    number: u32,
    paused: bool,
    is_host_gone: bool,
    /// Who plays instead of buttons at random, by player.
    brains: Vec<Brain>,
}

impl Party {
    fn new(seed: u64, host_people: usize, friends: &[(Line, usize)]) -> Self {
        let mut net = Net { rng: Rng::new(seed), under_way: vec![], lines: HashMap::new(), bytes: 0 };
        let friends = friends.iter().enumerate().map(|(i, (line, people))| {
            let address: SocketAddr = format!("10.0.0.{}:5000", i + 2).parse().unwrap();
            net.lines.insert(address, *line);
            let every = [1.0 / 60.0, 1.0 / 144.0, 1.0 / 30.0][i % 3];
            let pads = (0..*people).map(|_| games::Pad::default()).collect();
            Friend {
                guest: Guest::new(host_address(), *people, 0.0), address, every, next: 0.0, pads, dice: Rng::new(seed + 10 + i as u64),
                pressed: 0, heard: vec![], seen: HashMap::new(), is_gone: false,
            }
        });
        let friends = friends.collect();
        Party {
            now: 0.0, net, host: Host::default(), world: None, host_every: 1.0 / 60.0, host_next: 0.0, host_due: 0.0,
            host_pads: (0..host_people).map(|_| games::Pad::default()).collect(), dice: Rng::new(seed + 1), friends,
            sums: vec![], history: vec![], places: vec![], is_quiet: false, heard: vec![], slots: vec![], number: 0, paused: false, is_host_gone: false, brains: vec![],
        }
    }

    fn start(&mut self, smooth: bool) {
        self.host.arrange(&std::array::from_fn(|i| i < self.host_pads.len()));
        let config = Config { level: Level::Temple, players: self.host.players(), width: 21, height: 11, veteran: false, smooth, experiments: Default::default(), rates: Default::default(), bots: Default::default() };
        let seed = self.dice.next_u32() as u64;
        self.slots = self.host.start(config, seed, [2, 5]);
        self.number += 1;
        self.world = Some(World::new(config, seed));
        (self.sums, self.history, self.places) = (vec![], vec![], vec![]);
        self.heard.clear();
        for f in &mut self.friends {
            (f.pressed, f.seen) = (0, HashMap::new());
            f.heard.clear();
        }
    }

    fn run(&mut self, seconds: f64) {
        let end = self.now + seconds;
        while self.now < end {
            self.now += 0.001;
            if self.now >= self.host_next && !self.is_host_gone {
                self.host_next += self.host_every;
                self.host_frame();
            }
            for i in 0..self.friends.len() {
                if self.now >= self.friends[i].next && !self.friends[i].is_gone {
                    self.friends[i].next += self.friends[i].every;
                    self.friend_frame(i);
                }
            }
        }
    }

    fn host_frame(&mut self) {
        for (from, bytes) in self.net.arrived(self.now, host_address()) {
            self.host.receive(from, &bytes, self.now);
        }
        if let Some(world) = self.world.as_mut().filter(|_| !self.paused) {
            self.host_due += self.host_every * 200.0;
            while self.host_due >= 1.0 {
                self.host_due -= 1.0;
                let mut own = Inputs::default();
                for (i, pad) in self.host_pads.iter_mut().enumerate() {
                    games::script(&mut self.dice, pad);
                    own[i] = if self.is_quiet { PlayerInput::default() } else { pad.input };
                    if let Some(brain) = self.brains.get_mut(i) {
                        own[i] = if world.players[i].is_alive() { brain.play(world, i) } else { PlayerInput::default() };
                    }
                }
                let inputs = self.host.step(&own);
                world.step(&inputs[..self.slots.len()]);
                self.host.stepped(world);
                self.sums.push(world.checksum());
                self.history.push(inputs);
                self.places.push(world.players.iter().map(place).collect());
                self.heard.extend(&world.events);
            }
        }
        self.host.tell(self.now, self.paused, &[3; MAX_PLAYERS], 4);
        for (to, bytes) in self.host.take_messages() {
            self.net.send(self.now, host_address(), to, bytes);
        }
    }

    fn friend_frame(&mut self, i: usize) {
        let f = &mut self.friends[i];
        for (from, bytes) in self.net.arrived(self.now, f.address) {
            f.guest.receive(from, &bytes, self.now);
        }
        // Buttons change with every picture here, as they do in the game.
        let mut own = Inputs::default();
        let is_playing = f.guest.game().is_some_and(|g| !g.paused && !g.is_catching_up() && g.world().now > 0);
        if f.guest.game().is_some() && !self.is_quiet {
            for (person, pad) in f.pads.iter_mut().enumerate() {
                for _ in 0..(f.every * 200.0) as usize {
                    let before = pad.input;
                    games::script(&mut f.dice, pad);
                    pad.input.bomb |= before.bomb;
                }
                own[person] = pad.input;
                f.pressed += (pad.input.bomb && is_playing) as usize;
                let shown = pad.input;
                pad.input = PlayerInput { bomb: false, use_item: false, tapped: None, ..shown };
            }
            if let Some(game) = f.guest.game().filter(|_| is_playing && !self.brains.is_empty()) {
                for (person, own) in own.iter_mut().enumerate().take(f.pads.len()) {
                    let me = game.yours(person).expect("a player");
                    *own = if game.world().players[me].is_alive() { self.brains[me].play(game.world(), me) } else { PlayerInput::default() };
                }
            }
            if !is_playing {
                own = own.map(|p| PlayerInput { bomb: false, use_item: false, tapped: None, ..p });
            }
        }
        f.guest.play(f.every, &own);
        let events = f.guest.take_events();
        f.heard.extend(events);
        if let Some(game) = f.guest.game() {
            let step = (game.certain().now / 5) as usize;
            if step > 0 && game.number == self.number {
                assert_eq!(game.certain().checksum(), self.sums[step - 1], "guest {i} has another round at step {step}");
            }
            if let Some(own) = game.yours(0).filter(|_| game.number == self.number) {
                let world = game.world();
                let other = if own == 0 { 1 } else { 0 };
                f.seen.entry(world.now / 5).or_insert([own, other].map(|p| place(&world.players[p])));
            }
        }
        f.guest.tell(self.now);
        for bytes in f.guest.take_messages() {
            self.net.send(self.now, f.address, host_address(), bytes);
        }
    }

    /// Bombs asked for by the people of a guest, as the host got them.
    fn bombs_of(&self, friend: usize) -> usize {
        let game = self.friends[friend].guest.game().unwrap();
        let players: Vec<usize> = (0..MAX_PLAYERS).filter_map(|p| game.yours(p)).collect();
        self.history.iter().map(|h| players.iter().filter(|p| h[**p].bomb).count()).sum()
    }
}

impl Party {
    /// How often, in percent, the nth guest saw their own player and another where they really were.
    fn seen_right(&self, friend: usize) -> [f64; 2] {
        let f = &self.friends[friend];
        let own = f.guest.game().unwrap().yours(0).unwrap();
        let players = [own, if own == 0 { 1 } else { 0 }];
        // The first second is for finding the right time.
        let seen: Vec<_> = f.seen.iter().filter(|(step, _)| (200..self.places.len() as i64).contains(*step)).collect();
        std::array::from_fn(|k| {
            let right = seen.iter().filter(|(step, places)| self.places[**step as usize - 1][players[k]] == places[k]).count();
            100.0 * right as f64 / seen.len() as f64
        })
    }
}

#[test]
fn everybody_plays_the_same_round() {
    // For each line, how many steps a guest may run ahead of the host, and how often their own player
    // has to be right.
    for (seed, (line, most_ahead, own_right)) in [(CABLE, 9, 99.0), (NEARBY, 14, 97.0), (FAR, 32, 95.0), (AWFUL, 60, 80.0)].into_iter().enumerate() {
        for smooth in [false, true] {
            let mut p = Party::new(seed as u64, 1, &[(line, 1), (line, 2), (NEARBY, 1)]);
            p.run(1.0);
            assert_eq!(p.host.guests(), 3);
            p.start(smooth);
            p.run(20.0);
            p.is_quiet = true;
            p.run(1.0);
            for (i, f) in p.friends.iter().enumerate() {
                assert_eq!(f.guest.is_over(), None);
                let game = f.guest.game().expect("a round");
                let ahead = game.world().now / 5 - p.sums.len() as i64;
                let right = p.seen_right(i);
                println!(
                    "{}+{} ms, {}% lost, guest {i}: {ahead} steps ahead, corrected {} times, ping {}, own player right {:.1}%, other {:.1}%, {} events of {}",
                    line.delay, line.jitter, line.lost, game.corrections, f.guest.ping(), right[0], right[1], f.heard.len(), p.heard.len()
                );
                assert_eq!(p.bombs_of(i), f.pressed, "no press gets lost, and none counts twice");
                if i < 2 {
                    assert!((0..=most_ahead).contains(&ahead), "{ahead} steps ahead");
                    assert!(right[0] >= own_right, "{right:?}");
                }
                // Sounds come once each, apart from a few that were expected and then did not happen.
                let sounds = |list: &[Event]| list.iter().filter(|e| matches!(e, Event::Sound(_))).count();
                let (theirs, ours) = (sounds(&f.heard), sounds(&p.heard));
                assert!(theirs >= ours && theirs <= ours + ours / 12, "{theirs} sounds instead of {ours}");
                // Every fuse that they hear burning goes out some time, or still burns.
                let mut burning: Vec<u32> = vec![];
                for event in &f.heard {
                    match event {
                        Event::FuseLit(bomb) => burning.push(*bomb),
                        Event::FuseOut(bomb) => burning.retain(|b| b != bomb),
                        _ => {}
                    }
                }
                assert!(burning.iter().all(|b| game.world().bombs.iter().any(|bomb| bomb.id == *b)), "{burning:?} still hiss");
            }
            let each = p.net.bytes as f64 / 22.0 / 3.0 / 1000.0;
            assert!(each < 25.0, "{each} KB/s for each guest");
        }
    }
}

#[test]
fn latecomers_watch_and_play_the_next_round() {
    let mut p = Party::new(20, 1, &[(NEARBY, 1), (FAR, 2)]);
    p.friends[1].next = 61.5;
    p.friends[1].guest = Guest::new(host_address(), 2, 61.5);
    p.run(1.0);
    p.start(true);
    p.run(60.0);
    assert_eq!((p.host.guests(), p.host.players()), (1, 2));
    p.run(6.0);
    let game = p.friends[1].guest.game().expect("sees the round");
    assert!(!game.is_catching_up() && game.certain().now > 60_000 && game.yours(0).is_none());
    let (theirs, ours) = (p.friends[1].heard.len(), p.heard.len());
    assert!(theirs < ours / 8, "the past is not to be heard: {theirs} of {ours}");
    p.start(true);
    p.run(2.0);
    assert_eq!(p.slots, [0, 1, 2, 3]);
    let game = p.friends[1].guest.game().unwrap();
    assert_eq!((game.number, game.slots.len(), game.yours(0), game.yours(1), game.yours(2)), (2, 4, Some(2), Some(3), None));
    assert_eq!(p.friends[1].guest.wins(), (&[3; MAX_PLAYERS], 4));
}

fn names_at(p: &Party) -> [boomboom_net::Names; 2] {
    [0, 1].map(|i| *p.friends[i].guest.names())
}

#[test]
fn everybody_knows_all_names() {
    use boomboom_net::{Names, PlayerName};
    let names = |list: &[&str]| -> Names { std::array::from_fn(|i| PlayerName::new(list.get(i).copied().unwrap_or(""))) };
    let mut p = Party::new(23, 2, &[(NEARBY, 2), (FAR, 1)]);
    p.friends[1].next = 0.5;
    p.host.set_names(names(&["Brian", ""]));
    p.friends[0].guest.set_names(names(&["brian", "Zoë"]));
    p.friends[1].guest.set_names(names(&["Дмитро"]));
    p.run(1.5);
    let all = names(&["Brian", "", "brian 2", "Zoë", "Дмитро"]);
    p.host.arrange(&std::array::from_fn(|i| i < 2));
    p.run(1.0);
    assert_eq!(names_at(&p), [all, all]);
    // Just before a round, so that the news of it comes during the round.
    p.friends[1].guest.set_names(names(&["Dmytro"]));
    p.run(0.3);
    p.start(true);
    p.run(1.0);
    let all = names(&["Brian", "", "brian 2", "Zoë", "Dmytro"]);
    assert_eq!((*p.host.names(), names_at(&p)), (all, [all, all]));
    // Who comes later sees them as well.
    p.friends[1].guest = Guest::new(host_address(), 1, p.now);
    p.run(8.5);
    assert_eq!(names_at(&p), [all, all]);
}

#[test]
fn seats_stay_and_get_free() {
    // In this order.
    let line = |delay| Line { delay, ..CABLE };
    let mut p = Party::new(21, 2, &[(line(0), 2), (line(40), 3), (line(80), 3)]);
    p.run(0.5);
    let owners = |p: &Party| p.host.seats().map(|s| (s.owner, s.index));
    let mut own = [false; MAX_PLAYERS];
    (own[0], own[3]) = (true, true);
    p.host.arrange(&own);
    let full = owners(&p);
    // The last guest has no room for one of theirs.
    assert_eq!((full[0], full[3]), ((THE_HOST, 0), (THE_HOST, 1)));
    assert_eq!(p.host.players(), 8);
    assert_eq!([2, 3, 4].map(|id| full.iter().filter(|s| s.0 == id).count()), [2, 3, 1]);
    // One leaves, and the others stay where they were.
    p.friends[1].guest.leave();
    let bytes = p.friends[1].guest.take_messages();
    p.friends[1].is_gone = true;
    let address = p.friends[1].address;
    bytes.iter().for_each(|b| p.host.receive(address, b, 0.5));
    p.host.arrange(&own);
    let now = owners(&p);
    assert_eq!(p.host.players(), 7);
    assert!((0..8).all(|i| full[i].0 == 3 || now[i] == full[i]), "{full:?} {now:?}");
    p.host.arrange(&[false; MAX_PLAYERS]);
    assert_eq!((p.host.players(), owners(&p)[0].0), (5, NOBODY));
}

#[test]
fn a_lost_guest_stands_still_and_the_others_go_on() {
    let mut p = Party::new(22, 1, &[(NEARBY, 1), (NEARBY, 1)]);
    p.run(1.0);
    p.start(false);
    p.run(3.0);
    p.friends[0].is_gone = true;
    p.run(9.0);
    assert_eq!((p.host.guests(), p.friends[1].guest.is_over()), (1, None));
    let player = p.friends[0].guest.game().unwrap().yours(0).unwrap();
    assert!(p.history[p.history.len() - 100..].iter().all(|h| h[player] == PlayerInput::default()));
    // Their computer notices as well once it is back.
    p.friends[0].is_gone = false;
    p.net.under_way.clear();
    p.friends[0].next = p.now;
    p.run(1.0);
    assert_eq!(p.friends[0].guest.is_over(), Some(Reason::Lost));
}

#[test]
fn everybody_notices_when_the_host_is_gone() {
    for says_so in [true, false] {
        let mut p = Party::new(23, 1, &[(NEARBY, 2)]);
        p.run(1.0);
        p.start(true);
        p.run(2.0);
        p.is_host_gone = true;
        if says_so {
            p.host.leave();
            for (to, bytes) in p.host.take_messages() {
                p.net.send(p.now, host_address(), to, bytes);
            }
        }
        p.run(if says_so { 0.3 } else { 9.0 });
        let reason = if says_so { Reason::HostLeft } else { Reason::Lost };
        assert!(p.friends.iter().all(|f| f.guest.is_over() == Some(reason)));
    }
}

#[test]
fn a_silence_is_made_up_for() {
    let mut p = Party::new(24, 1, &[(NEARBY, 1), (NEARBY, 1)]);
    p.run(1.0);
    p.start(true);
    p.run(3.0);
    // Two seconds without any message, in both directions.
    let line = p.net.lines[&p.friends[0].address];
    p.net.lines.insert(p.friends[0].address, Line { lost: 100, ..line });
    p.run(2.0);
    let game = p.friends[0].guest.game().unwrap();
    assert!(game.world().now - game.certain().now <= 600, "does not guess forever");
    p.net.lines.insert(p.friends[0].address, line);
    p.run(1.5);
    let ahead = p.friends[0].guest.game().unwrap().world().now / 5 - p.sums.len() as i64;
    assert!((3..25).contains(&ahead), "{ahead}");
}

#[test]
fn the_host_can_pause() {
    let mut p = Party::new(25, 1, &[(FAR, 1), (CABLE, 1)]);
    p.run(1.0);
    p.start(true);
    p.run(2.0);
    p.paused = true;
    p.run(1.0);
    let now = |p: &Party| [0, 1].map(|i| p.friends[i].guest.game().unwrap().world().now);
    let before = now(&p);
    assert!(p.friends.iter().all(|f| f.guest.game().unwrap().paused));
    p.run(12.0);
    assert_eq!(now(&p), before, "and nobody counts as gone meanwhile");
    p.paused = false;
    p.run(3.0);
    assert!(p.friends.iter().all(|f| f.guest.is_over().is_none() && !f.guest.game().unwrap().paused));
    assert!(p.seen_right(0)[0] > 90.0, "{:?}", p.seen_right(0));
}

#[test]
fn guests_can_ask_for_the_next_round() {
    let mut p = Party::new(26, 1, &[(NEARBY, 1)]);
    p.run(1.0);
    p.start(true);
    p.run(1.0);
    assert_eq!(p.host.wanted_next(), None);
    p.friends[0].guest.ask_for_next(5);
    p.run(0.5);
    assert_eq!(p.host.wanted_next(), Some(5));
    p.start(true);
    p.run(0.5);
    assert_eq!(p.host.wanted_next(), None, "only once");
    // One of them chooses, and the others see it.
    let pick = |slot| Some(Pick { slot, choice: 2, hold: 9 });
    p.friends[0].guest.set_pick(pick(1));
    p.run(0.5);
    assert_eq!(p.host.picks().collect::<Vec<_>>(), [pick(1).unwrap()]);
    p.host.set_pick(pick(1));
    p.run(0.5);
    assert_eq!(p.friends[0].guest.pick(), pick(1));
    p.friends[0].guest.ask_for_next(6);
    p.run(0.5);
    assert_eq!(p.host.wanted_next(), Some(6));
    // While somebody at the host chooses, guests do not count. And nobody can choose for others.
    p.host.set_pick(pick(0));
    assert_eq!(p.host.wanted_next(), None);
    p.friends[0].guest.set_pick(pick(0));
    p.run(0.5);
    assert_eq!(p.host.picks().count(), 0);
    // Back to the lobby.
    p.host.end();
    p.world = None;
    p.run(0.5);
    assert!(p.friends[0].guest.game().is_none() && p.friends[0].guest.is_in());
}

#[test]
fn not_everybody_gets_in() {
    let mut p = Party::new(27, 1, &[(CABLE, 1); 8]);
    p.run(0.5);
    assert_eq!(p.host.guests(), 7);
    assert_eq!(p.friends.iter().filter(|f| f.guest.is_over() == Some(Reason::Full)).count(), 1);

    let mut nobody_there = Guest::new(host_address(), 1, 0.0);
    nobody_there.tell(0.1);
    assert_eq!((nobody_there.take_messages().len(), nobody_there.is_over()), (1, None));
    nobody_there.tell(6.0);
    assert_eq!(nobody_there.is_over(), Some(Reason::NoAnswer));

    // Another version: the message says 9 bytes later which one it is.
    let mut guest = Guest::new(host_address(), 1, 0.0);
    guest.tell(0.1);
    let mut hello = guest.take_messages().remove(0);
    hello[13] ^= 1;
    let mut host = Host::default();
    host.receive("10.0.0.9:1".parse().unwrap(), &hello, 0.1);
    for (_, answer) in host.take_messages() {
        guest.receive("10.0.0.66:26260".parse().unwrap(), &answer, 0.2);
        assert_eq!(guest.is_over(), None, "that was not the host");
        guest.receive(host_address(), &answer, 0.2);
    }
    assert_eq!((guest.is_over(), host.guests()), (Some(Reason::Version), 0));
}

#[test]
fn games_can_be_found() {
    let mut host = Host::default();
    host.arrange(&std::array::from_fn(|i| i < 2));
    host.receive("10.0.0.9:1".parse().unwrap(), &boomboom_net::ask(77), 0.0);
    let (to, answer) = host.take_messages().remove(0);
    assert_eq!(to, "10.0.0.9:1".parse().unwrap());
    let found = boomboom_net::found(&answer, 77).unwrap();
    assert!(found.same_version && found.players == 2 && !found.playing);
    assert_eq!(boomboom_net::found(&answer, 78), None);
}

/// With bots, as somebody who presses buttons at random would never meet the boss.
#[test]
fn co_op_levels_stay_the_same_up_to_the_boss() {
    let play = |level: Level, seed: u64| {
        let mut p = Party::new(40 + seed, 4, &[(NEARBY, 2)]);
        p.run(1.0);
        p.host.arrange(&std::array::from_fn(|i| i < 4));
        // Two people at each computer, and two bots, which are always played by the host.
        let bots = Bots::default().with(2, Skill::Hard).with(3, Skill::Medium);
        let config = Config { level, players: 6, bots, ..Config::default() };
        p.slots = p.host.start(config, seed, [0, 0]);
        p.number = 1;
        p.brains = (0..6).map(|i| Brain::new(seed * 7 + i)).collect();
        p.world = Some(World::new(config, seed));
        // Every guest is compared with the host after every step.
        let goes_on = |w: &World| !w.is_over() && w.coop.as_ref().is_some_and(|c| c.stage < 2 || w.now < c.since + 15_000);
        while p.now < 420.0 && goes_on(p.world.as_ref().unwrap()) {
            p.run(1.0);
        }
        p.run(1.0);
        for f in &p.friends {
            assert_eq!(f.guest.is_over(), None);
            assert_eq!(f.guest.game().unwrap().certain().is_over(), p.world.as_ref().unwrap().is_over());
        }
        let world = p.world.unwrap();
        println!("{level:?} {seed}: stage {}, {} s", world.coop.as_ref().unwrap().stage, world.now / 1000);
        world.coop.unwrap().stage
    };
    std::thread::scope(|s| {
        let rounds = Level::ALL.into_iter().filter(|l| l.is_coop()).map(|level| (level, [8, 9, 13].map(|seed| s.spawn(move || play(level, seed)))));
        for (level, rounds) in rounds.collect::<Vec<_>>() {
            let stages = rounds.map(|r| r.join().unwrap());
            assert!(stages.contains(&2), "{level:?} {stages:?}");
        }
    });
}

/// Boards of every size, and what a step of the biggest costs.
#[test]
fn big_boards_are_no_problem() {
    let mut p = Party::new(28, 1, &[(FAR, 7)]);
    p.run(1.0);
    p.host.arrange(&std::array::from_fn(|i| i < 1));
    let config = Config { level: Level::Snow, players: 8, width: 99, height: 99, veteran: true, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() };
    p.slots = p.host.start(config, 9, [0, 0]);
    p.number = 1;
    p.world = Some(World::new(config, 9));
    let start = std::time::Instant::now();
    p.run(4.0);
    println!("4 s on the biggest board took {:?}, with {} corrections", start.elapsed(), p.friends[0].guest.game().unwrap().corrections);
    assert_eq!(p.friends[0].guest.is_over(), None);
}
