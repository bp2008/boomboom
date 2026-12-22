import com.badlogic.gdx.graphics.OrthographicCamera;
import com.badlogic.gdx.graphics.g2d.TextureRegion;
import com.brian.boomboom.BoomBoomGame;
import com.brian.boomboom.Globals;
import com.brian.boomboom.bomb.Bomb;
import com.brian.boomboom.bomb.Explosion;
import com.brian.boomboom.entity.AngelOfDeath;
import com.brian.boomboom.entity.Entity;
import com.brian.boomboom.entity.Player;
import com.brian.boomboom.gui.BoomBoomGui;
import com.brian.boomboom.gui.GuiState;
import com.brian.boomboom.input.Direction;
import com.brian.boomboom.input.InputManager;
import com.brian.boomboom.item.DiseaseType;
import com.brian.boomboom.item.Item;
import com.brian.boomboom.item.ItemType;
import com.brian.boomboom.pathfinder.Path;
import com.brian.boomboom.rocket.Rocket;
import com.brian.boomboom.settings.Settings;
import com.brian.boomboom.sound.SoundIdentifier;
import com.brian.boomboom.sound.SoundManager;
import com.brian.boomboom.sound.SoundType;
import com.brian.boomboom.util.GameTime;
import com.brian.boomboom.world.Earthquake;
import com.brian.boomboom.world.Square;
import com.brian.boomboom.world.WorldMap;
import com.brian.boomboom.world.WorldTypes;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Random;
import java.util.Set;

/**
 * Plays scripted rounds with the original Java rules, without a window, and prints a running
 * checksum of the complete game state. crates/rules/tests/matches_java.rs plays the same rounds with
 * the Rust rules and must print the same. See run.ps1.
 *
 * The original classes are used unchanged. Only what surrounds them is replaced: the clock advances
 * by 5 ms per step, chance comes from the Rust port's generator, players are scripted, sounds are
 * noted instead of played, and hash sets keep their order.
 */
public class Oracle
{
	static final int TICK_MS = 5;
	static final int CHECKPOINT = 1000;

	/** The same generator as crates/rules/src/rng.rs. */
	static class Pcg
	{
		long state;

		Pcg(long seed)
		{
			state = seed + 1442695040888963407L;
			next();
		}

		int next()
		{
			long old = state;
			state = old * 6364136223846793005L + 1442695040888963407L;
			return Integer.rotateRight((int) (((old >>> 18) ^ old) >>> 27), (int) (old >>> 59));
		}

		int below(int n)
		{
			return (int) (((next() & 0xFFFFFFFFL) * n) >>> 32);
		}
	}

	static class GameRandom extends Random
	{
		Pcg pcg = new Pcg(0);

		@Override
		public int nextInt(int n)
		{
			return pcg.below(n);
		}

		/** Only the pizza uses this, as "abs(nextInt()) % 100". */
		@Override
		public int nextInt()
		{
			return pcg.below(100);
		}

		/** Only the block layout uses this, to compare with whole percentages. */
		@Override
		public double nextDouble()
		{
			return pcg.below(1000000) / 1000000.0;
		}

		/** Only the camera shake uses this. */
		@Override
		public float nextFloat()
		{
			return 0.5f;
		}
	}

	static class Pad
	{
		Direction tapped;
		boolean[] held = new boolean[4];
		int x, y;
		Direction face = Direction.None;
		boolean bomb, use, useHeld;
		int ticksLeft;
	}

	static class ScriptedInput extends InputManager
	{
		Pad[] pads;

		@Override
		public void setWorld(WorldMap world)
		{
		}

		@Override
		public boolean isDirectionPressed(Direction dir, int player)
		{
			return pads[player].held[number(dir)];
		}

		@Override
		public float getAnalogMovementForce(int player, Direction dir)
		{
			Pad p = pads[player];
			return new int[] { p.y, -p.y, -p.x, p.x }[number(dir)] / 100f;
		}

		@Override
		public float getAnalogStickDeadZone(int player)
		{
			return 0.1f;
		}

		@Override
		public Direction getFacingDirection(int player)
		{
			return pads[player].face;
		}

		@Override
		public boolean isActionButtonPressed(int player)
		{
			return pads[player].useHeld;
		}
	}

	static class NoGui extends BoomBoomGui
	{
		NoGui()
		{
			super(null, null);
		}

		@Override
		public void LoadState(GuiState state)
		{
		}

		@Override
		public boolean BlockInput()
		{
			return false;
		}
	}

	static class NotedSounds extends SoundManager
	{
		List<SoundType> played = new ArrayList<SoundType>();

		@Override
		public SoundIdentifier PlaySound(SoundType type)
		{
			played.add(type);
			return null;
		}
	}

	static class StillCamera extends OrthographicCamera
	{
		@Override
		public void update()
		{
		}
	}

	static final Direction[] DIRS = { Direction.Up, Direction.Down, Direction.Left, Direction.Right };

	static int number(Direction dir)
	{
		for (int i = 0; i < 4; i++)
			if (DIRS[i] == dir)
				return i;
		return -1;
	}

	/** In the order of the Rust enum Sound; 100 for a fuse being lit. */
	static final SoundType[] SOUNDS = { SoundType.FootstepsTile, SoundType.FootstepsSnow, SoundType.FootstepsGravel,
			SoundType.FootstepsGrass, SoundType.Bomb, SoundType.Firecracker, SoundType.HammerCreate,
			SoundType.HammerDestroy, SoundType.HammerDestroyWorldStandard, SoundType.Hurt, SoundType.ItemHeal,
			SoundType.UseHeal, SoundType.ItemOther, SoundType.Zap, SoundType.AngelOfDeathArrive, SoundType.AngelFire,
			SoundType.Freeze, SoundType.Slip, SoundType.Earthquake };

	static int number(SoundType s)
	{
		for (int i = 0; i < SOUNDS.length; i++)
			if (SOUNDS[i] == s)
				return i;
		if (s == SoundType.Fuse)
			return 100;
		throw new RuntimeException("unexpected sound " + s);
	}

	// --- Reaching private state ------------------------------------------------------------------

	static final HashMap<String, Field> fields = new HashMap<String, Field>();

	static Field field(Class<?> c, String name) throws Exception
	{
		String key = c.getName() + "." + name;
		Field f = fields.get(key);
		if (f == null)
		{
			f = c.getDeclaredField(name);
			f.setAccessible(true);
			fields.put(key, f);
		}
		return f;
	}

	static long num(Class<?> c, Object o, String name) throws Exception
	{
		Object v = field(c, name).get(o);
		return v instanceof Boolean ? ((Boolean) v ? 1 : 0) : ((Number) v).longValue();
	}

	@SuppressWarnings("unchecked")
	static <T> T allocate(Class<T> c) throws Exception
	{
		Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
		f.setAccessible(true);
		return (T) ((sun.misc.Unsafe) f.get(null)).allocateInstance(c);
	}

	// --- State -----------------------------------------------------------------------------------

	static class Sink
	{
		long hash;
		StringBuilder text;

		void start(boolean keepText)
		{
			hash = 0xcbf29ce484222325L;
			text = keepText ? new StringBuilder() : null;
		}

		void out(long v)
		{
			for (int i = 0; i < 8; i++)
				hash = (hash ^ ((v >>> (8 * i)) & 0xFF)) * 0x100000001b3L;
			if (text != null)
				text.append(v).append(' ');
		}
	}

	/** The same values in the same order as World::write_state. */
	static void writeState(WorldMap w, long now, long rng, Sink s) throws Exception
	{
		s.out(now);
		s.out(rng);
		for (Player p : w.players)
		{
			s.out(p.position.x);
			s.out(p.position.y);
			s.out(p.health);
			s.out(p.item.itemType.ordinal());
			s.out(p.item.charges);
			s.out(number(p.facing));
			s.out(num(Entity.class, p, "animationStep"));
			s.out(p.bombPower);
			s.out(num(Entity.class, p, "bombCount"));
			s.out(num(Entity.class, p, "kickStrength"));
			s.out((long) p.movementDelay);
			s.out(p.foundAngelOfDeath ? 1 : 0);
			s.out(p.diseaseType != DiseaseType.None ? 1 : 0);
			s.out(num(Entity.class, p, "isPopsicleFrozen"));
			s.out(number(p.slipDirection));
			s.out(num(Entity.class, p, "freezeUntil"));
			s.out(num(Entity.class, p, "nextMoveAllowed"));
		}
		for (Square[] column : w.worldMap)
			for (Square q : column)
			{
				s.out(q.squareType.ordinal());
				s.out(q.item.itemType.ordinal());
				s.out(q.item.charges);
				s.out(q.fireCount);
				s.out(q.hasBananaPeel ? 1 : 0);
				s.out(q.bomb != null ? 1 : 0);
				s.out(q.worldStandardIndex * 3 + q.myTextureOffset);
			}
		s.out(w.activeBombs.size());
		for (Bomb b : w.activeBombs)
		{
			s.out(b.position.x);
			s.out(b.position.y);
			s.out(((Player) b.owner).getPlayerIndex());
			long fuse = num(Bomb.class, b, "fuseTime");
			s.out(fuse == Long.MAX_VALUE ? -1 : fuse + num(Bomb.class, b, "fuseStartedTime"));
		}
		s.out(w.activeRockets.size());
		for (Rocket r : w.activeRockets)
		{
			s.out(r.position.x);
			s.out(r.position.y);
			s.out(((Player) r.owner).getPlayerIndex());
			s.out(((Player) r.target).getPlayerIndex());
		}
		s.out(w.explosions.size());
		for (Explosion e : w.explosions)
		{
			s.out(e.position.x);
			s.out(e.position.y);
			s.out(e.explosionStrength);
			s.out(e.direction.ordinal());
			s.out(e.explosionType.ordinal());
		}
		s.out(w.angelOfDeath == null ? -1 : num(AngelOfDeath.class, w.angelOfDeath, "myState"));
		s.out(w.activeEarthquake == null ? -1 : num(Earthquake.class, w.activeEarthquake, "myState") == 2 ? 1 : 0);
	}

	// --- Script ----------------------------------------------------------------------------------

	/** The same decisions in the same order as `script` in matches_java.rs. */
	static void script(Pcg bot, Pad p)
	{
		p.tapped = null;
		if (p.ticksLeft-- <= 0)
		{
			p.ticksLeft = 20 + bot.below(120);
			p.held = new boolean[4];
			p.x = p.y = 0;
			if (bot.below(5) == 0)
			{
				p.x = 25 * (bot.below(9) - 4);
				p.y = 25 * (bot.below(9) - 4);
			}
			else
			{
				int dir = bot.below(5);
				if (dir < 4)
				{
					p.held[dir] = true;
					p.tapped = DIRS[dir];
				}
				if (bot.below(4) == 0)
					p.held[bot.below(4)] = true;
			}
			p.face = bot.below(8) == 0 ? DIRS[bot.below(4)] : Direction.None;
			p.useHeld = bot.below(2) == 0;
		}
		p.bomb = bot.below(100) == 0;
		p.use = bot.below(60) == 0;
	}

	/** The game played last, for Scenes.java. */
	static WorldMap world;

	static void play(String line, long dumpTick) throws Exception
	{
		String[] a = line.split(" ");
		long seed = Long.parseLong(a[0]);
		int level = Integer.parseInt(a[1]), players = Integer.parseInt(a[2]);
		boolean veteran = a[3].equals("1"), extras = a[4].equals("1");
		int width = Integer.parseInt(a[5]), height = Integer.parseInt(a[6]), ticks = Integer.parseInt(a[7]);

		GameRandom random = new GameRandom();
		random.pcg = new Pcg(seed);
		Globals.rndGenerator = random;
		NotedSounds sounds = new NotedSounds();
		Globals.soundManager = sounds;
		ScriptedInput input = allocate(ScriptedInput.class);
		input.pads = new Pad[players];
		for (int i = 0; i < players; i++)
			input.pads[i] = new Pad();
		Globals.inputManager = input;
		BoomBoomGame.gui = allocate(NoGui.class);
		if (Globals.worldTextures == null)
			Globals.worldTextures = new TextureRegion[8][9];
		Settings.numPlayers = players;
		Settings.SetFastStart(veteran);
		field(Path.class, "mPathFinder").set(null, null);

		WorldMap w = new WorldMap(width, height, WorldTypes.Standard, level);
		world = w;
		w.activeBombs = new LinkedHashSet<Bomb>();
		w.activeRockets = new LinkedHashSet<Rocket>();
		w.explosions = new LinkedHashSet<Explosion>();
		for (Player p : w.players)
			field(Entity.class, "myActiveBombs").set(p, new LinkedHashSet<Bomb>());
		StillCamera camera = new StillCamera();
		Pcg bot = new Pcg(~seed);
		Sink sink = new Sink();
		Sink running = new Sink();
		running.start(false);
		StringBuilder result = new StringBuilder(line).append(" |");

		for (int tick = 1; tick <= ticks; tick++)
		{
			for (Pad p : input.pads)
				script(bot, p);
			if (extras && tick % 100 == 0)
			{
				int x = bot.below(width), y = bot.below(height);
				ItemType kind = ItemType.values()[1 + bot.below(ItemType.values().length - 1)];
				Square q = w.worldMap[x][y];
				if (q.IsWalkable() && q.item.itemType == ItemType.None)
					q.item.Recycle(kind);
			}
			if (extras && tick % 2000 == 0)
				for (Player p : w.players)
					p.health = 100;

			long now = (long) tick * TICK_MS;
			field(GameTime.class, "gameTime").setLong(null, now);
			sounds.played.clear();
			// The path finder's marks repeat after 127 searches, which can make it reuse stale data.
			field(Path.class, "mPathFinder").set(null, null);
			if (w.activeEarthquake != null)
			{
				w.activeEarthquake.Update(camera);
				if (w.activeEarthquake.deleteMe)
					w.activeEarthquake = null;
			}
			for (int i = 0; i < players; i++)
			{
				Pad p = input.pads[i];
				if (p.tapped != null)
					w.players[i].QueueMove(p.tapped, false);
				if (p.bomb)
					w.players[i].Input_Bomb();
				if (p.use)
					w.players[i].Input_Use();
			}
			w.Update();

			boolean dump = tick == dumpTick;
			sink.start(dump);
			writeState(w, now, random.pcg.state, sink);
			running.out(sink.hash);
			for (SoundType s : sounds.played)
				running.out(number(s));
			if (dump)
			{
				System.out.println(sink.text);
				System.out.println(sounds.played);
				return;
			}
			if (dumpTick < 0)
				System.out.println(String.format("%016x", running.hash));
			else if (tick % CHECKPOINT == 0)
				result.append(String.format(" %016x", running.hash));
		}
		if (dumpTick == 0)
			System.out.println(result);
	}

	/** Oracle SCENARIOS [LINE TICK]: with a tick, prints the state then; with -1, a checksum per tick. */
	public static void main(String[] args) throws Exception
	{
		List<String> lines = Files.readAllLines(Paths.get(args[0]));
		if (args.length > 2)
			play(lines.get(Integer.parseInt(args[1])).split(" \\|")[0], Long.parseLong(args[2]));
		else
			for (String line : lines)
				play(line.split(" \\|")[0], 0);
	}
}
