# Network play

How BoomBoom plays with several computers, and the decisions made for it.  `crates/net` has the shared rounds and `crates/game/src/online.rs` the connections.  `crates/net/tests/connections.rs` tests the shared rounds over simulated bad connections, and tests in `crates/game/src/menu.rs` and `lounge.rs` go through the menus with several connected games.

## The main idea

**1. The host's round is the real one.**  The host's computer collects what everybody presses and tells the others.  Only presses travel, not positions: every computer plays the same rules with the same presses, so they all get the same round.

**2. Everybody sees the same moment at the same time.**  Host and guests share a clock, and show the same step of the round at the same time, however long messages take.  A bomb goes off on all screens at once.  (Before, guests ran ahead of the host by as long as a message takes, so with a slow connection they saw everything earlier.)

**3. Your own player reacts at once.**  Whatever you press counts in the very next picture, at the host and at guests, and never waits for the network.  What others press takes as long as it has to travel.  The host decides a step for good once it knows what everybody pressed in it, or at the latest 0.4 seconds after it was shown.  Presses that arrive later count from then on.  So the host has to guess as well, and has its own rounds corrected like everybody else.

**4. Guessing is careful.**  Until more is known, others are assumed to go on walking the way they did, for up to 0.6 seconds, and to do nothing else.  They pick nothing up, lay nothing and are not hurt until it is certain, so nobody sees or hears somebody pick up an item they only walked up to.  What does happen shows as soon as it is known, a little late with a slow connection.  Your own player is never held back by that.

**5. Wrong guesses are corrected.**  The last moments are played again with the right presses, and players, bombs and missiles glide to where they belong, mostly within about a tenth of a second.  Corrections of more than about two tiles are shown at once, and so are all of them with the classic movement.  Whether a round is over is only shown once it is certain.

**5a. Presses never wait.**  A press goes out with the picture that shows it, however short ago the last message was.  Before, messages kept a distance of up to 10 thousandths of a second, which could cost a frame on fast displays.  What one guest pressed used to wait at the host for its next picture before the other guests heard of it.  On the local network, the thread that receives messages now passes it on at once.

**5b. What is left on a fast network.**  A computer reads its buttons once per picture, and all computers show the same moment.  So when somebody turns, the others have shown up to one picture in which they still went straight on.  That is corrected by at most about 0.15 tiles at 60 pictures per second and 0.05 at 144, and glides like all corrections.  The only way without it would be to hold back everybody's own presses until the others have them.  That was tried, and is not worth it: it is input lag.

## Rounds

**6. The host chooses** the first level, the time of day, the weather, the grid, the items and the kind of movement.  They stay as they are until the round ends.

**7. Only the host can pause.**  A guest's menu opens on top of the round, says that the game is not paused, and is called "Menu" instead of "Paused".  Their players stand still meanwhile.  If anybody could pause, one person could hold up everybody else.

**8. The next round** starts when somebody has held a button on a level.  The winner chooses first, wherever they are, and everybody sees what they point at.  If they do nothing for 4 seconds, anybody else can.  The host decides who has the choice, so two people can't both have it.

**9. Latecomers watch** the current round, and play from the next one on.  Everybody sees them at the top, with "Waiting for the next round" instead of a health meter.

**10. Whoever leaves** is gone from the round at once, with everything they hold, and the card at the top says so.  Their bombs still go off.  The slot is free for others.

**10a. Whoever is lost** can come back.  After 1.5 seconds without a word, everybody sees "Connection lost, waiting ..." at the top, and the players stand still.  They have 30 seconds, not counting pauses, or 12 in the lobby.  The game keeps trying by itself, and goes on with the same players once it gets through.  That also works with a program that was closed or has crashed: whoever starts the game again and joins the same game gets their players back, without having to press or type anything else.  It does not matter whether they find the game under another address, use another keyboard or gamepad, or whether all slots are taken.  Closing the window is told to the others, so they see at once that somebody is missing.  Only "Leave" gives up the place.  After that time they count as having left.

**10b. What the game remembers** about games of others is in `visits.txt`, next to the settings: what the host knows this computer by, who played here, and the password.  It has a file of its own, as several copies of the game at one computer would overwrite each other's settings.  A second copy never gets the place of one that is still in the game.

**11. Without the host the game ends** for everybody.  Nobody takes over.

**12. Scores** of network rounds are saved for those who have a name, at every computer.  For others they last until you close the game, since the same slot may be somebody else next time.

## Players

**13. Up to eight players** on up to eight computers.  Each computer can bring several, and one is enough.  Every gamepad or part of the keyboard that has been used is one, except for those that left their place under "Players".

**14. Slots:** every slot belongs to one person at one computer, and the host decides which.  Newcomers get free ones, and if there are none, those of bots.  Guests can ask for another free slot under "Players", and never get one that somebody has.  Before a round the host can move everybody.

**14a. Bots** play at the host's computer, and their presses are sent like those of its other players.  A guest's own bots stay out.

## Connections

**15. Finding games:** the "Network Game" menu asks the local network once a second, and only while it is open.  The answer holds the made-up name of the game, the number of players, whether they are playing and whether it takes a password.  No names of computers or people are in it.  What people call themselves is only sent to those in the same game, and never leaves the computer if they have not typed a name.

**15a. The best way to a game.**  Computers often have several networks, such as a cable and some VPNs, and then the same game answers on all of them.  It is in the list once.  The game asks each way again and again, and takes the one with the lowest and steadiest latency.  Ways that are about equally good count as equal, and then the network with the default gateway wins.  "Route" beside a game shows all of them with their latency, and can choose another.

**16. Addresses** are IPv4 or IPv6.  The host uses UDP port 26260, or one of the three after it if that is taken, at every address of the computer.  "All Addresses" in the lobby lists them by network adapter, those with a default gateway first, and can switch adapters off, so that nobody can join through them.  Answers always leave from the address that was asked.  On systems other than Windows there is only the main address in the list so far.

**17. Same version:** the game checks this by playing a short round in the background and comparing the results, so nobody has to remember to change a number.

**18. Passwords** are up to the host, who can also change them in the lobby.  They keep strangers out of a party, and are not made for secrets.  Whoever joins never sends the password itself, only a checksum of it with numbers that are new for every computer.  Whoever listens in on the network could still find a short one by trying.  Wrong guesses are limited to 12, and then one per second for everybody together.  Capital letters make no difference.  Without a password, whoever can reach the host's port can join.

**18a. To share it,** the name of the game and its password are on the pause screen and in the lobby, for the host and all guests.  The host sends it to those who are in the game, hidden with the password they came in with.  For whoever came in while there was none, it is only scrambled, so somebody who listens in could work it out.

**18b. It is remembered** where somebody has joined with it, also after the game was closed.  It is only asked for again if the host has another one by then.  Like the settings, that file can be read by whoever uses the computer.

**18c. No encryption.**  The host can remove people under "Players", but without a server they can come back.  Messages that make no sense are ignored, and guests only ever send presses and requests, so they cannot change the round in other ways.

**19. Cheating:** every computer knows the whole round, so a changed game could show what is hidden, such as the items of others.

**20. Safety net:** the computers compare their rounds once a second.  Should they ever differ, the guest leaves with a message rather than playing a round of its own.

**21. The internet** needs a server in between, which anybody can run, or a forwarded port or a VPN.  The game never asks the router to open a port, as the safest routers don't allow that.  See [relay.md](relay.md).

## Latency

**22. What it is:** the time a message takes to the host and back.  It is beside every player's name at the top during a round, and under "Players".  Green is up to 60 ms, yellow up to 120 ms, and red is more.  For a game on a relay server it is the whole way through that server.

**23. Measured when messages arrive,** not when the game gets to them.  A thread of its own waits for messages and notes the time.  Before, they were only looked at once per frame, at both ends, so that two copies on one computer showed 16 ms.  Now they show less than 1 ms.  It had nothing to do with which network was used.

**24. In the background** a network game keeps its full speed.  Windows of other games slow down when another window has the focus, and then everybody would notice.

## Measured

Two real windows on one computer, over a simulated connection:

| Delay there and back | Messages lost each way | Difference between host and guest, on average | How far players moved in 99% of the frames, at most |
|---|---|---|---|
| none | none | 6 ms, or one step | 0.05 tiles |
| 160 to 180 ms | 2% | under 1 ms | 0.05 tiles |

In the second one, the guest's program was also frozen for 5 seconds.  Both showed that the connection was lost, and then went on together with the same players.

In the tests without windows, everybody stayed within about 3 ms of the host on average with 180 ms there and back and 15% of the messages lost.  With no delay, no correction moved anybody by more than 0.15 tiles at 60 pictures per second, and 0.05 at 144.  The host needs about 16 to 19 KB per second for each guest, both directions together.
