# boomboom

A bomberman clone which I originally released on the Ouya console in 2013.  Like the Ouya console, this game was very unpopular.

This is the new version, written in Rust.  It is a single file that needs nothing installed to run, plays by the same rules as the original, and has a new 3D look next to the original one.  The original, written in Java, is on the [master](https://github.com/bp2008/boomboom/tree/master) branch.

Up to eight people can play, on one computer or over a network, each with a gamepad.  One keyboard has room for two of them.  Bots of three strengths can take the other places.

![screenshot of main menu](https://i.imgur.com/jvp858D.jpg)

![screenshot of gameplay](https://i.imgur.com/w05opBH.jpg)

![screenshot of the 3D look](docs/3d.jpg)

## Controls

| | Gamepad | Keyboard WASD | Keyboard numpad | Keyboard IJKL |
|---|---|---|---|---|
| Walk | Left stick or D-pad | W A S D | 8 4 5 6 | I J K L |
| Face up / down / left / right | Right stick | Z / X / C / V | * / 2 / 1 / 3 | B / N / M / comma |
| Bomb | A, B or right shoulder | Q | 7 or 0 | U |
| Use item | X, Y or left shoulder | E | 9 or decimal point | O |
| Menu | Start or Back | R | + | P |

The menus also work with the arrow keys, Enter and Escape, and with the mouse: click to choose, and right-click or turn the wheel to change a setting.

Gamepads and the parts of the keyboard join with their first button press, and get the first free player.  To change that, open "Players".  Everybody has a cursor there, and all can choose at the same time.  Press the bomb button on a card to see what you can do with it: play there, enter your name, add a bot, or move somebody.  With the mouse, cards can be dragged.  IJKL is for keyboards without a numpad.

Point at "Name", the button with the pencil on your own place, and press the bomb button to say who you are.  Wins, losses and ties then count for your name, whatever you play with.  Names go along with a controller or part of the keyboard when it changes places.  Tick "Names follow player numbers" to have them stay with Player 1, Player 2 and so on instead, also for the next time.

Only one player at a time works the other menus, and a hand in their color shows who.  Whoever does something first gets them, and keeps them until they do nothing for 4 seconds or press the item button.

Before every round comes the choice of a level.  Hold the bomb or item button on one to start.  "Random" picks another level every round.  With "Sequential" below them, the levels come one after the other instead, and only the next one can be started.  After a round, the winner chooses first.

Below the levels are the time of day and the weather, which can be random as well.  Point at either to see all there is.  At midnight there is no light but that of torches, lamps, fire and Christmas trees.  "Random Choices" under "Options" says which levels, times and weather "Random" may pick.  "Sequential" goes through the same levels.

![midnight in the snow, a thunderstorm, rain at night and evening in the wasteland](docs/light-and-weather.jpg)

![the winner of a round chooses the next level](docs/levels.jpg)

In the Spooky Woods, some of the bushes have eyes.  Better leave at least one of them alone, or be ready for what comes.

![the spooky woods, the moon, the werewolf, and a player who took its head](docs/spooky-woods.jpg)

In the Graveyard, some of the stones are cursed.  Whoever breaks the last of them wakes the dead, and whoever dies there gets up again.

On the Alien Planet, some of the blocks have eggs in them.  Break an egg before it hatches.

![the alien planet: crystals, tubes and sleeping things between black spires](docs/alien-planet.jpg)

Nine levels are places from the co-op levels below: two ships, the roofs of a train, a carpet with a toy train, islands in the sky and others.  Each has its own dangers, and a weapon hidden near the middle.  Their boards have whatever size is set.  [docs/new-arenas.md](docs/new-arenas.md) lists them all.

![nine places from the co-op levels](docs/new-arenas.jpg)

Ten levels are for everybody together, each with three stages and whatever waits at the end of the last one.  Whoever dies can be brought back.  A text on the screen says what there is to do.  [docs/co-op.md](docs/co-op.md) has the details.  "Co-op Levels" under "Options" hides such levels, or all others.

In "Alien Planet Coop", you leave your ship, power up, fight your way through a cave full of aliens, and beat what lives at its end.

![the landing, the cave, the lair and the boss](docs/co-op.jpg)

"Skull Cove Coop" goes from a beach over a pirate ship to its captain and a kraken.  "Dragon's Keep Coop" has a castle with a drawbridge, rivers of lava, and a dragon that no bomb can reach.  "Midnight Express Coop" is a train full of outlaws, on its way to a broken bridge.  Each of them hides a weapon of its own.

![the beach, two ships, the flagship; the castle, the depths, the dragon; the cars, the roofs, the engine](docs/co-op-levels.jpg)

In "Lost Valley Coop", dinosaurs are after a nest, and then after you.  "Toy Room Coop" makes you as small as toys, with a cat behind the desk.  "Robot Works Coop" is a factory that needs nobody, and a machine that swallows whatever lies on its belts.  "Sunken Temple Coop" is at the bottom of the sea, where air is short.  "Sky Harbor Coop" is on islands above the clouds, where the wind blows, an airship loses its engines, and a bird brings the storm.

![the nest, the canyon, the tyrant; the desk, the carpet, the toy box; the loading bay, the assembly line, the core; the gate, the halls, the abyss; the harbor, the airship, the storm roc; the midway, the carousel, the big top](docs/co-op-levels-2.jpg)

"Experiments" under "Options" has ideas that are being tried out, such as a stopwatch, holes in the floor, a glutton who is hunted by imps, and alien eggs.  All of them are off at first.  [docs/menus-and-results.md](docs/menus-and-results.md) says how each one works.  "Item Drop Rates", also under "Options", changes how often each item comes out of blocks.

The size of the grid is under "Options", with a few to pick from and any odd width and height from 5 to 99.  Grids too small for everybody get wider.  The game runs in a window of any size, in a fullscreen window or fullscreen.  F11 or Alt+Enter switches between a window and the last of the other two.

F2 swaps the 3D look and the classic one at any moment, even in the middle of a round.  So does "Graphics" under "Options" and in the pause menu.  Under "Options" it also has a lower quality for slower computers, and HDR for displays that are set to it.  Every level has its own scenery, light and weather in 3D.  The first seven are modelled on their classic pictures:

![six of the levels in 3D: forest, desert, wasteland, retro, snow and BoomBoom](docs/3d-levels.jpg)

Settings and scores are kept in `%APPDATA%\BoomBoom\settings.txt`, and a small recording of every round in the folder `replays` next to it.  "Replays" in the main menu shows them, at any speed, and [docs/replays.md](docs/replays.md) tells how they work.  Should the game crash, a window shows what happened, and the folder `logs` has the same as a file.  On its first start the game copies the scores from the Java version's `settings.txt`, if that is in the current folder or next to the program.

"Movement" under "Options" switches between smooth movement, which is the normal way, and the classic steps from tile to tile.  [docs/smooth-movement.md](docs/smooth-movement.md) lists how everything works with it, and [docs/menus-and-results.md](docs/menus-and-results.md) does the same for menus, players and scores.

Below your health is the item you hold, with the number of uses it has left if there can be several.  Over a network, only those at your own computer are shown, and nobody sees what others have.  "Show Held Items" under "Options" turns this off.

Whenever you pick something up, a message above you says what it is.  For more bombs, range, speed and kicking it also says how much you have by now.  "Show Names of New Items" under "Options" turns that off.

## Playing over a network

1. One player opens "Network Game" and chooses "Host a Game".  Windows may ask whether BoomBoom may use the network.  Allow it on private networks.
2. The others open "Network Game" too.  Games on the same network show up there by themselves.  If one does not, choose "Join by Address" and type or paste the address that the host sees in the lobby.
3. When everybody is there, the host chooses "Play".

Every computer can bring several players, up to eight altogether, and all need the same version of the game.  The host picks the grid and rules, and the winner of a round the next level.  Whoever joins during a round watches until the next one.  Whoever loses the connection has 30 seconds to come back to their player, which the game tries by itself.  That also works after closing the game: start it again and join the same game.  Everybody finds the name and password of the game in the pause menu, to tell friends.

A host can require a password.  The game suggests a short one, and shows a lock beside the names of such games.  Whoever has joined once need not type it again.

Over the internet, "Online Games" under "Network Game" lists the games on a relay server, and hosts new ones there.  Nobody has to change their router for that.  "Advanced Options" there has the relay servers, and can add others.  Anybody can run one on Windows or Linux with little effort.  [docs/relay.md](docs/relay.md) tells how.

During a round, the latency of every player is beside their name at the top.

Without a server, the host's router has to forward UDP port 26260 to the host's computer, and the others type the host's public address.  Nothing is encrypted, and without a password whoever knows the address can join.

[docs/network-play.md](docs/network-play.md) describes how it works and what was decided.

## Building

On Windows, install [Rust](https://rustup.rs/) together with the C++ build tools it asks for.  Then double-click one of these, and find the result in the folder `dist`:

| Script | Makes |
|---|---|
| `build-game.cmd` | `BoomBoom.exe`, the whole game in one file |
| `build-relay-windows.cmd` | `BoomBoom-Relay.exe`, the relay server for Windows |
| `build-relay-linux.cmd` | `boomboom-relay-linux-x86_64.tar.gz`, the relay server for Linux with its installer.  With `-Arm` it is for ARM computers |

The Windows ones also make a zip with the licence, for downloads.  The first build of the game downloads the engine and takes a while.  Later ones only do what has changed.  Everything is made in `target` and then copied to `dist`.  If the last version is still running there, close it and start the script again, which takes seconds.  On Linux, `tools/build-relay-linux.sh` builds the relay server.

While working on the game:

* `cargo run --release -p boomboom` builds and starts it.
* `cargo test --release --workspace` runs the tests.

## What is where

| Folder | Contents |
|---|---|
| `assets` | Pictures, font, music and sounds.  They end up inside the program |
| `crates/game` | The game: graphics, sound, menus and controls, using the [Bevy](https://bevyengine.org/) engine |
| `crates/rules` | The rules of the game and nothing else.  Its tests play whole rounds and check every step against what the Java version did |
| `crates/music` | The notes and instruments of the songs that were written for this game |
| `crates/net` | Keeps a round the same on several computers.  Its tests play over simulated connections that delay, lose and repeat messages |
| `crates/relay` | The server for games over the internet |
| `crates/replay` | Writes and reads the recordings of rounds |
| `crates/symbols` | Gives crash reports the names of functions |
| `docs` | How things work, and what was decided |
| `tools` | What the build scripts do, and helpers for development |

The 3D look is in `crates/game/src/scene`.  Its shapes and textures are made by the program itself when it starts, so there are no files for them.  After changing how a level looks, `tools/level-pictures.ps1` takes new pictures for the choice of levels.  The sounds of the werewolf, of storms and of the experiments come from the scripts `tools/make-*-sounds.py`.  `tools/make-music.ps1` turns the songs of `crates/music` into files.  All of them are in the music library, `assets/music/library`, also those the game does not use yet.  `listen.html` there plays them.  [docs/ray-tracing.md](docs/ray-tracing.md) has the results of an experiment with ray tracing.
