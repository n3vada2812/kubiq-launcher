<script lang="ts">
  // "Hinzufügen" for a CurseForge find without a target: pick the instance, Kubiq takes the
  // newest file that fits its Minecraft version and loader (with required dependencies).
  import { t } from "$lib/i18n.svelte";
  import { loaderLabel, type Instance } from "$lib/api";
  import Icon from "./Icon.svelte";
  import ModIcon from "./ModIcon.svelte";

  let { title, iconUrl, instances, busyId, onPick, onClose }: {
    title: string;
    iconUrl: string | null;
    /** Instances that can take it. */
    instances: Instance[];
    /** Instance being installed into right now. */
    busyId: string | null;
    onPick: (i: Instance) => void;
    onClose: () => void;
  } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && !busyId && onClose()} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Abbrechen")} onclick={() => !busyId && onClose()}></button>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={t("Instanz wählen")}>
    <div class="head">
      <ModIcon url={iconUrl} {title} size={40} />
      <div><h2>{title}</h2><span class="dim">{t("In welche Instanz?")}</span></div>
    </div>
    {#if instances.length}
      <div class="list">
        {#each instances as i (i.id)}
          <button class="item" disabled={!!busyId} onclick={() => onPick(i)}>
            <span class="name">{i.managed ? "Kubiq Client" : i.name}</span>
            <span class="dim">{loaderLabel(i.loader)} {i.gameVersion}</span>
            {#if busyId === i.id}<span class="dim">{t("Installiere …")}</span>{:else}<Icon name="plus" size={16} />{/if}
          </button>
        {/each}
      </div>
    {:else}
      <p class="dim">{t("Keine passende Instanz. Mods brauchen eine Instanz mit Mod-Loader.")}</p>
    {/if}
    <div class="foot"><button class="btn" disabled={!!busyId} onclick={onClose}>{t("Abbrechen")}</button></div>
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; }
  .backdrop { position: absolute; inset: 0; background: var(--scrim, rgb(0 0 0 / 0.6)); border: 0; cursor: default; }
  .dialog { position: relative; width: min(460px, calc(100vw - 32px)); background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s5); display: flex; flex-direction: column; gap: var(--s3); }
  .head { display: flex; gap: var(--s3); align-items: center; }
  h2 { margin: 0; font-size: 17px; }
  .dim { color: var(--text-dim); font-size: 13px; }
  .list { display: flex; flex-direction: column; gap: 2px; max-height: 320px; overflow: auto; }
  .item { display: flex; align-items: center; gap: var(--s3); padding: 9px 10px; border-radius: var(--radius-sm); text-align: left; }
  .item:hover:not(:disabled) { background: var(--bg-hover); }
  .name { flex: 1; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .foot { display: flex; justify-content: flex-end; }
</style>
