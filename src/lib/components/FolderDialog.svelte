<script lang="ts">
  // "In Ordner …": puts one or more instances into a library folder. Folders aren't stored on
  // their own: a folder exists as long as an instance names it (instance.json `group`).
  import { t } from "$lib/i18n.svelte";
  import Icon from "./Icon.svelte";

  let { folders, current, count, onPick, onClose }: {
    /** Existing folder names. */
    folders: string[];
    /** Folder of the instance(s) right now, if they share one. */
    current: string | null;
    /** How many instances are being moved (for the title). */
    count: number;
    onPick: (folder: string | null) => void;
    onClose: () => void;
  } = $props();

  let name = $state("");
  let field = $state<HTMLInputElement>();
  $effect(() => field?.focus());

  function create(e: SubmitEvent) {
    e.preventDefault();
    const n = name.trim();
    if (n) onPick(n.slice(0, 40));
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Abbrechen")} onclick={onClose}></button>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={t("In Ordner")}>
    <h2>{count === 1 ? t("In Ordner verschieben") : t("{count} Instanzen in Ordner verschieben", { count })}</h2>
    {#if folders.length}
      <div class="list">
        {#each folders as f (f)}
          <button class="item" class:on={f === current} onclick={() => onPick(f)}>
            <Icon name="folder" size={16} /> <span>{f}</span>
            {#if f === current}<Icon name="check" size={16} />{/if}
          </button>
        {/each}
      </div>
    {/if}
    <form onsubmit={create}>
      <input bind:this={field} bind:value={name} maxlength="40" placeholder={t("Neuer Ordner, z. B. „Mit Freunden“")} />
      <button class="btn primary" type="submit" disabled={!name.trim()}>{t("Anlegen")}</button>
    </form>
    <div class="foot">
      {#if current}<button class="btn" onclick={() => onPick(null)}>{t("Aus dem Ordner nehmen")}</button>{/if}
      <span class="grow"></span>
      <button class="btn" onclick={onClose}>{t("Abbrechen")}</button>
    </div>
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; }
  .backdrop { position: absolute; inset: 0; background: var(--scrim, rgb(0 0 0 / 0.6)); border: 0; cursor: default; }
  .dialog { position: relative; width: min(420px, calc(100vw - 32px)); background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s5); display: flex; flex-direction: column; gap: var(--s3); }
  h2 { margin: 0; font-size: 18px; }
  .list { display: flex; flex-direction: column; gap: 2px; max-height: 260px; overflow: auto; }
  .item { display: flex; align-items: center; gap: var(--s2); padding: 8px 10px; border-radius: var(--radius-sm); color: var(--text-dim); text-align: left; }
  .item span { flex: 1; }
  .item:hover, .item.on { background: var(--bg-hover); color: var(--text); }
  form { display: flex; gap: var(--s2); }
  form input { flex: 1; }
  .foot { display: flex; gap: var(--s2); }
  .grow { flex: 1; }
</style>
