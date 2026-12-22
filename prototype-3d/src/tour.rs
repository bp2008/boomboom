//! Command line, plus the unattended benchmark and screenshot runs.

use crate::{Look, Mode, gpu_ms, world::Board};
use bevy::{
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::WindowSurfaceColorSpaces,
};

#[derive(Resource, Clone)]
pub struct Args {
    pub windowed: bool,
    pub size: (u32, u32),
    pub start_mode: Mode,
    pub no_hdr: bool,
    pub no_hud: bool,
    pub close_up: bool,
    pub modes: Vec<Mode>,
    pub bench: Option<f32>,
    pub shots: bool,
    pub no_fire_shadows: bool,
}

impl Args {
    pub fn automated(&self) -> bool {
        self.bench.is_some() || self.shots
    }

    pub fn parse() -> Self {
        let mut a = Args {
            windowed: false,
            size: (1920, 810),
            start_mode: Mode::RtPerformance,
            no_hdr: false,
            no_hud: false,
            close_up: false,
            modes: Mode::ALL.map(|m| m.1).to_vec(),
            bench: None,
            shots: false,
            no_fire_shadows: false,
        };
        let mut it = std::env::args().skip(1);
        let usage = "Options: --windowed --size WxH --modes 1,3,5 --bench SECONDS --shots --close-up --no-fire-shadows --no-hdr --no-hud";
        while let Some(arg) = it.next() {
            let mut value = || it.next().unwrap_or_else(|| panic!("{arg} needs a value. {usage}"));
            match arg.as_str() {
                "--windowed" => a.windowed = true,
                "--size" => {
                    let v = value();
                    let (w, h) = v.split_once('x').expect("size looks like 1920x1080");
                    a.size = (w.parse().unwrap(), h.parse().unwrap());
                }
                "--modes" => a.modes = value().split(',').map(|n| Mode::ALL[n.parse::<usize>().unwrap() - 1].1).collect(),
                "--bench" => a.bench = Some(value().parse().unwrap()),
                "--shots" => a.shots = true,
                "--no-fire-shadows" => a.no_fire_shadows = true,
                "--close-up" => a.close_up = true,
                "--no-hdr" => a.no_hdr = true,
                "--no-hud" => a.no_hud = true,
                _ => panic!("Unknown option {arg}. {usage}"),
            }
        }
        if a.automated() {
            a.start_mode = a.modes[0];
        }
        if a.shots {
            a.no_hdr = true; // screenshots are ordinary sRGB files
        }
        a
    }
}

#[derive(Default)]
pub struct Progress {
    step: usize,
    since: f32,
    frames: Vec<f32>,
    shot_at: Option<f32>,
}

const WARM_UP: f32 = 2.5;

pub fn run(
    args: Res<Args>,
    time: Res<Time<Real>>,
    game_time: Res<Time>,
    board: Res<Board>,
    look: Res<Look>,
    window: Single<(&Window, Option<&WindowSurfaceColorSpaces>)>,
    diagnostics: Res<DiagnosticsStore>,
    mut mode: ResMut<Mode>,
    mut p: Local<Progress>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    if !args.automated() {
        return;
    }
    p.since += time.delta_secs();
    // The first mode also pays for start-up and shader compilation.
    let warm = if p.step == 0 { WARM_UP + 5.0 } else { WARM_UP };
    if p.since < warm {
        return;
    }
    let mut done = false;
    if let Some(seconds) = args.bench {
        let dt = time.delta_secs() * 1000.0;
        p.frames.push(dt);
        if p.since > warm + seconds {
            let mut f = std::mem::take(&mut p.frames);
            f.sort_by(f32::total_cmp);
            let avg = f.iter().sum::<f32>() / f.len() as f32;
            let at = |q: f32| f[((f.len() - 1) as f32 * q) as usize];
            println!(
                "BENCH {:<42} {}x{} output={:?} avg {:.2} ms ({:.0} fps)  median {:.2}  p99 {:.2}  max {:.2}",
                mode.label(), window.0.physical_width(), window.0.physical_height(), window.1.map(|w| w.resolved), avg, 1000.0 / avg, at(0.5), at(0.99), at(1.0)
            );
            let mut gpu = gpu_ms(&diagnostics);
            gpu.retain(|g| g.1 > 0.02);
            gpu.sort_by(|a, b| b.1.total_cmp(&a.1));
            println!("  GPU: {}", gpu.iter().map(|(n, v)| format!("{n} {v:.2}")).collect::<Vec<_>>().join(", "));
            done = true;
        }
    } else {
        // Catch an explosion just after it peaks.
        let age = game_time.elapsed_secs() - board.last_blast;
        match p.shot_at {
            None if (0.09..0.15).contains(&age) || p.since > warm + 12.0 => {
                std::fs::create_dir_all("captures").ok();
                let n = Mode::ALL.iter().position(|m| m.1 == *mode).unwrap() + 1;
                let view = if look.close_up { "close" } else { "board" };
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("captures/mode{n}-{view}.png")));
                p.shot_at = Some(p.since);
            }
            Some(t) if p.since > t + 1.0 => done = true,
            _ => {}
        }
    }
    if done {
        *p = Progress { step: p.step + 1, ..default() };
        match args.modes.get(p.step) {
            Some(m) => *mode = *m,
            None => {
                exit.write(AppExit::Success);
            }
        }
    }
}
