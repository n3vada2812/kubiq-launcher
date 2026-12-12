<script lang="ts">
  import { t, locale } from "$lib/i18n.svelte";
  // Side panel that opens when you click a mod: everything Kubiq knows about it in one place.
  // Data from the jar itself + dependency graph + mod check (src-tauri/src/inspect.rs).
  // No animation: it simply appears on the right; Esc or the X closes it.
  import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    STATUS_LABEL,
    formatBytes,
    modDetails,
    type InstalledMod,
    type ModDetails,
    type ModFix,
    type ModReport,
    type ModUpdate,
  } from "$lib/api";
  import Icon from "./Icon.svelte";
  import { mdLines } from "$lib/mdLite";
  import ModIcon from "./ModIcon.svelte";

  let { instanceId, mod, report, update, busy, onClose, onToggle, onRemove, onFix, onOpenConfig }: {
    instanceId: string;
    mod: InstalledMod;
    report: ModReport | undefined;
    update: ModUpdate | undefined;
    busy: boolean;
    onClose: () => void;
    onToggle: () => void;
    onRemove: () => void;
    onFix: (fix: ModFix) => void;
    /** Jump to the Configs tab with this file open. */
    onOpenConfig: (path: string) => void;
  } = $props();

  let d = $state<ModDetails | null>(null);
  let error = $state("");
  let confirmDelete = $state(false);

  // Reload when another mod is clicked or the mod was switched on/off.
  $effect(() => {
    const file = mod.fileName;
    void mod.enabled;
    confirmDelete = false;
    modDetails(instanceId, file).then((x) => { d = x; error = ""; }).catch((e) => (error = String(e)));
  });

  const title = $derived(mod.projectId ? mod.title : (d?.name ?? report?.name ?? mod.title));
  const date = (ms: number) => new Date(ms).toLocaleDateString(locale(), { day: "numeric", month: "long", year: "numeric" });
  const origin = $derived(mod.dependency ? t("Automatisch (wird von einem anderen Mod gebraucht)") : mod.projectId ? "Modrinth" : t("Von Hand hinzugefügt"));
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<aside class="inspector" aria-label={t("Mod-Details")}>
  <div class="top">
    <button class="icon-btn" aria-label={t("Schließen")} title={t("Schließen (Esc)")} onclick={onClose}><Icon name="close" /></button>
  </div>

  <div class="head">
    <ModIcon url={mod.iconUrl ?? d?.icon ?? null} {title} size={64} />
    <div class="titles">
      <h2>{title}</h2>
      <div class="sub">
        {mod.versionNumber ?? d?.version ?? ""}
        {#if d?.kind}<span class="pill">{d.kind}</span>{/if}
        {#if !mod.enabled}<span class="pill off">{t("Aus")}</span>{/if}
      </div>
      {#if d?.authors.length}<div class="authors">{t("von {v}{v2}", { v: d.authors.slice(0, 4).join(", "), v2: d.authors.length > 4 ? t(" …") : "" })}</div>{/if}
    </div>
  </div>

  {#if d?.description}<p class="desc">{d.description}</p>{/if}

  <div class="actions">
    <button class="btn" class:primary={!mod.enabled} disabled={busy} onclick={onToggle}>
      {mod.enabled ? t("Ausschalten") : t("Einschalten")}
    </button>
    {#if mod.projectId}
      <button class="btn" onclick={() => openUrl(`https://modrinth.com/mod/${mod.projectId}`)}><Icon name="share" size={14} /> {t("Modrinth")}</button>
    {:else if d?.homepage}
      <button class="btn" onclick={() => d?.homepage && openUrl(d.homepage)}><Icon name="share" size={14} /> {t("Webseite")}</button>
    {/if}
    {#if d}<button class="btn" onclick={() => d && revealItemInDir(d.path)}><Icon name="folder" size={14} /> {t("Datei")}</button>{/if}
    <button class="btn danger-ghost" class:confirm={confirmDelete} disabled={busy} onclick={() => (confirmDelete ? onRemove() : (confirmDelete = true))}>
      {#if confirmDelete}{t("Wirklich löschen?")}{:else}<Icon name="trash" size={14} /> {t("Löschen")}{/if}
    </button>
  </div>

  {#if error}<div class="err">{error}</div>{/if}

  <!-- Mod check result for this one mod (same text as in the list). -->
  {#if mod.enabled && report && report.problems.length}
    <section>
      <h3>{t("Mod-Check: {v}", { v: t(STATUS_LABEL[report.status]) })}</h3>
      {#each report.problems as p (p.text)}
        <div class="problem {p.level}">
          <span>{p.text}</span>
          {#if p.fix}<button class="fix" disabled={busy} onclick={() => p.fix && onFix(p.fix)}>{p.fix.label}</button>{/if}
        </div>
      {/each}
    </section>
  {/if}

  {#if update}
    <section class="update">
      <Icon name="up" size={16} /> {t("Neue Version verfügbar:")} <b>{update.newVersion}</b>
    </section>
    {#if update.changelog}
      <section>
        <h3>{t("Was ist neu in {version}", { version: update.newVersion })}</h3>
        <div class="notes">
          {#each mdLines(update.changelog) as l, i (i)}
            {#if l.kind === "head"}<b>{l.text}</b>{:else if l.kind === "item"}<span class="li">{l.text}</span>{:else}<span>{l.text}</span>{/if}
          {/each}
        </div>
      </section>
    {/if}
  {/if}

  {#if d}
    {#if d.neededBy.length}
      <section>
        <h3>{t("Wird gebraucht von ({length})", { length: d.neededBy.length })}</h3>
        <p class="hint">{t("Ausschalten oder Löschen macht diese Mods kaputt:")}</p>
        <div class="chips">{#each d.neededBy as n (n)}<span class="chip">{n}</span>{/each}</div>
      </section>
    {/if}
    {#if d.requires.length}
      <section>
        <h3>{t("Braucht")}</h3>
        <div class="chips">{#each d.requires as n (n)}<span class="chip">{n}</span>{/each}</div>
      </section>
    {/if}
    {#if d.configs.length}
      <section>
        <h3>{t("Configs")}</h3>
        {#each d.configs as c (c)}
          <button class="cfg" onclick={() => onOpenConfig(c)}><Icon name="sliders" size={14} /> {c.replace(/^config\//, "")}</button>
        {/each}
      </section>
    {/if}
    {#if d.bundled.length}
      <section>
        <h3>{t("Enthält ({length})", { length: d.bundled.length })}</h3>
        <p class="hint">{t("Diese Bibliotheken stecken in der Datei und kommen automatisch mit.")}</p>
        <div class="chips">{#each d.bundled.slice(0, 24) as b, i (i)}<span class="chip">{b.name}{b.version ? ` ${b.version}` : ""}</span>{/each}</div>
      </section>
    {/if}

    <section>
      <h3>{t("Datei")}</h3>
      <dl>
        <dt>{t("Name")}</dt><dd class="mono">{d.fileName}</dd>
        <dt>{t("Größe")}</dt><dd>{formatBytes(d.size)}</dd>
        {#if d.modified}<dt>{t("Installiert")}</dt><dd>{date(d.modified)}</dd>{/if}
        <dt>{t("Herkunft")}</dt><dd>{origin}</dd>
        {#if d.id}<dt>{t("Mod-ID")}</dt><dd class="mono">{d.id}</dd>{/if}
        {#if d.java}<dt>{t("Java")}</dt><dd>{t("{java} oder neuer", { java: d.java })}</dd>{/if}
      </dl>
    </section>
  {:else if !error}
    <p class="hint">{t("Lese die Mod-Datei …")}</p>
  {/if}
</aside>

<style>
  /* "Ruhig" animations: slides in from the right edge. */
  :global(html[data-motion="calm"]) .inspector { animation: slide-in 0.18s ease-out; }
  @keyframes slide-in { from { transform: translateX(24px); opacity: 0; } to { transform: none; opacity: 1; } }
  /* Fixed on the right edge, below our own title bar (36px). */
  .inspector {
    position: fixed;
    top: 36px;
    right: 0;
    bottom: 0;
    width: min(420px, 100vw);
    background: var(--bg-raised);
    border-left: 1px solid var(--border);
    box-shadow: -12px 0 32px rgb(0 0 0 / 0.35);
    z-index: 40;
    overflow-y: auto;
    padding: var(--s4) var(--s5) var(--s6);
    display: flex;
    flex-direction: column;
    gap: var(--s4);
  }
  .top { display: flex; justify-content: flex-end; margin-bottom: calc(-1 * var(--s4)); }
  .head { display: flex; gap: var(--s4); align-items: center; }
  .titles { min-width: 0; }
  h2 { margin: 0; font-size: 20px; overflow-wrap: anywhere; }
  .sub { display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; color: var(--text-dim); font-size: 13px; margin-top: 2px; }
  .pill { background: var(--bg-hover); border-radius: 999px; padding: 1px var(--s2); font-size: 11px; font-weight: 600; color: var(--text-dim); }
  .pill.off { background: var(--bg-active); }
  .authors { color: var(--text-faint); font-size: 12px; margin-top: 2px; }
  .desc { margin: 0; color: var(--text-dim); line-height: 1.5; white-space: pre-line; }
  .actions { display: flex; gap: var(--s2); flex-wrap: wrap; }
  .actions .btn { height: 34px; }
  .danger-ghost:hover:not(:disabled), .danger-ghost.confirm { color: #ff8a80; border-color: rgb(239 83 80 / 0.5); }
  section { display: flex; flex-direction: column; gap: var(--s2); border-top: 1px solid var(--border); padding-top: var(--s4); }
  .notes { display: flex; flex-direction: column; gap: 4px; font-size: 13px; color: var(--text-dim); max-height: 260px; overflow: auto; padding: var(--s2) var(--s3); background: var(--bg-field); border-radius: var(--radius-sm); }
  .notes b { color: var(--text); margin-top: 4px; }
  .notes .li { padding-left: 14px; position: relative; }
  .notes .li::before { content: ""; position: absolute; left: 3px; top: 0.6em; width: 4px; height: 4px; border-radius: 50%; background: var(--text-faint, var(--text-dim)); }
  section.update { flex-direction: row; align-items: center; gap: var(--s2); color: var(--accent-soft); }
  h3 { margin: 0; font-size: 13px; color: var(--text-dim); font-weight: 700; }
  .hint { margin: 0; color: var(--text-faint); font-size: 12px; }
  .chips { display: flex; flex-wrap: wrap; gap: var(--s1); }
  .chip { background: var(--bg-hover); border-radius: 6px; padding: 2px var(--s2); font-size: 12px; }
  .cfg { display: flex; align-items: center; gap: var(--s2); text-align: left; padding: var(--s1) var(--s2); border-radius: var(--radius-sm); color: var(--text-dim); font-size: 13px; }
  .cfg:hover { background: var(--bg-hover); color: var(--text); }
  dl { display: grid; grid-template-columns: auto 1fr; gap: var(--s1) var(--s4); margin: 0; font-size: 13px; }
  dt { color: var(--text-faint); }
  dd { margin: 0; overflow-wrap: anywhere; }
  .mono { font-family: ui-monospace, Consolas, monospace; font-size: 12px; }
  .problem { display: flex; gap: var(--s2); align-items: center; justify-content: space-between; font-size: 13px; padding: var(--s2) var(--s3); border-radius: var(--radius-sm); }
  .problem.error { background: rgb(239 83 80 / 0.12); color: #ff8a80; }
  .problem.warn { background: rgb(245 165 36 / 0.12); color: #ffc266; }
  .problem.info { background: var(--bg-hover); color: var(--text-dim); }
  .fix { flex-shrink: 0; font-size: 12px; font-weight: 600; padding: 2px var(--s2); border-radius: 6px; background: rgb(255 255 255 / 0.08); color: var(--text); }
  .err { background: rgb(239 83 80 / 0.12); color: #ff8a80; padding: var(--s2) var(--s3); border-radius: var(--radius); }
</style>
