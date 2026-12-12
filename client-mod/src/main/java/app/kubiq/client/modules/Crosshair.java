package app.kubiq.client.modules;

import app.kubiq.client.KubiqClient;
import app.kubiq.client.core.Category;
import app.kubiq.client.core.Module;
import app.kubiq.client.core.Settings;
import app.kubiq.client.ui.Ui;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;

/**
 * Own crosshair instead of Minecraft's: shape, size, gap, thickness, color, dark outline.
 * Purely visual (servers like Hypixel allow custom crosshairs; it shows nothing the vanilla
 * one doesn't). Drawn in GuiCrosshairMixin exactly where vanilla would draw its sprite, so
 * all of vanilla's rules (first person only, hidden HUD, spectator) still apply.
 *
 * The launcher's "Manager" page can hand over a design: it writes config/kubiq-crosshair.json,
 * which we read (once per second), apply to the settings below and delete.
 */
public final class Crosshair extends Module {
	// Must come BEFORE INSTANCE: static fields are set in source order, and the constructor
	// below reads STYLES (it was null there and crashed the game at start).
	private static final List<String> STYLES = List.of("cross", "cross_dot", "dot", "circle", "circle_dot", "t");
	public static final Crosshair INSTANCE = new Crosshair();

	public final Settings.Choice style;
	public final Settings.Slider size, gap, thickness;
	public final Settings.Color color;
	public final Settings.Bool outline;
	private int ticks;

	private Crosshair() {
		super("crosshair", "Fadenkreuz", "Eigenes Fadenkreuz: Form, Größe, Farbe", Category.HUD, false);
		style = add(new Settings.Choice("style", "Form", "Wie das Fadenkreuz aussieht", "cross", STYLES,
				List.of("Kreuz", "Kreuz mit Punkt", "Punkt", "Kreis", "Kreis mit Punkt", "T")));
		size = add(new Settings.Slider("size", "Länge", "Länge der Striche", 5, 1, 20, 1, "px"));
		gap = add(new Settings.Slider("gap", "Abstand", "Lücke in der Mitte", 2, 0, 10, 1, "px"));
		thickness = add(new Settings.Slider("thickness", "Dicke", "Strichdicke", 1, 1, 4, 1, "px"));
		color = add(new Settings.Color("color", "Farbe", "Farbe des Fadenkreuzes", 0xFFFFFFFF));
		outline = add(new Settings.Bool("outline", "Rand", "Dunkler Rand, gut sichtbar auf hellem Grund", true));
	}

	public static boolean active() {
		return INSTANCE.isEnabled();
	}

	/** Called every client tick (also while the module is off: a design from the launcher switches it on). */
	public static void poll(Minecraft mc) {
		if (++INSTANCE.ticks % 20 == 0) INSTANCE.pickUpLauncherDesign(mc);
	}

	/** A design sent from the launcher: apply it, switch the module on, remove the file. */
	private void pickUpLauncherDesign(Minecraft mc) {
		Path file = mc.gameDirectory.toPath().resolve("config").resolve("kubiq-crosshair.json");
		if (!Files.isRegularFile(file)) return;
		try {
			JsonObject j = JsonParser.parseString(Files.readString(file, StandardCharsets.UTF_8)).getAsJsonObject();
			Files.deleteIfExists(file);
			style.fromJson(j.get("style"));
			size.fromJson(j.get("size"));
			gap.fromJson(j.get("gap"));
			thickness.fromJson(j.get("thickness"));
			color.fromJson(j.get("color"));
			outline.fromJson(j.get("outline"));
			enabled.set(true);
			KubiqClient.LOG.info("Kubiq: crosshair design from the launcher applied ({})", style.get());
		} catch (Exception e) {
			KubiqClient.LOG.warn("Kubiq: could not read crosshair design", e);
			try { Files.deleteIfExists(file); } catch (Exception ignored) {}
		}
	}

	/** Draws the crosshair in the middle of the screen (GUI pixels). */
	public void render(GuiGraphics g) {
		int cx = g.guiWidth() / 2, cy = g.guiHeight() / 2;
		int t = (int) Math.round(thickness.get()), len = (int) Math.round(size.get()), gp = (int) Math.round(gap.get());
		int c = color.get();
		boolean ol = outline.get();
		// The center block of thickness t: [c0, c0 + t) on both axes.
		int c0x = cx - t / 2, c0y = cy - t / 2;
		String s = style.get();
		if (s.startsWith("circle")) {
			int r = gp + len / 2 + 2;
			if (ol) Ui.outline(g, cx - r - 1, cy - r - 1, 2 * r + 2, 2 * r + 2, 0xB0000000);
			Ui.outline(g, cx - r, cy - r, 2 * r, 2 * r, c);
		}
		if (s.startsWith("cross") || s.equals("t")) {
			rect(g, c0x - gp - len, c0y, c0x - gp, c0y + t, c, ol); // left
			rect(g, c0x + t + gp, c0y, c0x + t + gp + len, c0y + t, c, ol); // right
			rect(g, c0x, c0y + t + gp, c0x + t, c0y + t + gp + len, c, ol); // down
			if (!s.equals("t")) rect(g, c0x, c0y - gp - len, c0x + t, c0y - gp, c, ol); // up
		}
		if (s.endsWith("dot")) {
			int d = Math.max(2, t);
			int x0 = cx - d / 2, y0 = cy - d / 2;
			rect(g, x0, y0, x0 + d, y0 + d, c, ol);
		}
	}

	private static void rect(GuiGraphics g, int x0, int y0, int x1, int y1, int color, boolean outline) {
		if (outline) g.fill(x0 - 1, y0 - 1, x1 + 1, y1 + 1, 0xB0000000);
		g.fill(x0, y0, x1, y1, color);
	}
}
