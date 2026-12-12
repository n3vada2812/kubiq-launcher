package app.kubiq.client.modules;

import app.kubiq.client.KubiqClient;
import app.kubiq.client.core.Category;
import app.kubiq.client.core.Module;
import app.kubiq.client.core.Settings;
import net.minecraft.client.Minecraft;

/**
 * Zoom while the zoom key (C, changeable in Minecraft's controls) is held: the field of view
 * is divided by the factor (GameRendererMixin). Like OptiFine's zoom, which servers allow.
 */
public final class Zoom extends Module {
	public static final Zoom INSTANCE = new Zoom();

	public final Settings.Slider factor;

	private Zoom() {
		super("zoom", "Zoom", "Heranzoomen, solange die Zoom-Taste (C) gedrückt ist", Category.CONTROLS, true);
		factor = add(new Settings.Slider("factor", "Stärke", "Wie stark herangezoomt wird", 4.0, 2.0, 10.0, 1.0, "x"));
	}

	/** True while zooming: module on, key held, no menu open. */
	public boolean active() {
		return isEnabled() && KubiqClient.zoomKey != null && KubiqClient.zoomKey.isDown() && Minecraft.getInstance().screen == null;
	}
}
