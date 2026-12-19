<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Build your own crosshair: shape, length, gap, thickness, color, outline, with a live preview.
  // Same limits as the Kubiq Client's crosshair module (Crosshair.java / manager.rs).
  import type { CrosshairDesign } from "$lib/api";
  import { untrack } from "svelte";
  import CrosshairPreview from "./CrosshairPreview.svelte";
  import Icon from "./Icon.svelte";

  let {
    start,
    title: startTitle = "",
    onSave,
    onClose,
  }: {
    start: CrosshairDesign;
    title?: string;
    onSave: (title: string, design: CrosshairDesign) => void;
    onClose: () => void;
  } = $props();

  let d = $state<CrosshairDesign>(untrack(() => ({ ...start })));
  let title = $state(untrack(() => startTitle));

  const STYLES: { id: CrosshairDesign["style"]; label: string }[] = [
    { id: "cross", label: "Kreuz" },
    { id: "cross_dot", label: "Kreuz + Punkt" },
    { id: "dot", label: "Punkt" },
    { id: "circle", label: "Kreis" },
    { id: "circle_dot", label: "Kreis + Punkt" },
    { id: "t", label: "T" },
  ];

  // Color: "#AARRGGBB" ↔ the picker's "#rrggbb" + an opacity slider.
  const rgb = $derived("#" + d.color.slice(3).toLowerCase());
  const alpha = $derived(Math.round((parseInt(d.color.slice(1, 3), 16) / 255) * 100));
  function setRgb(v: string) {
    d.color = "#" + d.color.slice(1, 3) + v.slice(1).toUpperCase();
  }
  function setAlpha(pct: number) {
    d.color = "#" + Math.round((pct / 100) * 255).toString(16).padStart(2, "0").toUpperCase() + d.color.slice(3);
  }
</script>

<div class="backdrop" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={t("Fadenkreuz bauen")}>
    <div class="top">
      <h2>{startTitle ? t("Fadenkreuz bearbeiten") : t("Eigenes Fadenkreuz")}</h2>
      <button class="icon-btn" aria-label={t("Schließen")} onclick={onClose}><Icon name="close" size={18} /></button>
    </div>
    <div class="body">
      <div class="preview"><CrosshairPreview design={d} size={200} /></div>
      <div class="controls">
        <label class="field"><span>{t("Name")}</span><input maxlength="40" placeholder={t("z. B. Mein PvP-Kreuz")} bind:value={title} /></label>
        <div class="field">
          <span>{t("Form")}</span>
          <div class="styles">
            {#each STYLES as s (s.id)}
              <button type="button" class:on={d.style === s.id} onclick={() => (d.style = s.id)}>{t(s.label)}</button>
            {/each}
          </div>
        </div>
        {#if d.style !== "dot"}
          <label class="slider"><span>{t("Länge")}</span><input type="range" min="1" max="20" step="1" bind:value={d.size} /><b>{d.size}</b></label>
          <label class="slider"><span>{t("Abstand")}</span><input type="range" min="0" max="10" step="1" bind:value={d.gap} /><b>{d.gap}</b></label>
        {/if}
        <label class="slider"><span>{t("Dicke")}</span><input type="range" min="1" max="4" step="1" bind:value={d.thickness} /><b>{d.thickness}</b></label>
        <div class="slider">
          <span>{t("Farbe")}</span>
          <input type="color" value={rgb} oninput={(e) => setRgb(e.currentTarget.value)} aria-label={t("Farbe")} />
          <input type="range" min="10" max="100" step="5" value={alpha} oninput={(e) => setAlpha(+e.currentTarget.value)} aria-label={t("Deckkraft")} />
          <b>{alpha} %</b>
        </div>
        <label class="check"><input type="checkbox" bind:checked={d.outline} /> {t("Dunkler Rand (gut sichtbar auf Schnee und Himmel)")}</label>
      </div>
    </div>
    <div class="actions">
      <button class="btn" onclick={onClose}>{t("Abbrechen")}</button>
      <button class="btn primary" onclick={() => onSave(title.trim() || t("Eigenes Fadenkreuz"), { ...d, size: +d.size, gap: +d.gap, thickness: +d.thickness })}>
        <Icon name="check" size={16} /> {t("Speichern")}
      </button>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; background: oklch(0.1 0.01 295 / 0.55); }
  .dialog { width: min(680px, calc(100vw - 32px)); display: flex; flex-direction: column; gap: var(--s4); padding: var(--s5); background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--depth-pop); }
  .top { display: flex; justify-content: space-between; align-items: center; }
  h2 { margin: 0; font-size: 20px; }
  .body { display: flex; gap: var(--s5); align-items: flex-start; }
  .preview { flex: none; }
  .controls { flex: 1; display: flex; flex-direction: column; gap: var(--s3); min-width: 0; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  .field > span, .slider > span { font-size: 12px; font-weight: 600; color: var(--text-dim); }
  .styles { display: flex; flex-wrap: wrap; gap: 4px; }
  .styles button { padding: 5px 10px; border-radius: 8px; font-size: 12px; font-weight: 600; color: var(--text-dim); background: var(--bg-hover); }
  .styles button.on { background: var(--selected); color: var(--selected-text); border-color: transparent; }
  .slider { display: flex; align-items: center; gap: var(--s3); }
  .slider > span { width: 58px; flex: none; }
  .slider input[type="range"] { flex: 1; accent-color: var(--accent); }
  .slider b { width: 44px; text-align: right; font-size: 13px; font-variant-numeric: tabular-nums; }
  input[type="color"] { width: 36px; height: 28px; padding: 0; border: 1px solid var(--border); border-radius: 6px; background: none; flex: none; }
  .check { display: flex; align-items: center; gap: var(--s2); font-size: 13px; color: var(--text-dim); }
  .check input { accent-color: var(--accent); }
  .actions { display: flex; justify-content: flex-end; gap: var(--s2); }
</style>
