package app.kubiq.client.hud;

import app.kubiq.client.ui.Lang;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.item.ItemStack;

import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.List;

/**
 * All HUD modules. Only fair information that the game shows anyway or that you could
 * count yourself (no enemy positions, no hitboxes): the same rules Hypixel uses for
 * allowed mods.
 */
public final class Modules {
	private Modules() {}

	public static final HudModule FPS = new Fps();
	public static final HudModule CPS = new Cps();
	public static final HudModule KEYS = new Keystrokes();
	public static final HudModule COORDS = new Coords();
	public static final HudModule ARMOR = new Armor();
	public static final HudModule CLOCK = new Clock();
	public static final List<HudModule> ALL = List.of(FPS, CPS, KEYS, COORDS, ARMOR, CLOCK);

	/**
	 * Neat starting layout, worked out in pixels for the current screen (fractions alone
	 * would make small boxes overlap on small windows): FPS, CPS and coordinates stacked
	 * top left, clock top right, keys bottom left, armor bottom right.
	 */
	public static void defaultLayout(Minecraft mc) {
		// Normal size again, then the usual places.
		for (HudModule m : ALL) { m.scale.set(1.0); }
		int y = 2;
		for (HudModule m : List.of(FPS, CPS, COORDS)) {
			m.moveTo(mc, 2, y);
			y += m.shownHeight(mc) + 2;
		}
		int w = mc.getWindow().getGuiScaledWidth();
		int h = mc.getWindow().getGuiScaledHeight();
		CLOCK.moveTo(mc, w - CLOCK.shownWidth(mc) - 2, 2);
		KEYS.moveTo(mc, 2, h - KEYS.shownHeight(mc) - 30);
		ARMOR.moveTo(mc, w - ARMOR.shownWidth(mc) - 2, h - ARMOR.shownHeight(mc) - 30);
		app.kubiq.client.core.ConfigEngine.layoutDone = true;
	}

	/** "FPS 240" */
	static final class Fps extends HudModule {
		Fps() { super("fps", "FPS", "Bilder pro Sekunde", true, 0.0, 0.0); }

		private String text(Minecraft mc) { return String.valueOf(mc.getFps()); }

		@Override public int width(Minecraft mc) { return textWidth(mc, "FPS " + text(mc)); }
		@Override public int height(Minecraft mc) { return mc.font.lineHeight + PAD * 2 - 1; }
		@Override public void render(GuiGraphics g, Minecraft mc) { textLine(g, mc, "FPS", text(mc)); }
	}

	/** "CPS 9 | 3": clicks per second, left | right. */
	static final class Cps extends HudModule {
		Cps() { super("cps", "CPS", "Klicks pro Sekunde, links | rechts", true, 0.0, 0.035); }

		private String text() { return ClickCounter.left() + " | " + ClickCounter.right(); }

		@Override public int width(Minecraft mc) { return textWidth(mc, "CPS " + text()); }
		@Override public int height(Minecraft mc) { return mc.font.lineHeight + PAD * 2 - 1; }
		@Override public void render(GuiGraphics g, Minecraft mc) { textLine(g, mc, "CPS", text()); }
	}

	/** W A S D + Space and both mouse buttons; pressed keys light up purple. */
	static final class Keystrokes extends HudModule {
		private static final int K = 20; // key size
		private static final int GAP = 2;

		Keystrokes() { super("keys", "Tastatur-Anzeige", "WASD, Leertaste und Maustasten", true, 0.0, 0.72); }

		@Override public int width(Minecraft mc) { return K * 3 + GAP * 2; }
		@Override public int height(Minecraft mc) { return K * 3 + GAP * 3 + 12; }

		@Override public void render(GuiGraphics g, Minecraft mc) {
			var o = mc.options;
			key(g, mc, K + GAP, 0, K, K, label(o.keyUp), o.keyUp.isDown());
			key(g, mc, 0, K + GAP, K, K, label(o.keyLeft), o.keyLeft.isDown());
			key(g, mc, K + GAP, K + GAP, K, K, label(o.keyDown), o.keyDown.isDown());
			key(g, mc, (K + GAP) * 2, K + GAP, K, K, label(o.keyRight), o.keyRight.isDown());
			int half = (K * 3 + GAP * 2 - GAP) / 2;
			int y = (K + GAP) * 2;
			key(g, mc, 0, y, half, K, "LMB", ClickCounter.leftDown());
			key(g, mc, half + GAP, y, half, K, "RMB", ClickCounter.rightDown());
			key(g, mc, 0, y + K + GAP, K * 3 + GAP * 2, 12, "", o.keyJump.isDown());
		}

		/** The key as the player bound it (shows "Z" for German QWERTZ users who moved it). */
		private static String label(KeyMapping k) {
			String s = k.getTranslatedKeyMessage().getString();
			return s.length() > 3 ? s.substring(0, 3) : s;
		}

		private static void key(GuiGraphics g, Minecraft mc, int x, int y, int w, int h, String text, boolean down) {
			g.fill(x, y, x + w, y + h, down ? BOX_ON : BOX);
			if (!text.isEmpty()) {
				int tw = mc.font.width(text);
				g.drawString(mc.font, text, x + (w - tw) / 2, y + (h - mc.font.lineHeight) / 2 + 1, TEXT, true);
			} else {
				// Space bar: a thin line instead of a label.
				g.fill(x + w / 2 - 10, y + h / 2, x + w / 2 + 10, y + h / 2 + 1, down ? TEXT : DIM);
			}
		}
	}

	/** Position and the direction you look at. */
	static final class Coords extends HudModule {
		Coords() { super("coords", "Koordinaten", "Position und Blickrichtung", false, 0.0, 0.07); }

		private String[] lines(Minecraft mc) {
			if (mc.player == null) return new String[] {"XYZ -"};
			var p = mc.player.blockPosition();
			String dir = switch (mc.player.getDirection()) {
				case NORTH -> Lang.tr("Nord (-Z)");
				case SOUTH -> Lang.tr("Süd (+Z)");
				case WEST -> Lang.tr("West (-X)");
				case EAST -> Lang.tr("Ost (+X)");
				default -> "";
			};
			return new String[] {"XYZ " + p.getX() + " " + p.getY() + " " + p.getZ(), Lang.tr("Blick") + " " + dir};
		}

		@Override public int width(Minecraft mc) {
			int w = 0;
			for (String l : lines(mc)) w = Math.max(w, mc.font.width(l));
			return w + PAD * 2;
		}
		@Override public int height(Minecraft mc) { return mc.font.lineHeight * 2 + PAD * 2 + 1; }

		@Override public void render(GuiGraphics g, Minecraft mc) {
			box(g, width(mc), height(mc));
			String[] l = lines(mc);
			for (int i = 0; i < l.length; i++) {
				int sp = l[i].indexOf(' ');
				g.drawString(mc.font, l[i].substring(0, sp), PAD, PAD + i * (mc.font.lineHeight + 1), ACCENT, true);
				g.drawString(mc.font, l[i].substring(sp), PAD + mc.font.width(l[i].substring(0, sp)), PAD + i * (mc.font.lineHeight + 1), TEXT, true);
			}
		}
	}

	/** Armor pieces with durability left, plus the item in hand. */
	static final class Armor extends HudModule {
		private static final EquipmentSlot[] SLOTS = {
			EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS, EquipmentSlot.FEET, EquipmentSlot.MAINHAND
		};

		Armor() { super("armor", "Rüstung", "Rüstung und Item in der Hand mit Haltbarkeit", true, 1.0, 0.75); }

		@Override public int width(Minecraft mc) { return 16 + 4 + mc.font.width("9999"); }
		@Override public int height(Minecraft mc) { return SLOTS.length * 17; }

		@Override public void render(GuiGraphics g, Minecraft mc) {
			if (mc.player == null) return;
			int y = 0;
			for (EquipmentSlot slot : SLOTS) {
				ItemStack stack = mc.player.getItemBySlot(slot);
				if (!stack.isEmpty()) {
					g.renderItem(stack, 0, y);
					if (stack.isDamageableItem()) {
						int left = stack.getMaxDamage() - stack.getDamageValue();
						float part = left / (float) stack.getMaxDamage();
						// Green → orange → red as it wears out (same traffic light as Kubiq's mod check).
						int color = part > 0.5f ? 0xFF3DDC84 : part > 0.2f ? 0xFFF5A524 : 0xFFEF5350;
						g.drawString(mc.font, String.valueOf(left), 20, y + 4, color, true);
					} else if (stack.getCount() > 1) {
						g.drawString(mc.font, String.valueOf(stack.getCount()), 20, y + 4, TEXT, true);
					}
				}
				y += 17;
			}
		}
	}

	/** Real-world time: handy so you don't play past midnight by accident. */
	static final class Clock extends HudModule {
		private static final DateTimeFormatter FMT = DateTimeFormatter.ofPattern("HH:mm");

		Clock() { super("clock", "Uhrzeit", "Echte Uhrzeit, damit du nicht zu lange spielst", false, 1.0, 0.0); }

		private String text() { return LocalTime.now().format(FMT); }

		@Override public int width(Minecraft mc) { return textWidth(mc, Lang.tr("Uhr") + " " + text()); }
		@Override public int height(Minecraft mc) { return mc.font.lineHeight + PAD * 2 - 1; }
		@Override public void render(GuiGraphics g, Minecraft mc) { textLine(g, mc, Lang.tr("Uhr"), text()); }
	}
}
