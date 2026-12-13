package app.kubiq.client;

import app.kubiq.client.ui.Lang;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.server.IntegratedServer;
import net.minecraft.network.chat.Component;
import net.minecraft.util.HttpUtil;

/**
 * "Mit Freunden spielen" in the pause menu: one click opens the singleplayer world like
 * "Open to LAN" does. e4mc (bundled) then gives the world a public address and writes it into
 * the chat; ChatComponentMixin hands every chat line to {@link #onChat}, which spots that
 * address and copies it, so the player only has to paste it to friends.
 */
public final class ShareWorld {
	/** e4mc addresses look like "quick-fox-42.eu.e4mc.link". */
	private static final Pattern ADDRESS = Pattern.compile("[a-z0-9-]+(?:\\.[a-z0-9-]+)*\\.e4mc\\.link");
	private static String address;

	private ShareWorld() {}

	/** Only in singleplayer, and only when e4mc is there to make the world reachable. */
	public static boolean available(Minecraft mc) {
		return mc.hasSingleplayerServer() && FabricLoader.getInstance().isModLoaded("e4mc");
	}

	/** The public address of the shared world, null while not shared or e4mc is still working. */
	public static String address(Minecraft mc) {
		return shared(mc) ? address : null;
	}

	public static boolean shared(Minecraft mc) {
		IntegratedServer s = mc.getSingleplayerServer();
		return s != null && s.isPublished();
	}

	public static String label(Minecraft mc) {
		if (!shared(mc)) return Lang.tr("Mit Freunden spielen");
		return address != null ? Lang.tr("Adresse kopieren") : Lang.tr("Adresse kommt …");
	}

	public static void click(Minecraft mc) {
		IntegratedServer s = mc.getSingleplayerServer();
		if (s == null || mc.gameMode == null) return;
		if (s.isPublished()) {
			if (address != null) copy(mc);
			return;
		}
		address = null;
		// Same as "Open to LAN" with the current game mode and no cheats.
		boolean ok = s.publishServer(mc.gameMode.getPlayerMode(), false, HttpUtil.getAvailablePort());
		if (!ok) mc.gui.setOverlayMessage(Component.literal(Lang.tr("Die Welt konnte nicht geöffnet werden.")), false);
	}

	/** Every chat line; picks out e4mc's address once the world was opened. */
	public static void onChat(Component line) {
		if (line == null) return;
		Matcher m = ADDRESS.matcher(line.getString().toLowerCase());
		if (!m.find()) return;
		address = m.group();
		copy(Minecraft.getInstance());
		// A friend was invited before the address existed: send the invite now.
		app.kubiq.client.social.Social.onAddress(address);
	}

	private static void copy(Minecraft mc) {
		mc.keyboardHandler.setClipboard(address);
		mc.gui.setOverlayMessage(Component.literal(Lang.tr("Adresse kopiert: ") + address + Lang.tr(" Schick sie deinen Freunden.")), false);
	}
}
