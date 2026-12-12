package app.kubiq.client.mixin;

import app.kubiq.client.ShareWorld;
import net.minecraft.client.gui.components.ChatComponent;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Hands chat lines to ShareWorld (finds e4mc's world address). Only reads, never changes. */
@Mixin(ChatComponent.class)
public class ChatComponentMixin {
	// require = 0: if a Minecraft update renames the method, sharing still works, only the
	// automatic copy is missing (the address stays clickable in the chat).
	@Inject(method = "addMessage(Lnet/minecraft/network/chat/Component;)V", at = @At("HEAD"), require = 0)
	private void kubiq$seeLine(Component line, CallbackInfo ci) {
		ShareWorld.onChat(line);
	}
}
