<script lang="ts">
  import { t, locale } from "$lib/i18n.svelte";
  // Detail page of one instance: play button, the list of installed mods (turn on/off, remove)
  // and the compatibility check (stage 5): every mod gets a color plus a plain explanation,
  // and where possible a one-click fix ("Fabric API installieren", "… einschalten").
  import {
    STATUS_LABEL,
    stopInstance,
    checkMods,
    checkUpdates,
    exportModpack,
    updateMods,
    updateLoaderVersion,
    installMod,
    applyModFix,
    listInstalledMods,
    loaderLabel,
    removeMod,
    removeMods,
    setModEnabled,
    setModsEnabled,
    shortLoaderVersion,
    type InstalledMod,
    type Instance,
    type ModFix,
    type ModReport,
    type ModStatus,
    type ModUpdate,
    type ExportResult,
    type UpdateOutcome,
  } from "$lib/api";
  import { toast } from "$lib/toast.svelte";
  import { setUpdateCount } from "$lib/updates.svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import type { InstanceRun } from "$lib/game.svelte";
  import { copyCode } from "$lib/share";
  import ModIcon from "./ModIcon.svelte";
  import StatsPanel from "./StatsPanel.svelte";
  import PacksPanel from "./PacksPanel.svelte";
  import { dropFor } from "$lib/drops";
  import Icon from "./Icon.svelte";
  import SearchField from "./SearchField.svelte";
  import InstanceCover from "./InstanceCover.svelte";
  import { loadCover } from "$lib/covers";
  import ScreenshotsPanel from "./ScreenshotsPanel.svelte";
  import ModProfiles from "./ModProfiles.svelte";
  import WorldsPanel from "./WorldsPanel.svelte";
  import EmptyState from "./EmptyState.svelte";
  import SnapshotsPanel from "./SnapshotsPanel.svelte";
  import ToolsPanel from "./ToolsPanel.svelte";
  import ConfigEditor from "./ConfigEditor.svelte";
  import PerfTips from "./PerfTips.svelte";
  import ModInspector from "./ModInspector.svelte";
  import { SvelteSet } from "svelte/reactivity";

  let { instance, instances, run, onBack, onPlay, onBrowse, onShowLog, onShowCrash, onOpenFolder, onChanged, onDelete, modsVersion = 0 }: {
    instance: Instance;
    /** All instances (for "Vergleichen"). */
    instances: Instance[];
    run: InstanceRun | undefined;
    onBack: () => void;
    onPlay: () => void;
    onBrowse: (kind?: "resourcepack" | "shader") => void;
    onShowLog: () => void;
    onShowCrash: () => void;
    onOpenFolder: () => void;
    /** The instance itself changed (e.g. new loader version): reload the list. */
    onChanged: () => Promise<void>;
    /** Asks to delete this instance (the main page shows the confirm dialog). */
    onDelete?: () => void;
    /** Goes up when mods were added from outside (.jar dropped on the window): reload the list. */
    modsVersion?: number;
  } = $props();

  // Which tab is open below the banner.
  type Tab = "mods" | "packs" | "shaders" | "configs" | "worlds" | "shots" | "stats" | "time" | "tools";
  let tab = $state<Tab>("mods");
  const TABS: { id: Tab; label: string; icon: "cube" | "clock" | "sliders" | "tool" | "world" | "image" | "chart" | "layers" | "sun" }[] = [
    { id: "mods", label: "Mods", icon: "cube" },
    { id: "configs", label: "Configs", icon: "sliders" },
    { id: "worlds", label: "Welten", icon: "world" },
    { id: "packs", label: "Texturen", icon: "layers" },
    { id: "shaders", label: "Shader", icon: "sun" },
    { id: "shots", label: "Screenshots", icon: "image" },
    { id: "stats", label: "Statistik", icon: "chart" },
    { id: "time", label: "Zeitmaschine", icon: "clock" },
    { id: "tools", label: "Werkzeuge", icon: "tool" },
  ];

  let mods = $state<InstalledMod[]>([]);
  let reports = $state<Record<string, ModReport>>({});
  let loaded = $state(false);
  let checking = $state(false);
  let fixing = $state<string | null>(null); // target of the fix that is running
  let error = $state("");
  let filter = $state("");
  let onlyProblems = $state(false);
  let confirmRemove = $state<string | null>(null); // file name waiting for a second click
  let updates = $state<Record<string, ModUpdate>>({}); // by file name
  let updating = $state(false);
  let exporting = $state(false);
  let exported = $state<ExportResult | null>(null);
  let updateResult = $state<UpdateOutcome | null>(null);
  const updateCount = $derived(Object.keys(updates).length);

  // Mod inspector: which mod's details are open on the right (file name).
  let inspected = $state<string | null>(null);
  const inspectedMod = $derived(mods.find((m) => m.fileName === inspected));
  // Configs tab opened from the inspector with one file preselected.
  let configPath = $state<string | undefined>(undefined);

  // Mehrfachauswahl: ticked file names. Shift+click ticks everything between two clicks.
  const selected = new SvelteSet<string>();
  let lastPicked = -1;
  let confirmBulk = $state(false);
  let bulkBusy = $state(false);

  function pick(m: InstalledMod, shift: boolean) {
    const i = shown.indexOf(m);
    const on = !selected.has(m.fileName);
    if (shift && lastPicked >= 0) {
      const [a, b] = [Math.min(lastPicked, i), Math.max(lastPicked, i)];
      for (const x of shown.slice(a, b + 1)) on ? selected.add(x.fileName) : selected.delete(x.fileName);
    } else {
      on ? selected.add(m.fileName) : selected.delete(m.fileName);
    }
    lastPicked = i;
    confirmBulk = false;
  }
  function pickAll() {
    if (allShownPicked) selected.clear();
    else shown.forEach((m) => selected.add(m.fileName));
    confirmBulk = false;
  }

  async function bulk(action: "on" | "off" | "delete") {
    if (action === "delete" && !confirmBulk) {
      confirmBulk = true; // first click asks
      return;
    }
    const files = [...selected];
    bulkBusy = true;
    error = "";
    try {
      if (action === "delete") {
        await removeMods(instance.id, files);
        if (inspected && files.includes(inspected)) inspected = null;
        selected.clear();
      } else {
        await setModsEnabled(instance.id, files, action === "on");
      }
      await refresh();
    } catch (e) {
      error = String(e);
    } finally {
      bulkBusy = false;
      confirmBulk = false;
    }
  }

  const busy = $derived(run?.state === "preparing" || run?.state === "running");
  const enabledCount = $derived(mods.filter((m) => m.enabled).length);

  // Worst first, so with 100 mods the problems are at the top.
  const RANK: Record<ModStatus, number> = { error: 0, warn: 1, unknown: 2, ok: 3, disabled: 4 };
  const statusOf = (m: InstalledMod): ModStatus | undefined => reports[m.fileName]?.status;
  const shown = $derived(
    mods
      .filter((m) => m.title.toLowerCase().includes(filter.trim().toLowerCase()))
      .filter((m) => !onlyProblems || ["error", "warn", "unknown"].includes(statusOf(m) ?? ""))
      .sort((a, b) => (RANK[statusOf(a) ?? "ok"] - RANK[statusOf(b) ?? "ok"]) || a.title.localeCompare(b.title)),
  );
  const allShownPicked = $derived(shown.length > 0 && shown.every((m) => selected.has(m.fileName)));
  const counts = $derived.by(() => {
    const c: Record<ModStatus, number> = { ok: 0, warn: 0, error: 0, unknown: 0, disabled: 0 };
    for (const r of Object.values(reports)) c[r.status]++;
    return c;
  });

  async function check() {
    checking = true;
    try {
      const list = await checkMods(instance.id);
      reports = Object.fromEntries(list.map((r) => [r.fileName, r]));
    } catch (e) {
      error = String(e);
    } finally {
      checking = false;
    }
  }

  async function refresh() {
    try {
      mods = await listInstalledMods(instance.id);
      error = "";
    } catch (e) {
      error = String(e);
    } finally {
      loaded = true;
    }
    if (instance.loader !== "vanilla") await check();
  }
  $effect(() => {
    void instance.id;
    updates = {};
    inspected = null;
    selected.clear();
    exported = null;
    refresh().then(findUpdates);
  });

  // First run only remembers the number; later changes reload (the instance effect above
  // already loads the list when the page opens).
  let seenModsVersion: number | null = null;
  $effect(() => {
    const v = modsVersion;
    if (seenModsVersion !== null && v !== seenModsVersion) { tab = "mods"; refresh(); }
    seenModsVersion = v;
  });

  // Asks Modrinth quietly in the background. No internet → simply no update hints.
  async function findUpdates() {
    if (instance.loader === "vanilla") return;
    try {
      const list = await checkUpdates(instance.id);
      updates = Object.fromEntries(list.map((u) => [u.fileName, u]));
      setUpdateCount(instance.id, list.length);
      // The check also recognizes jars from other launchers: reload to show their names + icons.
      mods = await listInstalledMods(instance.id);
    } catch {
      updates = {};
    }
  }

  async function updateAll() {
    updating = true;
    error = "";
    try {
      updateResult = await updateMods(instance.id, Object.keys(updates));
      updates = {};
      setUpdateCount(instance.id, updateResult.skipped.length);
      await refresh();
      await findUpdates();
    } catch (e) {
      error = t("Update hat nicht geklappt: {e}", { e });
    } finally {
      updating = false;
    }
  }

  // "Link teilen": the switched-on Modrinth mods as a link (website shows the list, Kubiq
  // reads it with "Code einfügen"). Mods from elsewhere have no Modrinth id and are left out.
  async function shareLink() {
    const ids = [...new Set(mods.filter((m) => m.enabled && m.projectId).map((m) => "m:" + m.projectId))];
    if (!ids.length) {
      toast(t("Keine Mods von Modrinth zum Teilen."), "bad");
      return;
    }
    try {
      await copyCode({ t: "p", n: instance.name, i: ids, g: instance.gameVersion, l: instance.loader });
      const left = mods.filter((m) => m.enabled && !m.projectId).length;
      toast(left ? t("Link kopiert. {left} Mods ohne Modrinth-Eintrag fehlen darin.", { left }) : t("Link kopiert. Einfach in Discord oder im Chat einfügen."));
    } catch (e) {
      toast(String(e), "bad");
    }
  }

  async function share() {
    exporting = true;
    error = "";
    try {
      exported = await exportModpack(instance.id);
    } catch (e) {
      error = t("Export hat nicht geklappt: {e}", { e });
    } finally {
      exporting = false;
    }
  }

  async function toggle(m: InstalledMod) {
    try {
      await setModEnabled(instance.id, m.fileName, !m.enabled);
      m.enabled = !m.enabled;
      await check();
    } catch (e) {
      error = String(e);
    }
  }

  async function remove(m: InstalledMod) {
    if (confirmRemove !== m.fileName) {
      confirmRemove = m.fileName; // first click: ask
      return;
    }
    confirmRemove = null;
    try {
      await removeMod(instance.id, m.fileName);
      await refresh();
    } catch (e) {
      error = String(e);
    }
  }

  async function applyFix(fix: ModFix) {
    fixing = fix.target;
    error = "";
    try {
      await applyModFix(instance.id, fix);
      if (fix.action === "loader") await onChanged(); // the check reads the loader version from instance.json
      await refresh();
    } catch (e) {
      error = t("{label} hat nicht geklappt: {e}", { label: fix.label, e: String(e) });
    } finally {
      fixing = null;
    }
  }
  // A few mod icons on the banner, so you see at a glance what's inside.
  const MOSAIC = 8;
  const mosaic = $derived(mods.filter((m) => m.enabled && m.iconUrl).slice(0, MOSAIC));
  const moreMods = $derived(Math.max(0, enabledCount - mosaic.length));

  // Own cover picture on the banner, if the instance has one.
  let coverUrl = $state<string | null>(null);
  $effect(() => {
    const id = instance.id;
    // Always ask (cached): instance.hasCover can be stale right after "Bild ändern" in the library.
    coverUrl = null;
    loadCover(id).then((url) => { if (instance.id === id) coverUrl = url; });
  });
</script>

<!-- Banner in the instance's own color (same as its library card), title and Play on top of it. -->
<div class="banner" class:photo={!!coverUrl}>
<InstanceCover name={instance.name} height={232} variant="banner" gameVersion={instance.gameVersion}>
{#if coverUrl}<img class="photo-img" src={coverUrl} alt="" />{/if}
<button class="back" onclick={onBack}><Icon name="back" size={16} /> {t("Bibliothek")}</button>

<header>
  <div class="id">
  {#if coverUrl}<img class="cover-art" src={coverUrl} alt="" />{/if}
  <div>
    <h1>{instance.name}</h1>
    <div class="meta">
      <span class="badge">{loaderLabel(instance.loader)}{instance.loaderVersion ? ` ${shortLoaderVersion(instance)}` : ""}</span>
      <span>{t("Minecraft {gameVersion}", { gameVersion: instance.gameVersion })}{#if dropFor(instance.gameVersion)}{" · "}{dropFor(instance.gameVersion)?.name}{/if}</span>
      {#if run?.state === "crashed"}<button class="crashed" onclick={onShowCrash}><Icon name="alert" size={14} /> {t("Abgestürzt? Daran lag's")}</button>{/if}
    </div>
    {#if mosaic.length > 0}
      <div class="mosaic" aria-label={t("Einige Mods dieser Instanz")}>
        {#each mosaic as m (m.fileName)}
          <span class="tile-ic" title={m.title}><ModIcon url={m.iconUrl} title={m.title} size={26} /></span>
        {/each}
        {#if moreMods > 0}<span class="more-mods">+{moreMods}</span>{/if}
      </div>
    {/if}
  </div>
  </div>
  <div class="actions">
    {#if instance.loader !== "vanilla"}
      <button class="btn ic" disabled={exporting} onclick={share} aria-label={t("Teilen")} title={exporting ? t("Exportiere …") : t("Als .mrpack speichern, zum Teilen mit Freunden")}><Icon name="share" size={18} /></button>
      <button class="btn ic" onclick={shareLink} aria-label={t("Mod-Liste als Link kopieren")} title={t("Mod-Liste als Link kopieren")}><Icon name="link" size={18} /></button>
    {/if}
    <button class="btn ic" onclick={onOpenFolder} aria-label={t("Ordner öffnen")} title={t("Ordner öffnen")}><Icon name="folder" size={18} /></button>
    <button class="btn ic" onclick={onShowLog} aria-label={t("Log anzeigen")} title={t("Log anzeigen")}><Icon name="log" size={18} /></button>
    <!-- Running: only "Beenden", never a second start. -->
    {#if run?.state === "running"}
      <button class="btn big danger" onclick={() => stopInstance(instance.id).catch((e) => toast(String(e), "bad"))}><Icon name="stop" size={16} /> {t("Beenden")}</button>
    {:else}
      <button class="btn big primary" disabled={busy} onclick={onPlay}>
        {#if run?.state === "preparing"}{run.stage}{:else}<Icon name="play" size={18} /> {t("Spielen")}{/if}
      </button>
    {/if}
  </div>
</header>
</InstanceCover>
</div>

<!-- Facts at a glance. Green/orange/red are only used for the mod check, as everywhere. -->
<div class="facts">
  {#if instance.loader !== "vanilla"}
    <div class="fact">
      <span>{t("Mod-Check")}</span>
      {#if checking && Object.keys(reports).length === 0}<b>{t("Prüfe …")}</b>
      {:else}
        <!-- Re-created when the verdict changes, so (with animations on) the new color fades in. -->
        {#key `${counts.error}-${counts.warn}`}
          {#if counts.error > 0}<b class="bad pop">{counts.error === 1 ? t("1 Fehler") : t("{error} Fehler", { error: counts.error })}</b>
          {:else if counts.warn > 0}<b class="warn pop">{counts.warn} {counts.warn === 1 ? t("Warnung") : t("Warnungen")}</b>
          {:else}<b class="ok pop">{t("Alles gut")}</b>{/if}
        {/key}
      {/if}
    </div>
    <div class="fact">
      <span>{t("Mods")}</span>
      <b>{t("{enabledCount} aktiv{v}", { enabledCount, v: mods.length !== enabledCount ? t(" · {v} aus", { v: mods.length - enabledCount }) : "" })}</b>
    </div>
    <div class="fact">
      <span>{t("Updates")}</span>
      <b>{Object.keys(updates).length ? t("{length} bereit", { length: Object.keys(updates).length }) : t("Alles aktuell")}</b>
    </div>
  {:else}
    <div class="fact"><span>{t("Version")}</span><b>{t("Minecraft {gameVersion}", { gameVersion: instance.gameVersion })}</b></div>
  {/if}
  <div class="fact">
    <span>{t("Zuletzt gespielt")}</span>
    <b>{instance.lastPlayed ? new Date(instance.lastPlayed * 1000).toLocaleDateString(locale(), { day: "numeric", month: "short", year: "numeric" }) : t("Noch nie")}</b>
  </div>
</div>

<nav class="tabs">
  {#each TABS as tb (tb.id)}
    <button class="tab" class:on={tab === tb.id} aria-current={tab === tb.id ? "page" : undefined} onclick={() => (tab = tb.id)}>{t(tb.label)}</button>
  {/each}
</nav>

{#if tab === "time"}
  <SnapshotsPanel {instance} {busy} onRestored={() => { refresh().then(findUpdates); onChanged(); }} />
{:else if tab === "worlds"}
  <WorldsPanel {instance} {busy} />
{:else if tab === "shots"}
  <ScreenshotsPanel {instance} />
{:else if tab === "packs"}
  <PacksPanel {instance} kind="resourcepack" {busy} onBrowse={() => onBrowse("resourcepack")} />
{:else if tab === "shaders"}
  <PacksPanel {instance} kind="shader" {busy} onBrowse={() => onBrowse("shader")} />
{:else if tab === "stats"}
  <StatsPanel {instance} />
{:else if tab === "configs"}
  {#key configPath}<ConfigEditor {instance} {busy} initialPath={configPath} />{/key}
{:else if tab === "tools"}
  <ToolsPanel {instance} {instances} {busy} {onDelete} onChanged={() => { refresh(); onChanged(); }} />
{:else if instance.loader === "vanilla"}
  <EmptyState kind="box" title={t("Vanilla hat keine Mods")} text={t("Für Mods brauchst du eine Instanz mit Fabric, Forge, NeoForge oder Quilt.")} />
{:else}
  <PerfTips {instance} {busy} onInstalled={() => { refresh(); onChanged(); }} />
  {#if selected.size > 0}
    <!-- Shown instead of the normal toolbar while mods are ticked. -->
    <div class="toolbar selbar">
      <label class="pickall"><input type="checkbox" checked={allShownPicked} onchange={pickAll} /> <b>{t("{size} ausgewählt", { size: selected.size })}</b></label>
      <div class="tools">
        <button class="btn" disabled={busy || bulkBusy} onclick={() => bulk("on")}>{t("Einschalten")}</button>
        <button class="btn" disabled={busy || bulkBusy} onclick={() => bulk("off")}>{t("Ausschalten")}</button>
        <button class="btn danger-ghost" class:confirm={confirmBulk} disabled={busy || bulkBusy} onclick={() => bulk("delete")}>
          {#if confirmBulk}{t("{size} Mods wirklich löschen?", { size: selected.size })}{:else}<Icon name="trash" size={16} /> {t("Löschen")}{/if}
        </button>
        <button class="icon-btn" aria-label={t("Auswahl aufheben")} title={t("Auswahl aufheben")} onclick={() => { selected.clear(); confirmBulk = false; }}><Icon name="close" size={16} /></button>
      </div>
    </div>
  {:else}
  <div class="toolbar">
    <h2>{t("Mods")} <span class="dim">{t("({enabledCount} aktiv{v})", { enabledCount, v: mods.length !== enabledCount ? t(", {v} aus", { v: mods.length - enabledCount }) : "" })}</span></h2>
    <div class="tools">
      {#if mods.length > 5}<SearchField style="width: 200px" placeholder={t("Filtern …")} bind:value={filter} />{/if}
      {#if updateCount > 0}
        <button class="btn" disabled={updating || busy} onclick={updateAll} title={t("Neuere Versionen von Modrinth installieren")}>
          <Icon name="up" size={16} /> {updating ? t("Aktualisiere …") : `${updateCount} ${updateCount === 1 ? t("Update") : t("Updates")}`}
        </button>
      {/if}
      {#if mods.length > 1}<ModProfiles instanceId={instance.id} disabled={busy} onApplied={() => refresh()} />{/if}
      <!-- The check runs by itself after every change; this is just the quiet manual "again". -->
      {#if mods.length > 0}
        <button class="icon-btn" class:spin={checking} disabled={checking} onclick={check} title={checking ? t("Prüfe Mods …") : t("Mods neu prüfen")} aria-label={t("Mods neu prüfen")}>
          <Icon name="refresh" size={18} />
        </button>
      {/if}
      <button class="btn" onclick={() => onBrowse()}><Icon name="plus" size={16} /> {t("Mods hinzufügen")}</button>
    </div>
  </div>
  {/if}

  <!-- Verdict of the mod check. When everything fits we show nothing at all (no "all good" box);
       only problems get a colored bar, so it stands out exactly when it matters. -->
  {#if mods.length > 0 && (counts.error > 0 || counts.warn > 0)}
    <div class="summary" class:bad={counts.error > 0}>
      <div class="verdict">
        <Icon name="alert" size={18} />
        {#if counts.error > 0}
          {t("So startet das Spiel wahrscheinlich nicht. {error} {v} einen Fehler{v2}.", { error: counts.error, v: counts.error === 1 ? t("Mod hat") : t("Mods haben"), v2: counts.warn ? t(", {warn} weitere {v} Ärger machen", { warn: counts.warn, v: counts.warn === 1 ? t("könnte") : t("könnten") }) : "" })}
        {:else}
          {t("Sollte starten, aber {warn} {v} Ärger machen.", { warn: counts.warn, v: counts.warn === 1 ? t("Mod könnte") : t("Mods könnten") })}
        {/if}
      </div>
      <label class="only"><input type="checkbox" bind:checked={onlyProblems} /> {t("Nur Probleme zeigen")}</label>
    </div>
  {/if}

  {#if error}<div class="err-banner">{error}</div>{/if}

  {#if updateResult}
    {@const ur = updateResult}
    <div class="notice">
      <div>
        <b>{t("{updated} {v} aktualisiert.", { updated: ur.updated, v: ur.updated === 1 ? t("Mod") : t("Mods") })}</b>
        {#if ur.skipped.length}
          {t("Diese Updates hat Kubiq ausgelassen, weil sie dein Pack kaputt machen würden:")}
          <ul class="skipped">
            {#each ur.skipped as sk (sk.title)}<li><b>{sk.title} {sk.newVersion}</b>: {sk.reason}</li>{/each}
          </ul>
        {:else}
          {t("Vorher wurde ein Snapshot gemacht (Zeitmaschine).")}
        {/if}
      </div>
      <div class="notice-buttons">
        <button class="icon-btn" aria-label={t("Schließen")} onclick={() => (updateResult = null)}><Icon name="close" size={16} /></button>
      </div>
    </div>
  {/if}

  {#if exported}
    {@const ex = exported}
    <div class="notice">
      <div>
        <b>{t("Gespeichert.")}</b> {t("Schick die Datei deinen Freunden. Sie können sie in Kubiq (Importieren), der Modrinth App oder in Prism öffnen.")}
        {#if ex.copied > 0}{t("{copied} {v} Modrinth nicht, die stecken direkt im Paket.", { copied: ex.copied, v: ex.copied === 1 ? t("Datei kennt") : t("Dateien kennt") })}{/if}
      </div>
      <div class="notice-buttons">
        <button class="btn small" onclick={() => revealItemInDir(ex.path)}><Icon name="folder" size={14} /> {t("Zeigen")}</button>
        <button class="icon-btn" aria-label={t("Schließen")} onclick={() => (exported = null)}><Icon name="close" size={16} /></button>
      </div>
    </div>
  {/if}

  {#if loaded && mods.length === 0}
    <EmptyState kind="blocks" title={t("Noch keine Mods")} text={t("Such dir welche bei „Mods hinzufügen“ aus. Was ein Mod zusätzlich braucht, wird automatisch mitinstalliert.")}>
      <button class="btn primary" onclick={() => onBrowse()}><Icon name="plus" size={16} /> {t("Mods hinzufügen")}</button>
    </EmptyState>
  {:else}
    <div class="list stagger">
      {#each shown as m (m.fileName)}
        {@const rep = reports[m.fileName]}
        <div class="row" class:off={!m.enabled} class:picked={selected.has(m.fileName)} class:inspected={inspected === m.fileName}>
          <input
            type="checkbox"
            class="pick"
            class:visible={selected.size > 0}
            aria-label={t("Auswählen")}
            title={t("Auswählen (Shift = Bereich)")}
            checked={selected.has(m.fileName)}
            onmousedown={(e) => { if (e.shiftKey) e.preventDefault(); }}
            onclick={(e) => pick(m, e.shiftKey) /* no preventDefault: the browser would then undo the tick after our update */}
          />
          <!-- Clicking icon or name opens the inspector on the right. -->
          <button class="open" title={t("Details anzeigen")} onclick={() => (inspected = inspected === m.fileName ? null : m.fileName)}>
            <ModIcon url={m.iconUrl} title={m.title} size={40} />
          </button>
          <div class="info">
            <div class="name">
              <button class="name-btn" onclick={() => (inspected = inspected === m.fileName ? null : m.fileName)}>{m.projectId ? m.title : (rep?.name ?? m.title)}</button>
              {#if m.dependency}<span class="tag" title={t("Wurde automatisch installiert, weil ein anderer Mod ihn braucht")}>{t("Abhängigkeit")}</span>{/if}
              {#if !m.projectId}<span class="tag" title={t("Von Hand in den mods-Ordner gelegt")}>{t("manuell")}</span>{/if}
              {#if updates[m.fileName]}<span class="tag update" title={t("Neue Version: {newVersion}", { newVersion: updates[m.fileName].newVersion })}>{t("Update")}</span>{/if}
            </div>
            <div class="dim small">{m.versionNumber ?? rep?.version ?? m.fileName}</div>
            {#if m.enabled && rep}
              {#each rep.problems as p (p.text)}
                <div class="problem {p.level}">
                  <span>{p.text}</span>
                  <!-- One button, or two for "keep one of the two" (alt = turn off the other one) -->
                  {#each [p.fix, p.alt].filter((f) => !!f) as f (f.action + f.target)}
                    <button class="fix" disabled={busy || fixing !== null} onclick={() => applyFix(f)}>
                      {fixing === f.target ? t("…") : f.label}
                    </button>
                  {/each}
                </div>
              {/each}
            {/if}
          </div>
          <!-- The switch itself shows the check result: purple = fine, orange = might cause trouble,
               red = won't start like this. No extra dots needed. -->
          <label
            class="switch"
            class:warn={m.enabled && rep?.status === "warn"}
            class:error={m.enabled && rep?.status === "error"}
            title={(m.enabled && rep && (rep.status === "warn" || rep.status === "error") ? t(STATUS_LABEL[rep.status]) + ". " : "") + (m.enabled ? t("Ausschalten") : t("Einschalten"))}
          >
            <input type="checkbox" checked={m.enabled} disabled={busy} onchange={() => toggle(m)} />
            <span></span>
          </label>
          <button
            class="remove"
            aria-label={t("Mod löschen")}
            class:confirm={confirmRemove === m.fileName}
            disabled={busy}
            onclick={() => remove(m)}
            onblur={() => confirmRemove === m.fileName && (confirmRemove = null)}
          >
            {#if confirmRemove === m.fileName}{t("Echt löschen?")}{:else}<Icon name="trash" size={16} />{/if}
          </button>
        </div>
      {/each}
    </div>
    {#if busy}<p class="dim small">{t("Solange das Spiel läuft, kannst du keine Mods ändern.")}</p>{/if}
  {/if}

  {#if inspectedMod}
    {@const im = inspectedMod}
    <ModInspector
      instanceId={instance.id}
      mod={im}
      report={reports[im.fileName]}
      update={updates[im.fileName]}
      {busy}
      onClose={() => (inspected = null)}
      onToggle={() => toggle(im)}
      onRemove={async () => {
        try {
          await removeMod(instance.id, im.fileName);
          inspected = null;
          await refresh();
        } catch (e) {
          error = String(e);
        }
      }}
      onFix={applyFix}
      onOpenConfig={(p) => { configPath = p; inspected = null; tab = "configs"; }}
    />
  {/if}
{/if}

<style>
  /* One row of words that never wraps; the picked one sits on a light plate. */
  .tabs { display: flex; gap: 2px; margin: 0 calc(var(--s2) * -1) var(--s5); padding: 0 var(--s2) var(--s3); border-bottom: 1px solid var(--border); overflow-x: auto; scrollbar-width: none; }
  .tab { flex: none; height: 34px; padding: 0 12px; border-radius: 17px; color: var(--text-dim); font-weight: 600; font-size: 13.5px; white-space: nowrap; }
  .tab:hover { color: var(--text); background: var(--bg-hover); }
  .tab.on { color: var(--selected-text); background: var(--selected); }
  /* The picture reaches the edges of the page (main has --s6 padding), like a cover. */
  .banner { overflow: hidden; margin: calc(var(--s6) * -1) calc(var(--s6) * -1) var(--s5); border-top-left-radius: 16px; }
  /* Own picture: once as a dark, soft backdrop (white text stays readable on any motif) and once
     sharp, as a square next to the name. Scaled up so the soft edges stay outside. */
  .photo-img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; filter: blur(28px) brightness(0.42) saturate(1.2); transform: scale(1.2); }
  /* Name block gives way, buttons never wrap under it (they would cover the back link). */
  .id { display: flex; align-items: flex-end; gap: var(--s5); min-width: 0; flex: 1 1 0; }
  .id > div { min-width: 0; }
  .cover-art { width: 124px; height: 124px; flex: none; object-fit: cover; border-radius: 18px; box-shadow: 0 8px 24px rgb(0 0 0 / 0.4); }
  /* Facts in one line with hairlines between them, not four boxes. */
  .facts { display: flex; flex-wrap: wrap; row-gap: var(--s3); margin-bottom: var(--s5); }
  .fact { display: flex; flex-direction: column; gap: 2px; padding: 0 var(--s5); }
  .fact:first-child { padding-left: 0; }
  .fact + .fact { border-left: 1px solid var(--border); }
  .fact span { font-size: 12px; font-weight: 600; color: var(--text-faint); }
  .fact b { font-size: 16px; }
  .fact .ok { color: var(--ok); }
  :global(html[data-motion="calm"]) .fact .pop { animation: pop-in 0.2s ease-out; }
  @keyframes pop-in { from { opacity: 0; transform: translateY(3px); } to { opacity: 1; transform: none; } }
  .mosaic { display: flex; align-items: center; gap: 6px; margin-top: var(--s3); }
  .tile-ic { line-height: 0; border-radius: 8px; box-shadow: 0 0 0 2px rgb(12 11 15 / 0.6); overflow: hidden; }
  .more-mods { font-size: 12px; font-weight: 700; padding: 4px 8px; border-radius: var(--radius-sm); background: rgb(12 11 15 / 0.55); }
  .fact .warn { color: var(--warn-text); }
  .fact .bad { color: var(--danger-text); }
  .back {
    position: absolute;
    top: var(--s4);
    left: calc(var(--s6) - var(--s2));
    display: inline-flex;
    align-items: center;
    gap: var(--s1);
    color: rgb(255 255 255 / 0.75);
    font-weight: 600;
    height: 32px;
    padding: 0 var(--s3) 0 var(--s2);
    border-radius: var(--radius-sm);
  }
  .back:hover { color: #fff; background: rgb(12 11 15 / 0.35); }
  /* Sits at the bottom of the banner; buttons get a dark see-through background so
     they stay readable on every banner color. */
  header {
    position: absolute;
    left: var(--s6);
    right: var(--s6);
    bottom: var(--s5);
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: var(--s4);
    flex-wrap: nowrap;
  }
  /* The banner is always a colored picture, in the light design too: its text stays white. */
  header { color: #fff; }
  header .btn:not(.primary):not(.danger) { background: rgb(12 11 15 / 0.72); border-color: transparent; color: #fff; }
  header .btn:not(.primary):not(.danger):hover:not(:disabled) { background: rgb(12 11 15 / 0.92); }
  h1 { margin: 0 0 var(--s2); font-size: 38px; line-height: 1.05; font-weight: 800; letter-spacing: -0.035em; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; padding-bottom: 0.12em; }
  .btn.ic { width: 46px; height: 46px; padding: 0; border-radius: 12px; }
  .btn.big { height: 46px; padding: 0 28px; border-radius: 12px; font-size: 16px; font-weight: 700; }
  .meta { display: flex; gap: var(--s3); align-items: center; color: rgb(255 255 255 / 0.88); font-weight: 500; }
  .badge { background: rgb(12 11 15 / 0.55); padding: 2px var(--s2); border-radius: var(--radius-sm); font-weight: 600; color: #fff; font-size: 12px; }
  .actions { display: flex; gap: var(--s2); flex: none; }
  /* Small window: name on top, buttons below, the mod icons make room. */
  @media (max-width: 1000px) {
    header { flex-wrap: wrap; row-gap: var(--s3); }
    .id { flex-basis: 100%; gap: var(--s4); align-items: center; }
    h1 { font-size: 28px; -webkit-line-clamp: 1; line-clamp: 1; }
    .cover-art { width: 72px; height: 72px; border-radius: 14px; }
    .mosaic { display: none; }
  }
  .crashed { display: inline-flex; align-items: center; gap: var(--s1); color: var(--danger-text); font-weight: 600; padding: 0; }
  .crashed:hover { text-decoration: underline; }
  .notice { display: flex; justify-content: space-between; align-items: center; gap: var(--s3); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s3) var(--s4); margin-bottom: var(--s3); }
  .skipped { margin: var(--s1) 0 0; padding-left: var(--s5); color: var(--text-dim); font-size: 13px; }
  .skipped b { color: var(--text); }
  .notice-buttons { display: flex; gap: var(--s1); align-items: center; flex-shrink: 0; }
  .tag.update { background: var(--accent-tint); color: var(--accent-soft); }

  /* Fixed height: the selection bar replaces this toolbar and must not push the list down,
     otherwise the next click (e.g. Shift for a range) lands on the wrong row. */
  .toolbar { display: flex; justify-content: space-between; align-items: center; gap: var(--s3); margin-bottom: var(--s3); flex-wrap: wrap; min-height: 44px; }
  .toolbar h2 { margin: 0; font-size: 17px; }
  .tools { display: flex; flex-wrap: wrap; min-width: 0; gap: var(--s2); }

  /* Problem bar: only exists when something is wrong. Orange tint for warnings, red for errors. */
  .summary {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--s3);
    flex-wrap: wrap;
    padding: var(--s3) var(--s4);
    border-radius: var(--radius);
    margin-bottom: var(--s3);
    background: var(--warn-tint);
    color: var(--warn-text);
  }
  .summary.bad { background: var(--danger-tint); color: var(--danger-text); }
  .verdict { display: flex; align-items: center; gap: var(--s3); font-weight: 600; }
  .only { display: flex; gap: 6px; align-items: center; cursor: pointer; color: var(--text-dim); }

  /* Refresh icon turns while the check runs */
  .spin :global(svg) { animation: spin 0.8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }

  /* One list, rows split by hairlines. A box around every single mod was just noise. */
  .list { display: flex; flex-direction: column; background: var(--bg-raised); border-radius: var(--radius-lg); overflow: hidden; box-shadow: var(--depth); }
  .list > :global(* + *) { border-top: 1px solid var(--border); }
  .row {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: 10px var(--s4) 10px var(--s3);
  }
  .row.off .info, .row.off :global(img), .row.off :global(.letter) { opacity: 0.5; }
  .row:hover { background: var(--bg-hover); }
  .row.picked { background: var(--accent-tint); }
  .row.inspected { background: var(--selected); }
  /* Selection box: hidden until you hover a row, always visible once something is ticked. */
  .pick { width: 16px; height: 16px; accent-color: var(--accent); cursor: pointer; flex-shrink: 0; opacity: 0; }
  .row:hover .pick, .pick.visible, .pick:focus-visible { opacity: 1; }
  .open { padding: 0; border-radius: 10px; line-height: 0; cursor: pointer; }
  .name-btn { padding: 0; font: inherit; font-weight: 600; color: var(--text); text-align: left; cursor: pointer; }
  .name-btn:hover { color: var(--accent-soft); text-decoration: underline; text-underline-offset: 3px; }
  .selbar { background: var(--accent-tint); border: 1px solid var(--accent); border-radius: var(--radius); padding: 0 var(--s1) 0 var(--s3); }
  .pickall { display: flex; align-items: center; gap: var(--s2); cursor: pointer; }
  .pickall input { width: 16px; height: 16px; accent-color: var(--accent); }
  .danger-ghost:hover:not(:disabled), .danger-ghost.confirm { color: var(--danger-text); border-color: var(--danger); }
  .info { flex: 1; min-width: 0; }
  .name { font-weight: 600; display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; }
  .tag { font-size: 11px; font-weight: 600; background: var(--bg-hover); color: var(--text-dim); padding: 1px 6px; border-radius: var(--radius-sm); }
  .dim { color: var(--text-dim); font-weight: 400; }
  .small { font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .problem { display: flex; gap: var(--s3); align-items: center; flex-wrap: wrap; font-size: 13px; margin-top: var(--s1); }
  .problem.error { color: var(--danger-text); }
  .problem.warn { color: var(--warn-text); }
  .problem.info { color: var(--text-dim); }
  .fix {
    font-size: 12px;
    font-weight: 600;
    padding: 2px var(--s2);
    border-radius: var(--radius-sm);
    background: var(--accent);
    color: var(--accent-text);
  }
  .fix:hover:not(:disabled) { background: var(--accent-hover); }

  /* On/off switch */
  .switch { position: relative; width: 36px; height: 20px; flex-shrink: 0; cursor: pointer; }
  .switch input { opacity: 0; width: 0; height: 0; }
  .switch span { position: absolute; inset: 0; background: var(--bg-active); border-radius: 999px; transition: background 0.15s; }
  .switch span::after {
    content: "";
    position: absolute;
    width: 14px;
    height: 14px;
    left: 3px;
    top: 3px;
    background: white;
    border-radius: 50%;
    transition: transform 0.18s var(--ease-in-out), width 0.15s var(--ease-out);
  }
  .switch input:checked + span { background: var(--accent); }
  .switch.warn input:checked + span { background: var(--warn); }
  .switch.error input:checked + span { background: var(--danger); }
  .switch input:checked + span::after { transform: translateX(16px); }
  /* Pressed: the knob stretches a little (when on, toward the left, right edge stays). */
  .switch:active span::after { width: 17px; }
  .switch:active input:checked + span::after { transform: translateX(13px); }
  .switch input:focus-visible + span { outline: 2px solid var(--accent); outline-offset: 2px; }

  .remove { display: grid; place-items: center; min-width: 32px; height: 32px; padding: 0 var(--s2); border-radius: var(--radius-sm); color: var(--text-faint); white-space: nowrap; }
  .remove:hover:not(:disabled) { background: var(--bg-hover); color: var(--danger); }
  .remove.confirm { background: var(--danger); color: white; font-size: 12px; font-weight: 600; }

  .empty { text-align: center; margin-top: 8dvh; color: var(--text-dim); }
  .err-banner { background: var(--danger-tint); color: var(--danger); padding: var(--s3) var(--s4); border-radius: var(--radius); margin-bottom: var(--s3); }
</style>
