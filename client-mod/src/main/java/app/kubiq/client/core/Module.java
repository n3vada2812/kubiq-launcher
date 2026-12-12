package app.kubiq.client.core;

import net.minecraft.client.Minecraft;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * One feature of the Kubiq Client (an HUD display, zoom, a graphics option …).
 * A module has an on/off switch and any number of settings; the menu builds its controls
 * from them automatically, the ConfigEngine saves them, the search finds them.
 *
 * Lifecycle: constructed at startup → values loaded from the file → {@link #onStart} once the
 * game is ready → {@link #onEnable}/{@link #onDisable} whenever the switch changes →
 * {@link #onTick} every client tick while enabled.
 */
public abstract class Module {
	/** Key in the JSON file; never change it once released. */
	public final String id;
	public final String name;
	public final String description;
	public final Category category;
	public final Settings.Bool enabled;
	private final List<Setting<?>> settings = new ArrayList<>();
	/** False for modules that are always active and only have settings (e.g. "HUD-Darstellung"). */
	private boolean toggleable = true;

	protected Module(String id, String name, String description, Category category, boolean defaultOn) {
		this.id = id;
		this.name = name;
		this.description = description;
		this.category = category;
		this.enabled = add(new Settings.Bool("enabled", "Aktiv", "Modul an oder aus", defaultOn));
		enabled.onChange(on -> {
			if (on) onEnable();
			else onDisable();
		});
	}

	/** Registers a setting so it is saved and shown in the menu. Returns it for a field. */
	protected final <S extends Setting<?>> S add(S setting) {
		for (Setting<?> s : settings) {
			if (s.id.equals(setting.id)) throw new IllegalStateException(id + " has two settings called " + s.id);
		}
		settings.add(setting);
		return setting;
	}

	/** Makes the module permanently on, without a switch in the menu. */
	protected final void alwaysOn() {
		toggleable = false;
		enabled.hide();
	}

	public final List<Setting<?>> settings() {
		return Collections.unmodifiableList(settings);
	}

	public final boolean isToggleable() {
		return toggleable;
	}

	public final boolean isEnabled() {
		return !toggleable || enabled.get();
	}

	public final void setEnabled(boolean on) {
		if (toggleable) enabled.set(on);
	}

	/** Extra read-only lines for the settings page (version, license, …). */
	public java.util.List<String> info() {
		return java.util.List.of();
	}

	/** Once, when the game has started and the saved values are loaded. */
	public void onStart(Minecraft mc) {}

	public void onEnable() {}

	public void onDisable() {}

	/** Every client tick (20 per second), only while enabled. */
	public void onTick(Minecraft mc) {}
}
