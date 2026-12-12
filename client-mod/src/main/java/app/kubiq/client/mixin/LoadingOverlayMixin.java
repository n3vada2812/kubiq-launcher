package app.kubiq.client.mixin;

import app.kubiq.client.KubiqClient;
import com.mojang.blaze3d.pipeline.RenderPipeline;
import com.mojang.blaze3d.platform.NativeImage;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.LoadingOverlay;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.Identifier;
import net.minecraft.util.ARGB;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.Redirect;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

import java.io.InputStream;
import java.util.function.IntSupplier;

/**
 * Kubiq loading screen: the dark Kubiq background, the Kubiq Client logo and a thin purple
 * progress bar instead of the red/black screen with the Mojang Studios logo. Only the
 * drawing changes; the loading itself, the fade in/out and when it ends stay vanilla.
 *
 * The logo can't come from the normal resource system: this screen IS the resource loading.
 * So it is read once straight from our jar into its own texture (like vanilla does for the
 * Mojang logo), and no text is drawn (fonts aren't loaded yet either).
 */
@Mixin(LoadingOverlay.class)
public class LoadingOverlayMixin {
	@Shadow private float currentProgress;

	@Unique private static final Identifier KUBIQ_LOGO = Identifier.fromNamespaceAndPath("kubiqclient", "loading_logo");
	@Unique private static boolean logoLoaded;

	@Unique
	private static boolean kubiq$loadLogo() {
		if (logoLoaded) return true;
		try (InputStream in = KubiqClient.class.getResourceAsStream("/assets/kubiqclient/textures/gui/logo.png")) {
			if (in == null) return false;
			NativeImage image = NativeImage.read(in);
			Minecraft.getInstance().getTextureManager().register(KUBIQ_LOGO, new DynamicTexture(() -> "Kubiq loading logo", image));
			logoLoaded = true;
		} catch (Exception e) {
			KubiqClient.LOG.warn("Kubiq loading logo not available", e);
		}
		return logoLoaded;
	}

	/** Background color: Kubiq near-black instead of Mojang red (or black). */
	@Redirect(method = "render", at = @At(value = "INVOKE", target = "Ljava/util/function/IntSupplier;getAsInt()I"))
	private int kubiq$background(IntSupplier original) {
		return 0xFF0E0C12;
	}

	/** Vanilla draws the Mojang logo in two halves: draw our logo for the first, skip the second. */
	@Redirect(method = "render", at = @At(value = "INVOKE",
		target = "Lnet/minecraft/client/gui/GuiGraphics;blit(Lcom/mojang/blaze3d/pipeline/RenderPipeline;Lnet/minecraft/resources/Identifier;IIFFIIIIIII)V"))
	private void kubiq$logo(GuiGraphics g, RenderPipeline pipeline, Identifier id, int x, int y, float u, float v,
			int w, int h, int uw, int vh, int tw, int th, int color) {
		if (u > 0) return; // right half of the Mojang logo: our logo is one piece
		if (!kubiq$loadLogo()) return;
		int size = Math.max(32, Math.min(g.guiWidth(), g.guiHeight()) / 4);
		int lx = (g.guiWidth() - size) / 2, ly = (int) (g.guiHeight() * 0.5) - size / 2 - 10;
		g.blit(RenderPipelines.GUI_TEXTURED, KUBIQ_LOGO, lx, ly, 0, 0, size, size, 256, 256, 256, 256, ARGB.white(ARGB.alphaFloat(color)));
	}

	/** Thin purple bar on a dark track instead of the white outlined bar. */
	@Inject(method = "drawProgressBar", at = @At("HEAD"), cancellable = true)
	private void kubiq$bar(GuiGraphics g, int x0, int y0, int x1, int y1, float alpha, CallbackInfo ci) {
		ci.cancel();
		int a = Math.round(alpha * 255) << 24;
		int w = Math.min(x1 - x0, 160);
		int x = (x0 + x1 - w) / 2, y = (y0 + y1) / 2;
		g.fill(x, y, x + w, y + 2, a | 0x2A2535);
		g.fill(x, y, x + Math.round(w * currentProgress), y + 2, a | 0x7A4CF0);
	}
}
