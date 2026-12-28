//! `boomboom-notices` writes the files in `licences` anew.
//! `boomboom-notices check [PROGRAM]` only says whether they still fit. The build scripts do that.
use boomboom_notices::{PROGRAMS, check, file, write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        [] => PROGRAMS.iter().try_for_each(|program| {
            let text = write(program)?;
            std::fs::write(file(program), &text).map_err(|e| e.to_string())?;
            println!("licences/{}.txt: {} KB", program.name, text.len() / 1024);
            Ok(())
        }),
        ["check"] => PROGRAMS.iter().try_for_each(check),
        ["check", name] => match PROGRAMS.iter().find(|p| p.name == name) {
            Some(program) => check(program),
            None => Err(format!("There is no program {name}.")),
        },
        _ => Err("Use it without anything, or with: check [PROGRAM]".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
