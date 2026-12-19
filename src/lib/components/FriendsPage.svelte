<script lang="ts">
  // Friends + chat. Left: requests, friends (online first), add by Minecraft name.
  // Right: the open chat. Everything live through social.svelte.ts.
  // Status is written as words ("Im Launcher", "Spielt …"), never as colored dots.
  import { t } from "$lib/i18n.svelte";
  import Icon from "./Icon.svelte";
  import SkinHead from "./SkinHead.svelte";
  import {
    social, startSocial, openChat, sendMessage, loadOlder, addFriend, acceptFriend, removeFriend,
    blockPlayer, unblockPlayer, reportPlayer, deleteSocialAccount, setChatOpener, linkCode, type Friend, type Message,
  } from "$lib/social.svelte";
  import { toast } from "$lib/toast.svelte";
  import { tick } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";

  let addName = $state("");
  let adding = $state(false);
  let draft = $state("");
  let sending = $state(false);
  let selected = $state<string | null>(social.openChat);
  let menuOpen = $state(false);
  let reporting = $state<{ uuid: string; messageId?: number } | null>(null);
  let reportText = $state("");
  let confirmDelete = $state(false);
  // One-time code for the website (10 min). The browser gets it in the "#" part of the link,
  // which never goes to a server; the code can also be typed on another device.
  let webCode = $state<string | null>(null);
  async function signInOnWeb() {
    try {
      webCode = (await linkCode()).code;
    } catch (e) {
      toast(String((e as Error).message ?? e), "bad");
    }
  }
  const webUrl = "https://kubiq-launcher.pages.dev/friends";
  let list = $state<HTMLDivElement | null>(null);
  let input = $state<HTMLTextAreaElement | null>(null);

  $effect(() => {
    void startSocial();
  });

  // Toast buttons ("Öffnen") jump to a chat. Empty uuid = just show the page (requests).
  setChatOpener((uuid) => uuid && select(uuid));
  $effect(() => () => {
    social.openChat = null; // page closed: count unread again
  });

  const incoming = $derived(social.friends.filter((f) => f.state === "incoming"));
  const outgoing = $derived(social.friends.filter((f) => f.state === "outgoing"));
  const online = $derived(social.friends.filter((f) => f.state === "friend" && f.status !== "offline"));
  const offline = $derived(social.friends.filter((f) => f.state === "friend" && f.status === "offline"));
  const current = $derived(social.friends.find((f) => f.uuid === selected && f.state === "friend") ?? null);
  const messages = $derived(selected ? (social.chats[selected] ?? []) : []);

  function statusText(f: Friend) {
    if (f.status === "playing") return f.detail ? t("Spielt {what}", { what: f.detail }) : t("Spielt gerade");
    if (f.status === "launcher") return t("Im Launcher");
    if (f.status === "web") return t("Auf der Website");
    if (!f.lastSeen) return t("Offline");
    return t("Zuletzt da {when}", { when: ago(f.lastSeen) });
  }

  function ago(ms: number) {
    const min = Math.round((Date.now() - ms) / 60_000);
    if (min < 60) return t("vor {n} Min.", { n: Math.max(1, min) });
    const h = Math.round(min / 60);
    if (h < 24) return t("vor {n} Std.", { n: h });
    return t("vor {d} Tagen", { d: Math.round(h / 24) });
  }

  async function select(uuid: string) {
    selected = uuid;
    menuOpen = false;
    try {
      await openChat(uuid);
      await scrollDown();
      input?.focus();
    } catch (e) {
      toast(String(e instanceof Error ? e.message : e), "bad");
    }
  }

  async function scrollDown() {
    await tick();
    if (list) list.scrollTop = list.scrollHeight;
  }

  // New message in the open chat: stay at the bottom.
  $effect(() => {
    void messages.length;
    void scrollDown();
  });

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const name = addName.trim();
    if (!name || adding) return;
    adding = true;
    try {
      const r = await addFriend(name);
      toast(r.state === "friend" ? t("Ihr seid jetzt befreundet.") : t("Anfrage an {name} geschickt.", { name: r.name ?? name }));
      addName = "";
    } catch (e) {
      toast(String(e instanceof Error ? e.message : e), "bad");
    } finally {
      adding = false;
    }
  }

  async function send() {
    const text = draft.trim();
    if (!text || !selected || sending) return;
    sending = true;
    try {
      await sendMessage(selected, text);
      draft = "";
    } catch (e) {
      toast(String(e instanceof Error ? e.message : e), "bad");
    } finally {
      sending = false;
      input?.focus();
    }
  }

  function onKey(e: KeyboardEvent) {
    // Enter sends, Shift+Enter makes a new line (like Discord).
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void send();
    }
  }

  async function run(fn: () => Promise<unknown>, ok?: string) {
    menuOpen = false;
    try {
      await fn();
      if (ok) toast(ok);
    } catch (e) {
      toast(String(e instanceof Error ? e.message : e), "bad");
    }
  }

  async function submitReport(e: SubmitEvent) {
    e.preventDefault();
    if (!reporting || !reportText.trim()) return;
    const r = reporting;
    await run(() => reportPlayer(r.uuid, reportText.trim(), r.messageId), t("Danke, wir schauen uns das an."));
    reporting = null;
    reportText = "";
  }

  function time(ms: number) {
    const d = new Date(ms);
    const today = new Date().toDateString() === d.toDateString();
    return today ? d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : d.toLocaleDateString([], { day: "2-digit", month: "2-digit" }) + " " + d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }

  function mine(m: Message) {
    return m.from === social.me?.uuid;
  }
</script>

<header>
  <div>
    <h1>{t("Freunde")}</h1>
    <p class="sub">{t("Schreib deinen Freunden und sieh, wer gerade spielt. Freunde findest du über ihren Minecraft-Namen.")}</p>
  </div>
  <div class="tools">
  <button class="btn" onclick={signInOnWeb} title={t("Freunde und Chat auch im Browser, z. B. am Handy")}><Icon name="link" /> {t("Im Browser nutzen")}</button>
  <form class="add" onsubmit={add}>
    <input placeholder={t("Minecraft-Name")} bind:value={addName} maxlength="16" aria-label={t("Minecraft-Name")} />
    <button class="btn primary" disabled={adding || !addName.trim()}><Icon name="plus" /> {t("Hinzufügen")}</button>
  </form>
  </div>
</header>

{#if social.phase === "connecting" || social.phase === "idle"}
  <p class="state shimmer-text">{t("Verbinde mit Kubiq …")}</p>
{:else if social.phase === "error"}
  <div class="state">
    <p>{t("Freunde gerade nicht erreichbar: {e}", { e: social.error })}</p>
    <button class="btn" onclick={() => startSocial()}><Icon name="refresh" /> {t("Nochmal versuchen")}</button>
  </div>
{:else}
  <div class="layout">
    <aside class="people">
      {#if incoming.length}
        <h3>{t("Anfragen")}</h3>
        {#each incoming as f (f.uuid)}
          <div class="person req">
            <SkinHead uuid={f.uuid} name={f.name} size={30} />
            <span class="who"><b>{f.name}</b><small>{t("will mit dir befreundet sein")}</small></span>
            <button class="icon-btn" title={t("Annehmen")} aria-label={t("Annehmen")} onclick={() => run(() => acceptFriend(f.uuid))}><Icon name="check" /></button>
            <button class="icon-btn" title={t("Ablehnen")} aria-label={t("Ablehnen")} onclick={() => run(() => removeFriend(f.uuid))}><Icon name="close" /></button>
          </div>
        {/each}
      {/if}

      {#if online.length}
        <h3>{t("Online · {n}", { n: online.length })}</h3>
        {#each online as f (f.uuid)}
          <button class="person" class:on={selected === f.uuid} onclick={() => select(f.uuid)}>
            <SkinHead uuid={f.uuid} name={f.name} size={30} />
            <span class="who"><b>{f.name}</b><small class="live">{statusText(f)}</small></span>
            {#if social.unread[f.uuid]}<span class="count">{social.unread[f.uuid]}</span>{/if}
          </button>
        {/each}
      {/if}

      {#if offline.length}
        <h3>{t("Offline · {n}", { n: offline.length })}</h3>
        {#each offline as f (f.uuid)}
          <button class="person dim" class:on={selected === f.uuid} onclick={() => select(f.uuid)}>
            <SkinHead uuid={f.uuid} name={f.name} size={30} />
            <span class="who"><b>{f.name}</b><small>{statusText(f)}</small></span>
            {#if social.unread[f.uuid]}<span class="count">{social.unread[f.uuid]}</span>{/if}
          </button>
        {/each}
      {/if}

      {#if outgoing.length}
        <h3>{t("Gesendet")}</h3>
        {#each outgoing as f (f.uuid)}
          <div class="person dim">
            <SkinHead uuid={f.uuid} name={f.name} size={30} />
            <span class="who"><b>{f.name}</b><small>{t("wartet auf Antwort")}</small></span>
            <button class="icon-btn" title={t("Zurückziehen")} aria-label={t("Zurückziehen")} onclick={() => run(() => removeFriend(f.uuid))}><Icon name="close" /></button>
          </div>
        {/each}
      {/if}

      {#if !social.friends.length}
        <p class="empty">{t("Noch keine Freunde hier. Gib oben den Minecraft-Namen ein. Dein Freund braucht dafür auch Kubiq.")}</p>
      {/if}

      {#if social.blocked.length}
        <h3>{t("Blockiert")}</h3>
        {#each social.blocked as b (b.uuid)}
          <div class="person dim">
            <SkinHead uuid={b.uuid} name={b.name} size={30} />
            <span class="who"><b>{b.name}</b></span>
            <button class="btn small" onclick={() => run(() => unblockPlayer(b.uuid), t("{name} ist nicht mehr blockiert.", { name: b.name }))}>{t("Freigeben")}</button>
          </div>
        {/each}
      {/if}

      <div class="foot">
        {#if confirmDelete}
          <p>{t("Löscht dein Freunde-Konto mit allen Freunden und Nachrichten. Dein Minecraft-Konto bleibt.")}</p>
          <div class="row">
            <button class="btn danger-ghost small" onclick={() => run(deleteSocialAccount, t("Freunde-Konto gelöscht."))}>{t("Ja, löschen")}</button>
            <button class="btn small" onclick={() => (confirmDelete = false)}>{t("Abbrechen")}</button>
          </div>
        {:else}
          <button class="link" onclick={() => (confirmDelete = true)}>{t("Freunde-Konto löschen")}</button>
        {/if}
      </div>
    </aside>

    <section class="chat">
      {#if current}
        <div class="chead">
          <SkinHead uuid={current.uuid} name={current.name} size={34} />
          <span class="who"><b>{current.name}</b><small class:live={current.status !== "offline"}>{statusText(current)}</small></span>
          <div class="menuwrap">
            <button class="icon-btn" aria-label={t("Mehr Aktionen")} title={t("Mehr Aktionen")} onclick={() => (menuOpen = !menuOpen)}><Icon name="more" /></button>
            {#if menuOpen}
              <div class="menu" role="menu">
                <button role="menuitem" onclick={() => { menuOpen = false; reporting = { uuid: current.uuid }; }}>{t("Melden")}</button>
                <button role="menuitem" onclick={() => run(() => removeFriend(current.uuid), t("{name} ist nicht mehr dein Freund.", { name: current.name }))}>{t("Als Freund entfernen")}</button>
                <button role="menuitem" class="danger" onclick={() => run(() => blockPlayer(current.uuid), t("{name} ist blockiert.", { name: current.name }))}>{t("Blockieren")}</button>
              </div>
            {/if}
          </div>
        </div>

        <div class="msgs" bind:this={list}>
          {#if messages.length >= 50}
            <button class="older link" onclick={() => selected && loadOlder(selected)}>{t("Ältere Nachrichten laden")}</button>
          {/if}
          {#if !messages.length}
            <p class="empty center">{t("Noch keine Nachrichten. Sag einfach hi.")}</p>
          {/if}
          {#each messages as m (m.id)}
            <div class="msg" class:mine={mine(m)}>
              {#if m.kind === "invite"}
                <div class="bubble invite">
                  <b>{mine(m) ? t("Du hast in deine Welt eingeladen") : t("Einladung in die Welt von {name}", { name: current.name })}</b>
                  <code>{m.data?.address}</code>
                </div>
              {:else}
                <div class="bubble">{m.text}</div>
              {/if}
              <span class="meta">
                {time(m.created)}
                {#if !mine(m)}<button class="link tiny" onclick={() => (reporting = { uuid: m.from, messageId: m.id })}>{t("Melden")}</button>{/if}
              </span>
            </div>
          {/each}
        </div>

        <div class="composer">
          <textarea bind:this={input} rows="1" placeholder={t("Nachricht an {name}", { name: current.name })} bind:value={draft} onkeydown={onKey} maxlength="1000"></textarea>
          <button class="btn primary" disabled={!draft.trim() || sending} onclick={send}>{t("Senden")}</button>
        </div>
      {:else}
        <div class="pick">
          <Icon name="user" size={28} />
          <p>{t("Wähl links einen Freund aus, um zu schreiben.")}</p>
        </div>
      {/if}
    </section>
  </div>
{/if}

{#if webCode}
  <div class="backdrop" role="presentation" onclick={() => (webCode = null)}>
    <div class="dialog" onclick={(e) => e.stopPropagation()} role="dialog" aria-modal="true" aria-label={t("Im Browser nutzen")} tabindex="-1" onkeydown={(e) => e.key === "Escape" && (webCode = null)}>
      <h2>{t("Im Browser nutzen")}</h2>
      <p class="sub">{t("Öffne die Freunde-Seite im Browser, du bist dann direkt angemeldet. Auf einem anderen Gerät gehst du auf kubiq-launcher.pages.dev/friends und tippst den Code ein.")}</p>
      <div class="code">{webCode.slice(0, 4)} {webCode.slice(4)}</div>
      <p class="sub small">{t("Gilt 10 Minuten und nur einmal. Zeig ihn niemandem.")}</p>
      <div class="row end">
        <button class="btn" onclick={() => (webCode = null)}>{t("Schließen")}</button>
        <button class="btn primary" onclick={() => { openUrl(webUrl + "#code=" + webCode); webCode = null; }}><Icon name="link" /> {t("Im Browser öffnen")}</button>
      </div>
    </div>
  </div>
{/if}

{#if reporting}
  <div class="backdrop" role="presentation" onclick={() => (reporting = null)}>
    <div class="dialog" onclick={(e) => e.stopPropagation()} role="dialog" aria-modal="true" aria-label={t("Spieler melden")} tabindex="-1" onkeydown={(e) => e.key === "Escape" && (reporting = null)}><form onsubmit={submitReport}>
      <h2>{t("Spieler melden")}</h2>
      <p class="sub">{t("Was ist passiert? Die Meldung geht an das Kubiq-Team, der Spieler erfährt nicht, wer gemeldet hat.")}</p>
      <textarea rows="4" bind:value={reportText} maxlength="500" placeholder={t("z. B. Beleidigungen, Spam, Betrug …")}></textarea>
      <div class="row end">
        <button type="button" class="btn" onclick={() => (reporting = null)}>{t("Abbrechen")}</button>
        <button class="btn primary" disabled={!reportText.trim()}>{t("Melden")}</button>
      </div>
    </form></div>
  </div>
{/if}

<style>
  header { display: flex; justify-content: space-between; align-items: flex-end; gap: var(--s4); flex-wrap: wrap; margin-bottom: var(--s5); }
  h1 { margin: 0; font-size: 30px; line-height: 1.15; font-weight: 800; letter-spacing: -0.03em; }
  .sub { margin: var(--s1) 0 0; color: var(--text-dim); max-width: 560px; }
  .tools { display: flex; gap: var(--s2); flex-wrap: wrap; }
  .add { display: flex; gap: var(--s2); }
  .code { font-size: 32px; font-weight: 800; letter-spacing: 0.12em; text-align: center; padding: var(--s4); border-radius: var(--radius); background: var(--bg-field); font-variant-numeric: tabular-nums; user-select: all; }
  .small { font-size: 12px; }
  .add input { width: 200px; }
  .state { color: var(--text-dim); display: flex; flex-direction: column; align-items: flex-start; gap: var(--s3); }

  .layout { display: grid; grid-template-columns: 280px 1fr; gap: var(--s4); height: calc(100dvh - 210px); min-height: 380px; }
  .people { display: flex; flex-direction: column; gap: 2px; overflow-y: auto; padding-right: var(--s1); }
  h3 { margin: var(--s4) 0 var(--s1); font-size: 12px; font-weight: 600; color: var(--text-faint); }
  h3:first-child { margin-top: 0; }
  .person { display: flex; align-items: center; gap: var(--s2); padding: 6px 8px; border-radius: 10px; text-align: left; width: 100%; }
  button.person:hover { background: var(--bg-hover); }
  .person.on { background: var(--bg-active); }
  .person.dim :global(canvas), .person.dim .who b { opacity: 0.7; }
  .who { flex: 1; min-width: 0; display: flex; flex-direction: column; line-height: 1.25; }
  .who b { font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .who small { font-size: 12px; color: var(--text-faint); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .who small.live { color: var(--accent-soft); }
  .count { min-width: 20px; height: 20px; padding: 0 6px; border-radius: 10px; background: var(--accent); color: #fff; font-size: 11px; font-weight: 700; display: grid; place-items: center; }
  .empty { color: var(--text-faint); font-size: 13px; margin: var(--s2) 0; }
  .empty.center { text-align: center; margin: auto; }
  .foot { margin-top: auto; padding-top: var(--s4); font-size: 12px; color: var(--text-faint); }
  .foot p { margin: 0 0 var(--s2); }
  .row { display: flex; gap: var(--s2); }
  .row.end { justify-content: flex-end; }
  .link { padding: 0; color: var(--text-faint); font-size: 12px; }
  .link:hover { color: var(--text); text-decoration: underline; }
  .link.tiny { font-size: 11px; margin-left: 6px; }
  .btn.small { padding: 4px 10px; font-size: 12px; }

  .chat { display: flex; flex-direction: column; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; min-height: 0; }
  .chead { display: flex; align-items: center; gap: var(--s3); padding: var(--s3) var(--s4); border-bottom: 1px solid var(--border); }
  .menuwrap { position: relative; }
  .menu { position: absolute; right: 0; top: calc(100% + 4px); z-index: 5; min-width: 190px; padding: 4px; border-radius: 12px; background: var(--bg-opaque); border: 1px solid var(--border-strong); box-shadow: var(--depth-pop); display: flex; flex-direction: column; transform-origin: top right; animation: pop 150ms var(--ease-out, ease-out); }
  /* Menu radius 12, padding 4 → items 8 (concentric). */
  .menu button { text-align: left; padding: 7px 10px; border-radius: 8px; font-size: 13px; }
  .menu button:hover { background: var(--bg-hover); }
  .menu .danger { color: var(--danger); }
  @keyframes pop { from { opacity: 0; transform: scale(0.95); } }

  .msgs { flex: 1; overflow-y: auto; padding: var(--s4); display: flex; flex-direction: column; gap: var(--s2); }
  .older { align-self: center; margin-bottom: var(--s2); }
  .msg { display: flex; flex-direction: column; align-items: flex-start; max-width: 75%; }
  .msg.mine { align-self: flex-end; align-items: flex-end; }
  .bubble { padding: 8px 12px; border-radius: 14px; background: var(--bg-hover); white-space: pre-wrap; word-break: break-word; font-size: 14px; }
  .mine .bubble { background: var(--accent); color: #fff; }
  .bubble.invite { display: flex; flex-direction: column; gap: 4px; }
  .bubble code { font-size: 12px; opacity: 0.85; }
  .meta { font-size: 11px; color: var(--text-faint); margin-top: 2px; }
  .composer { display: flex; gap: var(--s2); padding: var(--s3); border-top: 1px solid var(--border); align-items: flex-end; }
  .composer textarea { flex: 1; resize: none; min-height: 38px; max-height: 140px; field-sizing: content; }
  .pick { margin: auto; display: flex; flex-direction: column; align-items: center; gap: var(--s2); color: var(--text-faint); padding: var(--s4); text-align: center; }

  .backdrop { position: fixed; inset: 0; background: oklch(0 0 0 / 0.5); display: grid; place-items: center; z-index: 50; }
  .dialog { width: min(440px, 92vw); background: var(--bg-opaque); border: 1px solid var(--border-strong); border-radius: var(--radius-lg); box-shadow: var(--depth-pop); padding: var(--s5); display: flex; flex-direction: column; gap: var(--s3); animation: pop 180ms var(--ease-out, ease-out); }
  .dialog form { display: flex; flex-direction: column; gap: var(--s3); }
  .dialog h2 { margin: 0; font-size: 18px; }
  .dialog textarea { resize: vertical; }
</style>
