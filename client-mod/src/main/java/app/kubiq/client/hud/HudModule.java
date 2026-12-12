package app.kubiq.client.hud;

import app.kubiq.client.core.Category;
import app.kubiq.client.core.Module;
import app.kubiq.client.core.Settings;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;

/**
 * One display of the HUD (FPS, CPS, keys, ...): a module in the HUD category with a saved
 * position and size. It draws itself at (0, 0); the HUD moves and scales it into place.
 * Positions are fractions of the screen, so x = 1.0 sits at the right edge at any window size.
 */
public abstract class HudModule extends Module {
	/** Position as a fraction of the free screen space (0 = left/top, 1 = right/bottom). */
	public final Settings.Slider x;
	public final Settings.Slider y;
	/** Size: 1.0 = normal, mouse wheel in the HUD editor. */
	public final Settings.Slider scale;

	public static final double MIN_SCALE = 0.5;
	public static final double MAX_SCALE = 3.0;

	protected HudModule(String id, String name, String description, boolean defaultOn, double defaultX, double defaultY) {
		super(id, name, description, Category.HUD, defaultOn);
		// Positions are changed by dragging in the HUD editor, not with sliders.
		x = add(new Settings.Slider("x", "Position X", "", defaultX, 0, 1, 0, "")); x.hide();
		y = add(new Settings.Slider("y", "Position Y", "", defaultY, 0, 1, 0, "")); y.hide();
		scale = add(new Settings.Slider("scale", "Größe", "Wie groß die Anzeige ist", 1.0, MIN_SCALE, MAX_SCALE, 0.1, "x"));
	}

	public double scale() {
		return scale.get();
	}

	/** Size on screen, after scaling: used for placing, dragging and clicking. */
	public int shownWidth(Minecraft mc) {
		return (int) Math.ceil(width(mc) * scale());
	}

	public int shownHeight(Minecraft mc) {
		return (int) Math.ceil(height(mc) * scale());
	}

	/** Unscaled size; the module draws itself in this box. */
	public abstract int width(Minecraft mc);

	public abstract int height(Minecraft mc);

	/** Draws the module with its top-left corner at (0, 0). */
	public abstract void render(GuiGraphics g, Minecraft mc);

	/** Top-left corner on screen, kept fully inside the window. */
	public int screenX(Minecraft mc) {
		int free = mc.getWindow().getGuiScaledWidth() - shownWidth(mc);
		return (int) Math.round(x.get() * Math.max(0, free));
	}

	public int screenY(Minecraft mc) {
		int free = mc.getWindow().getGuiScaledHeight() - shownHeight(mc);
		return (int) Math.round(y.get() * Math.max(0, free));
	}

	/** Moves the module so its top-left corner is at (px, py) in screen pixels. */
	public void moveTo(Minecraft mc, int px, int py) {
		int freeX = Math.max(1, mc.getWindow().getGuiScaledWidth() - shownWidth(mc));
		int freeY = Math.max(1, mc.getWindow().getGuiScaledHeight() - shownHeight(mc));
		x.set(px / (double) freeX);
		y.set(py / (double) freeY);
	}

	// ---- small drawing helpers shared by the modules ----

	/** Colors are ARGB: the alpha byte (first) must be set, or nothing is drawn. */
	public static final int TEXT = 0xFFFFFFFF;
	public static final int DIM = 0xFFAAAAAA;
	public static final int ACCENT = 0xFFB39DFF; // Kubiq purple, light enough on dark boxes
	public static final int BOX = 0x90000000;
	public static final int BOX_ON = 0xC07A4CF0;
	public static final int PAD = 3;

	protected static void box(GuiGraphics g, int w, int h) {
		if (HudStyle.INSTANCE.background.get()) g.fill(0, 0, w, h, BOX);
	}

	/** A one-line text module: "LABEL value" in a box. */
	protected static int textWidth(Minecraft mc, String text) {
		return mc.font.width(text) + PAD * 2;
	}

	protected static void textLine(GuiGraphics g, Minecraft mc, String label, String value) {
		int w = textWidth(mc, label + " " + value);
		box(g, w, mc.font.lineHeight + PAD * 2 - 1);
		g.drawString(mc.font, label, PAD, PAD, ACCENT, true);
		g.drawString(mc.font, value, PAD + mc.font.width(label + " "), PAD, TEXT, true);
	}
}
