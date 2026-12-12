<script lang="ts">
  // RAM picker: slider for quick choices plus a number field for the exact value in MB
  // (like Prism Launcher). Used in the settings and per instance (Werkzeuge).
  import { t } from "$lib/i18n.svelte";

  let { value, onchange, pcMb = null, recMb = null }: {
    value: number;
    onchange: (mb: number) => void;
    /** RAM of this PC in MB: the slider ends there (at most 32 GB). */
    pcMb?: number | null;
    /** Recommendation for this PC, offered as a link. */
    recMb?: number | null;
  } = $props();

  const MIN = 512;
  const max = $derived(Math.max(4096, Math.min(pcMb ? Math.floor(pcMb / 512) * 512 : 16384, 32768)));
  // What the field shows while typing; only valid numbers are sent on.
  let typed = $state("");
  $effect(() => { typed = String(value); });
  const typedMb = $derived(Number(typed));
  const typedOk = $derived(Number.isInteger(typedMb) && typedMb >= MIN && typedMb <= 65536);
  const tooMuch = $derived(pcMb != null && value > pcMb * 0.75);

  function commit() {
    if (typedOk) onchange(typedMb);
    else typed = String(value);
  }
  const gb = (mb: number) => (mb / 1024).toLocaleString(undefined, { maximumFractionDigits: 2 });
</script>

<div class="mem">
  <input class="slider" type="range" min={MIN} max={max} step="256" value={Math.min(value, max)}
    oninput={(e) => onchange(Number(e.currentTarget.value))} aria-label={t("Arbeitsspeicher")} />
  <label class="exact" class:invalid={!typedOk}>
    <input type="number" min={MIN} max="65536" step="128" bind:value={typed}
      onchange={commit} onkeydown={(e) => { if (e.key === "Enter") commit(); }} aria-label={t("Arbeitsspeicher in MB")} />
    <span>MB</span>
  </label>
</div>
<div class="under">
  <span>{t("{v} GB", { v: gb(value) })}</span>
  {#if recMb && recMb !== value}
    <button class="link" type="button" onclick={() => onchange(recMb)}>{t("Empfehlung für deinen PC: {v} GB übernehmen", { v: gb(recMb) })}</button>
  {/if}
  {#if tooMuch}<span class="warn">{t("Mehr als drei Viertel deines RAMs: Windows und andere Programme könnten ruckeln.")}</span>{/if}
</div>

<style>
  .mem { display: flex; align-items: center; gap: var(--s3); }
  .slider { flex: 1; min-width: 0; padding: 0; accent-color: var(--accent); }
  .exact { display: inline-flex; align-items: center; gap: 6px; background: var(--bg-field); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0 10px 0 2px; flex: none; }
  .exact:focus-within { border-color: var(--accent); }
  .exact.invalid { border-color: var(--danger); }
  .exact input { width: 72px; border: 0; background: none; padding: 6px 4px 6px 8px; text-align: right; font-variant-numeric: tabular-nums; outline: none; }
  .exact span { color: var(--text-dim); font-size: 12px; }
  .under { display: flex; flex-wrap: wrap; gap: var(--s3); align-items: center; margin-top: var(--s2); font-size: 12px; color: var(--text-dim); }
  .link { color: var(--accent-soft); font-size: 12px; font-weight: 600; }
  .link:hover { text-decoration: underline; }
  .warn { color: var(--text); }
</style>
