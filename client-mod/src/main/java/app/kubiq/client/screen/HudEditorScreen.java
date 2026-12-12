package app.kubiq.client.screen;

import app.kubiq.client.core.ConfigEngine;
import app.kubiq.client.KubiqClient;
import app.kubiq.client.ui.Lang;
import net.minecraft.network.chat.CommonComponents;
import app.kubiq.client.hud.HudModule;
import app.kubiq.client.hud.Modules;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/**
 * HUD editor: drag a display to move it, mouse wheel over it to make it bigger or smaller,
 * right-click to hide it. Hidden displays stay visible here (dark, "aus") so a second
 * right-click brings them back. Esc or "Fertig" saves.
 */
public class HudEditorScreen extends Screen {
	private static final double SCALE_STEP = 0.1;
	private final Screen parent;
	private HudModule dragging;
	private int grabX;
	private int grabY;

	public HudEditorScreen(Screen parent) {
		super(Component.literal(Lang.tr("HUD bearbeiten")));
		this.parent = parent;
	}

	@Override
	protected void init() {
		addRenderableWidget(Button.builder(Component.literal(Lang.tr("Standard-Anordnung")), b -> Modules.defaultLayout(minecraft))
			.bounds(width / 2 - 124, height / 2 + 16, 120, 20).build());
		addRenderableWidget(Button.builder(CommonComponents.GUI_DONE, b -> onClose())
			.bounds(width / 2 + 4, height / 2 + 16, 120, 20).build());
	}

	/** Only a light shade instead of the blur, so you see the HUD exactly as in game. */
	@Override
	public void renderBackground(GuiGraphics g, int mouseX, int mouseY, float delta) {
		g.fill(0, 0, width, height, 0x40000000);
	}

	@Override
	public void render(GuiGraphics g, int mouseX, int mouseY, float delta) {
		super.render(g, mouseX, mouseY, delta);
		g.drawCenteredString(font, Component.literal(Lang.tr("Ziehen = verschieben   Mausrad = Größe   Rechtsklick = aus/an")),
			width / 2, height / 2 - 14, 0xFFFFFFFF);
		g.drawCenteredString(font, Component.literal(Lang.tr("Esc = fertig")), width / 2, height / 2 - 2, 0xFFAAAAAA);

		HudModule hover = at(mouseX, mouseY);
		for (HudModule m : Modules.ALL) {
			int x = m.screenX(minecraft), y = m.screenY(minecraft);
			int w = m.shownWidth(minecraft), h = m.shownHeight(minecraft);
			boolean on = m.isEnabled();
			boolean hot = m == dragging || m == hover;
			KubiqClient.drawAt(g, minecraft, m);
			if (!on) {
				// Hidden in game: darkened here, so you can still find it and switch it back on.
				g.fill(x, y, x + w, y + h, 0xC0000000);
				g.drawString(font, Lang.tr("aus"), x + 2, y + 2, 0xFFFF8080, true);
			}
			// Purple frame around every display so you can see what you can grab.
			g.renderOutline(x - 1, y - 1, w + 2, h + 2, hot ? 0xFF7A4CF0 : (on ? 0x807A4CF0 : 0x60FFFFFF));
		}
		if (hover != null) {
			String tip = Lang.tr(hover.name) + "  " + Math.round(hover.scale() * 100) + " %";
			g.drawCenteredString(font, Component.literal(tip), width / 2, height / 2 + 42, 0xFFB39DFF);
		}
	}

	/** The display under the mouse (the last drawn one wins when they overlap). */
	private HudModule at(double mx, double my) {
		HudModule found = null;
		for (HudModule m : Modules.ALL) {
			int x = m.screenX(minecraft), y = m.screenY(minecraft);
			if (mx >= x && mx < x + m.shownWidth(minecraft) && my >= y && my < y + m.shownHeight(minecraft)) found = m;
		}
		return found;
	}

	@Override
	public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
		HudModule m = at(e.x(), e.y());
		if (m != null && e.button() == 0) {
			dragging = m;
			grabX = (int) e.x() - m.screenX(minecraft);
			grabY = (int) e.y() - m.screenY(minecraft);
			return true;
		}
		if (m != null && e.button() == 1) {
			m.setEnabled(!m.isEnabled());
			return true;
		}
		return super.mouseClicked(e, doubleClick);
	}

	@Override
	public boolean mouseDragged(MouseButtonEvent e, double dx, double dy) {
		if (dragging != null) {
			dragging.moveTo(minecraft, (int) e.x() - grabX, (int) e.y() - grabY);
			return true;
		}
		return super.mouseDragged(e, dx, dy);
	}

	@Override
	public boolean mouseReleased(MouseButtonEvent e) {
		dragging = null;
		return super.mouseReleased(e);
	}

	@Override
	public boolean mouseScrolled(double mx, double my, double scrollX, double scrollY) {
		HudModule m = at(mx, my);
		if (m == null || scrollY == 0) return super.mouseScrolled(mx, my, scrollX, scrollY);
		// Keep the top-left corner where it is while the size changes.
		int x = m.screenX(minecraft), y = m.screenY(minecraft);
		double next = m.scale() + Math.signum(scrollY) * SCALE_STEP;
		m.scale.set(next); // the setting clamps and rounds to 0.1 steps
		m.moveTo(minecraft, x, y);
		return true;
	}

	@Override
	public void onClose() {
		ConfigEngine.flush();
		minecraft.setScreen(parent);
	}

	@Override
	public boolean isPauseScreen() {
		return false;
	}
}
