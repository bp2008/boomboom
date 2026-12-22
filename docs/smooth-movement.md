# Smooth movement

A prototype to find out whether BoomBoom should keep its steps from tile to tile.  It is on unless you switch it off with "Movement" under "Options", or in the pause menu during a round.  The classic movement is untouched, and still matches the Java game step for step.

These are the decisions made for it.  The numbers are used in `crates/rules/src/smooth.rs` too, and `crates/rules/src/smooth/tests.rs` tests nearly all of them.

## The main idea

**1. The tile your middle is on is your tile.**  You can stand across two tiles, but for fire, items, bombs and everything else that belongs to a tile, only the one with your middle on it counts.  You are never on more than two tiles, because you always walk along the lanes between the barriers.

## Walking

**2. Speed** is the same as in steps: 200 ms per tile, and 10% less for every pair of rollerskates.

**3. Corners are forgiving.**  You stop wherever you let go.  If you then turn towards an opening while not quite in front of it, you slide over to it first.  This works from anywhere on the opening's own tile, and from the neighbouring tile once you are a quarter of a tile towards it.  Closer to the middle of that neighbouring tile, or right in it, you just turn to the wall.

**4. Two directions at once** turn you at the first opening, so you can hold the next direction early.  Of two opposite directions the last one pressed counts.  A stick only counts as diagonal if its lesser direction is at least half of the greater one, and pushing it halfway walks slower, as before.

**5. Players touch** when their middles are less than half a tile apart, even on different tiles.  That goes for disease, popsicles and the aura of whoever has the angel.  Players still walk through each other.

## Fire and items on the floor

**6. Fire** hurts you only if your middle is on a burning tile.  Being partly on it is safe, and being on two burning tiles does not hurt twice.

**7. Items** are picked up when your middle gets onto their tile.

## Bombs

**8. Dropping:** a bomb goes in the middle of your tile, not where exactly you stand.  You can walk off it in either direction, but not back onto it.  If somebody else's bomb appears next to you while you are partly on its tile, you can stay or walk away.

**9. Kicking:** you kick a bomb by walking against it from the middle of the tile next to it.  You cannot follow until its middle has left the tile, so there is a very short pause.

**10. Rolling bombs** block two tiles: the one they are on and the one they are rolling onto.  They stop at the same things as before (blocks, bombs, items, and players whose middle is on the tile), always in the middle of a tile.

**11. Kicking a rolling bomb:** between two tiles it can only be sent back the way it came.  Sideways kicks work only while it lies still in the middle of a tile.

**12. Exploding while rolling:** the blast starts from the tile the bomb's middle is on.  Likewise, only fire on that tile sets it off.

**13. Line bombs** start on your tile, and stop before a tile that has a player's middle on it.

## Items you use

**14. Hammer:** it hits the tile next to yours, in the direction you face.  You cannot build a block where somebody's middle is.  If they are only partly on the tile, the block appears and quickly pushes them back onto their own.  It does not hurt them.

**15. Auto hammer:** the block appears once you have reached the middle of the next tile, so that it cannot push you.  If you turn back, the tile you turned back from gets a block only if your middle had already reached it.

**16. Laser and hairspray** start on the tile next to yours.  You are stuck while they burn, as before, and slide to the middle of your tile meanwhile, so that the beam comes out of you.

**17. Popsicles** freeze you right where you are, even between two tiles.  Only a new block (14) can still move you.

**18. Missiles, launching:** they start from exactly where you are, and ignore everything on your tile until they have left it.  Otherwise one fired while standing on your own bomb would set it off.

**19. Missiles, hitting:** they glide along the lanes and look for a new way on every tile.  They explode when their nose gets onto a tile with a block, bomb, fire or item, or when they touch (5) anybody but the one who fired them.

**20. Missiles, damage:** everybody whose middle is on the tile that was hit, and everybody touching the missile, gets the full damage.  As before, this can include you.

**21. Bananas:** you slip when your middle gets onto the peel's tile, and slide until something is in the way or the time is up.  Eating a banana does not make you slip on its peel right away, but coming back to it does.  If a portal swaps you while you slide, you first slide to the middle of the new tile, then on in the same direction.

**22. Teleporter and portal:** the teleporter puts you in the middle of a tile.  The portal swaps exact places, so you may appear between two tiles.  Whoever lands on an item by portal picks it up, as before.

## The big ones

**23. Angel of Death:** it strikes the strip five tiles wide around the tile its target's middle was on when it was summoned, as before.  You are hit if your middle is in the strip, so leaning into it from outside is safe.  Barriers there disappear, and you can walk through the new openings at once.

**24. Earthquake:** missiles disappear, and you can walk until the tiles are shuffled, as before.  At that moment players and bombs jump to the middle of their tile and travel with it.  Bombs that were rolling keep rolling from their new place.  Nobody can end up between two tiles that no longer belong together.

## Looks

**25. Walking** shows two strides and sounds one footstep per tile.

**26. Drawing** lags up to 5 ms behind the rules, so that movement looks even at any frame rate.

**27. Switching during a round** puts everything in the middle of its tile.

## Worth watching while playing

- Whether standing half in the fire without harm (6) feels fair or wrong.
- Whether dodging got too easy, since you no longer need a whole step to get out of the way.
- Whether the corner help (3) helps too much or too little.
- Whether the pause after a kick (9) is annoying.
