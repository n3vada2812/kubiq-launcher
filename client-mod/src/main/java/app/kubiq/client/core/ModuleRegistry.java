package app.kubiq.client.core;

import app.kubiq.client.ui.Lang;
import net.minecraft.client.Minecraft;

import java.text.Normalizer;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** All modules of the client, in menu order. Filled once at startup. */
public final class ModuleRegistry {
	private ModuleRegistry() {}

	private static final Map<String, Module> MODULES = new LinkedHashMap<>();

	public static <M extends Module> M register(M module) {
		if (MODULES.putIfAbsent(module.id, module) != null) {
			throw new IllegalStateException("Two modules called " + module.id);
		}
		return module;
	}

	public static List<Module> all() {
		return Collections.unmodifiableList(new ArrayList<>(MODULES.values()));
	}

	public static Module get(String id) {
		return MODULES.get(id);
	}

	public static List<Module> inCategory(Category c) {
		List<Module> out = new ArrayList<>();
		for (Module m : MODULES.values()) if (m.category == c) out.add(m);
		return out;
	}

	/**
	 * Live search for the menu: matches module name, description, category and setting
	 * names. Case and umlauts don't matter ("rustung" finds "Rüstung").
	 */
	public static List<Module> search(String query) {
		String q = fold(query);
		if (q.isBlank()) return all();
		List<Module> out = new ArrayList<>();
		for (Module m : MODULES.values()) {
			StringBuilder text = new StringBuilder(m.name).append(' ').append(m.description).append(' ').append(m.category.label);
			// Also the shown (translated) texts, so English players find "armor" too.
			text.append(' ').append(Lang.tr(m.name)).append(' ').append(Lang.tr(m.description)).append(' ').append(Lang.tr(m.category.label));
			for (Setting<?> s : m.settings()) if (!s.isHidden()) text.append(' ').append(s.name).append(' ').append(Lang.tr(s.name));
			String hay = fold(text.toString());
			boolean all = true;
			for (String word : q.split("\\s+")) {
				if (!hay.contains(word)) { all = false; break; }
			}
			if (all) out.add(m);
		}
		return out;
	}

	/** Lower case without accents: "Rüstung" → "rustung". */
	static String fold(String s) {
		String n = Normalizer.normalize(s, Normalizer.Form.NFD).replaceAll("\\p{M}", "");
		return n.toLowerCase(Locale.ROOT).replace("ß", "ss").trim();
	}

	public static void startAll(Minecraft mc) {
		for (Module m : MODULES.values()) m.onStart(mc);
	}

	public static void tickAll(Minecraft mc) {
		for (Module m : MODULES.values()) if (m.isEnabled()) m.onTick(mc);
	}
}
