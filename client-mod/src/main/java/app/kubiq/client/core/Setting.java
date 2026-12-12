package app.kubiq.client.core;

import com.google.gson.JsonElement;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.function.Consumer;

/**
 * One value of a module (a switch, a slider, a choice, …). Changing it marks the config
 * dirty, so the ConfigEngine saves it a moment later, and tells listeners (e.g. a graphics
 * setting that has to write another mod's config file).
 *
 * The concrete types live in {@link Settings}. Every setting knows how to read and write
 * itself as JSON and clamps bad values, so a hand-edited or broken file can't crash the game.
 */
public abstract class Setting<T> {
	/** Key in the JSON file; never change it once released, or saved values are lost. */
	public final String id;
	/** German label in the menu. */
	public final String name;
	public final String description;
	public final T defaultValue;
	protected T value;
	/** Hidden settings are saved but not shown as a control (e.g. HUD positions). */
	private boolean hidden;
	private final List<Consumer<T>> listeners = new ArrayList<>();

	protected Setting(String id, String name, String description, T defaultValue) {
		this.id = id;
		this.name = name;
		this.description = description;
		this.defaultValue = defaultValue;
		this.value = defaultValue;
	}

	public T get() {
		return value;
	}

	/** Sets a new value (cleaned up by {@link #sanitize}); does nothing if it is the same. */
	public void set(T newValue) {
		T clean = sanitize(newValue);
		if (Objects.equals(clean, value)) return;
		value = clean;
		ConfigEngine.markDirty();
		if (!ConfigEngine.isLoading()) {
			for (Consumer<T> l : listeners) l.accept(clean);
		}
	}

	public void reset() {
		set(defaultValue);
	}

	public boolean isDefault() {
		return Objects.equals(value, defaultValue);
	}

	/** Called after every change (not while the file is being loaded). */
	public Setting<T> onChange(Consumer<T> listener) {
		listeners.add(listener);
		return this;
	}

	public Setting<T> hide() {
		hidden = true;
		return this;
	}

	public boolean isHidden() {
		return hidden;
	}

	/** Turns any value into an allowed one (clamping, rounding, known choices only). */
	protected T sanitize(T v) {
		return v == null ? defaultValue : v;
	}

	public abstract JsonElement toJson();

	/** Reads a saved value. Wrong types or garbage keep the current value. */
	public abstract void fromJson(JsonElement json);
}
