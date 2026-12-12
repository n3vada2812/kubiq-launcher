package app.kubiq.client.modules;

import app.kubiq.client.core.Category;
import app.kubiq.client.core.ConfigEngine;
import app.kubiq.client.core.Module;
import net.minecraft.client.Minecraft;

/**
 * Sprint key toggles instead of having to be held. Uses Minecraft's own "toggle sprint"
 * option, so it behaves exactly like vanilla and servers see nothing unusual.
 */
public final class ToggleSprint extends Module {
	public static final ToggleSprint INSTANCE = new ToggleSprint();

	private ToggleSprint() {
		super("toggle_sprint", "Toggle-Sprint", "Sprint-Taste einmal drücken statt halten", Category.CONTROLS, false);
	}

	@Override public void onStart(Minecraft mc) {
		// First start with this module: take over what the player had set in Minecraft.
		if (!ConfigEngine.hasSaved(id, "enabled")) enabled.set(mc.options.toggleSprint().get());
		else apply(mc, isEnabled());
	}

	@Override public void onEnable() {
		apply(Minecraft.getInstance(), true);
	}

	@Override public void onDisable() {
		apply(Minecraft.getInstance(), false);
	}

	private static void apply(Minecraft mc, boolean on) {
		if (mc.options == null || mc.options.toggleSprint().get() == on) return;
		mc.options.toggleSprint().set(on);
		mc.options.save();
	}
}
