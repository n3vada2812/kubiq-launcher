<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // "Kubiq Client" start page: like Lunar/OneClient there is no instance to manage, just
  // the client and a Play button. Behind it sits one hidden instance (id "kubiq-client",
  // instance.json managed: true) that Kubiq sets up on the first click and keeps current.
  import {
    applyTuning,
    clientInstance,
    detectHardware,
    showClient,
    createClientInstance,
    installKubiqClient,
    listInstalledMods,
    stopInstance,
    listWorlds,
    listScreenshots,
    getScreenshot,
    listServers,
    pingServer,
    type PingResult,
    setJoinTarget,
    type Server,
    type Hardware,
    type World,
    type Instance,
    type Quality,
    type Recommendation,
  } from "$lib/api";
  import { FPS_GAME_VERSION, fabricLoader, installPack, installPerformanceExtras, switchRenderer, type Renderer } from "$lib/fpsPack";
  import type { InstanceRun } from "$lib/game.svelte";
  import { toast } from "$lib/toast.svelte";
  import { blur } from "svelte/transition";
  import ClientLogo from "./ClientLogo.svelte";
  import ClientExtras from "./ClientExtras.svelte";
  import HeroScene from "./HeroScene.svelte";
  import Icon from "./Icon.svelte";
  import SkinHead from "./SkinHead.svelte";
  import { social } from "$lib/social.svelte";

  let {
    runs,
    onPlay,
    onAdvanced,
    onChanged,
  }: {
    runs: Record<string, InstanceRun>;
    /** Starts the instance the normal way (mod check, start screen, crash dialog). */
    onPlay: (i: Instance) => void;
    /** Opens the hidden instance's detail page (mods, worlds, configs ...). */
    onAdvanced: (i: Instance) => void;
    onChanged: () => void;
  } = $props();

  let inst = $state<Instance | null>(null);
  /** Background picture (data URL of the newest screenshot), null = drawn landscape. */
  let bg = $state<string | null>(null);
  // Friends whose status says they're in the Kubiq Client.
  const friendsHere = $derived(social.friends.filter((f) => f.state === "friend" && f.status === "playing" && f.detail.startsWith("Kubiq Client")));
  let renderer = $state<Renderer>("sodium"); // choice before setup; detected from the mods after
  // instance.json keeps lastPlayed in seconds; ago() wants milliseconds.
  const facts = $derived(
    [`Minecraft ${FPS_GAME_VERSION}`, renderer === "vulkan" ? "VulkanMod" : "Sodium", t("11 FPS-Mods schon drin"), inst?.lastPlayed ? t("zuletzt {when}", { when: ago(inst.lastPlayed * 1000) }) : ""]
      .filter(Boolean)
      .join(" · "),
  );
  let loaded = $state(false);
  let worlds = $state<World[]>([]);
  let servers = $state<Server[]>([]);
  // Ping per server address: undefined = still asking, null = offline / not reachable.
  let pings = $state<Record<string, PingResult | null>>({});
  /** Which card was clicked (shows "Startet …" on it). */
  let joining = $state<string | null>(null);

  // Small version box next to Play (like Lunar's version picker). Minecraft versions the
  // client is built for (one so far) plus the graphics engine, which really can be switched.
  const GAME_VERSIONS = [FPS_GAME_VERSION];
  let pickerOpen = $state(false);
  const RENDERERS: { id: Renderer; title: string; text: string }[] = [
    { id: "sodium", title: "Sodium", text: "OpenGL, läuft überall" },
    { id: "vulkan", title: "VulkanMod", text: "Vulkan, oft schneller auf AMD" },
  ];
  async function pickRenderer(to: Renderer) {
    pickerOpen = false;
    if (to === renderer) return;
    // Before setup there is nothing to swap yet: just remember the choice for the first Play.
    if (!inst) {
      renderer = to;
      return;
    }
    busy = true;
    try {
      const failed = await switchRenderer(inst.id, to, (text, done, total) => (progress = { text, done, total }));
      renderer = to;
      if (failed.length) toast(t("Nicht installiert: {list}.", { list: failed.join(", ") }), "bad");
      else toast(t("Grafik gewechselt: jetzt {v}. Deine Welten sind unverändert.", { v: to === "vulkan" ? "VulkanMod" : "Sodium" }));
      onChanged();
    } catch (e) {
      toast(t("Wechsel fehlgeschlagen: {e}", { e }), "bad");
    } finally {
      busy = false;
      progress = null;
    }
  }

  /** "vor 3 Std." style, German. */
  function ago(ms: number) {
    if (!ms) return "";
    const min = Math.round((Date.now() - ms) / 60000);
    if (min < 1) return t("gerade eben");
    if (min < 60) return t("vor {min} Min.", { min });
    const h = Math.round(min / 60);
    if (h < 24) return t("vor {h} Std.", { h });
    const d = Math.round(h / 24);
    return d === 1 ? t("gestern") : t("vor {d} Tagen", { d });
  }
  const MODES: Record<string, string> = { survival: "Überleben", creative: "Kreativ", adventure: "Abenteuer", spectator: "Zuschauer" };
  let busy = $state(false);
  let progress = $state<{ text: string; done: number; total: number } | null>(null);

  // Setup wizard (first start only): 1 = OpenGL or Vulkan, 2 = quality. Both start with
  // Kubiq's recommendation for this PC; "Überspringen" installs with those right away.
  let step = $state<1 | 2>(1);
  let quality = $state<Quality>("balanced");
  let hw = $state<Hardware | null>(null);
  let rec = $state<Recommendation | null>(null);
  /** What Auto-Tune set on first setup (shown until the page is left). */
  let tuned = $state<string[] | null>(null);
  detectHardware()
    .then((r) => {
      hw = r.hardware;
      rec = r.recommendation;
      if (!inst) {
        renderer = r.recommendation.renderer;
        quality = r.recommendation.quality;
      }
    })
    .catch(() => {});
  const gpu = $derived(hw?.gpus[0]);
  const hwLine = $derived(
    hw
      ? [hw.cpu, gpu ? `${gpu.name}${gpu.vramMb >= 1024 ? ` (${Math.round(gpu.vramMb / 1024)} GB)` : ""}` : "", `${Math.round(hw.ramMb / 1024)} GB RAM`]
          .filter(Boolean)
          .join(" · ")
      : "",
  );

  const QUALITIES: { id: Quality; title: string; text: string }[] = [
    { id: "quality", title: "Beste Qualität", text: "Weite Sicht, schöne Wolken und Blätter. Für starke PCs." },
    { id: "balanced", title: "Ausgewogen", text: "Sieht gut aus und läuft flüssig, das Beste aus beidem." },
    { id: "performance", title: "Maximale Leistung", text: "So viele FPS wie möglich: Sichtweite 2, alles Teure aus, plus schnelleres Redstone (Alternate Current)." },
  ];

  const run = $derived(inst ? runs[inst.id] : undefined);
  const running = $derived(run?.state === "running" || run?.state === "preparing");
  const playLabel = $derived(
    running ? (run?.state === "preparing" ? t("Startet …") : t("Beenden")) : busy ? t("Moment …") : inst ? t("Los geht's") : t("Einrichten & los"),
  );

  async function load() {
    inst = await clientInstance().catch(() => null);
    if (inst) {
      const mods = await listInstalledMods(inst.id).catch(() => []);
      renderer = mods.some((m) => m.fileName.toLowerCase().startsWith("vulkanmod")) ? "vulkan" : "sodium";
      // Most recently played worlds for the "Weiterspielen" row (not the benchmark copy).
      worlds = (await listWorlds(inst.id).catch(() => [] as World[]))
        .filter((w) => w.folder !== "KubiqBench")
        .sort((a, b) => b.lastPlayed - a.lastPlayed)
        .slice(0, 8);
      // Newest screenshot of the client as the page background (Lunar style); none = block landscape.
      listScreenshots(inst.id)
        .then((shots) => {
          const newest = [...shots].sort((a, b) => b.taken - a.taken)[0];
          if (newest && inst) return getScreenshot(inst.id, newest.file).then((url) => (bg = url));
        })
        .catch(() => {});
      servers = (await listServers(inst.id).catch(() => [] as Server[])).slice(0, 8);
      // All at once in the background; each card fills in when its answer comes.
      for (const s of servers) pingServer(s.ip).then((r) => (pings[s.ip] = r)).catch(() => (pings[s.ip] = null));
    }
    loaded = true;
  }
  load();

  /** Has the pack really been installed? (Setup can be cut off by closing Kubiq halfway.) */
  async function packComplete(id: string) {
    const mods = await listInstalledMods(id).catch(() => []);
    return mods.some((m) => /^(sodium|vulkanmod)/i.test(m.fileName));
  }

  /**
   * Play, optionally straight into a world or server ("Direkt beitreten"). The target is
   * written as a small file the Kubiq Client mod reads on the main menu; a plain Play
   * clears any old request.
   */
  async function play(join?: { kind: "world" | "server"; target: string }) {
    if (inst) await setJoinTarget(inst.id, join?.kind ?? "none", join?.target ?? "").catch(() => {});
    // Schnellstart: the client is already loaded in the background, just show it.
    if (inst && (await showClient().catch(() => false))) {
      onChanged();
      return;
    }
    busy = true;
    try {
      let i = inst ?? (await createClientInstance(await fabricLoader()));
      if (!(await packComplete(i.id))) {
        const { failed } = await installPack(i.id, renderer, {
          withClient: true,
          onProgress: (text, done, total) => (progress = { text, done, total }),
        });
        // "Maximale Leistung" also gets the extra speed mods.
        if (quality === "performance") {
          failed.push(...(await installPerformanceExtras(i.id, (text, done, total) => (progress = { text, done, total }))));
        }
        if (failed.length) toast(t("Nicht installiert: {list}. Beim nächsten Start versucht Kubiq es erneut.", { list: failed.join(", ") }), "bad");
        // Auto-Tune: settings + memory for this PC (only on first setup, later via Werkzeuge).
        progress = { text: t("Stelle Grafik und RAM auf deinen PC ein …"), done: 1, total: 1 };
        tuned = await applyTuning(i.id, quality).catch(() => null);
      } else {
        // Every start: put the Kubiq Client that ships with this launcher version in place.
        progress = { text: t("Kubiq Client wird aktualisiert …"), done: 0, total: 0 };
        await installKubiqClient(i.id).catch(() => {});
      }
      progress = null;
      inst = i;
      onChanged();
      onPlay(i);
    } catch (e) {
      toast(t("Kubiq Client konnte nicht eingerichtet werden: {e}", { e }), "bad");
    } finally {
      busy = false;
      progress = null;
    }
  }

  // Short "what's new" list for the current client version (shown under the hero).
  const NEWS = [
    { title: "Mit Freunden spielen", text: "Im Pause-Menü öffnet ein Klick deine Welt für Freunde und kopiert die Adresse." },
    { title: "Eigenes Hauptmenü und Ladebildschirm", text: "Kubiq Client statt Minecraft-Logo, glatte Schrift statt Pixeln." },
    { title: "Partikel- und Sound-Sparmodus", text: "Doppelte Effekte werden zusammengefasst, das spart FPS in großen Farmen." },
  ];
</script>

<div class="page">
  <!-- Lunar-style hero: full-width scene, big title, one big Play button. -->
  <!-- Lunar-style hero: full-width picture (newest screenshot or the block landscape), logo and name in
       the middle, one wide Play button with the version glued to it at the bottom. -->
  <section class="hero" class:scene={!bg}>
    <div class="bg" aria-hidden="true">
      {#if bg}<img class="shot" src={bg} alt="" />{:else}<HeroScene />{/if}
      {#if bg}<div class="scrim"></div>{/if}
    </div>
    {#if inst}
      <button class="corner" onclick={() => inst && onAdvanced(inst)}><Icon name="tool" size={15} weight={1.6} /> {t("Mods, Welten & mehr")}</button>
    {/if}
    <div class="center">
      <ClientLogo size={64} />
      <h1 class="title">{t("Kubiq Client")}</h1>
      <p class="facts">{facts}</p>
    </div>
    <div class="hero-content">
      <!-- While the game runs the button itself says "Beenden" (no extra badge). A failed start
           shows its reason here (e.g. "Bitte anmelden"), so a click never seems to do nothing. -->
      {#if run?.state === "failed" && run.message}
        <p class="failed">{run.message}</p>
      {/if}

      <div class="launch">
        <button
          class="play"
          class:stop={running}
          disabled={!running && (busy || !loaded)}
          onclick={() => (running ? inst && stopInstance(inst.id) : play())}
        >
          {#if progress && progress.total > 0}
            <span class="fill" style:width="{(progress.done / progress.total) * 100}%"></span>
          {/if}
          <!-- Icon and label cross-fade through a blur instead of jumping (stacked in one grid cell). -->
          <span class="swap">
            {#key running}
              <span class="swap-item" in:blur={{ amount: 6, duration: 220 }} out:blur={{ amount: 6, duration: 160 }}>
                <Icon name={running ? "stop" : "play"} size={18} />
              </span>
            {/key}
          </span>
          <span class="swap label">
            {#key playLabel}
              <span class="swap-item" in:blur={{ amount: 4, duration: 220 }} out:blur={{ amount: 4, duration: 160 }}>{playLabel}</span>
            {/key}
          </span>
        </button>
        <div class="picker">
          <button class="version" disabled={running || busy} onclick={() => (pickerOpen = !pickerOpen)} aria-expanded={pickerOpen}>
            <span class="v-value">{FPS_GAME_VERSION} · {renderer === "vulkan" ? "VulkanMod" : t("Sodium")}</span>
            <Icon name="chevron-down" size={14} />
          </button>
          {#if pickerOpen}
            <!-- Click outside closes it. -->
            <button class="backdrop" aria-label={t("Schließen")} onclick={() => (pickerOpen = false)}></button>
            <div class="menu" role="menu">
              <span class="m-head">{t("Minecraft")}</span>
              {#each GAME_VERSIONS as v (v)}
                <button class="m-item on" role="menuitem" onclick={() => (pickerOpen = false)}>
                  <span>{v}</span><Icon name="check" size={14} />
                </button>
              {/each}
              <span class="m-note">{t("Weitere Versionen folgen.")}</span>
              <span class="m-head">{t("Grafik")}</span>
              {#each RENDERERS as r (r.id)}
                {@const off = r.id === "vulkan" && rec !== null && !rec.vulkanAvailable}
                <button class="m-item" class:on={renderer === r.id} role="menuitem" disabled={off} onclick={() => pickRenderer(r.id)}>
                  <span>{r.title} <small>{off ? t("kein Vulkan-Treiber") : t(r.text)}</small></span>
                  {#if renderer === r.id}<Icon name="check" size={14} />{/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>
      </div>
      {#if progress}<p class="progress-text">{progress.text}</p>{/if}
      <!-- Friends in the Kubiq Client right now (from the friends system), as heads + names. -->
      {#if friendsHere.length}
        <div class="friends-here">
          <span class="heads">{#each friendsHere.slice(0, 4) as f (f.uuid)}<SkinHead uuid={f.uuid} name={f.name} size={24} />{/each}</span>
          <span>{friendsHere.length === 1 ? t("{name} spielt gerade", { name: friendsHere[0].name }) : t("{name} und {n} weitere spielen gerade", { name: friendsHere[0].name, n: friendsHere.length - 1 })}</span>
        </div>
      {/if}

    </div>
  </section>

  {#if loaded && !inst && !busy}
    <section class="wizard">
      <div class="wiz-head">
        <div>
          <!-- No badge above the heading: the step count is quiet text below it. -->
          <h2>{step === 1 ? t("OpenGL oder Vulkan?") : t("Was ist dir wichtiger?")}</h2>
          <p class="hw">{t("Schritt {step} von 2", { step })}{#if hwLine} · {t("Erkannt: {hwLine}", { hwLine })}{/if}</p>
        </div>
        <!-- Always there: install right away with Kubiq's recommendations. -->
        <button class="skip" onclick={() => { if (rec) { renderer = rec.renderer; quality = rec.quality; } play(); }}>
          {t("Überspringen, einfach die Empfehlung nehmen")}
        </button>
      </div>

      {#if step === 1}
        <div class="options two">
          {#each [{ id: "sodium", title: t("OpenGL mit Sodium"), text: t("Die sichere Wahl: richtig schnell und läuft mit so gut wie allen Mods.") }, { id: "vulkan", title: t("Vulkan mit VulkanMod"), text: t("Moderne Grafik-Schnittstelle. Auf manchen Grafikchips schneller, aber noch experimentell.") }] as o (o.id)}
            {@const off = o.id === "vulkan" && rec !== null && !rec.vulkanAvailable}
            <button class="option" class:active={renderer === o.id} disabled={off} onclick={() => { renderer = o.id as Renderer; step = 2; }}>
              <span class="opt-title">{o.title} {#if rec?.renderer === o.id}<em>{t("Empfohlen")}</em>{/if}</span>
              <span class="opt-text">{off ? t("Auf diesem PC ist kein Vulkan-Treiber installiert.") : o.text}</span>
            </button>
          {/each}
        </div>
        {#if rec}<p class="why">{t("Warum? {rendererReason}", { rendererReason: rec.rendererReason })}</p>{/if}
      {:else}
        <div class="options three">
          {#each QUALITIES as q (q.id)}
            <button class="option" class:active={quality === q.id} onclick={() => (quality = q.id)}>
              <span class="opt-title">{t(q.title)} {#if rec?.quality === q.id}<em>{t("Empfohlen")}</em>{/if}</span>
              <span class="opt-text">{t(q.text)}</span>
            </button>
          {/each}
        </div>
        {#if rec}<p class="why">{t("Warum? {qualityReason}", { qualityReason: rec.qualityReason })}</p>{/if}
        <div class="wiz-buttons">
          <button class="btn" onclick={() => (step = 1)}><Icon name="back" /> {t("Zurück")}</button>
          <button class="btn primary" onclick={() => play()}><Icon name="play" /> {t("Einrichten & spielen")}</button>
        </div>
      {/if}
    </section>
  {/if}

  {#if tuned}
    <section class="tuned">
      <b><Icon name="sliders" size={16} /> {t("Auto-Tune hat eingestellt")}</b>
      <ul>{#each tuned as line (line)}<li>{line}</li>{/each}</ul>
    </section>
  {/if}

  {#if worlds.length}
    <section>
      <h3>{t("Weiterspielen")}</h3>
      <div class="worlds" class:overflowing={worlds.length > 4} class:fade-x={worlds.length > 4}>
        {#each worlds as w (w.folder)}
          <button class="world" disabled={running || busy} onclick={() => { joining = w.folder; play({ kind: "world", target: w.folder }).finally(() => (joining = null)); }} title={t("Direkt in diese Welt")}>
            <span class="wicon">{#if w.icon}<img src={w.icon} alt="" />{:else}<Icon name="world" size={22} />{/if}</span>
            <span class="wtext">
              <b>{w.name}</b>
              <span>{joining === w.folder ? t("Startet …") : [t(MODES[w.gameMode] ?? ""), ago(w.lastPlayed)].filter(Boolean).join(" · ")}</span>
            </span>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if servers.length}
    <section>
      <h3>{t("Server")}</h3>
      <div class="worlds" class:overflowing={servers.length > 4} class:fade-x={servers.length > 4}>
        {#each servers as s (s.ip + s.name)}
          <button class="world" disabled={running || busy} onclick={() => { joining = s.ip; play({ kind: "server", target: s.ip }).finally(() => (joining = null)); }} title={t("Direkt auf {ip}", { ip: s.ip })}>
            <span class="wicon">{#if s.icon}<img src={s.icon} alt="" />{:else}<Icon name="world" size={22} />{/if}</span>
            <span class="wtext">
              <b>{s.name}</b>
              <span>{joining === s.ip ? t("Verbindet …") : s.ip}</span>
              <!-- Players + ping, like Minecraft's server list. Plain text: the traffic-light colors belong to the mod check. -->
              <span class="ping">{#if !(s.ip in pings)}{t("Frage an …")}{:else if pings[s.ip]}{t("{online}/{max} online · {ms} ms", { online: pings[s.ip]!.online, max: pings[s.ip]!.max, ms: pings[s.ip]!.latencyMs })}{:else}{t("Nicht erreichbar")}{/if}</span>
            </span>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if inst && loaded}<ClientExtras {inst} running={running || busy} {renderer} />{/if}

  <section>
    <h3>{t("Neu im Kubiq Client")}</h3>
    <ul class="news">
      {#each NEWS as n (n.title)}
        <li><b>{t(n.title)}</b><span>{t(n.text)}</span></li>
      {/each}
    </ul>
    <p class="hint">{t("Im Spiel öffnet")} <kbd>{t("Rechts-Shift")}</kbd> {t("das Kubiq-Menü.")}</p>
  </section>
</div>

<style>
  .failed { margin: 0; max-width: 440px; font-size: 13px; color: var(--text-dim); padding: 8px 12px; border-radius: 10px; background: var(--bg-hover); }
  /*
   * Design notes for this page:
   * - Colors in OKLCH (perceptually even steps), borders as white/black with alpha so they
   *   blend with whatever surface they sit on.
   * - Concentric radii: an element inside a rounded box gets (outer radius − gap) as radius.
   * - Depth in dark mode: higher surfaces are lighter and get a faint top highlight,
   *   because shadows alone are invisible on near-black.
   * - Heights in dvh, so the hero fits the window as it really is.
   * Brand rule wins over the video's "OKLCH gradients" tip: flat colors only.
   */
  .page {
    --r-outer: 22px;
    --gap: 14px;
    --line: var(--border);
    --line-strong: var(--border-strong);
    --surface-1: var(--bg-card);
    --surface-2: var(--bg-hover);
    --highlight: var(--depth);
    padding: var(--s5);
    display: flex;
    flex-direction: column;
    gap: var(--s5);
  }
  h3 { margin: 0 0 var(--s3); font-size: 18px; }

  /* Hero: full-bleed (cancels the page padding), picture behind, content centered. */
  .hero {
    position: relative;
    overflow: hidden;
    /* main has --s6 padding, .page --s5: pull out by both so the picture touches the window edges. */
    margin: calc((var(--s5) + var(--s6)) * -1) calc((var(--s5) + var(--s6)) * -1) 0;
    padding-top: calc(56px + var(--s5));
    border-top-left-radius: 16px;
    min-height: clamp(480px, 78dvh, 860px);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    padding-left: var(--s5); padding-right: var(--s5); padding-bottom: 36px;
    color: oklch(0.98 0.005 295); /* the picture is always dark, also in the light theme */
  }
  .bg { position: absolute; inset: 0; }
  .shot { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; transform: scale(1.06); }
  /* Very slow pan over the screenshot, only with animations on. */
  :global(html[data-motion="calm"]) .shot { animation: pan 50s ease-in-out infinite alternate; }
  @keyframes pan { from { transform: scale(1.06) translate(-1.5%, 0); } to { transform: scale(1.1) translate(1.5%, -1%); } }
  @media (prefers-reduced-motion: reduce) { .shot { animation: none !important; } }
  /* Darkens the picture so white text stays readable: a bit everywhere, more at the bottom where
     the button sits, and fades into the page color so there's no hard edge. */
  .scrim {
    position: absolute;
    inset: 0;
    background:
      linear-gradient(to bottom, oklch(0.12 0.02 292 / 0.35) 0%, oklch(0.12 0.02 292 / 0.15) 35%, oklch(0.12 0.02 292 / 0.75) 80%, var(--bg) 100%);
  }
  .center { position: relative; display: flex; flex-direction: column; align-items: center; gap: var(--s3); margin-top: auto; text-align: center; }
  /* Block world: the name stands in the empty sky, nothing behind the letters. */
  .hero.scene { padding-top: 40px; }
  .hero.scene .center { margin-top: 0; }
  .hero.scene .title, .hero.scene .facts { text-shadow: none; }
  .title { margin: 0; font-size: clamp(48px, 6.4vw, 76px); line-height: 1; letter-spacing: -0.045em; font-weight: 800; text-shadow: 0 2px 24px oklch(0 0 0 / 0.5); }
  .facts { margin: 0; color: oklch(0.9 0.02 295); font-size: 15px; font-weight: 500; text-shadow: 0 1px 8px oklch(0 0 0 / 0.6); }
  .hero-content { position: relative; display: flex; flex-direction: column; align-items: center; gap: var(--s3); margin-top: auto; width: 100%; }
  .friends-here { display: flex; align-items: center; gap: var(--s2); font-size: 13px; color: oklch(0.86 0.08 289); font-weight: 600; }
  /* Heads overlap a little, like a stack. */
  .heads { display: flex; }
  .heads :global(canvas), .heads :global(span) { margin-right: -6px; border: 2px solid oklch(0.15 0.012 295); border-radius: 7px; }
  .heads + span { margin-left: 8px; }
  .launch { display: flex; align-items: stretch; height: 60px; border-radius: 16px; overflow: visible; box-shadow: 0 12px 32px oklch(0.1 0.04 292 / 0.55); }
  /* White on the purple world (or on a screenshot): the one thing here that isn't purple is the
     one you came for. Purple on purple would disappear. */
  .play {
    position: relative;
    overflow: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    height: 60px;
    min-width: 300px;
    padding: 0 var(--s6);
    border: none;
    border-radius: 16px 0 0 16px;
    background: #fff;
    color: #1c1338;
    font-size: 19px;
    font-weight: 800;
    letter-spacing: -0.01em;
    cursor: pointer;
    transition: background 0.15s;
  }
  .play:hover:not(:disabled) { background: #ece6ff; }
  .play:disabled { cursor: default; opacity: 0.85; }
  .play.stop { background: oklch(0.29 0.03 295); color: #fff; }
  .play.stop:hover { background: oklch(0.33 0.035 295); }
  /* Setup progress fills the button itself. */
  .play .fill { position: absolute; inset: 0 auto 0 0; background: oklch(0.553 0.222 289 / 0.28); transition: width 0.3s; }
  .swap { position: relative; display: grid; place-items: center; }
  .swap-item { grid-area: 1 / 1; display: grid; place-items: center; white-space: nowrap; }
  .swap.label { justify-items: start; }
  /* Version box: same height rhythm as the pills it replaced, opens a small menu upwards. */
  .picker { position: relative; display: flex; }
  .version {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 60px;
    padding: 0 16px;
    border-radius: 0 16px 16px 0;
    background: #d9ceff;
    border: none;
    color: #1c1338;
    font-size: 13px;
    cursor: pointer;
  }
  .version:hover:not(:disabled) { background: #c9b9ff; }
  .v-value { font-weight: 700; }
  .backdrop { position: fixed; inset: 0; background: none; border: none; cursor: default; z-index: 5; }
  /* This menu opens upward from its button, so it grows out of the bottom-left corner. */
  :global(html[data-motion="calm"]) .menu { transform-origin: bottom right; }
  .menu {
    position: absolute;
    right: 0;
    bottom: calc(100% + 6px);
    z-index: 6;
    min-width: 260px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    border-radius: 14px;
    background: oklch(0.2 0.02 295);
    border: 1px solid oklch(1 0 0 / 0.1);
    box-shadow: var(--depth-pop);
    color: oklch(0.94 0.008 295);
  }
  .m-head { padding: 8px 10px 4px; font-size: 11px; font-weight: 600; color: oklch(0.66 0.03 295); }
  .m-note { padding: 0 10px 6px; font-size: 12px; color: oklch(0.6 0.03 295); }
  /* Menu radius 14, padding 6 → items 8 (concentric). */
  .m-item { display: flex; align-items: center; justify-content: space-between; gap: var(--s3); padding: 8px 10px; border-radius: 8px; background: none; border: none; color: inherit; font-size: 13px; text-align: left; cursor: pointer; }
  .m-item:hover:not(:disabled) { background: oklch(1 0 0 / 0.07); }
  .m-item.on { color: oklch(0.82 0.11 289); font-weight: 600; }
  .m-item small { font-weight: 400; color: oklch(0.66 0.03 295); margin-left: 6px; }
  .progress-text { margin: 0; font-size: 13px; color: oklch(0.84 0.025 295); }
  /* 12px from the hero's edge: radius 22 − 12 = 10 (concentric). */
  .corner {
    position: absolute;
    top: var(--s4);
    right: var(--s4);
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: 8px 14px;
    border-radius: 10px;
    border: 1px solid oklch(1 0 0 / 0.12);
    background: oklch(0.16 0.02 295 / 0.8);
    color: oklch(0.95 0.01 295);
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
  }
  .corner:hover { background: oklch(0.26 0.035 295 / 0.9); }

  .worlds { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: var(--s3); }
  /* More than 4 worlds: one sideways row; the right edge fades out to hint there is more. */
  .worlds.overflowing {
    display: flex;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .worlds.overflowing .world { flex: 0 0 230px; }
  /* Concentric: card radius 18, icon 10px in → icon radius 8. */
  .world {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: 10px;
    text-align: left;
    background: var(--surface-1);
    border: 1px solid transparent;
    border-radius: 18px;
    box-shadow: var(--highlight);
    cursor: pointer;
    color: var(--text);
    transition: background 0.15s, border-color 0.15s;
  }
  .world:disabled { opacity: 0.55; }
  .world:hover:not(:disabled) { background: var(--surface-2); }
  .wicon { width: 46px; height: 46px; flex: none; border-radius: 8px; overflow: hidden; display: grid; place-items: center; background: var(--surface-2); color: var(--accent-soft); }
  .wicon img { width: 100%; height: 100%; image-rendering: pixelated; }
  .wtext { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .wtext b { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .wtext span { font-size: 12px; color: var(--text-dim); }
  .wtext .ping { color: var(--text-faint); font-variant-numeric: tabular-nums; }

  /* One card, rows split by hairlines: calmer than a grid of feature tiles. */
  .news { list-style: none; margin: 0; padding: 0; background: var(--surface-1); border-radius: 18px; box-shadow: var(--highlight); }
  .news li { display: flex; flex-direction: column; gap: 2px; padding: 14px 18px; }
  .news li + li { border-top: 1px solid var(--line); }
  .news b { font-weight: 600; }
  .news span { color: var(--text-dim); font-size: 13px; }
  .hint { margin: var(--s3) 0 0; font-size: 13px; color: var(--text-faint); }
  kbd { font: inherit; font-size: 12px; padding: 1px 7px; border-radius: 6px; border: 1px solid var(--line-strong); background: var(--surface-2); color: var(--text-dim); }
  .tuned { padding: var(--s4); background: var(--bg-raised); border: 1px solid var(--accent); border-radius: var(--radius); }
  .tuned b { display: flex; align-items: center; gap: var(--s2); }
  .tuned ul { margin: var(--s2) 0 0; padding-left: var(--s5); color: var(--text-dim); font-size: 13px; }
  .wizard { display: flex; flex-direction: column; gap: var(--s4); padding: var(--s5); background: var(--bg-raised); border: 1px solid var(--line); border-radius: 18px; box-shadow: var(--highlight); }
  .wiz-head { display: flex; justify-content: space-between; align-items: flex-start; gap: var(--s4); }
  .wiz-head h2 { margin: 0; font-size: 20px; }
  .hw { margin: var(--s1) 0 0; font-size: 13px; color: var(--text-dim); }
  .skip { background: none; border: none; color: var(--text-dim); font-size: 13px; text-decoration: underline; cursor: pointer; padding: var(--s1); white-space: nowrap; }
  .skip:hover { color: var(--text); }
  .options { display: grid; gap: var(--s3); }
  .options.two { grid-template-columns: repeat(2, 1fr); }
  .options.three { grid-template-columns: repeat(3, 1fr); }
  .option { display: flex; flex-direction: column; align-items: flex-start; gap: var(--s1); text-align: left; padding: var(--s4); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--line); border-radius: 18px; box-shadow: var(--highlight); cursor: pointer; }
  .option:hover:not(:disabled) { border-color: var(--border-strong); background: var(--bg-hover); }
  .option.active { border-color: var(--accent); }
  .option { background: var(--surface-1); }
  .option:disabled { opacity: 0.5; cursor: not-allowed; }
  .opt-title { font-weight: 600; font-size: 15px; display: flex; align-items: center; gap: var(--s2); }
  .opt-title em { font-style: normal; font-size: 11px; font-weight: 600; padding: 2px 8px; border-radius: 999px; background: var(--accent); color: var(--accent-text); }
  .opt-text { color: var(--text-dim); font-size: 13px; }
  .why { margin: 0; font-size: 13px; color: var(--text-dim); }
  .wiz-buttons { display: flex; justify-content: space-between; }
</style>
