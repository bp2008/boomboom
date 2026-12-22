//! For tests, and only built with the "capture" feature. Never saves scores.
//!
//! `boomboom --capture SCENES FOLDER` draws the scenes in tools/java-oracle/scenes.txt to files.
//! `boomboom --demo SECONDS PLAYERS WIDTH HEIGHT` plays by itself on every level and reports how smoothly it ran.
//! `boomboom --resize` changes the size of its window and saves a picture of the last one.
//! BOOMBOOM_SMOOTH plays with smooth movement, and saves a picture of it.
//! BOOMBOOM_WINDOW="x,y,width,height" says where the window goes. It never takes the focus.

use crate::{
    input::Input,
    menu::{Lights, Menu, Screen},
    round::{Dice, Round},
    players::Source,
    settings::{Display, Settings},
    sound::Sounds,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Captured, Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
    window::{PresentMode, WindowMode, WindowResolution},
};
use boomboom_rules::{Event, Level, MAX_PLAYERS, Rng};
use std::time::Duration;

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
        app.insert_resource(Settings { display: Display::Window, width, height, ..default() });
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
    if args.get(1).is_some_and(|a| a == "--resize") {
        app.insert_resource(Settings { display: Display::Window, ..default() }).add_systems(Update, resize);
        return;
    }
    let [_, flag, scenes, folder] = &args[..] else { return };
    if flag != "--capture" {
        return;
    }
    std::fs::create_dir_all(folder).expect("the folder can be made");
    let scenes = std::fs::read_to_string(scenes).expect("the scenes can be read").lines().map(String::from).collect();
    app.insert_resource(Settings { display: Display::Window, ..default() })
        .insert_resource(Capture { scenes, folder: folder.clone(), next: 0, frames: 0 })
        // Time stands still, so nothing moves or changes colour.
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .add_systems(Update, (|mut input: ResMut<Input>| input.sources = std::array::from_fn(|i| (i < 2).then_some(Source::Pad(i))))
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
            menu.screen = match words[2] {
                "MainMenu" => Screen::Main,
                "Options" => Screen::Options,
                "Players" => Screen::Players,
                "Pause" => Screen::Pause,
                "Grid" => Screen::Grid,
                "ItemGuide" => Screen::ItemGuide,
                "Credits" => Screen::Credits,
                "Scores" => Screen::Scores,
                other => panic!("no screen called {other}"),
            };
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
        round.start(&settings, &sources, &mut dice);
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
