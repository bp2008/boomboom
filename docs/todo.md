# To do

The list of 22 December 2026, in the words it was given.  A box is ticked when the thing is built and tried out.  What was decided on the way is noted below each.

- [x] **1. Wind.**  In windy/stormy weather, wind-blown blocks seem to wiggle a bit randomly.  Have them move in one direction primarily and spring back and forth a bit.
  - *Decided:* Gusts push everything one way, along with the leaves and rain in the air, and it springs back past the middle a little before the next one.
- [x] **2. Raindrops.**  Raindrop splatter graphics are way too bright.
  - *Decided:* They are now small and dim, and only as bright as the light that falls on them.
- [x] **3. Flicker.**  The desert lighting flickers badly.  Check each level for unintended flicker.  Temple had a bit of it too.
  - *Decided:* The engine only takes the strongest lights for shadows, and the flickering of the flames kept changing which ones those were.  Now they are picked by their steady strength.  Measured on every level, by comparing seven pictures in a row: what is left is flames, the club lights of BoomBoom and turning coins.
- [x] **4. Hammer against flames.**  When a hammer block is placed in the path of an existing flame, have that block stop the flame's progression (e.g. if the block is placed mid-flame, the flame now extends only between the source and the newly planted block).
  - *Decided:* The part of the flame behind the block goes out, and the block stays.  On the tile of the bomb itself, or in the fire of the angel, it burns up as before.  Blocks further on that were already burning still fall apart.
- [x] **5. Small flames.**  When flames shrink near the end of their range (or just because the player's bomb power is low), make the flames visually smaller.  It is kind of hard to tell when they are small flames (which are less damaging, so the mechanics of it do matter!).
  - *Decided:* Width and height follow the strength of the flame on each tile, which is also what decides the damage.
- [x] **6. Grass.**  The grass floor in the springtime level doesn't really look like grass.
  - *Decided:* Thousands of blades in clumps, with a few daisies, on a texture of grass.
- [x] **7. Paused.**  Please put the name of the level on the paused screen.
  - *Decided:* With the time of day and the weather below it.
- [x] **8. Health bars.**  In midnight, the health bars at the top are a bit too bright.
  - *Decided:* At midnight the meters have about a third of their brightness, and there is no panel behind them any more, only a dark card for each player.
- [x] **9. Game Over.**  When the game is over, darken the game world a little bit and put a "Game Over" message on the screen for about 2 seconds, during which the winning player can still take damage (and die, making it a tie game).  Once the game over message disappears, proceed to the level select screen and disable background character control (just pause the game I guess at that point).
  - *Decided:* The rules go on during the message, so the winner can still die, which makes it a tie.  The game stands still as soon as the levels are shown.
- [x] **10. Missiles.**  Heat seeking missiles shouldn't damage you if you're pressed up against a block and release it into that block - it should only destroy a block if it hits a block, without leaving a flame that can damage a player.
  - *Decided:* The block takes everything, and nobody is hurt, not even somebody leaning against it from the other side.
- [x] **11. Lightning.**  Make lightning brighter when it strikes nearby.
  - *Decided:* The closer to the board, the brighter.  Still two flashes at most.
- [x] **12. Blizzard.**  Add "Blizzard" weather.
  - *Decided:* Snow that is blown sideways in gusts, with drifting white air.  Snow settles, and things sway as in wind.
- [x] **13. Previews.**  When the user focuses an option like "Time" or "Weather" on the level select screen, show all the available options above it (as a preview only), so the user can see how many times they need to activate the control to reach the option they wanted.
  - *Decided:* The list only shows what there is and marks the current one.  Pressing the button goes on to the next, as before.
- [x] **14. Spooky woods.**  Add a new level type, which is spooky woods.  The default time should be midnight.  Permanent obstacles should be large trees with the tree canopy slightly visible above - just be careful not to block view of the game world too much with the height of the trees or the canopy overlay.  Default weather should be fog.  There should be very limited light sources present on this level - mainly the players will be relying on their torches and explosions for light.
  - *Decided:* Also in "Random", "Sequential" and "Random Choices".  Branches of the trees on the board are bare enough to see through, and leaves are half transparent.  Light comes from torches, fire, a few glowing mushrooms and the eyes.  With the classic look it uses pictures of another level.
- [x] **15. Werewolf.**  As a unique feature of the spooky woods level, 5 random destructible blocks should have a set of faintly glowing red eyes.  When all 5 of those blocks are destroyed (or removed with the hammer), it begins a werewolf event.
  - [x] The game pauses, the "camera" tilts upward to see the densely cloudy sky, and a full moon is seen briefly behind the clouds and fog before clouds cover it again.  As the moon is revealed, a spine-tingling howl is heard.  This sequence should last no more than 3-5 seconds.  The camera shifts back to normal, and the game unpauses.
  - [x] All players' torches sputter out, and the fog thickens.
  - [x] A werewolf with glowing red eyes walks up to a random border of the map where there's an empty tile.  The werewolf pauses for a short moment, then jumps over the border wall and begins attacking random players.
  - [x] A few seconds after the werewolf enters the play area, player torches reignite.
  - [x] The werewolf should aggro to a random player for 5-10 seconds before switching targets (on very large grid layouts where it would take too long to cross the map, the werewolf should stay aggro'd longer so it is less likely to just bounce back and forth in the middle of the map, never reaching a player).
  - [x] The werewolf should be a fairly fast runner, about like a player with speed +4, and it performs melee attacks which alternate between biting and swiping its claws (for claw swipes, alternate between hands).  It can destroy blocks by attacking them once.  It does a fair amount of damage to any player on its tile or in front of it when it attacks.  It can attack fairly quickly too - every 500ms.
  - [x] The werewolf should have a health bar over its head which appears only when it has taken damage.
  - [x] Once the werewolf is dead, it drops an item on the ground which is a werewolf head with visible fangs.  This item can't be destroyed - it can only be picked up.  Picking it up turns the player into the werewolf.
  - [x] The player is healed to full, loses their equipped item, and cannot pick up new items except rollerskates which make it faster.  The werewolf player can no longer drop bombs, and their "use item" and "drop bomb" buttons now perform melee attacks just like the NPC werewolf did.
  - [x] Add sound effects for werewolf actions as appropriate.  The spooky woods level will have no music, at least to start with; we'll figure that out later since nothing already in the game's music library is appropriate.  If you're unable to acquire sound effects on your own without asking me, leave the sounds out and build what you can.
  - The spooky woods level doesn't need to support 2D rendering mode for now; we'll think about 2D mode later.
  - *Decided:* After the first tries it became slower, like a player without rollerskates, and every hit now stuns it for a third of a second.  Health 60, and 7 or 8 damage for each hit, against the 100 of a player.  It sets off bombs in its way, popsicles freeze it, and it slips on banana peels.  Everything that hurts players hurts it.  Heat-seeking missiles always go for it, once it is on the board.  Blocks with eyes are only there on this level, and fewer if the board has fewer than five blocks.  A player who turned into it does twice the damage, keeps their rollerskates and can find more, can dash three tiles ahead every two seconds, does not get sick, and still kicks bombs.  The sounds were made by a script, `tools/make-werewolf-sounds.py`, and nobody has listened to them yet.

The list of 23 December 2026.  [menus-and-results.md](menus-and-results.md) has the details.

- [x] **16. Snow** was too bright.  At midnight there should be no light from above, and a blizzard needs more snow.
- [x] **17. Lightning** with a random number and length of flashes, a bang for each and thunder after them.  Storms should be noisy.
  - *Decided:* Up to six flashes, but at most three in a second.  Nobody has listened to the new sounds yet.
- [x] **18. The graveyard,** with cursed stones, zombies, and players who become zombies.
  - *Decided:* Five cursed stones, as with the eyes in the woods.  The music came later, see 39.
- [x] **19. Experiments:** holes, stopwatch, glutton, alien facehugger, turtle shell, mommet, firefighters, fire extinguisher and ghost.  Each has a switch and is off at first.
  - *Decided:* Holes come from a new item, the Bunker Buster.  Both ideas for the turtle shell are there, each with a switch.  Nobody has listened to the sounds yet, and how often things turn up and how strong they are has only been tried by the computer.

After the first tries of these, on the same day:

- [x] **20. Items became invisible** while time was stopped.
- [x] **21. Turtle shell** against a werewolf that attacks from behind.
- [x] **22. Eggs** should look like aliens instead of plants, and be less common.
  - *Decided:* 1 of 100 blocks instead of 4.
- [x] **23. Holes** hurt a little and take the player to where they started, instead of killing them.  Teleporters never lead onto a hole.  Nobody falls before their center is over the hole.
  - *Decided:* 10 damage.  Bombs, items and zombies that nobody plays are still gone.
- [x] **24. Bunker busters** with a look and sounds of their own, three charges, and without replacing the player's bombs.
- [x] **25. Armored bombs** are an item that others replace.
- [x] **26. Facehugger.**  Full healing potions cure the infection once it has let go, and damage from the front removes it before that.
- [x] **27. Zombies** at 75% of the usual speed.
  - *Decided:* Player zombies too, of the speed they had.
- [x] **28. Item drop rates** can be seen and changed under "Options".
- [x] **29. Werewolf sounds** when a player who is a werewolf gets hurt.
- [x] **30. Imps** shake and cry while the glutton can eat them.

And after the next tries:

- [x] **31. Heat-seeking missiles** get faster on straight stretches and slow down for turns.
  - *Decided:* Up to a little more than the speed of whoever fired them.  They also look for ways with few turns.  Only with smooth movement.
- [x] **32. Firefighters and extinguishers** remove bombs instead of turning them into blocks.
- [x] **33. Bomb smoke** is gone a little sooner.
  - *Decided:* After 0.45 to 1 second, instead of 0.6 to 1.3.
- [x] **34. Armored bombs** have plates of shiny silver metal instead of a turtle's shell.
- [x] **35. Eggs** have a rate of 20, twice that of the Angel of Death.
- [x] **36. An alien planet,** where eggs are six times as likely, even with the experiment off.
  - *Decided:* The classic look has the snow level in other colors.
- [x] **37. Item descriptions** that say what things do.
- [x] **38. Sparks after the full moon.**  Neither items nor players throw any when time goes on.
  - *Decided:* The age of a pizza was never reset.  It just does not get older while time stands still, which a test checks now.

- [x] **39. Music** for the woods, the graveyard and the alien planet.  All that was written stays in a library.
  - *Decided:* One of two songs in the graveyard, the same for everybody.
- [x] **40. Faster music** when the werewolf comes.
  - *Decided:* It starts with the howl, and is at its full strength when the werewolf lands.  When it is dead, the calm music goes on, also if a player becomes a werewolf after that.

- [x] **41. Alien Planet Coop,** a level where everybody plays together: the landing, a cave and a boss.
  - *Decided:* [co-op.md](co-op.md) has all of it.  How hard it is was only tried with bots, and nobody has listened to the music and the sounds yet.

- [x] **42. The faster music stays** for the rest of the round once the werewolf has been called, instead of what 40 says.  Picking up a Werewolf Head never starts it.
- [x] **43. The Mommet** passes on 40% of the damage instead of 20%, and has 125 health instead of 250.
- [x] **44. Crystals in the co-op level** are transparent and glow a little.

After the first real rounds of it, found in their recordings:

- [x] **45. Items that vanished** and blocks that broke with no flame near them.
  - *Decided:* A bomb that an alien or the werewolf hit burned everything in line with it, however far away, without a flame.  Now only its flames do.
- [x] **46. The boss twitched** in front of tiles that were about to burn.
- [x] **47. A calmer camera** in the cave, which stays where it is until somebody gets close to its edge.
- [x] **48. Only flames set off other bombs,** on every level.
  - *Decided:* In the original, a bomb also set off all bombs laid after it that were in line with it, however far behind the end of its flames.  That looked like bombs going off for no reason.

The evening of 23 December:

- [x] **49. Desert lights** that still jumped.
  - *Decided:* Every burning tile asked for a large light of its own, and there were only 40 for everything.  A long chain took them from the torches for a moment, and the two lights with shadows hopped from bomb to bomb.  Flames side by side share a light now, there are 72, and shadows fade from one light to the next.
- [x] **50. The stopwatch** lets all players go on in co-op levels, and holds only their enemies.
  - *Decided:* Bombs go on burning as well, and nobody is safe from them.
- [x] **51. A glutton and imps** instead of what that experiment was before, with music of their own and a large clock.
  - *Decided:* 15 seconds instead of 12, as a touch kills now.  Nobody is caught in the first 1.5 seconds.  Imps have horns in the colors of their players.  The switch has a new name in the settings file, so it is off again at first.
- [x] **52. Bots** in three strengths, for any player slot.
  - *Decided:* "+ Bot" on a free place under "Players".  People take the place of a bot if there is no other.  How hard they feel to people is not known yet, only how they do against each other.
- [x] **53. A replay viewer** with a bar to drag, marks for deaths and very rare items, and speeds from a quarter to 16 times.
  - *Decided:* The controls stay below the board instead of covering it.  Rounds recorded with older rules are shown with a warning.
- [x] **54. Three more co-op levels:** pirates, a dragon in its castle, and a train full of outlaws, with three stages each.
  - *Decided:* [co-op.md](co-op.md) has all of it, from 21 on.  Not every one ends with a boss: the train has to be stopped in time.  How hard they are was only tried with bots, and nobody has listened to the music and the sounds yet.
- [x] **55. Weapons that never run out,** one for each of them: Hand Cannon, Storm Hammer and Silver Revolver.
  - *Decided:* No other item takes their place, and whoever dies leaves them for somebody else.
- [x] **56. Hats** for the players on these levels, in their own colors.
- [x] **57. Smaller pictures** in the level choice, so that four co-op levels fit beside the others.  "Coop" is only in the heading there.

24 December, after "Please continue adding new levels":

- [x] **58. Lost Valley Coop:** guard a nest, outrun a tyrannosaur, and have it run into rocks.
- [x] **59. Toy Room Coop:** as small as toys, type words on a keyboard, find a puzzle around a toy train, and beat a jack-in-the-box.
- [x] **60. Robot Works Coop:** charge a lift, carry power cells through gates of light, and feed a machine with bombs.
- [x] **61. Sunken Temple Coop:** under water with little air, lead light over mirrors, bring a turtle through, and dazzle an angler.
  - *Decided:* All of it is in [co-op.md](co-op.md), from 39 on.  No two stages of these four have the same goal.  Each level has three songs, sounds, two kinds of enemies, a treasure and costumes of its own.
- [x] **62. Three rows** in the level choice instead of two, so that eight co-op levels fit beside the others with larger pictures.
- [x] **63. Sky Harbor Coop:** light fires in the wind, keep an airship in the air, and draw a bird's own lightning to its rods.
  - *Decided:* A ninth one, as there was time.  Its treasure moves its owner instead of hurting anybody: a hook that also gets over gaps.
- [x] **64. Crooked Carnival Coop:** a shooting gallery, musical chairs on a carousel, and a ringmaster below one of his hats.
  - *Decided:* The tenth and last new one for now.

After the first evening with people on the levels from 54:

- [x] **65. Special weapons** can be dropped by holding both buttons, show how long they need, and don't keep anybody from double healing.
  - *Decided:* The gauge is below the player, so that it isn't covered by what is picked up.  The big hammer is lifted with both hands and comes down after a quarter of a second, which is when it hits.
- [x] **66. Skull Cove:** a captain who swings from place to place, a kraken that is worth being afraid of, cannons that stop flames, and ships without sails in the air.
- [x] **67. Dragon's Keep:** whelps that attack, and a last stage that is open on three sides, with a dragon that guards itself.
  - *Decided:* Bombs count now, not only ballistas.  It blows them away where most of them are, so it takes people on two sides.
- [x] **68. Midnight Express:** more enemies, vultures, and a second train with guns on the last stage.
- [x] **69. Blocks that stay** look alike on each stage, and an option draws boxes around them.
  - *Decided:* Off unless somebody wants it.  On the Graveyard, all crypts have the same shape now.
- [x] **70. Order around the board,** also when a replay is dragged.
- [x] **71. Not harder than it has to be with eight.**  Bosses and waves grew with every player, although more than four are in each other's way.

After the second evening:

- [x] **72. Enemies that did nothing:** whelps, drones, jellies and clowns, and gunners with somebody right beside them.
  - *Decided:* Recordings can be searched for more of that with a small program.
- [x] **73. The tyrant** doesn't come alone.
- [x] **74. The Magic Wand** finds the nearest enemy by itself, and one can see the rabbit.
  - *Decided:* It had always worked, but in 3D the enemy went on looking like itself.
- [x] **75. Clear borders,** and large things that are as large as their tiles.
  - *Decided:* The ground is darker where nobody can go, instead of a wall that would hide something.
- [x] **76. Light** around ways out and above every Resurrection, and the task of a stage on the pause screen.
- [x] **77. Belts** at the carnival run smoothly, no nest floats in the air, and nobody can take what lies on the desk for a floor.

New levels, and another look at the old ones:

- [x] **78. Layouts and enemies checked again.**  Bots played hundreds of rounds, and every stage was compared with the tiles below it.
  - *Decided:* Nobody gets stuck at the corner of a belt any more, buzzards don't sit down beside the ground, bots keep away from what a turtle is about to do, and somebody comes back on a stage without blocks as well.
- [x] **79. Nine more levels for everybody against everybody,** at places of the co-op levels and with their weapons.  See [new-arenas.md](new-arenas.md).
  - *Decided:* They are drawn for the size that is set, instead of having maps.
- [x] **80. Eggs** on the co-op level of the Alien Planet as well, whatever the experiments say.
- [x] **81. A feast looks the same everywhere,** dark and tidy, so that candy can be seen.
- [x] **82. The version** in a corner of the main menu.
