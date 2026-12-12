<script lang="ts">
  // Tab "Screenshots": the pictures from F2 in this instance, newest first. Pictures are
  // loaded one by one only when they scroll into view (a folder can hold hundreds of 4 MB PNGs).
  // Click = big view; there: open in the Windows photo viewer, show in folder, use as cover.
  import { t } from "$lib/i18n.svelte";
  import { getScreenshot, listScreenshots, openScreenshot, openScreenshotsFolder, screenshotAsCover, timeAgo, type Instance, type Shot } from "$lib/api";
  import { forgetCover } from "$lib/covers";
  import { toast } from "$lib/toast.svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import EmptyState from "./EmptyState.svelte";
  import Icon from "./Icon.svelte";

  let { instance }: { instance: Instance } = $props();

  let shots = $state<Shot[]>([]);
  let loaded = $state(false);
  let shown = $state(24);
  let urls = $state<Record<string, string>>({});
  let open = $state<Shot | null>(null);

  $effect(() => {
    const id = instance.id;
    loaded = false;
    urls = {};
    listScreenshots(id).then((l) => (shots = l)).catch((e) => toast(String(e), "bad")).finally(() => (loaded = true));
  });

  /** Svelte action: loads the picture once the tile comes near the visible area. */
  function lazy(node: HTMLElement, file: string) {
    const io = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting) || urls[file]) return;
      io.disconnect();
      getScreenshot(instance.id, file).then((u) => (urls[file] = u)).catch(() => {});
    }, { rootMargin: "300px" });
    io.observe(node);
    return { destroy: () => io.disconnect() };
  }

  async function asCover(s: Shot) {
    try {
      await screenshotAsCover(instance.id, s.file);
      forgetCover(instance.id);
      toast(t("Neues Bild für „{name}“.", { name: instance.name }));
    } catch (e) {
      toast(String(e), "bad");
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (open = null)} />

<div class="bar">
  <span class="count">{shots.length === 1 ? t("1 Screenshot") : t("{n} Screenshots", { n: shots.length })}</span>
  <button class="btn small" onclick={() => openScreenshotsFolder(instance.id).catch((e) => toast(String(e), "bad"))}><Icon name="folder" size={15} /> {t("Ordner öffnen")}</button>
</div>

{#if loaded && !shots.length}
  <EmptyState kind="box" title={t("Noch keine Screenshots")} text={t("Drück im Spiel F2. Die Bilder erscheinen dann hier.")} />
{:else}
  <div class="grid stagger">
    {#each shots.slice(0, shown) as s (s.file)}
      <button class="shot" use:lazy={s.file} onclick={() => (open = s)} title={s.file}>
        {#if urls[s.file]}<img src={urls[s.file]} alt="" />{:else}<span class="ph"></span>{/if}
        <span class="when">{timeAgo(s.taken, "")}</span>
      </button>
    {/each}
  </div>
  {#if shown < shots.length}
    <div class="more"><button class="btn" onclick={() => (shown += 24)}>{t("Mehr zeigen")}</button></div>
  {/if}
{/if}

{#if open}
  {@const s = open}
  <div class="overlay">
    <button class="backdrop" aria-label={t("Schließen")} onclick={() => (open = null)}></button>
    <figure class="dialog">
      {#if urls[s.file]}<img src={urls[s.file]} alt={s.file} />{/if}
      <figcaption>
        <span class="name">{s.file}</span>
        <button class="btn small" onclick={() => openScreenshot(instance.id, s.file).catch((e) => toast(String(e), "bad"))}><Icon name="share" size={14} /> {t("Öffnen")}</button>
        <button class="btn small" onclick={() => revealItemInDir(s.path).catch((e) => toast(String(e), "bad"))}><Icon name="folder" size={14} /> {t("Im Ordner zeigen")}</button>
        <button class="btn small primary" onclick={() => asCover(s)}><Icon name="import" size={14} /> {t("Als Titelbild")}</button>
        <button class="icon-btn" aria-label={t("Schließen")} onclick={() => (open = null)}><Icon name="close" size={16} /></button>
      </figcaption>
    </figure>
  </div>
{/if}

<style>
  .bar { display: flex; align-items: center; justify-content: space-between; margin-bottom: var(--s3); min-height: 36px; }
  .count { color: var(--text-dim); font-size: 13px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: var(--s3); }
  .shot { position: relative; aspect-ratio: 16 / 9; border-radius: var(--radius); overflow: hidden; background: var(--bg-card); box-shadow: var(--depth); padding: 0; }
  .shot img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ph { position: absolute; inset: 0; background: var(--bg-hover); }
  :global(html[data-motion="calm"]) .ph { animation: ph-pulse 1.4s ease-in-out infinite; }
  @keyframes ph-pulse { 50% { opacity: 0.55; } }
  .when { position: absolute; left: 8px; bottom: 8px; font-size: 11px; padding: 2px 6px; border-radius: 6px; background: var(--caption-bg); color: var(--text); }
  .more { display: flex; justify-content: center; margin-top: var(--s4); }
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 60; padding: var(--s5); }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.75); cursor: default; }
  figure.dialog { position: relative; margin: 0; max-width: 92vw; display: flex; flex-direction: column; gap: var(--s2); background: var(--bg-raised); border: 1px solid var(--border); padding: var(--s2); }
  figure img { max-width: calc(92vw - 16px); max-height: calc(82dvh - 60px); border-radius: 12px; display: block; }
  figcaption { display: flex; align-items: center; gap: var(--s2); }
  .name { flex: 1; min-width: 0; font-size: 12px; color: var(--text-faint); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
