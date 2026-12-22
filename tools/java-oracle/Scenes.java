import com.badlogic.gdx.ApplicationAdapter;
import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.backends.lwjgl.LwjglApplication;
import com.badlogic.gdx.backends.lwjgl.LwjglApplicationConfiguration;
import com.badlogic.gdx.graphics.Color;
import com.badlogic.gdx.graphics.GL20;
import com.badlogic.gdx.graphics.OrthographicCamera;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.badlogic.gdx.scenes.scene2d.Actor;
import com.badlogic.gdx.scenes.scene2d.Stage;
import com.badlogic.gdx.scenes.scene2d.ui.Label;
import com.badlogic.gdx.utils.ScreenUtils;
import com.brian.boomboom.BoomBoomGame;
import com.brian.boomboom.Globals;
import com.brian.boomboom.gui.BoomBoomGui;
import com.brian.boomboom.gui.GuiState;
import com.brian.boomboom.gui.LightActor;
import com.brian.boomboom.settings.Settings;
import com.brian.boomboom.util.GameTime;
import com.brian.boomboom.world.WorldMap;
import java.awt.image.BufferedImage;
import java.io.File;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import javax.imageio.ImageIO;

/**
 * Scenes draw SCENES GAMES FOLDER: draws the scenes in scenes.txt with the original Java game.
 * Scenes compare FOLDER FOLDER [OUT]: tells how much the pictures in two folders differ.
 * The new game draws the same scenes with "boomboom --capture". See compare-look.ps1.
 */
public class Scenes extends ApplicationAdapter
{
	static List<String> scenes, games;
	static String folder;

	static Object get(Class<?> c, Object o, String name) throws Exception
	{
		Field f = c.getDeclaredField(name);
		f.setAccessible(true);
		return f.get(o);
	}

	static void set(Class<?> c, Object o, String name, Object value) throws Exception
	{
		Field f = c.getDeclaredField(name);
		f.setAccessible(true);
		f.set(o, value);
	}

	@Override
	public void create()
	{
		try
		{
			drawAll();
			System.out.flush();
			Runtime.getRuntime().halt(0);
		}
		catch (Throwable t)
		{
			t.printStackTrace();
			Runtime.getRuntime().halt(1);
		}
	}

	private void drawAll() throws Exception
	{
		new File(folder).mkdirs();
		Settings.musicVolume = 0;
		// The controller library crashes in a window that cannot take the focus, so stand in for it.
		@SuppressWarnings("unchecked")
		com.badlogic.gdx.utils.ObjectMap<Object, Object> managers = (com.badlogic.gdx.utils.ObjectMap<Object, Object>) get(
				com.badlogic.gdx.controllers.Controllers.class, null, "managers");
		managers.put(Gdx.app, new com.badlogic.gdx.controllers.ControllerManagerStub());
		BoomBoomGame game = new BoomBoomGame(null);
		game.create();
		Globals.soundManager.StopMusic();
		BoomBoomGui gui = BoomBoomGame.gui;
		// The options as they are by default, whatever settings.txt says.
		Settings.worldIndex = -1;
		Settings.zoom = 0;
		Settings.showScoresByHealth = true;
		Settings.SetFastStart(false);
		Settings.p1Score = Settings.p2Score = Settings.p3Score = Settings.p4Score = Settings.tieScore = 0;
		SpriteBatch batch = (SpriteBatch) get(BoomBoomGame.class, game, "batch");
		OrthographicCamera menuCamera = (OrthographicCamera) get(BoomBoomGame.class, game, "menuCamera");
		menuCamera.zoom = 1;
		menuCamera.update();

		for (String line : scenes)
		{
			String[] a = line.split(" ");
			Gdx.gl.glClearColor(0, 0, 0, 1);
			Gdx.gl.glClear(GL20.GL_COLOR_BUFFER_BIT);
			if (a[1].equals("menu"))
				drawMenu(gui, a);
			else
				drawRound(game, batch, menuCamera, a);
			byte[] p = ScreenUtils.getFrameBufferPixels(0, 0, 1920, 1080, true);
			BufferedImage image = new BufferedImage(1920, 1080, BufferedImage.TYPE_INT_RGB);
			for (int i = 0; i < 1920 * 1080; i++)
				image.setRGB(i % 1920, i / 1920, (p[i * 4] & 255) << 16 | (p[i * 4 + 1] & 255) << 8 | p[i * 4 + 2] & 255);
			ImageIO.write(image, "png", new File(folder, a[0] + ".png"));
		}
	}

	private void drawMenu(BoomBoomGui gui, String[] a) throws Exception
	{
		Settings.SetFastStart(false);
		set(BoomBoomGui.class, gui, "itemGuidePage", Integer.parseInt(a[4]));
		Globals.inputManager.numControllers = 2;
		field(GameTime.class, "gameTime").setLong(null, 0);
		// Opening the main menu starts its music.
		com.brian.boomboom.sound.SoundManager real = Globals.soundManager;
		Globals.soundManager = new Oracle.NotedSounds();
		gui.LoadState(GuiState.valueOf(a[2]));
		Globals.soundManager = real;
		if (a[2].equals("MainMenu"))
			for (Object l : (ArrayList<?>) get(BoomBoomGui.class, gui, "labels"))
				if ("play".equals(((Label) l).getName()))
					((Label) l).setText("Play (2 controllers active)");
		java.lang.reflect.Method select = BoomBoomGui.class.getDeclaredMethod("SetSelectedState", int.class);
		select.setAccessible(true);
		int selected = Integer.parseInt(a[3]);
		select.invoke(gui, selected);
		((Label) ((ArrayList<?>) get(BoomBoomGui.class, gui, "labels")).get(selected)).setColor(Color.RED);
		if (a[2].equals("ItemGuide"))
			gui.SetCurrentItemGuideDescription();
		java.lang.reflect.Method logo = BoomBoomGui.class.getDeclaredMethod("SetLogoBounds", float.class);
		logo.setAccessible(true);
		if (a[2].equals("MainMenu") || a[2].equals("Options"))
			logo.invoke(gui, 0f);
		Stage stage = (Stage) get(BoomBoomGui.class, gui, "stage");
		com.badlogic.gdx.utils.Array<Actor> actors = stage.getActors();
		for (int i = actors.size - 1; i >= 0; i--)
			if (actors.get(i) instanceof LightActor)
				actors.get(i).remove();
		stage.draw();
	}

	static Field field(Class<?> c, String name) throws Exception
	{
		return Oracle.field(c, name);
	}

	private void drawRound(BoomBoomGame game, SpriteBatch batch, OrthographicCamera menuCamera, String[] a) throws Exception
	{
		Object gui = BoomBoomGame.gui, input = Globals.inputManager, sounds = Globals.soundManager;
		java.io.PrintStream out = System.out;
		System.setOut(new java.io.PrintStream(new java.io.ByteArrayOutputStream()));
		Oracle.play(games.get(Integer.parseInt(a[2])).split(" \\|")[0], Long.parseLong(a[3]));
		System.setOut(out);
		BoomBoomGame.gui = (BoomBoomGui) gui;
		Globals.inputManager = (com.brian.boomboom.input.InputManager) input;
		Globals.soundManager = (com.brian.boomboom.sound.SoundManager) sounds;
		WorldMap w = Oracle.world;

		// GameTime.tick works these out from the clock.
		long now = (Long) get(GameTime.class, null, "gameTime");
		int[] sway = { 0, 1, 2, 1 };
		field(GameTime.class, "animationFrame_w2").setInt(null, now % 250 > 124 ? 1 : 0);
		field(GameTime.class, "animationFrame_w3").setInt(null, sway[(int) (now % 500 / 125)]);
		field(GameTime.class, "animationFrame_w3_slow").setInt(null, sway[(int) (now % 1500 / 375)]);

		// Bombs move on to their next picture when drawn, so set it by their age instead.
		for (com.brian.boomboom.bomb.Bomb b : w.activeBombs)
		{
			long age = now - (Long) get(b.getClass(), b, "fuseStartedTime");
			field(b.getClass(), "frame").setInt(b, new int[] { 2, 1, 0, 1 }[(int) (age / 250 % 4)]);
			field(b.getClass(), "nextAnimationFrameUpdate").setLong(b, Long.MAX_VALUE);
		}

		if (w.worldIndex == 6)
			((com.brian.boomboom.world.MenuWorld) get(BoomBoomGame.class, game, "menuWorld")).DrawBackground();
		// As in BoomBoomGame.create.
		float bar = BoomBoomGame.fMenuHeightPx / (1080 - BoomBoomGame.fMenuHeightPx);
		OrthographicCamera camera = new OrthographicCamera(w.worldWidth, w.worldHeight * (1 + bar));
		camera.translate(camera.viewportWidth / 2, camera.viewportHeight / 2);
		camera.update();
		batch.begin();
		batch.setProjectionMatrix(camera.combined);
		w.Draw(batch);
		batch.setProjectionMatrix(menuCamera.combined);
		game.gameFrame.Update(w);
		game.gameFrame.Draw(batch);
		batch.end();
		if (w.numPlayersAlive < 2)
		{
			BoomBoomGame.gui.LoadState(GuiState.IngameNewGameMessage);
			((Stage) get(BoomBoomGui.class, gui, "stage")).draw();
		}
	}

	static void compare(File a, File b, File out) throws Exception
	{
		if (out != null)
			out.mkdirs();
		for (File file : a.listFiles())
		{
			File other = new File(b, file.getName());
			if (!other.exists())
			{
				System.out.println(file.getName() + ": missing");
				continue;
			}
			BufferedImage x = ImageIO.read(file), y = ImageIO.read(other);
			if (x.getWidth() != y.getWidth() || x.getHeight() != y.getHeight())
			{
				System.out.println(file.getName() + ": sizes differ");
				continue;
			}
			long slight = 0, strong = 0, sum = 0;
			BufferedImage d = new BufferedImage(x.getWidth(), x.getHeight(), BufferedImage.TYPE_INT_RGB);
			for (int j = 0; j < x.getHeight(); j++)
				for (int i = 0; i < x.getWidth(); i++)
				{
					int p = x.getRGB(i, j), q = y.getRGB(i, j), most = 0;
					for (int s = 0; s < 24; s += 8)
					{
						int off = Math.abs((p >> s & 255) - (q >> s & 255));
						most = Math.max(most, off);
						sum += off;
					}
					if (most > 2)
						slight++;
					if (most > 32)
						strong++;
					d.setRGB(i, j, Math.min(255, most * 4) * 0x010101);
				}
			double all = x.getWidth() * (double) x.getHeight();
			System.out.println(String.format("%-14s average error %.3f of 255, over 2: %6.2f%%, over 32: %5.2f%%",
					file.getName(), sum / all / 3, 100 * slight / all, 100 * strong / all));
			if (out != null)
				ImageIO.write(d, "png", new File(out, file.getName()));
		}
	}

	public static void main(String[] args) throws Exception
	{
		if (args[0].equals("compare"))
		{
			compare(new File(args[1]), new File(args[2]), args.length > 3 ? new File(args[3]) : null);
			return;
		}
		scenes = Files.readAllLines(Paths.get(args[1]));
		games = Files.readAllLines(Paths.get(args[2]));
		folder = args[3];
		LwjglApplicationConfiguration cfg = new LwjglApplicationConfiguration();
		cfg.title = "BoomBoom (Java) scenes";
		cfg.width = 1920;
		cfg.height = 1080;
		// Drawn inside a frame that cannot take the focus, at BOOMBOOM_WINDOW ("x,y,width,height").
		String[] place = System.getenv().getOrDefault("BOOMBOOM_WINDOW", "0,0").split(",");
		java.awt.Frame frame = new java.awt.Frame(cfg.title);
		java.awt.Canvas canvas = new java.awt.Canvas();
		canvas.setPreferredSize(new java.awt.Dimension(1920, 1080));
		frame.setUndecorated(true);
		frame.setFocusableWindowState(false);
		frame.setAutoRequestFocus(false);
		frame.add(canvas);
		frame.pack();
		frame.setLocation(Integer.parseInt(place[0]), Integer.parseInt(place[1]));
		frame.setVisible(true);
		new LwjglApplication(new Scenes(), cfg, canvas);
	}
}
