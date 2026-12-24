//! `boomboom-replay FILE...`: says what is in recordings, and whether they still give the same round.

use boomboom_replay::{Device, End, Items, Mind, Replay, Role};
use std::{path::Path, process::ExitCode, time::Instant};

fn list(items: &Items) -> String {
    let texts: Vec<String> = items.iter().map(|(kind, n)| format!("{n} {kind:?}")).collect();
    if texts.is_empty() { "nothing".into() } else { texts.join(", ") }
}

fn show(path: &Path) -> bool {
    println!("{}", path.display());
    let replay = match Replay::read(path) {
        Ok(replay) => replay,
        Err(e) => {
            println!("  {e}");
            return false;
        }
    };
    let (m, c) = (&replay.info.meta, &replay.info.meta.config);
    let size = std::fs::metadata(path).map_or(0, |f| f.len());
    let role = match m.role {
        Role::Local => "at one computer",
        Role::Host => "over the network, recorded by the host",
        Role::Guest => "over the network, recorded by a guest",
    };
    println!("  {:?}{}, {} x {}, {} players, {role}", c.level, if m.is_random_level { " (random)" } else { "" }, c.width, c.height, c.players);
    let on: Vec<_> = boomboom_rules::Experiment::ALL.into_iter().filter(|e| c.experiments.has(*e)).map(|e| e.name()).collect();
    println!("  experiments: {}", if on.is_empty() { "none".into() } else { on.join(", ") });
    let rates: Vec<_> = c.rates.changes().map(|(what, rate)| format!("{} {rate}", what.key())).collect();
    println!("  item rates: {}", if rates.is_empty() { "as usual".into() } else { rates.join(", ") });
    println!("  veteran {}, smooth {}, seed {:#018x}, game {}, started {} s after 1970", c.veteran, c.smooth, m.seed, m.game, m.started);
    for (name, value) in &m.extras {
        println!("  {name}: {value}");
    }
    let end = match &replay.info.summary {
        None => "never finished".to_string(),
        Some(s) => match (s.end, s.winner) {
            (End::Decided, Some(w)) => format!("won by player {}", m.players.get(w as usize).map_or(0, |p| p.slot + 1)),
            (End::Decided, None) => match s.is_won {
                Some(true) => "won together".into(),
                Some(false) => "lost together".into(),
                None => "a tie".into(),
            },
            (End::Stopped, _) => "stopped early".into(),
            (End::Crashed, _) => "the game crashed".into(),
            (End::Lost, _) => "the connection was lost".into(),
        },
    };
    println!("  {:.1} s, {end}, {size} bytes", f64::from(replay.steps) / 200.0);
    for (i, p) in m.players.iter().enumerate() {
        let mind = if let Mind::Computer(name) = &p.mind { format!("computer {name}") } else { "human".into() };
        let device = match p.device {
            Device::Unknown => "unknown device",
            Device::Keyboard => "keyboard",
            Device::Gamepad => "gamepad",
            Device::None => "no device",
        };
        println!("  Player {} {}: {mind}, {device}, {}", p.slot + 1, p.name, if p.is_remote { "remote" } else { "local" });
        if let Some(r) = replay.info.summary.as_ref().and_then(|s| s.players.get(i)) {
            let died = r.died_at.map_or("lived".into(), |t| format!("died after {:.1} s", f64::from(t) / 200.0));
            println!("    {died}, {} bombs, picked up {}, used {}", r.bombs, list(&r.picked), list(&r.used));
        }
    }
    let start = Instant::now();
    match replay.check() {
        Ok(_) => println!("  Plays the same ({:.0} ms)", start.elapsed().as_secs_f64() * 1000.0),
        Err(at) => {
            println!("  Goes differently within {:.1} s", f64::from(at) / 200.0);
            return false;
        }
    }
    true
}

fn main() -> ExitCode {
    let files: Vec<_> = std::env::args_os().skip(1).collect();
    if files.is_empty() {
        println!("Usage: boomboom-replay FILE...");
        return ExitCode::FAILURE;
    }
    // All of them, even after a bad one.
    let good = files.iter().filter(|f| show(Path::new(f))).count();
    if good == files.len() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
