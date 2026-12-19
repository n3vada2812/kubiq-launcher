<script lang="ts">
  import { t, applyLanguage } from "$lib/i18n.svelte";
  // Main window: sidebar on the left, the current page (library or settings) on the right.
  import {
    applyMotion,
    applyTheme,
    checkMods,
    deleteInstance,
    getAccount,
    getSettings,
    prewarmClient,
    launchInstance,
    listInstances,
    loaderLabel,
    openInstanceFolder,
    stopInstance,
    type Instance,
  } from "$lib/api";
  import { runs, startListening } from "$lib/game.svelte";
  import InstanceCard from "$lib/components/InstanceCard.svelte";
  import InstanceSide from "$lib/components/InstanceSide.svelte";
  import FolderDialog from "$lib/components/FolderDialog.svelte";
  import AskHost from "$lib/components/AskHost.svelte";
  import { refreshUpdateCounts, updateCounts } from "$lib/updates.svelte";
  import { SvelteSet } from "svelte/reactivity";
  import LogDialog from "$lib/components/LogDialog.svelte";
  import NewInstanceDialog from "$lib/components/NewInstanceDialog.svelte";
  import SettingsPage from "$lib/components/SettingsPage.svelte";
  import ManagerPage from "$lib/components/ManagerPage.svelte";
  import FriendsPage from "$lib/components/FriendsPage.svelte";
  import { social, startSocial, setPresence, unreadTotal, incomingCount } from "$lib/social.svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import ModBrowser from "$lib/components/ModBrowser.svelte";
  import InstancePage from "$lib/components/InstancePage.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import GoArrow from "$lib/components/GoArrow.svelte";
  import SearchField from "$lib/components/SearchField.svelte";
  import NotificationBell from "$lib/components/NotificationBell.svelte";
  import { milestoneFor } from "$lib/playstats";
  import InstanceCover from "$lib/components/InstanceCover.svelte";
  import InstanceThumb from "$lib/components/InstanceThumb.svelte";
  import Logo from "$lib/components/Logo.svelte";
  import ClientLogo from "$lib/components/ClientLogo.svelte";
  import SkinHead from "$lib/components/SkinHead.svelte";
  import ClientPage from "$lib/components/ClientPage.svelte";
  import TitleBar from "$lib/components/TitleBar.svelte";
  import ImportDialog from "$lib/components/ImportDialog.svelte";
  import CrashDialog from "$lib/components/CrashDialog.svelte";
  import LaunchScreen from "$lib/components/LaunchScreen.svelte";
  import WelcomeLogin from "$lib/components/WelcomeLogin.svelte";
  import Toasts from "$lib/components/Toasts.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { duplicateInstance, addLocalMods, setInstanceGroup } from "$lib/api";
  import { getVersion } from "@tauri-apps/api/app";
  import { CHANGELOG } from "$lib/changelog";
  import WhatsNewDialog from "$lib/components/WhatsNewDialog.svelte";
  import QuickSearch from "$lib/components/QuickSearch.svelte";
  import { selfUpdate, lookForUpdate, installSelfUpdate } from "$lib/selfupdate.svelte";
  import { listen } from "@tauri-apps/api/event";
  import { toast as showToast } from "$lib/toast.svelte";

  startListening();

  // Self-update: in release builds ask the update server once on start (and every 6 h while
  // Kubiq stays open). Dev builds skip it, they would always see the release as "newer".
  // State lives in selfupdate.svelte.ts, shared with the settings page.
  const su = selfUpdate;

  // Strg+K quick search, and the text it hands to Entdecken.
  let quickOpen = $state(false);
  let modQuery = $state<{ text: string } | null>(null);
  function globalKeys(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      quickOpen = !quickOpen;
    }
  }

  // "Neu in Kubiq": once after an update, the points from changelog.ts. The last seen version
  // is kept in localStorage. Nothing stored yet = first start of a version that has this
  // window; then it only shows to people who already had instances (not on a fresh install).
  let whatsNew = $state<{ version: string; items: string[] } | null>(null);
  getVersion().then((v) => {
    const seen = localStorage.getItem("kubiq.seenVersion");
    localStorage.setItem("kubiq.seenVersion", v);
    if (seen === v || !CHANGELOG[v]) return;
    if (seen) whatsNew = { version: v, items: CHANGELOG[v] };
    else setTimeout(() => { if (instances.length) whatsNew = { version: v, items: CHANGELOG[v] }; }, 1500);
  }).catch(() => {});
  // Download progress from updater.rs, so the banner can show a real bar instead of just "…".
  const upPercent = $derived(su.progress?.total ? Math.min(100, Math.round((su.progress.downloaded / su.progress.total) * 100)) : null);
  $effect(() => {
    if (import.meta.env.DEV) return;
    const check = () => lookForUpdate().catch(() => {});
    const first = setTimeout(check, 4000);
    const every = setInterval(check, 6 * 60 * 60 * 1000);
    return () => { clearTimeout(first); clearInterval(every); };
  });
  async function doUpdate() {
    try {
      await installSelfUpdate(); // restarts Kubiq on success
    } catch (e) {
      showToast(String(e), "bad");
    }
  }

  // Schnellstart (if switched on in Einstellungen): load the Kubiq Client hidden in the
  // background shortly after Kubiq opens, and again after each session, so Play is instant.
  setTimeout(() => prewarmClient().catch(() => {}), 3000);
  let lastClientState = "";
  $effect(() => {
    const state = runs["kubiq-client"]?.state ?? "";
    if (lastClientState === "running" && state === "stopped") setTimeout(() => prewarmClient().catch(() => {}), 5000);
    // Closed for mod changes: wait a bit longer, the player may install several in a row.
    if (lastClientState === "warm" && state === "stopped") setTimeout(() => prewarmClient().catch(() => {}), 15000);
    lastClientState = state;
  });

  // Kubiq opens on the client page, like a real client launcher.
  let page = $state<"client" | "library" | "browse" | "instance" | "settings" | "manager" | "friends">("client");
  // Instance shown on the detail page / preselected in the mod browser.
  let currentId = $state<string | null>(null);
  let instances = $state<Instance[]>([]);
  const current = $derived(instances.find((i) => i.id === currentId));
  // The library shows the user's own instances; the Kubiq Client's hidden one has its own page.
  const library = $derived(instances.filter((i) => !i.managed));
  let loaded = $state(false);
  let error = $state("");
  let search = $state("");
  let showNew = $state(false);
  /** Version picked on the "Versionen" page, preselected in the new-instance dialog. */
  let newVersion = $state<string | null>(null);
  // Instances waiting for the "really delete?" dialog (one from the card menu, or many ticked).
  let toDelete = $state<Instance[]>([]);
  let deleting = $state(false);
  // Mehrfachauswahl in the library: ticked instance ids.
  const picked = new SvelteSet<string>();
  let lastPicked = -1;
  let logFor = $state<Instance | null>(null);
  let playerName = $state("");
  let signedIn = $state(false);
  // Friends/chat start in the background once a Microsoft account is signed in, so messages
  // and requests arrive (as toasts + the count in the sidebar) on every page.
  $effect(() => {
    if (signedIn && social.phase === "idle") void startSocial();
  });
  // What friends see next to your name: the visible game, or "Im Launcher".
  $effect(() => {
    const playing = Object.entries(runs).find(([, r]) => r.state === "running");
    if (!playing) return setPresence("launcher");
    const inst = instances.find((i) => i.id === playing[0]);
    setPresence("playing", inst ? (inst.managed ? "Kubiq Client" : inst.name) + " · " + inst.gameVersion : "Minecraft");
  });
  // Login gate: false until the first account check is done (no flash of the welcome screen).
  let accountChecked = $state(false);
  let skippedLogin = $state(false); // dev builds only
  let playerUuid = $state<string | null>(null);
  let showImport = $state(false);
  let importPath = $state<string | null>(null); // .mrpack dropped onto the window
  let dragging = $state(false);
  let crashFor = $state<Instance | null>(null);

  // Dragging an .mrpack file onto the window imports it.
  getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "over" || payload.type === "enter") {
      dragging = true;
    } else if (payload.type === "drop") {
      dragging = false;
      const pack = payload.paths.find((p) => p.toLowerCase().endsWith(".mrpack"));
      if (pack && !showImport) {
        importPath = pack;
        showImport = true;
      }
      const jars = payload.paths.filter((p) => p.toLowerCase().endsWith(".jar"));
      if (jars.length) dropJars(jars, payload.position);
    } else {
      dragging = false;
    }
  });

  // .jar files dropped: on an instance page they go into that instance; in the library into
  // the tile under the mouse (Windows gives the position in physical pixels).
  let modsVersion = $state(0);
  async function dropJars(paths: string[], pos: { x: number; y: number }) {
    let target: Instance | undefined;
    if (page === "instance") target = current;
    else if (page === "library") {
      const el = document.elementFromPoint(pos.x / devicePixelRatio, pos.y / devicePixelRatio);
      const id = el?.closest<HTMLElement>("[data-instance-id]")?.dataset.instanceId;
      target = instances.find((i) => i.id === id);
    }
    if (!target) {
      showToast(t("Zieh Mod-Dateien direkt auf eine Instanz (Kachel oder geöffnete Instanz)."), "bad");
      return;
    }
    try {
      const r = await addLocalMods(target.id, paths);
      const parts = [];
      if (r.added.length) parts.push(t("{n} Mod(s) in „{name}“ installiert.", { n: r.added.length, name: target.name }));
      if (r.skipped.length) parts.push(t("Nicht übernommen: {list}", { list: r.skipped.join(", ") }));
      showToast(parts.join("\n"), r.added.length ? "ok" : "bad", page === "library" && r.added.length ? { label: t("Öffnen"), run: () => target && openInstance(target) } : undefined);
      modsVersion++;
      refresh();
    } catch (e) {
      showToast(String(e), "bad");
    }
  }

  // When a game crashes, explain why right away (not just "exit code 1").
  const lastState: Record<string, string> = {};
  $effect(() => {
    for (const [id, run] of Object.entries(runs)) {
      // Game closed: reload so play time, stats and milestones are current.
      if (lastState[id] === "running" && run.state !== "running") setTimeout(refresh, 1500);
      if (run.state === "crashed" && lastState[id] !== "crashed") {
        const inst = instances.find((i) => i.id === id);
        if (inst) crashFor = inst;
      }
      lastState[id] = run.state;
    }
  });

  async function imported(i: Instance) {
    showImport = false;
    importPath = null;
    await refresh();
    openInstance(i);
  }

  // Loader filter chips above the grid. "all" = no filter.
  let loaderFilter = $state<string>("all");
  const loadersPresent = $derived([...new Set(library.map((i) => i.loader))]);
  const recentlyPlayed = $derived(library.filter((i) => i.lastPlayed).sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0)));
  const lastPlayed = $derived(recentlyPlayed[0]);

  const filtered = $derived(
    library.filter(
      (i) =>
        (loaderFilter === "all" || i.loader === loaderFilter) &&
        i.name.toLowerCase().includes(search.trim().toLowerCase()),
    ),
  );

  // ── Library folders (instance.json "group"). A folder exists while an instance names it. ──
  const folders = $derived([...new Set(library.map((i) => i.group).filter((g): g is string => !!g))].sort((a, b) => a.localeCompare(b)));
  const sections = $derived([
    { name: null as string | null, items: filtered.filter((i) => !i.group || !folders.includes(i.group)) },
    ...folders.map((name) => ({ name: name as string | null, items: filtered.filter((i) => i.group === name) })),
  ].filter((sec) => sec.items.length > 0));
  // Closed folders are remembered on this PC.
  let closedFolders = $state<string[]>(JSON.parse(localStorage.getItem("kubiq.closedFolders") ?? "[]"));
  function toggleFolder(name: string) {
    closedFolders = closedFolders.includes(name) ? closedFolders.filter((n) => n !== name) : [...closedFolders, name];
    localStorage.setItem("kubiq.closedFolders", JSON.stringify(closedFolders));
  }
  let folderFor = $state<Instance[] | null>(null);
  async function moveToFolder(list: Instance[], folder: string | null) {
    folderFor = null;
    try {
      await Promise.all(list.map((i) => setInstanceGroup(i.id, folder)));
      picked.clear();
      await refresh();
      showToast(folder ? t("In „{folder}“ verschoben.", { folder }) : t("Aus dem Ordner genommen."));
    } catch (e) {
      showToast(String(e), "bad");
    }
  }

  async function refresh() {
    try {
      const list = await listInstances();
      // Keep the cards where they are on screen; new instances go to the front.
      // (Rust sorts by "last played"; that order is used on the first load.)
      if (loaded) {
        const pos = new Map(instances.map((x, i) => [x.id, i]));
        list.sort((a, b) => (pos.get(a.id) ?? -1) - (pos.get(b.id) ?? -1));
      }
      // Hour milestone reached since the last load (game just closed): one quiet toast.
      if (loaded) {
        for (const i of list) {
          const before = instances.find((x) => x.id === i.id);
          const h = milestoneFor(i.playtimeSecs ?? 0);
          if (before && h > milestoneFor(before.playtimeSecs ?? 0))
            showToast(h === 1 ? t("Deine erste Stunde in „{name}“.", { name: i.managed ? "Kubiq Client" : i.name }) : t("{h} Stunden in „{name}“.", { h, name: i.managed ? "Kubiq Client" : i.name }));
        }
      }
      instances = list;
      error = "";
      refreshUpdateCounts(list); // background, does not hold up the library
    } catch (e) {
      error = String(e);
    } finally {
      loaded = true;
    }
  }
  refresh();

  async function refreshAccount() {
    // Microsoft account first; the offline test name only counts in dev builds.
    const account = await getAccount().catch(() => null);
    signedIn = !!account;
    playerUuid = account?.uuid ?? null;
    playerName = account?.name ?? (import.meta.env.DEV ? ((await getSettings().catch(() => null))?.playerName ?? "") : "");
    accountChecked = true;
  }
  refreshAccount();
  // Animation setting (Aus / Ruhig) is applied once at start; the settings page re-applies it on save.
  // Start page and "after launch" come from the settings too (re-read after each save).
  let afterLaunch: "stay" | "minimize" = "stay";
  function readSettings(first: boolean) {
    getSettings()
      .then((s) => {
        applyMotion(s.motion);
        applyTheme(s.theme);
        applyLanguage(s.language);
        afterLaunch = s.afterLaunch;
        if (first && s.startPage === "library" && page === "client") page = "library";
      })
      .catch(() => {});
  }
  readSettings(true);

  // "Nach dem Spielstart: minimieren": Kubiq gets out of the way while a game runs and comes
  // back to the front when it ends (that's when a crash explanation may be waiting).
  const lastStates: Record<string, string> = {};
  $effect(() => {
    for (const [id, r] of Object.entries(runs)) {
      const before = lastStates[id] ?? "";
      lastStates[id] = r.state;
      if (before === r.state || afterLaunch !== "minimize") continue;
      const win = getCurrentWindow();
      if (r.state === "running" && (before === "preparing" || before === "warm")) win.minimize().catch(() => {});
      if (before === "running" && ["stopped", "crashed", "failed"].includes(r.state)) {
        win.unminimize().then(() => win.setFocus()).catch(() => {});
      }
    }
  });

  // Set when the pre-launch check found mods that will stop the game from starting.
  let playWarn = $state<{ instance: Instance; count: number; problems: string[] } | null>(null);

  // Just created: its tile builds its block island once (with animations on).
  let freshId = $state<string | null>(null);
  // Library (Prism style): one instance is selected and shown in the side panel.
  // Default = the last played one, so Play is one click away after opening the launcher.
  let selectedId = $state<string | null>(null);
  const selected = $derived(library.find((i) => i.id === selectedId) ?? lastPlayed ?? filtered[0] ?? null);
  // Bumped when a cover picture changes, so the grid icon and the side panel reload it.
  let coverVersion = $state(0);
  // "Duplizieren" in a tile's menu: copy, then the copy builds itself in like a new instance.
  async function duplicate(i: Instance) {
    try {
      const copy = await duplicateInstance(i.id);
      freshId = copy.id;
      await refresh();
      showToast(t("„{name}“ ist kopiert.", { name: i.name }));
    } catch (e) {
      showToast(String(e), "bad");
    }
  }

  // Instance whose start screen is open (closes when the game runs, fails, or "Im Hintergrund").
  let launching = $state<Instance | null>(null);

  async function play(i: Instance, force = false) {
    error = "";
    // The killer feature: check the mods BEFORE starting, not after a crash.
    // Orange warnings don't block; only red ones ask first.
    if (!force && i.loader !== "vanilla") {
      const t0 = performance.now();
      const report = await checkMods(i.id).catch(() => []);
      // Dev only: shows up in the dev console next to the Rust "[start]" timings.
      if (import.meta.env.DEV) console.warn(`[start] Mod-Check ${((performance.now() - t0) / 1000).toFixed(2)} s`);
      const bad = report.filter((r) => r.status === "error");
      if (bad.length > 0) {
        const texts = bad.flatMap((r) => r.problems.filter((p) => p.level === "error").map((p) => p.text));
        playWarn = { instance: i, count: bad.length, problems: [...new Set(texts)] };
        return;
      }
    }
    launching = i;
    try {
      await launchInstance(i.id);
      refresh(); // shows a loader version that was picked automatically (cards stay in place)
    } catch (e) {
      // Most errors show on the card / client page (game-state "failed"); the rest
      // (e.g. "läuft schon") would otherwise vanish silently, so they get a toast.
      if (runs[i.id]?.state !== "failed") showToast(String(e), "bad");
    } finally {
      if (launching?.id === i.id) launching = null;
    }
  }

  async function confirmDelete() {
    deleting = true;
    const failed: string[] = [];
    for (const i of toDelete) {
      try {
        await deleteInstance(i.id);
        picked.delete(i.id);
      } catch (e) {
        failed.push(`${i.name}: ${e}`); // e.g. still running – the others are deleted anyway
      }
    }
    error = failed.join("\n");
    // Deleted the Kubiq Client from its own page: back to the client start page (setup again).
    if (page === "instance" && !failed.length && toDelete.some((i) => i.id === currentId && i.managed)) goTo("client");
    toDelete = [];
    deleting = false;
    refresh();
  }

  function pick(i: Instance, shift: boolean) {
    const idx = filtered.indexOf(i);
    const on = !picked.has(i.id);
    if (shift && lastPicked >= 0) {
      const [a, b] = [Math.min(lastPicked, idx), Math.max(lastPicked, idx)];
      for (const x of filtered.slice(a, b + 1)) on ? picked.add(x.id) : picked.delete(x.id);
    } else {
      on ? picked.add(i.id) : picked.delete(i.id);
    }
    lastPicked = idx;
  }
  const allPicked = $derived(filtered.length > 0 && filtered.every((i) => picked.has(i.id)));

  async function openFolder(i: Instance) {
    try {
      await openInstanceFolder(i.id);
    } catch (e) {
      error = String(e);
    }
  }

  function openInstance(i: Instance) {
    currentId = i.id;
    goTo("instance");
  }

  /** Kind Entdecken opens on: modpacks from the sidebar (owner: always first), the instance's kind from its tabs. */
  let browseMode = $state<"mod" | "modpack" | "resourcepack" | "shader">("modpack");
  /** Instance Entdecken fills: only when opened from an instance ("Mods hinzufügen"), never from the sidebar. */
  let browseTarget = $state<string | null>(null);
  function goTo(p: typeof page) {
    page = p;
    if (p !== "browse") {
      browseMode = "modpack";
      browseTarget = null;
    }
    refreshAccount();
    // Back in the library: reload, so mod-check stripes and mod counts are current.
    if (p === "library") refresh();
  }
</script>

<TitleBar>
  {#snippet brand()}
    <!-- The logo is a real button: it always brings you home to the library. -->
    <button class="brand" aria-label={t("Kubiq: zur Bibliothek")} title={t("Zur Bibliothek")} onclick={() => goTo("library")}>
      <Logo size={26} /><span>{t("Kubiq")}</span>
    </button>
  {/snippet}
  <!-- One search for everything (instances, pages, mods), always in the same place. -->
  <button class="find" onclick={() => (quickOpen = true)}>
    <Icon name="search" size={16} /> <span>{t("Suchen …")}</span> <kbd>{t("Strg K")}</kbd>
  </button>
  <NotificationBell {instances} onOpenInstance={openInstance} />
</TitleBar>
<svelte:window onkeydown={globalKeys} />
<Toasts />
<AskHost />
{#if quickOpen}
  <QuickSearch
    instances={library}
    onGo={goTo}
    onOpen={openInstance}
    onSearchMods={(text) => { modQuery = { text }; goTo("browse"); browseMode = "mod"; }}
    onNewInstance={() => (showNew = true)}
    onClose={() => (quickOpen = false)}
  />
{/if}
{#if whatsNew}
  <WhatsNewDialog version={whatsNew.version} items={whatsNew.items} onClose={() => (whatsNew = null)} />
{/if}
{#if launching}
  <LaunchScreen instance={launching} run={runs[launching.id]} onHide={() => (launching = null)} />
{/if}
{#if accountChecked && !signedIn && !skippedLogin}
  <WelcomeLogin onDone={() => refreshAccount()} onSkip={import.meta.env.DEV ? () => (skippedLogin = true) : undefined} />
{/if}
<div class="app">
  <!-- Sidebar with names next to the icons, so every page is findable at a glance. -->
  <aside class="side">
    <nav>
      <button class="nav" class:active={page === "client" || (page === "instance" && !!current?.managed)} onclick={() => goTo("client")}><ClientLogo size={20} /> {t("Kubiq Client")}</button>
      <button class="nav" class:active={page === "library"} onclick={() => goTo("library")}><Icon name="library" size={20} /> {t("Bibliothek")}</button>
      <button class="nav" class:active={page === "browse"} onclick={() => goTo("browse")}><Icon name="search" size={20} /> {t("Entdecken")}</button>
      <button class="nav" class:active={page === "friends"} onclick={() => goTo("friends")}><Icon name="user" size={20} /> {t("Freunde")}{#if unreadTotal() + incomingCount() > 0}<span class="navcount">{unreadTotal() + incomingCount()}</span>{/if}</button>
      <button class="nav" class:active={page === "manager"} onclick={() => goTo("manager")}><Icon name="star" size={20} /> {t("Manager")}</button>

      <!-- Your instances, last played first: one click opens one from every page. -->
      <div class="group">
        <span>{t("Instanzen")}</span>
        <button aria-label={t("Neue Instanz")} title={t("Neue Instanz")} onclick={() => (showNew = true)}><Icon name="plus" size={16} /></button>
      </div>
      {#each (recentlyPlayed.length ? recentlyPlayed : library).slice(0, 5) as i (i.id)}
        <button class="nav inst" class:active={page === "instance" && currentId === i.id} title={i.name} onclick={() => openInstance(i)}>
          <InstanceThumb instance={i} {coverVersion} size={24} /> <span>{i.name}</span>
        </button>
      {/each}
    </nav>

    {#if su.info && su.later !== su.info.version}
      <!-- New Kubiq version on the update server: one click installs it and restarts. -->
      <div class="update">
        <b>{t("Kubiq {version} ist raus", { version: su.info.version })}</b>
        <small>{t("Du hast {current}.", { current: su.info.current })}</small>
        <!-- What's new: the notes from latest.json (release.ps1 -Notes). -->
        {#if su.info.notes}<p class="notes">{su.info.notes}</p>{/if}
        {#if su.updating}
          <!-- Real progress: bar + percent while downloading, then the installer takes over. -->
          <div class="up-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={upPercent ?? undefined}>
            <i class:indeterminate={upPercent === null || su.progress?.installing} style:width={su.progress?.installing ? "100%" : upPercent !== null ? upPercent + "%" : "35%"}></i>
          </div>
          <small class="up-stage">{su.progress?.installing ? t("Installiert, Kubiq startet gleich neu …") : upPercent !== null ? t("Lädt herunter … {p} %", { p: upPercent }) : t("Lädt herunter …")}</small>
        {:else}
          <button class="update-btn" onclick={doUpdate}>
            <Icon name="download" size={16} /> {t("Jetzt aktualisieren")}
          </button>
          <button class="later" onclick={() => (su.later = su.info?.version ?? null)}>{t("Später")}</button>
        {/if}
      </div>
    {/if}
    <!-- Community link: opens our Discord server in the normal browser. -->
    <button class="nav" onclick={() => openUrl("https://discord.gg/PEAd7HHPyw")}><Icon name="discord" size={20} /> {t("Discord")}</button>
    <button class="nav" class:active={page === "settings"} onclick={() => goTo("settings")}><Icon name="settings" size={20} /> {t("Einstellungen")}</button>
    <!-- Account row: who plays. Clicking it opens the settings with the login. -->
    <button class="account" onclick={() => goTo("settings")}>
      <SkinHead uuid={playerUuid} name={playerName} />
      <span class="who">
        <b>{playerName || t("Nicht angemeldet")}</b>
        <small>{signedIn ? t("Microsoft-Konto") : playerName ? t("Offline-Testmodus") : t("Zum Anmelden klicken")}</small>
      </span>
    </button>
  </aside>

  <main>
    {#if page === "client"}
      <ClientPage {runs} onPlay={(i) => play(i)} onAdvanced={openInstance} onChanged={refresh} />
    {:else if page === "settings"}
      <SettingsPage onSaved={() => { refreshAccount(); readSettings(false); }} />
    {:else if page === "friends"}
      <FriendsPage />
    {:else if page === "manager"}
      <ManagerPage {instances} onInstancesChanged={refresh} onOpenInstance={openInstance} />
    {:else if page === "browse"}
      <ModBrowser {instances} initialId={browseTarget} initialQuery={modQuery} initialMode={browseMode} onOpenInstance={openInstance} onInstancesChanged={refresh} />
    {:else if page === "instance" && current}
      <InstancePage
        instance={current}
        {instances}
        run={runs[current.id]}
        onBack={() => goTo(current?.managed ? "client" : "library")}
        onPlay={() => current && play(current)}
        onBrowse={(kind) => { const target = current?.id ?? null; goTo("browse"); browseMode = kind ?? "mod"; browseTarget = target; }}
        onShowLog={() => (logFor = current ?? null)}
        onShowCrash={() => (crashFor = current ?? null)}
        onChanged={refresh}
        onOpenFolder={() => current && openFolder(current)}
        onDelete={() => current && (toDelete = [current])}
        {modsVersion}
      />
    {:else}
      <header>
        <div>
          <h1>{t("Bibliothek")}</h1>
        </div>
        {#if picked.size > 0}
        <!-- Selection bar replaces search + buttons while cards are ticked. -->
        <div class="tools selbar">
          <label class="pickall"><input type="checkbox" checked={allPicked} onchange={() => (allPicked ? picked.clear() : filtered.forEach((i) => picked.add(i.id)))} /> <b>{t("{size} ausgewählt", { size: picked.size })}</b></label>
          <button class="btn" onclick={() => (folderFor = instances.filter((i) => picked.has(i.id)))}><Icon name="folder" /> {t("In Ordner …")}</button>
          <button class="btn danger-ghost" onclick={() => (toDelete = instances.filter((i) => picked.has(i.id)))}><Icon name="trash" /> {t("Löschen")}</button>
          <button class="icon-btn" aria-label={t("Auswahl aufheben")} title={t("Auswahl aufheben")} onclick={() => picked.clear()}><Icon name="close" /></button>
        </div>
        {:else}
        <div class="tools">
          <SearchField style="width: 240px" placeholder={t("Instanzen durchsuchen …")} bind:value={search} />
          <button class="btn" onclick={() => (showImport = true)}><Icon name="import" /> {t("Importieren")}</button>
          <button class="btn" onclick={() => (showNew = true)}><Icon name="plus" /> {t("Neue Instanz")}</button>
        </div>
        {/if}
      </header>


      {#if loadersPresent.length > 1}
        <div class="chips" role="group" aria-label={t("Nach Loader filtern")}>
          <button class="chip" class:on={loaderFilter === "all"} onclick={() => (loaderFilter = "all")}>{t("Alle")}</button>
          {#each loadersPresent as l (l)}
            <button class="chip" class:on={loaderFilter === l} onclick={() => (loaderFilter = l)}>
              {loaderLabel(l)} <span>{library.filter((i) => i.loader === l).length}</span>
            </button>
          {/each}
        </div>
      {/if}

      {#if error}<div class="error">{error}</div>{/if}

      {#if loaded && library.length === 0}
        <div class="empty">
          <div class="empty-art"><InstanceCover name="Kubiq" height={160} variant="banner" /></div>
          <h2>{t("Noch keine Instanzen")}</h2>
          <p>{t("Eine Instanz ist quasi ein eigenes Minecraft, mit eigenen Mods, Welten und Einstellungen.")}</p>
          <div class="empty-buttons">
            <button class="btn" onclick={() => (showImport = true)}><Icon name="import" /> {t("Importieren")}</button>
            <button class="btn primary" onclick={() => (showNew = true)}>{t("Erste Instanz erstellen")}</button>
          </div>
        </div>
      {:else}
        {#snippet card(instance: Instance)}
            <InstanceCard
              {instance}
              run={runs[instance.id]}
              selected={selected?.id === instance.id}
              {coverVersion}
              onSelect={() => (selectedId = instance.id)}
              onPlay={() => { selectedId = instance.id; play(instance); }}
              picked={picked.has(instance.id)}
              selecting={picked.size > 0}
              onPick={(shift) => pick(instance, shift)}
              fresh={freshId === instance.id}
            />
        {/snippet}
        <div class="libwrap">
        <div class="libmain">
        {#each sections as sec (sec.name ?? "")}
          {#if sec.name}
            {@const name = sec.name}
            {@const open = !closedFolders.includes(name)}
            <button class="folder-head" aria-expanded={open} onclick={() => toggleFolder(name)}>
              <svg class="chev" class:open width="14" height="14" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
              <Icon name="folder" size={16} /> <b>{name}</b> <span>{sec.items.length}</span>
            </button>
            {#if open}
              <div class="grid stagger">{#each sec.items as instance (instance.id)}{@render card(instance)}{/each}</div>
            {/if}
          {:else}
            <div class="grid stagger">{#each sec.items as instance (instance.id)}{@render card(instance)}{/each}</div>
          {/if}
        {/each}
        {#if loaded && filtered.length === 0}
          <EmptyState kind="search" title={t("Nichts gefunden")} text={search ? t("Keine Instanz passt zu „{search}“.", { search }) : t("Keine Instanz mit diesem Loader.")} />
        {/if}
        </div>
        {#if selected}
          {@const inst = selected}
          <InstanceSide
            instance={inst}
            run={runs[inst.id]}
            updates={updateCounts[inst.id] ?? 0}
            {coverVersion}
            onPlay={() => play(inst)}
            onStop={() => stopInstance(inst.id).catch((e) => (error = String(e)))}
            onOpen={() => openInstance(inst)}
            onShowLog={() => (logFor = inst)}
            onShowCrash={() => (crashFor = inst)}
            onOpenFolder={() => openFolder(inst)}
            onDuplicate={() => duplicate(inst)}
            onMoveToFolder={() => (folderFor = [inst])}
            onDelete={() => (toDelete = [inst])}
            onCoverChanged={() => { coverVersion++; refresh(); }}
          />
        {/if}
        </div>
      {/if}
    {/if}
  </main>
</div>


{#if showNew}
  <NewInstanceDialog
    initialVersion={newVersion}
    onClose={() => { showNew = false; newVersion = null; }}
    onCreated={(i) => { showNew = false; newVersion = null; freshId = i.id; refresh(); }}
  />
{/if}

{#if showImport}
  <ImportDialog
    initialPath={importPath}
    onClose={() => { showImport = false; importPath = null; }}
    onImported={imported}
  />
{/if}

{#if folderFor}
  {@const list = folderFor}
  {@const shared = list.every((i) => i.group === list[0].group) ? (list[0].group ?? null) : null}
  <FolderDialog {folders} current={shared} count={list.length} onPick={(f) => moveToFolder(list, f)} onClose={() => (folderFor = null)} />
{/if}

{#if crashFor}
  {@const c = crashFor}
  <CrashDialog instance={c} onClose={() => (crashFor = null)} onShowLog={() => { const i = c; crashFor = null; logFor = i; }} onChanged={refresh} />
{/if}

{#if dragging && !showImport}
  <div class="drop-hint"><Icon name="import" size={32} /> {t("Modpack hier loslassen zum Importieren")}</div>
{/if}

{#if logFor}
  <LogDialog title={logFor.name} run={runs[logFor.id]} onClose={() => (logFor = null)} />
{/if}

{#if playWarn}
  {@const pw = playWarn}
  <div class="overlay">
    <button class="backdrop" aria-label={t("Abbrechen")} onclick={() => (playWarn = null)}></button>
    <div class="confirm">
      <h2>{t("„{name}“ startet so wahrscheinlich nicht", { name: pw.instance.name })}</h2>
      <p>{t("Der Mod-Check hat bei {count} {v} einen Fehler gefunden:", { count: pw.count, v: pw.count === 1 ? t("Mod") : t("Mods") })}</p>
      <ul class="problems">
        {#each pw.problems.slice(0, 6) as text (text)}<li>{text}</li>{/each}
        {#if pw.problems.length > 6}<li class="more">{t("… und {v} weitere", { v: pw.problems.length - 6 })}</li>{/if}
      </ul>
      <div class="buttons">
        <!-- Read the instance BEFORE closing the dialog: `pw` follows playWarn and becomes null. -->
        <button class="btn" onclick={() => { const i = pw.instance; playWarn = null; play(i, true); }}>{t("Trotzdem spielen")}</button>
        <button class="btn primary" onclick={() => { const i = pw.instance; playWarn = null; openInstance(i); }}>{t("Ansehen & reparieren")} <GoArrow /></button>
      </div>
    </div>
  </div>
{/if}

{#if toDelete.length}
  <div class="overlay">
    <button class="backdrop" aria-label={t("Abbrechen")} onclick={() => (toDelete = [])}></button>
    <div class="confirm">
      {#if toDelete.length === 1}
        <h2>{t("„{name}“ löschen?", { name: toDelete[0].name })}</h2>
        <p>{t("Alle Welten, Mods und Einstellungen dieser Instanz werden")} <b>{t("endgültig")}</b> {t("gelöscht.")}</p>
      {:else}
        <h2>{t("{length} Instanzen löschen?", { length: toDelete.length })}</h2>
        <p>{toDelete.map((i) => i.name).join(", ")}</p>
        <p>{t("Alle Welten, Mods und Einstellungen dieser Instanzen werden")} <b>{t("endgültig")}</b> {t("gelöscht.")}</p>
      {/if}
      <div class="buttons">
        <button class="btn" disabled={deleting} onclick={() => (toDelete = [])}>{t("Abbrechen")}</button>
        <button class="btn danger" disabled={deleting} onclick={confirmDelete}>{deleting ? t("Lösche …") : t("Endgültig löschen")}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  /* 52px = our own title bar above (TitleBar.svelte). The frame color shows around the page. */
  .app { display: flex; height: calc(100dvh - 52px); background: var(--bg-side); }
  .selbar { background: var(--accent-tint); border: 1px solid var(--accent); border-radius: var(--radius); padding: var(--s1) var(--s1) var(--s1) var(--s3); align-items: center; }
  .pickall { display: flex; align-items: center; gap: var(--s2); cursor: pointer; margin-right: var(--s2); }
  .pickall input { width: 16px; height: 16px; accent-color: var(--accent); }
  .danger-ghost:hover { color: var(--danger-text); border-color: var(--danger); }

  .side {
    width: 224px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    padding: var(--s1) var(--s3) var(--s3);
    gap: 2px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px 6px 8px;
    border-radius: var(--radius-sm);
    font-size: 17px;
    font-weight: 800;
    letter-spacing: -0.02em;
    color: var(--text);
  }
  .brand:hover { background: var(--bg-hover); }
  .find { display: flex; align-items: center; gap: var(--s2); width: min(360px, 60%); height: 34px; padding: 0 8px 0 12px; border-radius: var(--radius-sm); background: var(--bg); color: var(--text-dim); font-size: 13px; text-align: left; }
  .find:hover { background: var(--bg-hover); color: var(--text); }
  .find span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .find kbd { font: inherit; font-size: 11px; font-weight: 600; padding: 2px 6px; border-radius: 5px; background: var(--selected); color: var(--text-dim); }
  nav { display: flex; flex-direction: column; gap: 2px; flex: 1; min-height: 0; overflow-y: auto; scrollbar-width: none; }
  /* Group title in the sidebar, with the button that adds to the group. */
  .group { display: flex; align-items: center; justify-content: space-between; margin: var(--s5) 0 var(--s1); padding: 0 4px 0 var(--s3); font-size: 12px; font-weight: 600; color: var(--text-faint); }
  .group button { width: 28px; height: 28px; display: grid; place-items: center; border-radius: 7px; color: var(--text-dim); }
  .group button:hover { background: var(--bg-hover); color: var(--text); }
  .nav.inst { font-weight: 500; height: 36px; padding-left: 10px; }
  .nav.inst span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* Unread messages + friend requests next to "Freunde" (a number, not a dot). */
  .navcount { margin-left: auto; min-width: 20px; height: 20px; padding: 0 6px; border-radius: 10px; background: var(--accent); color: #fff; font-size: 11px; font-weight: 700; display: grid; place-items: center; }
  .nav {
    display: flex;
    align-items: center;
    gap: var(--s3);
    flex: none;
    height: 38px;
    padding: 0 var(--s3);
    border-radius: var(--radius-sm);
    color: var(--text-dim);
    font-weight: 600;
    text-align: left;
  }
  .update {
    margin: 0 var(--s2) var(--s2);
    padding: var(--s3);
    border-radius: 10px;
    /* Tinted surface, no colored outline (a colored border card looks generic). */
    background: var(--bg-tint);
    box-shadow: var(--depth);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .update small { color: var(--text-dim); font-size: 12px; }
  /* Long notes are cut after three lines, so the banner stays small. */
  .notes { margin: var(--s1) 0 0; font-size: 12px; color: var(--text); line-height: 1.4; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
  .up-bar { margin-top: var(--s2); height: 6px; border-radius: 3px; background: var(--bg-active); overflow: hidden; }
  .up-bar i { display: block; height: 100%; border-radius: inherit; background: var(--accent); transition: width 0.25s var(--ease-out); }
  .up-bar i.indeterminate { animation: up-pulse 1.2s ease-in-out infinite; }
  @keyframes up-pulse { 50% { opacity: 0.5; } }
  .up-stage { margin-top: 4px; }
  /* Quiet text button: the main action stays the purple one. */
  .later { margin-top: 2px; padding: 4px; border-radius: 6px; font-size: 12px; color: var(--text-dim); }
  .later:hover { color: var(--text); background: var(--bg-hover); }
  .update-btn {
    margin-top: var(--s2);
    display: flex; align-items: center; justify-content: center; gap: 6px;
    padding: 7px 10px; border: 0; border-radius: 8px;
    background: var(--accent); color: var(--accent-text); font: inherit; font-size: 13px; cursor: pointer;
  }
  .nav:hover { background: var(--bg-hover); color: var(--text); }
  .nav.active { background: var(--selected); color: var(--selected-text); }

  .account {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin-top: var(--s2);
    padding: var(--s2);
    border-radius: var(--radius-sm);
    background: var(--bg);
    text-align: left;
    min-width: 0;
  }
  .account:hover { background: var(--bg-hover); }
  .who { display: flex; flex-direction: column; min-width: 0; }
  .who b, .who small { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .who small { color: var(--text-faint); font-size: 12px; }

  /* The page: one lighter sheet lying on the frame. Content goes all the way to its edges. */
  main { flex: 1; min-width: 0; overflow-y: auto; padding: var(--s6); background: var(--bg); border-top-left-radius: 16px; box-shadow: inset 1px 1px 0 var(--border); }
  header { display: flex; justify-content: space-between; align-items: flex-end; gap: var(--s4); flex-wrap: wrap; margin-bottom: var(--s5); }
  h1 { margin: 0; font-size: 30px; line-height: 1.15; font-weight: 800; letter-spacing: -0.03em; }

  .chips { display: flex; gap: var(--s2); flex-wrap: wrap; margin-bottom: var(--s5); }
  .chip { height: 32px; padding: 0 14px; border-radius: 16px; border: 1px solid var(--border); color: var(--text-dim); font-weight: 600; font-size: 13px; display: inline-flex; align-items: center; gap: 6px; }
  .chip span { color: var(--text-faint); font-weight: 500; }
  .chip:hover { border-color: var(--border-strong); color: var(--text); }
  .chip.on { background: var(--selected); color: var(--selected-text); border-color: transparent; }
  .chip.on span { color: var(--text-dim); }
  .tools { display: flex; gap: var(--s2); }

  /* Library: icon grid on the left, selected instance on the right (Prism style). */
  .libwrap { display: flex; gap: var(--s5); align-items: flex-start; }
  .libmain { flex: 1; min-width: 0; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(124px, 45%), 1fr)); gap: var(--s2); }
  .grid + .folder-head, .folder-head + .folder-head { margin-top: var(--s5); }
  .folder-head { display: flex; align-items: center; gap: var(--s2); margin-bottom: var(--s3); padding: 4px 8px 4px 4px; border-radius: var(--radius-sm); color: var(--text-dim); }
  .folder-head:hover { background: var(--bg-hover); color: var(--text); }
  .folder-head b { color: var(--text); font-size: 15px; }
  .folder-head span { font-size: 13px; color: var(--text-faint); }
  .chev { transition: transform 160ms var(--ease-out, ease); }
  .chev.open { transform: rotate(90deg); }

  .empty { text-align: center; margin-top: 12dvh; color: var(--text-dim); }
  .empty-art { width: 360px; max-width: 100%; margin: 0 auto; border-radius: var(--radius); overflow: hidden; }
  .empty h2 { color: var(--text); margin: var(--s4) 0 var(--s2); font-size: 20px; }
  .empty p { max-width: 380px; margin: 0 auto var(--s5); }

  .empty-buttons { display: flex; gap: var(--s2); justify-content: center; }
  .drop-hint {
    position: fixed;
    inset: var(--s4);
    z-index: 70;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--s3);
    border: 2px dashed var(--accent-soft);
    border-radius: var(--radius);
    background: rgb(18 17 23 / 0.85);
    font-size: 16px;
    font-weight: 600;
    pointer-events: none;
  }
  .error { background: var(--danger-tint); color: var(--danger); padding: var(--s3) var(--s4); border-radius: var(--radius); margin-bottom: var(--s4); }

  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 50; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.6); cursor: default; }
  .confirm {
    position: relative;
    width: min(460px, calc(100vw - var(--s6)));
    background: var(--bg-raised);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--s5);
    box-shadow: 0 16px 48px rgb(0 0 0 / 0.5);
  }
  .confirm h2 { margin: 0 0 var(--s2); font-size: 18px; }
  .confirm p { color: var(--text-dim); margin: 0 0 var(--s4); }
  .buttons { display: flex; justify-content: flex-end; gap: var(--s2); }
  /* No bullet dots (owner rule): plain rows, the box says they belong together. */
  .problems { margin: 0 0 var(--s5); padding: var(--s3); list-style: none; background: var(--bg-field); border-radius: var(--radius-sm); display: flex; flex-direction: column; gap: var(--s2); }
  .problems .more { color: var(--text-dim); }
</style>
