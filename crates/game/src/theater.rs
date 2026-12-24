//! Shows recorded rounds again: the list of them, and what one can do while one runs. The round itself is an ordinary
//! [`Round`], so everything else shows it like any other. What makes it quick to go to and fro is in
//! `crates/replay/src/reel.rs`.

use crate::{
    canvas::{Atlas, Canvas, Font, Fonts, Rgba, WHITE},
    classic::item_frame,
    clock,
    hud::COLOURS,
    input::{Input, Press},
    menu::{Menu, Screen, describe},
    pointers::boxed,
    round::Round,
    settings::data_folder,
};
use bevy::prelude::*;
use boomboom_replay::{EXTENSION, Event, Info, Mind, Moment, Place, Reel, Replay};
use boomboom_rules::{Dir, TICK_MS};
use std::{
    path::{Path, PathBuf},
    thread::JoinHandle,
};

/// How many recordings are on one page of the list.
pub const LISTED: usize = 10;
/// Times as fast as it was.
const SPEEDS: [f32; 7] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0];
const NORMAL: usize = 2;
/// How far left and right go, and how long before something it begins that one wants to see, in steps.
const LEAP: i64 = 5_000 / TICK_MS;
const AHEAD: i64 = 2_000 / TICK_MS;
/// What the controls take at the bottom of the screen.
const FOOT: f32 = 156.0;

// --- The list ----------------------------------------------------------------------------------------

/// All recordings, the latest first. Only those on the page that is shown are looked into.
#[derive(Default)]
pub struct Library {
    files: Vec<PathBuf>,
    page: Option<usize>,
    shown: Vec<(PathBuf, Option<Info>)>,
    /// To be shown next.
    wanted: Option<PathBuf>,
    /// The line of what was shown last.
    pub line: usize,
    /// Why one could not be shown.
    pub trouble: Option<String>,
}

impl Library {
    pub fn open(&mut self) {
        *self = data_folder().map(|f| Self::of(&f.join("replays"))).unwrap_or_default();
    }

    pub fn of(folder: &Path) -> Self {
        let inside = |folder: &Path| -> Vec<PathBuf> { std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect() };
        let is_recording = |p: &PathBuf| p.extension().is_some_and(|e| e == EXTENSION);
        let mut files: Vec<PathBuf> = inside(folder).iter().flat_map(|month| inside(month)).filter(is_recording).collect();
        // Their names begin with the time.
        files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
        Library { files, ..default() }
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }
    pub fn pages(&self) -> usize {
        self.files.len().div_ceil(LISTED).max(1)
    }

    pub fn turn_to(&mut self, page: usize) {
        if self.page != Some(page) {
            self.page = Some(page);
            self.shown = self.files.iter().skip(page * LISTED).take(LISTED).map(|p| (p.clone(), Info::read(p).ok())).collect();
        }
    }

    /// What to say about those on this page: when and where, and who.
    pub fn lines(&self) -> impl Iterator<Item = (String, String)> {
        self.shown.iter().map(|(path, info)| match info {
            Some(info) => (heading(info), summary(info)),
            None => (path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), "damaged".into()),
        })
    }

    pub fn choose(&mut self, line: usize) {
        self.wanted = self.shown.get(line).map(|s| s.0.clone());
        (self.line, self.trouble) = (line, None);
    }
}

/// Of a player, counted from 0.
fn name_of(info: &Info, player: usize) -> String {
    match info.meta.players.get(player) {
        Some(p) if !p.name.is_empty() => p.name.clone(),
        Some(boomboom_replay::Player { mind: Mind::Computer(name), .. }) => name.clone(),
        Some(p) => format!("Player {}", p.slot + 1),
        None => "The boss".into(),
    }
}

fn heading(info: &Info) -> String {
    let local = info.meta.started as i64 + i64::from(info.meta.utc_offset) * 60;
    let m = clock::of(local.max(0) as u64);
    format!("{:04}-{:02}-{:02}  {:02}:{:02}   {}", m.year, m.month, m.day, m.hour, m.minute, info.meta.config.level.name())
}

/// Minutes and seconds.
fn length(steps: u32) -> String {
    let seconds = steps / (1000 / TICK_MS as u32);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn summary(info: &Info) -> String {
    let result = match &info.summary {
        Some(s) => match (s.winner, s.is_won) {
            (_, Some(true)) => "all won".into(),
            (_, Some(false)) => "all lost".into(),
            (Some(winner), _) => format!("{} won", name_of(info, winner.into())),
            _ if s.is_tie() => "tie".into(),
            _ => "left early".into(),
        },
        None => "unfinished".into(),
    };
    let names: Vec<String> = (0..info.meta.players.len()).map(|i| name_of(info, i)).collect();
    let time = info.summary.as_ref().map(|s| length(s.steps)).unwrap_or_default();
    format!("{time}   {}   ({result})", names.join(", "))
}

// --- The show ----------------------------------------------------------------------------------------

struct Show {
    reel: Reel,
    place: Place,
    title: String,
    speed: usize,
    is_paused: bool,
    /// The mouse holds the bar.
    is_dragged: bool,
    /// Where the mouse is on the canvas.
    mouse: Option<Vec2>,
}

type Loading = JoinHandle<Result<Reel, String>>;

#[derive(Resource, Default)]
pub struct Theater {
    show: Option<Show>,
    loading: Option<Loading>,
}

/// The bar one can drag, on the canvas.
fn bar(canvas: &Canvas) -> Rect {
    let corner = canvas.corner().x;
    Rect::new(corner + 330.0, 40.0, corner + 1920.0 - 190.0, 58.0)
}
fn panel(canvas: &Canvas) -> Rect {
    let bar = bar(canvas);
    Rect::new(bar.min.x - 300.0, 14.0, bar.max.x + 160.0, 142.0)
}
fn button(canvas: &Canvas) -> Rect {
    let panel = panel(canvas);
    Rect::new(panel.min.x + 14.0, 22.0, panel.min.x + 84.0, 80.0)
}

fn now(round: &Round) -> i64 {
    round.rules.as_ref().map_or(0, |r| r.now / TICK_MS)
}

/// How far along the bar that is.
fn along(bar: Rect, step: u32, length: u32) -> f32 {
    bar.min.x + bar.width() * step as f32 / length.max(1) as f32
}

impl Show {
    fn go_to(&mut self, round: &mut Round, step: i64) {
        let step = step.clamp(0, self.reel.length().into());
        if step == now(round) {
            return;
        }
        let (world, place) = self.reel.at(step as u32);
        self.place = place;
        round.jump(world);
    }

    /// What comes next that is worth seeing. After the last one, it starts over.
    fn go_on(&mut self, round: &mut Round) {
        let from = now(round) + AHEAD;
        let next = self.reel.moments.iter().map(|m| i64::from(m.at)).find(|at| *at > from + 10);
        let next = next.or(self.reel.moments.first().map(|m| m.at.into()));
        if let Some(at) = next {
            self.go_to(round, at - AHEAD);
        }
    }

    fn press(&mut self, round: &mut Round, press: Press) {
        match press {
            Press::Bomb | Press::Enter => {
                if now(round) >= self.reel.length().into() {
                    self.go_to(round, 0);
                    self.is_paused = false;
                } else {
                    self.is_paused = !self.is_paused;
                }
            }
            Press::Item | Press::RightClick => self.go_on(round),
            Press::Move(Dir::Left) => self.go_to(round, now(round) - LEAP),
            Press::Move(Dir::Right) => self.go_to(round, now(round) + LEAP),
            Press::Move(Dir::Up) | Press::Wheel(true) => self.speed = (self.speed + 1).min(SPEEDS.len() - 1),
            Press::Move(Dir::Down) | Press::Wheel(false) => self.speed = self.speed.saturating_sub(1),
            _ => {}
        }
    }

    fn say(&self, moment: &Moment) -> String {
        let name = |i: usize| name_of(&self.reel.replay.info, i);
        match moment.event {
            Event::Death(i) => format!("{} dies", name(i)),
            Event::Return(i) => format!("{} is back", name(i)),
            Event::Use(i, kind) => format!("{}: {}", name(i), describe(kind).0),
            Event::Stage(n) => format!("Stage {}", n + 1),
            Event::Win(Some(i)) => format!("{} wins", name(i)),
            Event::Win(None) => "Victory".into(),
            Event::Loss => "Everybody has lost".into(),
        }
    }
}

fn load(path: PathBuf) -> Result<Reel, String> {
    let replay = Replay::read(&path).map_err(|e| e.to_string())?;
    if replay.steps == 0 {
        return Err("there is nothing in it".into());
    }
    Ok(Reel::new(replay))
}

/// Opens what was chosen, and takes all presses while a recording runs.
#[allow(clippy::too_many_arguments)]
pub fn control(
    mut theater: ResMut<Theater>,
    mut menu: ResMut<Menu>,
    mut round: ResMut<Round>,
    mut input: ResMut<Input>,
    mut canvas: ResMut<Canvas>,
    buttons: Res<ButtonInput<MouseButton>>,
    wheel: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    window: Single<&Window>,
) {
    let theater = &mut *theater;
    canvas.foot = 0.0;
    if let Some(path) = menu.library.wanted.take() {
        theater.loading = Some(std::thread::spawn(move || load(path)));
    }
    if let Some(done) = theater.loading.take_if(|l| l.is_finished()) {
        match done.join().unwrap_or_else(|_| Err("the rules can't play it any more".into())) {
            Ok(_) if menu.screen != Screen::Replays => {}
            Ok(reel) => {
                round.open_replay(&reel.replay.info.meta);
                let title = heading(&reel.replay.info);
                theater.show = Some(Show { reel, place: default(), title, speed: NORMAL, is_paused: false, is_dragged: false, mouse: None });
                // Not what was pressed for the list.
                input.presses.clear();
                menu.open(Screen::Watching);
            }
            Err(trouble) => menu.library.trouble = Some(trouble),
        }
    }
    if menu.screen != Screen::Watching {
        theater.show = None;
        return;
    }
    let Some(show) = &mut theater.show else { return };
    canvas.foot = FOOT;
    let presses = std::mem::take(&mut input.presses);
    if presses.iter().any(|(_, press)| *press == Press::Menu) {
        canvas.foot = 0.0;
        theater.show = None;
        round.leave();
        menu.open_replays_again();
        return;
    }
    for (_, press) in presses {
        show.press(&mut round, press);
    }

    // --- The mouse ---
    let at = window.physical_cursor_position().map(|p| canvas.point_at(p, window.physical_size().as_vec2()));
    show.mouse = at;
    if wheel.delta.y != 0.0 {
        show.press(&mut round, Press::Wheel(wheel.delta.y > 0.0));
    }
    let bar = bar(&canvas);
    if let Some(at) = at {
        if buttons.just_pressed(MouseButton::Left) {
            if bar.inflate(16.0).contains(at) {
                show.is_dragged = true;
            } else {
                show.press(&mut round, Press::Bomb);
            }
        }
        if show.is_dragged {
            let part = ((at.x - bar.min.x) / bar.width()).clamp(0.0, 1.0);
            let step = (part * show.reel.length() as f32) as i64;
            show.go_to(&mut round, step);
        }
    }
    if !buttons.pressed(MouseButton::Left) {
        show.is_dragged = false;
    }
}

/// Moves the round on.
pub fn play(mut theater: ResMut<Theater>, mut round: ResMut<Round>, time: Res<Time<Real>>) {
    let Some(show) = &mut theater.show else { return };
    let speed = SPEEDS[show.speed];
    if !show.is_paused && !show.is_dragged {
        // A frame that took long does not make it skip anything.
        let ms = time.delta_secs_f64().min(0.1) * 1000.0 * f64::from(speed);
        if !round.show(&show.reel, &mut show.place, ms) {
            show.is_paused = true;
        }
    }
    (round.paused, round.haste) = (show.is_paused || show.is_dragged, speed - 1.0);
}

fn ink(player: usize, info: &Info) -> Rgba {
    info.meta.players.get(player).map_or(WHITE, |p| COLOURS[usize::from(p.slot).min(COLOURS.len() - 1)])
}

/// A cross where somebody died.
fn cross(canvas: &mut Canvas, middle: Vec2, size: f32, colour: Rgba) {
    let plain = crate::canvas::Region { picture: crate::canvas::Picture::Plain, rect: None };
    for (thick, colour) in [(size * 0.42, [0.0, 0.0, 0.0, 1.0]), (size * 0.22, colour)] {
        for turn in [45.0, -45.0] {
            canvas.draw_turned(plain, middle.x - size / 2.0, middle.y - thick / 2.0, size, thick, turn, colour);
        }
    }
}

pub fn draw(theater: Res<Theater>, round: Res<Round>, mut canvas: ResMut<Canvas>, atlas: Res<Atlas>, fonts: Res<Fonts>) {
    let Some(show) = &theater.show else { return };
    let (canvas, font) = (&mut *canvas, &fonts.plain);
    let (bar, info, all) = (bar(canvas), &show.reel.replay.info, show.reel.length());
    let step = now(&round).max(0) as u32;
    let panel = panel(canvas);
    boxed(canvas, panel, [0.35, 0.36, 0.5, 0.95], [0.05, 0.05, 0.1, 0.92]);

    // --- The button and the speed ---
    let button = button(canvas);
    if show.is_paused {
        let plain = crate::canvas::Region { picture: crate::canvas::Picture::Plain, rect: None };
        // An arrow, made of ever shorter lines.
        for i in 0..20 {
            let part = i as f32 / 20.0;
            let height = 44.0 * (1.0 - part);
            canvas.draw(plain, button.min.x + 18.0 + 38.0 * part, button.center().y - height / 2.0, 2.6, height, WHITE);
        }
    } else {
        for x in [18.0, 40.0] {
            canvas.fill(button.min.x + x, button.center().y - 22.0, 13.0, 44.0, WHITE);
        }
    }
    let speed = SPEEDS[show.speed];
    let speed = if speed < 1.0 { format!("1/{}x", (1.0 / speed) as u32) } else { format!("{speed}x") };
    write(canvas, font, &speed, Vec2::new(panel.min.x + 100.0, 66.0), 0.56, if show.speed == NORMAL { WHITE } else { [1.0, 0.8, 0.35, 1.0] });
    write(canvas, font, &length(step), Vec2::new(bar.min.x - 96.0, 60.0), 0.48, WHITE);
    write(canvas, font, &length(all), Vec2::new(bar.max.x + 22.0, 60.0), 0.48, [0.7, 0.71, 0.78, 1.0]);

    // --- The bar, with everything worth seeing above it ---
    canvas.fill_round(bar, 9.0, [0.22, 0.23, 0.33, 1.0]);
    if let Some(from) = show.reel.differs_at {
        let from = along(bar, from.saturating_sub(2000), all);
        canvas.fill(from, bar.min.y + 6.0, bar.max.x - from, 6.0, [0.75, 0.3, 0.2, 0.9]);
    }
    let head = along(bar, step, all);
    canvas.fill_round(Rect::new(bar.min.x, bar.min.y, head.max(bar.min.x + 18.0), bar.max.y), 9.0, [0.95, 0.75, 0.25, 1.0]);
    let near = show.mouse.and_then(|at| {
        let is_near = |m: &&Moment| (along(bar, m.at, all) - at.x).abs() < 14.0;
        let gap = |m: &&Moment| (along(bar, m.at, all) - at.x).abs();
        show.reel.moments.iter().filter(is_near).filter(|_| panel.contains(at)).min_by(|a, b| gap(a).total_cmp(&gap(b)))
    });
    for moment in &show.reel.moments {
        let x = along(bar, moment.at, all);
        let is_near = near == Some(moment);
        let size = if is_near { 1.35 } else { 1.0 };
        let middle = Vec2::new(x, 80.0);
        let line = |canvas: &mut Canvas, colour: Rgba| canvas.fill(x - 1.5, bar.min.y, 3.0, 28.0, colour);
        match moment.event {
            Event::Death(i) => {
                line(canvas, ink(i, info));
                cross(canvas, middle, 24.0 * size, ink(i, info));
            }
            Event::Return(i) => {
                line(canvas, ink(i, info));
                let c = ink(i, info);
                canvas.fill(middle.x - 9.0 * size, middle.y - 2.5, 18.0 * size, 5.0, c);
                canvas.fill(middle.x - 2.5, middle.y - 9.0 * size, 5.0, 18.0 * size, c);
            }
            Event::Use(i, kind) => {
                line(canvas, ink(i, info));
                let side = 30.0 * size;
                canvas.fill_round(Rect::from_center_size(middle + Vec2::Y * 2.0, Vec2::splat(side + 6.0)), 5.0, ink(i, info));
                canvas.draw(atlas.frame("Items", item_frame(kind)), middle.x - side / 2.0, middle.y + 2.0 - side / 2.0, side, side, WHITE);
            }
            Event::Stage(n) => {
                line(canvas, WHITE);
                let text = (n + 1).to_string();
                canvas.fill_round(Rect::from_center_size(middle, Vec2::splat(26.0 * size)), 13.0, WHITE);
                font.draw_scaled(canvas, &text, middle.x - font.width(&text) * 0.2, middle.y + font.cap * 0.2, 0.4, [0.0, 0.0, 0.0, 1.0]);
            }
            Event::Win(who) => {
                let c = who.map_or([1.0, 0.85, 0.3, 1.0], |i| ink(i, info));
                line(canvas, c);
                let plain = crate::canvas::Region { picture: crate::canvas::Picture::Plain, rect: None };
                for turn in [0.0, 30.0, 60.0] {
                    let side = 17.0 * size;
                    canvas.draw_turned(plain, middle.x - side / 2.0, middle.y - side / 2.0, side, side, turn, c);
                }
            }
            Event::Loss => {
                line(canvas, [0.8, 0.3, 0.3, 1.0]);
                cross(canvas, middle, 26.0 * size, [0.8, 0.3, 0.3, 1.0]);
            }
        }
    }
    let knob = Rect::from_center_size(Vec2::new(head, bar.center().y), Vec2::new(12.0, 34.0));
    canvas.fill_round(knob.inflate(2.0), 6.0, [0.0, 0.0, 0.0, 1.0]);
    canvas.fill_round(knob, 6.0, WHITE);

    // --- What it is ---
    let top = 134.0;
    let differs = show.reel.differs_at.map(|at| format!("Recorded with older rules.  From about {} on it goes another way.", length(at.saturating_sub(2000))));
    let text = match (near, differs) {
        (Some(moment), _) => format!("{}   {}", length(moment.at), show.say(moment)),
        (None, Some(differs)) => differs,
        (None, None) => "Bomb: pause     Left, Right: 5 seconds     Up, Down: speed     Item: next event     Menu: back".into(),
    };
    write(canvas, font, &show.title, Vec2::new(panel.min.x + 20.0, top), 0.38, [0.78, 0.79, 0.87, 1.0]);
    let left = panel.max.x - 20.0 - font.width(&text) * 0.38;
    write(canvas, font, &text, Vec2::new(left, top), 0.38, if near.is_some() { WHITE } else { [0.62, 0.63, 0.72, 1.0] });
}

fn write(canvas: &mut Canvas, font: &Font, text: &str, at: Vec2, scale: f32, colour: Rgba) {
    font.draw_scaled(canvas, text, at.x, at.y, scale, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    use boomboom_replay::{Device, End, Meta, Player, Recorder, Role, Summary};
    use boomboom_rules::{Bots, Brain, Config, Level, PlayerInput, Skill, World};

    /// A round of two bots.
    fn record(folder: &Path, name: &str, seed: u64) -> World {
        let bots = Bots::default().with(0, Skill::Easy).with(1, Skill::Hard);
        let config = Config { level: Level::Temple, players: 2, smooth: true, bots, ..Config::default() };
        let player = |i: usize| Player { slot: 3 * i as u8, name: String::new(), mind: Mind::Computer(bots.skill(i).unwrap().name().into()), device: Device::None, is_remote: false };
        let meta = Meta {
            game: "test".into(),
            rules: 0,
            started: 1_800_000_000 + seed,
            utc_offset: 60,
            config,
            seed,
            is_random_level: false,
            role: Role::Local,
            extras: vec![("time_of_day".into(), "night".into())],
            players: (0..2).map(player).collect(),
        };
        let mut recorder = Recorder::new(folder.join("2027-01").join(name), &meta);
        let mut world = World::new(config, seed);
        let mut brains = [0, 1].map(|i| Brain::bot(seed + i as u64, bots.skill(i).unwrap()));
        while !world.is_over() && world.now < 60_000 {
            let mut inputs = [PlayerInput::default(); 8];
            (0..2).for_each(|i| inputs[i] = brains[i].play(&world, i));
            recorder.step(&inputs);
            world.step(&inputs);
        }
        let end = if world.is_over() { End::Decided } else { End::Stopped };
        recorder.finish(&Summary::of(&world, end)).unwrap().wait().unwrap();
        world
    }

    fn place(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("boomboom-theater-{}-{name}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn the_latest_recording_comes_first() {
        let folder = place("list");
        for (name, seed) in [("2027-01-15 10-00-00 a", 1), ("2027-01-15 12-00-00 b", 2)] {
            record(&folder, name, seed);
        }
        std::fs::write(folder.join("2027-01/2027-01-01 00-00-00 c.bbreplay"), "nonsense").unwrap();
        let mut library = Library::of(&folder);
        library.turn_to(0);
        assert_eq!((library.len(), library.pages()), (3, 1));
        let lines: Vec<_> = library.lines().collect();
        assert!(lines[0].1.contains("Easy bot, Hard bot"), "{lines:?}");
        assert!(lines[0].0.starts_with("2027-01-15  09:00   Temple"), "{lines:?}");
        assert_eq!(lines[2].1, "damaged");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_mouse_drags_the_bar_and_escape_leads_back() {
        let folder = place("mouse");
        record(&folder, "2027-01-15 10-00-00 a", 4);
        let mut library = Library::of(&folder);
        library.turn_to(0);
        library.choose(0);
        let mut app = App::new();
        app.init_resource::<Theater>().init_resource::<Menu>().init_resource::<Round>().init_resource::<Input>().init_resource::<Canvas>();
        app.init_resource::<ButtonInput<MouseButton>>().init_resource::<bevy::input::mouse::AccumulatedMouseScroll>();
        let mut window = Window::default();
        window.resolution.set_physical_resolution(1920, 1080);
        let window = app.world_mut().spawn(window).id();
        let mut menu = app.world_mut().resource_mut::<Menu>();
        (menu.library, menu.screen) = (library, Screen::Replays);
        app.add_systems(Update, control);
        while app.world().resource::<Menu>().screen == Screen::Replays {
            assert_eq!(app.world().resource::<Menu>().library.trouble, None);
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        app.update();
        let place = bar(app.world().resource());
        let point = |app: &mut App, part: f32| {
            let at = Vec2::new(place.min.x + place.width() * part, 1080.0 - place.center().y);
            app.world_mut().get_mut::<Window>(window).unwrap().set_physical_cursor_position(Some(at.as_dvec2()));
            app.update();
            let length = app.world().resource::<Theater>().show.as_ref().unwrap().reel.length();
            now(app.world().resource::<Round>()) as f32 / length as f32
        };
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        for part in [0.5, 0.9, 0.2] {
            let got = point(&mut app, part);
            assert!((got - part).abs() < 0.01, "{got} instead of {part}");
        }
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset(MouseButton::Left);
        point(&mut app, 0.2);
        let got = point(&mut app, 0.7);
        assert!((got - 0.2).abs() < 0.01, "nobody holds it any more: {got}");
        app.world_mut().resource_mut::<Input>().presses.push((crate::players::Hand::Desk, Press::Menu));
        app.update();
        assert_eq!(app.world().resource::<Menu>().screen, Screen::Replays);
        assert!(app.world().resource::<Round>().rules.is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn going_to_and_fro_gives_the_same_round() {
        let folder = place("show");
        let world = record(&folder, "2027-01-15 10-00-00 a", 3);
        let mut library = Library::of(&folder);
        library.turn_to(0);
        library.choose(0);
        let reel = load(library.wanted.take().unwrap()).unwrap();
        let mut round = Round::default();
        round.open_replay(&reel.replay.info.meta);
        assert_eq!((round.slots.clone(), round.name(3)), (vec![0, 3], "Hard bot".into()));
        let mut show = Show { reel, place: default(), title: String::new(), speed: NORMAL, is_paused: false, is_dragged: false, mouse: None };
        let (before, seed) = (round.number, round.seed());
        for press in [Press::Move(Dir::Right), Press::Move(Dir::Right), Press::Move(Dir::Left), Press::Move(Dir::Up)] {
            show.press(&mut round, press);
        }
        assert_eq!((now(&round), show.speed, round.number), (LEAP, NORMAL + 1, before + 3));
        // Whatever stands around the board is laid out by this, so that all of it stays where it is.
        assert_eq!(round.seed(), seed);
        while round.show(&show.reel, &mut show.place, 100.0) {}
        assert_eq!(round.rules.as_ref().unwrap().checksum(), world.checksum());
        // At the end, it starts over.
        show.press(&mut round, Press::Bomb);
        assert_eq!((now(&round), show.is_paused), (0, false));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
