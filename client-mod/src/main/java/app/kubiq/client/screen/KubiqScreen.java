package app.kubiq.client.screen;

import app.kubiq.client.Benchmark;
import app.kubiq.client.core.Category;
import app.kubiq.client.core.ConfigEngine;
import app.kubiq.client.core.Module;
import app.kubiq.client.core.ModuleRegistry;
import app.kubiq.client.core.Setting;
import app.kubiq.client.core.Settings;
import app.kubiq.client.ui.Lang;
import app.kubiq.client.ui.Ui;
import com.mojang.blaze3d.platform.InputConstants;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import org.lwjgl.glfw.GLFW;

import java.util.ArrayList;
import java.util.List;
import java.util.function.DoubleConsumer;

/**
 * The Kubiq menu: dark panel, category sidebar, live search, module cards with switches,
 * and a settings page per module whose controls are built from the module's settings.
 *
 * Drawn "immediate mode": every frame lays out and draws everything and remembers the
 * clickable areas; clicks are matched against the areas of the last frame. That keeps the
 * whole menu in one readable class instead of dozens of widget classes, and new modules
 * or settings appear automatically. Only the search box is a real Minecraft widget (it
 * handles typing, cursor and selection for us). Nothing here is loaded before the menu is
 * opened for the first time: the logo texture is fetched by Minecraft on first draw.
 */
public class KubiqScreen extends Screen {
	private static final Identifier LOGO = Identifier.fromNamespaceAndPath("kubiqclient", "textures/gui/logo.png");

	// Colors (ARGB). Kubiq purple + dark surfaces, the same look as the launcher.
	private static final int SHADE = 0x60000000;
	private static final int PANEL = Ui.PANEL;
	private static final int SIDEBAR = Ui.SIDEBAR;
	private static final int CARD = Ui.CARD;
	private static final int CARD_HOVER = Ui.CARD_HOVER;
	private static final int ACCENT = Ui.ACCENT;
	private static final int ACCENT_SOFT = Ui.ACCENT_SOFT;
	private static final int TEXT = Ui.TEXT;
	private static final int DIM = Ui.DIM;
	private static final int FAINT = Ui.FAINT;
	private static final int OFF = Ui.OFF;
	private static final int[] COLOR_PRESETS = {0xFFFFFFFF, 0xFFB39DFF, 0xFF7A4CF0, 0xFF3DDC84, 0xFFF5A524, 0xFFEF5350, 0xFF4FC3F7};

	private final Screen parent;
	/** null = "Alle". */
	private Category category;
	private String query = "";
	/** Module whose settings page is open, null = card list. */
	private Module selected;
	private double scroll;
	private int contentHeight;
	private Settings.Key capturing;

	// Layout, computed in init().
	private int px, py, pw, ph;
	private int sideW;
	private int cx, cy, cw, ch; // content area (below the search bar)
	private EditBox search;
	/** Own size of the Kubiq menu, independent of Minecraft's GUI size (Ui.scale). */
	private float f = 1;

	/** Clickable areas of the last frame. */
	/** clipped = lies in the scrolling content area: only clickable where it is visible. */
	private record Hit(int x, int y, int w, int h, Runnable click, DoubleConsumer drag, boolean clipped) {
		boolean contains(double mx, double my) {
			return mx >= x && mx < x + w && my >= y && my < y + h;
		}
	}

	private final List<Hit> hits = new ArrayList<>();
	/** True while the scrolling content is drawn; new hits are marked clipped. */
	private boolean drawingContent;
	private Hit dragging;

	public KubiqScreen(Screen parent) {
		super(Component.literal("Kubiq Client"));
		this.parent = parent;
	}

	@Override
	protected void init() {
		// Lay the menu out in "Kubiq pixels": everything below uses width/height in that unit.
		// 80 % of the other Kubiq screens: the owner wants this menu compact, not filling the view.
		f = Ui.scale(minecraft) * 0.8f;
		width = Math.round(width / f);
		height = Math.round(height / f);
		pw = Math.min(width - 20, 480);
		ph = Math.min(height - 20, 300);
		px = (width - pw) / 2;
		py = (height - ph) / 2;
		sideW = Math.min(118, pw / 4);
		cx = px + sideW + 10;
		cw = pw - sideW - 20;
		cy = py + 36;
		ch = ph - 36 - 18;

		search = new EditBox(font, cx + 18, py + 13, cw - 26, 12, Component.literal(Lang.tr("Suchen")));
		search.setBordered(false);
		search.setHint(Ui.text(Lang.tr("Suchen …")).copy().withColor(FAINT));
		search.setTextColor(TEXT);
		search.setMaxLength(40);
		search.setValue(query);
		search.setResponder(s -> {
			query = s;
			selected = null;
			scroll = 0;
		});
		addRenderableWidget(search);
	}

	/**
	 * Glass look (like the launcher): in a world the game behind the menu is blurred by
	 * Minecraft's own menu blur (strength = the player's "Menu Background Blurriness" option,
	 * 0 = no blur), with a lighter shade on top, and the panel itself is see-through. Without a
	 * world (opened from the main menu) there is nothing behind it, so draw the same panorama
	 * as the Kubiq main menu instead of leaving the screen black.
	 */
	@Override
	public void renderBackground(GuiGraphics g, int mouseX, int mouseY, float delta) {
		if (minecraft.level != null) renderBlurredBackground(g);
		g.pose().pushMatrix();
		g.pose().scale(f, f);
		if (minecraft.level == null) renderPanorama(g, delta);
		g.fill(0, 0, width, height, minecraft.level == null ? 0xB00E0C12 : SHADE);
		g.pose().popMatrix();
	}

	@Override
	public void render(GuiGraphics g, int mouseX, int mouseY, float delta) {
		g.pose().pushMatrix();
		g.pose().scale(f, f);
		renderScaled(g, Math.round(mouseX / f), Math.round(mouseY / f), delta);
		g.pose().popMatrix();
	}

	private void renderScaled(GuiGraphics g, int mouseX, int mouseY, float delta) {
		hits.clear();

		box(g, px, py, pw, ph, PANEL);
		box(g, px, py, sideW, ph, SIDEBAR);
		g.fill(px + 12, py, px + pw - 12, py + 1, Ui.GLASS_EDGE);
		sidebar(g, mouseX, mouseY);

		// Search bar
		box(g, cx, py + 9, cw, 18, CARD);
		searchIcon(g, cx + 6, py + 13);
		search.render(g, mouseX, mouseY, delta);

		g.enableScissor(cx, cy, cx + cw, cy + ch);
		drawingContent = true;
		int y = cy - (int) scroll;
		int start = y;
		if (selected == null) y = cards(g, y, mouseX, mouseY);
		else y = details(g, y, mouseX, mouseY);
		contentHeight = y - start;
		drawingContent = false;
		g.disableScissor();
		scrollbar(g);

		Ui.draw(g, font, Lang.tr("Nur faire Funktionen: erlaubt auf Servern wie Hypixel."), cx, py + ph - 13, FAINT);
	}

	// ───────────────────────── Sidebar ─────────────────────────

	private void sidebar(GuiGraphics g, int mx, int my) {
		g.blit(RenderPipelines.GUI_TEXTURED, LOGO, px + 10, py + 10, 0, 0, 16, 16, 256, 256, 256, 256);
		Ui.drawBold(g, font, "Kubiq", px + 31, py + 11, TEXT);
		Ui.draw(g, font, "Client", px + 31, py + 20, ACCENT_SOFT);

		int y = py + 40;
		y = tab(g, null, Lang.tr("Alle"), ModuleRegistry.all().size(), y, mx, my);
		for (Category c : Category.values()) y = tab(g, c, Lang.tr(c.label), ModuleRegistry.inCategory(c).size(), y, mx, my);

		// Actions at the bottom.
		int by = py + ph - 46;
		action(g, Lang.tr("HUD bearbeiten"), px + 8, by, mx, my, () -> minecraft.setScreen(new HudEditorScreen(this)));
		action(g, Lang.tr("FPS-Benchmark"), px + 8, by + 20, mx, my, () -> {
			onCloseAll();
			Benchmark.start(minecraft);
		});
	}

	private int tab(GuiGraphics g, Category c, String label, int count, int y, int mx, int my) {
		boolean active = category == c && query.isBlank();
		int x = px + 6, w = sideW - 12, h = 18;
		boolean hover = mx >= x && mx < x + w && my >= y && my < y + h;
		if (active) box(g, x, y, w, h, 0x407A4CF0);
		else if (hover) box(g, x, y, w, h, 0x20FFFFFF);
		if (active) Ui.round(g, x, y + 4, 2, h - 8, ACCENT);
		Ui.draw(g, font, label, x + 8, y + 5, active ? TEXT : DIM);
		String n = String.valueOf(count);
		Ui.draw(g, font, n, x + w - 6 - Ui.width(font, n), y + 5, count == 0 ? OFF : FAINT);
		hits.add(new Hit(x, y, w, h, () -> {
			category = c;
			selected = null;
			scroll = 0;
			search.setValue("");
		}, null, false));
		return y + h + 2;
	}

	private void action(GuiGraphics g, String label, int x, int y, int mx, int my, Runnable run) {
		int w = sideW - 16, h = 16;
		boolean hover = mx >= x && mx < x + w && my >= y && my < y + h;
		box(g, x, y, w, h, hover ? CARD_HOVER : CARD);
		Ui.draw(g, font, label, x + (w - Ui.width(font, label)) / 2, y + 4, hover ? TEXT : DIM);
		hits.add(new Hit(x, y, w, h, run, null, drawingContent));
	}

	// ───────────────────────── Card list ─────────────────────────

	private List<Module> visibleModules() {
		if (!query.isBlank()) return ModuleRegistry.search(query);
		return category == null ? ModuleRegistry.all() : ModuleRegistry.inCategory(category);
	}

	private int cards(GuiGraphics g, int y, int mx, int my) {
		String heading = !query.isBlank() ? Lang.tr("Suche: ", "Search: ") + query : category == null ? Lang.tr("Alle Module") : Lang.tr(category.label);
		Ui.drawBold(g, font, heading, cx, y, TEXT);
		if (query.isBlank() && category != null) Ui.draw(g, font, Lang.tr(category.description), cx, y + 11, FAINT);
		y += query.isBlank() && category != null ? 26 : 16;

		List<Module> list = visibleModules();
		if (list.isEmpty()) {
			String msg = query.isBlank() ? Lang.tr("Hier kommen bald Module dazu.") : Lang.tr("Nichts gefunden.");
			Ui.draw(g, font, msg, cx, y + 4, DIM);
			return y + 20;
		}
		int cols = cw >= 300 ? 2 : 1;
		int gap = 6;
		int cardW = (cw - gap * (cols - 1)) / cols, cardH = 40;
		for (int i = 0; i < list.size(); i++) {
			int x = cx + (i % cols) * (cardW + gap);
			int top = y + (i / cols) * (cardH + gap);
			card(g, list.get(i), x, top, cardW, cardH, mx, my);
		}
		return y + ((list.size() + cols - 1) / cols) * (cardH + gap);
	}

	private void card(GuiGraphics g, Module m, int x, int y, int w, int h, int mx, int my) {
		boolean hover = inContent(mx, my) && mx >= x && mx < x + w && my >= y && my < y + h;
		box(g, x, y, w, h, hover ? CARD_HOVER : CARD);
		int textW = w - (m.isToggleable() ? 40 : 14);
		Ui.drawBold(g, font, Ui.clip(font, Lang.tr(m.name), textW), x + 8, y + 8, TEXT);
		Ui.draw(g, font, Ui.clip(font, Lang.tr(m.description), textW), x + 8, y + 21, DIM);
		if (!query.isBlank() || category == null) {
			// Small category label so search results stay understandable.
			String c = Lang.tr(m.category.label);
			Ui.draw(g, font, c, x + w - 8 - Ui.width(font, c), y + 28, FAINT);
		}
		boolean hasSettings = m.settings().stream().anyMatch(s -> !s.isHidden() && s != m.enabled);
		if (m.isToggleable()) {
			int sx = x + w - 30, sy = y + 7;
			toggle(g, sx, sy, m.isEnabled());
			addHit(sx - 4, sy - 4, 30, 18, () -> m.setEnabled(!m.isEnabled()));
		}
		// Card body: settings page (or switch, if there is nothing to set).
		addHit(x, y, w, h, () -> {
			if (hasSettings || !m.isToggleable()) {
				selected = m;
				scroll = 0;
			} else {
				m.setEnabled(!m.isEnabled());
			}
		});
	}

	// ───────────────────────── Settings page ─────────────────────────

	private int details(GuiGraphics g, int y, int mx, int my) {
		Module m = selected;
		String back = Lang.tr("< Zurück");
		boolean hb = inContent(mx, my) && mx >= cx && mx < cx + Ui.width(font, back) && my >= y && my < y + 10;
		Ui.draw(g, font, back, cx, y, hb ? TEXT : ACCENT_SOFT);
		addHit(cx, y - 2, Ui.width(font, back), 12, () -> {
			selected = null;
			scroll = 0;
		});
		y += 16;
		Ui.drawBold(g, font, Lang.tr(m.name), cx, y, TEXT);
		if (m.isToggleable()) {
			toggle(g, cx + cw - 22, y - 1, m.isEnabled());
			addHit(cx + cw - 26, y - 5, 30, 18, () -> m.setEnabled(!m.isEnabled()));
		}
		Ui.draw(g, font, Ui.clip(font, Lang.tr(m.description), cw), cx, y + 12, DIM);
		y += 30;
		for (String line : m.info()) {
			Ui.draw(g, font, Ui.clip(font, line, cw), cx, y, FAINT);
			y += 11;
		}
		if (!m.info().isEmpty()) y += 6;
		boolean anySetting = m.settings().stream().anyMatch(s -> !s.isHidden() && s != m.enabled);
		if (!anySetting) return y;

		for (Setting<?> s : m.settings()) {
			if (s.isHidden() || s == m.enabled) continue;
			box(g, cx, y, cw, 30, CARD);
			int ctrlW = Math.min(130, cw / 2);
			int labelW = cw - ctrlW - 24;
			Ui.draw(g, font, Ui.clip(font, Lang.tr(s.name), labelW), cx + 8, y + 6, TEXT);
			Ui.draw(g, font, Ui.clip(font, Lang.tr(s.description), labelW), cx + 8, y + 17, FAINT);
			control(g, s, cx + cw - ctrlW - 8, y + 8, ctrlW, mx, my);
			y += 34;
		}

		String reset = Lang.tr("Auf Standard zurücksetzen");
		int rw = Ui.width(font, reset) + 16;
		boolean hr = inContent(mx, my) && mx >= cx && mx < cx + rw && my >= y + 4 && my < y + 20;
		box(g, cx, y + 4, rw, 16, hr ? CARD_HOVER : CARD);
		Ui.draw(g, font, reset, cx + 8, y + 8, hr ? TEXT : DIM);
		addHit(cx, y + 4, rw, 16, () -> {
			for (Setting<?> s : m.settings()) if (!s.isHidden() && s != m.enabled) s.reset();
		});
		return y + 28;
	}

	private void control(GuiGraphics g, Setting<?> s, int x, int y, int w, int mx, int my) {
		if (s instanceof Settings.Bool b) {
			toggle(g, x + w - 22, y + 2, b.get());
			addHit(x + w - 26, y - 2, 30, 18, b::toggle);
		} else if (s instanceof Settings.Slider sl) {
			String val = format(sl.get()) + sl.unit;
			int vw = Ui.width(font, val);
			Ui.draw(g, font, val, x + w - vw, y + 3, ACCENT_SOFT);
			int tx = x, tw = w - vw - 8, ty = y + 6;
			double frac = (sl.get() - sl.min) / (sl.max - sl.min);
			Ui.pill(g, tx, ty - 1, tw, 4, OFF);
			if (frac > 0) Ui.pill(g, tx, ty - 1, Math.max(4, (int) (tw * frac)), 4, ACCENT);
			int kx = tx + (int) (tw * frac);
			Ui.circle(g, kx - 4, ty - 3, 8, TEXT);
			DoubleConsumer drag = mouseX -> sl.set(sl.min + Math.max(0, Math.min(1, (mouseX - tx) / tw)) * (sl.max - sl.min));
			hits.add(new Hit(tx - 3, y - 2, tw + 6, 16, null, drag, drawingContent));
		} else if (s instanceof Settings.Choice c) {
			String label = Lang.tr(c.label()) + "  >";
			boolean hover = inContent(mx, my) && mx >= x && mx < x + w && my >= y - 2 && my < y + 12;
			box(g, x, y - 2, w, 14, hover ? CARD_HOVER : OFF);
			Ui.draw(g, font, Ui.clip(font, label, w - 8), x + 4, y + 1, TEXT);
			addHit(x, y - 2, w, 14, c::next);
		} else if (s instanceof Settings.Key k) {
			String label = capturing == k ? Lang.tr("Taste drücken …") : k.get() == Settings.Key.NONE ? Lang.tr("Keine") : keyName(k.get());
			box(g, x, y - 2, w, 14, capturing == k ? ACCENT : OFF);
			Ui.draw(g, font, label, x + (w - Ui.width(font, label)) / 2, y + 1, TEXT);
			addHit(x, y - 2, w, 14, () -> capturing = k);
		} else if (s instanceof Settings.Color col) {
			Ui.circle(g, x + w - 13, y - 1, 12, 0xFF000000);
			Ui.circle(g, x + w - 12, y, 10, col.get());
			addHit(x + w - 22, y - 1, 22, 12, () -> {
				int i = 0;
				for (int j = 0; j < COLOR_PRESETS.length; j++) if (COLOR_PRESETS[j] == col.get()) i = j + 1;
				col.set(COLOR_PRESETS[i % COLOR_PRESETS.length]);
			});
		}
	}

	// ───────────────────────── Small drawing helpers ─────────────────────────

	private static void box(GuiGraphics g, int x, int y, int w, int h, int color) {
		Ui.round(g, x, y, w, h, color);
	}

	private static void toggle(GuiGraphics g, int x, int y, boolean on) {
		Ui.toggle(g, x, y, on);
	}

	/** Magnifier: a ring and a short handle, from the smooth circle sprite. */
	private static void searchIcon(GuiGraphics g, int x, int y) {
		Ui.circle(g, x, y, 7, DIM);
		Ui.circle(g, x + 1, y + 1, 5, CARD);
		Ui.circle(g, x + 5, y + 5, 2, DIM);
		Ui.circle(g, x + 6, y + 6, 2, DIM);
	}

	private void scrollbar(GuiGraphics g) {
		if (contentHeight <= ch) return;
		int barH = Math.max(16, ch * ch / contentHeight);
		int barY = cy + (int) ((ch - barH) * (scroll / (contentHeight - ch)));
		g.fill(cx + cw + 3, barY, cx + cw + 5, barY + barH, 0x60FFFFFF);
	}

	private void addHit(int x, int y, int w, int h, Runnable click) {
		hits.add(new Hit(x, y, w, h, click, null, drawingContent));
	}

	private boolean inContent(double mx, double my) {
		return mx >= cx && mx < cx + cw && my >= cy && my < cy + ch;
	}

	private static String format(double v) {
		return v == Math.rint(v) ? String.valueOf((long) v) : String.format("%.1f", v);
	}

	private static String keyName(int key) {
		return InputConstants.Type.KEYSYM.getOrCreate(key).getDisplayName().getString();
	}

	// ───────────────────────── Input ─────────────────────────

	@Override
	public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
		e = Ui.scaled(e, f);
		if (super.mouseClicked(e, doubleClick)) return true; // search box
		if (e.button() != 0) return false;
		capturing = null;
		// Last added = drawn on top (switch before the card under it).
		for (int i = hits.size() - 1; i >= 0; i--) {
			Hit h = hits.get(i);
			if (!h.contains(e.x(), e.y())) continue;
			if (h.clipped() && !inContent(e.x(), e.y())) continue; // scrolled out of view
			search.setFocused(false);
			if (h.drag() != null) {
				dragging = h;
				h.drag().accept(e.x());
			} else if (h.click() != null) {
				h.click().run();
			}
			return true;
		}
		return false;
	}

	@Override
	public boolean mouseDragged(MouseButtonEvent e, double dx, double dy) {
		e = Ui.scaled(e, f);
		if (dragging != null) {
			dragging.drag().accept(e.x());
			return true;
		}
		return super.mouseDragged(e, dx, dy);
	}

	@Override
	public boolean mouseReleased(MouseButtonEvent e) {
		e = Ui.scaled(e, f);
		dragging = null;
		return super.mouseReleased(e);
	}

	@Override
	public boolean mouseScrolled(double mx, double my, double scrollX, double scrollY) {
		scroll = Math.max(0, Math.min(Math.max(0, contentHeight - ch), scroll - scrollY * 16));
		return true;
	}

	@Override
	public boolean keyPressed(KeyEvent e) {
		if (capturing != null) {
			capturing.set(e.key() == GLFW.GLFW_KEY_ESCAPE ? Settings.Key.NONE : e.key());
			capturing = null;
			return true;
		}
		// Typing anywhere goes into the search, like in Lunar's menu.
		if (!search.isFocused() && e.key() != GLFW.GLFW_KEY_ESCAPE && e.key() != GLFW.GLFW_KEY_TAB) {
			search.setFocused(true);
			setFocused(search);
		}
		return super.keyPressed(e);
	}

	/** Esc: first back from a settings page, then out of the menu. */
	@Override
	public void onClose() {
		if (selected != null) {
			selected = null;
			scroll = 0;
			return;
		}
		onCloseAll();
	}

	private void onCloseAll() {
		ConfigEngine.flush();
		minecraft.setScreen(parent);
	}

	@Override
	public boolean isPauseScreen() {
		return false;
	}
}
