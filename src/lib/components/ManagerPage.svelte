<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // "Manager": the player's own collection across all instances.
  // - Favoriten: modpacks, mods, resource packs and shaders starred in Entdecken (pick several,
  //   install them at once, or save them as an own pack).
  // - Packs: own packs, one click into an instance or into a new one.
  // - Fadenkreuze: ready-made designs, one click puts them into the Kubiq Client.
  // - Skins: own skin library, one click puts a skin on the Microsoft account.
  import {
    applyCrosshair,
    applySkin,
    deleteSkin,
    getAccount,
    getSkin,
    importSkins,
    installModpackVersion,
    listSkins,
    projectVersions,
    saveCurrentSkin,
    updateSkin,
    type AccountInfo,
    type Favorite,
    type Instance,
    type SkinEntry,
  } from "$lib/api";
  import { CROSSHAIRS } from "$lib/crosshairs";
  import { copyCode, KIND_LETTER } from "$lib/share";
  import { toggle } from "$lib/favorites.svelte";
  import { saveSkinFile, type CrosshairDesign, type ContentKind } from "$lib/api";
  import CrosshairEditor from "./CrosshairEditor.svelte";
  import ImportCodeDialog from "./ImportCodeDialog.svelte";
  import { favorites, loadFavorites, loadPacks, packs, removePack, storePack } from "$lib/favorites.svelte";
  import FavoriteList from "./FavoriteList.svelte";
  import PackDialog from "./PackDialog.svelte";
  import type { Collection } from "$lib/api";
  import { toast } from "$lib/toast.svelte";
  import CrosshairPreview from "./CrosshairPreview.svelte";
  import EmptyState from "./EmptyState.svelte";
  import FavStar from "./FavStar.svelte";
  import Icon from "./Icon.svelte";
  import { confetti } from "$lib/confetti";
  import ModIcon from "./ModIcon.svelte";
  import SkinPreview from "./SkinPreview.svelte";

  let {
    instances,
    onInstancesChanged,
    onOpenInstance,
  }: {
    instances: Instance[];
    onInstancesChanged: () => Promise<void>;
    onOpenInstance: (i: Instance) => void;
  } = $props();

  let tab = $state<"favs" | "packs" | "crosshair" | "skins">("favs");
  loadFavorites();
  loadPacks();

  // ───── Own packs ─────
  let using = $state<Collection | null>(null);
  let editing = $state<string | null>(null);
  let confirmPackDelete = $state<string | null>(null);
  async function dropItem(p: Collection, f: Favorite) {
    await storePack({ ...p, items: p.items.filter((x) => !(x.kind === f.kind && x.id === f.id)) });
  }
  async function rename(p: Collection, name: string) {
    if (name.trim() && name.trim() !== p.name) await storePack({ ...p, name });
  }
  const KIND_SHORT: Record<string, string> = { mod: "Mod", resourcepack: "Ressourcenpaket", shader: "Shader" };

  // ───── Favoriten ─────
  let installingPack = $state<string | null>(null);

  async function installPack(f: Favorite) {
    installingPack = f.id;
    try {
      const list = await projectVersions(f.id);
      const pick = list.find((v) => v.version_type === "release") ?? list[0];
      if (!pick) throw new Error(t("Keine Version gefunden."));
      const inst = await installModpackVersion(pick.id);
      await onInstancesChanged();
      toast(t("„{name}“ ist als neue Instanz da.", { name: inst.name }), "ok", { label: t("Öffnen"), run: () => onOpenInstance(inst) });
      confetti(); // big moment: a whole modpack is ready
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      installingPack = null;
    }
  }

  // ───── Fadenkreuze ─────
  // Favorite designs first, then the rest in their usual order.
  const crosshairs = $derived(
    [...CROSSHAIRS].sort(
      (a, b) =>
        Number(favorites.list.some((f) => f.kind === "crosshair" && f.id === b.id)) -
        Number(favorites.list.some((f) => f.kind === "crosshair" && f.id === a.id)),
    ),
  );
  // Own designs: crosshair favorites that aren't one of the ready-made ones (built here or
  // from a friend's code). They live in favorites.json with their design.
  const own = $derived(
    favorites.list
      .filter((f) => f.kind === "crosshair" && f.design && !CROSSHAIRS.some((c) => c.id === f.id))
      .map((f) => ({ id: f.id, title: f.title, design: f.design as CrosshairDesign })),
  );
  // Editor: null = closed; base = design to start from; editId = own design being changed.
  let editor = $state<{ base: CrosshairDesign; title: string; editId: string | null } | null>(null);
  async function saveOwn(title: string, design: CrosshairDesign) {
    const old = editor?.editId ? own.find((o) => o.id === editor?.editId) : null;
    if (old) await toggle({ kind: "crosshair", id: old.id, title: old.title, design: old.design }); // remove old version
    await toggle({ kind: "crosshair", id: old?.id ?? "own-" + Date.now().toString(36), title, design });
    editor = null;
    toast(t("„{title}“ gespeichert.", { title }));
  }
  async function deleteOwn(c: { id: string; title: string; design: CrosshairDesign }) {
    await toggle({ kind: "crosshair", id: c.id, title: c.title, design: c.design });
  }

  // ───── Sharing ─────
  let importing = $state(false);
  async function share(what: Parameters<typeof copyCode>[0], label: string) {
    try {
      const code = await copyCode(what);
      toast(t("Code für {label} kopiert ({length} Zeichen). Einfach Freunden schicken: Manager → Code einfügen.", { label, length: code.length }));
    } catch (e) {
      toast(String(e), "bad");
    }
  }
  function sharePack(p: Collection) {
    share({ t: "p", n: p.name, i: p.items.map((f) => `${KIND_LETTER[f.kind as ContentKind]}:${f.id}`) }, `„${p.name}“`);
  }
  function shareSkin(sk: SkinEntry) {
    share({ t: "s", n: sk.name, v: sk.variant, d: sk.image.split(",")[1] ?? "" }, `„${sk.name}“`);
  }
  async function skinFile(sk: SkinEntry) {
    try {
      const path = await saveSkinFile(sk.id);
      if (path) toast(t("Gespeichert: {path}", { path }));
    } catch (e) {
      toast(String(e), "bad");
    }
  }

  let usedCrosshair = $state<string | null>(null);
  async function useCrosshair(c: { id: string; title: string; design: CrosshairDesign }) {
    try {
      await applyCrosshair(c.design);
      usedCrosshair = c.id;
      toast(t("Fadenkreuz „{title}“ ist im Kubiq Client. Feinschliff im Spiel: Rechts-Shift → Fadenkreuz.", { title: c.title }));
    } catch (e) {
      toast(String(e), "bad");
    }
  }

  // ───── Skins ─────
  let account = $state<AccountInfo | null>(null);
  let currentSkin = $state<string | null>(null);
  getAccount()
    .then((a) => {
      account = a;
      if (a) getSkin(a.uuid).then((s) => (currentSkin = s)).catch(() => {});
    })
    .catch(() => {});
  let skins = $state<SkinEntry[] | null>(null);
  const reloadSkins = () => listSkins().then((l) => (skins = l)).catch((e) => toast(String(e), "bad"));
  reloadSkins();
  const sortedSkins = $derived([...(skins ?? [])].sort((a, b) => Number(b.favorite) - Number(a.favorite)));
  let busySkin = $state<string | null>(null);

  async function addSkins() {
    try {
      const n = await importSkins();
      if (n) toast(n === 1 ? t("Skin hinzugefügt.") : t("{n} Skins hinzugefügt.", { n }));
      reloadSkins();
    } catch (e) {
      toast(String(e), "bad");
    }
  }
  async function keepCurrent() {
    try {
      await saveCurrentSkin();
      toast(t("Dein aktueller Skin ist jetzt in der Sammlung."));
      reloadSkins();
    } catch (e) {
      toast(String(e), "bad");
    }
  }
  async function wear(s: SkinEntry) {
    busySkin = s.id;
    try {
      await applySkin(s.id);
      currentSkin = s.image;
      toast(t("„{name}“ ist jetzt dein Skin. Auf Servern siehst du ihn nach dem nächsten Beitreten.", { name: s.name }));
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      busySkin = null;
    }
  }
  async function change(s: SkinEntry, c: { variant?: "classic" | "slim"; favorite?: boolean }) {
    try {
      await updateSkin(s.id, c);
      if (c.variant) s.variant = c.variant;
      if (c.favorite !== undefined) s.favorite = c.favorite;
    } catch (e) {
      toast(String(e), "bad");
    }
  }
  let confirmDelete = $state<string | null>(null);
  async function remove(s: SkinEntry) {
    try {
      await deleteSkin(s.id);
      skins = (skins ?? []).filter((x) => x.id !== s.id);
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      confirmDelete = null;
    }
  }
</script>

<header>
  <div>
    <h1>{t("Manager")}</h1>
    <p class="sub">{t("Deine Sammlung, für alle Instanzen: Favoriten, eigene Packs, Fadenkreuze und Skins.")}</p>
  </div>
  <div class="headright">
  <button class="btn small" onclick={() => (importing = true)} title={t("Fadenkreuz, Pack oder Skin von Freunden übernehmen")}><Icon name="import" size={15} /> {t("Code einfügen")}</button>
  <div class="tabs" role="tablist" aria-label={t("Bereich")}>
    <button role="tab" aria-selected={tab === "favs"} class:on={tab === "favs"} onclick={() => (tab = "favs")}><Icon name="star" size={15} /> {t("Favoriten")}</button>
    <button role="tab" aria-selected={tab === "packs"} class:on={tab === "packs"} onclick={() => (tab = "packs")}><Icon name="library" size={15} /> {t("Packs")}</button>
    <button role="tab" aria-selected={tab === "crosshair"} class:on={tab === "crosshair"} onclick={() => (tab = "crosshair")}><Icon name="crosshair" size={15} /> {t("Fadenkreuze")}</button>
    <button role="tab" aria-selected={tab === "skins"} class:on={tab === "skins"} onclick={() => (tab = "skins")}><Icon name="shirt" size={15} /> {t("Skins")}</button>
  </div>
  </div>
</header>

{#if tab === "favs"}
  <FavoriteList
    kinds={["modpack", "mod", "resourcepack", "shader"]}
    {instances}
    grouped
    emptyText={t("Klick in Entdecken auf den Stern bei einem Modpack, einer Mod, einem Ressourcenpaket oder Shader. Dann landet es hier.")}
    onModpack={installPack}
    modpackBusy={installingPack}
  />
{:else if tab === "packs"}
  {#if packs.list.length === 0}
    <EmptyState kind="box" title={t("Noch keine eigenen Packs")} text={t("Wähl unter Favoriten ein paar Mods, Ressourcenpakete oder Shader aus und klick auf „Als Pack speichern“. Dann kommt das ganze Pack hier mit einem Klick in jede Instanz.")} />
  {:else}
    <div class="packs">
      {#each packs.list as p (p.id)}
        <div class="pack">
          <div class="ptop">
            {#if editing === p.id}
              <input class="pname" value={p.name} maxlength="60" aria-label={t("Name")} onchange={(e) => rename(p, e.currentTarget.value)} />
            {:else}
              <div class="ptitle"><b>{p.name}</b><span>{p.items.length} {p.items.length === 1 ? t("Eintrag") : t("Einträge")}</span></div>
            {/if}
            <button class="icon-btn" class:on={editing === p.id} aria-label={t("Bearbeiten")} title={t("Bearbeiten")} onclick={() => (editing = editing === p.id ? null : p.id)}><Icon name={editing === p.id ? "check" : "settings"} size={16} /></button>
          </div>
          {#if editing === p.id}
            <ul class="items">
              {#each p.items as f (f.kind + f.id)}
                <li>
                  <ModIcon url={f.iconUrl ?? null} title={f.title} size={24} />
                  <span class="iname">{f.title}</span><i>{t(KIND_SHORT[f.kind])}</i>
                  <button class="x" aria-label={t("{title} entfernen", { title: f.title })} onclick={() => dropItem(p, f)}><Icon name="close" size={12} /></button>
                </li>
              {/each}
            </ul>
            <div class="prow">
              {#if confirmPackDelete === p.id}
                <button class="btn small danger" onclick={() => { removePack(p.id); confirmPackDelete = null; }}>{t("Pack wirklich löschen")}</button>
              {:else}
                <button class="btn small" onclick={() => (confirmPackDelete = p.id)}><Icon name="trash" size={14} /> {t("Pack löschen")}</button>
              {/if}
            </div>
          {:else}
            <div class="icons fade-x">
              {#each p.items.slice(0, 10) as f (f.kind + f.id)}<ModIcon url={f.iconUrl ?? null} title={f.title} size={32} />{/each}
            </div>
            <div class="pbtns">
              <button class="btn primary" disabled={!p.items.length} onclick={() => (using = p)}><Icon name="download" size={16} /> {t("Verwenden")}</button>
              <button class="icon-btn" aria-label={t("Teilen")} title={t("Code kopieren, zum Teilen")} disabled={!p.items.length} onclick={() => sharePack(p)}><Icon name="share" size={16} /></button>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
{:else if tab === "crosshair"}
  {#snippet xcard(c: { id: string; title: string; design: CrosshairDesign }, mineCard: boolean)}
    <div class="xh" class:used={usedCrosshair === c.id}>
      <CrosshairPreview design={c.design} size={112} />
      <div class="xrow">
        <b title={t(c.title)}>{t(c.title)}</b>
        <span class="xicons">
          <button class="mini" aria-label={t("Teilen")} title={t("Code kopieren, zum Teilen")} onclick={() => share({ t: "x", n: c.title, d: c.design }, `„${c.title}“`)}><Icon name="share" size={14} /></button>
          {#if mineCard}
            <button class="mini" aria-label={t("Bearbeiten")} title={t("Bearbeiten")} onclick={() => (editor = { base: c.design, title: c.title, editId: c.id })}><Icon name="sliders" size={14} /></button>
            <button class="mini" aria-label={t("Löschen")} title={t("Löschen")} onclick={() => deleteOwn(c)}><Icon name="trash" size={14} /></button>
          {:else}
            <button class="mini" aria-label={t("Anpassen")} title={t("Als Vorlage für ein eigenes nehmen")} onclick={() => (editor = { base: c.design, title: "", editId: null })}><Icon name="sliders" size={14} /></button>
            <FavStar fav={{ kind: "crosshair", id: c.id, title: c.title, design: c.design }} size={14} />
          {/if}
        </span>
      </div>
      <button class="btn small" class:primary={usedCrosshair !== c.id} onclick={() => useCrosshair(c)}>
        {#if usedCrosshair === c.id}<Icon name="check" size={14} /> {t("Aktiv")}{:else}{t("Verwenden")}{/if}
      </button>
    </div>
  {/snippet}
  <p class="note">
    {t("„Verwenden“ schickt das Fadenkreuz in den Kubiq Client, auch während du spielst. Bau dir eigene, teil sie per Code mit Freunden, oder nimm eine Vorlage als Start.")}
  </p>
  <h3>{t("Deine Fadenkreuze")}</h3>
  <div class="crosshairs">
    <button class="xh newx" onclick={() => (editor = { base: CROSSHAIRS[0].design, title: "", editId: null })}>
      <span class="plus"><Icon name="plus" size={26} /></span>
      <b>{t("Eigenes bauen")}</b>
    </button>
    {#each own as c (c.id)}{@render xcard(c, true)}{/each}
  </div>
  <h3>{t("Vorlagen")}</h3>
  <div class="crosshairs">
    {#each crosshairs as c (c.id)}{@render xcard(c, false)}{/each}
  </div>
{:else}
  <div class="skins-top">
    <div class="current">
      {#if currentSkin}<SkinPreview image={currentSkin} size={150} />{:else}<div class="noskin"><Icon name="shirt" size={28} /></div>{/if}
      <div class="ctext">
        <span class="eyebrow">{t("Gerade an")}</span>
        <b>{account ? account.name : t("Nicht angemeldet")}</b>
        <span>{account ? t("Dein Skin auf allen Servern.") : t("Melde dich in den Einstellungen an, um Skins zu wechseln.")}</span>
        <div class="cbtns">
          <button class="btn small primary" onclick={addSkins}><Icon name="plus" size={14} /> {t("Skin hinzufügen")}</button>
          {#if account && currentSkin}<button class="btn small" onclick={keepCurrent}>{t("Aktuellen sichern")}</button>{/if}
        </div>
      </div>
    </div>
  </div>

  {#if skins && skins.length === 0}
    <EmptyState kind="box" title={t("Noch keine Skins in der Sammlung")} text={t("Füge PNG-Skins (64×64) hinzu oder sichere deinen aktuellen Skin. Dann wechselst du hier mit einem Klick.")} />
  {:else}
    <div class="skins">
      {#each sortedSkins as s (s.id)}
        <div class="skin">
          <div class="stage"><SkinPreview image={s.image} variant={s.variant} size={128} /></div>
          <div class="srow">
            <b title={s.name}>{s.name}</b>
            <button class="star" class:on={s.favorite} aria-pressed={s.favorite} aria-label={t("Favorit")} onclick={() => change(s, { favorite: !s.favorite })}>
              <Icon name={s.favorite ? "star-filled" : "star"} size={16} />
            </button>
          </div>
          <div class="seg" role="radiogroup" aria-label={t("Armbreite")}>
            <button type="button" role="radio" aria-checked={s.variant === "classic"} class:on={s.variant === "classic"} onclick={() => change(s, { variant: "classic" })}>{t("Breit")}</button>
            <button type="button" role="radio" aria-checked={s.variant === "slim"} class:on={s.variant === "slim"} onclick={() => change(s, { variant: "slim" })}>{t("Schmal")}</button>
          </div>
          <div class="sbtns">
            <button class="btn small primary" disabled={!account || busySkin !== null} title={account ? "" : t("Erst anmelden")} onclick={() => wear(s)}>
              {busySkin === s.id ? t("Ziehe an …") : t("Anziehen")}
            </button>
            <button class="icon-btn" aria-label={t("Teilen")} title={t("Code kopieren, zum Teilen")} onclick={() => shareSkin(s)}><Icon name="share" size={16} /></button>
            <button class="icon-btn" aria-label={t("Als Datei speichern")} title={t("Als PNG-Datei speichern")} onclick={() => skinFile(s)}><Icon name="download" size={16} /></button>
            {#if confirmDelete === s.id}
              <button class="btn small danger" onclick={() => remove(s)}>{t("Echt löschen")}</button>
            {:else}
              <button class="icon-btn" aria-label={t("Aus Sammlung löschen")} title={t("Aus Sammlung löschen")} onclick={() => (confirmDelete = s.id)}><Icon name="trash" size={16} /></button>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}
{/if}

{#if editor}
  <CrosshairEditor start={editor.base} title={editor.title} onSave={saveOwn} onClose={() => (editor = null)} />
{/if}
{#if importing}
  <ImportCodeDialog onClose={() => (importing = false)} onDone={(t) => { importing = false; tab = t; if (t === "skins") reloadSkins(); }} />
{/if}
{#if using}
  <PackDialog pack={using} {instances} onClose={() => (using = null)} {onInstancesChanged} {onOpenInstance} />
{/if}

<style>
  header { display: flex; justify-content: space-between; align-items: flex-end; gap: var(--s4); flex-wrap: wrap; margin-bottom: var(--s5); }
  h1 { margin: 0; font-size: 30px; line-height: 1.15; font-weight: 800; letter-spacing: -0.03em; }
  .sub { margin: var(--s1) 0 0; color: var(--text-dim); }
  .headright > .btn { order: 1; }
  .tabs { display: inline-flex; gap: 2px; background: var(--bg-field); border: 1px solid var(--border); border-radius: 12px; padding: 3px; }
  /* Tabs radius 12, padding 3 → buttons 9 (concentric). */
  .tabs button { display: flex; align-items: center; gap: 6px; padding: 7px 14px; border-radius: 9px; font-weight: 600; color: var(--text-dim); }
  .tabs button.on { background: var(--selected); color: var(--selected-text); border-color: transparent; }

  .packs { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: var(--s3); }
  .pack { display: flex; flex-direction: column; gap: var(--s3); padding: 14px; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); }
  .ptop { display: flex; align-items: center; gap: var(--s2); }
  .ptitle { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .ptitle b { font-size: 16px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ptitle span { font-size: 12px; color: var(--text-dim); }
  .pname { flex: 1; min-width: 0; height: 34px; font-weight: 600; }
  .icon-btn.on { background: var(--bg-hover); color: var(--text); }
  .icons { display: flex; gap: 6px; overflow: hidden; min-height: 32px; }
  .items { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; max-height: 260px; overflow-y: auto; }
  .items li { display: flex; align-items: center; gap: var(--s2); padding: 4px 6px; border-radius: 8px; }
  .items li:hover { background: var(--bg-hover); }
  .iname { flex: 1; min-width: 0; font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .items i { font-style: normal; font-size: 11px; color: var(--text-faint); }
  .x { display: grid; place-items: center; width: 22px; height: 22px; border-radius: 50%; color: var(--text-faint); }
  .x:hover { background: var(--bg-active); color: var(--text); }
  .prow { display: flex; justify-content: flex-end; }

  .note { margin: 0 0 var(--s4); color: var(--text-dim); font-size: 13px; max-width: 720px; }
  .crosshairs { display: grid; grid-template-columns: repeat(auto-fill, minmax(176px, 1fr)); gap: var(--s3); }
  /* Card radius 14, padding 12 → preview radius 10 (rounded inside CrosshairPreview). */
  .xh { display: flex; flex-direction: column; align-items: center; gap: var(--s2); padding: 12px; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); }
  .xh.used { border-color: var(--accent); }
  .headright { display: flex; align-items: center; gap: var(--s3); flex-wrap: wrap; }
  h3 { margin: var(--s5) 0 var(--s3); font-size: 18px; }
  .newx { justify-content: center; min-height: 200px; border-style: dashed; color: var(--text-dim); box-shadow: none; background: transparent; }
  .newx:hover { color: var(--text); border-color: var(--border-strong); }
  .plus { display: grid; place-items: center; width: 56px; height: 56px; border-radius: 14px; background: var(--bg-hover); }
  .xicons { display: flex; align-items: center; }
  .mini { display: grid; place-items: center; width: 26px; height: 26px; border-radius: 7px; color: var(--text-faint); }
  .mini:hover { background: var(--bg-hover); color: var(--text); }
  .xicons :global(.star) { width: 26px; height: 26px; }
  .pbtns { display: flex; gap: var(--s2); }
  .pbtns .btn { flex: 1; }
  .xrow { display: flex; align-items: center; justify-content: space-between; width: 100%; padding-left: 4px; }
  .xrow b { font-weight: 600; font-size: 13px; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .xh .btn { width: 100%; }

  .skins-top { margin-bottom: var(--s5); }
  .current { display: flex; align-items: center; gap: var(--s5); padding: var(--s4) var(--s5); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius-lg); }
  .noskin { width: 75px; height: 150px; display: grid; place-items: center; color: var(--text-faint); background: var(--bg-hover); border-radius: 10px; }
  .ctext { display: flex; flex-direction: column; gap: 2px; }
  .eyebrow { font-size: 12px; font-weight: 600; color: var(--text-faint); }
  .ctext b { font-size: 18px; }
  .ctext > span { color: var(--text-dim); font-size: 13px; }
  .cbtns { display: flex; gap: var(--s2); margin-top: var(--s3); }
  .skins { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: var(--s3); }
  .skin { display: flex; flex-direction: column; gap: var(--s2); padding: 12px; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); }
  .stage { display: grid; place-items: center; padding: var(--s3) 0; background: var(--bg-hover); border-radius: 10px; }
  .srow { display: flex; align-items: center; justify-content: space-between; gap: var(--s2); }
  .srow b { font-weight: 600; font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .star { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 8px; color: var(--text-faint); flex: none; }
  .star:hover { background: var(--bg-hover); color: var(--text); }
  .star.on { color: var(--accent-soft); }
  .seg { display: flex; gap: 2px; background: var(--bg-field); border: 1px solid var(--border); border-radius: 9px; padding: 2px; }
  .seg button { flex: 1; padding: 4px 0; border-radius: 7px; font-size: 12px; font-weight: 600; color: var(--text-dim); }
  .seg button.on { background: var(--bg-active); color: var(--text); }
  .sbtns { display: flex; gap: var(--s2); align-items: center; }
  .sbtns .btn { flex: 1; }
</style>
