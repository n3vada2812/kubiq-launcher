package app.kubiq.client;

import java.nio.file.Files;
import java.nio.file.Path;
import net.minecraft.client.Minecraft;
import org.lwjgl.glfw.GLFW;

/**
 * "Schnellstart": the Kubiq launcher can start the game in the background with
 * -Dkubiq.prewarm=&lt;file&gt;. The window then stays hidden (see WindowMixin), silent and
 * throttled, until the launcher creates that file when the player presses Play: then the
 * window just appears, already loaded.
 */
public final class Prewarm {
	private static final String PROP = System.getProperty("kubiq.prewarm");
	/** True while the game waits hidden for the Play click. */
	private static volatile boolean hidden = PROP != null && !PROP.isBlank();

	/** The Kubiq launcher that started us; if it disappears (crash), nobody can show us anymore. */
	private static final java.util.Optional<ProcessHandle> LAUNCHER = ProcessHandle.current().parent();
	private static int ticks;

	private Prewarm() {}

	public static boolean hidden() {
		return hidden;
	}

	/** Every client tick (20 per second, render thread). */
	public static void onTick(Minecraft mc) {
		if (!hidden) return;
		Path signal = Path.of(PROP);
		if (Files.exists(signal)) {
			try {
				Files.deleteIfExists(signal);
			} catch (Exception ignored) {
				// Showing matters more than cleaning up; the launcher deletes it before the next prewarm.
			}
			show(mc);
			return;
		}
		if (++ticks % 100 == 0 && LAUNCHER.isPresent() && !LAUNCHER.get().isAlive()) {
			KubiqClient.LOG.info("Kubiq Schnellstart: launcher is gone, closing the hidden game");
			mc.stop();
			return;
		}
		// Fullscreen (VulkanMod, or "fullscreen:true" in options.txt) makes the window visible by
		// itself while switching the display mode. Put it away again (minimized, then hidden),
		// so Minecraft never pops up on its own before the player pressed Play.
		long handle = mc.getWindow().handle();
		if (GLFW.glfwGetWindowAttrib(handle, GLFW.GLFW_VISIBLE) == GLFW.GLFW_TRUE) {
			GLFW.glfwIconifyWindow(handle);
			GLFW.glfwHideWindow(handle);
		}
		// Waiting: no menu music. (The frame rate is held low by FramerateLimitMixin.)
		mc.getMusicManager().stopPlaying();
	}

	/**
	 * Safety net for the 5 FPS limit: only while really waiting in the background. If the
	 * window has the focus anyway (the player is looking at it), it is not hidden anymore.
	 */
	public static boolean throttled(Minecraft mc) {
		if (!hidden) return false;
		if (mc.isWindowActive()) {
			KubiqClient.LOG.info("Kubiq Schnellstart: window got focus without Play, treating it as shown");
			hidden = false;
			return false;
		}
		return true;
	}

	private static void show(Minecraft mc) {
		hidden = false;
		long handle = mc.getWindow().handle();
		GLFW.glfwRestoreWindow(handle); // it may have been minimized while waiting
		GLFW.glfwShowWindow(handle);
		GLFW.glfwFocusWindow(handle);
		KubiqClient.LOG.info("Kubiq Schnellstart: window shown");
	}
}
