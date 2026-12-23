//! The relay server as a program. On Linux it just runs, for systemd to look after. On Windows it
//! opens a small window, from where it can also be installed as a service.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod windows;

use boomboom_relay::{Server, Settings, ask_stats, describe};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

const HELP: &str = "\
Lists games of BoomBoom, and connects players who cannot reach each other.

boomboom-relay run        runs the server until it is stopped
boomboom-relay status     shows what the server on this computer is doing
boomboom-relay settings   prints the settings in use, in the form of a settings file
boomboom-relay licences   prints the licences of the server and of everything in it
boomboom-relay help       shows this

--settings FILE           uses another settings file than usual
";
#[cfg(windows)]
const MORE_HELP: &str = "
Without any of these it opens a window. As an administrator:

boomboom-relay install    installs and starts it as a Windows service, and opens the firewall for it
boomboom-relay uninstall  removes the service again
boomboom-relay start      starts the service
boomboom-relay stop       stops the service
";
#[cfg(not(windows))]
const MORE_HELP: &str = "";

#[cfg(windows)]
fn usual_settings() -> PathBuf {
    data_folder().join("settings.txt")
}
#[cfg(windows)]
fn data_folder() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or("C:\\ProgramData".into())).join("BoomBoom Relay")
}
#[cfg(not(windows))]
fn usual_settings() -> PathBuf {
    "/etc/boomboom-relay.conf".into()
}

/// The licences are inside the program, as it is handed around alone. `crates/notices` makes the first file.
fn licences() {
    let notices = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../licences/BoomBoom-Relay.txt"));
    let ours = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../LICENSE"));
    let line = "=".repeat(100);
    // Whoever reads only the start of it may close the pipe, which is no error.
    _ = write!(std::io::stdout(), "{notices}\n{line}\nThe licence of BoomBoom-Relay itself\n\n{}", ours.replace("\r\n", "\n"));
}

/// Runs in the foreground.
fn run(settings: &Path) -> Result<(), String> {
    let settings = Settings::load(settings)?;
    let server = Server::bind(&settings).map_err(|e| format!("The server cannot start: {e}"))?;
    println!("Listening on UDP {}", server.address().map_or_else(|e| e.to_string(), |a| a.to_string()));
    server.run().map_err(|e| format!("The network has failed: {e}"))
}

fn status(settings: &Path) -> Result<(), String> {
    let stats = ask_stats(&Settings::load(settings)?).ok_or("The server is not running, or listens elsewhere.")?;
    for (title, text) in describe(&stats) {
        println!("{:<22}{text}", format!("{title}:"));
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut settings = usual_settings();
    let mut result = Ok(());
    if let Some(at) = args.iter().position(|a| a == "--settings") {
        if at + 1 < args.len() {
            settings = args.remove(at + 1).into();
            args.remove(at);
        } else {
            result = Err("--settings needs a file".to_string());
        }
    }
    let command = args.first().map(String::as_str);
    #[cfg(windows)]
    if command.is_some_and(|c| c != "service") {
        windows::use_console();
    }
    result = result.and_then(|()| match command {
        #[cfg(windows)]
        None => windows::show_window(&settings),
        #[cfg(windows)]
        Some("service") => windows::run_service(),
        #[cfg(windows)]
        Some(change @ ("install" | "uninstall" | "start" | "stop")) => windows::change_service(change, args.iter().any(|a| a == "--window")),
        #[cfg(not(windows))]
        None => run(&settings),
        Some("run") => run(&settings),
        Some("status") => status(&settings),
        Some("settings") => Settings::load(&settings).map(|s| print!("{}", s.write())),
        Some("licences" | "licenses") => {
            licences();
            Ok(())
        }
        Some("help" | "--help" | "-h") => {
            print!("{HELP}{MORE_HELP}");
            Ok(())
        }
        Some(other) => Err(format!("There is no command \"{other}\". Try \"help\".")),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
