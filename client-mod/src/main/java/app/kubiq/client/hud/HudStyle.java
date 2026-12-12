package app.kubiq.client.hud;

import app.kubiq.client.core.Category;
import app.kubiq.client.core.Module;
import app.kubiq.client.core.Settings;

/** Looks shared by all HUD displays. Always on, only settings. */
public final class HudStyle extends Module {
	public static final HudStyle INSTANCE = new HudStyle();

	/** Dark box behind HUD texts (easier to read on bright terrain). */
	public final Settings.Bool background;

	private HudStyle() {
		super("hud_style", "HUD-Darstellung", "Aussehen aller Anzeigen", Category.HUD, true);
		alwaysOn();
		background = add(new Settings.Bool("background", "Hintergrund", "Dunkler Kasten hinter den Texten", true));
	}
}
