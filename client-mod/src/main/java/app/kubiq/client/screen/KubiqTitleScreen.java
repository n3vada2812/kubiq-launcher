package app.kubiq.client.screen;

import app.kubiq.client.ui.Lang;
import app.kubiq.client.ui.Ui;
import net.minecraft.client.resources.language.I18n;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.SharedConstants;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.PlayerFaceRenderer;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.multiplayer.SafetyScreen;
import net.minecraft.client.gui.screens.options.OptionsScreen;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.player.PlayerSkin;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;

/**
 * The Kubiq Client main menu, shown instead of Minecraft's title screen (MinecraftMixin
 * swaps it in). Minecraft's spinning panorama behind a dark veil, the Kubiq Client logo,
 * a few large rounded buttons in smooth type, the player's head and name top right.
 * No Minecraft logo, no Realms, no splash text: it should feel like its own client.
 *
 * Still a TitleScreen subclass, so code that asks "is the title screen open?" (our
 * benchmark, other mods) keeps working. Every TitleScreen method that touches the vanilla
 * widgets we don't create (Realms notifications, splash) is overridden.
 */
public class KubiqTitleScreen extends TitleScreen {
	private static final Identifier LOGO = Identifier.fromNamespaceAndPath("kubiqclient", "textures/gui/logo.png");
	private static final String VERSION = FabricLoader.getInstance().getModContainer("kubiqclient")
		.map(c -> c.getMetadata().getVersion().getFriendlyString()).orElse("");

	private record Hit(int x, int y, int w, int h, Runnable click) {}

	private final List<Hit> hits = new ArrayList<>();
	private Supplier<PlayerSkin> skin;
	/** Own size of the menu, independent of Minecraft's GUI size (Ui.scale). */
	private float f = 1;

	public KubiqTitleScreen() {
		super(false);
	}

	@Override
	protected void init() {
		f = Ui.scale(minecraft);
		width = Math.round(width / f);
		height = Math.round(height / f);
		skin = minecraft.getSkinManager().createLookup(minecraft.getGameProfile(), false);
	}

	@Override
	public void tick() {}

	@Override
	public void added() {}

	@Override
	public void removed() {}

	@Override
	public void renderBackground(GuiGraphics g, int mouseX, int mouseY, float delta) {
		g.pose().pushMatrix();
		g.pose().scale(f, f);
		renderPanorama(g, delta);
		g.fill(0, 0, width, height, 0x900E0C12);
		g.pose().popMatrix();
	}

	@Override
	public void render(GuiGraphics g, int mouseX, int mouseY, float delta) {
		g.pose().pushMatrix();
		g.pose().scale(f, f);
		renderScaled(g, Math.round(mouseX / f), Math.round(mouseY / f));
		g.pose().popMatrix();
	}

	private void renderScaled(GuiGraphics g, int mx, int my) {
		hits.clear();
		int cx = width / 2;

		// Logo + name, a bit above the middle.
		int bw = Math.min(200, width - 40);
		int blockH = 40 + 8 + 22 + 14 + 18 + 4 * 28 + 6;
		int top = Math.max(10, (height - blockH) / 2 - 10);
		g.blit(RenderPipelines.GUI_TEXTURED, LOGO, cx - 20, top, 0, 0, 40, 40, 256, 256, 256, 256);
		Ui.drawCentered(g, font, Ui.title("Kubiq Client"), cx, top + 48, Ui.TEXT);
		Ui.drawCentered(g, font, Ui.text("Minecraft " + SharedConstants.getCurrentVersion().name()), cx, top + 74, Ui.FAINT);

		int y = top + 96;
		int bx = cx - bw / 2;
		button(g, I18n.get("menu.singleplayer"), bx, y, bw, 24, true, mx, my, () -> minecraft.setScreen(new SelectWorldScreen(this)));
		y += 30;
		button(g, I18n.get("menu.multiplayer"), bx, y, bw, 24, false, mx, my, () -> minecraft.setScreen(
			minecraft.options.skipMultiplayerWarning ? new JoinMultiplayerScreen(this) : new SafetyScreen(this)));
		y += 30;
		int half = (bw - 6) / 2;
		button(g, I18n.get("menu.options"), bx, y, half, 22, false, mx, my, () -> minecraft.setScreen(new OptionsScreen(this, minecraft.options)));
		button(g, Lang.tr("Kubiq-Menü"), bx + half + 6, y, bw - half - 6, 22, false, mx, my, () -> minecraft.setScreen(new KubiqScreen(this)));
		y += 30;
		link(g, I18n.get("menu.quit"), cx, y + 4, mx, my, minecraft::stop);

		account(g, mx, my);

		Ui.draw(g, font, "Kubiq Client " + VERSION, 8, height - 14, Ui.FAINT);
		String copy = "Copyright Mojang AB. Do not distribute!";
		Ui.draw(g, font, copy, width - 8 - Ui.width(font, copy), height - 14, Ui.FAINT);
	}

	private void button(GuiGraphics g, String label, int x, int y, int w, int h, boolean primary, int mx, int my, Runnable run) {
		boolean hover = Ui.inside(mx, my, x, y, w, h);
		int bg = primary ? (hover ? Ui.ACCENT_HOVER : Ui.ACCENT) : (hover ? 0xE0262033 : 0xC01C1825);
		Ui.round(g, x, y, w, h, bg);
		if (!primary && hover) Ui.outline(g, x, y, w, h, 0x60B49CF8);
		var text = Ui.bold(label);
		Ui.drawCentered(g, font, text, x + w / 2, y + (h - 8) / 2, Ui.TEXT);
		hits.add(new Hit(x, y, w, h, run));
	}

	private void link(GuiGraphics g, String label, int cx, int y, int mx, int my, Runnable run) {
		int w = Ui.width(font, label);
		boolean hover = Ui.inside(mx, my, cx - w / 2 - 4, y - 3, w + 8, 14);
		Ui.drawCentered(g, font, Ui.text(label), cx, y, hover ? Ui.TEXT : Ui.DIM);
		hits.add(new Hit(cx - w / 2 - 4, y - 3, w + 8, 14, run));
	}

	/** Player head + name, top right. */
	private void account(GuiGraphics g, int mx, int my) {
		String name = minecraft.getUser().getName();
		int w = 12 + 6 + Ui.width(font, name) + 16;
		int x = width - 8 - w, y = 8;
		Ui.round(g, x, y, w, 22, 0xC01C1825);
		if (skin != null) PlayerFaceRenderer.draw(g, skin.get(), x + 6, y + 5, 12);
		Ui.draw(g, font, name, x + 24, y + 7, Ui.TEXT);

		// Friends button left of it, with the number of unread messages + requests.
		int n = app.kubiq.client.social.Social.unreadTotal();
		String label = Lang.tr("Freunde") + (n > 0 ? " (" + n + ")" : "");
		int fw = 12 + Ui.width(font, label) + 12, fx = x - 6 - fw;
		boolean hover = Ui.inside(mx, my, fx, y, fw, 22);
		Ui.round(g, fx, y, fw, 22, n > 0 ? (hover ? Ui.ACCENT_HOVER : Ui.ACCENT) : (hover ? 0xE0262033 : 0xC01C1825));
		Ui.drawBold(g, font, label, fx + 12, y + 7, Ui.TEXT);
		hits.add(new Hit(fx, y, fw, 22, () -> minecraft.setScreen(new FriendsScreen(this))));
	}

	@Override
	public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
		e = Ui.scaled(e, f);
		if (e.button() != 0) return false;
		for (Hit h : hits) {
			if (Ui.inside(e.x(), e.y(), h.x(), h.y(), h.w(), h.h())) {
				minecraft.getSoundManager().play(net.minecraft.client.resources.sounds.SimpleSoundInstance.forUI(
					net.minecraft.sounds.SoundEvents.UI_BUTTON_CLICK, 1.0f));
				h.click().run();
				return true;
			}
		}
		return false;
	}
}
