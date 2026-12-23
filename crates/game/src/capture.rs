//! For tests, and only built with the "capture" feature. Never saves scores.
//!
//! `boomboom --capture SCENES FOLDER` draws the scenes in crates/game/tests/scenes.txt to files.
//! `boomboom --demo SECONDS PLAYERS WIDTH HEIGHT` plays by itself on every level and reports how smoothly it ran.
//! `boomboom --resize` changes the size of its window and saves a picture of the last one.
//! `boomboom --swap SECONDS window|fullscreen_window|fullscreen` swaps the look again and again, in menus and rounds.
//! `boomboom --film SCRIPT FOLDER` acts out a round, always the same way, and saves pictures of it. See [`Film`].
//! `boomboom --online host|join SECONDS PLAYERS FOLDER` plays with others started like that on this computer,
//! over a connection as bad as BOOMBOOM_LAG says: milliseconds, further ones at random, percent lost.
//!
//! BOOMBOOM_CLASSIC uses the classic look for the demo, BOOMBOOM_LOW the simpler 3D one, BOOMBOOM_HDR allows HDR.
//! BOOMBOOM_SMOOTH plays with smooth movement, and saves a picture of it.
//! BOOMBOOM_WINDOW="x,y,width,height" says where the window goes. It never takes the focus.

use crate::{
    input::{Input, Press, Reach},
    menu::{Lights, Menu, Screen},
    online::Online,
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
use boomboom_rules::{Config, Dir, Event, Item, ItemKind, Level, MAX_PLAYERS, PlayerInput, Pos, Rng, World as Rules};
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
        app.insert_resource(Demo { seconds, was_heard: vec![], disconnected: false, between: [0; MAX_PLAYERS + 1], photographed: false, players, frames: vec![], slowest: vec![], sounds: 0, playing: 0, rounds: 0, bots: default() })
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
        app.insert_resource(Settings { display: Display::Window, address: "127.0.0.1".into(), width: 13, height: 9, veteran: role == "veteran", server: std::env::var("BOOMBOOM_SERVER").unwrap_or_default(), ..looks() });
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
    app.insert_resource(Settings { display: Display::Window, scene: false, ..default() })
        .insert_resource(Capture { scenes, folder: folder.clone(), next: 0, frames: 0 })
        // Time stands still, so nothing moves or changes colour.
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .add_systems(Update, (|mut input: ResMut<Input>| input.seats = std::array::from_fn(|i| (i < 2).then_some(Source::Pad(i))))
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
    busy: Query<(), (With<Screenshot>, Without<Captured>)>,
    mut exit: MessageWriter<AppExit>,
) {
    if !busy.is_empty() {
        return;
    }
    capture.frames += 1;
    // The first pictures wait for the graphics card's programs to be compiled.
    let settle = if capture.next == 0 { 120 } else { 4 };
    let show = |scene: &str, menu: &mut Menu, round: &mut Round| {
        let words: Vec<&str> = scene.split(' ').collect();
        let number = |i: usize| words[i].parse::<usize>().expect("a number");
        *menu = Menu::default();
        *round = Round::default();
        if words[1] == "round" {
            menu.screen = Screen::Playing;
            let at = number(3);
            games::play(games::GAMES.lines().nth(number(2)).expect("a game"), |step, _, world| {
                if step == at {
                    round.rules = Some(world.clone());
                    round.slots = (0..world.players.len()).collect();
                }
            });
        } else if words[1] == "play" {
            // Any round, in the format of java_games.txt.
            menu.screen = Screen::Playing;
            games::play(&words[2..].join(" "), |_, _, world| round.rules = Some(world.clone()));
            round.slots = (0..round.rules.as_ref().map_or(0, |r| r.players.len())).collect();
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
    let per_level = demo.seconds / Level::ALL.len() as f32;
    if round.rules.as_ref().is_none_or(|r| r.is_over() || r.now as f32 > per_level * 1000.0) {
        settings.smooth = std::env::var_os("BOOMBOOM_SMOOTH").is_some();
        settings.level = Some(demo.rounds % Level::ALL.len());
        demo.rounds += 1;
        let sources = std::array::from_fn(|i| (i < demo.players).then_some(Source::Pad(i)));
        round.start(&settings, &sources, default(), &mut dice);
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
    /// Whether there is a picture of what is said on top of a round, and of watching one.
    seen: [bool; 2],
}

/// Goes through the menus and plays at random.
fn together(
    mut t: ResMut<Together>,
    mut menu: ResMut<Menu>,
    mut input: ResMut<Input>,
    mut online: ResMut<Online>,
    round: Res<Round>,
    warm: Res<crate::scene::warm::Warm>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    input.presses.clear();
    let t = &mut *t;
    input.set_name(Source::Keys(crate::players::Keys::Wasd), boomboom_net::PlayerName::new(if t.is_host { "Zoë" } else { "Дмитро" }));
    let mut picture = |t: &mut Together, name: String| {
        t.pictures += 1;
        commands.spawn(Screenshot::primary_window()).observe(save(format!("{}/{name}.png", t.folder)));
    };
    match menu.screen {
        Screen::Main if now > 1.0 && (warm.is_ready(&settings) || !settings.scene) => menu.open(Screen::Network),
        // By way of a server, if there is one.
        Screen::Network if !settings.server.is_empty() => menu.open(Screen::Online),
        Screen::Online if menu.party.server_note.starts_with(|c: char| c.is_ascii_digit() || c == 'N') => {
            // Other games may be there as well, but the one without anybody at the other end does not count.
            let game = menu.party.listed.iter().position(|g| g.status.players == 1 && !g.status.is_playing);
            if t.pictures == 0 {
                picture(t, "online".into());
            } else if t.is_host || game.is_some() {
                input.presses.push((Hand::Desk, Press::Enter));
                menu.page = game.unwrap_or(0) / 4;
                menu.selected = if t.is_host { 0 } else { 4 + game.unwrap_or(0) % 4 };
            }
        }
        // The guests wait until they have found the game.
        Screen::Network if t.is_host || !menu.party.games.is_empty() => {
            if t.pictures == 0 && !t.is_host {
                picture(t, "network".into());
            } else {
                input.presses.push((Hand::Desk, Press::Enter));
                // The first game found is the fourth line.
                menu.selected = if t.is_host { 0 } else { 3 };
            }
        }
        // Once the lobby knows how far away everybody is.
        Screen::Lobby if t.is_host && menu.party.players() == t.players && !menu.party.seats.iter().flatten().any(|s| s == "...") => {
            if t.pictures == !settings.server.is_empty() as usize {
                picture(t, "lobby".into());
            } else {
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
    for (i, (is_on, name)) in [(menu.party.note(round.paused).is_some_and(|n| n.starts_with('W')), "waiting"), (menu.party.is_watching && !menu.party.is_catching_up, "watching")].into_iter().enumerate() {
        if is_on && !t.seen[i] {
            t.seen[i] = true;
            picture(t, name.into());
        }
    }
    if now > t.seconds {
        let game = online.guest().and_then(|g| g.game().map(|r| (g.ping(), r.corrections, r.number, (r.world().now - r.certain().now) / 5)));
        t.moves.sort_by(f32::total_cmp);
        let at = |share: f32| t.moves.get((t.moves.len() as f32 * share) as usize).copied().unwrap_or_default();
        println!(
            "{} frames, {} rounds, players moved up to {:.3} tiles in 99% and {:.3} in 99.9% of frames; ping, corrections, round, steps guessed: {game:?}; trouble: {:?}",
            t.frames, t.rounds, at(0.99), at(0.999), menu.party.trouble
        );
        exit.write(AppExit::Success);
    }
}

/// Measures how evenly things move.
fn watch(mut t: ResMut<Together>, round: Res<Round>, mut number: Local<u32>) {
    if round.rules.is_none() {
        return;
    }
    t.frames += 1;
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
    Settings { scene: !is_set("BOOMBOOM_CLASSIC"), quality, hdr: is_set("BOOMBOOM_HDR"), ..default() }
}

/// One instruction per line, in order of time:
///
/// ```text
/// start LEVEL PLAYERS WIDTH HEIGHT SEED      a new round, from which times count
/// SECONDS give PLAYER ITEM                   into the hand
/// SECONDS lay X Y ITEM                       on the floor
/// SECONDS hold PLAYER DIRECTION|-            keeps walking
/// SECONDS bomb|use|angel|sick|kill PLAYER
/// SECONDS health PLAYER HEALTH
/// SECONDS bots                               everybody plays by themselves
/// SECONDS look classic|3d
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
    held: [Option<Dir>; MAX_PLAYERS],
    /// Frames since the last line.
    done: u32,
    pads: Vec<Entity>,
    wait: u32,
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
        "MainMenu" => Screen::Main,
        "Options" => Screen::Options,
        "Players" => Screen::Players,
        "Pause" => Screen::Pause,
        "Grid" => Screen::Grid,
        "Network" => Screen::Network,
        "Online" => Screen::Online,
        "Lobby" => Screen::Lobby,
        "Graphics" => Screen::Graphics,
        "ItemGuide" => Screen::ItemGuide,
        "Credits" => Screen::Credits,
        "Scores" => Screen::Scores,
        "Levels" => Screen::Levels,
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
    } else if let Some((dice, bots)) = &mut film.bots {
        for (bot, player) in bots.iter_mut().zip(&mut input.players) {
            games::script(dice, bot);
            *player = bot.input;
        }
    } else {
        for (held, player) in film.held.iter().zip(&mut input.players) {
            *player = default();
            if let Some(dir) = held {
                player.held[*dir as usize] = true;
            }
        }
    }
    while let Some(line) = film.lines.get(film.next).cloned() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |i: usize| words[i].parse::<i32>().expect("a number");
        let item = |i: usize| *ItemKind::ALL.iter().find(|k| format!("{k:?}") == words[i]).expect("an item");
        if words.is_empty() || words[0].starts_with('#') {
            film.next += 1;
            continue;
        }
        if ["plug", "push", "let", "stick", "screen", "name", "won", "wait", "look", "shot"].contains(&words[0]) {
            break; // see act_out
        }
        if words[0] == "start" {
            let config = Config {
                level: Level::ALL[number(1) as usize],
                players: number(2) as usize,
                width: number(3),
                height: number(4),
                veteran: false,
                smooth: true,
            };
            let number = round.number + 1;
            let seed = words[5].parse().expect("a number");
            *round = Round::default();
            (round.slots, round.rules, round.number) = ((0..config.players).collect(), Some(Rules::new(config, seed)), number);
            // Films that change the round by other means than controls can't be recorded.
            round.plan = (words.get(6) == Some(&"record")).then_some(crate::round::Plan { config, seed, is_random: false });
            (film.bots, film.held) = (None, default());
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
            "bomb" => input.players[who()].bomb = true,
            "use" => (input.players[who()].use_item, input.players[who()].use_held) = (true, true),
            "angel" => rules.players[who()].has_angel = true,
            "sick" => rules.players[who()].sick_since = Some(now),
            "kill" => rules.players[who()].health = 0,
            "health" => rules.players[who()].health = number(3),
            "bots" => film.bots = Some((Rng::new(7), default())),
            "look" => settings.scene = words[2] == "3d",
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
