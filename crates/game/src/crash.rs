//! What the game leaves behind when it crashes: a log of every session, and a report in a window.
//!
//! Three things can end the game early. A panic is a mistake in the game or its libraries. A hard
//! error comes from Windows, usually by way of a driver. And graphics errors only make Bevy quit
//! without a word. All of them end up in [`report`], which writes a text file and starts this program
//! once more to show it, as a crashed program can no longer be trusted with a window.

#[cfg(windows)]
mod windows;

use crate::{
    clock,
    input::Input,
    menu::Menu,
    players::Sources,
    round::{Plan, Round},
    settings::{Display, Quality, Settings, data_folder},
};
use bevy::{
    log::{
        BoxedLayer,
        tracing_subscriber::fmt::{Layer, MakeWriter},
    },
    prelude::*,
    render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy},
};
#[cfg(windows)]
use boomboom_symbols::Symbols;
use std::{
    fmt::Write as _,
    fs::{self, File},
    io::{self, Write as _},
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Logs and reports of this many sessions are kept.
const KEPT: usize = 20;
/// More graphics errors than this within [`SPELL`] are not going to go away.
const FEW: usize = 5;
const SPELL: Duration = Duration::from_secs(10);

// --- The log -------------------------------------------------------------------------------------

static LOG: OnceLock<(PathBuf, File)> = OnceLock::new();

struct Log;

impl<'a> MakeWriter<'a> for Log {
    type Writer = Box<dyn io::Write + 'a>;
    fn make_writer(&'a self) -> Self::Writer {
        // Straight to the file. There are few lines, and the last ones matter most.
        LOG.get().map_or_else(|| Box::new(io::sink()) as Self::Writer, |(_, file)| Box::new(file))
    }
}

/// Writes everything Bevy and the game have to say to a file as well.
pub fn log(_: &mut App) -> Option<BoxedLayer> {
    Some(Box::new(Layer::default().with_ansi(false).with_writer(Log)))
}

fn folder() -> Option<PathBuf> {
    data_folder().map(|f| f.join("logs"))
}

fn begin_log() -> io::Result<()> {
    let folder = folder().ok_or_else(|| io::Error::other("no folder"))?;
    fs::create_dir_all(&folder)?;
    let mut old: Vec<PathBuf> = fs::read_dir(&folder)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "txt")).collect();
    // Their names start with the time.
    old.sort();
    for file in old.iter().rev().skip(KEPT) {
        _ = fs::remove_file(file);
    }
    let path = folder.join(format!("{} log {}.txt", clock::stamp(), std::process::id()));
    let mut file = File::create(&path)?;
    writeln!(file, "{}", about())?;
    _ = LOG.set((path, file));
    Ok(())
}

fn about() -> String {
    let kind = if cfg!(feature = "capture") { ", test build" } else { "" };
    format!("BoomBoom {} ({}{kind}) on {}", env!("CARGO_PKG_VERSION"), env!("BOOMBOOM_COMMIT"), system())
}

fn system() -> String {
    #[cfg(windows)]
    return windows::version();
    #[cfg(not(windows))]
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

// --- What the game was doing -----------------------------------------------------------------------

#[derive(Clone)]
struct Doing {
    screen: String,
    round: Option<(Plan, i64)>,
    sources: Sources,
    is_online: bool,
    look: (bool, Quality, bool, Display),
    window: (u32, u32),
}

static DOING: Mutex<Option<Doing>> = Mutex::new(None);

/// Remembers what is going on, every frame.
pub fn watch(menu: Res<Menu>, round: Res<Round>, input: Res<Input>, settings: Res<Settings>, window: Single<&Window>, mut screen: Local<(Option<crate::menu::Screen>, String)>) {
    if screen.0 != Some(menu.screen) {
        *screen = (Some(menu.screen), format!("{:?}", menu.screen));
    }
    let Ok(mut doing) = DOING.try_lock() else { return };
    let text = match doing.take() {
        Some(doing) if doing.screen == screen.1 => doing.screen,
        _ => screen.1.clone(),
    };
    *doing = Some(Doing {
        screen: text,
        round: round.rules.as_ref().zip(round.plan).map(|(rules, plan)| (plan, rules.now)),
        sources: input.sources,
        is_online: menu.party.is_online(),
        look: (settings.scene, settings.quality, settings.hdr, settings.display),
        window: (window.physical_width(), window.physical_height()),
    });
}

impl std::fmt::Display for Doing {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (scene, quality, hdr, display) = self.look;
        let look = if scene { format!("3D, {quality:?} quality") } else { "classic".into() };
        writeln!(f, "Screen:   {}", self.screen)?;
        writeln!(f, "Look:     {look}, HDR {}, {} of {} x {}", if hdr { "allowed" } else { "off" }, display.name(), self.window.0, self.window.1)?;
        let sources: Vec<_> = self.sources.iter().enumerate().filter_map(|(i, s)| s.map(|s| format!("{} {}", i + 1, s.name()))).collect();
        writeln!(f, "Players:  {}{}", if sources.is_empty() { "none here".into() } else { sources.join(", ") }, if self.is_online { ", online" } else { "" })?;
        match &self.round {
            Some((plan, now)) => writeln!(f, "Round:    {:?}, {:?}, seed {:#018x}, {:.3} s in", plan.config, plan.conditions, plan.seed, *now as f64 / 1000.0),
            None => writeln!(f, "Round:    none"),
        }
    }
}

// --- The report ------------------------------------------------------------------------------------

/// Called when the game is about to end, for whatever must not get lost.
static AT_END: Mutex<Vec<fn()>> = Mutex::new(vec![]);

pub fn at_end(save: fn()) {
    if let Ok(mut list) = AT_END.lock() {
        list.push(save);
    }
}

/// One place on the way to the crash: where in memory, in which file, how far from its start.
#[cfg(windows)]
struct Frame {
    module: String,
    offset: usize,
    is_own: bool,
}

#[cfg(windows)]
fn describe(frames: &[Frame]) -> String {
    let symbols = std::env::current_exe().ok().and_then(|exe| Symbols::read(&exe));
    let mut text = String::new();
    for (i, frame) in frames.iter().enumerate() {
        let name = symbols.as_ref().filter(|_| frame.is_own).and_then(|s| s.find(frame.offset as u32));
        _ = write!(text, "{i:3}  {}+{:#x}", frame.module, frame.offset);
        if let Some((name, into)) = name {
            _ = write!(text, "  {name} +{into:#x}");
        }
        text.push('\n');
    }
    text
}

/// Keeps the name of the user's own folder out of something they may show to others.
fn without_home(text: String) -> String {
    let home = ["USERPROFILE", "HOME"].into_iter().find_map(|v| std::env::var(v).ok().filter(|h| h.len() > 3));
    home.map_or(text.clone(), |home| {
        let doubled = home.replace('\\', "\\\\");
        text.replace(&doubled, "~").replace(&home, "~")
    })
}

/// All of a log if it is short, otherwise the start, which tells about the computer, and the end.
fn shorten(log: &str) -> String {
    let lines: Vec<&str> = log.lines().collect();
    if lines.len() <= 160 {
        return lines.join("\n");
    }
    let (start, end) = (&lines[..40], &lines[lines.len() - 120..]);
    format!("{}\n... {} lines left out ...\n{}", start.join("\n"), lines.len() - 160, end.join("\n"))
}

fn write_report(what: &str, trace: &str) -> String {
    let mut text = format!("{}\nCrashed at {}\n\n{what}\n", about(), clock::readable());
    if let Ok(doing) = DOING.try_lock()
        && let Some(doing) = &*doing
    {
        _ = write!(text, "\n--- What the game was doing ---\n{doing}");
    }
    if !trace.is_empty() {
        _ = write!(text, "\n--- How it got there, newest first ---\n{}\n", trace.trim_end());
    }
    if let Some((path, _)) = LOG.get() {
        let log = fs::read(path).unwrap_or_default();
        _ = write!(text, "\n--- Log ---\n{}\n", shorten(&String::from_utf8_lossy(&log)));
    }
    without_home(text)
}

/// Only the first crash counts. The rest are its consequences.
fn is_first() -> bool {
    static CRASHED: AtomicBool = AtomicBool::new(false);
    !CRASHED.swap(true, Ordering::SeqCst)
}

/// Saves a report and shows it. The game should end right after.
fn report(what: &str, trace: &str) {
    // Whatever goes wrong from here on must not keep the rest from happening.
    let saves = AT_END.try_lock().map(|l| l.clone()).unwrap_or_default();
    for save in saves {
        _ = std::panic::catch_unwind(save);
    }
    let text = write_report(what, trace);
    eprintln!("{text}");
    let folder = folder().filter(|f| fs::create_dir_all(f).is_ok()).unwrap_or_else(std::env::temp_dir);
    let path = folder.join(format!("{} crash {}.txt", clock::stamp(), std::process::id()));
    let is_saved = fs::write(&path, text.replace('\n', "\r\n")).is_ok();
    let is_wanted = !cfg!(feature = "capture") || std::env::var_os("BOOMBOOM_SHOW_CRASH").is_some();
    if let Ok(exe) = std::env::current_exe().map_err(|_| ())
        && is_saved
        && is_wanted
        && cfg!(windows)
    {
        _ = std::process::Command::new(exe).arg("--crash-report").arg(&path).spawn();
    }
}

fn die() -> ! {
    #[cfg(windows)]
    windows::end();
    #[cfg(not(windows))]
    std::process::abort()
}

/// Shows a report if this program was started for that. Otherwise gets ready for the game to crash.
/// Returns whether to go on.
pub fn prepare() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|a| a == "--crash-report") {
        #[cfg(windows)]
        if let Some(path) = args.next() {
            windows::show(std::path::Path::new(&path));
        }
        return false;
    }
    if let Err(e) = begin_log() {
        eprintln!("There will be no log: {e}");
    }
    std::panic::set_hook(Box::new(|info| {
        if !is_first() {
            // Another thread is already reporting. This one would end the game before it is done.
            std::thread::sleep(Duration::from_secs(30));
            die();
        }
        let thread = std::thread::current().name().unwrap_or("without a name").to_string();
        let place = info.location().map_or(String::new(), |l| format!("\nin {}:{}:{}", l.file(), l.line(), l.column()));
        let message = info.payload_as_str().unwrap_or("no message");
        report(&format!("Panic on thread \"{thread}\": {message}{place}"), &trace());
        die();
    }));
    #[cfg(windows)]
    windows::catch_hard_errors();
    // Before there is a window. The rest of these tests is in [`test`].
    if std::env::args().skip(1).eq(["--test-crash", "early"]) {
        panic!("This is only a test");
    }
    true
}

/// The calls that led here.
fn trace() -> String {
    #[cfg(windows)]
    {
        let own = describe(&windows::frames());
        if std::env::current_exe().is_ok_and(|exe| Symbols::read(&exe).is_some()) {
            return own;
        }
    }
    // While developing there are files with more detail.
    std::backtrace::Backtrace::force_capture().to_string()
}

// --- Graphics errors -------------------------------------------------------------------------------

/// Bevy quits at the first graphics error. Most only spoil a frame, so the game carries on unless they
/// keep coming. The device itself does not come back.
pub fn graphics_errors() -> RenderErrorHandler {
    RenderErrorHandler(|error: &RenderError, _, _| {
        static RECENT: Mutex<Vec<Instant>> = Mutex::new(vec![]);
        let Ok(mut recent) = RECENT.lock() else { return RenderErrorPolicy::StopRendering };
        recent.retain(|t| t.elapsed() < SPELL);
        recent.push(Instant::now());
        let kind = format!("{:?}", error.ty);
        if kind == "Validation" && recent.len() <= FEW {
            error!("Carrying on after a graphics error, {} of {FEW}", recent.len());
            return RenderErrorPolicy::Ignore;
        }
        drop(recent);
        fail(&format!("Graphics error ({kind}): {}", error.description));
    })
}

/// Ends the game with a report, for errors that are nobody's panic.
fn fail(what: &str) -> ! {
    if is_first() {
        report(what, "");
    }
    die()
}

/// The game ended. If it was not because somebody wanted it to, say so.
pub fn finish(exit: AppExit) {
    match exit {
        AppExit::Success => info!("Closed as usual"),
        AppExit::Error(code) => fail(&format!("The game stopped by itself, with code {code}. The end of the log may say why.")),
    }
}

/// `--test-crash early|panic|thread|memory|stack|graphics|exit`: to see whether all of this works.
pub fn test(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    let Some(kind) = args.iter().position(|a| a == "--test-crash").and_then(|i| args.get(i + 1)).cloned() else { return };
    app.add_systems(Update, move |time: Res<Time<Real>>, device: Res<bevy::render::renderer::RenderDevice>, mut exit: MessageWriter<AppExit>| {
        if time.elapsed_secs() < 2.0 {
            return;
        }
        match kind.as_str() {
            "panic" => panic!("This is only a test"),
            "thread" => _ = std::thread::Builder::new().name("test".into()).spawn(|| panic!("This is only a test")),
            #[cfg(windows)]
            "memory" => windows::touch_nothing(),
            "stack" => _ = deeper(1),
            "graphics" => {
                // Larger than any graphics card allows.
                device.create_buffer(&bevy::render::render_resource::BufferDescriptor {
                    label: Some("test"),
                    size: u64::MAX / 2,
                    usage: bevy::render::render_resource::BufferUsages::UNIFORM,
                    mapped_at_creation: false,
                });
            }
            _ => _ = exit.write(AppExit::error()),
        }
    });
}

#[allow(unconditional_recursion)]
#[inline(never)]
fn deeper(n: u64) -> u64 {
    let room = std::hint::black_box([n; 64]);
    deeper(n + 1) + room[n as usize % 64]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_logs_keep_both_ends() {
        let log: String = (0..1000).map(|i| format!("line {i}\n")).collect();
        let short = shorten(&log);
        assert!(short.starts_with("line 0\n") && short.ends_with("line 999") && short.contains("840 lines left out"));
        assert_eq!(shorten("a\nb\n"), "a\nb");
    }

    #[test]
    fn a_report_says_what_the_game_was_doing() {
        let config = boomboom_rules::Config { level: boomboom_rules::Level::Snow, players: 2, width: 21, height: 11, veteran: false, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() };
        *DOING.lock().unwrap() = Some(Doing {
            screen: "Playing".into(),
            round: Some((Plan { config, seed: 77, conditions: default(), is_random: true }, 12_345)),
            sources: std::array::from_fn(|i| (i == 2).then_some(crate::players::Source::Pad(0))),
            is_online: false,
            look: (true, Quality::High, true, Display::Fullscreen),
            window: (3840, 2160),
        });
        let text = write_report("Something broke", "  0  here");
        for part in ["Something broke", "Screen:   Playing", "level: Snow", "0x000000000000004d, 12.345 s", "3 Controller 1", "3840 x 2160", "  0  here"] {
            assert!(text.contains(part), "{part} is missing in\n{text}");
        }
    }
}
