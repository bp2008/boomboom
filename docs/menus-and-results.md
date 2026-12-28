# Menus, players, levels and results

What was decided for joining, working the menus, choosing levels and counting results.  The code is in `crates/game/src`: `players.rs`, `roster.rs`, `levels.rs` and `menu.rs`.

## Who works the menus

**1. One device at a time.**  At first nobody has the menus.  The first device that does something gets them, and presses of all others do nothing.

**2. Letting go.**  A device loses the menus when it is unplugged, after 4 seconds without being touched, or at once with its "use item" button.  Holding a direction or a button counts as touching it.

**3. Taking over is careful.**  The first bomb press or Enter of a device that takes over from another one only takes over.  Otherwise you could start or end something that somebody else had left selected.  Moving works right away.

**4. The hand** next to the selected line has the color and the name of the player who has the menus, or is grey with the name of the device if that device has no player.  Later it will show names people give themselves.

**5. Mouse, arrows, Enter and Escape** count as one device of their own.  If only one player sits at the keyboard, they belong to that player.

**6. During a round** anybody may open the pause menu, and has it then.

## Who plays

**7. A device is found** with its first button or key press.  It gets the first free player slot, except if somebody took it off before.

**8. A card for every place.**  "Players" has eight of them.  Those that are taken are in the color of the player and show who it is, with what they play, and a small board with where they start.  Free ones are only an outline with a plus.

**9. A cursor for every device.**  All of them work at the same time, as this is the one screen where everybody does something of their own.  The cursor is a frame around a whole card with the name of the device on it, and jumps from card to card, so nothing small has to be hit.

**10. Pressing the bomb button on a card opens a list** of what can be done there, with what most people want first.  So pressing it twice takes a free place, and twice on your own card is for your name.  The item button closes the list.

| Card | What can be done |
|---|---|
| Free | Play here, add a bot |
| Your own | Change your name, move, stop playing |
| A bot | How well it plays, play here, move, remove |
| Somebody else at this computer | Change places.  If they have not moved for 4 seconds: change their name, move them, take them out |
| Somebody at another computer | The host can move them, or remove everybody at that computer |

**11. Moving:** choose "Move", then another card.  Whoever is there comes here instead.  With the mouse, cards can simply be dragged.  The host can do so with everybody, so that teams can sit together.

**12. "Add a Bot"** below the cards puts one in the first free place, as good as the last one.

**12a. In a network game** everybody sees the same cards.  Guests can take a free place, and change what is theirs.  The rest is up to the host.  [network-play.md](network-play.md) says more.

**13. A gamepad that comes back** after its battery was empty gets its place back if it is still free.

**14. Places are not kept** when the game is closed.  The next time other gamepads may come first, so everybody joins again with a press.

**15. During a round** nobody can change places.  Whoever joins then plays from the next round on.

### Bots

**114. Adding one:** choose "Add a Bot" on a free place or below the cards.  In the list of a bot, left and right or the bomb button change how well it plays.

**115. Three strengths.**  They follow the same rules as everybody and see no more than what is on the screen.

* *Easy* is slow, overlooks some danger and reacts late.
* *Medium* gets out of the way well, collects items and goes after others.
* *Hard* thinks at every tile, sets traps and uses its items at good moments.

Out of 24 rounds each on the Temple, medium won 19 against easy (5 lost), and hard won 19 against medium (3 lost, 2 ties).

**116. People come first.**  Somebody who joins while all places are taken gets that of a bot.

**117. When a round is over.**  Against each other, it ends as soon as no person is left.  If one bot lives, it wins.  If several do, they tie, and everybody else has lost.  In co-op levels it goes on until every last bot is dead, and bots try hard to bring back whoever is.

**118. Scores** count for "Easy bot", "Medium bot" and "Hard bot", all bots of a strength together.  After a bot's win, the choice of the level is up to whoever is first to press something.

## Choosing a level

**16. Always before a round.**  "Play" and Start on a gamepad lead to the levels, and so does the end of every round.  "Level Select" is no longer under "Options".

**17. Random comes first** and is selected the first time.  After that it is whatever was chosen last, also after closing the game.

**18. Random means every round.**  It never picks the same level twice in a row.

**19. Holding** the bomb or item button for two thirds of a second starts the round, while a bar fills up.  Letting go resets it.  The mouse button and Enter work the same way.  A short press of the item button lets go of the menus instead, as everywhere.

**20. The winner chooses.**  After 4 idle seconds anybody else can.  After a tie it is whoever is first.

**21. The result comes 2 seconds after** at most one player is left.  In those seconds the world is a little darker and says "Game Over", and the last one can still die, which makes it a tie, as before.  Then come the levels, and the round behind them stands still.

**22. The pictures** are taken from the game in 3D, and drawn on the spot in the classic look.

**23. Room for more.**  The row below the levels has what else changes a round.  That is whether levels are sequential, the time of day, the weather and Veteran Mode.  What is special about a level is written below it, such as that the desert has more angels.

**24. Over a network** the winner chooses as well, wherever they are, and all others see their hand and the bar.  Only the host can change whether levels are sequential, the time of day, the weather, Veteran Mode and the players, or end the game.

**64. "Sequential"** in the row below the levels plays one level after the other, and starts again after the last one.  Only the next one can be started then, and all other pictures are dark and can't be reached, "Random" included.  The time of day and the weather are chosen as always.

**65. The same levels as "Random".**  Those that "Random Choices" leaves out are skipped.  Every round that begins moves on by one, also if nobody finishes it.  The place is kept when the game is closed or "Sequential" is turned off for a while, and so is the level that was chosen before.  In a network game the host's sequence counts, and the winner starts the next level.

**66. All options at a glance.**  While somebody points at the time of day or the weather, a list above it shows everything there is, in the order in which the button goes through it.  It is only there to look at.

**113. Co-op levels** are in a part of their own beside the others, where their names are shown without "Coop".  Both parts have three rows.  [co-op.md](co-op.md) says more about them.

**67. The pause menu** says which level this is, with its time of day and weather.  In a network game it also has the name and the password of the game, for friends who want to join.

**119. "Outline Unbreakable Blocks"** in the pause menu and under "Graphics" draws a clear box with brighter edges around everything on the board that no bomb can open.  It is off at first, and only for this computer.

**120. The pause menu on co-op levels** also says what there is to do on this stage, and how far that is.

**121. Nine more levels** for everybody against everybody come after the first ones in the choice of levels, with smaller pictures.  "Random Choices" has a column "More Levels" for them.  [new-arenas.md](new-arenas.md) says what they are.

## Results

**25. Wins, losses and ties** are counted for every name, or for the player slot of those without one, for this session and overall.  A tie counts as a tie for everybody who took part, not as a loss.  "Scores" shows them.

**26. Rounds that are ended early** do not count.

**27. Network rounds** count for those who have a name, at every computer that takes part.  For those without one they only count for the session, as the same slot may be somebody else next time.

**28. Losses start at zero,** as the Java version only counted wins and ties.  Those were kept.

**29. Every round is recorded.**  "Replays" in the main menu shows them again, see [replays.md](replays.md).

## The Temple

**30. A rim** of pale marble with a line of gold now runs along the edge of the board, with a block at each corner.  Before, the floor went on for another one and a half tiles, which looked as if one could walk there.  The columns and fires now stand in the water around it.

## How the menus look

**31. Nothing moves.**  Where a line is depends only on the screen, never on what is selected, typed or found on the network.  Before, the help below a list could take one or two lines, which pushed the list away from under the mouse, which selected another line, and so on.  Tests go through all screens and lines to make sure.

**32. One layout for all.**  Every screen has its title at the top, a panel with its lines, and a panel with help that is always at the same place and has room for three lines.  Values have a column of their own.  Arrows beside a value mean that left and right change it.

**33. The screens for network games** have controls of their own, in `crates/game/src/ui.rs` and `lounge.rs`: tabs, lists that scroll, switches, dialogs and text fields.  Everything works with a mouse, the keyboard and a gamepad.  What is in a list moves only when the list itself changes.

**33a. Text fields** work as people know them: the caret goes anywhere with the mouse or the arrows, text can be selected, copied, cut and pasted, and changes can be undone.  What was typed stays when the field loses the focus.  A click into a field never does anything else.

**34. The Item Guide** shows all items at once.  Left and right lead to the next column.

**35. The font** of everything but titles and scores is Fira Sans, which is easier to read when small than the one of the original, so lines take about half the height.  Its licence is in `assets/fonts/Menu-LICENSE.txt`, and `tools/make-font.ps1` makes the files the game uses.

**36. Every line has help,** except for those that only lead back or start something obvious.

## Sounds

**37. Every bomb is heard.**  As in the Java version, the same kind of sound started at most every 0.2 seconds, so a bomb shortly after another one, or after a gunshot, went off in silence.  Explosions and fuses now only share a sound within 0.04 seconds, when nobody could tell them apart.  So that many at once are not too loud, each one within 0.4 seconds of others is a little quieter.  Steps and other sounds keep the old limit.

## Names

**38. Giving a name:** in "Players", open your own card and choose "Change Name".  Type it and press Enter, or pick the letters with a controller, whose menu button is "Done".  Escape or "Cancel" leaves it as it was.  Names that have played at this computer can be picked from a list, whoever played last first, and typing narrows it down.  Nobody has to have a name.

**39. At most 12 letters.**  That is what fits above a health meter with eight players, and next to the hand.

**40. Which letters:** Latin with all its accents, Greek and Cyrillic, digits, spaces and what is on every keyboard.  Other scripts and emoji are not in the font, so they are left out while typing.  So is everything that is invisible, piles up or changes the direction of a text, as that could be used to mess up the screens of others.  Names from other computers go through the same check, and a message with one that fails it is ignored.

**41. The same name** in capital letters is the same person.  Nobody at one computer can take a name that somebody else there plays under.  If two computers bring the same one, the later one gets a number: "Anna 2".  Its results count for that name.

**42. No passwords.**  Anybody can take any name, so the results are for fun and prove nothing.

**43. Old results stay** with "Player 1" and so on, as nobody knows whose they were.  They are listed with the names, whoever has won most first.

**44. Kept for next time:** the name of whoever was in each of the eight places last.  It is saved as soon as it changes.  When the game is started again, whoever takes a place gets its name, no matter what they play with, and free places show it.  Controllers are only numbered by who presses first, so people may have to change places.  Because of that such a name stays with its place until somebody has played a round with it.  From then on it is theirs and goes along with them, as does one that was typed or picked.  "No Name" is remembered as well.

**Names stay with the slots** is a switch below the cards in "Players".  Normally a name belongs to a controller or a part of the keyboard, and goes along with it to another place.  With the switch on it belongs to the place, and whoever takes that gets the name.  Nobody who is there loses their name by switching it.  In a network game it is about the places at your own computer.

**45. The 200 names** that played last are kept.  A name without a finished round is not, as it may be a typing mistake.  Others can only be removed in `settings.txt`.

**46. Where names show:** above the health meters, in the lobby, beside the hands, when somebody wins, in "Scores" and in recordings.

## Time of day and weather

The light is in `crates/game/src/scene/sky.rs`, and what falls and flies in `scenery.rs` next to it.

**46. Only for the eyes.**  Neither changes the rules.  They show in the 3D look only, and weather makes no sounds yet.

**47. "Level's Own"** is how each level always looked, and the normal choice.

**48. Midnight is black.**  Nothing comes from the sky, so whatever can be seen is lit by something in the game: torches, lamps, fire, bombs going off, the pools of the temple, the bulbs of Christmas trees, glowbugs, faeries.  Items glimmer just enough to be found.

**49. Torches** are carried by everybody in the evening, at night and at midnight.  The torch of someone who dies goes out after a moment.

**50. Shadows** come from every torch, and from the strongest of all other lights: two of them, or enough for eight altogether at night.  Each costs the processor about a millisecond per picture, so in lower quality at most four torches have them.  Christmas bulbs and other small lights never do.

**51. Made for displays with real black.**  Everything is kept rather dark, black has no grain in it, and only small things such as flames, sparks and lightning use the brightness of HDR.  What is on the cards at the top gets darker with the time of day.  At midnight it has about a third of its brightness.

**52. Lightning** strikes beside or behind the board, every 4 to 11 seconds, and is brighter the closer it is.  A strike has one to six flashes, mostly two or three, each as long and as bright as it likes.  There are never more than three in a second, to be easy on the eyes.

**87. A storm is loud.**  Every flash has a bang of its own, and after the last one the thunder rolls, longer and louder the more there was.  In between, other lightning far away lights up the sky a little, and is heard as well.  The sounds are made by `tools/make-storm-sounds.py`.

**88. Snow is lit from where the light is.**  By day that is the sky.  At midnight nothing comes from above, so flakes only show what little light of the lamps, torches and fires below shines through them.

**53. Random** exists for both.  It never picks the same time or weather twice in a row, unless nothing else is allowed.

**54. "Random Choices"** under "Options" says what Random may pick: which levels, times of day and weather.  One of each always stays allowed.  Everything can still be chosen directly.  In a network game, those of the host count.

**68. Wind has a direction.**  Everything leans the same way in a gust and springs back.  In a blizzard, snow comes with it.

**69. Flames are as big as they are strong.**  Narrow and low ones do less damage.

## The spooky woods

**70. Dark and quiet.**  Their own time is midnight and their own weather fog, and the music is slow and quiet, see 110.  The classic look has no pictures of its own for them yet.

**71. The eyes.**  Five blocks look back.  When all of them are gone, however that happened, everything stands still for 4.2 seconds while the moon comes out and something howls.

**72. The werewolf** comes over the border at a random place with an empty tile, about 4 seconds later.  All torches go out until 3 seconds after its jump.  It hunts one player for 5 to 10 seconds, or longer on large boards, and strikes every half second: a bite, one hand, a bite, the other hand.  One strike destroys a block.  It runs like somebody without rollerskates, in Veteran Mode too.  It has 60 health, does 8 damage with a bite and 7 with a hand, and is hurt by everything that hurts players.

**75. Every hit stuns it** for a third of a second, in which it neither moves nor strikes.  The next stun comes 0.6 seconds after the last one began at the earliest.  Whoever fires a laser or hairspray at it as often as possible stuns it half of the time, and even everybody together can't hold it for good.  Players who are the werewolf are not stunned.

**76. Bombs don't stop it.**  It never goes around one.  If one is in its way, it strikes that and sets it off, which hurts it like any other explosion.  Then it waits until the fire is out and goes straight on.  Players who are the werewolf set off bombs with their attacks as well.

**80. Blocks hold it up** as much as a player who is the werewolf.  It stops in front of each one, raises its claws for a fifth of a second, strikes, and only goes on a tenth of a second later.  In a row of blocks that is half a second for each, exactly as fast as a player who keeps the button pressed.

**81. Its body** has joints everywhere.  Its feet stay where they come down, it leans into turns, draws back before it strikes, watches whoever is closest, and its tail and ears have a life of their own.

**77. Popsicles** freeze it for as long as they would freeze a player, 2.5 seconds, or 4 for the twin pop.  It can still be hurt then.  As it stops a little short of whoever it hunts, they touch it from 0.8 tiles away.  If both it and a player are close enough, it is the one that is frozen.

**79. Banana peels:** it doesn't look out for them, and slips like a player.  For 2.5 seconds it slides on its back in the direction it was running, until something is in the way, and can't attack.

**78. Heat-seeking missiles** always go for a werewolf, whoever fires them.  That is the one from the woods once it is on the board, or a player who became one.  Those that are already on their way turn around for it.  Without one, or if it is dead, they chase a random enemy as usual.  Nobody is chased by their own.

**73. Its head** lies there once its body is gone, and cannot be destroyed.  Whoever takes it is healed and becomes the werewolf until the round is over.  They lose what they hold and can only pick up rollerskates, for more speed.  Those they had before stay.

**82. As a player** the werewolf does twice the damage of the one from the woods, 16 with a bite and 14 with a hand, because people don't chase and strike as tirelessly.  The bomb button strikes, and goes on doing so while it is held.

**83. The dash** is on the item button and never runs out.  It rushes three tiles ahead in the direction the werewolf looks, at twice its current speed.  Until that time is over it can neither turn nor stop, not even if something is in the way.  It can strike, though, and if that clears the way, it goes on for the rest of the time.  Only slipping on a banana peel or being frozen ends it early.  The next one is possible two seconds after the last one began, and its picture beside the health meter is uncovered from below until then.  A press up to a fifth of a second too early still counts.

**74. Its sounds** are made by `tools/make-werewolf-sounds.py`, out of nothing but numbers.

## The graveyard

**89. Its own time** is night and its own weather fog.  The classic look has no pictures of its own for it.

**90. Cursed stones.**  Five gravestones have a sign on them that glows green, or fewer if there are fewer stones.  When all of them are gone, however that happened, a zombie climbs out of the ground for every living player.  It wears a scarf in the color of whom it is after, and never goes for anybody else until it is destroyed.

**91. Zombies** move at three quarters of the speed of a player without rollerskates.  They have 25 health and do as much damage as somebody with an Angel of Death, for as long as they touch somebody.  Players with one take half of that.  Everything that hurts players hurts them.

**92. Whoever dies here gets up again,** as a zombie with 25 health, at three quarters of the speed they had.  They lose what they hold, can't take items or lay bombs, and hurt the living by touching them.  Only when they die again are they out.

**93. Zombies can't win.**  A round is won by the last one alive.  If there are only player zombies left, it is a tie.

## Experiments

**94. Off, until somebody turns them on.**  "Experiments" under "Options" has a switch for each, and a line that says what it does.  While one is off, nothing about a round differs from before.  In a network game, those of the host count.  Replays remember which were on.

**95. Holes.**  A Bunker Buster is held and used like a hammer, three times, and leaves the player's own bombs as they are.  It drills for 3 seconds, and where it goes off there is a hole, with cracks all around it.  Cracked floor breaks when something explodes on it, or 0.9 seconds after somebody has stepped on it.  Whoever falls into a hole loses 10 health and lands where they started the round, or on the closest whole tile if there is a hole by now.  Nobody falls before their middle is well over the hole, a quarter of a tile from its middle at most.  Bombs that roll into one are gone, and so are items and the zombies that nobody plays.  Teleporters and everything else that moves people never put anybody on a hole.  Only players with an Angel of Death float across, and a werewolf dashes across.  A hammer closes a hole again.

**96. Stopwatch.**  Five seconds in which only its owner moves, and nothing can hurt them.  Bombs they lay and lasers or hairspray they fire wait until time goes on, and there is only one such shot.  Kicked bombs roll only while whoever kicked them is right behind.  The world is pale meanwhile, and a number says how long it lasts.  On co-op levels it holds only the enemies: all players go on as usual, bombs burn, and whoever stands still can be hurt.

**97. Glutton.**  Whoever finds it becomes a purple ball with horns, three eyes and sharp fangs for 15 seconds, after 1.2 in which everybody can see what is going on.  All others are red imps with horns in the colors of their players.  An imp that touches the glutton kills it at once, but not in the first 1.5 seconds.  Candy gives a little health.  A chili from one of the corners turns the imps blue for 5 seconds: they are slower, cower, shake and cry, and now they are the ones who die when touched.  A large clock counts down, and the music, which has a tune of its own meanwhile, gets nearly twice as fast while the imps can be eaten.  The whole level looks different meanwhile, and the same everywhere: a dark floor and dark blocks with a glowing edge, by day and without rain, so that nobody can miss the candy.  Water, gaps and lava are such blocks too, as nobody can walk there.  That look is in `banquet.rs`, and the classic one has a simple form of it.  Afterwards everything is back as it was, and only health and deaths stay.

**98. Aliens.**  In about 1 of 350 blocks is an egg instead of an item, which is twice as often as an Angel of Death.  It hatches after 12 seconds unless somebody destroys it.  The facehugger runs to whoever is closest, and stops for good in front of a bomb or a block.  It holds on for 10 seconds.  10 seconds later whoever had it loses 8 health per second, and when they die, for whatever reason, the alien gets out.  Any damage from the front, while it still holds on, kills the facehugger, and then nothing comes after it.  Once it has let go, only a full healing potion helps.  The alien has 60 health, does 10 damage with each attack and changes whom it hunts every 4 seconds.

**99. Two turtle shells,** since there were two ideas.  The Turtle Shell is held, and keeps off flames, lasers and rockets from behind, and the claws and teeth of werewolves and aliens.  Armored Bombs are held too, like a short fuse, so the next item replaces them.  No fire, laser or rocket sets off bombs early that were laid with them.  Such a bomb has plates of silver metal around it.

**100. The Mommet** stands for 8 seconds with 125 health.  40% of the damage it takes goes to the closest player who did not put it there.

**101. Firefighters.**  Three of them stay for 10 seconds and put out all bombs they can get to.  The Fire Extinguisher does the same as far as hairspray reaches, four times.  Nothing is left of those bombs but a little steam.  At first they became blocks, which got in everybody's way.

**102. The Ghost** takes the item of a random enemy, with what is left of it.  Whoever used it can be seen through for 4 seconds and takes half of all damage.

**103. The sounds** of the graveyard and the experiments are made by `tools/make-idea-sounds.py`, and the pictures of the items by `tools/make-item-pictures.py`.  A player who is a werewolf sounds like one when hurt, and Bunker Busters have sounds of their own: when they are put down, while they drill, and when they go off.

## How often items turn up

**104. "Item Drop Rates"** under "Options" lists everything that can be in a block, with a number from 0 to 5000 that can be changed, its share of all blocks, and the usual number.  Twice the number means about twice as often.  "Empty Block" is on the list too, and its number is how many blocks are empty for every hundred that are not.  Each has its own button to go back to the usual number, and there is one for all of them.  Items of experiments that are off are gray, as they don't turn up.  The alien egg is too, but still turns up on the Alien Planet.

**105. The rates belong to the round.**  They are kept in the settings, those of the host count in a network game, and replays remember all that were changed.  With the usual ones, rounds go exactly as before.

**106. The head of a werewolf** has the usual rate 0, as only a werewolf leaves one.  With another number it can be in blocks of every level.

## The alien planet

**107. It has eggs, whatever the experiments say.**  With the switch for the facehugger on or off, an egg is six times as likely there as elsewhere, which is about 1 of 60 blocks.  That is how the Angel of Death works in the desert.  A changed rate counts there too.  Everything else about eggs and what comes out of them is as in 98.  The co-op level there has them too, about 3 to 15 in a whole game.

**108. Its looks.**  What can be broken has a color: crystals, tubes and something with lobes that sleeps.  What can't be broken is black.  Its light is like no other level's, so it has no time of day of its own, but every other time and weather can be chosen.  In the classic look it is the snow level in other colors, as there are no pictures for it yet.

**109. Six levels in a row.**  With ten levels and "Random" there would have been a third row, which does not fit below a result.  So the pictures got a little smaller.

**110. Music for the woods, the graveyard and the alien planet** was written for this game.  The woods have "Fog Between the Trees" and the planet has "Two Moons".  The graveyard has "Organ at Midnight" or "Shamble", which is chosen by chance for every round.  The choice comes from the number the round was made from, so everybody in a network game hears the same one.

**111. The hunt.**  The howl of the werewolf ends the song of the woods, and "The Hunt" begins.  That is the same tune at almost three times the speed, with mostly the same instruments.  Its opening takes 8.05 seconds, exactly as long as it takes from the howl until the werewolf lands on the board.  It gets quiet while the werewolf crouches, and the hunt breaks loose when it lands.  A test compares the two lengths, so whoever changes one has to change the other.  It goes on until the next round, also when the werewolf is dead.  Nothing but the howl begins it: somebody who picks up a Werewolf Head does not, wherever that came from.

**112. The music library** is `assets/music/library`, with all songs that were written, also those no level has yet.  `listen.html` there plays them.  The notes and instruments are in `crates/music`, and `tools/make-music.ps1` makes the files from them.  Only the songs that `sound.rs` names end up in the game.

## Small things in the levels

These are for the eyes only as well.  Computers in the same network game may show them in different places.

**55. Faeries** live around the ice of the winter level, which can be seen through, and glowbugs in the forest, where they rest on bushes and fly off when one is destroyed.  Their number depends on the size of the board, from 3 to 14 and from 5 to 44.

**56. Wells and puddles.**  Explosions next to a well of the temple throw water out.  Every drop makes the ground wetter where it lands, and puddles grow from the lowest places.  They stay until the round is over.

**57. Footprints** show wherever snow lies, in the winter level and when it snows elsewhere.  They last 50 seconds, but only 24 in falling snow and 16 in wind.  Fire melts them.

**58. Flames are not balls.**  The rules only say which tiles burn.  `flames.rs` finds out where the fire comes from, and lets it run from there: out of a bomb, or out of the hand of whoever has hairspray and a lighter.  All of the tiles are deadly from the first moment, so the flame reaches its end within 0.15 seconds.

## Held items

**59. Beside the health meter** is a small place for the item somebody holds.  It stays there when it is empty, so that nothing moves.  A number shows how many uses are left, for items that start with more than one.  Items that are used up are no longer shown.  The picture of a special weapon from a co-op level is covered until it works again, and a bar below its owner shows the same.

**60. A secret between computers.**  In a network game each computer only shows what its own players hold.  The others don't even have the empty place.  People at the same screen do see each other's.  Players wearing laser goggles can still be recognised, as in the original.

**61. "Show Held Items"** under "Options" turns it off, for this computer only.  Then the meters are longer instead.

**62. Names of new items** float up from whoever picks something up, for 1.7 seconds, so that newcomers learn what the items are.  They are the names from the item guide.  What stays until the end of the round comes with the new total: how many bombs, how many tiles they reach, how many rollerskates and how strong the kick is.

**63. Only for players at this computer,** like the held items, so that they stay a secret.  Several in a row push each other up instead of covering each other.  In the top row there is no room for that below the bar, so only the newest one shows.  "Show Names of New Items" under "Options" turns them off, for this computer only.

## The cards at the top

**84. A card for each player,** with their wins, name, health and item, and a small one for the ties.  The cards are dark and let 40% of the scenery through.  Between them is nothing at all.  They are in the middle of the screen, and with many players they get narrower.

**85. Lighter colours** than the clothes, so that all of them can be read on the dark cards.  Player 2, who is dressed in black, has light grey.

**86. Whoever is out** has a paler card, which stays where it is.

**122. Whoever does not play** has a message instead of a health meter: "Waiting for the next round", "Connection lost, waiting ..." or "Has left the game".
