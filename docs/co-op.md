# Co-op levels

Levels where all players are on the same side, against others who walk by themselves.  There are nine: "Alien Planet Coop", "Skull Cove Coop", "Dragon's Keep Coop", "Midnight Express Coop", "Lost Valley Coop", "Toy Room Coop", "Robot Works Coop", "Sunken Temple Coop" and "Sky Harbor Coop".  The rules they share are in `crates/rules/src/coop.rs`, those who play by themselves in `brain.rs`, and what the first one looks like in `crates/game/src/scene/expedition.rs` and `invaders.rs`.  Where to find the others is in 35.

## What is different there

**1. Everybody wins or loses together.**  A round is won when the last stage is, which for most means that a boss is dead.  It is lost when all players are dead at the same moment, or when time is up where there is a limit.  Neither counts as a win, loss or tie for anybody, as scores are about who beats whom.

**2. Items against other players** never turn up: Angel of Death, Holy Chalice, Portal, Earthquake, Werewolf Head, Glutton, Mommet, Firefighters, Fire Extinguisher, Ghost and Bunker Busters.  That is also so if experiments or drop rates say otherwise.  Alien eggs only turn up on their own planet, where they always do, and never instead of a Resurrection.

**3. Heat-Seeking Missiles, Popsicle and Twin Pop** leave friends alone, and go for aliens and the boss.  Bombs, laser, hairspray and bananas still hurt or trip everybody.

**4. Boards have their own shape and size.**  The grid size under "Options" does nothing.  Whatever is not part of a board counts as a wall.

**5. Stages.**  A level has several, one after the other.  A text at the bottom says at the start of each what there is to do, and later how much of it is left.  Once all who are alive stand in the exit, the next one begins.  On some stages the way there has to be opened first.  Everybody keeps their health, item and strength.  Whoever is dead stays dead, and can be brought back in the next stage.

**6. The camera** shows all of a stage if it fits.  In the cave it follows the players instead, and moves away as they spread, so that everybody who is alive stays in the picture.  It stays where it is until somebody gets within 3 tiles of its edge.  Then it makes one gentle move that leaves them room the way they are going.  It only comes closer again once it has been much too far away for 2.5 seconds.  The classic look does the same.  The numbers are at the top of `eye.rs`.

**7. Resurrection.**  As long as anybody is dead, the next block that breaks has a Resurrection in it, whatever it would have had, until there are as many of them as dead players.  Whoever walks over one brings back the player who has been dead for longest, at the entrance of the stage, with full health and everything they had.  Nothing can hurt them for the first 2 seconds.  Fire burns it like any other item, and then the next block has one again.

**8. Bots** play along, and count like everybody: the round is only lost once they are dead as well.  They follow to the exit, and go for a Resurrection before almost anything else.  When there is nothing to do close to them, they look for something further away.

**8a. No way back** is left when all blocks are gone and nobody has a hammer.  That is meant to be so.

## Choosing one

**9. Beside the others.**  Co-op levels have a part of their own on the right of the level choice.  "Co-op Levels" under "Options" can hide them, or show nothing else.

**10. "Random" and "Sequential"** leave them out, unless "Random Choices" has them switched on, or only co-op levels are shown.

## Alien Planet Coop

**11. The landing.**  The players have just left their ship, and start at random places in an empty square of 4 by 4 tiles below its lift.  Beside it is a board of 21 by 21 tiles.  The mouth of the cave is above its upper right corner.

**12. The first aliens** come 20 to 30 seconds after the start, and then every 22 seconds.  They climb over any border that nobody stands close to, and nothing can hurt them until they are down, 1.3 seconds later.

**13. Two kinds.**  Raiders are quick and thin, and have 8 health.  Brutes are slow and hit harder, and have 20.  From the fourth wave on some of those are among them.  Both break blocks with their claws, and both are hurt by everything that hurts players.  With every wave they get a little stronger and larger.  At most two more of them than there are players are there at once.

**14. The cave** is 50 tiles long and 11 wide.  Aliens come from above and below, close to where the players are, every 18 seconds, or up to 24 for fewer than six players.

**15. The lair** is 15 by 15 tiles.  The players come in at the top, and the boss waits at the bottom, for 2.6 seconds.

**16. The boss is a player,** for the rules.  It lays bombs, kicks them, and picks up and uses items like anybody else.  It has no attacks of its own, and its own bombs hurt it.  It has 100 health, and 48 more for each player.  With more players it also begins with more bombs, longer flames and more speed.  It decides what to do 12 times a second, always knows where the players are, and gets out of the way of what is about to blow up, if it can.  It sticks to where it is going when there is time enough to get past a bomb, and waits for a moment before it turns round twice.

**17. How hard it is** was tried with bots, 24 rounds for each number of players.  They won 7 with two players, 15 with three, 12 with four, 9 with six and 6 with eight, mostly because many of them blow each other up.  A round takes them 5 to 8 minutes on average.  Players who talk to each other should do better.  All the numbers to change are at the top of `coop.rs`, in `send_wave` and in `Player::boss`.  To try the bots again:

    cargo test --release -p boomboom-rules courses -- --ignored --nocapture

**18. Music.**  Each stage has a song of its own from `crates/music`.  The first is "Two Moons" of the other alien planet as a march, and the last knows the tune of "Hatchery".  The sounds come from `tools/make-coop-sounds.py`.

**19. Over a network** all of this works as in other rounds.  The boss and the aliens are part of the rules, so every computer works them out for itself.  Recordings hold the same as always.

**20. Crystals** can be seen through and glow a little, in all three stages.  Those on the board also light up the ground around them.  The other alien planet still has solid ones.

## Stages that are drawn

![the nine stages of these three levels](co-op-levels.jpg)

**21. Drawings.**  The stages of the three newer levels are drawn with letters in `crates/rules/src/maps.rs`, where a list at the top says what each letter means.  So they can have any shape, barriers wherever somebody wants them, and things that are several tiles large: wrecks, skulls, trees, masts, cages, skeletons and boilers.  Which of the other tiles have a block is new every round.

**22. Water, lava and gaps** can't be walked on, but flames and shots get across.  Bridges lead over them.  Bombs that are kicked stop in front of them.

**23. Targets** have to be hit with anything that hurts: beacons, guns, winches, ballistas and valves.  Each has a golden arrow above it until it is.  They stop flames like any other block that is there to stay, and enemies leave them alone.

**24. Red marks on the ground** show where something is about to hit, 0.7 to 2.8 seconds before it does.  It hurts players and their enemies alike.

**25. Treasures.**  Each of these levels has a weapon that is found nowhere else, in a block on the first stage.  Rounds with more than four players have two.  It never runs out, and no other item takes its place, as whoever has it leaves the others lying there.  Whoever dies drops it, with a golden ring around it.  One that nobody holds comes along to the next stage.  63 and 64 say what else there is to know.
  - **Hand Cannon** (Skull Cove): a ball that flies straight on until it hits something, 22 damage and flames all around, every 1.7 seconds.
  - **Storm Hammer** (Dragon's Keep): breaks all blocks around, and lightning hits up to 7 enemies within 5 tiles for 16 each, every 4.2 seconds.  It takes a quarter of a second to come down.
  - **Silver Revolver** (Midnight Express): six quick shots with 7 damage each, and 1.5 seconds to load.

**26. Enemies.**  Pirates, outlaws and skeletons run after the players and hit them.  Gunners and bandits stop, aim along their row or column where everybody can see it, and fire.  Skeletons fall to pieces and get up again 6.5 seconds later, unless somebody hits the bones as well.  Whelps are small dragons that fly over everything, spit fire three tiles far at whoever is in line with them, and circle until they can do it again.  Vultures come after everybody on the train.

**27. Costumes.**  Everybody wears a hat in their own color: tricorns, helmets with a plume, or hats with a wide brim.

## Skull Cove Coop

**28. The beach** has a river with three bridges, a wreck and a stone skull.  Destroy the three signal beacons, and the ship on the right lowers its gangplank.

**29. The broadside.**  Two ships lie side by side, with three planks between them.  Four guns on the other one fire at the players until each is hit.  The fewer are left, the less often.

**30. The flagship.**  Its captain is a boss like the one in 16, but with a Hand Cannon.  He swings over the deck on a rope, lands next to somebody and kicks the bombs there away, and fires a broadside of cannonballs.  So he can't be shut in, and never stays in a corner.  The arms of a kraken come down from any of the four sides, nine tiles long, and two at once, or three when the captain has lost half of his health.  Blocks that they crush leave no items.

## Dragon's Keep Coop

**31. The gate.**  Three winches hold up the drawbridge over the moat.  Destroy them and walk into the castle.  **The depths** are 41 tiles long, with three rivers of lava and rocks that fall from the ceiling.  The camera follows as in 6.

**32. The dragon** lies on its gold in a lake of lava, with the shore on three sides of it.  Every flame that gets to it hurts, and four ballistas around the shore hurt it a lot more.  Each takes 15 seconds to load again.  It breathes fire over a wide part of one side, sweeps the shore with its tail, strikes with its claw, and spits lava.  It spits at whoever hides from its breath behind a pillar.  Bombs beside it don't stay there for long: where most of them are, it spreads its wings and blows them away.  But it can only do that on one side at a time.  Its claw rests on the shore for a moment after a blow, and is hurt twice as much there.

## Midnight Express Coop

**33. The cars** are open from above, with bars, seats and stoves.  **The roofs** are next.  When the whistle blows, a signal bridge comes along that is low over one half of the train, so everybody has to get to the other half within 2.8 seconds.

**34. The engine.**  The bridge ahead is broken.  Four brake valves have to be hit within two and a half minutes, which a clock shows, or the round is lost.  Two or three people get a little more time.  Raiders have a train of their own on the track above.  Their guns turn to where they are about to fire across the engine, and they throw dynamite.  There is no boss.

## About these three

**35. Where they are.**  Dangers are in `threats.rs`, shots in `shots.rs` and treasures in `relics.rs`, all in `crates/rules/src`.  In `crates/game/src/scene`, `pirates.rs`, `castle.rs` and `train.rs` have the places, `foes.rs` the enemies and hats, `dragon.rs` the dragon, and `perils.rs` everything that moves and hits.  Nothing of it was drawn or bought: all shapes are made by the program when it starts.

**36. How hard they are** was tried with "Hard" bots, 8 rounds each for two, four and eight players.  All levels are in 65.  Bots see every mark at once and never get in a panic, so it says more about how the levels compare than about how people will do.  To try again:

    cargo test --release -p boomboom-rules --lib level_tests::watch -- --ignored --nocapture

**37. Music and sounds.**  Each of the nine stages has a song of its own, written in `crates/music/src/voyages.rs`.  They are in `assets/music/library/listen.html` with all others.  The sounds come from `tools/make-saga-sounds.py`.

**38. The classic look** shows these levels too, with the pictures of older levels in other colors, and simple ones for water, bridges and targets.

## Lost Valley Coop

**39. The nest** of eggs in the middle has to be there after 58 seconds, which a clock shows.  Raptors plunder it unless somebody is close enough to annoy them.  If it is lost, so is the round.  If not, a tree falls over the ravine as a bridge.  Raptors leap over two tiles, and spitters spit acid along their row or column.

**40. The canyon.**  A tyrannosaur comes after everybody from the left, faster if they are far ahead.  Whatever it gets to is gone, and its bite does 34 damage.  A bomb right in front of its nose holds it up for 2.6 seconds, but not again for the next 6.

**41. The tyrant** is three tiles wide and walks on the board.  It runs at whoever is in line with it, which red marks show, through blocks and pillars.  Only large basalt rocks stop it.  Then it is dazed for 4.6 seconds, and everything hurts it twice as much.  The volcano behind it throws stones, and raptors and spitters come to its help every few seconds.

## Toy Room Coop

**42. The desk.**  A monitor shows the word BOMB, and then another one.  Whoever steps on the letters of the keyboard in that order types them.  A cat behind the desk strikes with its paws.  Tin soldiers fire corks, and mice run straight ahead until they have to be wound up again.

**43. The carpet.**  Six pieces of a puzzle are hidden in blocks and make a bridge over spilled milk.  A toy train goes round and round, and runs over whoever is on its rails.  A bomb there throws it off them for 5 seconds.

**44. The toy box.**  A jack-in-the-box rattles below one of its hatches, comes out for 8.6 seconds at most, and punches along a lane three tiles wide.  It can only be hurt while it is out.  Below half of its health, a second hatch rattles too.

## Robot Works Coop

**45. The loading bay.**  The lift has to be charged for 40 seconds, faster with more people on it, and not at all while a robot is.  Rams come out of the walls, and conveyor belts carry everything along.

**46. The assembly line.**  Power cells have to be carried to their sockets.  Whoever has one can't use an item, and drops it when hit hard or dead.  Gates of light go on and off every 2.3 seconds.

**47. The core** has armor against everything.  But it swallows what lies on the belts that lead into its four mouths, so it has to be fed with bombs.  Then it shuts them, turns the belts round, and spits hot slag along them.  Its eye sweeps the hall with a beam that stops at every pillar and block.

## Sunken Temple Coop

**48. Air.**  Everybody wears a diving helmet, and has air for 45 seconds.  A bar above the head shows what is left once some is gone.  There is more where bubbles rise from the ground.  Without any, it is 6 damage a second.

**49. The sunken gate.**  A ray of light comes in from the left.  Mirrors lead it on, and explosions turn them.  Blocks and pillars are in its way, and enemies don't like to stand in it.  Once it has been on the eye of the gate for 1.5 seconds, the way there opens.

**50. The drowned halls.**  A turtle swims along the shining pearls to the arch at the end, but only while somebody is within three tiles, and nothing is in its way.  Crabs and jellyfish are after it.  There is always air beside it.  If it dies, the round is lost.

**51. The abyss.**  An angler swims around the board where nobody can hurt it, rushes across it along three rows or columns, or breathes in, and draws people and bombs towards its mouth.  It chokes on bombs.  Crystals shine for 15 seconds after something has hit them.  With two to four shining at once, depending on how many play, it falls on the board and lies there for 9 seconds.

## About these four

**52. Their treasures** follow 25:
  - **Boomerang** (Lost Valley): flies seven tiles ahead and back again, through everybody in its way, and opens the first block it hits.
  - **Bubble Blaster** (Toy Room): the first enemy ahead floats in a bubble for 3.6 seconds.  It bursts with whoever is in there when somebody touches it.
  - **Rail Gun** (Robot Works): 22 damage to everybody up to the next wall, through up to three blocks, every 2.6 seconds.
  - **Trident** (Sunken Temple): a wave three tiles wide and seven long.  It does 14 damage, sweeps enemies and bombs along, and breaks a block in each of its lanes, every 1.7 seconds.

**53. Where they are.**  In `crates/rules/src`: `ward.rs`, `chase.rs` and `beast.rs` for the valley, `toys.rs` and `jack.rs`, `robots.rs` and `overseer.rs`, and `temple.rs`.  In `crates/game/src/scene`: `valley.rs`, `toys.rs`, `factory.rs` and `sunken.rs` have the places, and `saurs.rs`, `playthings.rs`, `machines.rs` and `depths.rs` what moves there.  Their songs are in files of the same names in `crates/music/src`.

**54. How hard they are** is in 65.  Nobody has listened to their music and sounds yet.

## Sky Harbor Coop

**55. The harbor.**  Two islands, with bridges between them.  Bombs light the signal fires.  Every so often a gust of wind comes from one of the four sides, and when it is over, it has put out each fire that has no block or pillar right before it.  They also burn out by themselves after 26 seconds.  Once three of them burn at the same time, or four with more than two players, an airship arrives and lets its gangway down.  The wind pushes everybody who stands in the open.

**56. The airship** has four engines.  Gremlins gnaw at them, and they stop when hit.  Whoever stands beside one that has stopped repairs it.  A bar shows how far the ship has come, and with all four it takes 70 seconds.  Without any it sinks, and the round is lost after 20 seconds of that.  One is enough to stay up, and with more it climbs again.  It is night, and there is a thunderstorm.

**57. The storm roc** circles above its peak, where nobody can hurt it.  It dives along three lanes, beats its wings so that everything slides away from it, and calls lightning down on whoever it looks at.  Lightning that comes down within two tiles of a rod charges it for 22 seconds.  With two to four charged at once, depending on how many play, the roc falls into its nest and lies there for 9 seconds.

**58. The Grapnel** is the treasure here, as in 25.  Its hook flies up to eight tiles ahead and pulls its owner to whatever it holds on to, also over gaps, every 1.3 seconds.  An enemy it catches comes to its owner instead.

**59. The rest.**  In `crates/rules/src` it is in `harbor.rs`, in `crates/game/src/scene` in `skyport.rs` and `aloft.rs`, and the songs are in `crates/music/src/sky.rs`.  Everybody wears a leather cap with goggles, and a scarf in their own color.

## Crooked Carnival Coop

**60. The midway.**  Tin ducks ride by on three belts.  Bombs hit them, a golden one counts for three, and a black one explodes.  With 15 points and 8 more for each player, the bridge over the canal comes down.  Clowns throw pies that cover the screen of whoever they hit with cream, and hounds made of balloons burst.

**61. The carousel** has two rings that turn against each other.  Whenever the music stops, everybody needs a seat within four seconds, before the clowns take them.  Seats are the tiles in the light.  Whoever stands gets hurt, and after five good rounds the way is open.

**62. The big top.**  The ringmaster hides in one of several hats, which change places faster and faster.  Blow up the right one, and he lies there for 7.5 seconds.  The wrong one makes him laugh.  The treasure is the **Magic Wand**: it turns the nearest enemy into a rabbit for 6.5 seconds, up to eight tiles away in any direction, whatever is in between.  The rabbit hurts nobody and leaves an item behind.  If nobody is there, or a boss is straight ahead, the magic flies ahead instead, hurts the boss or opens a block.  All of this every 4 seconds.  The rules are in `carnival.rs`, the places in `fairground.rs`, whoever lives there in `showfolk.rs`, and the songs in `crates/music/src/carnival.rs`.

## After the first evening with people

**63. Special weapons** can be put down: hold the bomb and the item button for 0.9 seconds.  "Dropping Weapon" and a bar above the player show how far that is.  Whoever has put one down doesn't pick it up again for 1.5 seconds.  Double healing works at once for whoever holds one, and doesn't replace it.

**64. How long until it can be used again** is shown below its holder, and on their card at the top, where the picture is covered less and less.  The revolver shows its six chambers instead, and a bar while it is being loaded.

**65. How hard they are now,** as rounds won out of 8 by "Hard" bots with two, four and eight players.  With so few rounds, one more or less means nothing.  More than four players count for half when it is decided how much a boss can take and how many enemies come.

| Level | 2 | 4 | 8 |
|---|---|---|---|
| Skull Cove | 4 | 5 | 3 |
| Dragon's Keep | 5 | 7 | 8 |
| Midnight Express | 5 | 4 | 6 |
| Lost Valley | 3 | 6 | 5 |
| Toy Room | 8 | 8 | 6 |
| Robot Works | 6 | 8 | 6 |
| Sunken Temple | 6 | 6 | 6 |
| Sky Harbor | 4 | 7 | 4 |
| Crooked Carnival | 5 | 8 | 8 |

**66. What is there to stay.**  Each stage has a single model for all blocks of one tile that nothing can break: a square one with a symbol on it.  Those of several tiles are large things that nobody would mistake for a crate.  They are in `crates/game/src/scene/bulwarks.rs`.  For whoever still can't tell, "Outline Unbreakable Blocks" in the pause menu and under "Graphics" draws a box around each, in both looks.  It is off at first, and in `outline.rs`.

**67. Around the board** things stand in rows and pairs instead of anywhere, nothing lies on rails or in walls any more, and all of it stays where it is when a replay is dragged.

## After the second evening

**68. Enemies that did nothing.**  Whelps, drones and jellies never got a target when they came by themselves, so they stayed where they were.  Clowns almost always missed, and whoever stood right beside a gunner was safe.  Now all of them come after somebody and hurt them, which a test checks for each kind.  `cargo run --release -p boomboom-replay --example foes -- FILE...` reads recordings and shows how far each kind of enemy went on each stage, how often it attacked, and how much of that hit.

**69. Where one can walk.**  The ground is darker wherever nobody can go, right up to the edges of the tiles, whatever the shape of an island or a deck is.  That goes for the tiles below large things as well.  A test compares the size of those things with the tiles that they take.

**70. Ways out** have a green line around them from the beginning.  Once they are open, light rises from it.  A Resurrection that lies somewhere has a beam of golden light above it.  Both are in `beacons.rs`, and the classic look has simple ones.

**71. What there is to do** can be read again on the pause screen, together with how much of it is left.  Special weapons say what they do for five seconds when somebody picks them up.

**72. The dead** don't keep a disease on co-op levels, and don't give it to anybody.

**73. Places for everybody against everybody.**  One place of each co-op level is an ordinary level as well, together with its weapon.  [new-arenas.md](new-arenas.md) says how.
