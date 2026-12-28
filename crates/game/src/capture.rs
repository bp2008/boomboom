//! For tests, and only built with the "capture" feature. Never saves scores.
//!
//! `boomboom --capture SCENES FOLDER` draws the scenes in crates/game/tests/scenes.txt to files.
//! `boomboom --demo SECONDS PLAYERS WIDTH HEIGHT` plays by itself on every level and reports how smoothly it ran.
//! `boomboom --resize` changes the size of its window and saves a picture of the last one.
//! `boomboom --swap SECONDS window|fullscreen_window|fullscreen` swaps the look again and again, in menus and rounds.
//! `boomboom --film SCRIPT FOLDER` acts out a round, always the same way, and saves pictures of it. See [`Film`].
//! `boomboom --online host|join SECONDS PLAYERS FOLDER` plays with others started like that on this computer,
//! over a connection as bad as BOOMBOOM_LAG says: milliseconds, further ones at random, percent lost.
//! BOOMBOOM_SERVER is the relay server that this goes through, if any.
//!
//! BOOMBOOM_CLASSIC uses the classic look for the demo, BOOMBOOM_LOW the simpler 3D one, BOOMBOOM_HDR allows HDR.
//! BOOMBOOM_LEVEL=7 stays on the level with that number for the whole demo, and BOOMBOOM_STAGE=2 goes to that stage.
//! BOOMBOOM_LOOKS="midnight storm" is the time of day and the weather of the demo, or "random random".
//! BOOMBOOM_SMOOTH plays with smooth movement, and saves a picture of it.
//! BOOMBOOM_IDEAS turns all experiments on for the demo.
//! BOOMBOOM_RATES="Bomb:0 Egg:900" changes how often items turn up, for rounds that are started from the menus.
//! BOOMBOOM_WINDOW="x,y,width,height" says where the window goes. It never takes the focus.

use crate::{
    conditions::{Conditions, Hour, Weather},
    input::{Input, Press, Reach},
    lounge::Id,
    menu::{Lights, Menu, Screen},
    online::{Latency, Online, Party},
    round::{Dice, Round},
    players::{Hand, Source},
    settings::{Display, Quality, Settings},
    sound::Sounds,
};
use bevy::{
    input::gamepad::{GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent},
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Captured, Screenshot, ScreenshotCaptured, save_to_disk},
    },
    time::TimeUpdateStrategy,
    window::{PresentMode, WindowMode, WindowResolution},
};
use boomboom_rules::{Brain, Config, Dir, Event, Experiment, Experiments, Floor, Item, ItemKind, Level, Loot, MAX_PLAYERS, NpcKind, PlayerInput, Pos, Rates, Rng, World as Rules};
use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};

#[allow(dead_code)]
#[path = "../../rules/tests/common/mod.rs"]
mod games;

#[derive(Resource)]
struct Capture {
    scenes: Vec<String>,
    folder: String,
    next: usize,
    frames: u32,
}

pub fn place_window(window: &mut Window) {
    window.mode = WindowMode::Windowed;
    window.focused = false;
    let place = std::env::var("BOOMBOOM_WINDOW").unwrap_or_default();
    let numbers: Vec<i32> = place.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    if let [x, y, width, height] = numbers[..] {
        window.decorations = false;
        window.position = WindowPosition::At(IVec2::new(x, y));
        window.resolution = WindowResolution::new(width as u32, height as u32).with_scale_factor_override(1.0);
    }
}

pub fn set_up(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    if let [_, flag, seconds, players, width, height] = &args[..]
        && flag == "--demo"
    {
        let number = |n: &String| n.parse::<usize>().expect("a number");
        let (seconds, players) = (number(seconds) as f32, number(players));
        let (width, height) = (number(width) as i32, number(height) as i32);
        app.insert_resource(Settings { display: Display::Window, width, height, ..looks() });
        // Sounds are really played, only silently.
        app.world_mut().resource_mut::<Sounds>().volume = 0.0;
        app.insert_resource(Demo { seconds, was_heard: vec![], disconnected: false, between: [0; MAX_PLAYERS + 1], photographed: false, players, frames: vec![], slowest: vec![], sounds: 0, playing: 0, rounds: 0, entities: vec![], bots: default() })
            .insert_resource(Dice(Rng::new(1)))
            // Windows without the focus would otherwise be held back to 60 frames per second.
            .insert_resource(bevy::winit::WinitSettings::continuous())
            .add_systems(Startup, |mut window: Single<&mut Window>| window.present_mode = PresentMode::AutoNoVsync)
            .add_systems(Update, demo.after(crate::input::read).before(crate::menu::control));
        return;
    }
    if let [_, flag, role, seconds, players, folder] = &args[..]
        && flag == "--online"
    {
        std::fs::create_dir_all(folder).expect("the folder can be made");
        let server = std::env::var("BOOMBOOM_SERVER").unwrap_or_default();
        app.insert_resource(Settings { display: Display::Window, address: "127.0.0.1".into(), width: 13, height: 9, level: std::env::var("BOOMBOOM_LEVEL").ok().and_then(|l| l.parse().ok()), veteran: role == "veteran", is_online_tab: !server.is_empty(), relays: Vec::from_iter(Some(server.clone()).filter(|s| !s.is_empty())), server, ..looks() });
        app.world_mut().resource_mut::<Sounds>().volume = 0.0;
        app.insert_resource(Together {
            // "veteran" is a host whose rounds are short.
            is_host: role != "join",
            seconds: seconds.parse().expect("seconds"),
            players: players.parse().expect("a number"),
            folder: folder.clone(),
            ..default()
        })
        .add_systems(Update, together.after(crate::online::listen).before(crate::menu::control))
        .add_systems(Update, watch.after(crate::round::play));
        return;
    }
    if let [_, flag, seconds, display] = &args[..]
        && flag == "--swap"
    {
        let seconds: f32 = seconds.parse().expect("seconds");
        let display = match display.as_str() {
            "fullscreen" => Display::Fullscreen,
            "fullscreen_window" => Display::FullscreenWindow,
            _ => Display::Window,
        };
        app.world_mut().resource_mut::<Sounds>().volume = 0.0;
        app.insert_resource(Settings { display: Display::Window, ..looks() })
            .insert_resource(Dice(Rng::new(1)))
            .insert_resource(bevy::winit::WinitSettings::continuous())
            .add_systems(
                Update,
                (move |mut settings: ResMut<Settings>, mut menu: ResMut<Menu>, mut round: ResMut<Round>, mut dice: ResMut<Dice>, time: Res<Time<Real>>, mut next: Local<f32>, mut count: Local<u32>, mut exit: MessageWriter<AppExit>| {
                    let now = time.elapsed_secs();
                    if now < 4.0 || now < *next {
                        settings.display = if now > 2.0 { display } else { Display::Window };
                        return;
                    }
                    // Sometimes at once, sometimes after everything has settled.
                    *next = now + [0.0, 0.02, 0.1, 0.4, 1.2][dice.0.below(5) as usize];
                    *count += 1;
                    match dice.0.below(6) {
                        0 => {
                            let sources = std::array::from_fn(|i| (i < 3).then_some(Source::Pad(i)));
                            settings.level = None;
                            round.start(&settings, &sources, default(), &mut dice);
                            menu.open(Screen::Playing);
                        }
                        1 => {
                            round.rules = None;
                            menu.open(Screen::Graphics);
                        }
                        2 if round.rules.is_some() => {
                            let next = if menu.is_playing() { Screen::Pause } else { Screen::Playing };
                            menu.open(next);
                        }
                        _ => settings.scene = !settings.scene,
                    }
                    println!("{now:.2}: {:?}, 3D {}, level {:?}", menu.screen, settings.scene, round.rules.as_ref().map(|r| r.level));
                    if now > seconds {
                        println!("{} changes", *count);
                        exit.write(AppExit::Success);
                    }
                })
                .after(crate::input::read)
                .before(crate::menu::control),
            );
        return;
    }
    if args.get(1).is_some_and(|a| a == "--resize") {
        app.insert_resource(Settings { display: Display::Window, ..default() }).add_systems(Update, resize);
        return;
    }
    let [_, flag, scenes, folder] = &args[..] else { return };
    if flag == "--film" {
        std::fs::create_dir_all(folder).expect("the folder can be made");
        let lines = std::fs::read_to_string(scenes).expect("the script can be read").lines().map(String::from).collect();
        app.world_mut().resource_mut::<Sounds>().volume = 0.0;
        app.insert_resource(Settings { display: Display::Window, ..looks() })
            .insert_resource(Film { lines, folder: folder.clone(), ..default() })
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_micros(16_667)))
            .add_systems(Update, film.after(crate::input::read).before(crate::menu::control))
            .add_systems(PreUpdate, act_out.before(bevy::input::InputSystems));
        return;
    }
    if flag != "--capture" {
        return;
    }
    std::fs::create_dir_all(folder).expect("the folder can be made");
    let scenes = std::fs::read_to_string(scenes).expect("the scenes can be read").lines().map(String::from).collect();
    // The original shows neither what players hold nor what they pick up.
    app.insert_resource(Settings { display: Display::Window, scene: false, show_items: false, show_pickups: false, ..default() })
        .init_resource::<Posed>()
        .insert_resource(Capture { scenes, folder: folder.clone(), next: 0, frames: 0 })
        // Time stands still, so nothing moves or changes colour.
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .add_systems(Update, (|mut input: ResMut<Input>| input.seats = std::array::from_fn(|i| (i < 2).then_some(Source::Pad(i))), pose).chain()
            .after(crate::round::play)
            .after(crate::menu::control)
            .before(crate::menu::draw))
        .add_systems(Update, (|mut lights: ResMut<Lights>| lights.hide()).after(crate::menu::move_lights).before(crate::classic::draw))
        .add_systems(PostUpdate, run);
}

fn run(
    mut commands: Commands,
    mut capture: ResMut<Capture>,
    mut menu: ResMut<Menu>,
    mut round: ResMut<Round>,
    mut posed: ResMut<Posed>,
    busy: Query<(), (With<Screenshot>, Without<Captured>)>,
    mut exit: MessageWriter<AppExit>,
) {
    if !busy.is_empty() {
        return;
    }
    capture.frames += 1;
    // The first pictures wait for the graphics card's programs to be compiled.
    let settle = if capture.next == 0 { 120 } else { 4 };
    let mut show = |scene: &str, menu: &mut Menu, round: &mut Round| {
        let words: Vec<&str> = scene.split(' ').collect();
        let number = |i: usize| words[i].parse::<usize>().expect("a number");
        *menu = Menu::default();
        *round = Round::default();
        posed.0 = (words[1] == "lounge").then(|| words[2..].iter().map(|w| w.to_string()).collect());
        if words[1] == "lounge" {
            menu.screen = screen(words[2]);
            if matches!(menu.screen, Screen::Playing | Screen::Pause) {
                let rules = boomboom_rules::World::new(boomboom_rules::Config { players: 4, ..default() }, 7);
                (round.rules, round.slots) = (Some(rules), (0..4).collect());
            }
        } else if words[1] == "round" {
            menu.screen = Screen::Playing;
            let at = number(3);
            games::play(games::GAMES.lines().nth(number(2)).expect("a game"), |step, _, world| {
                if step == at {
                    round.rules = Some(world.clone());
                    round.slots = (0..world.people()).collect();
                }
            });
        } else if words[1] == "play" {
            // Any round, in the format of java_games.txt.
            menu.screen = Screen::Playing;
            games::play(&words[2..].join(" "), |_, _, world| round.rules = Some(world.clone()));
            round.slots = (0..round.rules.as_ref().map_or(0, |r| r.people())).collect();
        } else {
            menu.screen = screen(words[2]);
            (menu.selected, menu.page) = (number(3), number(4));
        }
    };
    if capture.frames == 1 {
        let scene = capture.scenes[capture.next].clone();
        show(&scene, &mut menu, &mut round);
    } else if capture.frames == settle {
        let name = capture.scenes[capture.next].split(' ').next().unwrap_or_default();
        let file = format!("{}/{name}.png", capture.folder);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
    } else if capture.frames > settle + 2 {
        capture.frames = 0;
        capture.next += 1;
        if capture.next == capture.scenes.len() {
            exit.write(AppExit::Success);
            capture.next = 0;
        }
    }
}

/// One of the screens for playing with others: which one, "local" or "online", "host" or "guest", and what else
/// is to be seen, see [`crate::lounge::Lounge::pose`].
#[derive(Resource, Default)]
struct Posed(Option<Vec<String>>);

/// Nobody else is there, so what they would say is made up, anew for every picture.
fn pose(posed: Res<Posed>, mut menu: ResMut<Menu>, mut settings: ResMut<Settings>, mut input: ResMut<Input>, mut round: ResMut<Round>) {
    use crate::{adapters::{Adapter, Address}, lan::{Game, Way}, relays::Health};
    use boomboom_net::{Device, Found, Seat, THE_HOST, relay::{Listed, Status}};
    let Some(words) = &posed.0 else { return };
    let (is_online, is_host, what) = (words[1] == "online", words[2] == "host", words[3].as_str());
    let adapter = |i: usize, name: &str, ips: &[&str]| Adapter {
        key: format!("key{i}"),
        name: name.into(),
        has_gateway: i == 0,
        addresses: ips.iter().map(|ip| Address { ip: ip.parse().expect("an address"), prefix: 24, scope: 12 }).collect(),
    };
    let adapters = vec![
        adapter(0, "Ethernet", &["192.168.1.20", "2003:cf12:8f3a:5500:1c2e:77ff:fe10:aabb", "fe80::1c2e:77ff:fe10:aabb"]),
        adapter(1, "Wi-Fi", &["192.168.1.21", "fe80::8c11:5aff:fe20:17"]),
        adapter(2, "VPN", &["100.64.8.3", "fd7a:115c:a1e0::3"]),
        adapter(3, "ZeroTier One [12ab34cd56ef7890]", &["10.147.17.5", "fe80::d0a1:4ff:fe3b:9a10"]),
    ];
    let way = |i: usize, to: &str, ping: f64| Way { own: adapters[i].addresses[0].ip, to: to.parse().expect("an address"), adapter: adapters[i].name.clone(), has_gateway: i == 0, ping: Some(ping) };
    let found = |i: u8, players, playing, is_locked| Found { host: i as u64, name: [i * 7, i * 5], same_version: i != 4, players, has_room: players < 8, playing, is_locked, kept: 0.0 };
    let game = |found: Found, routes: Vec<Way>| Game { host: found.host, found, routes, chosen: 0, is_chosen_by_hand: false };
    let listed = |i: u8, players, is_playing, is_locked, ping| Listed { id: i as u32, name: [i * 11, i * 3], status: Status { players, has_room: players < 8, is_playing, is_locked, ping } };
    let is_empty = what == "none";
    menu.party = Party {
        is_host,
        is_guest: !is_host,
        is_in: true,
        is_relayed: is_online,
        name: "Fearless Badgers".into(),
        address: "192.168.1.35".into(),
        you: if is_host { THE_HOST } else { 2 },
        seats: std::array::from_fn(|i| [THE_HOST, 2, 3, 3].get(i).map_or(Seat::default(), |owner| Seat { owner: *owner, index: (i == 3) as u8, device: Device::Gamepad, ping: [0, 4, 873, 1621][i], is_lost: false })),
        password: (what != "open").then(|| "tiger482".into()),
        latencies: std::array::from_fn(|i| [Latency::Host, Latency::Known(4), Latency::Known(873), Latency::Known(1621)].get(i).copied().unwrap_or_default()),
        games: if is_empty { vec![] } else {
            vec![
                game(found(1, 3, false, false), vec![way(0, "192.168.1.35:26260", 0.0004), way(1, "192.168.1.35:26260", 0.0031), way(2, "100.64.8.9:26260", 0.0124)]),
                game(found(2, 2, true, true), vec![way(0, "192.168.1.40:26260", 0.0011)]),
                game(found(3, 8, true, false), vec![way(0, "[fe80::44:1%12]:26261", 0.0023)]),
                game(found(4, 1, false, false), vec![way(3, "10.147.17.9:26260", 0.0481)]),
            ]
        },
        listed: if is_empty { vec![] } else { (1..=13).map(|i| listed(i, 1 + i * 3 % 8, i % 3 == 0, i % 4 == 2, 150 + i as u16 * 131)).collect() },
        server_note: if is_empty { "Nobody hosts a game at the moment.".into() } else if is_host { String::new() } else { "13 games   2 more need another version, such as 1.4.0.".into() },
        relay: Health { ping: Some(0.0236), trouble: None },
        relays: vec![Health { ping: Some(0.0236), trouble: None }, Health { ping: Some(0.0814), trouble: None }, Health { ping: None, trouble: Some("No answer") }],
        adapters,
        ..default()
    };
    (settings.is_online_tab, settings.is_locked, settings.password) = (is_online, what != "open", "tiger482".into());
    settings.adapters_off = vec!["key2".into()];
    settings.relays = vec!["play.example.com".into(), "192.168.1.90:26275".into()];
    let screen = menu.screen;
    if screen == Screen::Players {
        let menu = &mut *menu;
        return menu.roster.pose(what, &mut input, &mut menu.party);
    }
    if let Some(rules) = &mut round.rules {
        // One plays, one is lost, one has left, and somebody else waits.
        rules.players[3].is_gone = true;
        (round.paused, menu.is_halted) = (what == "halted", what == "halted");
        menu.party.latencies[2] = Latency::Lost;
        menu.party.waiting = vec![(5, "Anna".into())];
        return;
    }
    menu.lounge = default();
    menu.lounge.open(screen, Screen::Main);
    menu.lounge.pose(what);
}

#[derive(Resource)]
struct Demo {
    seconds: f32,
    players: usize,
    /// Milliseconds each frame took.
    frames: Vec<f32>,
    /// The slowest ones, with the second they were at.
    slowest: Vec<(f32, f32)>,
    sounds: usize,
    /// The most sounds the sound card was given at once.
    playing: usize,
    /// How far the music got before each time it started again.
    was_heard: Vec<Duration>,
    disconnected: bool,
    /// Frames with this many players between two tiles.
    between: [usize; MAX_PLAYERS + 1],
    photographed: bool,
    rounds: usize,
    /// How many entities there are, every five seconds. They must not become more and more.
    entities: Vec<usize>,
    bots: [games::Pad; MAX_PLAYERS],
}

fn demo(
    mut demo: ResMut<Demo>,
    mut input: ResMut<Input>,
    mut round: ResMut<Round>,
    mut menu: ResMut<Menu>,
    mut settings: ResMut<Settings>,
    mut dice: ResMut<Dice>,
    time: Res<Time<Real>>,
    sounds: Res<Sounds>,
    all: Query<Entity>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    // Loading does not count.
    if time.elapsed_secs() > 2.0 {
        let took = time.delta_secs() * 1000.0;
        demo.frames.push(took);
        demo.slowest.push((took, time.elapsed_secs()));
        demo.slowest.sort_by(|a, b| b.0.total_cmp(&a.0));
        demo.slowest.truncate(8);
        if time.elapsed_secs() > 5.0 * (demo.entities.len() + 1) as f32 {
            demo.entities.push(all.iter().count());
        }
    }
    demo.sounds += round.events.iter().filter(|e| matches!(e, Event::Sound(_))).count();
    demo.playing = demo.playing.max(sounds.effects());
    let heard = sounds.heard().unwrap_or_default();
    match demo.was_heard.last_mut() {
        Some(before) if heard >= *before => *before = heard,
        _ => demo.was_heard.push(heard),
    }
    let between = round.spots().players.iter().filter(|p| p.fract_gl().max_element() > 0.05 && p.fract_gl().max_element() < 0.95).count();
    demo.between[between] += 1;
    // Once enough of them are on the move.
    if settings.smooth && !demo.photographed && between * 2 >= demo.players && demo.rounds > 1 {
        demo.photographed = true;
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk("target/scenes/smooth.png"));
    }
    // Halfway through a round, as if somebody plugged in headphones.
    if !demo.disconnected && time.elapsed_secs() > 2.0 + demo.seconds / 2.0 {
        demo.disconnected = true;
        sounds.disconnect();
    }
    let only: Option<usize> = std::env::var("BOOMBOOM_LEVEL").ok().and_then(|l| l.parse().ok());
    let per_level = demo.seconds / if only.is_some() { 2.0 } else { Level::ALL.len() as f32 };
    if round.rules.as_ref().is_none_or(|r| r.is_over() || r.now as f32 > per_level * 1000.0) {
        settings.smooth = std::env::var_os("BOOMBOOM_SMOOTH").is_some();
        settings.level = Some(only.unwrap_or(demo.rounds) % Level::ALL.len());
        demo.rounds += 1;
        let sources = std::array::from_fn(|i| (i < demo.players).then_some(Source::Pad(i)));
        round.start(&settings, &sources, default(), &mut dice);
        if let (Some(rules), Some(stage)) = (&mut round.rules, std::env::var("BOOMBOOM_STAGE").ok().and_then(|s| s.parse().ok())) {
            rules.skip_to_stage(stage);
        }
        menu.open(Screen::Playing);
    }
    input.presses.clear();
    for i in 0..demo.players {
        games::script(&mut dice.0, &mut demo.bots[i]);
        input.players[i] = demo.bots[i].input;
    }
    if time.elapsed_secs() > demo.seconds + 2.0 {
        let frames = &mut demo.frames;
        frames.sort_by(f32::total_cmp);
        let at = |share: f32| frames[((frames.len() - 1) as f32 * share) as usize];
        let (typical, slow, worst, count) = (at(0.5), at(0.99), at(1.0), frames.len());
        println!(
            "{} rounds, {} sounds, up to {} at once, {count} frames: median {typical:.2} ms, 99% under {slow:.2} ms, slowest {worst:.2} ms",
            demo.rounds, demo.sounds, demo.playing
        );
        println!("slowest frames, ms and at which second: {:.1?}", demo.slowest);
        println!("entities, every five seconds: {:?}", demo.entities);
        println!("rounds, by players between two tiles, in frames: {:?}", demo.between);
        println!("music played for, between starts: {:.1?}", demo.was_heard);
        exit.write(AppExit::Success);
    }
}

/// A bad connection.
pub struct Slow {
    /// Milliseconds, further ones at random, and percent lost.
    line: [u32; 3],
    under_way: Vec<(Instant, SocketAddr, Vec<u8>)>,
    dice: Rng,
}

impl Default for Slow {
    fn default() -> Self {
        let line = std::env::var("BOOMBOOM_LAG").unwrap_or_default();
        let mut numbers = line.split(',').map(|n| n.trim().parse().unwrap_or(0));
        let line = std::array::from_fn(|_| numbers.next().unwrap_or(0));
        Slow { line, under_way: vec![], dice: Rng::new(3) }
    }
}

impl Slow {
    pub fn pass(&mut self, to: SocketAddr, bytes: &[u8]) {
        let [delay, jitter, lost] = self.line;
        if self.dice.below(100) >= lost {
            let ms = delay + self.dice.below(jitter + 1);
            self.under_way.push((Instant::now() + Duration::from_millis(ms as u64), to, bytes.to_vec()));
        }
    }

    /// Those that have been under way for long enough.
    pub fn due(&mut self) -> Vec<(SocketAddr, Vec<u8>)> {
        let now = Instant::now();
        self.under_way.extract_if(.., |m| m.0 <= now).map(|m| (m.1, m.2)).collect()
    }
}

#[derive(Resource, Default)]
struct Together {
    is_host: bool,
    seconds: f32,
    /// How many computers to wait for.
    players: usize,
    folder: String,
    bot: games::Pad,
    dice: Option<Rng>,
    pictures: usize,
    frames: usize,
    /// How far things moved in one frame, at the most, apart from real jumps.
    moves: Vec<f32>,
    last: Vec<Vec2>,
    rounds: u32,
    /// How often there was a question for the password.
    asked: u32,
    /// Whether there is a picture of what is said on top of a round, and of watching one.
    seen: [bool; 5],
    /// For every round, how far its time is behind that of the computer in milliseconds, added up over how many frames.
    clocks: Vec<(u32, f64, u32)>,
}

/// Goes through the menus and plays at random.
fn together(
    mut t: ResMut<Together>,
    mut menu: ResMut<Menu>,
    mut input: ResMut<Input>,
    mut online: ResMut<Online>,
    round: Res<Round>,
    warm: Res<crate::scene::warm::Warm>,
    mut settings: ResMut<Settings>,
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    input.presses.clear();
    // Of the game, or what the guest types. And whether this copy was closed before and now comes back into the running round.
    let (password, is_back) = (std::env::var("BOOMBOOM_PASSWORD").ok(), std::env::var_os("BOOMBOOM_BACK").is_some());
    let t = &mut *t;
    input.set_name(Source::Keys(crate::players::Keys::Wasd), boomboom_net::PlayerName::new(if t.is_host { "Zoë" } else { "Дмитро" }));
    let mut picture = |t: &mut Together, name: String| {
        t.pictures += 1;
        commands.spawn(Screenshot::primary_window()).observe(save(format!("{}/{name}.png", t.folder)));
    };
    match menu.screen {
        Screen::Main if now > 1.0 && (warm.is_ready(&settings) || !settings.scene) => menu.open(Screen::Network),
        Screen::Network if now > 1.5 => {
            // Other games may be there as well, but the one without anybody at the other end does not count.
            let game = if settings.is_online_tab {
                menu.party.listed.iter().find(|g| is_back || g.status.players == 1 && !g.status.is_playing).map(|g| g.id as u64)
            } else {
                menu.party.games.first().filter(|g| g.way().ping.is_some()).map(|g| g.host)
            };
            let next = if t.is_host { Some(Id::Host) } else { game.map(Id::Game) };
            if menu.lounge.answer(password.as_deref().unwrap_or_default()) {
                t.asked += 1;
                input.presses.push((Hand::Desk, Press::Enter));
            } else if menu.lounge.message().is_some() {
                menu.lounge.aim(Id::Cancel);
                input.presses.push((Hand::Desk, Press::Enter));
            } else if let Some(next) = next.filter(|_| !menu.party.is_guest) {
                if t.pictures == 0 {
                    picture(t, "network".into());
                } else {
                    menu.lounge.aim(next);
                    input.presses.push((Hand::Desk, Press::Enter));
                }
            }
        }
        Screen::Hosting => {
            if let Some(password) = password {
                (settings.is_locked, settings.password) = (true, password);
            }
            menu.lounge.aim(Id::Start);
            input.presses.push((Hand::Desk, Press::Enter));
        }
        // Once the lobby knows how far away everybody is.
        Screen::Lobby if t.is_host && menu.party.players() == t.players && !menu.party.latencies.contains(&Latency::Unknown) => {
            if t.pictures == 1 {
                picture(t, "lobby".into());
            } else {
                menu.lounge.aim(Id::Play);
                input.presses.push((Hand::Desk, Press::Enter));
            }
        }
        // Whoever may, holds a button until the next round starts. The host waits a little, to let a guest do it.
        Screen::Levels if !t.is_host || round.rules.is_none() || t.dice.as_mut().is_none_or(|d| d.below(200) == 0) || menu.levels.hold.is_some() => {
            if menu.levels.hold.is_none() {
                input.presses.push((Hand::Desk, Press::Enter));
            }
            input.reaches.push(Reach { hand: Hand::Desk, push: Vec2::ZERO, bomb: true, item: false });
        }
        _ => {}
    }
    if let Some(rules) = &round.rules {
        let dice = t.dice.get_or_insert_with(|| Rng::new(std::process::id() as u64));
        let steps = (time.delta_secs() * 200.0) as usize;
        let mut presses = (None, false, false);
        for _ in 0..steps.max(1) {
            games::script(dice, &mut t.bot);
            let i = &t.bot.input;
            presses = (i.tapped.or(presses.0), i.bomb || presses.1, i.use_item || presses.2);
        }
        let bot = PlayerInput { tapped: presses.0, bomb: presses.1, use_item: presses.2, ..t.bot.input };
        // So that there is a winner soon, the host stays with its bombs.
        let bot = if t.is_host && rules.now > 8000 { PlayerInput { bomb: rules.now % 200 < 50, ..default() } } else { bot };
        for slot in 0..MAX_PLAYERS {
            input.players[slot] = if input.sources[slot].is_some() { bot } else { default() };
        }
        if t.pictures < 6 && rules.now > 1500 + 1200 * t.pictures as i64 {
            let name = format!("round{}", t.pictures);
            picture(t, name);
        }
    }
    let is_lost = menu.party.latencies.contains(&Latency::Lost);
    let is_gone = round.rules.as_ref().is_some_and(|r| r.players.iter().any(|p| p.is_gone));
    let others = [(is_lost, "lost"), (t.seen[2] && !is_lost && !is_gone, "back"), (is_gone, "gone")];
    for (i, (is_on, name)) in [(menu.party.is_guest && menu.party.is_waiting, "waiting"), (menu.party.is_watching && !menu.party.is_catching_up, "watching")].into_iter().chain(others).enumerate() {
        if is_on && !t.seen[i] {
            t.seen[i] = true;
            picture(t, name.into());
        }
    }
    if now > t.seconds {
        let game = online.guest().and_then(|g| g.game().map(|r| (g.ping() as f32 / 10.0, r.corrections, r.number, (r.world().now - r.certain().now) / 5)));
        t.moves.sort_by(f32::total_cmp);
        let at = |share: f32| t.moves.get((t.moves.len() as f32 * share) as usize).copied().unwrap_or_default();
        println!(
            "{} frames, {} rounds, players moved up to {:.3} tiles in 99% and {:.3} in 99.9% of frames; ping, corrections, round, steps guessed: {game:?}; latencies: {:?}; trouble: {:?}",
            t.frames, t.rounds, at(0.99), at(0.999), menu.party.latencies.map(Latency::text), menu.lounge.message()
        );
        println!("asked for a password {} times; watching: {}; plays in slot {:?}; round began in slots {:?}", t.asked, menu.party.is_watching, round.is_local.iter().position(|l| *l), round.slots);
        // If two copies on one computer say the same, they show the same moment at the same time.
        println!("clocks by round: {:?}", t.clocks.iter().map(|c| (c.0, (c.1 / c.2 as f64 * 10.0).round() / 10.0)).collect::<Vec<_>>());
        exit.write(AppExit::Success);
    }
}

/// Measures how evenly things move.
fn watch(mut t: ResMut<Together>, round: Res<Round>, mut number: Local<u32>) {
    if round.rules.is_none() {
        return;
    }
    t.frames += 1;
    if let Some(rules) = round.rules.as_ref().filter(|r| (3000..9000).contains(&r.now) && !round.is_settled && !round.paused) {
        // Only the last digits, so that nothing gets lost.
        let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_secs() % 100_000) as f64 * 1000.0 + d.subsec_micros() as f64 / 1000.0);
        if t.clocks.last().is_none_or(|c| c.0 != round.number) {
            t.clocks.push((round.number, 0.0, 0));
        }
        let clock = t.clocks.last_mut().expect("just added");
        (clock.1, clock.2) = (clock.1 + wall - rules.now as f64, clock.2 + 1);
    }
    let spots = round.spots().players;
    if *number == round.number {
        let moves: Vec<f32> = t.last.iter().zip(&spots).map(|(a, b)| a.distance(*b)).filter(|d| *d > 0.0).collect();
        t.moves.extend(moves);
    } else {
        *number = round.number;
        t.rounds += 1;
    }
    t.last = spots;
}

/// Resizes the window while it runs.
fn resize(
    mut commands: Commands,
    mut window: Single<&mut Window>,
    canvas: Res<crate::canvas::Canvas>,
    mut frame: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    if *frame % 60 == 0 {
        println!("window {}, canvas {}", window.physical_size(), canvas.size);
    }
    match *frame {
        60 => window.resolution.set(700.0, 900.0),
        120 => window.resolution.set(1600.0, 600.0),
        180 => _ = commands.spawn(Screenshot::primary_window()).observe(save_to_disk("target/scenes/resized.png")),
        240 => _ = exit.write(AppExit::Success),
        _ => {}
    }
}

/// Saves pictures as they are, or those in HDR as they would look on an ordinary display.
fn save(file: String) -> impl FnMut(On<ScreenshotCaptured>) {
    move |captured| {
        let mut image = captured.image.clone();
        if image.texture_descriptor.format == TextureFormat::Rgb10a2Unorm {
            let (bytes, brightest) = from_hdr(image.data.as_ref().expect("has pixels"));
            println!("{file}: HDR, up to {brightest:.0} cd/m2");
            image.data = Some(bytes);
            image.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
        }
        image.try_into_dynamic().expect("a known format").to_rgb8().save(&file).expect("can be saved");
    }
}

/// HDR10: wide colours, and brightness up to 10000 cd/m2 on a curve called PQ. Also gives the brightest.
fn from_hdr(pixels: &[u8]) -> (Vec<u8>, f32) {
    let nits = |v: u32| {
        let p = (v as f32 / 1023.0).powf(1.0 / 78.84375);
        10_000.0 * ((p - 0.8359375).max(0.0) / (18.851_562 - 18.6875 * p)).powf(1.0 / 0.159_301_76)
    };
    let (mut brightest, mut bytes) = (0.0f32, vec![]);
    for pixel in pixels.chunks(4) {
        let v = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
        let [r, g, b] = [v & 1023, v >> 10 & 1023, v >> 20 & 1023].map(nits);
        brightest = brightest.max(r).max(g).max(b);
        let usual = [
            1.6605 * r - 0.5876 * g - 0.0728 * b,
            -0.1246 * r + 1.1329 * g - 0.0083 * b,
            -0.0182 * r - 0.1006 * g + 1.1187 * b,
        ];
        bytes.extend(usual.map(|c| ((c / 203.0).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8));
        bytes.push(255);
    }
    (bytes, brightest)
}

fn looks() -> Settings {
    let is_set = |name: &str| std::env::var_os(name).is_some();
    let quality = if is_set("BOOMBOOM_LOW") { Quality::Low } else { Quality::High };
    let looks = std::env::var("BOOMBOOM_LOOKS").unwrap_or("usual usual".into());
    let (hour, weather) = looks.split_once(' ').expect("a time of day and some weather");
    let hour = Hour::ALL.into_iter().find(|h| h.key() == hour);
    let weather = Weather::ALL.into_iter().find(|w| w.key() == weather);
    let mut rates = Rates::default();
    for change in std::env::var("BOOMBOOM_RATES").unwrap_or_default().split_whitespace() {
        let (key, rate) = change.split_once(':').expect("an item and a number");
        rates.set(Loot::ALL.into_iter().find(|l| l.key() == key).expect("an item"), rate.parse().expect("a number"));
    }
    Settings { rates, hour, weather, scene: !is_set("BOOMBOOM_CLASSIC"), quality, hdr: is_set("BOOMBOOM_HDR"), experiments: if is_set("BOOMBOOM_IDEAS") { Experiments::ALL } else { Experiments::NONE }, ..default() }
}

/// One instruction per line, in order of time:
///
/// ```text
/// looks TIME WEATHER                         of the rounds from here on, such as "midnight rain"
/// try EXPERIMENT ...|all|none                in the rounds from here on, by their keys in the settings
/// start LEVEL PLAYERS WIDTH HEIGHT SEED      a new round, from which times count
/// recorded SECONDS FILE                      a recorded round, from there on
/// SECONDS give PLAYER ITEM                   into the hand
/// SECONDS lay X Y ITEM                       on the floor
/// SECONDS clear                              takes away all that can be broken
/// SECONDS tiles                              marks those that nobody can walk on
/// SECONDS put PLAYER X Y                     somewhere else
/// SECONDS power PLAYER NUMBER                how far their bombs reach
/// SECONDS hold PLAYER DIRECTION|-            keeps walking
/// SECONDS walk PLAYER X Y                    keeps the stick there, each from -100 to 100
/// SECONDS bomb|use|angel|sick|kill PLAYER
/// SECONDS health PLAYER HEALTH
/// SECONDS away PLAYER                        plays at another computer
/// SECONDS call PLAYER NAME
/// SECONDS send X Y KIND [PLAYER]             a zombie or the like, after a player
/// SECONDS egg X Y
/// SECONDS floor X Y FLOOR
/// SECONDS hug PLAYER SECONDS                 had a facehugger so long ago
/// SECONDS bots                               everybody plays by themselves
/// SECONDS drop PLAYER                        puts down their special weapon
/// SECONDS outlines                           around what nothing can break
/// SECONDS heroes                             the same on a co-op level, and well enough to get on
/// SECONDS stage NUMBER                       goes on to this stage of a co-op level
/// SECONDS strong                             everybody has collected a lot, and survives a lot
/// SECONDS dragon HEALTH                      what is left of the dragon
/// SECONDS look classic|3d
/// SECONDS items on|off
/// SECONDS menu pause|main|play
/// SECONDS shot NAME
/// ```
///
/// These have no time in front, and happen one after the other. After the first `plug`, only the
/// gamepads play and work the menus:
///
/// ```text
/// plug NUMBER                                so many pretended gamepads
/// push GAMEPAD BUTTON                        until "let"
/// let GAMEPAD BUTTON
/// stick GAMEPAD X Y                          in percent
/// screen NAME LINE                           without a round
/// name GAMEPAD NAME                          who that is
/// seat SLOT 0|1|2                            for a bot, the best with 2
/// won NAME WINS LOSSES TIES                  in all rounds before
/// wait FRAMES
/// look classic|3d
/// shot NAME
/// ```
#[derive(Resource, Default)]
struct Film {
    lines: Vec<String>,
    folder: String,
    next: usize,
    bots: Option<(Rng, [games::Pad; MAX_PLAYERS])>,
    /// Who plays a co-op level as if they meant it.
    heroes: Option<[Brain; MAX_PLAYERS]>,
    drops: Option<usize>,
    held: [Option<Dir>; MAX_PLAYERS],
    /// Where their sticks are.
    sticks: [(i8, i8); MAX_PLAYERS],
    /// Frames since the last line.
    done: u32,
    pads: Vec<Entity>,
    wait: u32,
    conditions: Conditions,
    experiments: Experiments,
}

/// Lines without a time.
fn act_out(
    mut commands: Commands,
    mut film: ResMut<Film>,
    mut menu: ResMut<Menu>,
    mut round: ResMut<Round>,
    mut settings: ResMut<Settings>,
    warm: Res<crate::scene::Warm>,
    time: Res<Time<Real>>,
    mut events: MessageWriter<RawGamepadEvent>,
    mut connections: MessageWriter<GamepadConnectionEvent>,
    mut input: ResMut<Input>,
) {
    if (settings.scene && film.next == 0 && !warm.is_ready(&settings)) || time.elapsed_secs() < 1.0 {
        return;
    }
    if film.wait > 0 {
        film.wait -= 1;
        return;
    }
    while let Some(line) = film.lines.get(film.next).cloned() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |i: usize| words[i].parse::<i32>().expect("a number");
        let button = || match words[2] {
            "bomb" => GamepadButton::South,
            "item" => GamepadButton::West,
            "start" => GamepadButton::Start,
            "up" => GamepadButton::DPadUp,
            "down" => GamepadButton::DPadDown,
            "left" => GamepadButton::DPadLeft,
            "right" => GamepadButton::DPadRight,
            other => panic!("no such button: {other}"),
        };
        match words.first().copied() {
            Some("plug") => {
                for _ in 0..number(1) {
                    let gamepad = commands.spawn_empty().id();
                    let connection = GamepadConnection::Connected { name: "film".into(), vendor_id: None, product_id: None };
                    connections.write(GamepadConnectionEvent { gamepad, connection });
                    film.pads.push(gamepad);
                }
            }
            Some("push" | "let") => {
                let value = if words[0] == "push" { 1.0 } else { 0.0 };
                events.write(RawGamepadButtonChangedEvent { gamepad: film.pads[number(1) as usize], button: button(), value }.into());
            }
            Some("stick") => {
                for (axis, value) in [(GamepadAxis::LeftStickX, number(2)), (GamepadAxis::LeftStickY, number(3))] {
                    events.write(RawGamepadAxisChangedEvent { gamepad: film.pads[number(1) as usize], axis, value: value as f32 / 100.0 }.into());
                }
            }
            Some("screen") => {
                *round = Round::default();
                menu.open(screen(words[1]));
                menu.selected = number(2) as usize;
            }
            Some("seat") => {
                let slot = number(1) as usize;
                input.seats[slot] = Some(Source::Bot(slot, boomboom_rules::Skill::ALL[number(2) as usize]));
            }
            Some("name") => {
                let name = boomboom_net::PlayerName::new(&words[2..].join(" "));
                crate::names::give(&mut input, &mut settings, Source::Pad(number(1) as usize), name);
            }
            Some("won") => {
                let record = settings.scores.meet(boomboom_net::PlayerName::new(words[1]), true);
                (record.wins, record.losses, record.tied) = (number(2) as u32, number(3) as u32, number(4) as u32);
            }
            Some("wait") => film.wait = number(1) as u32,
            Some("look") => settings.scene = words[1] == "3d",
            Some("shot") => _ = commands.spawn(Screenshot::primary_window()).observe(save(format!("{}/{}.png", film.folder, words[1]))),
            _ => return,
        }
        film.next += 1;
        // One at a time, so that everything has a frame to work.
        return;
    }
}

fn screen(name: &str) -> Screen {
    match name {
        "Playing" => Screen::Playing,
        "MainMenu" => Screen::Main,
        "Options" => Screen::Options,
        "Players" => Screen::Players,
        "Pause" => Screen::Pause,
        "Grid" => Screen::Grid,
        "Network" => Screen::Network,
        "Hosting" => Screen::Hosting,
        "Adapters" => Screen::Adapters,
        "Relays" => Screen::Relays,
        "Lobby" => Screen::Lobby,
        "Graphics" => Screen::Graphics,
        "Random" => Screen::Random,
        "ItemGuide" => Screen::ItemGuide,
        "Credits" => Screen::Credits,
        "Scores" => Screen::Scores,
        "Replays" => Screen::Replays,
        "Levels" => Screen::Levels,
        "Experiments" => Screen::Experiments,
        "Rates" => Screen::Rates,
        other => panic!("no screen called {other}"),
    }
}

fn film(
    mut commands: Commands,
    mut film: ResMut<Film>,
    mut input: ResMut<Input>,
    mut round: ResMut<Round>,
    mut menu: ResMut<Menu>,
    mut settings: ResMut<Settings>,
    warm: Res<crate::scene::Warm>,
    time: Res<Time<Real>>,
    busy: Query<(), (With<Screenshot>, Without<Captured>)>,
    mut exit: MessageWriter<AppExit>,
) {
    // Shapes and the graphics card's programs come first.
    if (settings.scene && film.next == 0 && !warm.is_ready(&settings)) || time.elapsed_secs() < 1.0 {
        return;
    }
    let film = &mut *film;
    if film.pads.is_empty() {
        input.presses.clear();
    }
    if !film.pads.is_empty() {
    } else if let (Some(heroes), Some(rules)) = (&mut film.heroes, &round.rules) {
        for (i, (hero, player)) in heroes.iter_mut().zip(&mut input.players).enumerate().take(rules.people()) {
            *player = if rules.players[i].is_alive() { hero.play(rules, i) } else { default() };
        }
    } else if let Some((dice, bots)) = &mut film.bots {
        for (bot, player) in bots.iter_mut().zip(&mut input.players) {
            games::script(dice, bot);
            *player = bot.input;
        }
    } else {
        for ((held, stick), player) in film.held.iter().zip(&film.sticks).zip(&mut input.players) {
            *player = default();
            (player.stick_x, player.stick_y) = *stick;
            if let Some(dir) = held {
                player.held[*dir as usize] = true;
            }
        }
    }
    if let (Some(who), Some(rules)) = (film.drops, &round.rules) {
        input.players[who].use_held = rules.players[who].item.kind.is_relic();
        film.drops = film.drops.filter(|_| input.players[who].use_held);
    }
    while let Some(line) = film.lines.get(film.next).cloned() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |i: usize| words[i].parse::<i32>().expect("a number");
        let item = |i: usize| *ItemKind::ALL.iter().find(|k| format!("{k:?}") == words[i]).expect("an item");
        if words.is_empty() || words[0].starts_with('#') {
            film.next += 1;
            continue;
        }
        if ["plug", "push", "let", "stick", "screen", "name", "seat", "won", "wait", "look", "shot"].contains(&words[0]) {
            break; // see act_out
        }
        if words[0] == "looks" {
            let key = |i: usize| words[i];
            film.conditions.hour = Hour::ALL.into_iter().find(|h| h.key() == key(1)).expect("a time of day");
            film.conditions.weather = Weather::ALL.into_iter().find(|w| w.key() == key(2)).expect("some weather");
            film.next += 1;
            continue;
        }
        if words[0] == "try" {
            film.experiments = match words[1] {
                "all" => Experiments::ALL,
                "none" => Experiments::NONE,
                _ => words[1..].iter().fold(Experiments::NONE, |all, key| {
                    all.with(Experiment::ALL.into_iter().find(|e| e.key() == *key).expect("an experiment"))
                }),
            };
            film.next += 1;
            continue;
        }
        if words[0] == "start" {
            let config = Config {
                level: Level::ALL[number(1) as usize],
                players: number(2) as usize,
                width: number(3),
                height: number(4),
                veteran: false,
                smooth: true,
                experiments: film.experiments,
                rates: default(),
                bots: default(),
            };
            let conditions = film.conditions;
            let number = round.number + 1;
            let seed = words[5].parse().expect("a number");
            *round = Round::default();
            (round.slots, round.rules, round.number) = ((0..config.players).collect(), Some(Rules::new(config, seed)), number);
            // Films that change the round by other means than controls can't be recorded.
            round.plan = (words.get(6) == Some(&"record")).then_some(crate::round::Plan { config, seed, conditions, is_random: false });
            (round.conditions, round.is_local) = (conditions, [true; MAX_PLAYERS]);
            (film.bots, film.heroes, film.held, film.sticks) = (None, None, default(), default());
            menu.open(Screen::Playing);
            film.next += 1;
            continue;
        }
        if words[0] == "recorded" {
            let replay = boomboom_replay::Replay::read(words[2..].join(" ").as_ref()).expect("a recording");
            let from = words[1].parse::<f64>().expect("seconds") * 1000.0;
            let mut playback = replay.play();
            while (playback.world.now as f64) < from && playback.step() {}
            let (rules, number) = (playback.world.clone(), round.number + 1);
            *round = Round::default();
            (round.slots, round.number) = ((0..rules.people()).collect(), number);
            (round.conditions, round.is_local) = (film.conditions, [true; MAX_PLAYERS]);
            round.rules = Some(rules);
            while playback.step() {
                round.tape.push_back(playback.place.inputs);
            }
            (film.bots, film.heroes, film.held, film.sticks) = (None, None, default(), default());
            menu.open(Screen::Playing);
            film.next += 1;
            continue;
        }
        let Some(rules) = &mut round.rules else { break };
        // A paused game would never get on.
        if !matches!(words[1], "menu" | "shot" | "look") && (rules.now as f32) < words[0].parse::<f32>().expect("seconds") * 1000.0 {
            break;
        }
        if matches!(words[1], "menu" | "shot" | "look") {
            let paused = !menu.is_playing();
            film.done += 1;
            if paused && film.done < 20 || !paused && (rules.now as f32) < words[0].parse::<f32>().expect("seconds") * 1000.0 {
                break;
            }
            film.done = 0;
        }
        film.next += 1;
        let who = || number(2) as usize;
        let now = rules.now;
        match words[1] {
            "give" => rules.players[who()].item = Item::new(item(3), now),
            "lay" => rules.place_item(Pos::new(number(2), number(3)), item(4)),
            "hold" => film.held[who()] = Dir::ALL.into_iter().find(|d| format!("{d:?}") == words[3]),
            "walk" => film.sticks[who()] = (number(3) as i8, number(4) as i8),
            "bomb" => input.players[who()].bomb = true,
            "use" => (input.players[who()].use_item, input.players[who()].use_held) = (true, !rules.players[who()].is_werewolf() && !rules.players[who()].item.kind.is_relic()),
            "angel" => rules.players[who()].has_angel = true,
            "sick" => rules.players[who()].sick_since = Some(now),
            "kill" => rules.die(who()),
            "health" => rules.players[who()].health = number(3),
            "away" => round.is_local[who()] = false,
            "call" => round.names[who()] = boomboom_net::PlayerName::new(&words[3..].join(" ")),
            "items" => settings.show_items = words[2] == "on",
            "clear" => rules.clear_blocks(),
            "eyes" => rules.close_eyes(),
            "put" => (rules.players[who()].pos, rules.players[who()].offset) = (Pos::new(number(3), number(4)), default()),
            "tiles" => crate::scene::beacons::SHOWS_TILES.store(true, std::sync::atomic::Ordering::Relaxed),
            "bubble" => rules.npcs.iter_mut().for_each(|n| n.bubbled = Some(now + 3_000)),
            "send" => {
                let kinds = [
                    NpcKind::Zombie, NpcKind::Facehugger, NpcKind::Alien, NpcKind::Firefighter, NpcKind::Raider, NpcKind::Brute,
                    NpcKind::Pirate, NpcKind::Gunner, NpcKind::Skeleton, NpcKind::Whelp, NpcKind::Outlaw, NpcKind::Bandit,
                    NpcKind::Raptor, NpcKind::Spitter, NpcKind::Soldier, NpcKind::Mouse, NpcKind::Sawbot, NpcKind::Drone, NpcKind::Crab, NpcKind::Jelly, NpcKind::Gremlin, NpcKind::Buzzard, NpcKind::Clown, NpcKind::Hound, NpcKind::Rabbit,
                ];
                let kind = kinds.into_iter().find(|k| format!("{k:?}") == words[4]).expect("a kind of creature");
                rules.send_npc(kind, Pos::new(number(2), number(3)), words.get(5).map(|_| number(5) as u32));
            }
            "egg" => rules.lay_egg(Pos::new(number(2), number(3))),
            "floor" => {
                let floor = [Floor::Whole, Floor::Cracked, Floor::Hole].into_iter().find(|f| format!("{f:?}") == words[4]);
                rules.set_floor(Pos::new(number(2), number(3)), floor.expect("a kind of floor"));
            }
            "hug" => rules.players[who()].alien = Some(now - number(3) as i64 * 1000),
            // So many things burn, are charged, or have stopped.
            "hit" => rules.things.iter_mut().take(who()).for_each(|t| t.hit_at = Some(now)),
            "wolf" => {
                if let Some(wolf) = &mut rules.wolf {
                    wolf.health = number(2);
                }
            }
            "dragon" => {
                if let Some(dragon) = rules.coop.as_mut().and_then(|c| c.dragon.as_mut()) {
                    (dragon.health, dragon.hurt_at) = (number(2), now);
                }
            }
            "power" => rules.players[who()].power = number(3),
            "heroes" => film.heroes = Some(std::array::from_fn(|i| Brain::new(i as u64 + 5))),
            "stage" => rules.skip_to_stage(number(2) as u8),
            "strong" => {
                for i in 0..rules.people() {
                    let player = &mut rules.players[i];
                    (player.power, player.max_bombs, player.max_health) = (5, 5, 40);
                    player.health = 40;
                }
            }
            "bots" => film.bots = Some((Rng::new(7), default())),
            "look" => settings.scene = words[2] == "3d",
            "outlines" => settings.show_outlines = true,
            // Both buttons are down until somebody has let go of a relic.
            "drop" => film.drops = Some(who()),
            // Whether the recording survives.
            "crash" => panic!("This is only a test"),
            "menu" => menu.open(match words[2] {
                "pause" => Screen::Pause,
                "main" => Screen::Main,
                _ => Screen::Playing,
            }),
            "shot" => {
                let file = format!("{}/{}.png", film.folder, words[2]);
                commands.spawn(Screenshot::primary_window()).observe(save(file));
                // The next line waits for the next frame, as the picture is of this one.
                return;
            }
            other => panic!("no such instruction: {other}"),
        }
    }
    if film.next == film.lines.len() && busy.is_empty() {
        film.done += 1;
        if film.done > 30 {
            exit.write(AppExit::Success);
        }
    }
}
