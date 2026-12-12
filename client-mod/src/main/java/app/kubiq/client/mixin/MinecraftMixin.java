package app.kubiq.client.mixin;

import app.kubiq.client.screen.KubiqTitleScreen;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Kubiq main menu instead of the title screen, and the window title
 * "Kubiq Client 1.21.11 - Singleplayer" instead of "Minecraft* 1.21.11 - ...",
 * so it's clear which client is running (only the title text changes, the version stays).
 */
@Mixin(Minecraft.class)
public class MinecraftMixin {
	@Inject(method = "createTitle", at = @At("RETURN"), cancellable = true)
	private void kubiq$title(CallbackInfoReturnable<String> cir) {
		cir.setReturnValue(cir.getReturnValue().replaceFirst("^Minecraft\\*?", "Kubiq Client"));
	}

	/** Whenever Minecraft opens its title screen, the Kubiq main menu opens instead. */
	@ModifyVariable(method = "setScreen", at = @At("HEAD"), argsOnly = true)
	private Screen kubiq$ownTitleScreen(Screen screen) {
		return screen != null && screen.getClass() == TitleScreen.class ? new KubiqTitleScreen() : screen;
	}
}
