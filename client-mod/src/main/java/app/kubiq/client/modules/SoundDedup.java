package app.kubiq.client.modules;

import app.kubiq.client.ui.Lang;
import app.kubiq.client.core.Category;
import app.kubiq.client.core.Module;
import it.unimi.dsi.fastutil.longs.LongOpenHashSet;
import net.minecraft.client.Minecraft;
import net.minecraft.client.resources.sounds.SoundInstance;
import net.minecraft.client.resources.sounds.TickableSoundInstance;
import net.minecraft.sounds.SoundSource;

import java.util.List;

/**
 * Plays the same sound at the same spot only once per tick. Farms (50 chickens, a wall of
 * pistons, a mob grinder) fire the identical sound many times in one tick: you hear it once
 * anyway, but each copy takes one of the ~250 sound channels. When they're full, Minecraft
 * drops NEW sounds, e.g. a creeper behind you. Deduplicating keeps channels free.
 *
 * Only blocks, animals, monsters, weather and ambient sounds. Never players (footsteps,
 * hits: those carry information in PvP), music, UI, voice, or sounds that follow something
 * (TickableSoundInstance, e.g. minecarts). Only what you hear changes.
 */
public final class SoundDedup extends Module {
	public static final SoundDedup INSTANCE = new SoundDedup();

	private final LongOpenHashSet seenThisTick = new LongOpenHashSet();
	private long seenTick = Long.MIN_VALUE;
	private long saved;

	private SoundDedup() {
		super("sound_dedup", "Sound-Sparmodus", "Gleiche Geräusche an derselben Stelle nur einmal abspielen", Category.PERFORMANCE, true);
	}

	@Override
	public List<String> info() {
		return List.of(Lang.tr("Diese Sitzung zusammengefasst: " + saved + " Geräusche", "Merged this session: " + saved + " sounds"));
	}

	public long saved() {
		return saved;
	}

	/** True = this sound is a same-tick copy and should not be played. */
	public boolean skip(SoundInstance sound) {
		if (!isEnabled() || sound.isRelative() || sound instanceof TickableSoundInstance) return false;
		SoundSource source = sound.getSource();
		if (source != SoundSource.BLOCKS && source != SoundSource.NEUTRAL && source != SoundSource.HOSTILE
				&& source != SoundSource.WEATHER && source != SoundSource.AMBIENT) return false;
		Minecraft mc = Minecraft.getInstance();
		if (mc.level == null) return false;

		long tick = mc.level.getGameTime();
		if (tick != seenTick) {
			seenTick = tick;
			seenThisTick.clear();
		}
		// Half-block grid: two chickens next to each other still both cluck.
		long key = sound.getIdentifier().hashCode();
		key = key * 31 + (long) Math.floor(sound.getX() * 2);
		key = key * 31 + (long) Math.floor(sound.getY() * 2);
		key = key * 31 + (long) Math.floor(sound.getZ() * 2);
		if (seenThisTick.add(key)) return false;
		saved++;
		return true;
	}
}
