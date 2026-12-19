<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Shows the game's console output. Errors are colored so crashes are easy to spot.
  import type { InstanceRun } from "$lib/game.svelte";

  let { title, run, onClose }: { title: string; run: InstanceRun | undefined; onClose: () => void } = $props();

  let box: HTMLDivElement | undefined = $state();
  let follow = $state(true);

  // Keep scrolled to the bottom while new lines arrive (unless the user scrolled up).
  $effect(() => {
    void run?.log.length;
    if (follow && box) box.scrollTop = box.scrollHeight;
  });

  function lineClass(line: string) {
    if (/\b(ERROR|FATAL|Exception|Caused by)\b/.test(line) || line.trimStart().startsWith("at ")) return "err";
    if (/\bWARN\b/.test(line)) return "warn";
    return "";
  }

  async function copy() {
    await navigator.clipboard.writeText(run?.log.join("\n") ?? "");
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Schließen")} onclick={onClose}></button>
  <div class="dialog">
    <header>
      <h2>{t("Log: {title}", { title })}</h2>
      <div class="tools">
        <label><input type="checkbox" bind:checked={follow} /> {t("Mitscrollen")}</label>
        <button class="btn" onclick={copy}>{t("Kopieren")}</button>
        <button class="btn" onclick={onClose}>{t("Schließen")}</button>
      </div>
    </header>
    {#if run?.state === "crashed"}
      <div class="banner">{t("Das Spiel ist mit Fehlercode {v} zu. Die roten Zeilen sagen dir meistens, warum.", { v: run.code ?? "?" })}</div>
    {:else if run?.state === "failed" && run.message}
      <div class="banner">{run.message}</div>
    {/if}
    <div class="log" bind:this={box}>
      {#if !run || run.log.length === 0}
        <div class="dim">{t("Hier ist noch nichts. Starte die Instanz, dann taucht das Log hier auf.")}</div>
      {:else}
        {#each run.log as line, i (i)}
          <div class={lineClass(line)}>{line}</div>
        {/each}
      {/if}
    </div>
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 50; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.6); cursor: default; }
  .dialog {
    position: relative;
    width: min(1000px, calc(100vw - 48px));
    height: min(700px, calc(100dvh - 48px));
    background: var(--bg-raised);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--s5);
    display: flex;
    flex-direction: column;
    gap: var(--s3);
  }
  header { display: flex; justify-content: space-between; align-items: center; gap: var(--s3); flex-wrap: wrap; }
  h2 { margin: 0; font-size: 18px; }
  .tools { display: flex; gap: var(--s2); align-items: center; }
  .tools label { font-size: 13px; color: var(--text-dim); display: flex; gap: 6px; align-items: center; margin-right: 6px; }
  .banner { background: var(--danger-tint); color: var(--danger); padding: var(--s3) var(--s4); border-radius: var(--radius); font-size: 14px; }
  .log {
    flex: 1;
    overflow: auto;
    background: var(--bg-field);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--s3) var(--s3);
    font-family: Consolas, "Cascadia Mono", monospace;
    font-size: 12.5px;
    line-height: 1.45;
    white-space: pre-wrap;
    word-break: break-all;
    user-select: text;
  }
  .err { color: var(--danger-text); }
  .warn { color: var(--warn); }
  .dim { color: var(--text-dim); }
</style>
