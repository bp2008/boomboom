# BoomBoom

**Drop bombs, grab power-ups, and be the last one standing.**

BoomBoom is a Bomberman-style party game for one to eight players.  Fight your friends in 19 arenas, or team up against dragons, krakens and killer clowns in ten co-op adventures.  Play on one computer, over your home network, or online.

![four players fight the dragon at the end of Dragon's Keep Coop](docs/dragon.jpg)

![six players in the Temple level](docs/temple.jpg)

## Download

Get **BoomBoom** for Windows or Linux from the [latest release](https://github.com/bp2008/boomboom/releases/latest).  There is nothing to install:

* **Windows:** unzip it and start `BoomBoom.exe`.
* **Linux** (64-bit x86, as new as Ubuntu 22.04, with a Vulkan driver): unpack it and start `BoomBoom`.

## Features

| | |
|---|---|
| **Single-player** | Play against bots of three strengths, or take them along as teammates |
| **Shared screen** | Up to 8 players on one computer, with gamepads and a shared keyboard |
| **LAN PvP and co-op** | Games on your network show up by themselves |
| **Online PvP and co-op** | Host or join through a relay server, with nothing to set up on your router |
| **19 PvP levels** | Forests, haunted woods, pirate ships, a train at full speed and more, many with dangers of their own |
| **10 co-op levels** | Three stages each, with goals, enemies and big finales |
| **More than 25 items** | Kick bombs, fire lasers, freeze your friends, become a werewolf |
| **Time and weather** | Any level by day or at midnight, in rain, snow or a thunderstorm |
| **Cross-platform multiplayer** | Windows and Linux players can play together |
| **Two looks** | New 3D graphics or the original 2D ones.  Press F2 to switch at any moment |
| **Replays** | Every round is recorded, and can be watched again at any speed |
| **Your rules** | Change the board size, how often each item turns up, and a list of odd experiments |

## Documentation

* [User manual](docs/manual.md): controls, levels, options and network play
* [Running a relay server](docs/relay.md)
* [Developer guide](docs/development.md): how to build the game, and where everything is

## History

I originally released BoomBoom on the Ouya console in 2013.  Like the Ouya console, this game was very unpopular.

* **Version 2.0.1** is a complete rewrite in Rust, and **was built with AI** (Claude).
* **Version 1.0** predates AI.  It was written in Java, and its source is still available in the [legacy-1.x](https://github.com/bp2008/boomboom/tree/legacy-1.x) branch.

## License

[GNU General Public License v3.0](LICENSE).  The game contains open-source software with [licenses of its own](licences/BoomBoom.txt).
