//! Which open-source software is inside our programs, and the notices its licences want passed on.
//!
//! Cargo knows the crates, and their licences are among their files. Most of them leave a choice, of which
//! [`PREFERRED`] says what to take. Notices also hide in comments, where crates have code from elsewhere.
//! What neither has is in `texts`.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub struct Program {
    /// Of the file in `licences`, and of the program itself.
    pub name: &'static str,
    package: &'static str,
    /// What it is built for, and how to call that.
    targets: &'static [(&'static str, &'static str)],
}

pub const PROGRAMS: &[Program] = &[
    Program {
        name: "BoomBoom",
        package: "boomboom",
        targets: &[("x86_64-pc-windows-msvc", "Windows"), ("x86_64-unknown-linux-gnu", "Linux")],
    },
    Program {
        name: "BoomBoom-Relay",
        package: "boomboom-relay",
        targets: &[
            ("x86_64-pc-windows-msvc", "Windows"),
            ("x86_64-unknown-linux-musl", "Linux"),
            ("aarch64-unknown-linux-musl", "Linux"),
        ],
    },
];

/// Where a licence is one of several, the first of these. They are short and ask for little.
const PREFERRED: &[&str] =
    &["MIT", "MIT-0", "ISC", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "Unicode-3.0", "Apache-2.0", "MPL-2.0"];

macro_rules! text {
    ($name:literal) => {
        include_str!(concat!("../texts/", $name))
    };
}

/// For crates that name one of these but come without its text. No name of an owner is missing in them.
const STANDARD: &[(&str, &str)] = &[("Apache-2.0", text!("Apache-2.0.txt")), ("MPL-2.0", text!("MPL-2.0.txt"))];

/// For crates that say in comments where they have code from, without the licence of that.
const ALSO: &[(&str, &str)] = &[
    ("accesskit", text!("chromium.txt")),
    ("accesskit_consumer", text!("chromium.txt")),
    ("accesskit_windows", text!("chromium.txt")),
    ("bevy_anti_alias", text!("bevy-shaders.txt")),
    ("bevy_core_pipeline", text!("bevy-shaders.txt")),
];

/// Rust's standard library, which cargo does not list.
const RUST: &[&str] =
    &[text!("rust.txt"), text!("Apache-2.0.txt"), text!("Unicode-3.0.txt"), text!("memchr.txt"), text!("libm.txt")];

/// Folders with nothing that ends up in a program.
const SKIPPED: &[&str] = &["assets", "benches", "ci", "docs", "examples", "fuzz", "target", "test", "tests"];

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

pub fn file(program: &Program) -> PathBuf {
    root().join("licences").join(format!("{}.txt", program.name))
}

/// A crate inside a program.
struct Part {
    name: String,
    version: String,
    /// The first digits of the commit, if it is not from crates.io.
    commit: Option<String>,
    /// As the crate says it.
    licence: String,
    systems: BTreeSet<&'static str>,
}

impl Part {
    /// How the list has it. Changes whenever its licences may have.
    fn title(&self, program: &Program) -> String {
        let mut title = format!("{} {}", self.name, self.version);
        if let Some(commit) = &self.commit {
            title += &format!(" ({commit})");
        }
        let all: BTreeSet<_> = program.targets.iter().map(|t| t.1).collect();
        if self.systems != all {
            title += &format!(", {} only", self.systems.iter().copied().collect::<Vec<_>>().join(" and "));
        }
        title
    }
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program).args(args).current_dir(root()).output().map_err(|e| format!("{program}: {e}"))?;
    if !output.status.success() {
        return Err(format!("{program} {} failed:\n{}", args.join(" "), String::from_utf8_lossy(&output.stderr)));
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
}

fn cargo(args: &[&str]) -> Result<String, String> {
    run(&std::env::var("CARGO").unwrap_or("cargo".into()), args)
}

/// The crates in a program. Those that only help to build it are left out, macros too.
fn parts(program: &Program) -> Result<Vec<Part>, String> {
    let mut parts = BTreeMap::new();
    for (target, system) in program.targets {
        let tree = cargo(&[
            "tree", "--locked", "-p", program.package, "--target", target, "-e", "normal,no-proc-macro", "--prefix",
            "none", "-f", "{p}|{l}|",
        ])?;
        for line in tree.lines() {
            // name v1.2.3 (where it is from)|licence|
            let (package, rest) = line.split_once('|').ok_or(line)?;
            let licence = rest.split('|').next().unwrap_or_default().to_string();
            let mut words = package.splitn(3, ' ');
            let (Some(name), Some(version)) = (words.next(), words.next()) else { return Err(line.into()) };
            if name.starts_with("boomboom") {
                continue;
            }
            let commit = words.next().and_then(|from| Some(from.trim_end_matches(')').rsplit_once('#')?.1.to_string()));
            let version = version.trim_start_matches('v').to_string();
            parts
                .entry((name.to_string(), version.clone()))
                .or_insert(Part { name: name.into(), version, commit, licence, systems: BTreeSet::new() })
                .systems
                .insert(*system);
        }
    }
    Ok(parts.into_values().collect())
}

/// The folder of each crate, by name and version.
fn folders(program: &Program) -> Result<BTreeMap<(String, String), PathBuf>, String> {
    let mut folders = BTreeMap::new();
    for (target, _) in program.targets {
        let json = cargo(&["metadata", "--locked", "--format-version", "1", "--filter-platform", target])?;
        // Only the start of a package looks like this. Quotes within texts have a backslash in front.
        for (start, _) in json.match_indices("{\"name\":\"") {
            let Some((name, rest)) = json[start + 9..].split_once("\",\"version\":\"") else { continue };
            let Some((version, rest)) = rest.split_once("\",\"id\":\"") else { continue };
            let Some((_, rest)) = rest.split_once("\"manifest_path\":\"") else { continue };
            let Some((path, _)) = rest.split_once('"') else { continue };
            let path = PathBuf::from(path.replace("\\\\", "\\"));
            folders.insert((name.into(), version.into()), path.parent().ok_or("no folder")?.to_path_buf());
        }
    }
    Ok(folders)
}

/// Only the words, as the same text comes with all kinds of line breaks.
fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Which licences a text has in full.
fn kinds(text: &str) -> Vec<&'static str> {
    let text = words(text).to_lowercase().replace(['"', '“', '”', '‘', '’', '`'], "'");
    let has = |part: &str| text.contains(part);
    let mut kinds = vec![];
    if has("permission is hereby granted, free of charge, to any person obtaining a copy of this software") {
        kinds.push(if has("permission notice") { "MIT" } else { "MIT-0" });
    }
    if has("software for any purpose with or without fee is hereby granted") {
        kinds.push(if has("copyright notice and this permission notice") { "ISC" } else { "0BSD" });
    }
    if has("this software is provided 'as-is'") && has("altered source versions") {
        kinds.push("Zlib");
    }
    if has("redistribution and use in source and binary forms") {
        kinds.push(if has("endorse or promote") { "BSD-3-Clause" } else { "BSD-2-Clause" });
    }
    if has("unicode license v3") {
        kinds.push("Unicode-3.0");
    }
    if has("apache license version 2.0, january 2004") {
        kinds.push(if has("llvm exceptions to the apache") { "Apache-2.0 WITH LLVM-exception" } else { "Apache-2.0" });
    }
    if has("mozilla public license version 2.0") {
        kinds.push("MPL-2.0");
    }
    if has("released into the public domain") {
        kinds.push("Unlicense");
    }
    if has("cc0 1.0 universal") {
        kinds.push("CC0-1.0");
    }
    kinds
}

/// From `(MIT OR Apache-2.0) AND Unicode-3.0` to a list of all that is needed, each with its choices.
fn choices(licence: &str) -> Vec<Vec<String>> {
    let choices = |part: &str| {
        let part = part.trim_matches(['(', ')', ' ']).replace('/', " OR ");
        let mut list: Vec<_> = part.split(" OR ").map(|l| l.trim().to_string()).collect();
        list.sort_by_key(|l| PREFERRED.iter().position(|p| p == l).unwrap_or(PREFERRED.len()));
        list
    };
    licence.split(" AND ").map(choices).collect()
}

fn read(path: &Path) -> Option<String> {
    Some(String::from_utf8_lossy(&fs::read(path).ok()?).replace("\r\n", "\n"))
}

fn is_licence(name: &str) -> bool {
    let name = name.to_lowercase();
    let is_text = !name.contains('.') || [".txt", ".md"].iter().any(|e| name.ends_with(e)) || name.starts_with("licen");
    is_text && ["licens", "licenc", "copying", "copyright", "notice", "third-party"].iter().any(|l| name.contains(l))
}

/// All files of a crate, but not of others in folders of it.
fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if !path.is_dir() {
            found.push(path);
        } else if !name.starts_with('.') && !SKIPPED.contains(&&*name) && !path.join("Cargo.toml").exists() {
            files(&path, found);
        }
    }
}

/// The licence in full, as opposed to words about it.
fn grants(text: &str) -> bool {
    let text = words(text).to_lowercase();
    ["permission is hereby granted", "permission to use, copy", "permission to copy", "permission is granted to anyone", "redistribution and use in source"]
        .iter()
        .any(|g| text.contains(g))
}

/// Licences in the comments of a source file.
fn hidden(source: &str) -> Vec<String> {
    let is_about = |paragraph: &String| {
        let paragraph = paragraph.to_lowercase();
        ["copyright", "licens", "permission", "redistribut", "conditions", "warrant", "liab", "notice", "software"].iter().any(|w| paragraph.contains(w))
    };
    let mut found = vec![];
    let mut comment: Vec<String> = vec![String::new()];
    let mut is_inside = false;
    for line in source.lines().chain([""]) {
        let line = line.trim();
        let is_comment = is_inside || ["//", "/*", "#", ";"].iter().any(|c| line.starts_with(c));
        if line.starts_with("/*") {
            is_inside = true;
        }
        if line.ends_with("*/") {
            is_inside = false;
        }
        if is_comment {
            let line = line.trim_end_matches("*/").trim_start_matches(['/', '*', '!', '#', ';']);
            let line = line.strip_prefix(' ').unwrap_or(line).trim_start_matches("> ");
            // Some have one kind of comment within another.
            let line = line.strip_prefix("//").map_or(line, |l| l.strip_prefix(' ').unwrap_or(l)).trim_end();
            if line.is_empty() || line == ">" {
                comment.push(String::new());
            } else if let Some(paragraph) = comment.last_mut() {
                *paragraph += line;
                paragraph.push('\n');
            }
        } else {
            let all = std::mem::replace(&mut comment, vec![String::new()]);
            let paragraphs: Vec<_> = all.into_iter().filter(|p| !p.is_empty()).collect();
            if let (Some(first), Some(last)) = (paragraphs.iter().position(is_about), paragraphs.iter().rposition(is_about)) {
                let text = paragraphs[first..=last].join("\n");
                if grants(&text) {
                    found.push(text);
                }
            }
        }
    }
    found
}

/// The licence chosen for a crate, and all texts that go with it.
fn texts(part: &Part, folder: &Path) -> Result<(String, Vec<String>), String> {
    let mut all = vec![];
    files(folder, &mut all);
    let (mut named, sources): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| is_licence(&p.file_name().unwrap_or_default().to_string_lossy()));
    // One licence for many crates of a repository.
    let mut parent = folder;
    while named.is_empty() && part.commit.is_some() && !parent.join(".git").exists() {
        parent = parent.parent().ok_or("no licence up to the root")?;
        let entries = fs::read_dir(parent).into_iter().flatten().flatten().map(|e| e.path());
        named = entries.filter(|p| p.is_file() && is_licence(&p.file_name().unwrap_or_default().to_string_lossy())).collect();
        named.sort();
    }
    let is_outer = |path: &Path| path.parent().is_some_and(|p| p == folder || p == parent);
    let named: Vec<_> = named.iter().filter_map(|p| Some((is_outer(p), read(p)?))).collect();
    let mut hidden_ones = vec![];
    for path in &sources {
        if path.extension().is_some_and(|e| ["rs", "wgsl", "wesl", "glsl", "hlsl", "c", "h", "asm", "txt"].iter().any(|x| e == *x))
            && let Some(source) = read(path)
            && (source.contains("ermission") || source.contains("edistribution"))
        {
            hidden_ones.extend(hidden(&source));
        }
    }

    let mut texts: Vec<String> = vec![];
    let mut chosen = vec![];
    for choices in choices(&part.licence) {
        let has = |text: &str, licence: &String| kinds(text).contains(&licence.as_str());
        let given = choices.iter().find(|c| named.iter().any(|(_, t)| has(t, c)) || hidden_ones.iter().any(|t| has(t, c)));
        if let Some(licence) = given {
            texts.extend(named.iter().filter(|(is_outer, t)| *is_outer && has(t, licence)).map(|(_, t)| t.clone()));
            chosen.push(licence.clone());
        } else if let Some((licence, text)) = STANDARD.iter().find(|(s, _)| choices.iter().any(|c| c == s)) {
            texts.push(text.to_string());
            chosen.push(licence.to_string());
        } else {
            return Err(format!("{} {} has no text for its licence, {}. Put it into crates/notices.", part.name, part.version, part.licence));
        }
    }
    // Notes on owners and the like. And licences deeper inside are those of something from elsewhere.
    texts.extend(named.into_iter().filter(|(is_outer, t)| !is_outer || kinds(t).is_empty()).map(|(_, t)| t));
    texts.extend(ALSO.iter().filter(|(name, _)| *name == part.name).map(|(_, t)| t.to_string()));
    for text in hidden_ones {
        if !texts.iter().any(|t| words(t).contains(&words(&text))) {
            texts.push(text);
        }
    }
    Ok((chosen.join(" AND "), texts))
}

/// The title without the version.
fn short(title: &str) -> &str {
    if title == RUST_TITLE { title } else { title.split([' ', ',']).next().unwrap_or(title) }
}

const RUST_TITLE: &str = "Rust's standard library";
const MUSL_TITLE: &str = "musl, Linux only";
const LIST: &str = "What is inside\n--------------\n";
const LICENCES: &str = "The licences\n------------\n";

/// All notices of a program. Needs the source of everything in it, which cargo downloads if it is missing.
pub fn write(program: &Program) -> Result<String, String> {
    let parts = parts(program)?;
    let folders = folders(program)?;
    let folder = |part: &Part| {
        let folder = folders.get(&(part.name.clone(), part.version.clone()));
        folder.ok_or(format!("Cargo does not say where {} is.", part.name))
    };
    // Some crates have thousands of files.
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut found: Vec<(usize, Result<(String, Vec<String>), String>)> = std::thread::scope(|scope| {
        let work = || {
            let mut found = vec![];
            while let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                && let Some(part) = parts.get(i)
            {
                found.push((i, folder(part).and_then(|f| texts(part, f))));
            }
            found
        };
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        workers.into_iter().flat_map(|w| w.join().expect("a worker has failed")).collect()
    });
    found.sort_by_key(|(i, _)| *i);

    let mut entries = vec![(RUST_TITLE.to_string(), "Apache-2.0 and others".to_string(), RUST.iter().map(|t| t.to_string()).collect())];
    if program.targets.iter().any(|t| t.0.contains("musl")) {
        entries.push((MUSL_TITLE.into(), "MIT".into(), vec![text!("musl.txt").into()]));
    }
    for (part, (_, texts)) in parts.iter().zip(found) {
        let (licence, texts) = texts?;
        entries.push((part.title(program), licence, texts));
    }

    // The same text only once, those that most need first.
    let mut users: BTreeMap<String, (String, BTreeSet<usize>)> = BTreeMap::new();
    for (i, (.., texts)) in entries.iter().enumerate() {
        for text in texts {
            users.entry(words(text)).or_insert((text.clone(), BTreeSet::new())).1.insert(i);
        }
    }
    let mut texts: Vec<_> = users.into_values().collect();
    texts.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.1.cmp(&b.1)).then_with(|| a.0.cmp(&b.0)));

    let widest = entries.iter().map(|e| e.0.len()).max().unwrap_or(0);
    let mut out = format!(
        "The software inside {name}\n{line}\n\n\
        {name} is free software under the GNU General Public License, version 3. Its source is at\n\
        https://github.com/bp2008/boomboom\n\n\
        It contains the software below, which comes under licences of its own. Where these leave a choice, the\n\
        list has the one that was chosen. The numbers are those of the texts further down.\n\n\
        The source of everything in the list, also of what is under the Mozilla Public License (MPL), can be\n\
        downloaded from https://crates.io/crates/NAME/VERSION. That of Rust is at https://github.com/rust-lang/rust",
        name = program.name,
        line = "=".repeat("The software inside ".len() + program.name.len()),
    );
    if entries.iter().any(|e| e.0 == MUSL_TITLE) {
        out += ",\nand that of musl at https://musl.libc.org";
    }
    if let Some(commit) = parts.iter().find_map(|p| p.commit.as_ref().filter(|_| p.name == "bevy")) {
        out += &format!(",\nand that of Bevy at https://github.com/bevyengine/bevy/tree/{commit}");
    }
    out += &format!(".\n\n\n{LIST}\n");
    for (i, (title, licence, _)) in entries.iter().enumerate() {
        let numbers: Vec<_> = texts.iter().enumerate().filter(|(_, t)| t.1.contains(&i)).map(|(n, _)| (n + 1).to_string()).collect();
        out += &format!("{title:<widest$}  {licence}  [{}]\n", numbers.join(", "));
    }
    out += &format!("\n\n{LICENCES}");
    for (n, (text, users)) in texts.iter().enumerate() {
        out += &format!("\n{}\n[{}] ", "=".repeat(100), n + 1);
        let mut width = 0;
        let mut names: Vec<_> = users.iter().map(|i| short(&entries[*i].0)).collect();
        names.dedup();
        for (k, name) in names.into_iter().enumerate() {
            let separator = if k == 0 { "" } else if width + name.len() > 90 { ",\n" } else { ", " };
            width = if separator == ",\n" { name.len() } else { width + separator.len() + name.len() };
            out += &format!("{separator}{name}");
        }
        let lines: Vec<_> = text.trim_matches('\n').lines().map(str::trim_end).collect();
        out += &format!("\n\n{}\n", lines.join("\n"));
    }
    Ok(out)
}

const ANEW: &str = "Write them anew with: cargo run --release -p boomboom-notices\nThen look at what has changed.";

/// Whether the file has the same crates as the program. Takes no sources, so it is quick.
pub fn check(program: &Program) -> Result<(), String> {
    let text = read(&file(program)).unwrap_or_default();
    let list = text.split_once(LIST).and_then(|(_, rest)| Some(rest.split_once(LICENCES)?.0)).unwrap_or_default();
    let old: BTreeSet<_> = list.lines().filter_map(|l| Some(l.split_once("  ")?.0.trim().to_string())).collect();
    let new: BTreeSet<_> = parts(program)?.iter().map(|p| p.title(program)).collect();
    let is_ours = |title: &&String| *title != RUST_TITLE && *title != MUSL_TITLE;
    let gone: Vec<_> = old.difference(&new).filter(is_ours).collect();
    let added: Vec<_> = new.difference(&old).collect();
    if gone.is_empty() && added.is_empty() {
        return Ok(());
    }
    let list = |titles: Vec<&String>| titles.iter().map(|t| format!("    {t}\n")).collect::<String>();
    let (gone, added) = (list(gone), list(added));
    Err(format!("The notices in licences/{}.txt are out of date.\nMissing:\n{added}Not needed any more:\n{gone}{ANEW}", program.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compare(program: &Program) {
        check(program).unwrap_or_else(|e| panic!("{e}"));
        let is_same = read(&file(program)) == Some(write(program).unwrap());
        assert!(is_same, "The notices in licences/{}.txt are out of date. {ANEW}", program.name);
    }

    #[test]
    fn notices_of_the_game_are_up_to_date() {
        compare(&PROGRAMS[0]);
    }

    #[test]
    fn notices_of_the_relay_are_up_to_date() {
        compare(&PROGRAMS[1]);
    }

    /// What Rust's standard library consists of. `texts/rust.txt` counts on their licences.
    const RUST_PARTS: &[&str] = &[
        "addr2line", "adler2", "alloc", "cfg_if", "compiler_builtins", "core", "getopts", "gimli", "hashbrown", "libc",
        "memchr", "miniz_oxide", "object", "panic_abort", "panic_unwind", "proc_macro", "profiler_builtins",
        "rustc_demangle", "rustc_literal_escaper", "rustc_std_workspace_alloc", "rustc_std_workspace_core",
        "rustc_std_workspace_std", "std", "std_detect", "sysroot", "test", "unwind", "windows_link",
    ];

    /// New versions of Rust come often, and with them `texts/rust.txt` may need more.
    #[test]
    fn rust_has_no_new_parts() {
        for target in ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "x86_64-unknown-linux-musl"] {
            let folder = run("rustc", &["--print", "target-libdir", "--target", target]).unwrap();
            // Not there if Rust is not installed for this one.
            for entry in fs::read_dir(folder.trim()).into_iter().flatten().flatten() {
                let name = entry.file_name().into_string().unwrap();
                if let Some(name) = name.strip_prefix("lib").and_then(|n| n.strip_suffix(".rlib")) {
                    let name = name.rsplit_once('-').map_or(name, |(n, _)| n);
                    assert!(RUST_PARTS.contains(&name), "{name} is new. Look at its licence, then add it to RUST_PARTS.");
                }
            }
        }
    }

    #[test]
    fn licences_are_chosen() {
        assert_eq!(choices("Apache-2.0/MIT"), [["MIT", "Apache-2.0"]]);
        assert_eq!(choices("Unlicense OR MIT"), [["MIT", "Unlicense"]]);
        assert_eq!(choices("(MIT OR Apache-2.0) AND Unicode-3.0"), [vec!["MIT", "Apache-2.0"], vec!["Unicode-3.0"]]);
    }

    #[test]
    fn notices_in_comments_are_found() {
        let notice = "Copyright 1999 Somebody\nPermission to use, copy and sell this is granted.\n";
        for before in ["// ", " * ", "//! > ", " * // ", "# "] {
            let lines: String = notice.lines().map(|l| format!("{before}{l}\n")).collect();
            let lines = if before.starts_with(" *") { format!("/*\n{lines} */\n") } else { lines };
            assert_eq!(hidden(&format!("{lines}fn main() {{}}\n")), [notice]);
        }
        assert!(hidden("// Copyright 1999 Somebody. See the file COPYRIGHT.\n").is_empty());
        assert!(hidden("let a = \"Permission to use, copy and sell this is granted.\";\n").is_empty());
    }
}
