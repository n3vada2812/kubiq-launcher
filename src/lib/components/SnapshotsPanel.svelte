<script lang="ts">
  import { t, locale } from "$lib/i18n.svelte";
  // "Zeitmaschine": snapshots of the instance's mods and configs. Kubiq makes one by itself
  // before every update, removal and crash search; here you can make your own and go back.
  import {
    createSnapshot,
    deleteSnapshot,
    formatBytes,
    listSnapshots,
    restoreSnapshot,
    type Instance,
    type Snapshot,
  } from "$lib/api";
  import Icon from "./Icon.svelte";

  let { instance, busy, onRestored }: {
    instance: Instance;
    /** Game is running: restoring is not allowed then. */
    busy: boolean;
    onRestored: () => void;
  } = $props();

  let list = $state<Snapshot[] | null>(null);
  let label = $state("");
  let withWorlds = $state(false);
  let working = $state<string | null>(null); // what is running right now, shown in the button
  let confirmId = $state<number | null>(null); // snapshot waiting for a second click
  let message = $state("");
  let error = $state("");

  async function load() {
    list = await listSnapshots(instance.id).catch((e) => {
      error = String(e);
      return [];
    });
  }
  load();

  async function run(what: string, task: () => Promise<unknown>, done: string) {
    error = "";
    message = "";
    working = what;
    try {
      await task();
      message = done;
      await load();
    } catch (e) {
      error = String(e);
    } finally {
      working = null;
      confirmId = null;
    }
  }

  function when(ms: number): string {
    return new Date(ms).toLocaleString(locale(), { dateStyle: "medium", timeStyle: "short" });
  }

  // Group by day for a timeline look.
  const days = $derived.by(() => {
    const map = new Map<string, Snapshot[]>();
    for (const s of list ?? []) {
      const d = new Date(s.id).toLocaleDateString(locale(), { weekday: "long", day: "numeric", month: "long" });
      map.set(d, [...(map.get(d) ?? []), s]);
    }
    return [...map.entries()];
  });
</script>

<div class="make">
  <div class="text">
    <h3>{t("Snapshot erstellen")}</h3>
    <p class="hint">{t("Sichert Mods, Configs und Einstellungen. Vor Updates und beim Entfernen von Mods macht Kubiq das automatisch.")}</p>
  </div>
  <div class="form">
    <input placeholder={t("Name, z. B. Vor Create 6")} maxlength="60" spellcheck="false" bind:value={label} />
    <label class="check"><input type="checkbox" bind:checked={withWorlds} /> {t("Mit Welten")}</label>
    <button
      class="btn primary"
      disabled={!!working}
      onclick={() => run("make", () => createSnapshot(instance.id, label, withWorlds), t("Snapshot gespeichert.")).then(() => (label = ""))}
    >
      <Icon name="clock" size={16} /> {working === "make" ? t("Sichere …") : t("Snapshot")}
    </button>
  </div>
</div>

{#if message}<div class="note">{message}</div>{/if}
{#if error}<div class="err">{error}</div>{/if}

{#if list === null}
  <p class="hint">{t("Lade …")}</p>
{:else if list.length === 0}
  <p class="hint empty">{t("Noch keine Snapshots. Der erste entsteht automatisch beim nächsten Update.")}</p>
{:else}
  <div class="timeline">
    {#each days as [day, snaps] (day)}
      <div class="day">{day}</div>
      {#each snaps as s (s.id)}
        <div class="snap">
          <span class="node" class:auto={s.auto}></span>
          <div class="info">
            <div class="name">{s.label}{#if s.auto}<span class="tag">{t("automatisch")}</span>{/if}{#if s.withWorlds}<span class="tag">{t("mit Welten")}</span>{/if}</div>
            <div class="meta">{t("{v} · {modCount} Mods · {v2}", { v: when(s.id), modCount: s.modCount, v2: formatBytes(s.size) })}</div>
          </div>
          {#if confirmId === s.id}
            <span class="ask">{t("Aktuellen Stand ersetzen?")}</span>
            <button class="btn small" onclick={() => (confirmId = null)}>{t("Nein")}</button>
            <button
              class="btn small primary"
              disabled={!!working || busy}
              onclick={() => run("restore", () => restoreSnapshot(instance.id, s.id), t("Wiederhergestellt. Der Stand davor ist als Snapshot gesichert.")).then(onRestored)}
            >
              {working === "restore" ? t("Stelle her …") : t("Ja, zurück")}
            </button>
          {:else}
            <button class="btn small" disabled={!!working || busy} title={busy ? t("Erst das Spiel schließen") : ""} onclick={() => (confirmId = s.id)}>
              <Icon name="undo" size={16} /> {t("Zurückspringen")}
            </button>
            <button class="icon-btn" aria-label={t("Snapshot löschen")} title={t("Löschen")} disabled={!!working} onclick={() => run("del", () => deleteSnapshot(instance.id, s.id), t("Snapshot gelöscht."))}>
              <Icon name="trash" size={16} />
            </button>
          {/if}
        </div>
      {/each}
    {/each}
  </div>
{/if}

<style>
  .make { display: flex; justify-content: space-between; align-items: center; gap: var(--s4); flex-wrap: wrap; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s4); margin-bottom: var(--s4); }
  h3 { margin: 0 0 var(--s1); font-size: 16px; }
  .text { flex: 1; min-width: 240px; }
  .hint { margin: 0; color: var(--text-dim); font-size: 13px; }
  .empty { padding: var(--s5) 0; text-align: center; }
  .form { display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; }
  .form input:not([type]) { height: 36px; width: 220px; }
  .check { display: inline-flex; gap: var(--s1); align-items: center; color: var(--text-dim); font-size: 13px; white-space: nowrap; }

  .note { background: var(--accent-tint); padding: var(--s2) var(--s4); border-radius: var(--radius); margin-bottom: var(--s3); }
  .err { background: var(--danger-tint); color: var(--danger-text); padding: var(--s2) var(--s4); border-radius: var(--radius); margin-bottom: var(--s3); }

  /* A vertical line with a dot per snapshot: reads like a timeline. */
  .timeline { position: relative; padding-left: var(--s5); }
  .timeline::before { content: ""; position: absolute; left: 7px; top: 6px; bottom: 6px; width: 2px; background: var(--border); }
  .day { font-family: var(--font-display); font-weight: 700; font-size: 14px; color: var(--text-dim); margin: var(--s4) 0 var(--s2); }
  .day:first-child { margin-top: 0; }
  .snap { position: relative; display: flex; align-items: center; gap: var(--s3); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s3) var(--s4); margin-bottom: var(--s2); }
  .node { position: absolute; left: calc(-1 * var(--s5) + 2px); width: 12px; height: 12px; border-radius: 3px; background: var(--accent); box-shadow: 0 0 0 3px var(--bg); }
  .node.auto { background: var(--bg-active); border: 2px solid var(--accent-soft); }
  .info { flex: 1; min-width: 0; }
  .name { font-weight: 600; display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; }
  .tag { font-size: 11px; font-weight: 600; color: var(--text-dim); background: var(--bg-hover); padding: 1px 6px; border-radius: 4px; }
  .meta { font-size: 12px; color: var(--text-faint); }
  .ask { font-size: 13px; color: var(--text-dim); }
</style>
