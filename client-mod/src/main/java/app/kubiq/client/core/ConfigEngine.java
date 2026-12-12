package app.kubiq.client.core;

import app.kubiq.client.KubiqClient;
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import net.fabricmc.loader.api.FabricLoader;

import java.io.IOException;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;

/**
 * Saves and loads every module setting in one file: config/kubiqclient.json.
 *
 * <pre>
 * { "version": 2,
 *   "layoutDone": true,
 *   "modules": { "fps": { "enabled": true, "x": 0.0, "y": 0.0, "scale": 1.0 },
 *                "zoom": { "enabled": true, "factor": 4.0 } } }
 * </pre>
 *
 * Dirty flag: changing a setting only marks the config dirty; {@link #tick} writes it once
 * nothing changed for a second (dragging an HUD element doesn't write 60 times a second).
 * Writing goes to a temp file first and is then moved over the old one, so a crash while
 * saving never leaves a half file. Entries of unknown modules are kept as they are (a newer
 * client version's settings survive a downgrade).
 */
public final class ConfigEngine {
	private ConfigEngine() {}

	public static final int VERSION = 2;
	private static final long SAVE_DELAY_MS = 1000;
	private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();

	private static volatile boolean dirty;
	private static volatile long lastChange;
	private static boolean loading;
	/** The file as last read: keeps unknown entries alive. */
	private static JsonObject root = new JsonObject();

	/** False until the HUD was laid out neatly for the first screen size. */
	public static boolean layoutDone;
	/** True once the Kubiq Client replaced Minecraft's "automatic" GUI size (see GuiSize). */
	public static boolean guiScaleDone;

	private static Path file() {
		return FabricLoader.getInstance().getConfigDir().resolve("kubiqclient.json");
	}

	public static boolean isLoading() {
		return loading;
	}

	public static void markDirty() {
		if (loading) return;
		dirty = true;
		lastChange = System.currentTimeMillis();
	}

	/** Reads the file into the registered modules. A broken file means defaults, never a crash. */
	public static void load() {
		Path f = file();
		JsonObject json = new JsonObject();
		if (Files.exists(f)) {
			try {
				JsonElement e = JsonParser.parseString(Files.readString(f));
				if (e.isJsonObject()) json = e.getAsJsonObject();
			} catch (Exception e) {
				KubiqClient.LOG.warn("kubiqclient.json is broken, using defaults", e);
				backupBroken(f);
			}
		}
		json = Migration.upgrade(json);
		root = json;
		layoutDone = json.has("layoutDone") && json.get("layoutDone").isJsonPrimitive() && json.get("layoutDone").getAsBoolean();
		guiScaleDone = json.has("guiScaleDone") && json.get("guiScaleDone").isJsonPrimitive() && json.get("guiScaleDone").getAsBoolean();

		JsonObject modules = json.has("modules") && json.get("modules").isJsonObject() ? json.getAsJsonObject("modules") : new JsonObject();
		loading = true;
		try {
			for (Module m : ModuleRegistry.all()) {
				if (!modules.has(m.id) || !modules.get(m.id).isJsonObject()) continue;
				JsonObject values = modules.getAsJsonObject(m.id);
				for (Setting<?> s : m.settings()) {
					try {
						s.fromJson(values.get(s.id));
					} catch (Exception ex) {
						KubiqClient.LOG.warn("Bad value for {}.{}, keeping default", m.id, s.id);
					}
				}
			}
		} finally {
			loading = false;
		}
		dirty = false;
	}

	/** True if the file had a value for this setting (false = still the built-in default). */
	public static boolean hasSaved(String moduleId, String settingId) {
		if (!root.has("modules") || !root.get("modules").isJsonObject()) return false;
		JsonElement m = root.getAsJsonObject("modules").get(moduleId);
		return m != null && m.isJsonObject() && m.getAsJsonObject().has(settingId);
	}

	/** Call every client tick: saves once changes have settled. */
	public static void tick() {
		if (dirty && System.currentTimeMillis() - lastChange >= SAVE_DELAY_MS) save();
	}

	/** Writes right now if anything changed (menu closed, game closing). */
	public static void flush() {
		if (dirty) save();
	}

	private static synchronized void save() {
		dirty = false;
		JsonObject modules = root.has("modules") && root.get("modules").isJsonObject() ? root.getAsJsonObject("modules") : new JsonObject();
		for (Module m : ModuleRegistry.all()) {
			JsonObject values = new JsonObject();
			for (Setting<?> s : m.settings()) values.add(s.id, s.toJson());
			modules.add(m.id, values);
		}
		root.addProperty("version", VERSION);
		root.addProperty("layoutDone", layoutDone);
		root.addProperty("guiScaleDone", guiScaleDone);
		root.add("modules", modules);

		Path f = file();
		Path tmp = f.resolveSibling(f.getFileName() + ".tmp");
		try {
			Files.createDirectories(f.getParent());
			Files.writeString(tmp, GSON.toJson(root));
			try {
				Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
			} catch (AtomicMoveNotSupportedException e) {
				Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING);
			}
		} catch (IOException e) {
			KubiqClient.LOG.warn("Could not save kubiqclient.json", e);
			dirty = true; // try again next time
		}
	}

	/** Keeps a broken file as kubiqclient.json.broken so the player's values aren't lost silently. */
	private static void backupBroken(Path f) {
		try {
			Files.copy(f, f.resolveSibling("kubiqclient.json.broken"), StandardCopyOption.REPLACE_EXISTING);
		} catch (IOException ignored) {
			// Nothing more we can do; defaults it is.
		}
	}
}
