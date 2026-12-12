package app.kubiq.client;

import app.kubiq.client.core.ConfigEngine;
import app.kubiq.client.ui.Ui;
import net.minecraft.client.Minecraft;

/**
 * Client 0.12.1 switched Minecraft's GUI size from "automatic" to a smaller fixed size. That
 * also shrank the hotbar, inventory and chat, which the player didn't want: only the Kubiq
 * menus should be smaller, and those now have their own size (Ui.scale). This puts the
 * Minecraft setting back to "automatic" once, if it is still the value we set.
 */
final class GuiSize {
	private GuiSize() {}

	static void undoOnce(Minecraft mc) {
		if (!ConfigEngine.guiScaleDone) return;
		ConfigEngine.guiScaleDone = false;
		ConfigEngine.markDirty();
		if (mc.options.guiScale().get() != Ui.targetScale()) return;
		mc.options.guiScale().set(0);
		mc.options.save();
		mc.resizeDisplay();
		KubiqClient.LOG.info("Kubiq: GUI size set back to automatic");
	}
}
