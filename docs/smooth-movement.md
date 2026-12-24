# Smooth movement

The normal way to move in BoomBoom, tried and approved in December 2026.  It is on unless you switch it off with "Movement" under "Options", or in the pause menu during a round.  The classic movement is untouched, and still matches the Java game step for step, but for two rules about flames that changed for both: blocks built into them stop them (14), and only they set off other bombs ([to-do list](todo.md), 48).

These are the decisions made for it.  The numbers are used in `crates/rules/src/smooth.rs` too, and `crates/rules/src/smooth/tests.rs` tests nearly all of them.

## The main idea

**1. The tile your middle is on is your tile.**  You can walk in any direction and stand anywhere your body fits: a square six tenths of a tile wide.  So between two barriers there is a fifth of a tile of room to either side, and wherever blocks or barriers are missing you can go straight across.  You may be on up to four tiles at once, but for fire, items, bombs and everything else that belongs to a tile, only the one with your middle on it counts.  Bombs, missiles and the werewolf still keep to the lanes in the middle of the tiles.

## Walking

**2. Speed** is the same as in steps: 200 ms per tile, and 10% less for every pair of rollerskates.  It is the same in every direction, so a diagonal is not faster.  Whoever walks against a wall at an angle slides along it, at full speed up to about 45 degrees and slower the more they walk against it.

**3. Corners are forgiving.**  You stop wherever you let go.  If you then turn towards an opening while not quite in front of it, you slide around the corner first.  This works from anywhere on the opening's own tile, and from the neighbouring tile once you are a quarter of a tile towards it.  Closer to the middle of that neighbouring tile, or right in it, you just turn to the wall.

**4. Two directions at once** walk diagonally.  Between barriers this turns you at the first opening, so you can hold the next direction early.  Of two opposite directions the last one pressed counts.  A stick walks exactly where it points, and pushing it halfway walks slower, as before.  If it points less than about 27 degrees away from straight on, you slide along the walls and past the openings beside you, because then your thumb is probably just a little off.

**5. Players touch** when their middles are less than half a tile apart, even on different tiles.  That goes for disease, popsicles and the aura of whoever has the angel.  Players still walk through each other.

## Fire and items on the floor

**6. Fire** hurts you only if your middle is on a burning tile.  Being partly on it is safe, and being on two burning tiles does not hurt twice.

**7. Items** are picked up when your middle gets onto their tile.

## Bombs

**8. Dropping:** a bomb goes in the middle of your tile, not where exactly you stand.  You can walk off it in any direction, but not back onto it.  If somebody else's bomb appears next to you while you are partly on its tile, you can stay or walk away.

**9. Kicking:** you kick a bomb by walking against it, which works diagonally too.  You cannot follow until its middle has left the tile, so there is a very short pause.

**10. Rolling bombs** block two tiles: the one they are on and the one they are rolling onto.  They stop at the same things as before (blocks, bombs, items, and players whose middle is on the tile), always in the middle of a tile.

**11. Kicking a rolling bomb:** between two tiles it can only be sent back the way it came.  Sideways kicks work only while it lies still in the middle of a tile.

**12. Exploding while rolling:** the blast starts from the tile the bomb's middle is on.  Likewise, only fire on that tile sets it off.

**13. Line bombs** start on your tile, and stop before a tile that has a player's middle on it.

## Items you use

**14. Hammer:** it hits the tile next to yours, in the direction you face.  You cannot build a block where somebody's middle is.  If they are only partly on the tile, the block appears and quickly pushes them off it.  It does not hurt them.  A block built in a flame stops it: everything behind the block goes out.  This goes for the auto hammer too.

**15. Auto hammer:** the block appears once you are completely off the tile behind you, so that it cannot push you.  If you turn back, the tile you turned back from gets a block only if your middle had already been on it.

**16. Laser and hairspray** start on the tile next to yours.  You are stuck while they burn, as before, and slide to the middle of your tile meanwhile, so that the beam comes out of you.

**17. Popsicles** freeze you right where you are, even between two tiles.  Only a new block (14) can still move you.

**18. Missiles, launching:** they start from exactly where you are, go to the middle of the lane first, and ignore everything on your tile until they have left it.  Otherwise one fired while standing on your own bomb would set it off.

**19. Missiles, hitting:** they glide along the lanes and look for a new way on every tile.  They explode when their nose gets onto a tile with a block, bomb, fire or item, or when they touch (5) anybody but the one who fired them.

**19a. Missiles, speed:** they start at half the speed of whoever fired them, as before.  On a straight stretch they get faster with every tile, up to 2.2 times that after about five tiles, which is a little faster than that player walks.  They slow down in time for the next turn, and take it at the speed they started with.  Of all ways that are equally short they take the one with the fewest turns.  With the classic steps they fly as they always did.

**20. Missiles, damage:** everybody whose middle is on the tile that was hit, and everybody touching the missile, gets the full damage.  As before, this can include you.  A missile that hits a block only destroys the block and hurts nobody, however close they are.

**21. Bananas:** you slip when your middle gets onto the peel's tile, and slide up, down, left or right until something is in the way or the time is up.  A corner that you only touch does not stop you.  Eating a banana does not make you slip on its peel right away, but coming back to it does.

**22. Teleporter and portal:** the teleporter puts you in the middle of a tile.  The portal swaps exact places, so you may appear between tiles.  Whoever lands on an item by portal picks it up, as before.

## The big ones

**23. Angel of Death:** it strikes the strip five tiles wide around the tile its target's middle was on when it was summoned, as before.  You are hit if your middle is in the strip, so leaning into it from outside is safe.  Barriers there disappear, and you can walk through the new openings at once.

**24. Earthquake:** missiles disappear, and you can walk until the tiles are shuffled, as before.  At that moment players and bombs jump to the middle of their tile and travel with it.  Bombs that were rolling keep rolling from their new place.  Nobody can end up between two tiles that no longer belong together.

## Looks

**25. Walking** shows two strides and sounds one footstep per tile.

**26. Drawing** lags up to 5 ms behind the rules, so that movement looks even at any frame rate.

**27. Switching during a round** puts everything in the middle of its tile.

**28. Looking:** what you use still goes up, down, left or right, namely where you look.  On a diagonal you go on looking where you did before.  Your figure turns a little towards where you really walk, but one can always see which of the four ways it looks.

## Worth watching while playing

- Whether standing half in the fire without harm (6) feels fair or wrong.
- Whether dodging got too easy, since you no longer need a whole step to get out of the way.
- Whether the body (1) should be smaller, for more room between the barriers.
- Whether the corner help (3) helps too much or too little.
- Whether the pause after a kick (9) is annoying.
