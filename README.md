# boomboom

A bomberman clone which I originally released on the Ouya console in 2013.  Like the Ouya console, this game was very unpopular.

This branch holds a new version written in Rust, which needs nothing installed to run.  It plays by the same rules as the Java original, whose source is also still here, and has a new 3D look next to the original one.

Up to eight people can play, on one computer or over a network, each with a gamepad.  One keyboard has room for two of them.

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

A gamepad joins with its first button press.  Without any choices made, gamepads fill the player slots in order, and WASD and the numpad fill in if there are fewer than two.  To choose who plays what, open "Players", select a player and press the bomb button of the gamepad or keys they should have.  IJKL takes the place of the numpad on keyboards without one.

The size of the grid is under "Options", with a few to pick from and any odd width and height from 5 to 99.  Grids too small for everybody get wider.  The game runs in a window of any size, in a fullscreen window or fullscreen.  F11 or Alt+Enter switches between a window and the last of the other two.

F2 swaps the 3D look and the classic one at any moment, even in the middle of a round.  So does "Graphics" under "Options" and in the pause menu.  Under "Options" it also has a lower quality for slower computers, and HDR for displays that are set to it.  Each of the seven levels has its own scenery, light and weather in 3D, modelled on its classic pictures:

![six of the levels in 3D: forest, desert, wasteland, retro, snow and BoomBoom](docs/3d-levels.jpg)

Settings and scores are kept in `%APPDATA%\BoomBoom\settings.txt`.  On its first start the game copies them from the Java version's `settings.txt`, if that is in the current folder or next to the program.

"Movement" under "Options" switches between smooth movement, which is a prototype, and the classic steps from tile to tile.  [docs/smooth-movement.md](docs/smooth-movement.md) lists how everything works with it.

## Playing over a network

1. One player opens "Network Game" and chooses "Host a Game".  Windows may ask whether BoomBoom may use the network.  Allow it on private networks.
2. The others open "Network Game" too.  Games on the same network show up there by themselves.  If one does not, choose "Join Address" and type the address the host sees.
3. When everybody is there, the host chooses "Play".

Every computer can bring several players, up to eight altogether, and all need the same version of the game.  The host picks the level, grid and rules.  Whoever joins during a round watches until the next one.

Over the internet, the host's router has to forward UDP port 26260 to the host's computer, and the others type the host's public address.  Without access to the router, a VPN such as Tailscale makes the computers act as if they were on one network.  Nothing is encrypted and there is no password, so whoever knows the address can join.

[docs/network-play.md](docs/network-play.md) describes how it works and what was decided.

## Building the new version

Install [Rust](https://rustup.rs/), then:

* `cargo run --release -p boomboom` builds and starts the game.
* `tools/package-windows.ps1` makes `target/windows/BoomBoom-windows.zip`, ready to share.
* `cargo test --release` runs the tests.

What is where:

* `crates/rules` has the rules of the game and nothing else.  Its tests play whole rounds and check every step against the Java version.
* `crates/net` keeps a round the same on several computers.  Its tests play over simulated connections that delay, lose and repeat messages.
* `crates/game` has the graphics, sound, menus and controls, using the [Bevy](https://bevyengine.org/) engine.  The 3D look is in `src/scene`.  Its shapes and textures are made by the program itself when it starts, so there are no files for them.
* `tools/java-oracle` runs the Java version for comparison.  `run.ps1` records its rounds for the tests, and `compare-look.ps1` compares pictures of both versions.  They need a JDK and the runnable jar described below.
* `prototype-3d` is the early experiment that the 3D look grew out of, and also tries out ray tracing.

## Building the Java version

As this is not an actively developed project, getting it to build may get trickier as time goes on.  I rebuilt the project in December 2017 using Android studio 3.x, and it still builds as of October 2020 using Android Studio 4.0.1.

Some tips:
* Android Studio should more-or-less guide you through installing the necessary SDK version (27 / Android 8.1) and related tools.  I didn't allow it to upgrade Android Gradle Plugin from version 3.0.1 as I vaguely recall compatibility issues with the game engine this is built on (libGDX).
* I had to install Java SE Development Kit 8.

Building a runnable jar:
* One way to build BoomBoom is to run `BUILD_JAR.bat` in the root directory.  The output will be at `desktop/build/libs/desktop-1.0.jar`.  There is also a file `PlayBoomBoom.bat` in the root which will run the jar file.
* (alternate method) In Android Studio, go to View > Tool Windows > Gradle.  Expand boomboom > desktop > Tasks > other.  Run the "dist" task.

Running within Android Studio:
* In Android Studio, go to View > Tool Windows > Gradle.  Expand boomboom > desktop > Tasks > other.  Right click the "run" task and choose the "Create" option.  Then click OK.  This will create a run configuration for you.  You can then run or debug as needed.
* (alternate method) As instructed [here](https://libgdx.badlogicgames.com/documentation/gettingstarted/Running%20and%20Debugging.html#running-desktop-project-in-intellij-android-studio), you can create a new run configuration manually.  Create a run configuration of "Application" type named "DesktopLauncher", and set the Main class to `com.brian.boomboom.desktop.DesktopLauncher`, Working directory to the `boomboom/android/assets` directory, and Use classpath of module `desktop`.
