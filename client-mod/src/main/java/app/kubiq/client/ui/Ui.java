package app.kubiq.client.ui;

import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.resources.Identifier;

/**
 * Drawing helpers for the Kubiq look. Minecraft's own GUI is a pixel font and hard-edged
 * rectangles, blown up 2-4x by the GUI scale, which is why it looks "pixelig". Instead:
 * - text uses Manrope, the launcher font (TrueType, assets/kubiqclient/font/*.json) rasterized at 4x, so it stays
 *   smooth at every GUI scale,
 * - rounded shapes are white nine-slice sprites at 4x resolution with soft edges
 *   (tools/make-sprites.cjs), tinted with the wanted color when drawn.
 * Everything still uses normal GUI coordinates, so layout and clicks work as usual.
 */
public final class Ui {
	private Ui() {}

	public static final FontDescription REGULAR = font("ui");
	public static final FontDescription BOLD = font("ui_bold");
	public static final FontDescription TITLE = font("title");

	// The Kubiq palette (ARGB), same as the launcher's Glass design (default since launcher 0.5.0):
	// the panel and sidebar are see-through over the blurred game, cards stay nearly solid so
	// text is always easy to read.
	public static final int BG = 0xFF0E0C12;
	public static final int PANEL = 0xB8141119;
	public static final int SIDEBAR = 0x66100E15;
	public static final int CARD = 0xE01C1825;
	public static final int CARD_HOVER = 0xE8262033;
	/** Thin light line on the top edge of glass panels (light catching the edge). */
	public static final int GLASS_EDGE = 0x1FFFFFFF;
	public static final int ACCENT = 0xFF7A4CF0;
	public static final int ACCENT_HOVER = 0xFF8B62F3;
	public static final int ACCENT_SOFT = 0xFFB49CF8;
	public static final int TEXT = 0xFFF4F2F8;
	public static final int DIM = 0xFFA39DB3;
	public static final int FAINT = 0xFF6B6578;
	public static final int OFF = 0xFF3A3547;

	private static final Identifier ROUND_SM = sprite("round_sm");
	private static final Identifier ROUND = sprite("round");
	private static final Identifier ROUND_LG = sprite("round_lg");
	private static final Identifier OUTLINE = sprite("round_outline");
	private static final Identifier CIRCLE = sprite("circle");

	private static FontDescription font(String name) {
		return new FontDescription.Resource(Identifier.fromNamespaceAndPath("kubiqclient", name));
	}

	private static Identifier sprite(String name) {
		return Identifier.fromNamespaceAndPath("kubiqclient", name);
	}

	// ───────── Size ─────────

	private static int monitorHeight;

	/** The GUI size Kubiq's menus are designed for: 2 on 1080p and 1440p, 4 on 4K. */
	public static int targetScale() {
		if (monitorHeight == 0) {
			long monitor = org.lwjgl.glfw.GLFW.glfwGetPrimaryMonitor();
			var mode = monitor == 0 ? null : org.lwjgl.glfw.GLFW.glfwGetVideoMode(monitor);
			monitorHeight = mode != null ? mode.height() : 1080;
		}
		return Math.max(1, monitorHeight / 540);
	}

	/**
	 * Factor that makes a Kubiq menu look the same no matter how big Minecraft's own GUI size
	 * is: Minecraft's "automatic" is 6x on a 1440p screen, our menus are drawn as if it were 2x.
	 * Never above 1: with a small GUI size the menus simply follow it.
	 */
	public static float scale(net.minecraft.client.Minecraft mc) {
		double gui = mc.getWindow().getGuiScale();
		return (float) Math.min(1.0, targetScale() / gui);
	}

	public static net.minecraft.client.input.MouseButtonEvent scaled(net.minecraft.client.input.MouseButtonEvent e, float f) {
		return new net.minecraft.client.input.MouseButtonEvent(e.x() / f, e.y() / f, e.buttonInfo());
	}

	// ───────── Text ─────────

	public static Component text(String s) {
		return Component.literal(s).withStyle(st -> st.withFont(REGULAR));
	}

	public static Component bold(String s) {
		return Component.literal(s).withStyle(st -> st.withFont(BOLD));
	}

	public static Component title(String s) {
		return Component.literal(s).withStyle(st -> st.withFont(TITLE));
	}

	public static void draw(GuiGraphics g, Font font, Component c, int x, int y, int color) {
		g.drawString(font, c, x, y, color, false);
	}

	public static void draw(GuiGraphics g, Font font, String s, int x, int y, int color) {
		g.drawString(font, text(s), x, y, color, false);
	}

	public static void drawBold(GuiGraphics g, Font font, String s, int x, int y, int color) {
		g.drawString(font, bold(s), x, y, color, false);
	}

	public static void drawCentered(GuiGraphics g, Font font, Component c, int cx, int y, int color) {
		g.drawString(font, c, cx - font.width(c) / 2, y, color, false);
	}

	public static int width(Font font, String s) {
		return font.width(text(s));
	}

	/** s shortened with "…" so it fits into w. */
	public static String clip(Font font, String s, int w) {
		if (font.width(text(s)) <= w) return s;
		String cut = s;
		while (!cut.isEmpty() && font.width(text(cut + "…")) > w) cut = cut.substring(0, cut.length() - 1);
		return cut.stripTrailing() + "…";
	}

	// ───────── Shapes ─────────

	/** Rounded rectangle; corner size picked from the smaller side. */
	public static void round(GuiGraphics g, int x, int y, int w, int h, int color) {
		if (w <= 0 || h <= 0) return;
		int m = Math.min(w, h);
		Identifier s = m < 14 ? ROUND_SM : m < 34 ? ROUND : ROUND_LG;
		g.blitSprite(RenderPipelines.GUI_TEXTURED, s, x, y, w, h, color);
	}

	/** Thin rounded outline (hover / focus ring). */
	public static void outline(GuiGraphics g, int x, int y, int w, int h, int color) {
		g.blitSprite(RenderPipelines.GUI_TEXTURED, OUTLINE, x, y, w, h, color);
	}

	public static void circle(GuiGraphics g, int x, int y, int d, int color) {
		g.blitSprite(RenderPipelines.GUI_TEXTURED, CIRCLE, x, y, d, d, color);
	}

	/** Fully rounded bar (ends are half circles). */
	public static void pill(GuiGraphics g, int x, int y, int w, int h, int color) {
		circle(g, x, y, h, color);
		circle(g, x + w - h, y, h, color);
		g.fill(x + h / 2, y, x + w - h / 2, y + h, color);
	}

	/** On/off switch, 20×10. */
	public static void toggle(GuiGraphics g, int x, int y, boolean on) {
		pill(g, x, y, 20, 10, on ? ACCENT : OFF);
		circle(g, on ? x + 11 : x + 1, y + 1, 8, on ? TEXT : DIM);
	}

	public static boolean inside(double mx, double my, int x, int y, int w, int h) {
		return mx >= x && mx < x + w && my >= y && my < y + h;
	}
}
