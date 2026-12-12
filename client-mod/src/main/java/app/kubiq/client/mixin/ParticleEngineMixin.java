package app.kubiq.client.mixin;

import app.kubiq.client.modules.ParticleSaver;
import net.minecraft.client.particle.Particle;
import net.minecraft.client.particle.ParticleEngine;
import net.minecraft.client.particle.ParticleGroup;
import net.minecraft.client.particle.ParticleRenderType;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

import java.util.Map;
import java.util.Queue;

/** Overall particle limit (ParticleSaver): also covers block-break and explosion particles. */
@Mixin(ParticleEngine.class)
public class ParticleEngineMixin {
	@Shadow @Final private Map<ParticleRenderType, ParticleGroup<?>> particles;
	@Shadow @Final private Queue<Particle> particlesToAdd;

	@Inject(method = "add", at = @At("HEAD"), cancellable = true)
	private void kubiq$limit(Particle particle, CallbackInfo ci) {
		if (!ParticleSaver.INSTANCE.isEnabled()) return;
		int count = particlesToAdd.size();
		for (ParticleGroup<?> group : particles.values()) count += ((ParticleGroupAccessor) group).kubiq$particles().size();
		if (ParticleSaver.INSTANCE.overLimit(count)) ci.cancel();
	}
}
