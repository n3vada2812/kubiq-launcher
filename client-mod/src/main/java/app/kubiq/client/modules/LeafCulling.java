package app.kubiq.client.modules;

import app.kubiq.client.core.Category;
import app.kubiq.client.core.Module;
import net.minecraft.client.Minecraft;

/**
 * Leaf culling: with see-through leaves (Minecraft option "Blätter: Ausgeschnitten", used by the
 * Ausgewogen/Qualität presets) every leaf block draws all 6 sides, also the ones touching another
 * leaf block deep inside a tree. This skips those inner sides, like vanilla already does for
 * opaque leaves. Trees keep their fancy see-through edges but cost a fraction of the triangles.
 * Works with vanilla, Sodium and VulkanMod: all three ask BlockState.skipRendering (LeavesMixin).
 * Trade-off: through a gap in the outer leaves you see a bit further into the tree.
 */
public final class LeafCulling extends Module {
	public static final LeafCulling INSTANCE = new LeafCulling();

	private LeafCulling() {
		super("leaf_culling", "Blätter-Culling", "Innere Blätter-Seiten nicht zeichnen (nur bei durchsichtigen Blättern)", Category.PERFORMANCE, true);
		// Chunk meshes are built once and cached: rebuild them so a switch shows at once.
		enabled.onChange(on -> {
			Minecraft mc = Minecraft.getInstance();
			if (mc.level != null) mc.levelRenderer.allChanged();
		});
	}

	public static boolean active() {
		return INSTANCE.isEnabled();
	}
}
