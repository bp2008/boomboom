# Network play

How BoomBoom plays with several computers, and the decisions made for it.  `crates/net` has the shared rounds and `crates/game/src/online.rs` the connections.  `crates/net/tests/connections.rs` tests the shared rounds over simulated bad connections, and a test in `crates/game/src/menu.rs` goes through the menus with three connected games.

## The main idea

**1. The host's round is the real one.**  The host's computer collects what everybody presses and tells the others.  Only presses travel, not positions: every computer plays the same rules with the same presses, so they all get the same round.

**2. The host never waits.**  A bad connection only affects whoever has it.  Presses that arrive too late count from the moment they arrive.

**3. Your own player reacts at once.**  Guests run a little ahead of the host, just enough for their presses to arrive in time.  Until they hear more, they assume that everybody else keeps doing what they were doing.

**4. Wrong guesses are corrected.**  The last moments are played again with the right presses, and players, bombs and missiles glide to where they belong, mostly within about a tenth of a second.  Corrections of more than about two tiles are shown at once, and so are all of them with the classic movement.

**5. A wrong guess can show for a moment.**  With a slow connection you may briefly see or hear an explosion or a hit that then did not happen.  Whether a round is over is only shown once it is certain.

## Rounds

**6. The host chooses** the first level, the time of day, the weather, the grid, the items and the kind of movement.  They stay as they are until the round ends.

**7. Only the host can pause.**  A guest's menu opens on top of the round, which goes on, and their players stand still meanwhile.

**8. The next round** starts when somebody has held a button on a level.  The winner chooses first, wherever they are, and everybody sees what they point at.  If they do nothing for 4 seconds, anybody else can.  The host decides who has the choice, so two people can't both have it.

**9. Latecomers watch** the current round, and play from the next one on.

**10. Whoever leaves or is lost** has their player stand still for the rest of the round.  The slot is free for the next one.  A connection counts as lost after 8 seconds without a word.

**11. Without the host the game ends** for everybody.  Nobody takes over.

**12. Scores** of network rounds are saved for those who have a name, at every computer.  For others they last until you close the game, since the same slot may be somebody else next time.

## Players

**13. Up to eight players** on up to eight computers.  Each computer can bring several, and one is enough.  Every gamepad or part of the keyboard that has been used is one, except for those that left their place under "Players".

**14. Slots:** the host's players keep theirs, and guests get free ones.  If there are none, guests take those of bots.

**14a. Bots** play at the host's computer, and their presses are sent like those of its other players.  A guest's own bots stay out.

## Connections

**15. Finding games:** the "Network Game" menu asks the local network once a second, and only while it is open.  The answer holds the number of players and whether they are playing.  No names of computers or people are in it.  What people call themselves is only sent to those in the same game, and never leaves the computer if they have not typed a name.

**16. Addresses** are IPv4.  The host uses UDP port 26260, or one of the three after it if that is taken.

**17. Same version:** the game checks this by playing a short round in the background and comparing the results, so nobody has to remember to change a number.

**18. No password and no encryption.**  Whoever can reach the host's port can join.  The host can remove them under "Players", but without a server they can come back.  Messages that make no sense are ignored, and guests only ever send presses and requests, so they cannot change the round in other ways.

**19. Cheating:** every computer knows the whole round, so a changed game could show what is hidden, such as the items of others.

**20. Safety net:** the computers compare their rounds once a second.  Should they ever differ, the guest leaves with a message rather than playing a round of its own.

**21. The internet** needs a server in between, which anybody can run, or a forwarded port or a VPN.  The game never asks the router to open a port, as the safest routers don't allow that.  See [relay.md](relay.md).

## Measured

Real windows on one computer, over a simulated connection:

| Delay there and back | Messages lost each way | How far players moved in 99% of the frames, at most |
|---|---|---|
| 40 to 50 ms | 1% | 0.18 tiles |
| 100 to 160 ms | 8% | 0.23 tiles |
| none (the host) | | 0.10 tiles |

In the tests without windows, rounds stayed the same with up to 300 ms there and back and 15% of the messages lost.  The host needs about 10 to 15 KB per second for each guest, both directions together.

It has not been tried between two real computers yet, nor over the internet.
