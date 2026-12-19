<script lang="ts">
  import Select from "./Select.svelte";
  import { t } from "$lib/i18n.svelte";
  // "Entdecken": search Modrinth for mods (that fit the chosen instance) or whole modpacks.
  // Clicking a card opens its detail page (ProjectView) with pictures, description and versions.
  import {
    formatCount,
    installMod,
    installModpackVersion,
    listGameVersions,
    projectVersions,
    type GameVersion,
    type VersionInfo,
    listInstalledMods,
    loaderLabel,
    searchProjects,
    curseforgeAvailable,
    curseforgeSearch,
    curseforgeInstallModpack,
    type BlockedFile,
    projectCategories,
    type Category,
    type Instance,
    type ModSort,
    type SearchHit,
  } from "$lib/api";
  import { untrack } from "svelte";
  import ModIcon from "./ModIcon.svelte";
  import Icon from "./Icon.svelte";
  import { confetti } from "$lib/confetti";
  import SearchField from "./SearchField.svelte";
  import { instanceHue } from "./InstanceCover.svelte";
  import { toast } from "$lib/toast.svelte";
  import EmptyState from "./EmptyState.svelte";
  import ProjectView from "./ProjectView.svelte";
  import AddModDialog from "./AddModDialog.svelte";
  import PickInstanceDialog from "./PickInstanceDialog.svelte";
  import { BUNDLED_IDS } from "$lib/bundled";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import FavStar from "./FavStar.svelte";
  import FavoriteList from "./FavoriteList.svelte";
  import { canTake, installOne, KIND_TEXT } from "$lib/content";
  import { listen } from "@tauri-apps/api/event";
  import { onDestroy } from "svelte";
  import { categoryLabel, headerLabel } from "$lib/categories";

  let { instances, initialId, initialQuery = null, initialMode = "modpack", onOpenInstance, onInstancesChanged }: {
    instances: Instance[];
    /** Which kind to show first (the Shader/Texturen tabs open Entdecken on their kind). */
    initialMode?: "mod" | "modpack" | "resourcepack" | "shader";
    initialId: string | null;
    /** Search text handed over from the quick search (Strg+K → "Mods suchen: …"). */
    initialQuery?: { text: string } | null;
    onOpenInstance: (i: Instance) => void;
    /** A modpack became a new instance: reload the library. */
    onInstancesChanged: () => Promise<void>;
  } = $props();

  // Mods (into an instance), modpacks (become a new instance), resource packs or shaders.
  // Results as tiles or as a compact list; remembered between visits.
  let view = $state<"grid" | "list">(localStorage.getItem("kubiq.browseView") === "list" ? "list" : "grid");
  $effect(() => localStorage.setItem("kubiq.browseView", view));
  // svelte-ignore state_referenced_locally
  let mode = $state<"mod" | "modpack" | "resourcepack" | "shader">(initialMode);
  // "Meine …": the favorites of the current kind instead of the Modrinth search.
  let mine = $state(false);
  const TAB_TITLE = { mod: "Mods", modpack: "Modpacks", resourcepack: "Ressourcenpakete", shader: "Shader" } as const;
  // Detail page that is open (Modrinth project id), null = search results.
  let openId = $state<string | null>(null);

  // Filter bar (like Prism): source, Minecraft version, loader, categories. With a target
  // instance, version (and for mods the loader) come from it and can't be changed here.
  // Where the search goes. CurseForge only when this build has its key.
  let source = $state<"modrinth" | "curseforge">("modrinth");
  let cfReady = $state(false);
  curseforgeAvailable().then((v) => (cfReady = v)).catch(() => {});
  const cf = $derived(source === "curseforge");
  // CurseForge pages for a find (there is no detail view for them inside Kubiq yet).
  const CF_PATH = { mod: "mc-mods", resourcepack: "texture-packs", shader: "shaders", modpack: "modpacks" } as const;
  function openCurseForge(hit: SearchHit) {
    openUrl(`https://www.curseforge.com/minecraft/${CF_PATH[mode]}/${encodeURIComponent(hit.slug)}`).catch((e) => toast(String(e), "bad"));
  }
  /** CurseForge find whose "Hinzufügen" asks for the instance. */
  let cfAdding = $state<SearchHit | null>(null);
  let cfBusy = $state<string | null>(null);
  async function cfInstallInto(hit: SearchHit, i: Instance) {
    if (mode === "modpack") return;
    cfBusy = i.id;
    try {
      const deps = await installOne(i, mode, hit.project_id);
      toast(t("{title} ist jetzt in „{name}“.", { title: hit.title, name: i.name }) + (deps.length ? t(" Automatisch dazu: {list}.", { list: deps.join(", ") }) : "") + (mode !== "mod" ? " " + t(KIND_TEXT[mode].enable) : ""));
      cfAdding = null;
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      cfBusy = null;
    }
  }
  let packGame = $state("");
  let packLoader = $state("");
  let picked = $state<string[]>([]);
  let allCategories = $state<Category[]>([]);
  projectCategories().then((c) => (allCategories = c)).catch(() => {});
  const HEADER_ORDER = ["categories", "features", "resolutions", "performance impact"];
  const categoryGroups = $derived.by(() => {
    const groups = new Map<string, string[]>();
    for (const c of allCategories.filter((c) => c.project_type === mode)) {
      if (!groups.has(c.header)) groups.set(c.header, []);
      groups.get(c.header)!.push(c.name);
    }
    return [...groups].sort((a, b) => HEADER_ORDER.indexOf(a[0]) - HEADER_ORDER.indexOf(b[0])).map(([h, names]) => ({ header: h, names: names.sort((x, y) => categoryLabel(x).localeCompare(categoryLabel(y))) }));
  });
  function toggleCategory(name: string) {
    picked = picked.includes(name) ? picked.filter((p) => p !== name) : [...picked, name];
  }
  // Right side panel (filters + categories): open by default, remembered.
  let filtersOpen = $state(localStorage.getItem("kubiq.browseSide") !== "closed");
  $effect(() => localStorage.setItem("kubiq.browseSide", filtersOpen ? "open" : "closed"));
  // Folded blocks of the side panel.
  let closed = $state<string[]>(JSON.parse(localStorage.getItem("kubiq.browseFolded") ?? "[]"));
  function fold(key: string, e: Event) {
    const open = (e.currentTarget as HTMLDetailsElement).open;
    closed = open ? closed.filter((k) => k !== key) : closed.includes(key) ? closed : [...closed, key];
    localStorage.setItem("kubiq.browseFolded", JSON.stringify(closed));
  }
  let gameVersions = $state<GameVersion[]>([]);
  listGameVersions().then((v) => (gameVersions = v.filter((x) => x.kind === "release"))).catch(() => {});

  // Modpack install: one at a time, progress from the importer (import-progress event).
  let packInstalling = $state<string | null>(null); // project or version id
  let packStage = $state("");
  let packDone = $state<Instance | null>(null);
  const unlisten = listen<{ stage: string; done: number; total: number }>("import-progress", ({ payload }) => {
    if (packInstalling) packStage = payload.total ? `${payload.stage} ${payload.done}/${payload.total}` : payload.stage;
  });
  onDestroy(() => unlisten.then((f) => f()));

  async function installPack(versionId: string, key: string) {
    packInstalling = key;
    packStage = t("Starte …");
    packDone = null;
    try {
      const inst = await installModpackVersion(versionId);
      await onInstancesChanged();
      packDone = inst;
      toast(t("„{name}“ ist als neue Instanz da.", { name: inst.name }), "ok", { label: t("Öffnen"), run: () => onOpenInstance(inst) });
      confetti(); // big moment: a whole modpack is ready
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      packInstalling = null;
    }
  }

  // CurseForge pack files whose author only allows downloads on CurseForge itself.
  let packBlocked = $state<{ instance: Instance; files: BlockedFile[] } | null>(null);

  /** Card/header button: newest release that fits the filters (or newest at all). */
  async function installNewestPack(projectId: string) {
    packInstalling = projectId;
    packStage = t("Suche passende Version …");
    if (projectId.startsWith("cf:")) {
      packDone = null;
      try {
        const r = await curseforgeInstallModpack(projectId, packGame || null, packLoader || null);
        await onInstancesChanged();
        packDone = r.instance;
        packBlocked = r.blocked.length ? { instance: r.instance, files: r.blocked } : null;
        toast(t("„{name}“ ist als neue Instanz da.", { name: r.instance.name }), "ok", { label: t("Öffnen"), run: () => onOpenInstance(r.instance) });
        if (!r.blocked.length) confetti();
      } catch (e) {
        toast(String(e), "bad");
      } finally {
        packInstalling = null;
      }
      return;
    }
    try {
      const list: VersionInfo[] = await projectVersions(projectId);
      const fits = list.filter((v) => (!packGame || v.game_versions.includes(packGame)) && (!packLoader || v.loaders.includes(packLoader)));
      const pick = fits.find((v) => v.version_type === "release") ?? fits[0] ?? list[0];
      if (!pick) throw new Error(t("Keine Version gefunden."));
      await installPack(pick.id, projectId);
    } catch (e) {
      packInstalling = null;
      toast(String(e), "bad");
    }
  }

  // Only instances with a mod loader can get mods; resource packs and shaders go everywhere.
  const moddable = $derived(instances.filter((i) => i.loader !== "vanilla"));
  const targets = $derived(mode === "mod" ? moddable : instances);
  // Target instance for one-click installs. Empty by default: then every mod is shown and
  // "Hinzufügen" asks where it should go. Coming from an instance page preselects it.
  let selectedId = $state(untrack(() => initialId) ?? "");
  $effect(() => {
    if (selectedId && !targets.some((i) => i.id === selectedId)) selectedId = "";
  });
  const selected = $derived(targets.find((i) => i.id === selectedId));
  let targetOpen = $state(false);
  /** Mod for the "Zu Modpack hinzufügen" dialog. */
  let adding = $state<{ id: string; title: string; iconUrl: string | null; kind: "mod" | "resourcepack" | "shader" } | null>(null);
  // Coming from an instance (or with a target chosen) you are filling that instance: modpacks
  // (which always become a new instance) don't belong there.
  $effect(() => {
    if (selected && mode === "modpack") mode = "mod";
  });

  let query = $state("");
  // A new hand-over (new object each time, so the same text twice still works) fills the box.
  $effect(() => {
    if (initialQuery) { query = initialQuery.text; mode = "mod"; mine = false; openId = null; }
  });
  let sort = $state<ModSort>("relevance");
  let hits = $state<SearchHit[]>([]);
  let total = $state(0);
  let loading = $state(true); // true from the start: no "nothing found" flash before the first search
  let error = $state("");
  let installed = $state(new Set<string>()); // Modrinth project ids already in the instance
  let status = $state<Record<string, "installing" | "done">>({});
  let request = 0;

  async function load(append: boolean) {
    const mine = ++request;
    loading = true;
    error = "";
    try {
      const offset = append ? hits.length : 0;
      const result = cf
        ? await curseforgeSearch(mode, query, gameFilter || null, loaderFilter || null, sort, offset)
        : await searchProjects(mode, query, { gameVersion: gameFilter || null, loader: loaderFilter || null, categories: picked }, sort, offset);
      if (mine !== request) return; // a newer search was started meanwhile
      hits = append ? [...hits, ...result.hits] : result.hits;
      total = result.total_hits;
    } catch (e) {
      if (mine === request) error = String(e);
    } finally {
      if (mine === request) loading = false;
    }
  }

  // The values the search really uses: the instance's when one is chosen, else the bar's.
  const gameFilter = $derived(selected ? selected.gameVersion : packGame);
  const loaderFilter = $derived(mode === "mod" && selected ? selected.loader : mode === "mod" || mode === "modpack" ? packLoader : "");
  const filterCount = $derived((cf ? 0 : picked.length) + (packGame && !selected ? 1 : 0) + (packLoader && !(mode === "mod" && selected) && (mode === "mod" || mode === "modpack") ? 1 : 0));
  function resetFilters() { picked = []; packGame = ""; packLoader = ""; }

  // Search again (with a short pause while typing) whenever tab, query, sort, filters or instance change.
  $effect(() => {
    void mode;
    void picked;
    void query;
    void sort;
    void packGame;
    void packLoader;
    void selected;
    void cf;
    loading = true; // no "nothing found" flash during the pause
    const timer = setTimeout(() => load(false), 300);
    return () => clearTimeout(timer);
  });

  // Which mods the chosen instance already has.
  $effect(() => {
    const inst = selected;
    status = {};
    installed = new Set();
    if (!inst) return;
    listInstalledMods(inst.id)
      .then((list) => (installed = new Set(list.map((m) => m.projectId).filter((p): p is string => !!p))))
      .catch(() => {});
  });

  async function install(hit: { project_id: string; title: string }) {
    if (!selected || mode === "modpack") return;
    status[hit.project_id] = "installing";
    try {
      const deps = await installOne(selected, mode, hit.project_id);
      status[hit.project_id] = "done";
      toast(t("{title} ist jetzt in „{name}“.", { title: hit.title, name: selected.name }) + (deps.length ? t(" Automatisch dazu: {list}.", { list: deps.join(", ") }) : "") + (mode !== "mod" ? " " + t(KIND_TEXT[mode].enable) : ""));
    } catch (e) {
      delete status[hit.project_id];
      toast(String(e), "bad");
    }
  }

  // Loader names are already clear from the instance; show only real categories.
  const LOADER_TAGS = new Set(["fabric", "forge", "neoforge", "quilt", "liteloader", "modloader", "rift"]);

  // Card banner color: Modrinth's project color, mixed into our dark background so white text
  // stays readable. Projects without a color get the same seeded hue as instances.
  function bannerColor(hit: SearchHit): string {
    if (hit.color == null) return `hsl(${instanceHue(hit.title)} 32% 26%)`;
    const hex = "#" + hit.color.toString(16).padStart(6, "0");
    return `color-mix(in srgb, ${hex} 55%, var(--mix-base))`;
  }
</script>

{#snippet modButton(id: string, title: string, iconUrl: string | null, small: boolean)}
  {#if selected?.managed && BUNDLED_IDS.has(id)}
    <!-- Already built into the Kubiq Client jar: a second copy would only collide. -->
    <button class="btn" class:small disabled title={t("Steckt schon im Kubiq Client.")}><Icon name="check" size={16} /> {t("Im Client")}</button>
  {:else if selected}
    {@const st = installed.has(id) ? "done" : status[id]}
    <button class="btn" class:small class:primary={!st} class:done={st === "done"} disabled={!!st} onclick={() => install({ project_id: id, title })}>
      {#if st === "installing"}{t("Installiere …")}{:else if st === "done"}<Icon name="check" size={16} /> {t("Installiert")}{:else}<Icon name="download" size={16} /> {t("Installieren")}{/if}
    </button>
  {:else}
    <!-- No target chosen: pick an instance (and version) in the dialog. -->
    <button class="btn get" class:small onclick={() => { if (mode === "modpack") return; if (id.startsWith("cf:")) cfAdding = hits.find((h) => h.project_id === id) ?? null; else adding = { id, title, iconUrl, kind: mode }; }}>
      <Icon name="plus" size={16} /> {t("Hinzufügen")}
    </button>
  {/if}
{/snippet}

{#snippet packButton(id: string, label: string, primary: boolean)}
  <button class="btn" class:primary disabled={packInstalling !== null} onclick={() => installNewestPack(id)}>
    {#if packInstalling === id}{packStage}{:else}<Icon name="download" size={16} /> {label}{/if}
  </button>
{/snippet}

{#if openId}
  <ProjectView id={openId} onBack={() => (openId = null)}>
    {#snippet action(p)}
      <FavStar fav={{ kind: mode, id: p.id, title: p.title, iconUrl: p.icon_url ?? null }} />
      {#if mode !== "modpack"}
        {@render modButton(p.id, p.title, p.icon_url ?? null, false)}
        {#if selected}<span class="dim small">{t("in {name}", { name: selected.name })}</span>{/if}
      {:else}
        {@render packButton(p.id, t("Als Instanz installieren"), true)}
        {#if packDone}<button class="btn small" onclick={() => packDone && onOpenInstance(packDone)}>{t("Instanz öffnen")}</button>{/if}
      {/if}
    {/snippet}
    {#snippet versionAction(v)}
      {#if mode === "modpack"}
        <button class="btn small" disabled={packInstalling !== null} onclick={() => installPack(v.id, v.id)}>
          {packInstalling === v.id ? packStage : t("Installieren")}
        </button>
      {/if}
    {/snippet}
  </ProjectView>
{:else}
<div class="tabsrow">
  <div class="modes" role="tablist" aria-label={t("Was suchen")}>
    {#each (["modpack", "mod", "resourcepack", "shader"] as const).filter((m) => m !== "modpack" || !selected) as m (m)}
      <button role="tab" aria-selected={mode === m} class:on={mode === m} onclick={() => { mode = m; hits = []; picked = []; }}>{t(TAB_TITLE[m])}</button>
    {/each}
  </div>
  <!-- Own favorites of the current kind; the label follows the tab (Meine Mods, Meine Shader …). -->
  <button class="mine" class:on={mine} aria-pressed={mine} onclick={() => (mine = !mine)}>
    <Icon name={mine ? "star-filled" : "star"} size={15} /> {t("Meine {v}", { v: t(TAB_TITLE[mode]) })}
  </button>
</div>

<header>
  <div>
    <h1>{mine ? t("Meine {v}", { v: t(TAB_TITLE[mode]) }) : t("{v} entdecken", { v: t(TAB_TITLE[mode]) })}</h1>
    <p class="sub">
      {cf && !mine ? t("Von CurseForge. Ein Klick auf eine Karte öffnet ihre CurseForge-Seite.") : mine ? (selected ? t("Deine Favoriten. Mehrere auswählen und auf einmal in „{name}“ installieren, oder als eigenes Pack speichern.", { name: selected.name }) : t("Deine Favoriten. Mehrere auswählen und auf einmal installieren, oder als eigenes Pack speichern.")) : mode === "shader" ? (selected ? t("Shader für Minecraft {gameVersion}. Brauchen Iris oder OptiFine.", { gameVersion: selected.gameVersion }) : t("Shader von Modrinth. Brauchen Iris oder OptiFine im Spiel.")) : mode === "resourcepack" ? (selected ? t("Texturen und Looks für Minecraft {gameVersion}.", { gameVersion: selected.gameVersion }) : t("Texturen und Looks von Modrinth. Beim Hinzufügen wählst du die Instanz.")) : mode === "mod" ? (selected ? t("Mods von Modrinth, die zu „{name}“ passen.", { name: selected.name }) : t("Mods von Modrinth. Beim Hinzufügen wählst du, in welche Instanz.")) : t("Fertige Modpacks von Modrinth. Ein Klick und es ist eine eigene Instanz.")}
    </p>
  </div>
  {#if mode !== "modpack" && targets.length}
    <!-- Install target, deliberately quiet: just a hint and the 4-block button. -->
    <div class="target">
      <span class="hint">{t("Installieren in")}</span>
      {#if selected}
        <span class="chip">
          {selected.name}
          <button class="x" aria-label={t("Kein festes Ziel")} title={t("Kein festes Ziel")} onclick={() => (selectedId = "")}><Icon name="close" size={12} /></button>
        </span>
      {/if}
      <button class="icon-btn" class:on={targetOpen} title={t("Instanz wählen")} aria-label={t("Instanz wählen")} aria-expanded={targetOpen} onclick={() => (targetOpen = !targetOpen)}><Icon name="library" size={18} /></button>
      {#if targetOpen}
        <button class="menu-backdrop" aria-label={t("Schließen")} onclick={() => (targetOpen = false)}></button>
        <div class="target-menu" role="menu">
          <button class="m-item" class:on={!selected} role="menuitem" onclick={() => { selectedId = ""; targetOpen = false; }}>
            <span class="m-text"><b>{t("Kein festes Ziel")}</b><span>{t("Alles zeigen, beim Hinzufügen auswählen")}</span></span>
          </button>
          {#each targets as i (i.id)}
            <button class="m-item" class:on={selectedId === i.id} role="menuitem" onclick={() => { selectedId = i.id; targetOpen = false; }}>
              <span class="tile sm" style="background: hsl({instanceHue(i.name)} 32% 30%)">{i.name.charAt(0).toUpperCase()}</span>
              <span class="m-text"><b>{i.name}</b><span>{t("{v} {gameVersion} · nur Passendes", { v: loaderLabel(i.loader), gameVersion: i.gameVersion })}</span></span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</header>

{#if packBlocked}
  {@const pb = packBlocked}
  <!-- Some CurseForge authors only allow downloads on their own page. Kubiq never fetches those
       another way: the player downloads them there and drops them onto the instance. -->
  <section class="blocked" aria-live="polite">
    <div class="b-head">
      <div>
        <b>{t("{n} Dateien musst du selbst laden", { n: pb.files.length })}</b>
        <p>{t("Die Autoren erlauben den Download nur auf CurseForge. Lade sie dort herunter und zieh sie auf „{name}“.", { name: pb.instance.name })}</p>
      </div>
      <button class="x" aria-label={t("Schließen")} title={t("Schließen")} onclick={() => (packBlocked = null)}><Icon name="close" size={14} /></button>
    </div>
    <ul>
      {#each pb.files as f (f.url)}
        <li><span>{f.title}</span><button class="btn small" onclick={() => openUrl(f.url).catch((e) => toast(String(e), "bad"))}>{t("Auf CurseForge öffnen")}</button></li>
      {/each}
    </ul>
  </section>
{/if}

{#if cfAdding}
  {@const hit = cfAdding}
  <PickInstanceDialog
    title={hit.title}
    iconUrl={hit.icon_url}
    instances={mode === "modpack" ? [] : targets.filter((i) => canTake(i, mode as "mod"))}
    busyId={cfBusy}
    onPick={(i) => cfInstallInto(hit, i)}
    onClose={() => (cfAdding = null)}
  />
{/if}

{#if adding}
  <AddModDialog
    project={adding}
    kind={adding.kind}
    instances={instances.filter((i) => adding && canTake(i, adding.kind))}
    onClose={() => (adding = null)}
    onInstalled={(id) => { if (id === selectedId) installed = new Set([...installed, adding?.id ?? ""]); }}
  />
{/if}

  {#if mine}
    <FavoriteList
      kinds={[mode]}
      instances={targets}
      target={selected ?? null}
      emptyText={t("Klick bei {v} auf den Stern. Dann findest du sie hier wieder.", { v: t(TAB_TITLE[mode]) })}
      onModpack={(f) => installNewestPack(f.id)}
      modpackBusy={packInstalling}
    />
  {:else}
  <div class="searchbar">
    <div class="search">
      <Icon name="search" size={20} />
      <SearchField bare style="height: 100%" placeholder={mode === "shader" ? t("Shader suchen, z. B. Complementary, BSL …") : mode === "resourcepack" ? t("Ressourcenpakete suchen, z. B. Faithful, Fresh Animations …") : mode === "mod" ? t("Mods suchen, z. B. Sodium, JEI, Create …") : t("Modpacks suchen, z. B. Fabulously Optimized, Cobblemon …")} bind:value={query} />
    </div>
    <Select bind:value={sort} height={50} label={t("Sortierung")} options={[{ value: "relevance", label: t("Relevanz") }, { value: "downloads", label: t("Downloads") }, { value: "updated", label: t("Zuletzt aktualisiert") }, { value: "newest", label: t("Neueste") }]} />
    <button class="filter-btn" class:on={filtersOpen || filterCount > 0} aria-expanded={filtersOpen} onclick={() => (filtersOpen = !filtersOpen)}>
      <Icon name="sliders" size={18} /> {t("Filter")}{#if filterCount}<span class="count">{filterCount}</span>{/if}
    </button>
    <div class="viewseg" role="group" aria-label={t("Ansicht")}>
      <button class:on={view === "grid"} aria-pressed={view === "grid"} title={t("Kacheln")} aria-label={t("Kacheln")} onclick={() => (view = "grid")}><Icon name="grid" size={17} /></button>
      <button class:on={view === "list"} aria-pressed={view === "list"} title={t("Liste")} aria-label={t("Liste")} onclick={() => (view = "list")}><Icon name="list" size={17} /></button>
    </div>
  </div>


  <div class="body" class:nocats={!filtersOpen}>
  {#if filtersOpen}
    <!-- Filters + categories on the right (owner 2026-12-12). Every block folds on its own; the
         "Filter" button folds the whole panel. Closed blocks are remembered in localStorage. -->
    <aside class="side" aria-label={t("Filter")}>
      <details open={!closed.includes("source")} ontoggle={(e) => fold("source", e)}>
        <summary>{t("Quelle")}<Icon name="chevron-down" size={14} /></summary>
        <div class="opts">
          <button class="cat" class:on={!cf} aria-pressed={!cf} onclick={() => (source = "modrinth")}><span class="box round">{#if !cf}<i></i>{/if}</span>Modrinth</button>
          <button class="cat" class:on={cf} aria-pressed={cf} disabled={!cfReady} title={!cfReady ? t("In dieser Version nicht eingerichtet.") : ""} onclick={() => (source = "curseforge")}><span class="box round">{#if cf}<i></i>{/if}</span>CurseForge</button>
        </div>
      </details>
      <details open={!closed.includes("version")} ontoggle={(e) => fold("version", e)}>
        <summary>{t("Minecraft-Version")}<Icon name="chevron-down" size={14} /></summary>
        <div class="opts">
          {#if selected}
            <span class="fixed" title={t("Kommt von der gewählten Instanz")}>{selected.gameVersion}</span>
          {:else}
            <Select small bind:value={packGame} label={t("Minecraft-Version")} options={[{ value: "", label: t("Alle Versionen") }, ...gameVersions.map((v) => ({ value: v.id, label: v.id }))]} />
          {/if}
        </div>
      </details>
      {#if mode === "mod" || mode === "modpack"}
        <details open={!closed.includes("loader")} ontoggle={(e) => fold("loader", e)}>
          <summary>{t("Loader")}<Icon name="chevron-down" size={14} /></summary>
          <div class="opts">
            {#if mode === "mod" && selected}
              <span class="fixed" title={t("Kommt von der gewählten Instanz")}>{loaderLabel(selected.loader)}</span>
            {:else}
              {#each [["", t("Alle")], ["fabric", "Fabric"], ["neoforge", "NeoForge"], ["forge", "Forge"], ["quilt", "Quilt"]] as [id, label] (id)}
                <button class="cat" class:on={packLoader === id} aria-pressed={packLoader === id} onclick={() => (packLoader = id)}><span class="box round">{#if packLoader === id}<i></i>{/if}</span>{label}</button>
              {/each}
            {/if}
          </div>
        </details>
      {/if}
      {#if !cf}
        {#each categoryGroups as g (g.header)}
          {@const n = g.names.filter((x) => picked.includes(x)).length}
          <details open={!closed.includes("cat:" + g.header)} ontoggle={(e) => fold("cat:" + g.header, e)}>
            <summary>{headerLabel(g.header)}{#if n}<span class="picked">{n}</span>{/if}<Icon name="chevron-down" size={14} /></summary>
            <div class="opts">
              {#each g.names as name (name)}
                <button class="cat" class:on={picked.includes(name)} aria-pressed={picked.includes(name)} onclick={() => toggleCategory(name)}>
                  <span class="box">{#if picked.includes(name)}<Icon name="check" size={12} />{/if}</span>{categoryLabel(name)}
                </button>
              {/each}
            </div>
          </details>
        {/each}
      {/if}
      {#if filterCount}<button class="reset" onclick={resetFilters}>{t("Filter zurücksetzen")}</button>{/if}
    </aside>
  {/if}
  <div class="main">
  {#if error}<div class="notice bad">{error}</div>{/if}

  {#if loading && hits.length === 0}
    <!-- Grey placeholder cards in the shape of the results, instead of "Suche …". -->
    <div class="results" class:list={view === "list"} aria-label={t("Suche läuft")}>
      {#each Array(6) as _, i (i)}
        <div class="card skeleton" aria-hidden="true">
          <div class="banner"></div>
          <div class="head"><span class="ico sk-ico"></span><div class="title"><i style="width: 60%"></i><i style="width: 35%"></i></div></div>
          <div class="text"><i style="width: 95%"></i><i style="width: 70%"></i></div>
        </div>
      {/each}
    </div>
  {/if}

  <div class="results stagger" class:list={view === "list"}>
    {#each hits as hit (hit.project_id)}
      <!-- Click anywhere on the card (except its button) opens the detail page. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="card" onclick={(e) => { if ((e.target as HTMLElement).closest("button")) return; if (hit.project_id.startsWith("cf:")) openCurseForge(hit); else openId = hit.project_id; }}>
        <!-- Banner: the project's title picture, or a flat tint of its own color. -->
        <div class="banner" style="background-color: {bannerColor(hit)}">
          {#if hit.featured_gallery}<img src={hit.featured_gallery} alt="" loading="lazy" />{/if}
          {#if !hit.project_id.startsWith("cf:")}<span class="fav"><FavStar fav={{ kind: mode, id: hit.project_id, title: hit.title, iconUrl: hit.icon_url, author: hit.author }} size={16} /></span>{/if}
        </div>
        <div class="head">
          <span class="ico"><ModIcon url={hit.icon_url} title={hit.title} size={view === "list" ? 44 : 64} /></span>
          <div class="title">
            <b>{hit.title}</b>
            <span class="dim">{t("von {author}", { author: hit.author })}</span>
            <span class="dl"><Icon name="download" size={14} /> {formatCount(hit.downloads)}</span>
          </div>
        </div>
        <div class="text">
        <p>{hit.description}</p>
        <div class="foot">
          <div class="tags">
            {#if mode === "mod" && BUNDLED_IDS.has(hit.project_id)}<span class="tag bundled" title={t("Steckt schon im Kubiq Client.")}>{t("Im Kubiq Client")}</span>{/if}
            {#each hit.display_categories.filter((c) => !LOADER_TAGS.has(c)).slice(0, 3) as c (c)}
              <span class="tag">{c}</span>
            {/each}
          </div>
          {#if mode !== "modpack"}
            {@render modButton(hit.project_id, hit.title, hit.icon_url, true)}
          {:else}
            <button class="btn small get" disabled={packInstalling !== null} onclick={() => installNewestPack(hit.project_id)}>
              {#if packInstalling === hit.project_id}{packStage}{:else}<Icon name="download" size={16} /> {t("Installieren")}{/if}
            </button>
          {/if}
        </div>
        </div>
      </div>
    {/each}
  </div>

  {#if loading && hits.length > 0}
    <p class="dim center">{t("Lade mehr …")}</p>
  {:else if !loading && hits.length === 0 && !error}
    <EmptyState kind="search" title={t("Keine {v} gefunden", { v: t(TAB_TITLE[mode]) })} text={t("Probier ein anderes Wort oder eine andere Sortierung.")} />
  {:else if hits.length < total}
    <div class="center"><button class="btn" onclick={() => load(true)}>{t("Mehr laden ({v} weitere)", { v: formatCount(total - hits.length) })}</button></div>
  {/if}
  </div>
  </div>
  {/if}
{/if}

<style>
  header { display: flex; justify-content: space-between; align-items: flex-end; gap: var(--s4); flex-wrap: wrap; margin-bottom: var(--s5); }
  h1 { margin: 0; font-size: 30px; line-height: 1.15; font-weight: 800; letter-spacing: -0.03em; }
  .sub { margin: var(--s1) 0 0; color: var(--text-dim); }

  /* Quiet target hint: no box, just text, an optional chip and the 4-block button. */
  .target { position: relative; display: flex; align-items: center; gap: var(--s2); }
  /* Files from a CurseForge pack the user has to fetch by hand. Tinted, no colored border. */
  .blocked { margin-bottom: var(--s5); padding: var(--s4); border-radius: 14px; background: var(--bg-raised); border: 1px solid var(--border); }
  .b-head { display: flex; justify-content: space-between; align-items: flex-start; gap: var(--s3); }
  .b-head p { margin: var(--s1) 0 0; color: var(--text-dim); font-size: 13px; }
  .blocked ul { list-style: none; margin: var(--s3) 0 0; padding: 0; display: flex; flex-direction: column; gap: var(--s2); max-height: 240px; overflow-y: auto; }
  .blocked li { display: flex; justify-content: space-between; align-items: center; gap: var(--s3); font-size: 13px; }
  .hint { font-size: 13px; color: var(--text-faint); }
  .chip { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 4px 0 12px; border-radius: 999px; background: var(--bg-hover); border: 1px solid var(--border); font-size: 13px; font-weight: 600; }
  .x { display: grid; place-items: center; width: 20px; height: 20px; border-radius: 50%; color: var(--text-faint); }
  .x:hover { background: var(--bg-active); color: var(--text); }
  .icon-btn.on { background: var(--bg-hover); color: var(--text); }
  .menu-backdrop { position: fixed; inset: 0; z-index: 20; cursor: default; }
  .target-menu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 21; width: 320px; max-height: 360px; overflow-y: auto; padding: 6px; display: flex; flex-direction: column; gap: 2px; background: var(--bg-raised); border: 1px solid var(--border); border-radius: 14px; box-shadow: var(--depth-pop); }
  /* Menu radius 14, padding 6 → items 8. */
  .m-item { display: flex; align-items: center; gap: var(--s3); padding: 8px; border-radius: 8px; text-align: left; }
  .m-item:hover { background: var(--bg-hover); }
  .m-item.on { background: var(--selected); color: var(--selected-text); }
  .m-text { display: flex; flex-direction: column; min-width: 0; }
  .m-text b { font-weight: 600; font-size: 13px; }
  .m-text span { font-size: 12px; color: var(--text-dim); }
  .tile { width: 40px; height: 40px; border-radius: var(--radius-sm); display: grid; place-items: center; font-weight: 700; font-size: 17px; color: #fff; flex-shrink: 0; }
  .tile.sm { width: 30px; height: 30px; font-size: 13px; border-radius: 7px; }

  .searchbar { display: flex; gap: var(--s3); margin-bottom: var(--s5); }
  /* Big search field with the icon inside, like a search engine. */
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: var(--s3);
    height: 50px;
    padding: 0 var(--s4);
    background: var(--bg-card); box-shadow: var(--depth);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    color: var(--text-faint);
  }
  .search:focus-within { border-color: var(--accent); color: var(--accent-soft); }
  /* The input itself is SearchField (bare); it fills the rest of the box. */
  .search :global(.sf) { flex: 1; font-size: 15px; }

  .notice {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--s3);
    background: var(--accent-tint);
    color: var(--text);
    padding: var(--s2) var(--s2) var(--s2) var(--s4);
    border-radius: var(--radius);
    margin-bottom: var(--s4);
    white-space: pre-line;
  }
  .notice.bad { background: var(--danger-tint); color: var(--danger-text); padding: var(--s3) var(--s4); }

  /* Cards in a grid instead of one long list: more mods visible at once. */
  .results { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: var(--s4); }
  /* Results left, side panel right (order: main first in the grid via order). */
  .body { display: grid; grid-template-columns: 1fr 220px; gap: var(--s5); align-items: start; }
  .body.nocats { grid-template-columns: 1fr; }
  .body .side { order: 2; }
  .main { min-width: 0; }
  .side { position: sticky; top: 0; display: flex; flex-direction: column; gap: var(--s1); max-height: calc(100dvh - 140px); overflow-y: auto; padding-right: var(--s1); }
  .side details { border-bottom: 1px solid var(--border); padding-bottom: var(--s2); interpolate-size: allow-keywords; }
  .side details::details-content { height: 0; overflow: hidden; transition: height 0.2s var(--ease-in-out), content-visibility 0.2s allow-discrete; }
  .side details[open]::details-content { height: auto; }
  .side summary { list-style: none; display: flex; align-items: center; gap: var(--s2); padding: var(--s2); border-radius: var(--radius-sm); cursor: pointer; font-size: 12px; font-weight: 600; color: var(--text-faint); }
  .side summary::-webkit-details-marker { display: none; }
  .side summary:hover { color: var(--text); background: var(--bg-hover); }
  .side summary :global(svg) { margin-left: auto; transition: transform 0.2s var(--ease-in-out); transform: rotate(-90deg); }
  .side details[open] summary :global(svg) { transform: none; }
  .side .picked { min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; background: var(--accent); color: #fff; font-size: 11px; display: grid; place-items: center; }
  .side .opts { display: flex; flex-direction: column; gap: 1px; padding-top: var(--s1); }
  .side .reset { margin-top: var(--s2); align-self: flex-start; }
  .cat:disabled { opacity: 0.5; cursor: default; }
  .box.round { border-radius: 999px; }
  .box.round i { width: 8px; height: 8px; border-radius: 999px; background: #fff; }
  .cat.on .box.round { background: var(--accent); border-color: var(--accent); }
  .cat { display: flex; align-items: center; gap: var(--s2); padding: 5px var(--s2); border-radius: var(--radius-sm); font-size: 13px; color: var(--text-dim); text-align: left; }
  .cat:hover { background: var(--bg-hover); color: var(--text); }
  .cat.on { color: var(--text); }
  .box { width: 16px; height: 16px; border-radius: 5px; border: 1px solid var(--border-strong); display: grid; place-items: center; flex-shrink: 0; color: #fff; }
  .cat.on .box { background: var(--accent); border-color: var(--accent); }
  @media (max-width: 900px) { .body { grid-template-columns: 1fr; } .side { order: -1; position: static; max-height: none; } }
  .viewseg { display: inline-flex; gap: 2px; height: 50px; padding: 4px; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--depth); }
  .viewseg button { width: 40px; display: grid; place-items: center; border-radius: 9px; color: var(--text-faint); }
  .viewseg button:hover { color: var(--text); }
  .viewseg button.on { background: var(--bg-active); color: var(--text); }
  /* List view: one compact row per project, no banner. */
  .results.list { grid-template-columns: 1fr; gap: var(--s2); }
  .results.list .card { flex-direction: row; align-items: center; }
  .results.list .banner { display: none; }
  .results.list .head { padding: var(--s3); align-items: center; width: 320px; flex-shrink: 0; }
  .results.list .ico { margin-top: 0; box-shadow: none; }
  .results.list .text { flex-direction: row; align-items: center; padding: var(--s3) var(--s4) var(--s3) 0; }
  .results.list .foot { flex-shrink: 0; }
  .results.list .tags { display: none; }
  .card {
    display: flex;
    flex-direction: column;
    background: var(--bg-card); box-shadow: var(--depth);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
  }
  .banner { position: relative; height: 92px; }
  .banner img { width: 100%; height: 100%; object-fit: cover; display: block; }
  /* Star sits on the banner, on a small dark plate so it reads on any picture. */
  .fav { position: absolute; top: 8px; right: 8px; border-radius: 9px; background: oklch(0.15 0.012 295); }
  .fav :global(.star) { color: oklch(0.9 0.01 295); }
  .fav :global(.star.on) { color: oklch(0.8 0.12 289); }
  /* Icon sits half on the banner, half on the card, with a ring in the card color. */
  /* Sits half on the banner: solid tile + solid ring, so transparent icons (Fabric API) don't
     let the banner shine through. */
  .ico { margin-top: -36px; border-radius: 14px; background: var(--bg-opaque); box-shadow: 0 0 0 4px var(--bg-opaque); line-height: 0; flex-shrink: 0; position: relative; }
  .text { flex: 1; display: flex; flex-direction: column; gap: var(--s3); padding: var(--s3) var(--s4) var(--s4); }
  .card:hover { background: var(--bg-hover); }
  .card:hover .get:not(:disabled), .get:focus-visible { background: var(--accent); color: var(--accent-text); }
  .get:hover:not(:disabled) { background: var(--accent-hover) !important; color: var(--accent-text); }
  .card { cursor: pointer; }
  .tabsrow { display: flex; align-items: flex-start; gap: var(--s2); flex-wrap: wrap; }
  .mine { display: inline-flex; align-items: center; gap: 6px; height: 38px; padding: 0 var(--s4); border-radius: 999px; font-weight: 600; color: var(--text-dim); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); margin-bottom: var(--s4); }
  .mine:hover { color: var(--text); }
  .mine.on { background: var(--selected); color: var(--selected-text); border-color: transparent; }
  .modes { display: inline-flex; gap: 2px; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: 999px; padding: 3px; margin-bottom: var(--s4); flex-wrap: wrap; }
  .modes button { padding: 6px var(--s4); border-radius: 999px; font-weight: 600; color: var(--text-dim); }
  .modes button.on { background: var(--selected); color: var(--selected-text); border-color: transparent; }
  .filter-btn { height: 50px; display: inline-flex; align-items: center; gap: var(--s2); padding: 0 var(--s4); border-radius: var(--radius); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); font-weight: 600; color: var(--text-dim); }
  .filter-btn:hover, .filter-btn.on { color: var(--text); }
  .filter-btn .count { min-width: 20px; height: 20px; padding: 0 6px; border-radius: 999px; background: var(--accent); color: #fff; font-size: 12px; display: grid; place-items: center; }
  .fixed { height: 34px; display: inline-flex; align-items: center; padding: 0 var(--s3); border-radius: var(--radius-sm); background: var(--bg-field); color: var(--text-dim); font-weight: 600; font-size: 13px; }
  .reset { color: var(--accent-soft); font-size: 13px; font-weight: 600; height: 34px; }
  .reset:hover { text-decoration: underline; }
  .small { font-size: 12px; }
  .head { display: flex; gap: var(--s3); align-items: flex-end; min-width: 0; padding: 0 var(--s4); }
  .title { display: flex; flex-direction: column; min-width: 0; }
  .title b { font-size: 16px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .title .dim { font-size: 13px; }
  p {
    flex: 1;
    margin: 0;
    color: var(--text-dim);
    font-size: 14px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .foot { display: flex; justify-content: space-between; align-items: center; gap: var(--s2); }
  .tags { display: flex; gap: 6px; flex-wrap: wrap; font-size: 12px; min-width: 0; }
  .dl { display: inline-flex; align-items: center; gap: var(--s1); color: var(--text-faint); font-size: 12px; }
  .tag { background: var(--bg-hover); padding: 2px var(--s2); border-radius: var(--radius-sm); color: var(--text-dim); }
  /* Tint + text color only (no colored border), like the other quiet badges. */
  .tag.bundled { background: color-mix(in srgb, var(--accent) 18%, transparent); color: var(--accent-soft, var(--accent)); }
  .foot .btn { flex-shrink: 0; }
  .btn.done:disabled { opacity: 1; background: transparent; color: var(--accent-soft); border-color: transparent; }

  .dim { color: var(--text-dim); font-size: 14px; }
  .skeleton { cursor: default; }
  .skeleton .banner { background: var(--bg-hover); }
  .sk-ico { width: 64px; height: 64px; background: var(--bg-active); }
  .skeleton i { display: block; height: 12px; border-radius: 6px; background: var(--bg-hover); margin: 4px 0; }
  .skeleton .title { flex: 1; padding-bottom: 6px; }
  /* Loading indicator: a slow, soft pulse (with animations on). */
  :global(html[data-motion="calm"]) .skeleton { animation: sk-pulse 1.4s ease-in-out infinite; }
  @keyframes sk-pulse { 50% { opacity: 0.55; } }
  .center { text-align: center; margin: var(--s5) 0; }
</style>
