package app.kubiq.client.modules;

import app.kubiq.client.ui.Lang;
import app.kubiq.client.core.Category;
import app.kubiq.client.core.Module;
import net.fabricmc.loader.api.FabricLoader;

import java.util.ArrayList;
import java.util.List;

/**
 * A card in the Kubiq menu for a mod that is built into the Kubiq Client (jar-in-jar) or, for
 * the renderer, installed next to it. Always on: Fabric loads nested mods unconditionally.
 * Shows the version that is really loaded, so the card never claims something that isn't there.
 */
public final class BundledMod extends Module {
	private final String modId;
	private final String license;
	private final boolean bundled;

	private BundledMod(String modId, String name, String description, Category category, String license, boolean bundled) {
		super("mod_" + modId, name, description, category, true);
		this.modId = modId;
		this.license = license;
		this.bundled = bundled;
		alwaysOn();
	}

	public boolean loaded() {
		return FabricLoader.getInstance().isModLoaded(modId);
	}

	@Override
	public List<String> info() {
		List<String> lines = new ArrayList<>();
		var container = FabricLoader.getInstance().getModContainer(modId);
		if (container.isPresent()) {
			lines.add("Version " + container.get().getMetadata().getVersion().getFriendlyString() + Lang.tr(" · Lizenz ", " · License ") + license);
			lines.add(Lang.tr(bundled ? "Im Kubiq Client eingebaut und immer aktiv." : "Separat installiert, wechseln im Kubiq-Launcher."));
		} else {
			lines.add(Lang.tr("Nicht geladen."));
		}
		return lines;
	}

	/** Every mod the menu knows about; only those really loaded are registered. */
	public static List<BundledMod> all() {
		List<BundledMod> list = List.of(
			// Renderer: separate download (Sodium's license doesn't allow bundling; the player picks one).
			new BundledMod("vulkanmod", "VulkanMod", "Zeichnet die Welt mit Vulkan statt OpenGL", Category.GRAPHICS, "LGPL-3.0", false),
			new BundledMod("sodium", "Sodium", "Schnellerer OpenGL-Renderer", Category.GRAPHICS, "Polyform Shield", false),
			new BundledMod("lithium", "Lithium", "Spiel-Logik (Mobs, Redstone, Chunks) läuft schneller", Category.PERFORMANCE, "LGPL-3.0", true),
			new BundledMod("ferritecore", "FerriteCore", "Braucht deutlich weniger Arbeitsspeicher", Category.PERFORMANCE, "MIT", true),
			new BundledMod("badoptimizations", "BadOptimizations", "Viele kleine Abkürzungen für ruhigere Frames", Category.PERFORMANCE, "ISC", true),
			new BundledMod("c2me", "C2ME", "Chunks werden parallel erzeugt und geladen", Category.PERFORMANCE, "LGPL-3.0", true),
			new BundledMod("scalablelux", "ScalableLux", "Licht wird auf mehreren Kernen berechnet", Category.PERFORMANCE, "LGPL-3.0", true),
			new BundledMod("ksyxis", "Ksyxis", "Welten laden schneller", Category.PERFORMANCE, "MIT", true),
			new BundledMod("clumps", "Clumps", "Erfahrungskugeln werden zusammengefasst", Category.PERFORMANCE, "MIT", true),
			new BundledMod("dynamic_fps", "Dynamic FPS", "Weniger FPS, wenn das Spiel im Hintergrund ist", Category.PERFORMANCE, "MIT", true),
			new BundledMod("fastquit", "FastQuit", "Welt verlassen ohne Warten", Category.PERFORMANCE, "MIT", true),
			new BundledMod("e4mc", "e4mc", "Welt für Freunde öffnen: Esc → Mit Freunden spielen", Category.NETWORK, "MIT", true)
		);
		List<BundledMod> loaded = new ArrayList<>();
		for (BundledMod m : list) if (m.loaded()) loaded.add(m);
		return loaded;
	}
}
