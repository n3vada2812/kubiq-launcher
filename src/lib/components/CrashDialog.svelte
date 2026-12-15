<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Shown after the game crashed: what went wrong in one sentence, which mod is probably to
  // blame (with a button to switch it off) and what to do next. Logic: src-tauri/src/crash.rs
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { toast } from "$lib/toast.svelte";
  import {
    checkMods, crashHelpReport, explainCrash, installMod, setInstanceMemory, setModEnabled, updateLoaderVersion,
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
  let fixes = $state<ModFix[]>([]);
  let fixing = $state(false);
  let fixed = $state(false);
  let memoryDone = $state(false);

  async function loadFixes() {
    const reports = await checkMods(instance.id);
    const seen = new Set<string>();
    const list: ModFix[] = [];
    for (const r of reports)
      for (const p of r.problems)
        if (p.level === "error" && p.fix) {
          const key = `${p.fix.action}:${p.fix.target}`;
          if (!seen.has(key)) {
            seen.add(key);
            list.push(p.fix);
          }
        }
    fixes = list;
  }
  // Vanilla has no mods to check. A failed check just means no repair buttons.
  // svelte-ignore state_referenced_locally
  if (instance.loader !== "vanilla") loadFixes().catch(() => {});

  async function apply(fix: ModFix) {
    if (fix.action === "install") await installMod(instance.id, fix.target);
    else if (fix.action === "loader") await updateLoaderVersion(instance.id);
    else await setModEnabled(instance.id, fix.target, true);
  }

  // One after another (installs could pull in the same dependency), then check again:
  // a fix can reveal the next problem, which then shows up as a new button.
  async function fixAll() {
    fixing = true;
    error = "";
    try {
      for (const f of fixes) await apply(f);
      await onChanged?.();
      await loadFixes();
      fixed = fixes.length === 0;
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

    {#if error}
      <div class="err-banner">{error}</div>
    {:else if !info}
      <p class="dim">{t("Lese den Crash-Report …")}</p>
    {:else}
      <p class="summary">{info.summary}</p>

      {#if fixes.length || fixed}
        <div class="repair">
          {#if fixed}
            <span class="done"><Icon name="check" size={16} /> {t("Repariert. Probier's nochmal.")}</span>
          {:else}
            <div class="label">{t("Kubiq kann das reparieren")}</div>
            <ul>
              {#each fixes as f (f.action + f.target)}<li>{f.label}</li>{/each}
            </ul>
            <button class="btn primary" disabled={fixing} onclick={fixAll}>
              <Icon name="check" size={16} /> {fixing ? t("Repariere …") : t("Alles reparieren")}
            </button>
          {/if}
        </div>
      {/if}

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
      {#if info.culprits.length && !fixes.length && !fixed}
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
        <ul class="hints">
          {#each info.hints as h (h)}<li>{h}</li>{/each}
        </ul>
      {/if}
    {/if}

    <div class="buttons">
      {#if info?.reportFile}
        {@const file = info.reportFile}
        <button class="btn" onclick={() => revealItemInDir(file)}><Icon name="folder" size={16} /> {t("Crash-Report")}</button>
      {/if}
      <button class="btn" onclick={onShowLog}><Icon name="log" size={16} /> {t("Log")}</button>
      <button class="btn" disabled={copying || !info} title={t("Kopiert einen Bericht ohne deinen Namen, zum Einfügen in Discord")} onclick={copyHelp}><Icon name="share" size={16} /> {t("Hilfe holen")}</button>
      <button class="btn" class:primary={!fixes.length} onclick={onClose}>{t("Schließen")}</button>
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
  .repair ul { margin: 0; padding-left: var(--s5); font-size: 13px; color: var(--text-dim); }
  .label { font-size: 12px; font-weight: 600; color: var(--text-faint); text-transform: uppercase; letter-spacing: 0.04em; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: var(--s3); }
  .name { font-weight: 600; }
  .done { display: inline-flex; align-items: center; gap: var(--s1); color: var(--text-dim); font-size: 13px; }

  .hints { margin: 0; padding-left: var(--s5); color: var(--text-dim); display: flex; flex-direction: column; gap: var(--s1); font-size: 13px; word-break: break-word; }
  .buttons { display: flex; justify-content: flex-end; gap: var(--s2); flex-wrap: wrap; }
  .err-banner { background: rgb(239 83 80 / 0.1); color: var(--danger); padding: var(--s3) var(--s4); border-radius: var(--radius); }
</style>
