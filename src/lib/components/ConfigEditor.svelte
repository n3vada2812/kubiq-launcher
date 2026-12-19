<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // "Configs" tab: mod settings as switches and fields instead of text files.
  // Left: all config files (with search). Right: the settings of one file. Changes are
  // collected first (purple mark), "Speichern" writes them; "Rückgängig" steps back one
  // change at a time, also after saving. Logic for reading/writing: src-tauri/src/configs.rs
  import { listConfigs, readConfig, writeConfig, type ConfigEntry, type ConfigFile, type Instance } from "$lib/api";
  import Icon from "./Icon.svelte";
  import SearchField from "./SearchField.svelte";

  // initialPath: open this file right away (when coming from the mod inspector).
  let { instance, busy, initialPath }: { instance: Instance; busy: boolean; initialPath?: string } = $props();

  let files = $state<ConfigFile[] | null>(null);
  let fileFilter = $state("");
  let path = $state<string | null>(null);
  let entries = $state<ConfigEntry[]>([]);
  let values = $state<Record<string, string>>({}); // id → value currently in the editor
  let history = $state<{ id: string; before: string }[]>([]);
  let filter = $state("");
  let error = $state("");
  let saved = $state(false);
  let saving = $state(false);

  // svelte-ignore state_referenced_locally
  listConfigs(instance.id)
    .then((f) => {
      files = f;
      if (initialPath) open(initialPath);
    })
    .catch((e) => (error = String(e)));

  const shownFiles = $derived((files ?? []).filter((f) => f.path.toLowerCase().includes(fileFilter.trim().toLowerCase())));
  const changed = $derived(entries.filter((e) => values[e.id] !== e.value));
  const shown = $derived(
    entries.filter((e) => {
      const q = filter.trim().toLowerCase();
      return !q || e.key.toLowerCase().includes(q) || (e.comment ?? "").toLowerCase().includes(q);
    }),
  );

  async function open(p: string) {
    if (changed.length && !confirm(t("Ungespeicherte Änderungen wegwerfen?"))) return;
    error = "";
    saved = false;
    path = p;
    filter = "";
    history = [];
    try {
      entries = await readConfig(instance.id, p);
      values = Object.fromEntries(entries.map((e) => [e.id, e.value]));
    } catch (e) {
      entries = [];
      error = String(e);
    }
  }

  function set(e: ConfigEntry, v: string) {
    history = [...history, { id: e.id, before: values[e.id] }];
    values[e.id] = v;
    saved = false;
  }

  function undo() {
    const last = history.at(-1);
    if (!last) return;
    values[last.id] = last.before;
    history = history.slice(0, -1);
    saved = false;
  }

  async function save() {
    if (!path || !changed.length) return;
    saving = true;
    error = "";
    try {
      await writeConfig(instance.id, path, changed.map((e) => ({ id: e.id, value: values[e.id] })));
      // The saved values are the new "original"; history stays so it can still be undone.
      entries = entries.map((e) => ({ ...e, value: values[e.id] }));
      saved = true;
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  // "sodium-options.json" → "sodium-options", folder shown small.
  const label = (p: string) => p.split("/").pop()!.replace(/\.(toml|json|properties|cfg|txt)$/, "");
  const folder = (p: string) => p.split("/").slice(0, -1).join("/");
  const pretty = (key: string) => key.split(".").pop()!.replace(/([a-z])([A-Z])/g, "$1 $2").replace(/[_-]/g, " ");
</script>

<div class="editor">
  <aside>
    <SearchField placeholder={t("Dateien filtern …")} bind:value={fileFilter} />
    <div class="files">
      {#if files === null}
        <p class="hint">{t("Lade …")}</p>
      {:else if files.length === 0}
        <p class="hint">{t("Noch keine Configs. Die meisten Mods legen sie beim ersten Start an.")}</p>
      {/if}
      {#each shownFiles as f (f.path)}
        <button class="file" class:on={path === f.path} onclick={() => open(f.path)} title={f.path}>
          <span class="fname">{label(f.path)}</span>
          {#if folder(f.path)}<span class="folder">{folder(f.path)}</span>{/if}
        </button>
      {/each}
    </div>
  </aside>

  <div class="main">
    {#if !path}
      <div class="placeholder">
        <Icon name="sliders" size={32} />
        <p>{t("Wähle links eine Datei. Ihre Einstellungen erscheinen hier als Schalter und Felder.")}</p>
      </div>
    {:else}
      <div class="bar">
        <div class="title">
          <h3>{label(path)}</h3>
          <span class="hint">{t("{length} Einstellungen", { length: entries.length })}</span>
        </div>
        <SearchField style="width: 220px" placeholder={t("Einstellung suchen …")} bind:value={filter} />
        <button class="btn" disabled={!history.length} onclick={undo} title={t("Letzte Änderung zurück")}><Icon name="undo" size={16} /> {t("Rückgängig")}</button>
        <button class="btn primary" disabled={!changed.length || saving || busy} title={busy ? t("Erst das Spiel schließen") : ""} onclick={save}>
          {#if saved && !changed.length}<Icon name="check" size={16} /> {t("Gespeichert")}{:else}{t("Speichern{v}", { v: changed.length ? ` (${changed.length})` : "" })}{/if}
        </button>
      </div>
      {#if error}<div class="err">{error}</div>{/if}

      <div class="list">
        {#each shown as e (e.id)}
          <div class="setting" class:dirty={values[e.id] !== e.value}>
            <div class="text">
              <div class="key">{pretty(e.key)}</div>
              <div class="raw">{e.key}</div>
              {#if e.comment}<div class="comment">{e.comment}</div>{/if}
            </div>
            <div class="control">
              {#if e.kind === "bool"}
                <label class="switch">
                  <input type="checkbox" checked={values[e.id] === "true"} onchange={(ev) => set(e, ev.currentTarget.checked ? "true" : "false")} />
                  <span></span>
                </label>
              {:else if e.kind === "int" || e.kind === "float"}
                <input
                  class="num"
                  type="number"
                  step={e.kind === "int" ? 1 : "any"}
                  value={values[e.id]}
                  onchange={(ev) => set(e, ev.currentTarget.value)}
                />
              {:else}
                <input class="txt" spellcheck="false" value={values[e.id]} onchange={(ev) => set(e, ev.currentTarget.value)} />
              {/if}
            </div>
          </div>
        {:else}
          <p class="hint">{entries.length ? t("Nichts gefunden.") : t("In dieser Datei gibt es keine einfachen Einstellungen (nur Listen oder Tabellen).")}</p>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .editor { display: grid; grid-template-columns: 260px 1fr; gap: var(--s4); min-height: 480px; }
  aside { display: flex; flex-direction: column; gap: var(--s2); min-height: 0; }
  .files { display: flex; flex-direction: column; gap: 2px; max-height: 70dvh; overflow-y: auto; padding-right: var(--s1); }
  .file { text-align: left; padding: var(--s2) var(--s3); border-radius: var(--radius-sm); display: flex; flex-direction: column; color: var(--text-dim); }
  .file:hover { background: var(--bg-hover); color: var(--text); }
  .file.on { background: var(--accent-tint); color: var(--text); }
  .fname { font-weight: 600; font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .folder { font-size: 11px; color: var(--text-faint); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .main { min-width: 0; }
  .placeholder { height: 100%; min-height: 300px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: var(--s3); color: var(--text-faint); text-align: center; border: 1px dashed var(--border-strong); border-radius: var(--radius); padding: var(--s5); }
  .placeholder p { max-width: 320px; margin: 0; }
  .bar { display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; margin-bottom: var(--s3); }
  .title { flex: 1; min-width: 160px; }
  h3 { margin: 0; font-size: 18px; }
  .hint { color: var(--text-dim); font-size: 13px; margin: 0; }
  .err { background: var(--danger-tint); color: var(--danger-text); padding: var(--s2) var(--s4); border-radius: var(--radius); margin-bottom: var(--s3); }

  .list { display: flex; flex-direction: column; gap: var(--s1); }
  .setting { display: flex; gap: var(--s4); align-items: center; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s3) var(--s4); }
  /* Changed but not saved yet: purple edge. */
  .setting.dirty { border-color: var(--accent); }
  .text { flex: 1; min-width: 0; }
  .key { font-weight: 600; text-transform: capitalize; }
  .raw { font-size: 11px; color: var(--text-faint); font-family: ui-monospace, Consolas, monospace; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .comment { font-size: 12px; color: var(--text-dim); margin-top: 2px; white-space: pre-line; }
  .control { flex-shrink: 0; }
  .num { width: 110px; height: 34px; }
  .txt { width: 220px; height: 34px; }

  .switch { position: relative; display: inline-block; width: 40px; height: 22px; }
  .switch input { opacity: 0; width: 0; height: 0; }
  .switch span { position: absolute; inset: 0; background: var(--bg-active); border-radius: 11px; cursor: pointer; transition: background 0.15s; }
  .switch span::before { content: ""; position: absolute; width: 16px; height: 16px; left: 3px; top: 3px; background: #fff; border-radius: 50%; transition: transform 0.18s var(--ease-in-out), width 0.15s var(--ease-out); }
  .switch input:checked + span { background: var(--accent); }
  .switch input:checked + span::before { transform: translateX(18px); }
  /* Pressed: the knob stretches a little (when on, toward the left, right edge stays). */
  .switch:active span::before { width: 19px; }
  .switch:active input:checked + span::before { transform: translateX(15px); }
  .switch input:focus-visible + span { outline: 2px solid var(--accent-soft); outline-offset: 2px; }
</style>
