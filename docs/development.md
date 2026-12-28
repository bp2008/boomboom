# Developer guide

BoomBoom is written in Rust and uses the [Bevy](https://bevyengine.org/) engine.

## Building

On Windows, install [Rust](https://rustup.rs/) together with the C++ build tools it asks for.  Then double-click one of these, and find the result in the folder `dist`:

| Script | Makes |
|---|---|
| `build-game.cmd` | `BoomBoom.exe`, the whole game in one file |
| `build-relay-windows.cmd` | `BoomBoom-Relay.exe`, the relay server for Windows |
| `build-relay-linux.cmd` | `boomboom-relay-linux-x86_64.tar.gz`, the relay server for Linux with its installer.  With `-Arm` it is for ARM computers |

The Windows ones also make a zip with the licences, for downloads.  The first build of the game downloads the engine and takes a while.  Later ones only do what has changed.  Everything is made in `target` and then copied to `dist`.  If the last version is still running there, close it and start the script again, which takes seconds.

On Linux, these do the same:

| Script | Makes |
|---|---|
| `tools/build-game-linux.sh` | `BoomBoom-linux-x86_64.tar.gz`, the game.  It says which packages it needs.  The result runs on systems that are as new as this one or newer, so releases are built on Ubuntu 22.04 |
| `tools/build-relay-linux.sh` | The relay server with its installer |

While working on the game:

* `cargo run --release -p boomboom` builds and starts it.
* `cargo test --release --workspace` runs the tests.

GitHub builds and tests every push to `master`, see `.github/workflows/build.yml`.  The version number is in `Cargo.toml`.

## What is where

| Folder | Contents |
|---|---|
| `assets` | Pictures, font, music and sounds.  They end up inside the program |
| `crates/game` | The game: graphics, sound, menus and controls |
| `crates/rules` | The rules of the game and nothing else.  Its tests play whole rounds and check every step against what version 1 did |
| `crates/music` | The notes and instruments of the songs that were written for this game |
| `crates/net` | Keeps a round the same on several computers.  Its tests play over simulated connections that delay, lose and repeat messages |
| `crates/relay` | The server for games over the internet |
| `crates/replay` | Writes and reads the recordings of rounds |
| `crates/symbols` | Gives crash reports the names of functions |
| `crates/notices` | Collects the licences of the open-source software inside the programs |
| `licences` | What it has collected |
| `docs` | How things work, and what was decided |
| `tools` | What the build scripts do, and helpers for development |

## Licences

BoomBoom contains open-source software by many other people, whose licences want their notices passed on.  These are inside the programs, so each can be handed around as a single file:

* In the game, open "Credits" and choose "Open-Source Licences".
* `boomboom-relay licences` prints those of the relay server.
* The downloads also have them as `NOTICES.txt`, and here they are in the folder [`licences`](../licences).

After a change to the dependencies, `cargo run --release -p boomboom-notices` writes them anew.  The tests and the build scripts stop when that has been forgotten.

## Pictures, music and sounds

The 3D look is in `crates/game/src/scene`.  Its shapes and textures are made by the program itself when it starts, so there are no files for them.  After changing how a level looks, `tools/level-pictures.ps1` takes new pictures for the choice of levels.

The sounds of the werewolf, of storms, of the co-op levels and of the experiments come from the scripts `tools/make-*-sounds.py`.  `tools/make-music.ps1` turns the songs of `crates/music` into files.  All of them are in the music library, `assets/music/library`, also those the game does not use yet.  `listen.html` there plays them.

## How it works, and what was decided

| Document | About |
|---|---|
| [menus-and-results.md](menus-and-results.md) | Menus, players, levels, items, experiments and results |
| [smooth-movement.md](smooth-movement.md) | How everything works with smooth movement |
| [co-op.md](co-op.md) | The co-op levels |
| [new-arenas.md](new-arenas.md) | The levels that are places from co-op levels |
| [network-play.md](network-play.md) | Rounds on several computers |
| [relay.md](relay.md) | The relay server, and how to run one |
| [replays.md](replays.md) | Recordings of rounds |
| [ray-tracing.md](ray-tracing.md) | The results of an experiment with ray tracing |
| [todo.md](todo.md) | What was asked for, and what became of it |
