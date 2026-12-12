package app.kubiq.client.mixin;

import app.kubiq.client.modules.ParticleSaver;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.particles.ParticleOptions;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Every world particle passes doAddParticle. We hook the SECOND createParticle call: the normal
 * path, after vanilla's own checks (forced particles take the first call, too far away / particles
 * set to "Minimal" have returned already). So only particles that would really appear count.
 */
@Mixin(ClientLevel.class)
public class ClientLevelParticleMixin {
	@Inject(method = "doAddParticle", cancellable = true, at = @At(value = "INVOKE", ordinal = 1,
			target = "Lnet/minecraft/client/particle/ParticleEngine;createParticle(Lnet/minecraft/core/particles/ParticleOptions;DDDDDD)Lnet/minecraft/client/particle/Particle;"))
	private void kubiq$saveParticles(ParticleOptions options, boolean force, boolean alwaysShow,
			double x, double y, double z, double dx, double dy, double dz, CallbackInfo ci) {
		if (ParticleSaver.INSTANCE.skipSpawn(options, x, y, z)) ci.cancel();
	}
}
