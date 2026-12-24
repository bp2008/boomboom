//! Records every round. What is in a recording, and how to read one, is in crates/replay.

use crate::{
    clock,
    conditions::Hour,
    crash,
    input::Input,
    menu::Menu,
    online::Online,
    players::Source,
    round::Round,
    settings::data_folder,
};
use bevy::prelude::*;
use boomboom_net::{self as net, NOBODY, THE_HOST};
use boomboom_replay::{Device, End, Finishing, Meta, Mind, Player, Recorder, Role, Summary, recover};
use boomboom_rules::Config;
use std::{path::PathBuf, sync::Mutex, time::Duration};

/// Seconds between writing what is new, to spare the disk.
const EVERY: f32 = 10.0;
/// How long a crash or closing the game may wait for the disk.
const PATIENCE: Duration = Duration::from_secs(2);

/// The one being made. Not a resource, as a crash has to get at it from anywhere.
static CURRENT: Mutex<Option<Recorder>> = Mutex::new(None);

/// What is known about [`CURRENT`].
#[derive(Resource, Default)]
pub struct Making {
    /// See [`Round::number`].
    round: u32,
    is_on: bool,
    is_smooth: bool,
    steps: u32,
    is_guest: bool,
    saved: f32,
    finishing: Vec<Finishing>,
}

fn folder() -> Option<PathBuf> {
    data_folder().map(|f| f.join("replays"))
}

/// The version of the game, with that of its source.
fn version() -> String {
    format!("{} ({})", env!("CARGO_PKG_VERSION"), env!("BOOMBOOM_COMMIT"))
}

/// To be called once, when the game starts.
pub fn begin() {
    crash::at_end(|| {
        // Not if the crash happened while this was in use.
        if let Ok(mut current) = CURRENT.try_lock()
            && let Some(recorder) = &mut *current
        {
            recorder.save_now(PATIENCE);
        }
    });
    let Some(folder) = folder().filter(|f| f.exists()) else { return };
    std::thread::spawn(move || match recover(&folder, net::version()) {
        Ok(0) => {}
        Ok(count) => info!("Finished {count} replays that were cut short"),
        Err(e) => warn!("Could not look through {}: {e}", folder.display()),
    });
}

/// Sorted by time, and with what people look for first.
fn name(config: &Config) -> PathBuf {
    let now = clock::now();
    let month = format!("{:04}-{:02}", now.year, now.month);
    PathBuf::from(month).join(format!("{} {} {} players", clock::stamp(), config.level.name(), config.players))
}

fn describe(round: &Round, input: &Input, online: &mut Online) -> Option<Meta> {
    let plan = round.plan.filter(|_| !round.is_replay)?;
    let own = |slot: usize| match input.sources[slot] {
        Some(Source::Pad(_)) => Device::Gamepad,
        Some(Source::Keys(_)) => Device::Keyboard,
        Some(Source::Bot(..)) => Device::None,
        None => Device::Unknown,
    };
    let (role, seats, you) = if let Some(host) = online.host() {
        (Role::Host, Some(*host.seats()), THE_HOST)
    } else if let Some(guest) = online.guest() {
        (Role::Guest, Some(*guest.seats()), guest.you())
    } else {
        (Role::Local, None, NOBODY)
    };
    let player = |(i, slot): (usize, &usize)| {
        let seat = seats.map(|s| s[*slot]);
        Player {
            slot: *slot as u8,
            name: round.names[*slot].to_string(),
            mind: plan.config.bots.skill(i).map_or(Mind::Human, |s| Mind::Computer(s.name().into())),
            device: seat.map_or_else(
                || own(*slot),
                |s| match s.device {
                    net::Device::Unknown => Device::Unknown,
                    net::Device::Keyboard => Device::Keyboard,
                    net::Device::Gamepad => Device::Gamepad,
                    net::Device::Bot => Device::None,
                },
            ),
            is_remote: seat.is_some_and(|s| s.owner != you),
        }
    };
    // Only what was chosen. The rest is up to whoever shows it.
    let looks = [("time_of_day", plan.conditions.hour.key()), ("weather", plan.conditions.weather.key())];
    let extras = looks.into_iter().filter(|l| l.1 != Hour::default().key()).map(|(name, value)| (name.into(), value.into())).collect();
    Some(Meta {
        game: version(),
        rules: net::version(),
        started: clock::since_1970(),
        utc_offset: clock::offset_minutes(),
        config: plan.config,
        seed: plan.seed,
        is_random_level: plan.is_random,
        role,
        extras,
        players: round.slots.iter().enumerate().map(player).collect(),
    })
}

/// Goes after the round has moved on.
pub fn follow(mut making: ResMut<Making>, round: Res<Round>, input: Res<Input>, menu: Res<Menu>, mut online: ResMut<Online>, time: Res<Time<Real>>) {
    let making = &mut *making;
    let Ok(mut current) = CURRENT.lock() else { return };
    for i in (0..making.finishing.len()).rev() {
        if making.finishing[i].is_done() {
            report(making.finishing.swap_remove(i));
        }
    }

    let is_new = round.rules.is_some() && round.number != making.round;
    // It was left before it was decided, one way or another.
    if making.is_on && (is_new || round.rules.is_none()) {
        let end = if making.is_guest && menu.party.trouble.is_some() { End::Lost } else { End::Stopped };
        making.is_on = false;
        let summary = match round.left.as_ref().filter(|w| !making.is_guest && !is_new && boomboom_replay::steps_of(w) == making.steps) {
            Some(world) => Summary::of(world, if world.is_over() { End::Decided } else { end }),
            // Guests show more than what is certain, so that does not count.
            None => Summary { steps: making.steps, end, ..default() },
        };
        making.finishing.extend(current.take().and_then(|r| r.finish(&summary)));
    }
    if is_new {
        making.round = round.number;
        let meta = describe(&round, &input, &mut online);
        *current = folder().zip(meta).map(|(folder, meta)| Recorder::new(folder.join(name(&meta.config)), &meta));
        making.is_on = current.is_some();
        making.is_smooth = round.plan.is_some_and(|p| p.config.smooth);
        making.is_guest = online.guest().is_some();
        (making.steps, making.saved) = (0, time.elapsed_secs());
    }

    if let (Some(recorder), Some(shown)) = (&mut *current, &round.rules) {
        let certain = online.guest().and_then(|g| g.game()).map(|g| g.certain());
        let world = certain.unwrap_or(shown);
        if !making.is_guest && world.is_smooth() != making.is_smooth {
            making.is_smooth = !making.is_smooth;
            recorder.set_smooth(making.is_smooth);
        }
        round.steps.iter().for_each(|inputs| recorder.step(inputs));
        making.steps += round.steps.len() as u32;
        if round.is_decided() {
            making.finishing.extend(current.take().and_then(|r| r.finish(&Summary::of(world, End::Decided))));
            making.is_on = false;
        } else if time.elapsed_secs() - making.saved > EVERY {
            making.saved = time.elapsed_secs();
            recorder.save(Some(world.checksum()));
        }
    }
}

/// The game is being closed.
pub fn quit(mut making: ResMut<Making>, round: Res<Round>, mut online: ResMut<Online>, mut exit: MessageReader<AppExit>) {
    if exit.read().count() == 0 {
        return;
    }
    if let (Ok(mut current), Some(shown)) = (CURRENT.lock(), &round.rules)
        && let Some(recorder) = current.take()
    {
        let certain = online.guest().and_then(|g| g.game()).map(|g| g.certain());
        let end = if round.is_over() { End::Decided } else { End::Stopped };
        making.finishing.extend(recorder.finish(&Summary::of(certain.unwrap_or(shown), end)));
    }
    std::mem::take(&mut making.finishing).into_iter().for_each(report);
}

fn report(done: Finishing) {
    match done.wait() {
        Ok(path) => info!("Recorded {}", path.display()),
        Err(e) => error!("Could not record the round: {e}"),
    }
}
