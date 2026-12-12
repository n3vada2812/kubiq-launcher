package app.kubiq.client.modules;

import app.kubiq.client.ui.Lang;
import app.kubiq.client.core.Category;
import app.kubiq.client.core.Module;
import app.kubiq.client.core.Settings;
import it.unimi.dsi.fastutil.longs.LongOpenHashSet;
import net.minecraft.client.Minecraft;
import net.minecraft.core.particles.ParticleOptions;

import java.util.List;

/**
 * Fewer particles where nobody would notice the difference. Vanilla 1.21.11 already skips
 * particles outside the view and further than 32 blocks, so the gain is at spawn time:
 * - doubles: the same particle type spawned at (almost) the same spot in the same tick
 *   (farms, fires, many mobs in one place) is drawn once instead of 5-50 times,
 * - far away (16-32 blocks): only every second particle; they're a few pixels there,
 * - a lower limit for all particles together (vanilla: 16384 per kind) so explosions and big
 *   farms can't build up tens of thousands of particles that all tick every frame.
 * "Forced" particles (the server asked for them to be always visible) are never touched.
 * Only visuals: the server and other players see no difference.
 */
public final class ParticleSaver extends Module {
	public static final ParticleSaver INSTANCE = new ParticleSaver();

	public final Settings.Bool dedupe;
	public final Settings.Bool thinFar;
	public final Settings.Slider limit;

	/** Keys (type + position on a 1/4 block grid) of particles spawned in the current tick. */
	private final LongOpenHashSet seenThisTick = new LongOpenHashSet();
	private long seenTick = Long.MIN_VALUE;
	private int farCounter;
	private long saved;

	private ParticleSaver() {
		super("particle_saver", "Partikel-Sparmodus", "Doppelte und ferne Partikel weglassen, Obergrenze für alle", Category.PERFORMANCE, true);
		dedupe = add(new Settings.Bool("dedupe", "Doppelte zusammenfassen", "Gleiche Partikel an derselben Stelle nur einmal zeichnen", true));
		thinFar = add(new Settings.Bool("thin_far", "Ferne ausdünnen", "Ab 16 Blöcken nur jedes zweite Partikel", true));
		limit = add(new Settings.Slider("limit", "Obergrenze", "So viele Partikel höchstens gleichzeitig", 4000, 1000, 16000, 500, ""));
	}

	@Override
	public List<String> info() {
		return List.of(Lang.tr("Diese Sitzung gespart: " + saved() + " Partikel", "Saved this session: " + saved() + " particles"));
	}

	/** Called for every normal (not forced) particle before vanilla creates it. True = skip it. */
	public boolean skipSpawn(ParticleOptions options, double x, double y, double z) {
		if (!isEnabled()) return false;
		Minecraft mc = Minecraft.getInstance();
		if (mc.level == null) return false;

		if (dedupe.get()) {
			long tick = mc.level.getGameTime();
			if (tick != seenTick) {
				seenTick = tick;
				seenThisTick.clear();
			}
			long key = System.identityHashCode(options.getType());
			key = key * 31 + (long) Math.floor(x * 4);
			key = key * 31 + (long) Math.floor(y * 4);
			key = key * 31 + (long) Math.floor(z * 4);
			if (!seenThisTick.add(key)) return count();
		}
		if (thinFar.get() && mc.gameRenderer.getMainCamera().position().distanceToSqr(x, y, z) > 16 * 16) {
			if ((farCounter++ & 1) == 1) return count();
		}
		return false;
	}

	/** Called before any particle is added to the engine. True = the limit is reached. */
	public boolean overLimit(int current) {
		return isEnabled() && current >= limit.get() && count();
	}

	public long saved() {
		return saved;
	}

	private boolean count() {
		saved++;
		return true;
	}
}
