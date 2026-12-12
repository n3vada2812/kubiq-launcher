package app.kubiq.client.core;

import com.google.gson.JsonElement;
import com.google.gson.JsonPrimitive;

import java.util.List;

/** The setting types the Kubiq menu knows how to show. */
public final class Settings {
	private Settings() {}

	/** On/off switch. */
	public static final class Bool extends Setting<Boolean> {
		public Bool(String id, String name, String description, boolean def) {
			super(id, name, description, def);
		}

		public void toggle() {
			set(!value);
		}

		@Override public JsonElement toJson() { return new JsonPrimitive(value); }

		@Override public void fromJson(JsonElement j) {
			if (j != null && j.isJsonPrimitive() && j.getAsJsonPrimitive().isBoolean()) set(j.getAsBoolean());
		}
	}

	/** Number with a range; step 0 = any value in between (used for positions). */
	public static final class Slider extends Setting<Double> {
		public final double min;
		public final double max;
		public final double step;
		/** Shown after the number, e.g. "x" or " %". */
		public final String unit;

		public Slider(String id, String name, String description, double def, double min, double max, double step, String unit) {
			super(id, name, description, def);
			this.min = min;
			this.max = max;
			this.step = step;
			this.unit = unit;
		}

		@Override protected Double sanitize(Double v) {
			if (v == null || v.isNaN() || v.isInfinite()) return defaultValue;
			double x = Math.max(min, Math.min(max, v));
			if (step > 0) x = min + Math.round((x - min) / step) * step;
			// Avoid 0.30000000000000004 in the file and in the menu.
			return Math.round(x * 10000.0) / 10000.0;
		}

		@Override public JsonElement toJson() { return new JsonPrimitive(value); }

		@Override public void fromJson(JsonElement j) {
			if (j != null && j.isJsonPrimitive() && j.getAsJsonPrimitive().isNumber()) set(j.getAsDouble());
		}
	}

	/** One of a few fixed options; saved by id so labels can be renamed freely. */
	public static final class Choice extends Setting<String> {
		public final List<String> ids;
		public final List<String> labels;

		public Choice(String id, String name, String description, String def, List<String> ids, List<String> labels) {
			super(id, name, description, def);
			if (ids.size() != labels.size() || !ids.contains(def)) throw new IllegalArgumentException(id);
			this.ids = List.copyOf(ids);
			this.labels = List.copyOf(labels);
		}

		public String label() {
			return labels.get(ids.indexOf(value));
		}

		public void next() {
			set(ids.get((ids.indexOf(value) + 1) % ids.size()));
		}

		@Override protected String sanitize(String v) {
			return v != null && ids.contains(v) ? v : defaultValue;
		}

		@Override public JsonElement toJson() { return new JsonPrimitive(value); }

		@Override public void fromJson(JsonElement j) {
			if (j != null && j.isJsonPrimitive() && j.getAsJsonPrimitive().isString()) set(j.getAsString());
		}
	}

	/** A keyboard key (GLFW key code, -1 = none). */
	public static final class Key extends Setting<Integer> {
		public static final int NONE = -1;

		public Key(String id, String name, String description, int def) {
			super(id, name, description, def);
		}

		@Override protected Integer sanitize(Integer v) {
			return v == null || v < NONE || v > 512 ? defaultValue : v;
		}

		@Override public JsonElement toJson() { return new JsonPrimitive(value); }

		@Override public void fromJson(JsonElement j) {
			if (j != null && j.isJsonPrimitive() && j.getAsJsonPrimitive().isNumber()) set(j.getAsInt());
		}
	}

	/** A color with transparency (ARGB), saved as "#AARRGGBB" so people can edit it by hand. */
	public static final class Color extends Setting<Integer> {
		public Color(String id, String name, String description, int def) {
			super(id, name, description, def);
		}

		@Override public JsonElement toJson() { return new JsonPrimitive(String.format("#%08X", value)); }

		@Override public void fromJson(JsonElement j) {
			if (j == null || !j.isJsonPrimitive() || !j.getAsJsonPrimitive().isString()) return;
			String s = j.getAsString();
			if (!s.matches("#[0-9a-fA-F]{8}")) return;
			set((int) Long.parseLong(s.substring(1), 16));
		}
	}
}
