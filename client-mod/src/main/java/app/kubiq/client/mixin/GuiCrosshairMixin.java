package app.kubiq.client.mixin;

import app.kubiq.client.modules.Crosshair;
import com.mojang.blaze3d.pipeline.RenderPipeline;
import net.minecraft.client.gui.Gui;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Redirect;

/**
 * Swaps the vanilla crosshair sprite for the Kubiq crosshair. Only the first blitSprite in
 * renderCrosshair (the crosshair itself); vanilla has already checked first person, hidden
 * HUD and spectator mode by then, and the attack indicator below stays untouched.
 */
@Mixin(Gui.class)
public abstract class GuiCrosshairMixin {
	@Redirect(method = "renderCrosshair", at = @At(value = "INVOKE", ordinal = 0,
			target = "Lnet/minecraft/client/gui/GuiGraphics;blitSprite(Lcom/mojang/blaze3d/pipeline/RenderPipeline;Lnet/minecraft/resources/Identifier;IIII)V"))
	private void kubiq$crosshair(GuiGraphics g, RenderPipeline pipeline, Identifier sprite, int x, int y, int w, int h) {
		if (Crosshair.active()) Crosshair.INSTANCE.render(g);
		else g.blitSprite(pipeline, sprite, x, y, w, h);
	}
}
