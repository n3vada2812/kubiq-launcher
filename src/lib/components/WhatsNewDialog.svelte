<script lang="ts">
  // Shown once after Kubiq updated itself: what's new in this version (from changelog.ts).
  // +page.svelte decides when (version changed since the last start).
  import { t } from "$lib/i18n.svelte";
  import Icon from "./Icon.svelte";

  let { version, items, onClose }: { version: string; items: string[]; onClose: () => void } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Schließen")} onclick={onClose}></button>
  <div class="dialog" role="dialog" aria-labelledby="wn-title">
    <h2 id="wn-title">{t("Neu in Kubiq {version}", { version })}</h2>
    <ul>
      {#each items as item (item)}
        <li><span class="ic draw-check"><Icon name="check" size={16} /></span><span>{t(item)}</span></li>
      {/each}
    </ul>
    <div class="foot"><button class="btn primary" onclick={onClose}>{t("Alles klar")}</button></div>
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 70; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.6); cursor: default; }
  .dialog {
    position: relative;
    width: min(460px, calc(100vw - 48px));
    background: var(--bg-raised);
    border: 1px solid var(--border);
    padding: var(--s5);
    display: flex;
    flex-direction: column;
    gap: var(--s4);
  }
  h2 { margin: 0; font-size: 20px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  li { display: flex; gap: var(--s3); align-items: flex-start; line-height: 1.45; }
  .ic { flex-shrink: 0; display: grid; place-items: center; width: 24px; height: 24px; border-radius: var(--radius-sm); background: var(--bg-tint); color: var(--accent-soft); }
  .foot { display: flex; justify-content: flex-end; }
</style>
