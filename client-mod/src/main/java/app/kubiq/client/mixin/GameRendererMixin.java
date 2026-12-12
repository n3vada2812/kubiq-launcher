package app.kubiq.client.mixin;

import app.kubiq.client.modules.Zoom;
import app.kubiq.client.KubiqClient;
import net.minecraft.client.Camera;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Zoom: while the zoom key is held, the field of view is divided by the zoom factor.
 * Same idea as OptiFine's zoom, which servers allow: it only changes what you see.
 */
@Mixin(GameRenderer.class)
public class GameRendererMixin {
	@Inject(method = "getFov", at = @At("RETURN"), cancellable = true)
	private void kubiq$zoom(Camera camera, float partialTick, boolean useFovSetting, CallbackInfoReturnable<Float> cir) {
		if (KubiqClient.zooming()) {
			cir.setReturnValue((float) (cir.getReturnValue() / Math.max(1.0, Zoom.INSTANCE.factor.get())));
		}
	}
}
