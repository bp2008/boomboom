//! Plays rounds over connections of every quality, all inside this one program.

use boomboom_net::{Pick, Guest, Host, Inputs, NOBODY, Reason, Shortcut, THE_HOST};
use boomboom_rules::{Bots, Brain, Config, Event, Level, MAX_PLAYERS, Offset, Player, PlayerInput, Pos, Rng, Skill, TILE, World};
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
    /// With when they came, which can be a while before anybody looks.
    fn arrived(&mut self, now: f64, to: SocketAddr) -> Vec<(f64, SocketAddr, Vec<u8>)> {
        let mut here: Vec<_> = self.under_way.extract_if(.., |m| m.0 <= now && m.2 == to).collect();
        here.sort_by(|a, b| a.0.total_cmp(&b.0));
        here.into_iter().map(|m| (m.0, m.1, m.3)).collect()
    }
}

fn host_address() -> SocketAddr {
    "10.0.0.1:26260".parse().unwrap()
}

type Place = (Pos, Offset);
fn place(player: &Player) -> Place {
    (player.pos, player.offset)
}

/// So many people at one computer.
fn bits(people: usize) -> u8 {
    ((1u32 << people) - 1) as u8
}

/// How far, in tiles, the furthest of these corrections moved anybody.
fn furthest(slips: &[(World, World)]) -> f64 {
    let at = |p: &Player| [p.pos.x as f64 + p.offset.x as f64 / TILE as f64, p.pos.y as f64 + p.offset.y as f64 / TILE as f64];
    let gaps = slips.iter().flat_map(|(was, is)| was.players.iter().zip(&is.players)).map(|(a, b)| {
        let (a, b) = (at(a), at(b));
        (a[0] - b[0]).hypot(a[1] - b[1])
    });
    gaps.fold(0.0, f64::max)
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
    /// See [`Party::shown`].
    shown: Vec<(f64, f64)>,
    is_gone: bool,
}

struct Party {
    now: f64,
    net: Net,
    host: Host,
    /// What becomes of the steps that the host has decided.
    world: Option<World>,
    host_every: f64,
    host_next: f64,
    host_pads: Vec<games::Pad>,
    dice: Rng,
    friends: Vec<Friend>,
    /// The real round after every step.
    sums: Vec<u64>,
    history: Vec<Inputs>,
    places: Vec<Vec<Place>>,
    /// Nobody presses anything any more.
    is_quiet: bool,
    /// What the host heard, and what really happened.
    heard: Vec<Event>,
    happened: Vec<Event>,
    /// Which moment the host showed when, in milliseconds of the round, and where it showed everybody, by step.
    shown: Vec<(f64, f64)>,
    host_seen: HashMap<i64, Vec<Place>>,
    corrected: usize,
    /// How far, in tiles, corrections moved players at the most, at the host or any guest.
    furthest: f64,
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
                guest: Guest::new(host_address(), bits(*people), None, 0.0), address, every, next: 0.0, pads, dice: Rng::new(seed + 10 + i as u64),
                pressed: 0, heard: vec![], seen: HashMap::new(), shown: vec![], is_gone: false,
            }
        });
        let friends = friends.collect();
        Party {
            now: 0.0, net, host: Host::default(), world: None, host_every: 1.0 / 60.0, host_next: 0.0,
            host_pads: (0..host_people).map(|_| games::Pad::default()).collect(), dice: Rng::new(seed + 1), friends,
            sums: vec![], history: vec![], places: vec![], is_quiet: false, heard: vec![], happened: vec![], shown: vec![], host_seen: HashMap::new(), corrected: 0, furthest: 0.0, slots: vec![], number: 0, paused: false, is_host_gone: false, brains: vec![],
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
        self.happened.clear();
        self.shown.clear();
        self.host_seen.clear();
        self.corrected = 0;
        self.furthest = 0.0;
        for f in &mut self.friends {
            (f.pressed, f.seen) = (0, HashMap::new());
            f.heard.clear();
            f.shown.clear();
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
        for (at, from, bytes) in self.net.arrived(self.now, host_address()) {
            self.host.receive(from, &bytes, at);
        }
        if self.world.is_some() {
            let mut own = Inputs::default();
            let mut bots = vec![];
            for (i, pad) in self.host_pads.iter_mut().enumerate().filter(|_| !self.paused) {
                for _ in 0..(self.host_every * 200.0) as usize {
                    let before = pad.input;
                    games::script(&mut self.dice, pad);
                    pad.input.bomb |= before.bomb;
                }
                own[i] = if self.is_quiet { PlayerInput::default() } else { pad.input };
                pad.input = PlayerInput { bomb: false, use_item: false, tapped: None, ..pad.input };
                if i < self.brains.len() {
                    bots.push(i);
                }
            }
            let brains = &mut self.brains;
            let seconds = if self.paused { 0.0 } else { self.host_every };
            self.host.play(self.now, seconds, &own, |world, inputs| {
                for i in &bots {
                    inputs[*i] = if world.players[*i].is_alive() { brains[*i].play(world, *i) } else { PlayerInput::default() };
                }
            });
            self.heard.extend(self.host.take_events());
            let slips = self.host.take_slips();
            self.corrected += slips.len();
            self.furthest = self.furthest.max(furthest(&slips));
            let world = self.world.as_mut().unwrap();
            for inputs in self.host.take_record() {
                world.step(&inputs[..self.slots.len()]);
                self.sums.push(world.checksum());
                self.history.push(inputs);
                self.places.push(world.players.iter().map(place).collect());
                self.happened.extend(&world.events);
            }
            let game = self.host.game().unwrap();
            assert_eq!(game.certain().checksum(), world.checksum());
            let shown = game.world();
            self.shown.push((self.now, shown.now as f64 + 5.0 * game.before().1));
            self.host_seen.entry(shown.now / 5).or_insert(shown.players.iter().map(place).collect());
        }
        self.host.tell(self.now, self.paused, &[3; MAX_PLAYERS], 4);
        for (to, bytes) in self.host.take_messages(self.now) {
            self.net.send(self.now, host_address(), to, bytes);
        }
    }

    fn friend_frame(&mut self, i: usize) {
        let f = &mut self.friends[i];
        for (at, from, bytes) in self.net.arrived(self.now, f.address) {
            f.guest.receive(from, &bytes, at);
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
        f.guest.play(self.now, &own);
        let events = f.guest.take_events();
        f.heard.extend(events);
        self.furthest = self.furthest.max(furthest(&f.guest.take_slips()));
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
        if let Some(game) = f.guest.game().filter(|g| g.number == self.number) {
            f.shown.push((self.now, game.world().now as f64 + 5.0 * game.before().1));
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

/// How far apart, in milliseconds of the round, the host and a guest were in what they showed at the same time: on
/// average, and most of the time at the most. The first second is for finding the right time.
fn apart(host: &[(f64, f64)], guest: &[(f64, f64)]) -> [f64; 2] {
    let start = host[0].0 + 1.0;
    let mut gaps: Vec<f64> = vec![];
    for (at, shown) in guest.iter().filter(|g| g.0 > start) {
        let after = host.partition_point(|h| h.0 < *at);
        if let (Some(a), Some(b)) = (host.get(after.wrapping_sub(1)), host.get(after)) {
            gaps.push(shown - (a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0)));
        }
    }
    let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
    gaps.iter_mut().for_each(|g| *g = g.abs());
    gaps.sort_by(f64::total_cmp);
    [mean, gaps[gaps.len() * 98 / 100]]
}

/// Everything that players have picked up, in any order.
fn picked(list: &[Event]) -> Vec<(usize, u8)> {
    let mut all: Vec<_> = list.iter().filter_map(|e| if let Event::Picked(player, kind) = e { Some((*player, *kind as u8)) } else { None }).collect();
    all.sort();
    all
}

#[test]
fn everybody_plays_the_same_round() {
    // For each line, how far apart everybody may be in time, in milliseconds, and how often their own player has to be right.
    for (seed, (line, most_apart, own_right)) in [(CABLE, 2.0, 99.5), (NEARBY, 3.0, 97.0), (FAR, 8.0, 95.0), (AWFUL, 20.0, 85.0)].into_iter().enumerate() {
        for smooth in [false, true] {
            let mut p = Party::new(seed as u64, 1, &[(line, 1), (line, 2), (NEARBY, 1)]);
            p.run(1.0);
            assert_eq!(p.host.guests(), 3);
            p.start(smooth);
            p.run(20.0);
            p.is_quiet = true;
            p.run(1.0);
            println!("{}+{} ms, {}% lost, host: corrected {} times, {} events of {}", line.delay, line.jitter, line.lost, p.corrected, p.heard.len(), p.happened.len());
            let sounds = |list: &[Event]| list.iter().filter(|e| matches!(e, Event::Sound(_))).count();
            let happened = sounds(&p.happened);
            for (i, f) in p.friends.iter().enumerate() {
                assert_eq!(f.guest.is_over(), None);
                let game = f.guest.game().expect("a round");
                let right = p.seen_right(i);
                let [mean, most] = apart(&p.shown, &f.shown);
                println!(
                    "    guest {i}: {mean:.1} ms ahead, up to {most:.1} ms apart, corrected {} times, ping {} ms, own player right {:.1}%, other {:.1}%, {} sounds of {happened}",
                    game.corrections, f.guest.ping() as f64 / 10.0, right[0], right[1], sounds(&f.heard)
                );
                assert_eq!(p.bombs_of(i), f.pressed, "no press gets lost, and none counts twice");
                if i < 2 {
                    assert!(mean.abs() <= most_apart, "{mean} ms apart");
                    assert!(right[0] >= own_right, "{right:?}");
                }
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
            // Sounds come once each, apart from a few that were expected and then did not happen. And nobody sees anything
            // picked up that was not.
            for heard in p.friends.iter().map(|f| &f.heard).chain([&p.heard]) {
                let theirs = sounds(heard);
                if theirs < happened {
                    let count = |list: &[Event], e: &Event| list.iter().filter(|x| *x == e).count();
                    println!("{:?}", p.happened.iter().filter(|e| count(heard, e) < count(&p.happened, e)).collect::<Vec<_>>());
                }
                assert!(theirs >= happened && theirs <= happened + happened / 25, "{theirs} sounds instead of {happened}");
                let (theirs, real) = (picked(heard), picked(&p.happened));
                assert!(theirs.len() <= real.len() + real.len() / 25 && real.iter().all(|r| theirs.contains(r)), "{theirs:?} {real:?}");
            }
            let each = p.net.bytes as f64 / 22.0 / 3.0 / 1000.0;
            println!("    {each:.1} KB/s for each");
            assert!(each < 40.0, "{each} KB/s for each guest");
        }
    }
}

/// Whatever is pressed counts in the very picture before which it was pressed, here and at the host. On a fast network the others
/// can only be wrong about somebody for as long as a picture takes, which is too little to be seen.
#[test]
fn own_presses_count_at_once_and_others_follow_within_a_picture() {
    for (host, guest) in [(60.0, 60.0), (60.0, 144.0), (144.0, 60.0), (144.0, 144.0), (240.0, 165.0)] {
        let mut p = Party::new(30, 1, &[(CABLE, 1)]);
        (p.host_every, p.friends[0].every) = (1.0 / host, 1.0 / guest);
        p.run(1.0);
        p.start(true);
        p.run(2.0);
        (p.corrected, p.furthest) = (0, 0.0);
        let before = p.friends[0].guest.game().unwrap().corrections;
        p.run(20.0);
        let corrections = [p.corrected as u32, p.friends[0].guest.game().unwrap().corrections - before];
        // Nobody walks faster than this many tiles per second here, and a picture more is for those that don't come evenly.
        let most = 9.0 * (1.0 / f64::min(host, guest) + 0.010);
        println!("{host} and {guest} pictures per second: {corrections:?} corrections of up to {:.3} tiles", p.furthest);
        assert!(p.furthest < most, "{} instead of {most:.3} tiles", p.furthest);
        assert_eq!(p.bombs_of(0), p.friends[0].pressed);

        // A bomb is there with the next step that anybody shows.
        let mut p = Party::new(30, 1, &[(CABLE, 1)]);
        (p.host_every, p.friends[0].every) = (1.0 / host, 1.0 / guest);
        p.is_quiet = true;
        p.run(1.0);
        p.start(true);
        p.run(1.0);
        let press = |player: usize| -> Inputs { std::array::from_fn(|i| PlayerInput { bomb: i == player, ..Default::default() }) };
        let step = p.host.game().unwrap().world().now;
        p.host.play(p.now, 0.005, &press(0), |_, _| {});
        let world = p.host.game().unwrap().world();
        assert_eq!((world.now, world.bombs.len()), (step + 5, 1));
        let friend = &mut p.friends[0].guest;
        // The other one here is not even known yet.
        let (step, bombs) = (friend.game().unwrap().world().now, friend.game().unwrap().world().bombs.len());
        friend.play(p.now + 0.02, &press(0));
        let world = friend.game().unwrap().world();
        assert!(world.now > step);
        assert_eq!(world.bombs.len(), bombs + 1);
        // And it goes on its way with that same picture.
        friend.take_messages();
        friend.tell(p.now + 0.02);
        assert_eq!(friend.take_messages().len(), 1);
    }
}

/// Presses do not wait for the time when the next message would be due.
#[test]
fn a_press_is_sent_with_the_picture_that_shows_it() {
    let mut p = Party::new(33, 1, &[(FAR, 1)]);
    p.is_quiet = true;
    p.run(1.0);
    p.start(true);
    p.run(2.0);
    let (mut at, every) = (p.now, 0.0061);
    let guest = &mut p.friends[0].guest;
    guest.play(at, &Inputs::default());
    guest.tell(at);
    guest.take_messages();
    let mut sent = |held: bool, guest: &mut Guest| {
        at += every;
        let mut own = Inputs::default();
        own[0].held[0] = held;
        guest.play(at, &own);
        guest.tell(at);
        guest.take_messages().len()
    };
    let quiet: Vec<usize> = (0..12).map(|_| sent(false, guest)).collect();
    assert!(quiet.contains(&0) && quiet.contains(&1), "{quiet:?}");
    for i in 0..12 {
        assert_eq!(sent(i % 2 == 0, guest), 1, "picture {i}");
    }
}

/// What one guest presses gets to the other guests without waiting for the host's next picture.
#[test]
fn presses_take_the_shortcut_between_guests() {
    let mut p = Party::new(34, 1, &[(CABLE, 1), (CABLE, 1)]);
    p.is_quiet = true;
    p.run(1.0);
    p.start(true);
    p.run(1.0);
    let mut shortcut = Shortcut::default();
    shortcut.renew(p.host.shortcut());
    let now = p.now;
    let mut say = |p: &mut Party, held: bool, after: f64| {
        let friend = &mut p.friends[0];
        let mut own = Inputs::default();
        own[0].held[3] = held;
        friend.guest.play(now + after, &own);
        friend.guest.tell(now + after);
        let mut passed = vec![];
        for bytes in friend.guest.take_messages() {
            assert!(shortcut.pass("10.9.9.9:1".parse().unwrap(), &bytes).is_empty(), "from somebody else");
            passed.extend(shortcut.pass(friend.address, &bytes));
            assert!(shortcut.pass(friend.address, &bytes).is_empty(), "only once");
        }
        passed
    };
    assert!(say(&mut p, false, 0.02).is_empty(), "nothing new");
    let passed = say(&mut p, true, 0.04);
    assert_eq!(passed.iter().map(|m| m.0).collect::<Vec<_>>(), [p.friends[1].address]);
    let walker = p.friends[0].guest.game().unwrap().yours(0).unwrap();
    let place_of = |p: &Party| { let w = p.friends[1].guest.game().unwrap().world(); place(&w.players[walker]) };
    let before = place_of(&p);
    p.friends[1].guest.receive(host_address(), &passed[0].1, now + 0.04);
    p.friends[1].guest.play(now + 0.06, &Inputs::default());
    assert_ne!(place_of(&p), before, "walks already, although the host has said nothing");
    assert!(say(&mut p, true, 0.06).is_empty());
    assert_eq!(say(&mut p, false, 0.08).len(), 1);
}

#[test]
fn latecomers_watch_and_play_the_next_round() {
    let mut p = Party::new(20, 1, &[(NEARBY, 1), (FAR, 2)]);
    p.friends[1].next = 61.5;
    p.friends[1].guest = Guest::new(host_address(), 0b11, None, 61.5);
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
    p.friends[1].guest = Guest::new(host_address(), 1, None, p.now);
    p.friends[1].guest.set_names(names(&["Dmytro"]));
    p.run(1.0);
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
    assert_eq!((full[0], full[3]), ((THE_HOST, 0), (THE_HOST, 3)));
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
fn a_lost_guest_can_come_back_for_a_while() {
    let mut p = Party::new(22, 1, &[(NEARBY, 1), (NEARBY, 1)]);
    p.run(1.0);
    p.start(false);
    p.run(3.0);
    let line = p.net.lines[&p.friends[0].address];
    let player = p.friends[0].guest.game().unwrap().yours(0).unwrap();
    let is_lost = |p: &Party| p.host.seats()[player].is_lost;
    assert!(!is_lost(&p));
    p.net.lines.insert(p.friends[0].address, Line { lost: 100, ..line });
    p.run(20.0);
    // The others see that somebody is missing, who stands still, and they play on.
    assert!(is_lost(&p) && p.friends[1].guest.seats()[player].is_lost && p.friends[0].guest.silence(p.now) > 19.0);
    assert_eq!((p.host.guests(), p.friends[0].guest.is_over(), p.friends[1].guest.is_over()), (2, None, None));
    assert!(p.history[p.history.len() - 100..].iter().all(|h| h[player] == PlayerInput::default()));
    // They are back, and it is still their player.
    p.net.lines.insert(p.friends[0].address, line);
    p.run(3.0);
    let game = p.friends[0].guest.game().unwrap();
    assert!(!is_lost(&p) && !game.is_catching_up() && game.yours(0) == Some(player));
    assert!(p.history[p.history.len() - 300..].iter().any(|h| h[player] != PlayerInput::default()));
    let [mean, _] = apart(&p.shown, &p.friends[0].shown[p.friends[0].shown.len() - 100..]);
    assert!(mean.abs() < 10.0, "{mean} ms apart");

    // While the host has paused, nobody runs out of time.
    p.net.lines.insert(p.friends[0].address, Line { lost: 100, ..line });
    p.paused = true;
    p.run(34.0);
    assert_eq!(p.host.guests(), 2);
    p.paused = false;
    // But at some time it is too late, and they are taken out of the round for everybody.
    p.run(31.0);
    assert_eq!((p.host.guests(), p.host.seats()[player].owner), (1, NOBODY));
    for world in [p.host.game().unwrap().world(), p.friends[1].guest.game().unwrap().world()] {
        assert!(world.players[player].is_gone && !world.players[player].is_alive());
    }
    p.net.lines.insert(p.friends[0].address, line);
    p.friends[0].guest.receive(host_address(), &[], p.now);
    p.run(1.0);
    assert!(matches!(p.friends[0].guest.is_over(), Some(Reason::TooLate | Reason::Lost)));
}

#[test]
fn who_leaves_is_gone_at_once_and_who_comes_waits() {
    let mut p = Party::new(28, 1, &[(NEARBY, 1), (FAR, 2)]);
    p.run(1.0);
    p.start(true);
    p.run(3.0);
    let players: Vec<usize> = (0..2).map(|i| p.friends[1].guest.game().unwrap().yours(i).unwrap()).collect();
    p.friends[1].guest.leave();
    for bytes in p.friends[1].guest.take_messages() {
        p.net.send(p.now, p.friends[1].address, host_address(), bytes);
    }
    p.friends[1].is_gone = true;
    p.run(0.5);
    let slots = players.iter().map(|i| p.slots[*i]).collect::<Vec<_>>();
    assert!(slots.iter().all(|s| p.host.seats()[*s].owner == NOBODY && p.friends[0].guest.seats()[*s].owner == NOBODY));
    assert!(players.iter().all(|i| p.friends[0].guest.game().unwrap().world().players[*i].is_gone));
    assert!(p.host.game().unwrap().world().players[p.friends[0].guest.game().unwrap().yours(0).unwrap()].pos.x >= 0);
    // They come again, and get a place that nobody who still plays has, but no player yet.
    let address = p.friends[1].address;
    p.friends[1].guest = Guest::new(host_address(), 0b11, None, p.now);
    (p.friends[1].is_gone, p.friends[1].next) = (false, p.now);
    p.net.under_way.retain(|m| m.1 != address && m.2 != address);
    p.run(1.0);
    let guest = &p.friends[1].guest;
    let seats: Vec<usize> = (0..MAX_PLAYERS).filter(|i| guest.seats()[*i].owner == guest.you()).collect();
    assert_eq!(seats, [4, 5], "after those of the round");
    assert!(guest.game().unwrap().yours(0).is_none());
    p.start(true);
    p.run(1.0);
    assert_eq!(p.friends[1].guest.game().unwrap().yours(1), Some(3));
}

#[test]
fn a_new_program_gets_its_players_back() {
    let mut p = Party::new(29, 1, &[(NEARBY, 2), (CABLE, 1)]);
    p.run(1.0);
    p.start(true);
    p.run(3.0);
    let yours = |p: &Party| [0, 1].map(|i| p.friends[0].guest.game().unwrap().yours(i));
    let (before, token) = (yours(&p), p.friends[0].guest.token().unwrap());
    // It has crashed, and a second later it is there again from somewhere else.
    p.friends[0].is_gone = true;
    p.run(1.0);
    (p.friends[0].is_gone, p.friends[0].next) = (false, p.now);
    let line = p.net.lines[&p.friends[0].address];
    p.friends[0].address = "10.0.0.77:4000".parse().unwrap();
    p.net.lines.insert(p.friends[0].address, line);
    p.friends[0].guest = Guest::new(host_address(), 0b11, None, p.now);
    p.friends[0].guest.come_back(vec![5, token]);
    p.run(2.0);
    assert_eq!((yours(&p), p.host.guests()), (before, 2));
    assert!(!p.friends[0].guest.game().unwrap().is_catching_up());
    let player = before[0].unwrap();
    assert!(p.history[p.history.len() - 200..].iter().any(|h| h[player] != PlayerInput::default()), "and can play again");
    assert_ne!(p.friends[0].guest.token(), Some(token), "it only works once");
}

#[test]
fn closing_the_program_keeps_the_place_for_a_while() {
    let mut p = Party::new(35, 1, &[(NEARBY, 1), (CABLE, 1)]);
    p.run(1.0);
    p.start(true);
    p.run(3.0);
    let player = p.friends[0].guest.game().unwrap().yours(0).unwrap();
    let slot = p.slots[player];
    let token = p.friends[0].guest.token().unwrap();
    let line = p.net.lines[&p.friends[0].address];
    let restart = |p: &mut Party, people: u8, port: u16| {
        let address = format!("10.0.0.78:{port}").parse().unwrap();
        p.friends[0].address = address;
        p.net.lines.insert(address, line);
        p.friends[0].guest = Guest::new(host_address(), people, None, p.now);
        p.friends[0].guest.come_back(vec![token]);
    };

    // Another copy of the game at the same computer gets a place of its own while this one is still there.
    let (guest, address) = (std::mem::replace(&mut p.friends[0].guest, Guest::new(host_address(), 1, None, p.now)), p.friends[0].address);
    let mut other = guest;
    p.friends[0].guest.come_back(vec![token]);
    p.friends[0].address = "10.0.0.79:1".parse().unwrap();
    p.net.lines.insert(p.friends[0].address, line);
    for _ in 0..30 {
        p.run(0.02);
        other.play(p.now, &Inputs::default());
        other.tell(p.now);
        other.take_messages().into_iter().for_each(|bytes| p.net.send(p.now, address, host_address(), bytes));
    }
    assert_eq!(p.host.guests(), 3);
    assert!(p.friends[0].guest.game().unwrap().yours(0).is_none() && !p.host.seats()[slot].is_lost);
    p.friends[0].guest.leave();
    p.friends[0].guest.take_messages().into_iter().for_each(|bytes| p.host.receive("10.0.0.79:1".parse().unwrap(), &bytes, p.now));

    // It is closed. Everybody knows at once, and the player stays.
    other.go_away();
    other.take_messages().into_iter().for_each(|bytes| p.host.receive(address, &bytes, p.now));
    p.friends[0].is_gone = true;
    p.run(0.2);
    assert!(p.host.seats()[slot].is_lost && p.friends[1].guest.seats()[slot].is_lost && p.host.has_room());
    assert!(!p.host.game().unwrap().world().players[player].is_gone);
    p.run(20.0);
    // Started again, by somebody who has pressed a button of something else first, and so has another number now.
    (p.friends[0].is_gone, p.friends[0].next) = (false, p.now);
    restart(&mut p, 0b100, 1);
    p.friends[0].pads = (0..3).map(|_| games::Pad::default()).collect();
    p.run(1.0);
    let game = p.friends[0].guest.game().unwrap();
    assert_eq!((game.yours(2), game.yours(0)), (Some(player), None));
    let seat = p.host.seats()[slot];
    assert_eq!((seat.owner, seat.index, seat.is_lost), (p.friends[0].guest.you(), 2, false));
    assert!(p.history[p.history.len() - 150..].iter().any(|h| h[player] != PlayerInput::default()), "and can play again");

    // Whoever leaves for good is gone at once.
    p.friends[0].guest.leave();
    p.friends[0].guest.take_messages().into_iter().for_each(|bytes| p.host.receive(p.friends[0].address, &bytes, p.now));
    p.friends[0].is_gone = true;
    p.run(0.1);
    assert!(p.host.game().unwrap().world().players[player].is_gone);
}

#[test]
fn slots_belong_to_one_person_each() {
    let mut p = Party::new(32, 2, &[(CABLE, 2), (CABLE, 1)]);
    let own: [bool; MAX_PLAYERS] = std::array::from_fn(|i| i == 0 || i == 5);
    p.run(0.5);
    p.host.arrange(&own);
    p.run(0.2);
    let owner = |p: &Party, slot: usize| p.host.seats()[slot].owner;
    let you = |p: &Party, i: usize| p.friends[i].guest.you();
    let mine = |p: &Party, i: usize, person: u8| (0..MAX_PLAYERS).find(|s| (owner(p, *s), p.host.seats()[*s].index) == (you(p, i), person));
    // A free one.
    p.friends[0].guest.ask_for_slot(1, 7);
    p.run(0.2);
    p.host.arrange(&own);
    assert_eq!(mine(&p, 0, 1), Some(7));
    // One of the host, and one of somebody else.
    let before = [mine(&p, 1, 0), mine(&p, 0, 0)];
    p.friends[0].guest.ask_for_slot(0, 5);
    p.friends[1].guest.ask_for_slot(0, 7);
    p.run(0.2);
    p.host.arrange(&own);
    assert_eq!(([mine(&p, 1, 0), mine(&p, 0, 0)], owner(&p, 5), mine(&p, 0, 1)), (before, THE_HOST, Some(7)));
    // The host can move everybody.
    p.host.swap(7, before[0].unwrap());
    p.host.arrange(&own);
    assert_eq!((mine(&p, 1, 0), mine(&p, 0, 1)), (Some(7), before[0]));
    // Whoever stays keeps their place when somebody else at the same computer leaves.
    p.friends[0].guest.set_people(0b10);
    p.run(0.2);
    p.host.arrange(&own);
    assert_eq!((mine(&p, 0, 1), mine(&p, 0, 0)), (before[0], None));
}

#[test]
fn everybody_learns_the_password() {
    let mut host = Host::default();
    let mut now = 0.0;
    let mut early = knock(&mut host, "10.0.0.2:1", None, &mut now);
    host.set_password(Some("Tiger482".into()));
    let mut late = knock(&mut host, "10.0.0.3:1", Some("tiger482"), &mut now);
    let mut talk = |host: &mut Host, guests: [&mut Guest; 2]| {
        now += 0.2;
        host.tell(now, false, &[0; MAX_PLAYERS], 0);
        let messages = host.take_messages(now);
        assert!(messages.iter().all(|(_, b)| !b.windows(6).any(|w| w.eq_ignore_ascii_case(b"tiger4") || w.eq_ignore_ascii_case(b"rabbit"))));
        for (guest, address) in guests.into_iter().zip(["10.0.0.2:1", "10.0.0.3:1"]) {
            messages.iter().filter(|m| m.0 == address.parse().unwrap()).for_each(|m| guest.receive(host_address(), &m.1, now));
        }
    };
    talk(&mut host, [&mut early, &mut late]);
    assert_eq!([early.password(), late.password()], [Some("Tiger482"); 2]);
    host.set_password(Some("rabbit7".into()));
    talk(&mut host, [&mut early, &mut late]);
    assert_eq!([early.password(), late.password()], [Some("rabbit7"); 2]);
    host.set_password(None);
    talk(&mut host, [&mut early, &mut late]);
    assert_eq!([early.password(), late.password()], [None; 2]);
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
            for (to, bytes) in p.host.take_messages(p.now) {
                p.net.send(p.now, host_address(), to, bytes);
            }
        }
        p.run(if says_so { 0.3 } else { 36.0 });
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
    assert!(game.world().now - game.certain().now <= 1000, "does not guess forever");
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

    let mut nobody_there = Guest::new(host_address(), 1, None, 0.0);
    nobody_there.tell(0.1);
    assert_eq!((nobody_there.take_messages().len(), nobody_there.is_over()), (1, None));
    nobody_there.tell(6.0);
    assert_eq!(nobody_there.is_over(), Some(Reason::NoAnswer));

    // Another version: the message says 9 bytes later which one it is.
    let mut guest = Guest::new(host_address(), 1, None, 0.0);
    guest.tell(0.1);
    let mut hello = guest.take_messages().remove(0);
    hello[13] ^= 1;
    let mut host = Host::default();
    host.receive("10.0.0.9:1".parse().unwrap(), &hello, 0.1);
    for (_, answer) in host.take_messages(0.2) {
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
    host.set_name([3, 4]);
    host.set_password(Some("tiger482".into()));
    // How long the question waited for somebody to look at it does not count.
    host.receive("10.0.0.9:1".parse().unwrap(), &boomboom_net::ask(77), 1.0);
    let (to, answer) = host.take_messages(1.0125).remove(0);
    assert_eq!(to, "10.0.0.9:1".parse().unwrap());
    let found = boomboom_net::found(&answer, 77).unwrap();
    assert!(found.same_version && found.players == 2 && !found.playing && found.is_locked && found.name == [3, 4]);
    assert!((found.kept - 0.0125).abs() < 0.0001);
    assert_eq!(boomboom_net::found(&answer, 78), None);
    // The same game gives the same answer wherever one asks, and another one does not.
    let ask = |host: &mut Host| {
        host.receive("10.0.0.8:1".parse().unwrap(), &boomboom_net::ask(5), 2.0);
        boomboom_net::found(&host.take_messages(2.0)[0].1, 5).unwrap().host
    };
    assert_eq!(ask(&mut host), found.host);
    assert_ne!(ask(&mut Host::default()), found.host);
}

/// Lets a host and a guest talk until something comes of it.
fn knock(host: &mut Host, address: &str, password: Option<&str>, now: &mut f64) -> Guest {
    let address = address.parse().unwrap();
    let mut guest = Guest::new(host_address(), 1, password.map(String::from), *now);
    for _ in 0..20 {
        *now += 0.05;
        guest.tell(*now);
        guest.take_messages().iter().for_each(|b| host.receive(address, b, *now));
        host.tell(*now, false, &[0; MAX_PLAYERS], 0);
        host.take_messages(*now).iter().filter(|m| m.0 == address).for_each(|m| guest.receive(host_address(), &m.1, *now));
        if guest.is_in() || guest.is_over().is_some() {
            break;
        }
    }
    guest
}

#[test]
fn passwords_keep_others_out() {
    let mut host = Host::default();
    host.set_name([7, 8]);
    host.set_password(Some("tiger482".into()));
    let mut now = 0.0;
    assert_eq!(knock(&mut host, "10.0.0.2:1", None, &mut now).is_over(), Some(Reason::NeedsPassword));
    assert_eq!(knock(&mut host, "10.0.0.2:1", Some("tiger481"), &mut now).is_over(), Some(Reason::WrongPassword));
    assert_eq!(host.guests(), 0);
    // Nobody has to get capital letters right.
    let guest = knock(&mut host, "10.0.0.2:1", Some(" Tiger482"), &mut now);
    assert!(guest.is_in() && guest.name() == Some([7, 8]));
    assert_eq!(host.guests(), 1);
    // A game without one takes everybody, also those who thought that it had one.
    host.set_password(None);
    assert!(knock(&mut host, "10.0.0.3:1", None, &mut now).is_in() && knock(&mut host, "10.0.0.4:1", Some("lion"), &mut now).is_in());

    // Whoever tries many gets no answers after a while, but everybody else can still get in soon.
    host.set_password(Some("tiger482".into()));
    let tried = (0..100).filter(|i| knock(&mut host, "10.0.0.5:1", Some(&format!("tiger{i}")), &mut now).is_over() == Some(Reason::WrongPassword)).count();
    assert!(tried < 100, "{tried} guesses in {now} seconds");
    now += 15.0;
    assert!(knock(&mut host, "10.0.0.6:1", Some("tiger482"), &mut now).is_in());
}

#[test]
fn a_password_never_travels() {
    let mut host = Host::default();
    host.set_password(Some("tiger482".into()));
    let address: SocketAddr = "10.0.0.2:1".parse().unwrap();
    let mut guest = Guest::new(host_address(), 1, Some("tiger482".into()), 0.0);
    let mut proofs = vec![];
    for i in 1..10 {
        let now = i as f64 * 0.3;
        guest.tell(now);
        for bytes in guest.take_messages() {
            assert!(!bytes.windows(8).any(|w| w.eq_ignore_ascii_case(b"tiger482")));
            proofs.push(bytes.clone());
            host.receive(address, &bytes, now);
        }
        host.tell(now, false, &[0; MAX_PLAYERS], 0);
        host.take_messages(now).iter().for_each(|m| guest.receive(host_address(), &m.1, now));
    }
    assert!(guest.is_in());
    // Somebody who listened cannot get in with the same words from somewhere else.
    let mut other = Host::default();
    other.set_password(Some("tiger482".into()));
    proofs.iter().for_each(|b| other.receive("10.0.0.3:1".parse().unwrap(), b, 5.0));
    other.tell(5.0, false, &[0; MAX_PLAYERS], 0);
    assert_eq!(other.guests(), 0);
}

/// What is shown is how long messages take on the way. That they wait for the next picture at both ends is not
/// the fault of the network, but counts for how far to run ahead.
#[test]
fn latency_is_that_of_the_network() {
    for (line, least, most) in [(CABLE, 0.0, 3.0), (NEARBY, 30.0, 40.0), (FAR, 120.0, 152.0)] {
        let mut host = Host::default();
        let mut guest = Guest::new(host_address(), 1, None, 0.0);
        let address: SocketAddr = "10.0.0.2:1".parse().unwrap();
        let mut net = Net { rng: Rng::new(5), under_way: vec![], lines: HashMap::from([(address, line)]), bytes: 0 };
        for ms in 0..8000 {
            let now = ms as f64 / 1000.0;
            // Messages carry the time at which they came, and are looked at 60 and 30 times per second.
            if ms % 16 == 3 {
                let mut here: Vec<_> = net.under_way.extract_if(.., |m| m.0 <= now && m.2 == host_address()).collect();
                here.sort_by(|a, b| a.0.total_cmp(&b.0));
                here.iter().for_each(|m| host.receive(m.1, &m.3, m.0));
                host.tell(now, false, &[0; MAX_PLAYERS], 0);
                host.arrange(&std::array::from_fn(|i| i == 0));
                host.take_messages(now).into_iter().for_each(|(to, b)| net.send(now, host_address(), to, b));
            }
            if ms % 33 == 7 {
                let mut here: Vec<_> = net.under_way.extract_if(.., |m| m.0 <= now && m.2 == address).collect();
                here.sort_by(|a, b| a.0.total_cmp(&b.0));
                here.iter().for_each(|m| guest.receive(m.1, &m.3, m.0));
                guest.tell(now);
                guest.take_messages().into_iter().for_each(|b| net.send(now, address, host_address(), b));
            }
        }
        let ping = guest.ping() as f64 / 10.0;
        println!("{}+{} ms: {ping} ms", line.delay, line.jitter);
        assert!((least..=most).contains(&ping), "{ping} ms for {} ms each way", line.delay);
        // Everybody hears what it is.
        let theirs = host.seats().iter().find(|s| s.owner == guest.you()).expect("a seat").ping as f64 / 10.0;
        assert!((theirs - ping).abs() < 4.0, "{theirs} {ping}");
    }
}

/// A round with brains at two computers, until this is over or for so many seconds. Every guest is compared with the
/// host after every step. Two of the six players are at each computer, and two are bots, which are always played by the
/// host.
fn play_with_brains(config: Config, seed: u64, seconds: f64, goes_on: impl Fn(&World) -> bool) -> World {
    let mut p = Party::new(40 + seed, 4, &[(NEARBY, 2)]);
    p.run(1.0);
    p.host.arrange(&std::array::from_fn(|i| i < 4));
    let config = Config { players: 6, bots: Bots::default().with(2, Skill::Hard).with(3, Skill::Medium), ..config };
    p.slots = p.host.start(config, seed, [0, 0]);
    p.number = 1;
    p.brains = (0..6).map(|i| Brain::new(seed * 7 + i)).collect();
    p.world = Some(World::new(config, seed));
    while p.now < seconds && goes_on(p.world.as_ref().unwrap()) {
        p.run(1.0);
    }
    p.run(1.0);
    for f in &p.friends {
        assert_eq!(f.guest.is_over(), None);
        assert_eq!(f.guest.game().unwrap().certain().is_over(), p.world.as_ref().unwrap().is_over());
    }
    p.world.unwrap()
}

/// Plays all of these, a few at a time. All of them at once would only wait for memory, and take many times as long.
fn for_all<T: Sync, R: Send>(rounds: &[T], play: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || std::iter::from_fn(|| rounds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))).map(&play).collect::<Vec<_>>();
    std::thread::scope(|s| {
        let workers: Vec<_> = (0..8).map(|_| s.spawn(work)).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    })
}

/// With bots, as somebody who presses buttons at random would never meet the boss.
#[test]
fn co_op_levels_stay_the_same_up_to_the_boss() {
    let rounds: Vec<(Level, u64)> = Level::ALL.into_iter().filter(|l| l.is_coop()).flat_map(|level| [8, 9, 13].map(|seed| (level, seed))).collect();
    let done = for_all(&rounds, |(level, seed)| {
        let goes_on = |w: &World| !w.is_over() && w.coop.as_ref().is_some_and(|c| c.stage < 2 || w.now < c.since + 15_000);
        let world = play_with_brains(Config { level: *level, ..Config::default() }, *seed, 420.0, goes_on);
        let stage = world.coop.unwrap().stage;
        println!("{level:?} {seed}: stage {stage}, {} s", world.now / 1000);
        (*level, stage)
    });
    for level in Level::ALL.into_iter().filter(|l| l.is_coop()) {
        assert!(done.contains(&(level, 2)), "{level:?} {done:?}");
    }
}

/// Everything special about them happens after a while.
#[test]
fn arenas_stay_the_same_until_somebody_has_won() {
    let sizes = [(21, 11), (13, 21), (13, 9)];
    let rounds: Vec<(Level, (i32, i32))> = Level::ALL.into_iter().filter(|l| l.is_arena()).flat_map(|level| sizes.map(|size| (level, size))).collect();
    let done = for_all(&rounds, |(level, (width, height))| {
        let world = play_with_brains(Config { level: *level, width: *width, height: *height, ..Config::default() }, 5 + *width as u64, 100.0, |w| !w.is_over());
        println!("{level:?} {width} by {height}: {} s, {} alive", world.now / 1000, world.players.iter().filter(|p| p.is_alive()).count());
        world.now
    });
    assert!(done.iter().filter(|now| **now > 30_000).count() > done.len() / 2, "{done:?}");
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
