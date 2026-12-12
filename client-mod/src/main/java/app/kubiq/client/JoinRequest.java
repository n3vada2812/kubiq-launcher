package app.kubiq.client;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;

/**
 * "Direkt beitreten" from the launcher: Kubiq writes a small file <gameDir>/kubiq-join
 * ("world\n<folder>" or "server\n<address>") right before Play. As soon as the game sits on
 * the main menu and is visible (also after a Schnellstart wait), we read it, delete it, and
 * open that world or connect to that server. Works the same for a cold start and for the
 * hidden preloaded game, so the launcher needs no special start arguments.
 */
final class JoinRequest {
	private JoinRequest() {}

	/** A request older than this was left over from a start that never reached the menu. */
	private static final long MAX_AGE_MS = 10 * 60_000;

	static void onTick(Minecraft mc) {
		if (Prewarm.hidden() || mc.level != null || mc.getOverlay() != null || !(mc.screen instanceof TitleScreen)) return;
		Path file = mc.gameDirectory.toPath().resolve("kubiq-join");
		if (!Files.isRegularFile(file)) return;
		List<String> lines;
		try {
			boolean fresh = System.currentTimeMillis() - Files.getLastModifiedTime(file).toMillis() < MAX_AGE_MS;
			lines = Files.readAllLines(file, StandardCharsets.UTF_8);
			Files.deleteIfExists(file); // one request = one join, even if it fails
			if (!fresh || lines.size() < 2) return;
		} catch (Exception e) {
			KubiqClient.LOG.warn("Kubiq: could not read join request", e);
			return;
		}
		String kind = lines.get(0).trim(), target = lines.get(1).trim();
		switch (kind) {
			case "world" -> {
				if (!Files.isDirectory(mc.gameDirectory.toPath().resolve("saves").resolve(target))) {
					KubiqClient.LOG.warn("Kubiq: world '{}' not found", target);
					return;
				}
				KubiqClient.LOG.info("Kubiq: opening world '{}' (Direkt beitreten)", target);
				mc.createWorldOpenFlows().openWorld(target, () -> mc.setScreen(new TitleScreen()));
			}
			case "server" -> {
				if (!ServerAddress.isValidAddress(target)) return;
				KubiqClient.LOG.info("Kubiq: joining server {} (Direkt beitreten)", target);
				ConnectScreen.startConnecting(mc.screen, mc, ServerAddress.parseString(target),
						new ServerData(target, target, ServerData.Type.OTHER), false, null);
			}
			default -> {}
		}
	}
}
