# BoomBoom user manual

* [Controls](#controls)
* [Players](#players)
* [Choosing a level](#choosing-a-level)
* [Levels for everybody against everybody](#levels-for-everybody-against-everybody)
* [Co-op levels](#co-op-levels)
* [Items](#items)
* [Options](#options)
* [Playing over a network](#playing-over-a-network)
* [Settings, scores and replays](#settings-scores-and-replays)

## Controls

| | Gamepad | Keyboard WASD | Keyboard numpad | Keyboard IJKL |
|---|---|---|---|---|
| Walk | Left stick or D-pad | W A S D | 8 4 5 6 | I J K L |
| Face up / down / left / right | Right stick | Z / X / C / V | * / 2 / 1 / 3 | B / N / M / comma |
| Bomb | A, B or right shoulder | Q | 7 or 0 | U |
| Use item | X, Y or left shoulder | E | 9 or decimal point | O |
| Menu | Start or Back | R | + | P |

The menus also work with the arrow keys, Enter and Escape, and with the mouse: click to choose, and right-click or turn the wheel to change a setting.

F2 switches between the 3D look and the classic one.  F11 or Alt+Enter switches between a window and fullscreen.

## Players

Up to eight people can play, each with a gamepad.  One keyboard has room for two of them, and IJKL is for keyboards without a numpad.  Bots of three strengths can take the other places.

Gamepads and the parts of the keyboard join with their first button press, and get the first free player.  To change that, open "Players".  Everybody has a cursor there, and all can choose at the same time.  Press the bomb button on a card to see what you can do with it: play there, enter your name, add a bot, or move somebody.  With the mouse, cards can be dragged.

Point at "Name", the button with the pencil on your own place, and press the bomb button to say who you are.  Wins, losses and ties then count for your name, whatever you play with.  Names go along with a controller or part of the keyboard when it changes places.  Tick "Names follow player numbers" to have them stay with Player 1, Player 2 and so on instead, also for the next time.

Only one player at a time works the other menus, and a hand in their color shows who.  Whoever does something first gets them, and keeps them until they do nothing for 4 seconds or press the item button.

## Choosing a level

Before every round comes the choice of a level.  Hold the bomb or item button on one to start.  "Random" picks another level every round.  With "Sequential", the levels come one after the other instead, and only the next one can be started.  After a round, the winner chooses first.

![the choice of a level](levels.jpg)

Below the levels are the time of day and the weather, which can be random as well.  Point at either to see all there is.  At midnight there is no light but that of torches, lamps, fire and Christmas trees.  "Random Choices" under "Options" says which levels, times and weather "Random" may pick.  "Sequential" goes through the same levels.

![midnight in the snow, a thunderstorm, rain at night and evening in the wasteland](light-and-weather.jpg)

## Levels for everybody against everybody

The last one alive wins.  Some of the 19 levels have surprises:

* **Spooky Woods:** some of the bushes have eyes.  Better leave at least one of them alone, or be ready for what comes.
* **Graveyard:** some of the stones are cursed.  Whoever breaks the last of them wakes the dead, and whoever dies there gets up again.
* **Alien Planet:** some of the blocks have eggs in them.  Break an egg before it hatches.  The co-op level there has them too.

![the spooky woods, the moon, the werewolf, and a player who took its head](spooky-woods.jpg)

![the alien planet: crystals, tubes and sleeping things between black spires](alien-planet.jpg)

Nine more are places from the co-op levels: two ships, the roofs of a train, a carpet with a toy train, islands in the sky and others.  Each has its own dangers, and a weapon hidden near the middle.  [new-arenas.md](new-arenas.md) lists them all.

![nine places from the co-op levels](new-arenas.jpg)

## Co-op levels

Ten levels are for everybody together, each with three stages and whatever waits at the end of the last one.  Whoever dies can be brought back.  A text on the screen says what there is to do.  Most of them hide a weapon of their own.  [co-op.md](co-op.md) has all the details.

| Level | What happens |
|---|---|
| Alien Planet | Leave your ship, power up, fight your way through a cave full of aliens, and beat what lives at its end |
| Skull Cove | From a beach over a pirate ship to its captain and a kraken |
| Dragon's Keep | A castle with a drawbridge, rivers of lava, and a dragon that no bomb can reach |
| Midnight Express | A train full of outlaws, on its way to a broken bridge |
| Lost Valley | Dinosaurs are after a nest, and then after you |
| Toy Room | You are as small as toys, and there is a cat behind the desk |
| Robot Works | A factory that needs nobody, and a machine that swallows whatever lies on its belts |
| Sunken Temple | At the bottom of the sea, where air is short |
| Sky Harbor | On islands above the clouds, the wind blows, an airship loses its engines, and a bird brings the storm |
| Crooked Carnival | From the midway over a carousel to the big top |

![the landing, the cave, the lair and the boss](co-op.jpg)

![the beach, two ships, the flagship; the castle, the depths, the dragon; the cars, the roofs, the engine](co-op-levels.jpg)

![the nest, the canyon, the tyrant; the desk, the carpet, the toy box; the loading bay, the assembly line, the core; the gate, the halls, the abyss; the harbor, the airship, the storm roc; the midway, the carousel, the big top](co-op-levels-2.jpg)

## Items

Break blocks to find them.  "Item Guide" in the main menu says what each one does.

Whenever you pick something up, a message above you says what it is.  For more bombs, range, speed and kicking it also says how much you have by now.

Below your health is the item you hold, with the number of uses it has left if there can be several.  Over a network, only those at your own computer are shown, and nobody sees what others have.

## Options

* **Grid Size:** a few to pick from, and any odd width and height from 5 to 99.  Grids too small for everybody get wider.  Co-op levels have a size of their own.
* **Graphics:** the 3D look or the classic one, a lower quality for slower computers, and HDR for displays that are set to it.
* **Screen,** under "Graphics": a window of any size, a fullscreen window or fullscreen.
* **Movement:** smooth, which is the normal way, or the classic steps from tile to tile.
* **Co-op Levels:** hides such levels, or all others.
* **Random Choices:** what "Random" and "Sequential" may pick.
* **Item Drop Rates:** how often each item comes out of blocks.
* **Experiments:** ideas that are being tried out, such as a stopwatch, holes in the floor, a glutton who is hunted by imps, and alien eggs.  All of them are off at first.  [menus-and-results.md](menus-and-results.md#experiments) says how each one works.
* **Show Held Items** and **Show Names of New Items:** turn off what is described under [Items](#items).
* **Outline Unbreakable Blocks,** under "Graphics": draws a box around everything that no bomb can break.

## Playing over a network

1. One player opens "Network Game" and chooses "Host a Game".  Windows may ask whether BoomBoom may use the network.  Allow it on private networks.
2. The others open "Network Game" too.  Games on the same network show up there by themselves.  If one does not, choose "Join by Address" and type or paste the address that the host sees in the lobby.
3. When everybody is there, the host chooses "Play".

Every computer can bring several players, up to eight altogether, and all need the same version of the game.  The host picks the grid and rules, and the winner of a round the next level.  Whoever joins during a round watches until the next one.  During a round, the latency of every player is beside their name at the top.

Whoever loses the connection has 30 seconds to come back to their player, which the game tries by itself.  That also works after closing the game: start it again and join the same game.

A host can require a password.  The game suggests a short one, and shows a lock beside the names of such games.  Whoever has joined once need not type it again.  Everybody finds the name and password of the game in the pause menu, to tell friends.

### Over the internet

"Online Games" under "Network Game" lists the games on a relay server, and hosts new ones there.  Nobody has to change their router for that.  "Advanced Options" there has the relay servers, and can add others.  Anybody can run one on Windows or Linux with little effort.  [relay.md](relay.md) tells how.

Without a server, the host's router has to forward UDP port 26260 to the host's computer, and the others type the host's public address.

Nothing is encrypted, and without a password whoever knows the address can join.

## Settings, scores and replays

Settings and scores are kept in `%APPDATA%\BoomBoom\settings.txt`, on Linux in `~/.config/BoomBoom/settings.txt`, and a small recording of every round in the folder `replays` next to it.  "Replays" in the main menu shows them, at any speed.

On its first start the game copies the scores from the `settings.txt` of version 1, if that is in the current folder or next to the program.

Should the game crash, a window shows what happened, and the folder `logs` has the same as a file.  On Linux there is only the file.
