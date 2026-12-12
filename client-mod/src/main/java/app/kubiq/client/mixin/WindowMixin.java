package app.kubiq.client.mixin;

import app.kubiq.client.Prewarm;
import com.mojang.blaze3d.platform.Window;
import org.lwjgl.glfw.GLFW;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Schnellstart (see Prewarm): create the game window invisible. The hint goes in right before
 * glfwCreateWindow (Minecraft resets all hints just before that). require = 0 because renderer
 * mods like VulkanMod may change this code; the RETURN hook then hides the window instead.
 */
@Mixin(Window.class)
public class WindowMixin {
	@Inject(method = "<init>", require = 0,
		at = @At(value = "INVOKE", target = "Lorg/lwjgl/glfw/GLFW;glfwCreateWindow(IILjava/lang/CharSequence;JJ)J"))
	private void kubiq$hiddenHint(CallbackInfo ci) {
		if (Prewarm.hidden()) GLFW.glfwWindowHint(GLFW.GLFW_VISIBLE, GLFW.GLFW_FALSE);
	}

	@Inject(method = "<init>", at = @At("RETURN"), require = 0)
	private void kubiq$hide(CallbackInfo ci) {
		if (Prewarm.hidden()) GLFW.glfwHideWindow(((Window) (Object) this).handle());
	}
}
