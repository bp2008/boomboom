//! Records rounds, and plays them again.

use boomboom_replay::*;
use boomboom_rules::{Config, Dir, Level, PlayerInput, Rng, World, most_players};
use std::path::PathBuf;

fn meta(config: Config, seed: u64) -> Meta {
    let player = |i: usize| Player {
        slot: i as u8 * 2 % 7,
        name: ["", "Brian", "Zoë"][i % 3].into(),
        mind: if i == 3 { Mind::Computer("test".into()) } else { Mind::Human },
        device: [Device::Keyboard, Device::Gamepad, Device::Unknown, Device::None][i % 4],
        is_remote: i % 2 == 1,
    };
    Meta {
        game: "2.0.0 (test)".into(),
        rules: 0x1234_5678_9abc_def0,
        started: 1_798_000_000,
        utc_offset: -420,
        config,
        seed,
        is_random_level: seed % 2 == 0,
        role: Role::Host,
        extras: vec![("time of day".into(), "night".into())],
        players: (0..config.players).map(player).collect(),
    }
}

/// Moves like people do: sticks travel for a while and then stay, once per frame. Keys are held for a while.
struct Person {
    has_stick: bool,
    goal: (i32, i32),
    at: (i32, i32),
    left: i32,
    input: PlayerInput,
}

impl Person {
    fn step(&mut self, rng: &mut Rng, step: u32) -> PlayerInput {
        self.input = PlayerInput { tapped: None, bomb: false, use_item: false, ..self.input };
        // Only when a frame is drawn, 60 times a second.
        if step * 3 % 10 >= 3 {
            return self.input;
        }
        self.left -= 1;
        if self.left < 0 {
            self.left = 8 + rng.below(50) as i32;
            let dir = rng.below(6) as usize;
            if self.has_stick {
                let wobble = rng.below(25) as i32 - 12;
                self.goal = [(0, 0), (0, 0), (wobble, 115), (wobble, -115), (-115, wobble), (115, wobble)][dir];
            } else {
                self.input.held = std::array::from_fn(|i| i == dir);
                self.input.tapped = Dir::ALL.get(dir).copied();
            }
        }
        if self.has_stick {
            let toward = |at: i32, goal: i32| at + (goal - at).clamp(-35, 35);
            self.at = (toward(self.at.0, self.goal.0), toward(self.at.1, self.goal.1));
            let shown = |v: i32| if v.abs() > 20 { v.clamp(-100, 100) as i8 } else { 0 };
            (self.input.stick_x, self.input.stick_y) = (shown(self.at.0), shown(self.at.1));
        }
        self.input.bomb = rng.below(70) == 0;
        self.input.use_item = rng.below(150) == 0;
        self.input.use_held = rng.below(4) == 0 && self.input.use_item || (self.input.use_held && rng.below(10) != 0);
        self.input
    }
}

fn people(count: usize) -> Vec<Person> {
    (0..count).map(|i| Person { has_stick: i % 3 != 0, goal: (0, 0), at: (0, 0), left: 0, input: PlayerInput::default() }).collect()
}

fn place(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("boomboom-replays-{}-{name}", std::process::id()));
    _ = std::fs::remove_dir_all(&folder);
    folder
}

/// Plays a round of so many steps, and records it. With `finish`, to the end.
fn record(folder: &std::path::Path, config: Config, seed: u64, steps: u32, finish: bool) -> (Meta, World, PathBuf) {
    let meta = meta(config, seed);
    let mut recorder = Recorder::new(folder.join("2026-12").join(format!("round {seed}")), &meta);
    let mut world = World::new(config, seed);
    let mut rng = Rng::new(!seed);
    let mut everybody = people(config.players);
    for step in 0..steps {
        if step == steps / 3 && seed % 3 == 0 {
            recorder.set_smooth(!config.smooth);
            world.set_smooth(!config.smooth);
        }
        let mut inputs = Inputs::default();
        for (input, person) in inputs.iter_mut().zip(&mut everybody) {
            *input = person.step(&mut rng, step);
        }
        world.step(&inputs);
        recorder.step(&inputs);
        if step % 2000 == 1999 {
            recorder.save(Some(world.checksum()).filter(|_| step % 4000 == 1999));
        }
    }
    let path = if finish {
        recorder.finish(&Summary::of(&world, if world.is_over() { End::Decided } else { End::Stopped })).unwrap().wait().unwrap()
    } else {
        recorder.save_now(std::time::Duration::from_secs(9));
        // It never comes to an end, but the thread does.
        drop(recorder);
        folder.join("2026-12").join(format!("round {seed}.bbpart"))
    };
    (meta, world, path)
}

#[test]
fn rounds_come_out_the_same() {
    let folder = place("same");
    let mut rng = Rng::new(3);
    let (mut bytes, mut minutes) = (0, 0.0);
    for seed in 1..=40 {
        let (width, height) = [(21, 11), (13, 7), (35, 19), (9, 7)][seed as usize % 4];
        let players = 2 + rng.below(most_players(width, height).min(8) as u32 - 1) as usize;
        let config = Config { level: Level::ALL[seed as usize % 7], players, width, height, veteran: seed % 5 == 0, smooth: seed % 2 == 0 };
        let steps = 500 + rng.below(20_000);
        let (meta, world, path) = record(&folder, config, seed, steps, true);
        let replay = Replay::read(&path).unwrap();
        assert_eq!((&replay.info.meta, replay.steps), (&meta, steps));
        assert_eq!(replay.info.summary.as_ref().unwrap().steps, steps);
        assert_eq!(Info::read(&path).unwrap(), replay.info);
        assert_eq!(replay.check().unwrap(), world, "seed {seed}");
        bytes += std::fs::metadata(&path).unwrap().len();
        minutes += f64::from(steps) * players as f64 / 200.0 / 60.0;
    }
    let per_minute = bytes as f64 / minutes;
    println!("{per_minute:.0} bytes per player and minute");
    // Every step in full would be 48000.
    assert!(per_minute < 2500.0, "{per_minute}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn crashes_only_cost_the_last_seconds() {
    let folder = place("crash");
    let config = Config { level: Level::Snow, players: 4, width: 21, height: 11, veteran: false, smooth: true };
    let (_, _, path) = record(&folder, config, 5, 7000, false);
    let whole = loop {
        match std::fs::read(&path) {
            Ok(bytes) => break bytes,
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(5)),
        }
    };
    assert_eq!(Info::read(&path).unwrap().summary, None);
    let folder = folder.join("later");
    std::fs::create_dir_all(&folder).unwrap();
    // As it would be found after the crash, when nobody has a hand on it any more. The last piece was only half written.
    let path = folder.join("round.bbpart");
    std::fs::write(&path, &whole[..whole.len() - 50]).unwrap();
    std::fs::write(folder.join("nonsense.bbpart"), b"BMBPLAY").unwrap();
    assert_eq!(recover(&folder, 0x1234_5678_9abc_def0).unwrap(), 1);
    let replay = Replay::read(&path.with_extension(EXTENSION)).unwrap();
    let summary = replay.info.summary.clone().unwrap();
    assert_eq!((replay.steps, summary.steps, summary.end, summary.players.len()), (6000, 6000, End::Crashed, 4));
    assert!(replay.check().is_ok());
    assert_eq!(recover(&folder, 0).unwrap(), 0);
}

#[test]
fn a_recording_in_progress_is_left_alone() {
    let folder = place("busy");
    let config = Config { level: Level::Snow, players: 2, width: 21, height: 11, veteran: false, smooth: true };
    let mut recorder = Recorder::new(folder.join("now"), &meta(config, 9));
    recorder.save(None);
    assert!(!folder.exists(), "nothing has happened yet");
    let mut world = World::new(config, 9);
    for _ in 0..50 {
        world.step(&[]);
        recorder.step(&Inputs::default());
    }
    recorder.save_now(std::time::Duration::from_secs(9));
    assert_eq!(recover(&folder, 0).unwrap(), 0);
    let path = recorder.finish(&Summary::of(&world, End::Stopped)).unwrap().wait().unwrap();
    assert_eq!(Replay::read(&path).unwrap().check().unwrap(), world);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn nothing_is_overwritten() {
    let folder = place("twice");
    let config = Config { level: Level::Snow, players: 2, width: 13, height: 7, veteran: false, smooth: true };
    let mut recorders: Vec<Recorder> = (0..3).map(|seed| Recorder::new(folder.join("same"), &meta(config, seed))).collect();
    let world = World::new(config, 0);
    for recorder in &mut recorders {
        recorder.step(&Inputs::default());
        recorder.save_now(std::time::Duration::from_secs(9));
    }
    for (i, recorder) in recorders.into_iter().enumerate() {
        let path = recorder.finish(&Summary::of(&world, End::Stopped)).unwrap().wait().unwrap();
        assert_eq!(path.file_name().unwrap().to_str(), Some(["same.bbreplay", "same.2.bbreplay", "same.3.bbreplay"][i]));
        assert_eq!(Info::read(&path).unwrap().meta.seed, i as u64);
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn damage_does_no_harm() {
    let folder = place("damage");
    let config = Config { level: Level::Snow, players: 3, width: 13, height: 7, veteran: false, smooth: true };
    let (_, _, path) = record(&folder, config, 6, 5000, true);
    let whole = std::fs::read(&path).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    let mut rng = Rng::new(1);
    for _ in 0..500 {
        let mut bytes = whole.clone();
        for _ in 0..1 + rng.below(3) {
            let at = rng.below(bytes.len() as u32) as usize;
            bytes[at] = rng.next_u32() as u8;
        }
        bytes.truncate(rng.below(bytes.len() as u32 * 3) as usize);
        if let Ok(replay) = Replay::parse(&bytes) {
            assert!(replay.steps <= 5000);
        }
    }
    assert!(matches!(Replay::parse(b"hello"), Err(Trouble::NotAReplay)));
    assert!(matches!(Replay::parse(b"BMBPLAY\xff"), Err(Trouble::TooNew)));
}

/// Files last longer than programs, so these numbers may never change.
#[test]
fn numbers_in_files_stay_what_they_are() {
    let names: Vec<String> = boomboom_rules::ItemKind::ALL.iter().enumerate().map(|(i, k)| format!("{}{k:?}", if *k as usize == i { "" } else { "wrong " })).collect();
    assert_eq!(
        names.join(" "),
        "None Detonator Flamethrower Heatseeker Hammer ShortFuse RandomFuse Bomb Power Foot HealthMedicine DoubleHealthMedicine Rollerskates \
         LineBomb Disease AngelOfDeath Laser Pizza HolyChalice Teleporter AutoHammer Popsicle TwinPop Earthquake SwapPortal Banana"
    );
    let levels: Vec<String> = Level::ALL.iter().map(|l| format!("{} {l:?}", *l as u8)).collect();
    assert_eq!(levels.join(", "), "0 Forest, 1 Desert, 2 Wasteland, 3 Temple, 4 Retro, 5 Snow, 6 BoomBoom");
}
