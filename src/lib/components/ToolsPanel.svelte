<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // "Werkzeuge" tab: the bigger helpers for one instance, each as a card.
  import { onDestroy } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    applyTuning,
    buildServer,
    compareModpacks,
    detectHardware,
    getSettings,
    setInstanceMemory,
    listInstalledMods,
    securityScan,
    type Quality,
    type DiffResult,
    type Instance,
    type SecurityReport,
    type ServerResult,
  } from "$lib/api";
  import Icon, { type IconName } from "./Icon.svelte";
  import { installPerformanceExtras, switchRenderer, type Renderer } from "$lib/fpsPack";
  import { toast } from "$lib/toast.svelte";
  import CrashSearch from "./CrashSearch.svelte";
  import GraphView from "./GraphView.svelte";
  import MemoryPicker from "./MemoryPicker.svelte";

  let { instance, instances, busy, onChanged, onDelete }: {
    instance: Instance;
    /** All instances, to pick one for "Vergleichen". */
    instances: Instance[];
    busy: boolean;
    onChanged: () => void;
    onDelete?: () => void;
  } = $props();

  // ---- Arbeitsspeicher (own RAM for this instance, else the settings value) ----
  let globalMb = $state(4096);
  let pcMb = $state<number | null>(null);
  let ownMb = $state<number | null>(null);
  $effect(() => { ownMb = instance.memoryMb ?? null; });
  getSettings().then((s) => (globalMb = s.memoryMb)).catch(() => {});
  detectHardware().then((r) => (pcMb = r.hardware.ramMb)).catch(() => {});
  let memTimer: ReturnType<typeof setTimeout> | undefined;
  function setMemory(mb: number | null) {
    ownMb = mb;
    clearTimeout(memTimer);
    // Slider sends many values while dragging: save once it rests.
    memTimer = setTimeout(() => setInstanceMemory(instance.id, mb).then(onChanged).catch((e) => (error = String(e))), 400);
  }

  let showSearch = $state(false);
  let showGraph = $state(false);

  // Vergleichen
  let compareWith = $state("");
  let diff = $state<DiffResult | null>(null);
  let comparing = $state(false);

  // Sicherheit
  let scan = $state<SecurityReport | null>(null);
  let scanning = $state(false);

  // Server
  let serverStage = $state<string | null>(null);
  let server = $state<ServerResult | null>(null);
  const unlisten = listen<string>("server-progress", ({ payload }) => {
    if (serverStage !== null) serverStage = payload;
  });
  onDestroy(() => unlisten.then((f) => f()));

  let error = $state("");
  const others = $derived(instances.filter((i) => i.id !== instance.id));
  const modded = $derived(instance.loader !== "vanilla");

  async function guard<T>(set: (v: boolean) => void, task: () => Promise<T>): Promise<T | undefined> {
    error = "";
    set(true);
    try {
      return await task();
    } catch (e) {
      error = String(e);
    } finally {
      set(false);
    }
  }

  async function compare(other: string | null) {
    const r = await guard((v) => (comparing = v), () => compareModpacks(instance.id, other));
    if (r) diff = r;
  }

  async function runScan() {
    const r = await guard((v) => (scanning = v), () => securityScan(instance.id));
    if (r) scan = r;
  }

  async function makeServer() {
    error = "";
    serverStage = t("Ordner wählen …");
    try {
      server = await buildServer(instance.id);
    } catch (e) {
      error = String(e);
    } finally {
      serverStage = null;
    }
  }

  const dangerCount = $derived(scan ? scan.findings.filter((f) => f.level === "danger").length + scan.system.length : 0);

  // ---- Kubiq Client only: renderer switch + Auto-Tune (moved here from the start page) ----
  let clientRenderer = $state<Renderer | null>(null);
  let clientBusy = $state("");
  let tuneQuality = $state<Quality>("balanced");
  $effect(() => {
    if (!instance.managed) return;
    listInstalledMods(instance.id)
      .then((m) => (clientRenderer = m.some((x) => x.fileName.toLowerCase().startsWith("vulkanmod")) ? "vulkan" : "sodium"))
      .catch(() => {});
    detectHardware().then((r) => (tuneQuality = r.recommendation.quality)).catch(() => {});
  });

  async function switchClient(to: Renderer) {
    try {
      const failed = await switchRenderer(instance.id, to, (text) => (clientBusy = text));
      clientRenderer = to;
      if (failed.length) toast(t("Nicht installiert: {list}.", { list: failed.join(", ") }), "bad");
      else toast(t("Grafik gewechselt: jetzt {v}. Deine Welten sind unverändert.", { v: to === "vulkan" ? "VulkanMod" : "Sodium" }));
      onChanged();
    } catch (e) {
      toast(t("Wechsel fehlgeschlagen: {e}", { e }), "bad");
    } finally {
      clientBusy = "";
    }
  }

  async function retune() {
    clientBusy = t("Stelle ein …");
    try {
      const lines = await applyTuning(instance.id, tuneQuality);
      if (tuneQuality === "performance") {
        const failed = await installPerformanceExtras(instance.id, (text) => (clientBusy = text));
        lines.push(failed.length ? t("Nicht installiert: {list}", { list: failed.join(", ") }) : t("Extra Leistungs-Mods installiert"));
        onChanged();
      }
      toast(t("Auto-Tune angewendet: {list}", { list: lines.join(" · ") }));
    } catch (e) {
      toast(t("Auto-Tune fehlgeschlagen: {e}", { e }), "bad");
    } finally {
      clientBusy = "";
    }
  }
</script>

{#snippet head(icon: IconName, title: string, text: string)}
  <div class="card-head">
    <span class="badge"><Icon name={icon} size={20} /></span>
    <div>
      <h3>{title}</h3>
      <p class="hint">{text}</p>
    </div>
  </div>
{/snippet}

{#if error}<div class="err">{error}</div>{/if}

<div class="grid">
  {#if instance.managed}
    <section class="card feature">
      {@render head("refresh", t("Grafik"), clientRenderer === "vulkan" ? t("Gerade: Vulkan (VulkanMod). Sodium läuft mit mehr Mods zusammen.") : t("Gerade: OpenGL mit Sodium. Vulkan kann auf manchen Grafikchips schneller sein."))}
      <button class="btn" disabled={busy || !!clientBusy || !clientRenderer} onclick={() => switchClient(clientRenderer === "vulkan" ? "sodium" : "vulkan")}>
        <Icon name="refresh" size={16} /> {clientBusy || t("Zu {v} wechseln", { v: clientRenderer === "vulkan" ? t("Sodium") : t("Vulkan") })}
      </button>
    </section>

    <section class="card feature">
      {@render head("sliders", "Auto-Tune", t("Stellt Sichtweite, Grafik und Arbeitsspeicher passend zu deinem PC ein."))}
      <div class="row">
        <select bind:value={tuneQuality} aria-label={t("Einstellung")}>
          <option value="quality">{t("Beste Qualität")}</option>
          <option value="balanced">{t("Ausgewogen")}</option>
          <option value="performance">{t("Maximale Leistung")}</option>
        </select>
        <button class="btn" disabled={busy || !!clientBusy} onclick={retune}>{t("Anwenden")}</button>
      </div>
    </section>

    <section class="card">
      {@render head("trash", t("Kubiq Client entfernen"), t("Löscht den Client mit Mods, Welten und Einstellungen. Beim nächsten Spielen richtet Kubiq ihn neu ein, mit den Einrichtungs-Fragen."))}
      <button class="btn danger-ghost" disabled={busy || !onDelete} onclick={() => onDelete?.()}><Icon name="trash" size={16} /> {t("Entfernen")}</button>
    </section>
  {/if}

  <section class="card wide">
    {@render head("sliders", t("Arbeitsspeicher"), ownMb == null ? t("Nutzt den Wert aus den Einstellungen ({v} GB). Große Modpacks brauchen oft 6–10 GB.", { v: (globalMb / 1024).toLocaleString() }) : t("Eigener Wert nur für diese Instanz."))}
    {#if ownMb == null}
      <button class="btn" onclick={() => setMemory(globalMb)}>{t("Eigenen Wert einstellen")}</button>
    {:else}
      <MemoryPicker value={ownMb} {pcMb} onchange={(mb) => setMemory(mb)} />
      <button class="btn" onclick={() => setMemory(null)}>{t("Wie in den Einstellungen")}</button>
    {/if}
  </section>

  {#if modded}
    <section class="card feature">
      {@render head("target", "Crash-Suche", t("Startet das Spiel mit immer weniger Mods, bis der Schuldige feststeht. Vollautomatisch."))}
      <button class="btn primary" disabled={busy} onclick={() => (showSearch = true)}><Icon name="target" size={16} /> {t("Schuldigen finden")}</button>
    </section>

    <section class="card">
      {@render head("graph", t("Abhängigkeiten"), t("Welcher Mod welchen braucht, und wo es Konflikte gibt, als Karte."))}
      <button class="btn" onclick={() => (showGraph = true)}><Icon name="graph" size={16} /> {t("Karte öffnen")}</button>
    </section>
  {/if}

  <section class="card">
    {@render head("diff", t("Vergleichen"), t("Was ist anders als in einer anderen Instanz oder im Modpack eines Freundes?"))}
    <div class="row">
      {#if others.length}
        <select bind:value={compareWith} aria-label={t("Instanz zum Vergleichen")}>
          <option value="">{t("Instanz wählen …")}</option>
          {#each others as o (o.id)}<option value={o.id}>{o.name}</option>{/each}
        </select>
        <button class="btn" disabled={!compareWith || comparing} onclick={() => compare(compareWith)}>{t("Vergleichen")}</button>
      {/if}
      <button class="btn" disabled={comparing} onclick={() => compare(null)}><Icon name="import" size={16} /> {t(".mrpack")}</button>
    </div>
    {#if comparing}<p class="hint">{t("Vergleiche …")}</p>{/if}
  </section>

  {#if modded}
    <section class="card">
      {@render head("shield", "Sicherheits-Check", t("Sucht nach bekannter Mod-Schadsoftware (fractureiser, Skyrage) und versteckten Programmen. Läuft auch vor jedem Start."))}
      <button class="btn" disabled={scanning} onclick={runScan}><Icon name="shield" size={16} /> {scanning ? t("Prüfe …") : t("Jetzt prüfen")}</button>
    </section>
  {/if}

  <section class="card">
    {@render head("server", t("Server erstellen"), t("Ein eigener Server mit denselben Mods und Configs, für dich und deine Freunde."))}
    <button class="btn" disabled={serverStage !== null} onclick={makeServer}><Icon name="server" size={16} /> {serverStage ?? t("Server bauen")}</button>
  </section>
</div>

{#if diff}
  {@const d = diff}
  <section class="result">
    <div class="result-head">
      <h3>{d.left} <span class="vs">{t("gegen")}</span> {d.right}</h3>
      <button class="icon-btn" aria-label={t("Schließen")} onclick={() => (diff = null)}><Icon name="close" size={16} /></button>
    </div>
    <p class="hint">{t("{same} Mods sind gleich.", { same: d.same })}</p>
    <div class="cols">
      <div>
        <h4 class="plus">{t("Nur bei {right} ({length})", { right: d.right, length: d.added.length })}</h4>
        {#each d.added as m (m.title)}<div class="line">{m.title} <span>{m.version ?? ""}</span></div>{:else}<div class="line dim">{t("nichts")}</div>{/each}
      </div>
      <div>
        <h4 class="minus">{t("Nur hier ({length})", { length: d.removed.length })}</h4>
        {#each d.removed as m (m.title)}<div class="line">{m.title} <span>{m.version ?? ""}</span></div>{:else}<div class="line dim">{t("nichts")}</div>{/each}
      </div>
      <div>
        <h4>{t("Andere Version ({length})", { length: d.changed.length })}</h4>
        {#each d.changed as c (c.title)}<div class="line">{c.title} <span>{c.from ?? "?"} → {c.to ?? "?"}</span></div>{:else}<div class="line dim">{t("nichts")}</div>{/each}
      </div>
    </div>
    {#if d.configsAdded.length + d.configsRemoved.length + d.configsChanged.length}
      <h4>{t("Configs")}</h4>
      <div class="configs">
        {#each d.configsChanged as p (p)}<span class="cfg">{t("geändert: {p}", { p })}</span>{/each}
        {#each d.configsAdded as p (p)}<span class="cfg">{t("neu: {p}", { p })}</span>{/each}
        {#each d.configsRemoved as p (p)}<span class="cfg">{t("fehlt: {p}", { p })}</span>{/each}
      </div>
    {/if}
  </section>
{/if}

{#if scan}
  {@const s = scan}
  <section class="result">
    <div class="result-head">
      <h3>{dangerCount ? t("Gefahr gefunden") : t("Keine bekannte Schadsoftware gefunden")}</h3>
      <button class="icon-btn" aria-label={t("Schließen")} onclick={() => (scan = null)}><Icon name="close" size={16} /></button>
    </div>
    <p class="hint">{t("{scanned} Dateien geprüft. Das ist ein Check auf bekannte Mod-Schadsoftware, kein vollständiger Virenscanner.", { scanned: s.scanned })}</p>
    {#each s.system as line (line)}<div class="finding danger">{line}</div>{/each}
    {#each s.findings as f, i (i)}
      <div class="finding {f.level}"><b>{f.fileName}</b> {f.text}</div>
    {/each}
  </section>
{/if}

{#if server}
  {@const sv = server}
  <section class="result">
    <div class="result-head">
      <h3>{t("Server ist fertig")}</h3>
      <button class="icon-btn" aria-label={t("Schließen")} onclick={() => (server = null)}><Icon name="close" size={16} /></button>
    </div>
    <p>{t("{mods} Mods kopiert. Öffne", { mods: sv.mods })} <b>{t("LIES-MICH.txt")}</b> {t("im Ordner: Du musst noch der Minecraft-EULA zustimmen, dann")} <b>{t("start.bat")}</b> {t("starten.")}</p>
    {#if sv.clientOnly.length}<p class="hint">{t("Weggelassen (nur fürs Spielfenster): {v}", { v: sv.clientOnly.join(", ") })}</p>{/if}
    {#if sv.maybeClient.length}<p class="hint">{t("Sehen nach reinen Client-Mods aus, sind aber dabei: {v}. Stürzt der Server ab, nimm diese zuerst raus.", { v: sv.maybeClient.join(", ") })}</p>{/if}
    <div><button class="btn small" onclick={() => revealItemInDir(sv.path)}><Icon name="folder" size={14} /> {t("Ordner zeigen")}</button></div>
  </section>
{/if}

{#if showSearch}<CrashSearch {instance} onClose={() => (showSearch = false)} {onChanged} />{/if}
{#if showGraph}<GraphView {instance} onClose={() => (showGraph = false)} />{/if}

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: var(--s4); margin-bottom: var(--s5); }
  .card.wide { grid-column: 1 / -1; justify-content: flex-start; }
  .card.wide > .btn { align-self: flex-start; }
  .card { background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s4); display: flex; flex-direction: column; justify-content: space-between; gap: var(--s4); }
  /* The headline tool gets the purple frame. */
  .card.feature { border-color: var(--accent); }
  .card > .btn { align-self: flex-start; }
  .danger-ghost:hover:not(:disabled) { color: #ff8a80; border-color: rgb(239 83 80 / 0.5); }
  .card-head { display: flex; gap: var(--s3); }
  .badge { width: 40px; height: 40px; flex-shrink: 0; border-radius: var(--radius); background: rgb(122 76 240 / 0.18); color: var(--accent-soft); display: grid; place-items: center; }
  h3 { margin: 0 0 2px; font-size: 16px; }
  h4 { margin: var(--s3) 0 var(--s1); font-size: 13px; font-family: var(--font-display); }
  .hint { margin: 0; color: var(--text-dim); font-size: 13px; }
  .row { display: flex; gap: var(--s2); flex-wrap: wrap; }
  .row select { height: 36px; flex: 1; min-width: 140px; }
  .err { background: rgb(239 83 80 / 0.12); color: #ff8a80; padding: var(--s3) var(--s4); border-radius: var(--radius); margin-bottom: var(--s4); white-space: pre-line; }

  .result { background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s4); margin-bottom: var(--s4); display: flex; flex-direction: column; gap: var(--s2); }
  .result p { margin: 0; }
  .result-head { display: flex; justify-content: space-between; align-items: center; }
  .vs { color: var(--text-faint); font-weight: 500; font-size: 14px; }
  .cols { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: var(--s4); }
  .plus { color: var(--accent-soft); }
  .minus { color: var(--text-dim); }
  .line { font-size: 13px; padding: 3px 0; border-bottom: 1px solid var(--border); }
  .line span { color: var(--text-faint); font-size: 12px; }
  .line.dim { color: var(--text-faint); border: none; }
  .configs { display: flex; flex-wrap: wrap; gap: var(--s1); }
  .cfg { font-size: 12px; background: var(--bg-hover); padding: 2px var(--s2); border-radius: 4px; color: var(--text-dim); }

  .finding { font-size: 13px; padding: var(--s2) var(--s3); border-radius: var(--radius-sm); background: var(--bg-hover); }
  .finding.danger { background: rgb(239 83 80 / 0.14); color: #ff8a80; }
  .finding.warn { background: rgb(245 165 36 / 0.12); color: #ffc266; }
  .finding b { margin-right: var(--s1); }
</style>
