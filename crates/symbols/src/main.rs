//! `boomboom-symbols MAP PROGRAM`: used by tools/package-windows.ps1.
use boomboom_symbols::{Symbols, attach};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [map, program] = &args[..] else {
        eprintln!("Usage: boomboom-symbols MAP PROGRAM");
        return ExitCode::FAILURE;
    };
    let result = std::fs::read(map).and_then(|map| {
        let symbols = Symbols::from_map(&String::from_utf8_lossy(&map));
        if symbols.is_empty() {
            return Err(std::io::Error::other("no functions in the map file"));
        }
        Ok((symbols.len(), attach(program.as_ref(), &symbols)?))
    });
    match result {
        Ok((count, size)) => {
            println!("{count} function names, {} KB", size / 1024);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{program}: {e}");
            ExitCode::FAILURE
        }
    }
}
