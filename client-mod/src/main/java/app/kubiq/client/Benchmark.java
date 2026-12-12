package app.kubiq.client;

import app.kubiq.client.ui.Lang;
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.network.chat.Component;

import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * FPS benchmark that gives the same scene every time, so two setups (or two clients) can be
 * compared fairly: noon, clear weather, spectator at x=0 y=140 z=0 looking slightly down,
 * 10 s to let chunks load, then 30 s of measuring while the camera turns once around.
 * Result: average FPS and "1% low" (the FPS of the slowest 1% of frames = how bad stutters are).
 *
 * Start it from the Kubiq menu inside a singleplayer world with cheats on, or fully automatic
 * with the JVM argument -Dkubiq.benchmark=<world folder>: opens that world, measures, saves
 * the result to kubiq-benchmark.json in the game folder and closes the game.
 */
public final class Benchmark {
	private enum State { IDLE, WARMUP, RUNNING }

	private static final long WARMUP_NS = 10_000_000_000L;
	private static final long RUN_NS = 30_000_000_000L;
	private static final float PITCH = 20f;

	private static State state = State.IDLE;
	private static long phaseStart;
	private static long last;
	private static final List<Long> frames = new ArrayList<>(200_000);

	/** World folder from -Dkubiq.benchmark, or null when not in automatic mode. */
	private static final String AUTO_WORLD = System.getProperty("kubiq.benchmark");
	private static boolean autoOpened;
	private static long autoJoinedAt;

	private Benchmark() {}

	public static boolean running() {
		return state != State.IDLE;
	}

	/** Automatic mode, step 1: as soon as the title screen shows, open the benchmark world. */
	public static void onTick(Minecraft mc) {
		if (AUTO_WORLD == null) return;
		if (!autoOpened && mc.screen instanceof TitleScreen) {
			autoOpened = true;
			KubiqClient.LOG.info("Kubiq benchmark: opening world {}", AUTO_WORLD);
			mc.createWorldOpenFlows().openWorld(AUTO_WORLD, () -> mc.setScreen(new TitleScreen()));
		}
		// Step 2: a few seconds after joining (spawn chunks), start measuring.
		if (autoOpened && state == State.IDLE && mc.player != null && mc.screen == null) {
			if (autoJoinedAt == 0) autoJoinedAt = System.nanoTime();
			else if (System.nanoTime() - autoJoinedAt > 3_000_000_000L) start(mc);
		}
	}

	public static void start(Minecraft mc) {
		if (mc.player == null || !mc.hasSingleplayerServer()) {
			chat(mc, Lang.tr("Benchmark geht nur in einer Einzelspieler-Welt (mit Cheats).", "The benchmark only works in a singleplayer world (with cheats)."));
			return;
		}
		var c = mc.player.connection;
		c.sendCommand("gamemode spectator");
		c.sendCommand("time set noon");
		c.sendCommand("weather clear");
		c.sendCommand("tp @s 0 140 0 0 " + PITCH);
		frames.clear();
		state = State.WARMUP;
		phaseStart = System.nanoTime();
		chat(mc, Lang.tr("Benchmark: 10 s Vorlauf, dann 30 s Messung. Bitte Maus und Tastatur nicht anfassen.", "Benchmark: 10 s warm-up, then 30 s measuring. Please don't touch mouse and keyboard."));
	}

	/** Called once per frame (from the HUD layer). */
	public static void onFrame(Minecraft mc) {
		if (state == State.IDLE) return;
		if (mc.player == null) { state = State.IDLE; return; }
		long now = System.nanoTime();
		if (state == State.WARMUP) {
			look(mc, 0f);
			if (now - phaseStart > WARMUP_NS) {
				state = State.RUNNING;
				phaseStart = now;
				last = now;
			}
			return;
		}
		frames.add(now - last);
		last = now;
		double t = (now - phaseStart) / (double) RUN_NS;
		look(mc, (float) (360.0 * Math.min(1.0, t)));
		if (t >= 1.0) finish(mc, (now - phaseStart) / 1e9);
	}

	/** Sets the view directly (also the "previous" values, so nothing gets smoothed in between). */
	private static void look(Minecraft mc, float yaw) {
		mc.player.setYRot(yaw);
		mc.player.yRotO = yaw;
		mc.player.setXRot(PITCH);
		mc.player.xRotO = PITCH;
	}

	private static void finish(Minecraft mc, double seconds) {
		state = State.IDLE;
		int n = frames.size();
		double avg = n / seconds;
		List<Long> sorted = new ArrayList<>(frames);
		Collections.sort(sorted);
		// 1% low = average FPS over the slowest 1% of frames.
		int worst = Math.max(1, n / 100);
		long sum = 0;
		for (int i = n - worst; i < n; i++) sum += sorted.get(i);
		double low1 = 1e9 / (sum / (double) worst);

		String text = String.format(Lang.tr("Benchmark fertig: Ø %.0f FPS, 1%%-Low %.0f FPS (%d Bilder in %.0f s)", "Benchmark done: avg %.0f FPS, 1%% low %.0f FPS (%d frames in %.0f s)"), avg, low1, n, seconds);
		chat(mc, text);
		KubiqClient.LOG.info("Kubiq benchmark result: avg={} low1={} frames={}", Math.round(avg), Math.round(low1), n);
		save(mc, avg, low1, n);
		mc.player.connection.sendCommand("gamemode creative");
		if (AUTO_WORLD != null) mc.stop();
	}

	private static void save(Minecraft mc, double avg, double low1, int n) {
		Path file = mc.gameDirectory.toPath().resolve("kubiq-benchmark.json");
		try {
			JsonArray all = Files.exists(file) ? JsonParser.parseString(Files.readString(file)).getAsJsonArray() : new JsonArray();
			JsonObject r = new JsonObject();
			r.addProperty("time", Instant.now().toString());
			r.addProperty("avgFps", Math.round(avg));
			r.addProperty("low1Fps", Math.round(low1));
			r.addProperty("frames", n);
			r.addProperty("renderDistance", mc.options.renderDistance().get());
			r.addProperty("window", mc.getWindow().getWidth() + "x" + mc.getWindow().getHeight());
			r.addProperty("mods", FabricLoader.getInstance().getAllMods().size());
			r.addProperty("jvmArgs", String.join(" ", java.lang.management.ManagementFactory.getRuntimeMXBean().getInputArguments()
				.stream().filter(a -> a.startsWith("-XX") || a.startsWith("-Xm")).toList()));
			r.addProperty("java", System.getProperty("java.version"));
			all.add(r);
			Gson gson = new GsonBuilder().setPrettyPrinting().create();
			Files.writeString(file, gson.toJson(all));
		} catch (Exception e) {
			KubiqClient.LOG.warn("Could not save benchmark result", e);
		}
	}

	private static void chat(Minecraft mc, String text) {
		mc.gui.getChat().addMessage(Component.literal("[Kubiq] " + text));
	}
}
