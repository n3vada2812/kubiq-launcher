package app.kubiq.client.hud;

import net.minecraft.client.Minecraft;
import org.lwjgl.glfw.GLFW;
import org.lwjgl.glfw.GLFWMouseButtonCallback;

import java.util.ArrayDeque;

/**
 * Counts mouse clicks for the CPS display. We listen to the window's mouse events directly
 * (and pass every event on to Minecraft unchanged), so even very short clicks are counted.
 * Looking at the button once per frame would miss clicks that start and end between two frames.
 * Only counts while playing, not in menus. Only reads input, never creates any.
 */
public final class ClickCounter {
	private static final ArrayDeque<Long> LEFT = new ArrayDeque<>();
	private static final ArrayDeque<Long> RIGHT = new ArrayDeque<>();
	private static boolean leftDown;
	private static boolean rightDown;
	private static GLFWMouseButtonCallback previous;

	private ClickCounter() {}

	/** Hooks into the window once it exists (called when the client has started). */
	public static void install(Minecraft mc) {
		previous = GLFW.glfwSetMouseButtonCallback(mc.getWindow().handle(), (window, button, action, mods) -> {
			boolean down = action == GLFW.GLFW_PRESS;
			if (button == GLFW.GLFW_MOUSE_BUTTON_LEFT) leftDown = down;
			if (button == GLFW.GLFW_MOUSE_BUTTON_RIGHT) rightDown = down;
			if (down && mc.screen == null) {
				if (button == GLFW.GLFW_MOUSE_BUTTON_LEFT) LEFT.addLast(System.currentTimeMillis());
				if (button == GLFW.GLFW_MOUSE_BUTTON_RIGHT) RIGHT.addLast(System.currentTimeMillis());
			}
			if (previous != null) previous.invoke(window, button, action, mods); // Minecraft's own handling
		});
	}

	/** Called every frame from the HUD: forget clicks older than one second. */
	public static void poll() {
		long now = System.currentTimeMillis();
		while (!LEFT.isEmpty() && now - LEFT.peekFirst() > 1000) LEFT.removeFirst();
		while (!RIGHT.isEmpty() && now - RIGHT.peekFirst() > 1000) RIGHT.removeFirst();
	}

	public static int left() { return LEFT.size(); }
	public static int right() { return RIGHT.size(); }
	public static boolean leftDown() { return leftDown; }
	public static boolean rightDown() { return rightDown; }
}
