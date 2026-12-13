package app.kubiq.client.screen;

import app.kubiq.client.ShareWorld;
import app.kubiq.client.social.Social;
import app.kubiq.client.social.Social.Friend;
import app.kubiq.client.social.Social.Msg;
import app.kubiq.client.ui.Lang;
import app.kubiq.client.ui.Ui;
import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.components.PlayerFaceRenderer;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;
import net.minecraft.util.FormattedCharSequence;
import net.minecraft.world.entity.player.PlayerSkin;
import org.lwjgl.glfw.GLFW;

/**
 * The friends window (Kubiq key "U", the "Freunde" button in the main menu and the pause menu).
 * A real chat window like a messenger: friends with their heads on the left, the conversation
 * on the right in Discord style (head + name + time once per group, day separators), world
 * invites as cards with a "Beitreten" button, and the text field at the bottom.
 *
 * Immediate mode like KubiqScreen: every frame lays out and draws everything and remembers the
 * clickable areas. Only the two text fields are real Minecraft widgets.
 */
public class FriendsScreen extends Screen {
	private static final DateTimeFormatter CLOCK = DateTimeFormatter.ofPattern("HH:mm").withZone(ZoneId.systemDefault());
	private static final DateTimeFormatter DAY = DateTimeFormatter.ofPattern("d.M.yyyy");
	/** Messages closer together than this (same sender) share one head + name. */
	private static final long GROUP_MS = 5 * 60_000;

	private final Screen parent;
	private float f = 1;
	private int px, py, pw, ph, sideW;
	private int chatX, chatY, chatW, chatH; // message area
	private EditBox addBox, msgBox;
	private double listScroll, chatScroll;
	private int listHeight, chatHeight;
	private String confirmRemove; // uuid whose "Entfernen" was clicked once
	private Supplier<PlayerSkin> mySkin;

	private record Hit(int x, int y, int w, int h, Runnable click) {}

	private final List<Hit> hits = new ArrayList<>();

	public FriendsScreen(Screen parent) {
		super(Component.literal("Kubiq Friends"));
		this.parent = parent;
	}

	@Override
	protected void init() {
		f = Ui.scale(minecraft) * 0.8f;
		width = Math.round(width / f);
		height = Math.round(height / f);
		// Nearly the whole screen, like a messenger window.
		pw = Math.min(width - 24, 860);
		ph = Math.min(height - 24, 500);
		px = (width - pw) / 2;
		py = (height - ph) / 2;
		sideW = Math.max(150, Math.min(210, pw / 3));
		chatX = px + sideW + 1;
		chatW = pw - sideW - 1;
		chatY = py + 44;
		chatH = ph - 44 - 44;

		addBox = new EditBox(font, px + 18, py + 48, sideW - 64, 12, Component.literal(Lang.tr("Minecraft-Name")));
		addBox.setBordered(false);
		addBox.setHint(Ui.text(Lang.tr("Freund hinzufügen …", "Add a friend …")).copy().withColor(Ui.FAINT));
		addBox.setTextColor(Ui.TEXT);
		addBox.setMaxLength(16);
		addRenderableWidget(addBox);

		msgBox = new EditBox(font, chatX + 22, py + ph - 26, chatW - 110, 12, Component.literal(Lang.tr("Nachricht")));
		msgBox.setBordered(false);
		msgBox.setTextColor(Ui.TEXT);
		msgBox.setMaxLength(1000);
		addRenderableWidget(msgBox);

		mySkin = minecraft.getSkinManager().createLookup(minecraft.getGameProfile(), false);
		if (Social.openChat != null) {
			Social.loadChat(Social.openChat);
			setFocused(msgBox);
		}
	}

	@Override
	public void renderBackground(GuiGraphics g, int mouseX, int mouseY, float delta) {
		g.pose().pushMatrix();
		g.pose().scale(f, f);
		if (minecraft.level == null) renderPanorama(g, delta);
		g.fill(0, 0, width, height, minecraft.level == null ? 0xB00E0C12 : 0x90000000);
		g.pose().popMatrix();
	}

	@Override
	public void render(GuiGraphics g, int mouseX, int mouseY, float delta) {
		g.pose().pushMatrix();
		g.pose().scale(f, f);
		int mx = Math.round(mouseX / f), my = Math.round(mouseY / f);
		hits.clear();
		Ui.round(g, px, py, pw, ph, Ui.PANEL);
		Ui.round(g, px, py, sideW, ph, Ui.SIDEBAR);

		boolean ready = Social.phase == Social.Phase.READY;
		if (!ready) {
			status(g, mx, my);
		} else {
			side(g, mx, my);
			chat(g, mx, my);
		}
		close(g, mx, my);
		// Text fields last, so they sit on top of their boxes.
		addBox.visible = ready;
		msgBox.visible = ready && Social.openChat != null;
		if (addBox.visible) addBox.render(g, mx, my, delta);
		if (msgBox.visible) msgBox.render(g, mx, my, delta);
		g.pose().popMatrix();
	}

	private void close(GuiGraphics g, int mx, int my) {
		int x = px + pw - 24, y = py + 13;
		boolean hover = Ui.inside(mx, my, x, y, 18, 18);
		Ui.round(g, x, y, 18, 18, hover ? Ui.CARD_HOVER : Ui.CARD);
		Ui.drawCentered(g, font, Ui.bold("x"), x + 9, y + 5, hover ? Ui.TEXT : Ui.DIM);
		hits.add(new Hit(x, y, 18, 18, this::onClose));
	}

	// ───────────────────────── Not signed in ─────────────────────────

	private void status(GuiGraphics g, int mx, int my) {
		Ui.drawBold(g, font, Lang.tr("Freunde"), px + 14, py + 16, Ui.TEXT);
		int cx = px + sideW + (pw - sideW) / 2, y = py + ph / 2 - 16;
		String line = switch (Social.phase) {
			case CONNECTING -> Lang.tr("Verbinde mit Kubiq …", "Connecting to Kubiq …");
			case FAILED -> Lang.tr("Freunde gerade nicht erreichbar", "Friends aren't reachable right now");
			default -> Lang.tr("Freunde sind aus", "Friends are off");
		};
		Ui.drawCentered(g, font, Ui.bold(line), cx, y, Ui.TEXT);
		if (!Social.error.isEmpty()) Ui.drawCentered(g, font, Ui.text(Ui.clip(font, Social.error, pw - sideW - 40)), cx, y + 13, Ui.DIM);
		if (Social.phase != Social.Phase.CONNECTING) {
			button(g, Lang.tr("Nochmal versuchen", "Try again"), cx - 55, y + 30, 110, 18, mx, my, true, () -> Social.start(minecraft));
		}
	}

	// ───────────────────────── Friends list ─────────────────────────

	private void side(GuiGraphics g, int mx, int my) {
		// Header: own head + name
		head(g, mySkin, Social.myName, px + 12, py + 12, 20);
		Ui.drawBold(g, font, Lang.tr("Freunde"), px + 38, py + 13, Ui.TEXT);
		Ui.draw(g, font, Ui.clip(font, Social.myName, sideW - 50), px + 38, py + 24, Ui.FAINT);

		// Add field + button
		Ui.round(g, px + 10, py + 42, sideW - 46, 22, Ui.CARD);
		button(g, "+", px + sideW - 32, py + 42, 22, 22, mx, my, true, this::addFriend);

		int top = py + 72, bottom = py + ph - 6;
		g.enableScissor(px, top, px + sideW, bottom);
		int y = top - (int) listScroll, start = y;
		List<Friend> incoming = new ArrayList<>(), online = new ArrayList<>(), offline = new ArrayList<>(), outgoing = new ArrayList<>();
		for (Friend fr : Social.friends) {
			switch (fr.state()) {
				case "incoming" -> incoming.add(fr);
				case "outgoing" -> outgoing.add(fr);
				default -> (fr.online() ? online : offline).add(fr);
			}
		}
		y = group(g, Lang.tr("Anfragen") + " · " + incoming.size(), incoming, y, mx, my, top, bottom);
		y = group(g, "Online · " + online.size(), online, y, mx, my, top, bottom);
		y = group(g, "Offline · " + offline.size(), offline, y, mx, my, top, bottom);
		y = group(g, Lang.tr("Gesendet") + " · " + outgoing.size(), outgoing, y, mx, my, top, bottom);
		if (Social.friends.isEmpty()) {
			for (FormattedCharSequence l : font.split(Ui.text(Lang.tr("Noch keine Freunde. Gib oben einen Minecraft-Namen ein.", "No friends yet. Type a Minecraft name up top.")), sideW - 28)) {
				g.drawString(font, l, px + 14, y, Ui.DIM, false);
				y += 11;
			}
		}
		listHeight = y - start;
		g.disableScissor();
	}

	private int group(GuiGraphics g, String title, List<Friend> list, int y, int mx, int my, int top, int bottom) {
		if (list.isEmpty()) return y;
		Ui.draw(g, font, title.toUpperCase(), px + 14, y + 2, Ui.FAINT);
		y += 14;
		for (Friend fr : list) {
			int x = px + 6, w = sideW - 12, h = 30;
			boolean visible = y + h > top && y < bottom;
			boolean hover = visible && Ui.inside(mx, my, x, y, w, h) && my >= top && my < bottom;
			boolean open = fr.uuid().equals(Social.openChat);
			if (open) Ui.round(g, x, y, w, h, Ui.CARD);
			else if (hover) Ui.round(g, x, y, w, h, 0x18FFFFFF);
			boolean dim = fr.state().equals("friend") && !fr.online();
			head(g, Social.head(fr.uuid()), fr.name(), x + 6, y + 6, 18);
			if (dim) g.fill(x + 6, y + 6, x + 24, y + 24, 0x80141118);
			int unread = Social.unread.getOrDefault(fr.uuid(), 0);
			int right = fr.state().equals("incoming") ? 48 : unread > 0 ? 22 : 0;
			int textW = w - 34 - right;
			Ui.drawBold(g, font, Ui.clip(font, fr.name(), textW), x + 30, y + 6, dim ? Ui.DIM : Ui.TEXT);
			Ui.draw(g, font, Ui.clip(font, statusText(fr), textW), x + 30, y + 17, fr.online() ? Ui.ACCENT_SOFT : Ui.FAINT);
			if (fr.state().equals("incoming")) {
				if (visible) {
					button(g, Lang.tr("Ja"), x + w - 48, y + 7, 22, 16, mx, my, true, () -> Social.accept(fr.uuid()));
					button(g, Lang.tr("Nein"), x + w - 24, y + 7, 22, 16, mx, my, false, () -> Social.remove(fr.uuid()));
				}
			} else if (fr.state().equals("friend")) {
				if (unread > 0) {
					String n = unread > 9 ? "9+" : String.valueOf(unread);
					Ui.round(g, x + w - 22, y + 8, 18, 14, Ui.ACCENT);
					Ui.drawCentered(g, font, Ui.bold(n), x + w - 13, y + 11, Ui.TEXT);
				}
				if (visible) hits.add(new Hit(x, Math.max(y, top), w, Math.min(y + h, bottom) - Math.max(y, top), () -> openChat(fr.uuid())));
			} else if (visible) {
				String c = Lang.tr("Zurückziehen", "Cancel");
				hits.add(new Hit(x, y, w, h, () -> Social.remove(fr.uuid())));
				if (hover) Ui.draw(g, font, c, x + w - 6 - Ui.width(font, c), y + 11, Ui.DIM);
			}
			y += h + 2;
		}
		return y + 8;
	}

	/** Player head, or a purple circle with the first letter while the skin loads. */
	private void head(GuiGraphics g, Supplier<PlayerSkin> skin, String name, int x, int y, int size) {
		if (skin != null) {
			PlayerFaceRenderer.draw(g, skin.get(), x, y, size);
			return;
		}
		Ui.circle(g, x, y, size, Ui.ACCENT);
		String letter = name.isEmpty() ? "?" : name.substring(0, 1).toUpperCase();
		Ui.drawCentered(g, font, Ui.bold(letter), x + size / 2, y + (size - 8) / 2, Ui.TEXT);
	}

	private static String statusText(Friend fr) {
		return switch (fr.state()) {
			case "incoming" -> Lang.tr("Will befreundet sein", "Wants to be friends");
			case "outgoing" -> Lang.tr("Anfrage gesendet", "Request sent");
			default -> switch (fr.status()) {
				case "playing" -> fr.detail().isEmpty() ? Lang.tr("Spielt gerade", "Playing") : Lang.tr("Spielt ", "Playing ") + fr.detail();
				case "launcher" -> Lang.tr("Im Launcher", "In the launcher");
				case "web" -> Lang.tr("Auf der Website", "On the website");
				default -> "Offline";
			};
		};
	}

	private void openChat(String uuid) {
		Social.openChat = uuid;
		Social.loadChat(uuid);
		chatScroll = 0;
		confirmRemove = null;
		msgBox.setValue("");
		setFocused(msgBox);
	}

	private void addFriend() {
		String name = addBox.getValue().trim();
		if (name.isEmpty()) return;
		Social.addFriend(name);
		addBox.setValue("");
	}

	// ───────────────────────── Chat ─────────────────────────

	/** One laid-out row of the conversation: a day line or a message (maybe starting a group). */
	private record Row(Msg msg, String day, boolean groupStart, List<FormattedCharSequence> lines, int body, int height) {}

	private void chat(GuiGraphics g, int mx, int my) {
		Friend fr = null;
		for (Friend x : Social.friends) if (x.uuid().equals(Social.openChat) && x.state().equals("friend")) fr = x;
		if (fr == null) {
			Social.openChat = null;
			int cx = chatX + chatW / 2, cy = py + ph / 2;
			Ui.drawCentered(g, font, Ui.bold(Lang.tr("Deine Chats", "Your chats")), cx, cy - 12, Ui.TEXT);
			Ui.drawCentered(g, font, Ui.text(Lang.tr("Wähl links einen Freund aus, um zu schreiben.", "Pick a friend on the left to start writing.")), cx, cy + 2, Ui.DIM);
			return;
		}
		String uuid = fr.uuid(), name = fr.name();

		// Header bar
		g.fill(chatX, py + 43, chatX + chatW, py + 44, 0x14FFFFFF);
		head(g, Social.head(uuid), name, chatX + 14, py + 11, 22);
		Ui.drawBold(g, font, name, chatX + 44, py + 12, Ui.TEXT);
		Ui.draw(g, font, Ui.clip(font, statusText(fr), chatW - 240), chatX + 44, py + 24, fr.online() ? Ui.ACCENT_SOFT : Ui.FAINT);
		int bx = chatX + chatW - 30;
		String rm = uuid.equals(confirmRemove) ? Lang.tr("Wirklich entfernen?", "Really remove?") : Lang.tr("Entfernen", "Remove");
		int rw = Ui.width(font, rm) + 14;
		bx -= rw;
		button(g, rm, bx, py + 13, rw, 18, mx, my, false, () -> {
			if (uuid.equals(confirmRemove)) {
				Social.remove(uuid);
				Social.openChat = null;
				confirmRemove = null;
			} else {
				confirmRemove = uuid;
			}
		});
		if (ShareWorld.available(minecraft)) {
			String label = Lang.tr("In meine Welt einladen", "Invite to my world");
			int iw = Ui.width(font, label) + 16;
			bx -= iw + 6;
			button(g, label, bx, py + 13, iw, 18, mx, my, true, () -> Social.invite(minecraft, uuid));
		}

		// Lay out all messages, then draw them bottom-aligned (newest at the bottom).
		List<Msg> list = Social.chats.getOrDefault(uuid, List.of());
		int textW = chatW - 64;
		List<Row> rows = new ArrayList<>();
		LocalDate lastDay = null;
		Msg prev = null;
		for (Msg m : list) {
			LocalDate day = Instant.ofEpochMilli(m.created()).atZone(ZoneId.systemDefault()).toLocalDate();
			if (!day.equals(lastDay)) {
				rows.add(new Row(null, dayLabel(day), false, List.of(), 0, 26));
				lastDay = day;
				prev = null;
			}
			boolean invite = m.kind().equals("invite");
			boolean start = prev == null || !prev.from().equals(m.from()) || m.created() - prev.created() > GROUP_MS
				|| invite || prev.kind().equals("invite");
			List<FormattedCharSequence> lines = invite ? List.of() : font.split(Ui.text(m.text()), textW);
			int body = invite ? (m.from().equals(Social.myUuid) ? 32 : 46) : lines.size() * 11;
			int h = body + 2 + (start ? 13 + (prev == null ? 0 : 8) : 0);
			rows.add(new Row(m, null, start, lines, body, h));
			prev = m;
		}
		chatHeight = 8;
		for (Row r : rows) chatHeight += r.height();
		chatScroll = Math.max(0, Math.min(chatScroll, Math.max(0, chatHeight - chatH)));

		g.enableScissor(chatX, chatY, chatX + chatW, chatY + chatH);
		int y = chatY + chatH - chatHeight + (int) chatScroll + 4;
		for (Row r : rows) {
			if (y + r.height() >= chatY && y <= chatY + chatH) drawRow(g, r, fr, y, mx, my);
			y += r.height();
		}
		if (list.isEmpty()) {
			int cx = chatX + chatW / 2, cy = chatY + chatH / 2;
			head(g, Social.head(uuid), name, cx - 16, cy - 46, 32);
			Ui.drawCentered(g, font, Ui.bold(name), cx, cy - 6, Ui.TEXT);
			Ui.drawCentered(g, font, Ui.text(Lang.tr("Noch nichts geschrieben. Sag hi!", "No messages yet. Say hi!")), cx, cy + 8, Ui.DIM);
		}
		g.disableScissor();

		// Composer at the bottom
		int cy = py + ph - 34;
		Ui.round(g, chatX + 12, cy, chatW - 24, 24, Ui.CARD);
		// The hint is part of the text field, so the cursor sits right before it, not on top.
		msgBox.setHint(Ui.text(Lang.tr("Nachricht an ", "Message ") + name).copy().withColor(Ui.FAINT));
		button(g, Lang.tr("Senden", "Send"), chatX + chatW - 72, cy + 3, 56, 18, mx, my, !msgBox.getValue().isBlank(), this::send);
	}

	private void drawRow(GuiGraphics g, Row r, Friend fr, int y, int mx, int my) {
		if (r.msg() == null) {
			// Day separator: thin lines left and right of the date.
			int cx = chatX + chatW / 2, w = Ui.width(font, r.day());
			g.fill(chatX + 16, y + 12, cx - w / 2 - 8, y + 13, 0x18FFFFFF);
			g.fill(cx + w / 2 + 8, y + 12, chatX + chatW - 16, y + 13, 0x18FFFFFF);
			Ui.drawCentered(g, font, Ui.text(r.day()), cx, y + 8, Ui.FAINT);
			return;
		}
		Msg m = r.msg();
		boolean mine = m.from().equals(Social.myUuid);
		int x = chatX + 16, tx = chatX + 44;
		int ty = y + r.height() - 2 - r.body();
		if (r.groupStart()) {
			int hy = ty - 13;
			String who = mine ? Social.myName : fr.name();
			head(g, mine ? mySkin : Social.head(fr.uuid()), who, x, hy, 20);
			Ui.drawBold(g, font, who, tx, hy, mine ? Ui.ACCENT_SOFT : Ui.TEXT);
			Ui.draw(g, font, CLOCK.format(Instant.ofEpochMilli(m.created())), tx + Ui.width(font, who) + 6, hy, Ui.FAINT);
		}
		if (m.kind().equals("invite")) {
			int cw = Math.min(chatW - 70, 240), ch = r.body() - 2;
			Ui.round(g, tx, ty, cw, ch, Ui.CARD);
			String title = mine ? Lang.tr("Du hast " + fr.name() + " eingeladen", "You invited " + fr.name()) : Lang.tr("Lädt dich in eine Welt ein", "Invited you to a world");
			Ui.drawBold(g, font, Ui.clip(font, title, cw - 16), tx + 8, ty + 6, Ui.TEXT);
			Ui.draw(g, font, Ui.clip(font, m.address() == null ? "" : m.address(), cw - 16), tx + 8, ty + 18, Ui.DIM);
			if (!mine && m.address() != null) {
				String address = m.address(), host = fr.name();
				button(g, Lang.tr("Beitreten", "Join"), tx + 8, ty + 28, 60, 14, mx, my, true, () -> join(host, address));
			}
			return;
		}
		for (FormattedCharSequence l : r.lines()) {
			g.drawString(font, l, tx, ty, 0xFFDCD8E6, false);
			ty += 11;
		}
	}

	private static String dayLabel(LocalDate day) {
		LocalDate today = LocalDate.now();
		if (day.equals(today)) return Lang.tr("Heute", "Today");
		if (day.equals(today.minusDays(1))) return Lang.tr("Gestern", "Yesterday");
		return DAY.format(day);
	}

	private void send() {
		String text = msgBox.getValue().trim();
		if (text.isEmpty() || Social.openChat == null) return;
		Social.sendText(Social.openChat, text);
		msgBox.setValue("");
		chatScroll = 0;
	}

	/** Invite accepted: leave the current world (saved like "Save and quit") and connect. */
	private void join(String host, String address) {
		if (!ServerAddress.isValidAddress(address)) return;
		Social.openChat = null;
		if (minecraft.level != null) minecraft.disconnectWithProgressScreen();
		ConnectScreen.startConnecting(new TitleScreen(), minecraft, ServerAddress.parseString(address),
			new ServerData(Lang.tr("Welt von " + host, host + "'s world"), address, ServerData.Type.OTHER), false, null);
	}

	// ───────────────────────── Widgets + input ─────────────────────────

	private void button(GuiGraphics g, String label, int x, int y, int w, int h, int mx, int my, boolean primary, Runnable run) {
		boolean hover = Ui.inside(mx, my, x, y, w, h);
		Ui.round(g, x, y, w, h, primary ? (hover ? Ui.ACCENT_HOVER : Ui.ACCENT) : (hover ? Ui.CARD_HOVER : Ui.OFF));
		Ui.draw(g, font, label, x + (w - Ui.width(font, label)) / 2, y + (h - 8) / 2, Ui.TEXT);
		hits.add(new Hit(x, y, w, h, run));
	}

	@Override
	public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
		e = Ui.scaled(e, f);
		if (super.mouseClicked(e, doubleClick)) return true; // text fields
		if (e.button() != 0) return false;
		for (int i = hits.size() - 1; i >= 0; i--) {
			Hit h = hits.get(i);
			if (Ui.inside(e.x(), e.y(), h.x(), h.y(), h.w(), h.h())) {
				h.click().run();
				return true;
			}
		}
		// Clicking anywhere on the composer box focuses the text field.
		if (msgBox.visible && Ui.inside(e.x(), e.y(), chatX + 12, py + ph - 34, chatW - 90, 24)) {
			setFocused(msgBox);
			return true;
		}
		return false;
	}

	@Override
	public boolean mouseScrolled(double mouseX, double mouseY, double scrollX, double scrollY) {
		double mx = mouseX / f;
		if (mx < px + sideW) listScroll = Math.max(0, Math.min(Math.max(0, listHeight - (ph - 78)), listScroll - scrollY * 16));
		else chatScroll = Math.max(0, Math.min(Math.max(0, chatHeight - chatH), chatScroll + scrollY * 16));
		return true;
	}

	@Override
	public boolean keyPressed(KeyEvent e) {
		if (e.key() == GLFW.GLFW_KEY_ENTER || e.key() == GLFW.GLFW_KEY_KP_ENTER) {
			if (msgBox.isFocused()) send();
			else if (addBox.isFocused()) addFriend();
			return true;
		}
		return super.keyPressed(e);
	}

	@Override
	public void onClose() {
		Social.openChat = null;
		minecraft.setScreen(parent);
	}

	@Override
	public boolean isPauseScreen() {
		return false;
	}
}
