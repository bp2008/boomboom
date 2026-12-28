# Replays

The game records every round, always.  They are there to be watched again, to find out what happened, and for training computer players.

The files are in `%APPDATA%\BoomBoom\replays`, on Linux in `~/.config/BoomBoom/replays`, one folder per month, such as `2026-12\2026-12-22 20-15-31 Temple 4 players.bbreplay`.  `crates/replay` writes and reads them.

## Watching one

"Replays" in the main menu lists all of them, the latest first: when, where, how long, who, and who won.  Left and right turn the page.

| Gamepad or keys | Mouse | |
|---|---|---|
| Bomb, Enter or Space | Click outside the bar | Pause and go on.  At the end: from the start |
| Left, right | Drag on the bar | Go to another moment; 5 seconds with each press |
| Up, down | Wheel | Speed, from a quarter to 16 times |
| Item | Right click | To 2 seconds before the next event |
| Menu or Escape | | Back to the list |

The bar has a mark for everything that matters: a cross in the player's color where somebody dies, a plus where somebody comes back, the picture of an item where a very rare one is used, a number where a stage begins, and a star where somebody wins.  Point at a mark to read what it is.  Very rare are Laser, Earthquake, Angel of Death, Werewolf Head, Glutton and Stopwatch.  The treasures of the co-op levels have a mark where somebody picks them up.

If the round was recorded with older rules, the bar is red from where it is known to go another way, and it says so.

**How it can go back:** the rules only run forwards, but fast: a whole round takes a few hundredths of a second.  So opening one plays all of it, notes the events and keeps a copy of the round every 5 seconds.  Going anywhere takes the last copy before that and plays the rest.

## Looking at one without the game

```
cargo run --release -p boomboom-replay -- FILE...
```

This lists what is known about each file, plays the round again without showing it, and tells whether it went the same way.

## How it works

The rules always give the same round for the same settings, seed and presses.  So a recording only holds those, and playing it again gives everything else: every position, explosion and item.

A round takes 200 steps per second, but people change what they press only a few times in one.  Only the changes are written, and an arithmetic coder that learns the habits of each player squeezes them.  That makes about 600 bytes per player and minute.  A thousand rounds of four players and three minutes are about 7 MB.

**Only the same rules play a recording the same way.**  Every file holds a number made from the behavior of the rules.  If it differs from that of the program, the facts can still be read, but the round may go differently.  The game shows such rounds as well, and says where they go wrong.

## Writing

* New steps are written every 10 seconds, when the round ends, and when the game is closed.  A thread of its own does it, so a slow disk never holds up the game.
* A round in progress ends in `.bbpart`, and becomes `.bbreplay` when it is complete.
* If the game crashes, it still writes what it has.  If it is killed or the power fails, up to 10 seconds are missing.  The next start completes the file and marks it as crashed.
* Files are never overwritten.  A second one of the same name gets a number.
* With several computers each one records the round.  They have the same seed.  Guests only record what the host has confirmed.
* Nothing deletes old recordings.

## The format

A file starts with `BMBPLAY` and the version of the format, 2.  Version 1 is the same, except that nobody could leave a round.  Parts follow, up to the end:

| Bytes | |
|---|---|
| 1 | Kind: 1 facts, 2 steps, 3 summary |
| 4 | Length of the content |
| ... | Content |
| 4 | CRC-32 of all of the above |
| 4 | Length of the whole part, to find its start from the end of the file |

All numbers are little-endian.  The first part has the facts and the last one the summary, so a program can list many files by reading only the first and last 4 KB of each.

**Facts and summary** are lists of entries: a number that says which fact it is, the length, and the value.  "Number" means seven bits per byte, lowest first, with the top bit set if more follow.  Zeros and empty texts are left out.  Unknown entries are to be skipped, so new ones can be added without a new version.

| Fact | |
|---|---|
| 1 | Version of the game, text |
| 2 | Number of the rules, 8 bytes |
| 3 | Start in seconds since 1970, UTC |
| 4 | Minutes the local time was ahead, zigzag |
| 5 | Level |
| 6, 7 | Width and height |
| 8, 9 | Veteran Mode, smooth movement |
| 10 | Seed, 8 bytes |
| 11 | Whether the level was chosen at random |
| 12 | Recorded by: 0 a game on one computer, 1 a host, 2 a guest |
| 13 | Any further setting: 1 name, 2 value.  So far `time_of_day` and `weather`, when they are not the level's own |
| 14 | One for each player: 1 slot, 2 name, 3 name of the computer player (missing for people), 4 device (0 unknown, 1 keyboard, 2 gamepad, 3 none), 5 whether at another computer |
| 15 | Experiments: one bit for each that was on, in the order of the menu.  Missing if there were none |
| 16 | Item drop rates that were not the usual ones: for each, one byte that says which, in the order of the rules, and its number.  Missing if all were as usual |
| 17 | Bots: two bits for each player, the first one lowest: 0 a person, 1 easy, 2 medium, 3 hard.  They decide when the round is over.  What bots pressed is recorded like everybody's |

| Summary | |
|---|---|
| 1 | Number of steps, each 5 ms |
| 2 | End: 0 decided, 1 stopped early, 2 crashed, 3 connection lost |
| 3 | Winner, counted from 1 among the players.  Missing for a tie |
| 4 | Checksum of the finished round, 8 bytes |
| 5 | Items that appeared: one byte for the kind, and how many |
| 6 | One for each player: 1 step of death plus one, 2 bombs dropped, 3 items picked up, 4 items used |

The numbers of items and levels are those of the lists in `crates/rules`.  New ones must be added at the end, which a test checks.

**Steps** start with their number and a checksum of the round after them, or 0 if there was no time for one.  Then comes the coded list of changes, described in `stream.rs` and `coder.rs`.  Every part is coded on its own, but keeps what was learned, so they have to be read in order.

## Decisions

1. Presses instead of positions, since they are far smaller and lose nothing.  The price is that they need the same rules.
2. A format and coder of our own, a few hundred lines, instead of a database or a general compression library.  Those would be larger than the recordings of years, and general compression does worse on such short data.
3. One file per round, so they can be copied, shared and deleted by hand.
4. Names are what people have typed in "Players", and empty for those who have not.  Computer players have one as well.
5. No names of computers, addresses or anything else about people is recorded.  Think of the names before you give a recording to others.
6. If a recording can't be written, for example because the disk is full, the game goes on and says so in its log.
