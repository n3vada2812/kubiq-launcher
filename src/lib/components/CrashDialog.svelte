<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Shown after the game crashed: what went wrong in one sentence, which mod is probably to
  // blame (with a button to switch it off) and what to do next. Logic: src-tauri/src/crash.rs
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { toast } from "$lib/toast.svelte";
  import {
    applyModFix, checkMods, crashHelpReport, explainCrash, setInstanceMemory, setModEnabled,
    type CrashExplanation, type Instance, type ModFix,
  } from "$lib/api";
  import Icon from "./Icon.svelte";

  let { instance, onClose, onShowLog, onChanged }: {
    instance: Instance; onClose: () => void; onShowLog: () => void; onChanged?: () => void | Promise<void>;
  } = $props();

  let info = $state<CrashExplanation | null>(null);
  let error = $state("");
  let switchedOff = $state<string[]>([]);

  // svelte-ignore state_referenced_locally
  explainCrash(instance.id).then((i) => (info = i)).catch((e) => (error = String(e)));

  // ── Repair ──
  // The crash report says WHAT broke; the mod check (compat.rs) knows HOW to fix the usual
  // causes: a missing or too old dependency, a switched-off one, a loader that is too old.
  // We show its red problems that have a fix right here, so one click repairs the instance.
  // Two kinds: clear repairs (install / switch on / update) that "Fix everything" does in one
  // go, and choices ("these two don't go together") where the player picks which mod stays.
  type Choice = { text: string; a: ModFix; b: ModFix };
  let fixes = $state<ModFix[]>([]);
  let choices = $state<Choice[]>([]);
  let unfixable = $state(0); // red problems Kubiq has no button for
  let fixing = $state(false);
  let fixed = $state(false);
  let memoryDone = $state(false);

  async function loadFixes() {
    const reports = await checkMods(instance.id);
    const seen = new Set<string>();
    const list: ModFix[] = [];
    const pick: Choice[] = [];
    let rest = 0;
    for (const r of reports)
      for (const p of r.problems) {
        // Orange problems only when the fix switches a mod back on (always safe): a switched-off
        // library whose bundled copy in another version now breaks things (REI + Cloth Config).
        if (p.level !== "error" && !(p.level === "warn" && p.fix?.action === "enable")) continue;
        if (!p.fix) {
          rest++;
        } else if (p.alt) {
          // Both mods report the same pair (with the buttons swapped): show it once.
          const key = [p.fix.target, p.alt.target].sort().join("|");
          if (!seen.has(key)) {
            seen.add(key);
            pick.push({ text: p.text, a: p.fix, b: p.alt });
          }
        } else {
          const key = `${p.fix.action}:${p.fix.target}`;
          if (!seen.has(key)) {
            seen.add(key);
            list.push(p.fix);
          }
        }
      }
    fixes = list;
    choices = pick;
    unfixable = rest;
  }
  // Vanilla has no mods to check. A failed check just means no repair buttons.
  // svelte-ignore state_referenced_locally
  if (instance.loader !== "vanilla") loadFixes().catch(() => {});

  // Runs fixes one after another (installs could pull in the same dependency), then checks
  // again: a fix can reveal the next problem, which then shows up as a new button.
  async function run(list: ModFix[]) {
    fixing = true;
    error = "";
    try {
      for (const f of list) await applyModFix(instance.id, f);
      await onChanged?.();
      await loadFixes();
      fixed = fixes.length === 0 && choices.length === 0;
    } catch (e) {
      error = t("Reparieren hat nicht geklappt: {e}", { e: String(e) });
      await loadFixes().catch(() => {});
    } finally {
      fixing = false;
    }
  }

  async function giveMemory(mb: number) {
    try {
      await setInstanceMemory(instance.id, mb);
      memoryDone = true;
      await onChanged?.();
    } catch (e) {
      error = String(e);
    }
  }
  const gb = (mb: number) => (mb / 1024).toLocaleString(undefined, { maximumFractionDigits: 1 });

  // "Hilfe holen": a text for Discord/forums (versions, explanation, mods, error), copied to
  // the clipboard. Name, Windows user folder and tokens are removed in Rust (crash::scrub).
  let copying = $state(false);
  async function copyHelp() {
    copying = true;
    try {
      await navigator.clipboard.writeText(await crashHelpReport(instance.id));
      toast(t("Kopiert. Wirf es in Discord oder ein Forum, dann kann dir jemand helfen."), "ok");
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      copying = false;
    }
  }

  async function switchOff(fileName: string) {
    try {
      await setModEnabled(instance.id, fileName, false);
      switchedOff = [...switchedOff, fileName];
    } catch (e) {
      error = String(e);
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Schließen")} onclick={onClose}></button>
  <div class="dialog">
    <h2><span class="alert"><Icon name="alert" size={20} /></span> {t("„{name}“ ist abgestürzt", { name: instance.name })}</h2>

    <!-- A failed repair shows its error above the explanation, the other buttons stay usable. -->
    {#if error}
      <div class="err-banner">{error}</div>
    {/if}
    {#if !info}
      {#if !error}<p class="dim">{t("Lese den Crash-Report …")}</p>{/if}
    {:else}
      <p class="summary">{info.summary}</p>

      {#if fixed}
        <div class="repair">
          <span class="done"><Icon name="check" size={16} /> {t("Repariert. Probier's nochmal.")}</span>
          {#if unfixable}
            <span class="dim small">{t("Ein paar Sachen kann Kubiq nicht selbst lösen, die stehen im Mod-Check.")}</span>
          {/if}
        </div>
      {/if}

      {#if fixes.length && !fixed}
        <div class="repair">
          <div class="label">{t("Kubiq kann das reparieren")}</div>
          <ul>
            {#each fixes as f (f.action + f.target)}<li>{f.label}</li>{/each}
          </ul>
          <button class="btn primary" disabled={fixing} onclick={() => run(fixes)}>
            <Icon name="check" size={16} /> {fixing ? t("Repariere …") : t("Alles reparieren")}
          </button>
        </div>
      {/if}

      <!-- "These two don't go together": the player decides which one stays. -->
      {#each choices as c (c.a.target + c.b.target)}
        <div class="repair">
          <div class="label">{t("Such dir eine aus")}</div>
          <span class="choice-text">{c.text}</span>
          <div class="pair">
            <button class="btn" disabled={fixing} onclick={() => run([c.a])}>{c.a.label}</button>
            <button class="btn" disabled={fixing} onclick={() => run([c.b])}>{c.b.label}</button>
          </div>
        </div>
      {/each}

      {#if info.memoryFixMb}
        {@const mb = info.memoryFixMb}
        <div class="repair">
          {#if memoryDone}
            <span class="done"><Icon name="check" size={16} /> {t("Jetzt {gb} GB RAM. Probier's nochmal.", { gb: gb(mb) })}</span>
          {:else}
            <button class="btn primary" onclick={() => giveMemory(mb)}>{t("Auf {gb} GB RAM erhöhen", { gb: gb(mb) })}</button>
          {/if}
        </div>
      {/if}

      <!-- When Kubiq can repair it, "switch the mod off" would only be the wrong advice. -->
      {#if info.culprits.length && !fixes.length && !choices.length && !fixed}
        <div class="culprits">
          <div class="label">{t("Wahrscheinlich der hier")}</div>
          {#each info.culprits as c (c.fileName)}
            <div class="row">
              <span class="name">{c.name}</span>
              {#if switchedOff.includes(c.fileName)}
                <span class="done"><Icon name="check" size={16} /> {t("Ausgeschaltet")}</span>
              {:else}
                <button class="btn small" onclick={() => switchOff(c.fileName)}>{t("Ausschalten")}</button>
              {/if}
            </div>
          {/each}
          <p class="dim small">{t("Schalt den Mod testweise aus oder such nach einer neueren Version.")}</p>
        </div>
      {/if}

      {#if info.hints.length}
        {@const hasButtons = fixes.length > 0 || choices.length > 0 || fixed}
        <!-- With a repair button above, the loader's own lines only repeat it: fold them away. -->
        {#if hasButtons}
          <details class="more">
            <summary>{t("Details")}</summary>
            <ul class="hints">
              {#each info.hints as h (h)}<li>{h}</li>{/each}
            </ul>
          </details>
        {:else}
          <ul class="hints">
            {#each info.hints as h (h)}<li>{h}</li>{/each}
          </ul>
        {/if}
      {/if}
    {/if}

    <div class="buttons">
      {#if info?.reportFile}
        {@const file = info.reportFile}
        <button class="btn" onclick={() => revealItemInDir(file)}><Icon name="folder" size={16} /> {t("Crash-Report")}</button>
      {/if}
      <button class="btn" onclick={onShowLog}><Icon name="log" size={16} /> {t("Log")}</button>
      <button class="btn" disabled={copying || !info} title={t("Kopiert einen Bericht ohne deinen Namen, zum Einfügen in Discord")} onclick={copyHelp}><Icon name="share" size={16} /> {t("Hilfe holen")}</button>
      <button class="btn" class:primary={!fixes.length && !choices.length} onclick={onClose}>{t("Schließen")}</button>
    </div>
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 60; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.6); cursor: default; }
  .dialog {
    position: relative;
    width: min(560px, calc(100vw - 32px));
    max-height: calc(100dvh - 64px);
    overflow-y: auto;
    background: var(--bg-raised);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--s5);
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    box-shadow: 0 20px 60px rgb(0 0 0 / 0.5);
  }
  h2 { margin: 0; font-size: 19px; display: flex; align-items: center; gap: var(--s2); }
  .alert { color: var(--danger); display: inline-flex; }
  .summary { margin: 0; font-size: 15px; font-weight: 600; }
  .dim { color: var(--text-dim); margin: 0; }
  .dim.small { font-size: 13px; }

  .culprits { background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s3) var(--s4); display: flex; flex-direction: column; gap: var(--s2); }
  .repair { background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s3) var(--s4); display: flex; flex-direction: column; align-items: flex-start; gap: var(--s2); }
  .choice-text { font-size: 13px; }
  .more summary { cursor: pointer; font-size: 13px; color: var(--text-dim); }
  .more summary:hover { color: var(--text); }
  .more .hints { margin-top: var(--s2); }
  .pair { display: flex; gap: var(--s2); flex-wrap: wrap; }
  .repair ul { margin: 0; padding: 0; list-style: none; font-size: 13px; color: var(--text-dim); }
  .label { font-size: 12px; font-weight: 600; color: var(--text-faint); text-transform: uppercase; letter-spacing: 0.04em; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: var(--s3); }
  .name { font-weight: 600; }
  .done { display: inline-flex; align-items: center; gap: var(--s1); color: var(--text-dim); font-size: 13px; }

  .hints { margin: 0; padding: 0; list-style: none; color: var(--text-dim); display: flex; flex-direction: column; gap: var(--s1); font-size: 13px; word-break: break-word; }
  .buttons { display: flex; justify-content: flex-end; gap: var(--s2); flex-wrap: wrap; }
  .err-banner { background: rgb(239 83 80 / 0.1); color: var(--danger); padding: var(--s3) var(--s4); border-radius: var(--radius); }
</style>
