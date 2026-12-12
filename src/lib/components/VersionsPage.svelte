<script lang="ts">
  // "Versionen": every big Minecraft update as a picture card (Kubiq's own island in the update's
  // colors, drops.ts). Click a card: on the right what the update brought, a few tags, which
  // versions belong to it, and "Instanz erstellen" with that version preselected.
  import { t } from "$lib/i18n.svelte";
  import { listGameVersions, type GameVersion, type Instance } from "$lib/api";
  import { ABOUT, allDrops, sameDrop } from "$lib/drops";
  import InstanceCover from "./InstanceCover.svelte";
  import Select from "./Select.svelte";
  import Icon from "./Icon.svelte";

  let { instances, onCreate, onOpenInstance }: {
    instances: Instance[];
    onCreate: (version: string) => void;
    onOpenInstance: (i: Instance) => void;
  } = $props();

  let releases = $state<GameVersion[]>([]);
  let loadError = $state("");
  listGameVersions()
    .then((l) => (releases = l.filter((v) => v.kind === "release")))
    .catch((e) => (loadError = String(e)));

  // Only updates Mojang's list knows (hides nothing on a fresh list, guards against typos).
  const cards = $derived(
    allDrops()
      .map(({ drop }) => ({ drop, versions: releases.filter((v) => sameDrop(v.id, drop)).map((v) => v.id) }))
      .filter((c) => c.versions.length),
  );

  let pickedName = $state<string | null>(null);
  const picked = $derived(cards.find((c) => c.drop.name === pickedName) ?? cards[0]);
  let version = $state("");
  // Newest version of the update when another card is picked; the modding favourite if it has one.
  $effect(() => {
    if (!picked) return;
    const about = ABOUT[picked.drop.name];
    version = about?.modded && picked.versions.includes(about.modded) ? about.modded : picked.versions[0];
  });

  const about = $derived(picked ? ABOUT[picked.drop.name] : undefined);
  const own = $derived(picked ? instances.filter((i) => !i.managed && sameDrop(i.gameVersion, picked.drop)) : []);
  const year = (id: string) => releases.find((v) => v.id === id)?.releaseTime.slice(0, 4) ?? "";
</script>

<header>
  <h1>{t("Versionen")}</h1>
  <p class="sub">{t("Jedes große Minecraft-Update auf einen Blick. Such dir eins aus und erstell eine Instanz damit.")}</p>
</header>

{#if loadError}<div class="error">{loadError}</div>{/if}

<div class="layout">
  <div class="grid">
    {#each cards as c (c.drop.name)}
      <button class="card" class:active={picked?.drop.name === c.drop.name} onclick={() => (pickedName = c.drop.name)}>
        <span class="art"><InstanceCover name={c.drop.name} height="100%" variant="tile" gameVersion={c.versions[0]} /></span>
        <span class="label">
          <b>{c.drop.name}</b>
          <span>{c.versions.length > 1 ? `${c.versions[c.versions.length - 1]} – ${c.versions[0]}` : c.versions[0]}</span>
        </span>
      </button>
    {/each}
  </div>

  {#if picked}
    <aside class="side">
      <div class="side-art"><InstanceCover name={picked.drop.name} height="100%" variant="banner" gameVersion={picked.versions[0]} /></div>
      <h2>{picked.drop.name}</h2>
      <p class="year">Minecraft {picked.versions[picked.versions.length - 1]} · {year(picked.versions[picked.versions.length - 1])}</p>
      {#if about}
        <p class="text">{t(about.text)}</p>
        <div class="tags">
          {#each about.tags as tag (tag)}<span class="tag">{t(tag)}</span>{/each}
        </div>
        {#if about.modded}
          <p class="modded"><Icon name="cube" size={15} /> {t("Beliebt für Mods: {version}", { version: about.modded })}</p>
        {/if}
      {/if}
      <span class="field-label">{t("Version")}</span>
      <Select bind:value={version} options={picked.versions.map((v) => ({ value: v, label: v }))} label={t("Version")} full />
      <button class="btn primary create" onclick={() => onCreate(version)}><Icon name="plus" size={16} /> {t("Instanz mit {version} erstellen", { version })}</button>
      {#if own.length}
        <span class="field-label">{t("Deine Instanzen mit diesem Update")}</span>
        {#each own as i (i.id)}
          <button class="own" onclick={() => onOpenInstance(i)}><span>{i.name}</span><span class="dim">{i.gameVersion}</span></button>
        {/each}
      {/if}
    </aside>
  {/if}
</div>

<style>
  header { margin-bottom: var(--s5); }
  h1 { margin: 0; }
  .sub { margin: var(--s1) 0 0; color: var(--text-dim); }
  .error { color: var(--danger); margin-bottom: var(--s3); }
  .layout { display: grid; grid-template-columns: 1fr 320px; gap: var(--s5); align-items: start; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: var(--s3); }
  .card { display: flex; flex-direction: column; padding: 0; border-radius: var(--radius); overflow: hidden; background: var(--bg-card); border: 1px solid var(--border); box-shadow: var(--depth); text-align: left; color: inherit; cursor: pointer; }
  .card:hover { border-color: var(--border-strong); }
  .card.active { outline: 2px solid var(--accent); outline-offset: -1px; }
  .art { position: relative; height: 110px; display: block; }
  .label { display: flex; flex-direction: column; padding: var(--s2) var(--s3) var(--s3); min-width: 0; }
  .label b { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .label span { font-size: 12px; color: var(--text-faint); }
  .side { position: sticky; top: 0; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--depth); padding: var(--s4); display: flex; flex-direction: column; }
  .side-art { height: 130px; border-radius: var(--radius-sm); overflow: hidden; margin-bottom: var(--s3); }
  h2 { margin: 0; font-size: 20px; }
  .year { margin: 2px 0 var(--s3); color: var(--text-faint); font-size: 13px; }
  .text { margin: 0 0 var(--s3); color: var(--text-dim); font-size: 14px; }
  .tags { display: flex; flex-wrap: wrap; gap: var(--s1); margin-bottom: var(--s3); }
  .tag { background: var(--bg-hover); padding: 2px var(--s2); border-radius: var(--radius-sm); font-size: 12px; color: var(--text-dim); }
  .modded { display: flex; align-items: center; gap: var(--s2); margin: 0 0 var(--s3); font-size: 13px; color: var(--text-dim); }
  .field-label { font-size: 12px; color: var(--text-faint); margin: var(--s2) 0 var(--s1); }
  .create { margin-top: var(--s3); justify-content: center; }
  .own { display: flex; justify-content: space-between; padding: 6px var(--s2); border-radius: var(--radius-sm); background: none; border: none; color: inherit; cursor: pointer; font-size: 14px; }
  .own:hover { background: var(--bg-hover); }
  .dim { color: var(--text-faint); }
  @media (max-width: 1000px) { .layout { grid-template-columns: 1fr; } .side { position: static; } }
</style>
