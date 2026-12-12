<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Shown after the game crashed: what went wrong in one sentence, which mod is probably to
  // blame (with a button to switch it off) and what to do next. Logic: src-tauri/src/crash.rs
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { toast } from "$lib/toast.svelte";
  import { crashHelpReport, explainCrash, setModEnabled, type CrashExplanation, type Instance } from "$lib/api";
  import Icon from "./Icon.svelte";

  let { instance, onClose, onShowLog }: { instance: Instance; onClose: () => void; onShowLog: () => void } = $props();

  let info = $state<CrashExplanation | null>(null);
  let error = $state("");
  let switchedOff = $state<string[]>([]);

  // svelte-ignore state_referenced_locally
  explainCrash(instance.id).then((i) => (info = i)).catch((e) => (error = String(e)));

  // "Hilfe holen": a text for Discord/forums (versions, explanation, mods, error), copied to
  // the clipboard. Name, Windows user folder and tokens are removed in Rust (crash::scrub).
  let copying = $state(false);
  async function copyHelp() {
    copying = true;
    try {
      await navigator.clipboard.writeText(await crashHelpReport(instance.id));
      toast(t("Kopiert. Füg es in Discord oder einem Forum ein, dann kann man dir helfen."), "ok");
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

      {#if info.culprits.length}
        <div class="culprits">
          <div class="label">{t("Wahrscheinlich schuld")}</div>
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
      <button class="btn primary" onclick={onClose}>{t("Schließen")}</button>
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

  .culprits { background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s3) var(--s4); display: flex; flex-direction: column; gap: var(--s2); }
  .label { font-size: 12px; font-weight: 600; color: var(--text-faint); text-transform: uppercase; letter-spacing: 0.04em; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: var(--s3); }
  .name { font-weight: 600; }
  .done { display: inline-flex; align-items: center; gap: var(--s1); color: var(--text-dim); font-size: 13px; }

  .hints { margin: 0; padding-left: var(--s5); color: var(--text-dim); display: flex; flex-direction: column; gap: var(--s1); font-size: 13px; word-break: break-word; }
  .buttons { display: flex; justify-content: flex-end; gap: var(--s2); flex-wrap: wrap; }
  .err-banner { background: rgb(239 83 80 / 0.1); color: var(--danger); padding: var(--s3) var(--s4); border-radius: var(--radius); }
</style>
