# Nine more levels for everybody against everybody

Each co-op level lends one of its places to an ordinary level.  It has that place's look, its music, what goes on there, and its special weapon.

| Level | Comes from | What is on the board | What happens | Weapon |
| --- | --- | --- | --- | --- |
| Skull Cove | the two ships | water between two decks, with planks across | cannons fire along a line | Hand Cannon |
| Dragon's Keep | the depths | two rivers of lava with bridges | stones fall from the ceiling | Storm Hammer |
| Midnight Express | the roofs | gaps between cars, and between trains on high boards | a gantry sweeps over a part of the train | Silver Revolver |
| Lost Valley | the foot of the volcano | pools of lava | rocks fall out of the sky | Boomerang |
| Toy Room | the carpet | a railway in a ring | a toy train, which a bomb on the rails stops | Bubble Blaster |
| Robot Works | the assembly line | two belts | gates of light go on and off | Rail Gun |
| Sunken Temple | the halls | holes in the floor, and places with air | tentacles, and air that runs out | Trident |
| Sky Harbor | the harbor | islands with bridges | lightning, and wind that pushes everybody | Grapnel |
| Crooked Carnival | the carousel | rings of belts | burning hoops roll across | Magic Wand |

![all nine of them](new-arenas.jpg)

## Boards

**1. Any size.**  They have the size that is set under "Options", like the first ten levels.  Nothing is a fixed map: `arena.rs` in `crates/rules` draws the rivers, rails and belts for the board at hand.  On higher boards the ships lie beside each other instead of behind each other, there are two or three trains, and so on.

**2. Small boards** have less of it.  Where there isn't enough room, there is only the ordinary board, together with the look, the dangers and the weapon.

**3. Fair.**  Every board looks the same from both of its ends.  Everybody can get everywhere once the blocks are gone, and nobody starts on a belt, on rails or below a gate.  Tests check that for all odd sizes from 3 by 3 to 41 by 31.

**4. What holds the place together stays.**  Earthquakes, Bunker Busters and the walls that the Angel of Death leaves behind don't change bridges, belts, rails or places with air.

## What goes on

**5. Nothing hits anybody in the first 15 seconds.**  Then it goes on until somebody has won.  Every blow is announced on its tiles, in the same way as on the co-op levels.

**6. The weapon** is in a block near the middle.  It never runs out, but it takes a while to load.  Nothing can take its place, and if its owner dies, it lies there for somebody else.

**7. Against players** some weapons work differently.  A bubble holds somebody for less than two seconds.  The grapnel pulls them over.  The wand makes a rabbit of them for three and a half seconds: it can hop, but it can't lay bombs, and everything hurts it twice as much.  Nobody can be caught or turned again right away.

**8. The wand** hurts a little as well.  Without that, rounds of bots at the carnival took twice as long as everywhere else.

## Around the boards

**9. The scenery is made to measure.**  Hulls, roofs, islands and stages are built around the board when a round starts.  `arenas.rs` in `crates/game/src/scene` fills the sides with rows of things, as many as there is room for, and more of them beside high and narrow boards.

**10. Light and weather.**  The places outside follow the time of day and the weather of the round.  The caves, the works and the sunken temple keep their own light.  Clouds below the islands are never brighter than the ground on top.

## Choosing

**11. The levels are in the list** after the first ten, for "Random" and "Sequential" as well.  "Random Choices" has a column for them.  The pictures in the choice of levels are smaller, so that all 29 fit.

## Checking

**12. Speed.**  `--demo` in the `capture` build says every five seconds how many entities there are.  They have to stay about as many as they were, on every level.
