package app.kubiq.client;

import app.kubiq.client.hud.ClickCounter;
import app.kubiq.client.hud.HudModule;
import app.kubiq.client.hud.Modules;
import app.kubiq.client.hud.HudStyle;
import app.kubiq.client.core.ConfigEngine;
import app.kubiq.client.core.ModuleRegistry;
import app.kubiq.client.modules.BundledMod;
import app.kubiq.client.modules.Crosshair;
import app.kubiq.client.modules.LeafCulling;
import app.kubiq.client.modules.ParticleSaver;
import app.kubiq.client.modules.SoundDedup;
import app.kubiq.client.modules.ToggleSprint;
import app.kubiq.client.modules.Zoom;
import app.kubiq.client.screen.HudEditorScreen;
import app.kubiq.client.screen.FriendsScreen;
import app.kubiq.client.screen.KubiqScreen;
import app.kubiq.client.social.Social;
import com.mojang.blaze3d.platform.InputConstants;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.resources.Identifier;
import org.lwjgl.glfw.GLFW;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Entry point of the Kubiq Client. Registers the keys (menu, zoom) and the HUD layer.
 *
 * Fair play: everything here only shows what the game already knows about YOU (your FPS,
 * clicks, keys, position, armor) or changes your own view (zoom). Nothing reveals other
 * players, nothing moves the camera independently of the player (no freelook), nothing
 * automates input. That keeps it within the rules of big servers like Hypixel.
 */
public final class KubiqClient implements ClientModInitializer {
	public static final String MOD_ID = "kubiqclient";
	public static final Logger LOG = LoggerFactory.getLogger("Kubiq Client");

	private static final KeyMapping.Category CATEGORY =
		KeyMapping.Category.register(Identifier.fromNamespaceAndPath(MOD_ID, "main"));
	public static KeyMapping menuKey;
	public static KeyMapping zoomKey;
	public static KeyMapping friendsKey;

	@Override
	public void onInitializeClient() {
		// All modules first, then their saved values.
		for (HudModule m : Modules.ALL) ModuleRegistry.register(m);
		ModuleRegistry.register(HudStyle.INSTANCE);
		ModuleRegistry.register(Crosshair.INSTANCE);
		ModuleRegistry.register(Zoom.INSTANCE);
		ModuleRegistry.register(ToggleSprint.INSTANCE);
		ModuleRegistry.register(ParticleSaver.INSTANCE);
		ModuleRegistry.register(LeafCulling.INSTANCE);
		ModuleRegistry.register(SoundDedup.INSTANCE);
		for (BundledMod m : BundledMod.all()) ModuleRegistry.register(m);
		ConfigEngine.load();

		menuKey = KeyBindingHelper.registerKeyBinding(
			new KeyMapping("key.kubiqclient.menu", InputConstants.Type.KEYSYM, GLFW.GLFW_KEY_RIGHT_SHIFT, CATEGORY));
		zoomKey = KeyBindingHelper.registerKeyBinding(
			new KeyMapping("key.kubiqclient.zoom", InputConstants.Type.KEYSYM, GLFW.GLFW_KEY_C, CATEGORY));
		friendsKey = KeyBindingHelper.registerKeyBinding(
			new KeyMapping("key.kubiqclient.friends", InputConstants.Type.KEYSYM, GLFW.GLFW_KEY_U, CATEGORY));

		ClientLifecycleEvents.CLIENT_STARTED.register(mc -> {
			ClickCounter.install(mc);
			ModuleRegistry.startAll(mc);
			GuiSize.undoOnce(mc);
			// Kubiq friends: signs in with the account's Mojang key (see Social), quietly off without one.
			Social.start(mc);
		});
		// Never lose the last changes when the game closes.
		ClientLifecycleEvents.CLIENT_STOPPING.register(mc -> {
			ConfigEngine.flush();
			Social.stop();
			LOG.info("Kubiq particle saver: {} particles skipped, sound dedup: {} sounds merged this session", ParticleSaver.INSTANCE.saved(), SoundDedup.INSTANCE.saved());
		});
		ScreenButtons.install();

		ClientTickEvents.END_CLIENT_TICK.register(mc -> {
			Prewarm.onTick(mc);
			JoinRequest.onTick(mc);
			Crosshair.poll(mc);
			Benchmark.onTick(mc);
			ModuleRegistry.tickAll(mc);
			ConfigEngine.tick();
			while (menuKey.consumeClick()) {
				if (mc.screen == null) mc.setScreen(new KubiqScreen(null));
			}
			while (friendsKey.consumeClick()) {
				if (mc.screen == null) mc.setScreen(new FriendsScreen(null));
			}
		});

		HudElementRegistry.addLast(Identifier.fromNamespaceAndPath(MOD_ID, "hud"), (g, tick) -> renderHud(g));
		LOG.info("Kubiq Client ready (menu: right shift)");
	}

	/** Draws every switched-on module at its saved place. */
	private static void renderHud(GuiGraphics g) {
		Minecraft mc = Minecraft.getInstance();
		ClickCounter.poll();
		Benchmark.onFrame(mc);
		if (!ConfigEngine.layoutDone) {
			Modules.defaultLayout(mc);
			ConfigEngine.markDirty();
		}
		// F1 hides the HUD; F3 debug screen covers the top left; the editor draws modules itself.
		if (mc.options.hideGui || mc.getDebugOverlay().showDebugScreen() || mc.screen instanceof HudEditorScreen) return;
		for (HudModule m : Modules.ALL) {
			if (!m.isEnabled()) continue;
			drawAt(g, mc, m);
		}
	}

	public static void drawAt(GuiGraphics g, Minecraft mc, HudModule m) {
		g.pose().pushMatrix();
		g.pose().translate(m.screenX(mc), m.screenY(mc));
		g.pose().scale((float) m.scale(), (float) m.scale());
		m.render(g, mc);
		g.pose().popMatrix();
	}

	/** True while zooming (see {@link Zoom}). */
	public static boolean zooming() {
		return Zoom.INSTANCE.active();
	}
}
