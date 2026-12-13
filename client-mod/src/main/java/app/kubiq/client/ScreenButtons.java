package app.kubiq.client;

import app.kubiq.client.screen.FriendsScreen;
import app.kubiq.client.screen.KubiqScreen;
import app.kubiq.client.social.Social;
import app.kubiq.client.ui.Ui;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.resources.Identifier;

/**
 * A small "Kubiq" chip (logo + name) in the top-left corner of the pause menu that opens the
 * Kubiq menu. Drawn in the Kubiq look instead of a blocky vanilla button. The main menu has
 * its own Kubiq button (KubiqTitleScreen).
 */
final class ScreenButtons {
	private static final Identifier LOGO = Identifier.fromNamespaceAndPath("kubiqclient", "textures/gui/logo.png");
	private static final int X = 6, Y = 6, H = 20;

	private ScreenButtons() {}

	private static int width(net.minecraft.client.gui.Font font) {
		return 6 + 12 + 6 + Ui.width(font, "Kubiq Client") + 8;
	}

	/** "Freunde" chip, with the number of unread messages + requests. */
	private static String friendsLabel() {
		int n = Social.unreadTotal();
		return n > 0 ? app.kubiq.client.ui.Lang.tr("Freunde") + " (" + n + ")" : app.kubiq.client.ui.Lang.tr("Freunde");
	}

	private static int friendsX(net.minecraft.client.Minecraft mc) {
		int x = X + width(mc.font) + 6;
		return ShareWorld.available(mc) ? x + shareWidth(mc) + 6 : x;
	}

	private static int friendsWidth(net.minecraft.client.Minecraft mc) {
		return 8 + Ui.width(mc.font, friendsLabel()) + 8;
	}

	private static int shareWidth(net.minecraft.client.Minecraft mc) {
		return 8 + Ui.width(mc.font, ShareWorld.label(mc)) + 8;
	}

	static void install() {
		ScreenEvents.AFTER_INIT.register((mc, screen, sw, sh) -> {
			// Pause menu opened with F3+Esc has no buttons: leave it empty there too.
			if (!(screen instanceof PauseScreen p) || !p.showsPauseMenu()) return;
			float f = Ui.scale(mc);
			ScreenEvents.afterRender(screen).register((s, g, rawX, rawY, delta) -> {
				int mx = Math.round(rawX / f), my = Math.round(rawY / f);
				g.pose().pushMatrix();
				g.pose().scale(f, f);
				int w = width(mc.font);
				boolean hover = Ui.inside(mx, my, X, Y, w, H);
				Ui.round(g, X, Y, w, H, hover ? 0xF0262033 : 0xD01C1825);
				g.blit(RenderPipelines.GUI_TEXTURED, LOGO, X + 6, Y + 4, 0, 0, 12, 12, 256, 256, 256, 256);
				Ui.drawBold(g, mc.font, "Kubiq Client", X + 24, Y + 6, Ui.TEXT);
				if (ShareWorld.available(mc)) {
					// Second chip: open the world to friends (e4mc), then copy its address.
					int sx = X + w + 6, sw2 = shareWidth(mc);
					boolean shareHover = Ui.inside(mx, my, sx, Y, sw2, H);
					Ui.round(g, sx, Y, sw2, H, shareHover ? 0xFF8B62F3 : Ui.ACCENT);
					Ui.drawBold(g, mc.font, ShareWorld.label(mc), sx + 8, Y + 6, 0xFFFFFFFF);
				}
				int fx = friendsX(mc), fw = friendsWidth(mc);
				boolean friendsHover = Ui.inside(mx, my, fx, Y, fw, H);
				Ui.round(g, fx, Y, fw, H, friendsHover ? 0xF0262033 : 0xD01C1825);
				Ui.drawBold(g, mc.font, friendsLabel(), fx + 8, Y + 6, Social.unreadTotal() > 0 ? Ui.ACCENT_SOFT : Ui.TEXT);
				g.pose().popMatrix();
			});
			ScreenMouseEvents.allowMouseClick(screen).register((s, e) -> {
				if (e.button() == 0 && Ui.inside(e.x() / f, e.y() / f, X, Y, width(mc.font), H)) {
					mc.setScreen(new KubiqScreen(screen));
					return false;
				}
				int sx = X + width(mc.font) + 6;
				if (e.button() == 0 && ShareWorld.available(mc) && Ui.inside(e.x() / f, e.y() / f, sx, Y, shareWidth(mc), H)) {
					ShareWorld.click(mc);
					return false;
				}
				if (e.button() == 0 && Ui.inside(e.x() / f, e.y() / f, friendsX(mc), Y, friendsWidth(mc), H)) {
					mc.setScreen(new FriendsScreen(screen));
					return false;
				}
				return true;
			});
		});
	}
}
