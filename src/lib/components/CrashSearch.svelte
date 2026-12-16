<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Automatic crash search ("binary search"): Kubiq starts the game with only half of the
  // mods. Crash → the culprit is in that half; no crash → it's in the other half. Repeat
  // until one mod is left. ~150 mods need about 8 starts instead of guessing for hours.
  //
  // Two details make it reliable:
  // - Needs: if a mod is on for a test, everything it requires is switched on too
  //   (otherwise the game would "crash" only because e.g. Fabric API is missing).
  // - Pairs: if neither half crashes alone, two mods only crash TOGETHER. Then one half
  //   stays on while the other is searched, which finds both.
  // Before starting, Rust saves a snapshot; at the end the original mods come back.
  import { onDestroy } from "svelte";
  import {
    beginCrashSearch,
    launchInstance,
    modGraph,
    setEnabledSet,
    stopInstance,
    type GraphMod,
    type Instance,
  } from "$lib/api";
  import { runs } from "$lib/game.svelte";
  import Icon from "./Icon.svelte";

  let { instance, onClose, onChanged }: { instance: Instance; onClose: () => void; onChanged: () => void } = $props();

  type Phase = "intro" | "running" | "done" | "nocrash" | "error";
  let phase = $state<Phase>("intro");
  let graph = $state<GraphMod[]>([]);
  let original = $state<string[]>([]); // enabled jars before the search
  let suspects = $state<Set<string>>(new Set());
  let testing = $state<Set<string>>(new Set()); // enabled in the current test start
  let culprits = $state<string[]>([]);
  let step = $state(0);
  let status = $state("");
  let error = $state("");
  let cancelled = false;

  const byFile = $derived(new Map(graph.map((m) => [m.fileName, m])));
  const nameOf = (f: string) => byFile.get(f)?.name ?? f;

  // About log2(n) starts, plus a few for the pair case.
  const estimate = $derived(Math.max(1, Math.ceil(Math.log2(Math.max(2, suspects.size)))));

  /** The set plus everything it (indirectly) requires. */
  function closure(set: Iterable<string>): string[] {
    const out = new Set<string>();
    const stack = [...set];
    while (stack.length) {
      const f = stack.pop()!;
      if (out.has(f)) continue;
      out.add(f);
      for (const r of byFile.get(f)?.requires ?? []) stack.push(r);
    }
    return [...out];
  }

  /** Everything that (indirectly) needs one of these: must go off with them. */
  function dependents(of: string[]): string[] {
    const bad = new Set(of);
    let grew = true;
    while (grew) {
      grew = false;
      for (const m of graph) {
        if (!bad.has(m.fileName) && original.includes(m.fileName) && m.requires.some((r) => bad.has(r))) {
          bad.add(m.fileName);
          grew = true;
        }
      }
    }
    return [...bad].filter((f) => !of.includes(f));
  }

  const SUCCESS = /Sound engine started|OpenAL initialized|Narrator library for|Created:\s+\d+x\d+x\d+ minecraft:textures\/atlas/;
  // Mod loaders that refuse a mod set don't exit: Fabric/Quilt open their own error window,
  // Forge/NeoForge show an error screen, and the process waits for the player. For the search
  // that is a crash, so we recognise those log lines and close the game ourselves.
  const LOAD_FAILED =
    /Incompatible mods found|Incompatible mod set|Mod resolution failed|net\.fabricmc\.loader\.impl\.FormattedException|Skipping lifecycle event \S+, \d+ errors? found|Mod loading has failed|Missing or unsupported mandatory dependencies|Unsupported installed optional dependencies|Skipping early mod setup due to previous error|Failed to initialize mod containers|Found \d+ error\(s\) during startup/i;
  const MAX_WAIT_MS = 150_000; // running this long without a crash also counts as "starts"

  function sleep(ms: number) {
    return new Promise((r) => setTimeout(r, ms));
  }

  /** Starts the game with exactly `enabled` and waits: true = crashed, false = got to the menu. */
  async function crashes(set: string[]): Promise<boolean> {
    if (cancelled) throw new Error("cancelled");
    const enabled = closure(set);
    testing = new Set(enabled);
    step++;
    status = t("Start {step}: {length} von {length2} Mods an", { step, length: enabled.length, length2: original.length });
    await setEnabledSet(instance.id, enabled);
    await launchInstance(instance.id);
    const started = Date.now();
    // Until "preparing"/"running" arrives, runs[] may still show the previous start
    // (old "crashed" state, old log lines): ignore it until then.
    let seen = false;
    while (true) {
      await sleep(600);
      const run = runs[instance.id];
      if (!run) continue;
      if (!seen) {
        if (run.state === "preparing" || run.state === "running") seen = true;
        else if (Date.now() - started < 15_000) continue;
      }
      if (run.state === "crashed") return true;
      if (run.state === "failed") throw new Error(run.message ?? t("Start hat nicht geklappt"));
      if (run.state === "stopped") return false; // closed by the player: treat as "works"
      if (run.log.some((l) => LOAD_FAILED.test(l))) {
        await stopInstance(instance.id).catch(() => {});
        while (runs[instance.id]?.state === "running") await sleep(300);
        return true;
      }
      const reached = run.log.some((l) => SUCCESS.test(l));
      if (cancelled || reached || (run.state === "running" && Date.now() - started > MAX_WAIT_MS)) {
        await stopInstance(instance.id).catch(() => {});
        // Wait for the process to really be gone before switching mods again.
        while (runs[instance.id]?.state === "running") await sleep(300);
        if (cancelled) throw new Error("cancelled");
        return false;
      }
    }
  }

  async function search(list: string[], base: string[]): Promise<string[]> {
    let rest = list;
    while (rest.length > 1) {
      suspects = new Set(rest);
      const half = Math.ceil(rest.length / 2);
      const a = rest.slice(0, half);
      const b = rest.slice(half);
      if (await crashes([...base, ...a])) {
        rest = a;
      } else if (await crashes([...base, ...b])) {
        rest = b;
      } else {
        // Neither half alone: a mod from A only crashes together with one from B.
        status = t("Zwei Mods kommen nicht klar miteinander. Suche beide …");
        const x = await search(a, [...base, ...b]);
        const y = await search(b, [...base, ...x]);
        return [...x, ...y];
      }
    }
    suspects = new Set(rest);
    return rest;
  }

  async function start() {
    error = "";
    phase = "running";
    cancelled = false;
    try {
      status = t("Sichere den aktuellen Stand …");
      await beginCrashSearch(instance.id);
      graph = await modGraph(instance.id);
      original = graph.filter((m) => m.enabled).map((m) => m.fileName);
      suspects = new Set(original);
      status = t("Prüfe, ob der Crash mit allen Mods passiert …");
      if (!(await crashes(original))) {
        phase = "nocrash";
      } else {
        culprits = await search(original, []);
        phase = "done";
      }
    } catch (e) {
      if (String(e).includes("cancelled")) {
        await restoreOriginal();
        onClose();
        return;
      }
      error = String(e);
      phase = "error";
    }
    testing = new Set();
    if (phase !== "done") await restoreOriginal();
  }

  async function restoreOriginal() {
    if (original.length) await setEnabledSet(instance.id, original).catch(() => {});
    onChanged();
  }

  /** Culprits (and what needs them) off, everything else back as before. */
  async function applyFix() {
    const off = new Set([...culprits, ...dependents(culprits)]);
    await setEnabledSet(instance.id, original.filter((f) => !off.has(f)));
    onChanged();
    onClose();
  }

  async function keepAll() {
    await restoreOriginal();
    onClose();
  }

  function cancel() {
    cancelled = true;
    status = t("Breche ab, stelle die Mods wieder her …");
  }

  onDestroy(() => (cancelled = true));
</script>

<div class="overlay">
  <button class="backdrop" aria-label={t("Schließen")} disabled={phase === "running"} onclick={onClose}></button>
  <div class="dialog">
    <div class="head">
      <span class="badge"><Icon name="target" size={22} /></span>
      <div>
        <h2>{t("Crash-Suche")}</h2>
        <p class="hint">{instance.name}</p>
      </div>
    </div>

    {#if phase === "intro"}
      <p>
        {t("Kubiq startet das Spiel ein paar Mal, jedes Mal nur mit der Hälfte der Mods, und macht es wieder zu, sobald das Hauptmenü lädt. So wird der Übeltäter eingekreist.")}
      </p>
      <ul class="facts">
        <li>{t("Minecraft geht dabei ein paar Mal auf und zu. Lass es einfach machen.")}</li>
        <li>{t("Mods, die andere brauchen (z. B. Fabric API), bleiben automatisch an, wenn nötig.")}</li>
        <li>{t("Vorher wird ein Snapshot gemacht. Am Ende ist alles wieder wie vorher.")}</li>
      </ul>
      <div class="buttons">
        <button class="btn" onclick={onClose}>{t("Abbrechen")}</button>
        <button class="btn primary" onclick={start}><Icon name="target" size={16} /> {t("Suche starten")}</button>
      </div>
    {:else}
      {#if graph.length}
        <!-- One square per mod: purple = still suspect, dark = innocent, outline = on in this start. -->
        <div class="grid" aria-hidden="true">
          {#each original as f (f)}
            <span
              class="cell"
              class:suspect={suspects.has(f)}
              class:on={testing.has(f)}
              class:culprit={culprits.includes(f)}
              title={nameOf(f)}
            ></span>
          {/each}
        </div>
      {/if}

      {#if phase === "running"}
        <div class="status">
          <span class="spinner"></span>
          <div>
            <b>{status}</b>
            <div class="hint">{t("Noch {size} verdächtig · etwa {estimate} {v} übrig", { size: suspects.size, estimate, v: estimate === 1 ? t("Start") : t("Starts") })}</div>
          </div>
        </div>
        <div class="buttons"><button class="btn" onclick={cancel}>{t("Abbrechen")}</button></div>
      {:else if phase === "done"}
        <div class="result">
          <div class="label">{culprits.length === 1 ? t("Gefunden") : t("Diese Mods kommen nicht klar miteinander")}</div>
          {#each culprits as f (f)}<div class="culprit-name">{nameOf(f)}</div>{/each}
          {#if dependents(culprits).length}
            <p class="hint">{t("Diese brauchen ihn und gehen mit aus: {v}", { v: dependents(culprits).map(nameOf).join(", ") })}</p>
          {/if}
          <p class="hint">{t("{step} Starts gebraucht.", { step })}</p>
        </div>
        <div class="buttons">
          <button class="btn" onclick={keepAll}>{t("Alles lassen wie vorher")}</button>
          <button class="btn primary" onclick={applyFix}>{t("Ausschalten, Rest wie vorher")}</button>
        </div>
      {:else if phase === "nocrash"}
        <p>{t("Mit allen Mods ist das Spiel diesmal bis ins Hauptmenü gekommen. Der Crash passiert also später, zum Beispiel beim Betreten einer Welt. Die Crash-Erklärung nach dem nächsten Absturz hilft dann weiter.")}</p>
        <div class="buttons"><button class="btn primary" onclick={onClose}>{t("Okay")}</button></div>
      {:else}
        <div class="err">{error}</div>
        <p class="hint">{t("Die Mods sind wieder wie vorher. Der Snapshot „Vor der Crash-Suche“ liegt in der Zeitmaschine.")}</p>
        <div class="buttons"><button class="btn primary" onclick={onClose}>{t("Schließen")}</button></div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 60; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.6); cursor: default; }
  .dialog { position: relative; width: min(560px, calc(100vw - 32px)); max-height: calc(100dvh - 64px); overflow-y: auto; background: var(--bg-raised); border: 1px solid var(--border); padding: var(--s5); display: flex; flex-direction: column; gap: var(--s4); box-shadow: 0 20px 60px rgb(0 0 0 / 0.5); }
  .head { display: flex; gap: var(--s3); align-items: center; }
  .badge { width: 44px; height: 44px; border-radius: var(--radius); background: rgb(122 76 240 / 0.18); color: var(--accent-soft); display: grid; place-items: center; }
  h2 { margin: 0; font-size: 18px; }
  p { margin: 0; }
  .hint { color: var(--text-dim); font-size: 13px; margin: 0; }
  .facts { margin: 0; padding-left: var(--s5); color: var(--text-dim); display: flex; flex-direction: column; gap: var(--s1); }
  .buttons { display: flex; justify-content: flex-end; gap: var(--s2); }

  .grid { display: grid; grid-template-columns: repeat(auto-fill, 14px); gap: 4px; padding: var(--s3); background: var(--bg-field); border-radius: var(--radius); }
  .cell { width: 14px; height: 14px; border-radius: 3px; background: var(--bg-hover); transition: background 0.3s, outline-color 0.3s; outline: 2px solid transparent; outline-offset: -2px; }
  .cell.suspect { background: var(--accent); }
  .cell.on { outline-color: #fff; }
  .cell.culprit { background: var(--danger); outline-color: transparent; }

  .status { display: flex; gap: var(--s3); align-items: center; }
  .spinner { width: 20px; height: 20px; border-radius: 5px; border: 3px solid var(--accent); animation: turn 1.1s linear infinite; flex-shrink: 0; }
  @keyframes turn { to { transform: rotate(360deg); } }
  .result { background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s4); display: flex; flex-direction: column; gap: var(--s1); }
  .label { font-size: 12px; font-weight: 600; color: var(--text-faint); text-transform: uppercase; letter-spacing: 0.04em; }
  .culprit-name { font-family: var(--font-display); font-size: 18px; font-weight: 700; color: #ff8a80; }
  .err { background: rgb(239 83 80 / 0.12); color: #ff8a80; padding: var(--s3) var(--s4); border-radius: var(--radius); }
</style>
