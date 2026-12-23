# Menus, players, levels and results

What was decided for joining, working the menus, choosing levels and counting results.  The code is in `crates/game/src`: `players.rs`, `pointers.rs`, `levels.rs` and `menu.rs`.

## Who works the menus

**1. One device at a time.**  At first nobody has the menus.  The first device that does something gets them, and presses of all others do nothing.

**2. Letting go.**  A device loses the menus when it is unplugged, after 4 seconds without being touched, or at once with its "use item" button.  Holding a direction or a button counts as touching it.

**3. Taking over is careful.**  The first bomb press or Enter of a device that takes over from another one only takes over.  Otherwise you could start or end something that somebody else had left selected.  Moving works right away.

**4. The hand** next to the selected line has the color and the name of the player who has the menus, or is grey with the name of the device if that device has no player.  Later it will show names people give themselves.

**5. Mouse, arrows, Enter and Escape** count as one device of their own.  If only one player sits at the keyboard, they belong to that player.

**6. During a round** anybody may open the pause menu, and has it then.

## Who plays

**7. A device is found** with its first button or key press.  It gets the first free player slot, except if somebody took it off before.

**8. Pointers.**  In "Players" every device has a pointer that only it can move, with its name: "Controller 1", "Keyboard WASD" and so on.  All of them work at the same time, as this is the one screen where everybody does something of their own.

**9. Taking a place:** point at a free player and press the bomb button.  You leave your old one.

**10. Leaving:** press the item button anywhere, or the bomb button on "Not Playing".

**11. Idle devices** are those that have not moved for 4 seconds.  Anybody can free their place by pressing the bomb button on it, also with the mouse.  Places of devices in use are safe.

**12. Every place shows** its character in its color, and a small board with where it starts.  That depends on how many play and on the size of the grid, so it changes as people join.

**13. A gamepad that comes back** after its battery was empty gets its place back if it is still free.

**14. Places are not kept** when the game is closed.  The next time other gamepads may come first, so everybody joins again with a press.

**15. During a round** nobody can change places.  Whoever joins then plays from the next round on.

## Choosing a level

**16. Always before a round.**  "Play" and Start on a gamepad lead to the levels, and so does the end of every round.  "Level Select" is no longer under "Options".

**17. Random comes first** and is selected the first time.  After that it is whatever was chosen last, also after closing the game.

**18. Random means every round.**  It never picks the same level twice in a row.

**19. Holding** the bomb or item button for 0.7 seconds starts the round, while a bar fills up.  Letting go resets it.  The mouse button and Enter work the same way.  A short press of the item button lets go of the menus instead, as everywhere.

**20. The winner chooses.**  After 4 idle seconds anybody else can.  After a tie it is whoever is first.

**21. The result comes 2 seconds after** at most one player is left.  In those seconds the last one can still die, which makes it a tie, as before.

**22. The pictures** are taken from the game in 3D, and drawn on the spot in the classic look.

**23. Room for more.**  The row below the levels has what else changes a round.  For now that is Veteran Mode.  Time of day, weather and the like belong there.  What is special about a level is written below it, for now only that the desert has more angels.

**24. Over a network** the winner chooses as well, wherever they are, and all others see their hand and the bar.  Only the host can change Veteran Mode and the players, or end the game.

## Results

**25. Wins, losses and ties** are counted for every name, or for the player slot of those without one, for this session and overall.  A tie counts as a tie for everybody who took part, not as a loss.  "Scores" shows them.

**26. Rounds that are ended early** do not count.

**27. Network rounds** count for those who have a name, at every computer that takes part.  For those without one they only count for the session, as the same slot may be somebody else next time.

**28. Losses start at zero,** as the Java version only counted wins and ties.  Those were kept.

**29. Every round is recorded.**  See [replays.md](replays.md).

## The Temple

**30. A rim** of pale marble with a line of gold now runs along the edge of the board, with a block at each corner.  Before, the floor went on for another one and a half tiles, which looked as if one could walk there.  The columns and fires now stand in the water around it.

## How the menus look

**31. Nothing moves.**  Where a line is depends only on the screen, never on what is selected, typed or found on the network.  Before, the help below a list could take one or two lines, which pushed the list away from under the mouse, which selected another line, and so on.  Tests go through all screens and lines to make sure.

**32. One layout for all.**  Every screen has its title at the top, a panel with its lines, and a panel with help that is always at the same place and has room for three lines.  Values have a column of their own.  Arrows beside a value mean that left and right change it.

**33. Lists of games** have four places, whether there are games or not, so that the lines around them stay when games come and go.  More than four have pages.

**34. The Item Guide** shows all items at once.  Left and right lead to the next column.

**35. The font** of everything but titles and scores is Fira Sans, which is easier to read when small than the one of the original, so lines take about half the height.  Its licence is in `assets/fonts/Menu-LICENSE.txt`, and `tools/make-font.ps1` makes the files the game uses.

**36. Every line has help,** except for those that only lead back or start something obvious.

## Sounds

**37. Every bomb is heard.**  As in the Java version, the same kind of sound started at most every 0.2 seconds, so a bomb shortly after another one, or after a gunshot, went off in silence.  Explosions and fuses now only share a sound within 0.04 seconds, when nobody could tell them apart.  So that many at once are not too loud, each one within 0.4 seconds of others is a little quieter.  Steps and other sounds keep the old limit.

## Names

**38. Giving a name:** in "Players", press the bomb button on your own place, or click "Name" on it with the mouse.  Type it and press Enter, or pick the letters with a controller.  Names that have played at this computer can be picked from a list, whoever played last first, and typing narrows it down.  Nobody has to have a name.

**39. At most 12 letters.**  That is what fits below a health meter with eight players, and next to the hand.

**40. Which letters:** Latin with all its accents, Greek and Cyrillic, digits, spaces and what is on every keyboard.  Other scripts and emoji are not in the font, so they are left out while typing.  So is everything that is invisible, piles up or changes the direction of a text, as that could be used to mess up the screens of others.  Names from other computers go through the same check, and a message with one that fails it is ignored.

**41. The same name** in capital letters is the same person.  Nobody at one computer can take a name that somebody else there plays under.  If two computers bring the same one, the later one gets a number: "Anna 2".  Its results count for that name.

**42. No passwords.**  Anybody can take any name, so the results are for fun and prove nothing.

**43. Old results stay** with "Player 1" and so on, as nobody knows whose they were.  They are listed with the names, whoever has won most first.

**44. Kept for next time:** the names of the three parts of the keyboard.  Controllers are only numbered by who presses first, so theirs last until the game is closed, and can then be picked from the list.

**45. The 200 names** that played last are kept.  A name without a finished round is not, as it may be a typing mistake.  Others can only be removed in `settings.txt`.

**46. Where names show:** below the health meters, in the lobby, beside the hands, when somebody wins, in "Scores" and in recordings.
