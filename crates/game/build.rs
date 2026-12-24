//! Notes which commit this is, for logs and crash reports, and gives the crash window modern buttons.
use std::process::Command;

fn main() {
    // The build script tells it, to need no look at git's files here.
    println!("cargo:rerun-if-env-changed=BOOMBOOM_BUILD");
    let git = |args: &[&str]| {
        let output = Command::new("git").arg("--no-optional-locks").args(args).output().ok().filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
    };
    if let Ok(build) = std::env::var("BOOMBOOM_BUILD") {
        println!("cargo:rustc-env=BOOMBOOM_COMMIT={build}");
    } else {
        let commit = git(&["rev-parse", "--short=10", "HEAD"]).unwrap_or_else(|| "unknown commit".into());
        // Also when other files than the game's have changed.
        let is_changed = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
        println!("cargo:rustc-env=BOOMBOOM_COMMIT={commit}{}", if is_changed { " with changes" } else { "" });
        // Not "index", which even "git status" writes to. The whole game would be compiled again.
        for file in ["HEAD", "logs/HEAD"] {
            let path = git(&["rev-parse", "--path-format=absolute", "--git-path", file]);
            if let Some(path) = path.filter(|p| std::path::Path::new(p).exists()) {
                println!("cargo:rerun-if-changed={path}");
            }
        }
    }
    println!("cargo:rerun-if-changed=src/crash/windows.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let folder = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets this");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{folder}\\src\\crash\\windows.manifest");
    }
}
