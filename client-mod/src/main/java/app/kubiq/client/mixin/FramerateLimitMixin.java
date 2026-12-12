package app.kubiq.client.mixin;

import app.kubiq.client.Prewarm;
import com.mojang.blaze3d.platform.FramerateLimitTracker;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Schnellstart (see Prewarm): while the game waits hidden, Minecraft's own frame limiter
 * holds it at 5 FPS, so it barely uses CPU or GPU. Normal limits come back once shown.
 */
@Mixin(FramerateLimitTracker.class)
public class FramerateLimitMixin {
	@Inject(method = "getFramerateLimit", at = @At("RETURN"), cancellable = true)
	private void kubiq$hiddenLimit(CallbackInfoReturnable<Integer> cir) {
		if (Prewarm.throttled(Minecraft.getInstance())) cir.setReturnValue(5);
	}
}
