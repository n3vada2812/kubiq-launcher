package app.kubiq.client.social;

import app.kubiq.client.KubiqClient;
import app.kubiq.client.ui.Lang;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.nio.charset.StandardCharsets;
import java.security.Signature;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.UUID;
import java.util.function.Supplier;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.toasts.SystemToast;
import net.minecraft.network.chat.Component;
import net.minecraft.world.entity.player.PlayerSkin;
import net.minecraft.world.entity.player.ProfileKeyPair;
import net.minecraft.world.entity.player.ProfilePublicKey;

/**
 * Kubiq friends inside the game: the same server as the launcher and the website
 * (social/ in the repo, a Cloudflare Worker).
 *
 * Sign-in without any password or token file: Minecraft already fetches a key pair that Mojang
 * signed for this account (it's used for signed chat). We send the public key + Mojang's
 * signature, and sign a one-time challenge from the server with the private key. That proves
 * we own the account. The session token only lives in memory and is logged out when the game
 * closes. Offline / dev accounts have no such key, so friends just stay off there.
 *
 * Threads: network calls run on Java's HttpClient threads, every change to the state below
 * happens on the game thread (mc.execute), so the screen can read it without locks.
 */
public final class Social {
	private Social() {}

	public static final String API = "https://kubiq-social.fluke7uk3.workers.dev";

	public enum Phase { OFF, CONNECTING, READY, FAILED }

	public record Friend(String uuid, String name, String status, String detail, long lastSeen, String state) {
		public boolean online() {
			return state.equals("friend") && !status.equals("offline");
		}
	}

	public record Msg(long id, String from, String to, String kind, String text, String address, long created) {}

	// ── State (game thread only) ──
	public static Phase phase = Phase.OFF;
	public static String error = "";
	public static String myUuid = "";
	public static String myName = "";
	public static List<Friend> friends = new ArrayList<>();
	public static final Map<String, List<Msg>> chats = new HashMap<>();
	public static final Map<String, Integer> unread = new HashMap<>();
	/** Chat the friends screen shows right now (no toasts / unread for it). */
	public static String openChat;
	/** Friend we invite once e4mc has given the shared world its address. */
	private static String pendingInvite;

	private static String token;
	private static WebSocket socket;
	private static int backoff = 2;
	private static final HttpClient HTTP = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).build();
	private static final ScheduledExecutorService TIMER = Executors.newSingleThreadScheduledExecutor(r -> {
		Thread t = new Thread(r, "Kubiq friends");
		t.setDaemon(true);
		return t;
	});

	// ───────────────────────── Sign-in ─────────────────────────

	/** Called once when the game has started. Quietly does nothing without an online account. */
	public static void start(Minecraft mc) {
		if (phase == Phase.CONNECTING || phase == Phase.READY) return;
		phase = Phase.CONNECTING;
		error = "";
		mc.getProfileKeyPairManager().prepareKeyPair()
			.thenCompose(Social::signIn)
			.whenComplete((v, e) -> mc.execute(() -> {
				if (e != null) {
					phase = Phase.FAILED;
					Throwable c = e.getCause() != null ? e.getCause() : e;
					error = c.getMessage() == null ? c.toString() : c.getMessage();
					KubiqClient.LOG.info("Kubiq friends: not signed in ({})", error);
					return;
				}
				phase = Phase.READY;
				KubiqClient.LOG.info("Kubiq friends: signed in as {}", myName);
				refresh();
				connect();
			}));
	}

	private static CompletableFuture<Void> signIn(Optional<ProfileKeyPair> pair) {
		if (pair.isEmpty()) return CompletableFuture.failedFuture(new IllegalStateException(Lang.tr("Nur mit Microsoft-Konto.", "Microsoft account only.")));
		ProfileKeyPair keys = pair.get();
		ProfilePublicKey.Data data = keys.publicKey().data();
		Minecraft mc = Minecraft.getInstance();
		String uuid = mc.getUser().getProfileId().toString().replace("-", "");
		return post("/auth/challenge", new JsonObject()).thenCompose(ch -> {
			try {
				String nonce = ch.get("nonce").getAsString();
				Signature s = Signature.getInstance("SHA256withRSA");
				s.initSign(keys.privateKey());
				s.update(("kubiq-social:" + nonce).getBytes(StandardCharsets.UTF_8));
				JsonObject b = new JsonObject();
				b.addProperty("uuid", uuid);
				b.addProperty("publicKey", Base64.getEncoder().encodeToString(data.key().getEncoded()));
				b.addProperty("expiresAt", data.expiresAt().toString());
				b.addProperty("certSignature", Base64.getEncoder().encodeToString(data.keySignature()));
				b.addProperty("nonce", nonce);
				b.addProperty("signature", Base64.getEncoder().encodeToString(s.sign()));
				return post("/auth/cert", b);
			} catch (Exception e) {
				return CompletableFuture.failedFuture(e);
			}
		}).thenAccept(r -> {
			token = r.get("token").getAsString();
			JsonObject user = r.getAsJsonObject("user");
			String name = user.get("name").getAsString();
			mc.execute(() -> {
				myUuid = uuid;
				myName = name;
			});
		});
	}

	/** Game closes: end this session on the server (best effort, short wait). */
	public static void stop() {
		if (socket != null) socket.abort();
		if (token == null) return;
		try {
			HTTP.send(request("/auth/logout").POST(HttpRequest.BodyPublishers.noBody()).timeout(Duration.ofSeconds(2)).build(), HttpResponse.BodyHandlers.discarding());
		} catch (Exception ignored) {
			// the session simply expires on the server
		}
		token = null;
	}

	// ───────────────────────── HTTP ─────────────────────────

	private static HttpRequest.Builder request(String path) {
		HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(API + path)).timeout(Duration.ofSeconds(15)).header("Content-Type", "application/json");
		if (token != null) b.header("Authorization", "Bearer " + token);
		return b;
	}

	private static CompletableFuture<JsonObject> send(HttpRequest req) {
		return HTTP.sendAsync(req, HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8)).thenApply(r -> {
			JsonObject o;
			try {
				JsonElement e = JsonParser.parseString(r.body());
				o = e.isJsonObject() ? e.getAsJsonObject() : new JsonObject();
			} catch (Exception e) {
				o = new JsonObject();
			}
			if (r.statusCode() >= 400) {
				throw new IllegalStateException(o.has("message") ? o.get("message").getAsString() : "HTTP " + r.statusCode());
			}
			return o;
		});
	}

	private static CompletableFuture<JsonObject> post(String path, JsonObject body) {
		return send(request(path).POST(HttpRequest.BodyPublishers.ofString(body.toString())).build());
	}

	private static CompletableFuture<JsonObject> get(String path) {
		return send(request(path).GET().build());
	}

	/** Runs an action; its error shows as a toast. Then reloads the friends list. */
	private static void act(CompletableFuture<?> f) {
		f.whenComplete((v, e) -> Minecraft.getInstance().execute(() -> {
			if (e != null) toast(Lang.tr("Hat nicht geklappt", "That didn't work"), message(e));
			refresh();
		}));
	}

	private static String message(Throwable e) {
		Throwable c = e.getCause() != null ? e.getCause() : e;
		return c.getMessage() == null ? c.toString() : c.getMessage();
	}

	// ───────────────────────── Friends + chat ─────────────────────────

	public static void refresh() {
		if (token == null) return;
		get("/friends").thenAccept(r -> {
			List<Friend> list = new ArrayList<>();
			for (JsonElement e : r.getAsJsonArray("friends")) {
				JsonObject f = e.getAsJsonObject();
				list.add(new Friend(str(f, "uuid"), str(f, "name"), str(f, "status"), str(f, "detail"), f.get("lastSeen").getAsLong(), str(f, "state")));
			}
			Minecraft.getInstance().execute(() -> friends = list);
		});
	}

	public static void addFriend(String name) {
		JsonObject b = new JsonObject();
		b.addProperty("name", name);
		act(post("/friends/request", b));
	}

	public static void accept(String uuid) {
		act(post("/friends/accept", uuidBody(uuid)));
	}

	public static void remove(String uuid) {
		act(post("/friends/remove", uuidBody(uuid)));
	}

	/** Loads the newest messages of a chat (once; live messages are added by the socket). */
	public static void loadChat(String uuid) {
		unread.remove(uuid);
		if (chats.containsKey(uuid)) return;
		chats.put(uuid, new ArrayList<>());
		get("/messages/" + uuid).thenAccept(r -> {
			List<Msg> list = new ArrayList<>();
			for (JsonElement e : r.getAsJsonArray("messages")) list.add(msg(e.getAsJsonObject()));
			Minecraft.getInstance().execute(() -> {
				List<Msg> live = chats.get(uuid);
				for (Msg m : live) if (list.stream().noneMatch(x -> x.id() == m.id())) list.add(m);
				chats.put(uuid, list);
			});
		});
	}

	public static void sendText(String uuid, String text) {
		JsonObject b = new JsonObject();
		b.addProperty("text", text);
		sendMessage(uuid, b);
	}

	private static void sendMessage(String uuid, JsonObject body) {
		post("/messages/" + uuid, body).whenComplete((r, e) -> Minecraft.getInstance().execute(() -> {
			if (e != null) {
				toast(Lang.tr("Nicht gesendet", "Not sent"), message(e));
				return;
			}
			add(msg(r.getAsJsonObject("message")));
		}));
	}

	/**
	 * "Einladen": opens the singleplayer world to friends (e4mc, like the pause-menu chip) and
	 * sends the address as an invite as soon as e4mc has one. If it already has one: right away.
	 */
	public static void invite(Minecraft mc, String uuid) {
		String address = app.kubiq.client.ShareWorld.address(mc);
		if (address != null) {
			sendInvite(uuid, address);
			return;
		}
		pendingInvite = uuid;
		app.kubiq.client.ShareWorld.click(mc);
		toast(Lang.tr("Einladung kommt gleich", "Invite on its way"), Lang.tr("Deine Welt wird geöffnet …", "Opening your world …"));
	}

	/** From ShareWorld: e4mc gave the world its address. */
	public static void onAddress(String address) {
		if (pendingInvite == null) return;
		String to = pendingInvite;
		pendingInvite = null;
		sendInvite(to, address);
	}

	private static void sendInvite(String uuid, String address) {
		JsonObject b = new JsonObject();
		b.addProperty("kind", "invite");
		b.addProperty("text", Lang.tr("Komm in meine Welt!", "Join my world!"));
		JsonObject d = new JsonObject();
		d.addProperty("address", address);
		b.add("data", d);
		sendMessage(uuid, b);
	}

	public static String nameOf(String uuid) {
		for (Friend f : friends) if (f.uuid().equals(uuid)) return f.name();
		return "?";
	}

	public static int unreadTotal() {
		int n = 0;
		for (int v : unread.values()) n += v;
		for (Friend f : friends) if (f.state().equals("incoming")) n++;
		return n;
	}

	// ───────────────────────── Live socket ─────────────────────────

	private static void connect() {
		if (token == null) return;
		URI uri = URI.create(API.replace("https://", "wss://") + "/ws?token=" + URLEncoder.encode(token, StandardCharsets.UTF_8));
		HTTP.newWebSocketBuilder().buildAsync(uri, new WebSocket.Listener() {
			private final StringBuilder buf = new StringBuilder();

			@Override
			public void onOpen(WebSocket ws) {
				socket = ws;
				backoff = 2;
				ws.request(1);
			}

			@Override
			public CompletionStage<?> onText(WebSocket ws, CharSequence data, boolean last) {
				buf.append(data);
				if (last) {
					String text = buf.toString();
					buf.setLength(0);
					if (!text.equals("pong")) {
						try {
							JsonObject ev = JsonParser.parseString(text).getAsJsonObject();
							Minecraft.getInstance().execute(() -> handle(ev));
						} catch (Exception e) {
							KubiqClient.LOG.warn("Kubiq friends: bad event", e);
						}
					}
				}
				ws.request(1);
				return null;
			}

			@Override
			public CompletionStage<?> onClose(WebSocket ws, int code, String reason) {
				reconnect();
				return null;
			}

			@Override
			public void onError(WebSocket ws, Throwable error) {
				reconnect();
			}
		}).exceptionally(e -> {
			reconnect();
			return null;
		});
	}

	private static boolean pingerStarted;

	private static void reconnect() {
		socket = null;
		if (token == null) return;
		int wait = backoff;
		backoff = Math.min(backoff * 2, 60);
		TIMER.schedule(Social::connect, wait, TimeUnit.SECONDS);
		startPinger();
	}

	/** "ping" every 45 s keeps us counted as online (and keeps proxies from closing the socket). */
	private static void startPinger() {
		if (pingerStarted) return;
		pingerStarted = true;
		TIMER.scheduleAtFixedRate(() -> {
			WebSocket ws = socket;
			if (ws != null) ws.sendText("ping", true);
		}, 45, 45, TimeUnit.SECONDS);
	}

	private static void handle(JsonObject ev) {
		startPinger();
		switch (str(ev, "type")) {
			case "message" -> {
				Msg m = msg(ev.getAsJsonObject("message"));
				add(m);
				String other = m.from().equals(myUuid) ? m.to() : m.from();
				if (!m.from().equals(myUuid) && !other.equals(openChat)) {
					unread.merge(other, 1, Integer::sum);
					String from = str(ev, "fromName");
					if (m.kind().equals("invite")) toast(from, Lang.tr("lädt dich in eine Welt ein", "invited you to a world"));
					else toast(from, m.text().length() > 60 ? m.text().substring(0, 58) + " …" : m.text());
				}
			}
			case "friend_request" -> {
				JsonObject from = ev.getAsJsonObject("from");
				toast(Lang.tr("Freundschaftsanfrage", "Friend request"), str(from, "name") + Lang.tr(" will mit dir befreundet sein", " wants to be friends"));
				refresh();
			}
			case "presence" -> {
				String uuid = str(ev, "uuid");
				List<Friend> list = new ArrayList<>(friends);
				for (int i = 0; i < list.size(); i++) {
					Friend f = list.get(i);
					if (f.uuid().equals(uuid)) list.set(i, new Friend(f.uuid(), f.name(), str(ev, "status"), str(ev, "detail"), System.currentTimeMillis(), f.state()));
				}
				friends = list;
			}
			default -> refresh();
		}
	}

	private static void add(Msg m) {
		String other = m.from().equals(myUuid) ? m.to() : m.from();
		List<Msg> list = chats.get(other);
		if (list != null && list.stream().noneMatch(x -> x.id() == m.id())) list.add(m);
	}

	// ───────────────────────── Player heads ─────────────────────────

	/** Skin per friend (uuid without dashes). null value = still loading or failed. */
	private static final Map<String, Supplier<PlayerSkin>> HEADS = new HashMap<>();

	/**
	 * The friend's skin for drawing a head, or null while it loads. Fetched once per game from
	 * Mojang's session server (the same lookup the game does for players it meets), off the
	 * game thread, then Minecraft's own skin cache takes over.
	 */
	public static Supplier<PlayerSkin> head(String uuid) {
		if (HEADS.containsKey(uuid)) return HEADS.get(uuid);
		HEADS.put(uuid, null);
		Minecraft mc = Minecraft.getInstance();
		UUID id;
		try {
			id = UUID.fromString(uuid.replaceFirst("(\\w{8})(\\w{4})(\\w{4})(\\w{4})(\\w{12})", "$1-$2-$3-$4-$5"));
		} catch (IllegalArgumentException e) {
			return null;
		}
		CompletableFuture.supplyAsync(() -> mc.services().sessionService().fetchProfile(id, false), TIMER)
			.thenAccept(r -> {
				if (r != null) mc.execute(() -> HEADS.put(uuid, mc.getSkinManager().createLookup(r.profile(), false)));
			});
		return null;
	}

	// ───────────────────────── Small helpers ─────────────────────────

	private static void toast(String title, String text) {
		Minecraft mc = Minecraft.getInstance();
		SystemToast.addOrUpdate(mc.getToastManager(), TOAST, Component.literal(title), Component.literal(text));
	}

	private static final SystemToast.SystemToastId TOAST = new SystemToast.SystemToastId(6000L);

	private static Msg msg(JsonObject o) {
		String address = null;
		if (o.has("data") && o.get("data").isJsonObject()) address = str(o.getAsJsonObject("data"), "address");
		return new Msg(o.get("id").getAsLong(), str(o, "from"), str(o, "to"), str(o, "kind"), str(o, "text"), address, o.get("created").getAsLong());
	}

	private static String str(JsonObject o, String key) {
		JsonElement e = o.get(key);
		return e == null || e.isJsonNull() ? "" : e.getAsString();
	}

	private static JsonObject uuidBody(String uuid) {
		JsonObject b = new JsonObject();
		b.addProperty("uuid", uuid);
		return b;
	}

}
