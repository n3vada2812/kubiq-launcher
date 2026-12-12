package app.kubiq.client.core;

import com.google.gson.JsonObject;

/**
 * Upgrades older kubiqclient.json files so nobody loses their HUD layout.
 * Version 1 (client ≤ 0.6.0) had no "version" field: modules with enabled/x/y/scale (same
 * names as now) plus loose "zoomFactor" and "hudBackground" values.
 */
final class Migration {
	private Migration() {}

	static JsonObject upgrade(JsonObject json) {
		int version = json.has("version") && json.get("version").isJsonPrimitive() ? json.get("version").getAsInt() : 1;
		if (version < 2) {
			JsonObject modules = json.has("modules") && json.get("modules").isJsonObject() ? json.getAsJsonObject("modules") : new JsonObject();
			if (json.has("zoomFactor")) {
				JsonObject zoom = new JsonObject();
				zoom.add("factor", json.remove("zoomFactor"));
				modules.add("zoom", zoom);
			}
			if (json.has("hudBackground")) {
				JsonObject style = new JsonObject();
				style.add("background", json.remove("hudBackground"));
				modules.add("hud_style", style);
			}
			json.add("modules", modules);
			json.addProperty("version", 2);
		}
		return json;
	}
}
