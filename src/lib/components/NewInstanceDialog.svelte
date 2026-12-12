<script lang="ts">
  import Select from "./Select.svelte";
  import { dropFor } from "$lib/drops";
  import { t } from "$lib/i18n.svelte";
  // "Neue Instanz" popup: name, Minecraft version, mod loader.
  // Second mode "FPS-Paket": a ready Fabric instance with performance mods (see fpsPack.ts).
  import {
    LOADERS,
    createInstance,
    setJvmArgs,
    listGameVersions,
    listLoaderVersions,
    loaderLabel,
    type GameVersion,
    type Instance,
    type Loader,
    type LoaderVersion,
  } from "$lib/api";
  import { FPS_GAME_VERSION, FPS_JVM_ARGS, PACKS, fabricLoader, installPack, type Renderer } from "$lib/fpsPack";
  import { toast } from "$lib/toast.svelte";
  import InstanceCover from "./InstanceCover.svelte";

  let { onClose, onCreated, initialVersion = null }: {
    onClose: () => void;
    onCreated: (i: Instance) => void;
    /** Preselected Minecraft version (from the "Versionen" page). */
    initialVersion?: string | null;
  } = $props();

  let mode = $state<"custom" | "fps">("custom");
  const FPS_NAME = "Kubiq FPS";
  let renderer = $state<Renderer>("sodium");
  // Mods the user unticked (slugs). Everything else in the pack gets installed.
  let skipped = $state<string[]>([]);
  let withClient = $state(true); // our own Kubiq Client mod (menu, HUD, zoom)
  let progress = $state(""); // "Installiere Sodium (2/11) …" while the pack is being set up
  const packMods = $derived(PACKS[renderer]);

  let name = $state("");
  let loader = $state<Loader>("vanilla");
  let showSnapshots = $state(false);
  let versions = $state<GameVersion[]>([]);
  let version = $state("");
  let loadError = $state("");
  let saveError = $state("");
  let saving = $state(false);

  // Only full releases unless the checkbox is ticked.
  // Newest release of each of the last six updates, for the picture cards.
  const dropCards = $derived.by(() => {
    const out: { version: string; drop: string }[] = [];
    for (const v of versions.filter((x) => x.kind === "release")) {
      const d = dropFor(v.id);
      if (d && !out.some((c) => c.drop === d.name)) out.push({ version: v.id, drop: d.name });
      if (out.length === 6) break;
    }
    return out;
  });
  const shown = $derived(versions.filter((v) => v.kind === "release" || (showSnapshots && v.kind === "snapshot")));

  // Load the version list from Mojang (via Rust) when the dialog opens.
  listGameVersions()
    .then((list) => {
      versions = list;
      version = (initialVersion && list.some((v) => v.id === initialVersion) ? initialVersion : null) ?? list.find((v) => v.kind === "release")?.id ?? "";
    })
    .catch((e) => (loadError = String(e)));

  // Loader versions for the chosen loader + game version (reloaded whenever either changes).
  let loaderVersions = $state<LoaderVersion[]>([]);
  let loaderVersion = $state("");
  let loaderLoading = $state(false);
  let loaderError = $state("");
  let request = 0;

  $effect(() => {
    const l = loader;
    const v = version;
    loaderVersions = [];
    loaderVersion = "";
    loaderError = "";
    if (l === "vanilla" || !v) return;
    const mine = ++request; // ignore answers to older requests
    loaderLoading = true;
    listLoaderVersions(l, v)
      .then((list) => {
        if (mine !== request) return;
        loaderVersions = list;
        loaderVersion = list.find((x) => x.recommended)?.id ?? "";
        if (list.length === 0) loaderError = t("{v} gibt es für Minecraft {v2} (noch) nicht.", { v: loaderLabel(l), v2: v });
      })
      .catch((e) => mine === request && (loaderError = String(e)))
      .finally(() => mine === request && (loaderLoading = false));
  });

  const ready = $derived(mode === "fps" ? !!name.trim() : !!name.trim() && !!version && (loader === "vanilla" || !!loaderVersion));

  /** FPS-Paket: create a Fabric instance, then install the ticked mods one by one.
   *  A mod that fails (e.g. Modrinth hiccup) doesn't stop the rest; it is reported at the end. */
  async function createPack() {
    const inst = await createInstance(name, FPS_GAME_VERSION, "fabric", await fabricLoader());
    await setJvmArgs(inst.id, FPS_JVM_ARGS).catch(() => {}); // only speed, never block the pack
    const { installed, failed } = await installPack(inst.id, renderer, {
      skipped,
      withClient,
      onProgress: (text, done, total) => (progress = `${text} (${done + 1}/${total})`),
    });
    if (failed.length) toast(t("Nicht installiert: {list}. Du kannst sie später unter „Mods hinzufügen“ nachholen.", { list: failed.join(", ") }), "bad");
    else toast(t("FPS-Paket fertig: {installed} Mods installiert{v}.", { installed, v: withClient ? " + Kubiq Client" : "" }));
    return inst;
  }

  async function create() {
    saving = true;
    saveError = "";
    try {
      if (mode === "fps") onCreated(await createPack());
      else onCreated(await createInstance(name, version, loader, loader === "vanilla" ? null : loaderVersion));
    } catch (e) {
      saveError = String(e);
    } finally {
      saving = false;
      progress = "";
    }
  }

  // The plain `autofocus` attribute doesn't fire for elements added later, so focus by hand.
  function focus(el: HTMLInputElement) {
    requestAnimationFrame(() => el.focus());
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") onClose();
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Schließen")} onclick={onClose}></button>
  <form class="dialog" onsubmit={(e) => { e.preventDefault(); create(); }}>
    <h2>{t("Neue Instanz")}</h2>

    <div class="segmented modes">
      <!-- The FPS pack suggests its own name; going back takes that suggestion away again
           (a name the player typed stays). -->
      <button type="button" class:active={mode === "custom"} onclick={() => { mode = "custom"; if (name === FPS_NAME) name = ""; }}>{t("Eigene Instanz")}</button>
      <button
        type="button"
        class:active={mode === "fps"}
        onclick={() => { mode = "fps"; if (!name.trim()) name = FPS_NAME; }}
      >{t("FPS-Paket")}</button>
    </div>

    <!-- Live preview: the color comes from the name, so typing changes the cover. -->
    <div class="preview">
      <InstanceCover name={name.trim() || "Neue Instanz"} height={84} gameVersion={mode === "fps" ? FPS_GAME_VERSION : version}>
        <div class="preview-text">
          <b>{name.trim() || t("Neue Instanz")}</b>
          <span>{mode === "fps" ? `Fabric, ${FPS_GAME_VERSION}` : `${loaderLabel(loader)}${version ? `, ${version}` : ""}`}</span>
        </div>
      </InstanceCover>
    </div>

    <label>
      <span>{t("Name")}</span>
      <!-- `use:focus` puts the cursor here as soon as the dialog opens. -->
      <input bind:value={name} spellcheck="false" placeholder={t("z. B. Mein 100-Mods-Pack")} maxlength="60" use:focus />
    </label>

    {#if mode === "fps"}
      <div class="field">
        <span>{t("Grafik")}</span>
        <div class="segmented">
          <button type="button" class:active={renderer === "sodium"} onclick={() => { renderer = "sodium"; skipped = []; }}>{t("Sodium (empfohlen)")}</button>
          <button type="button" class:active={renderer === "vulkan"} onclick={() => { renderer = "vulkan"; skipped = []; }}>{t("Vulkan (experimentell)")}</button>
        </div>
      </div>
      <div class="field">
        <span>{t("Mods im Paket (Minecraft {FPS_GAME_VERSION}, Fabric)", { FPS_GAME_VERSION })}</span>
        <ul class="packlist">
          <li>
            <label class="packmod">
              <input type="checkbox" bind:checked={withClient} />
              <span><b>{t("Kubiq Client")}</b> {t("Unser Menü (Rechts-Shift), HUD, Zoom, Toggle-Sprint, dazu eingebaut: Lithium, FerriteCore, C2ME, ScalableLux und weitere Leistungs-Mods.")}</span>
            </label>
          </li>
          {#each packMods as m (m.slug)}
            <li>
              <label class="packmod">
                <input
                  type="checkbox"
                  checked={!skipped.includes(m.slug)}
                  onchange={(e) => (skipped = e.currentTarget.checked ? skipped.filter((x) => x !== m.slug) : [...skipped, m.slug])}
                />
                <span><b>{m.title}</b> {t(m.why)}{#if withClient && m.inClient} <em class="inclient">{m.slug === "krypton" ? t("Nicht mit Kubiq Client (Konflikt mit e4mc)") : t("Im Kubiq Client enthalten")}</em>{/if}</span>
              </label>
            </li>
          {/each}
        </ul>
        <p class="packnote">{t("Dazu stellt Kubiq Java auf ZGC um: die Speicherbereinigung läuft neben dem Spiel statt es anzuhalten (weniger Ruckler, auf schwachen PCs deutlich mehr FPS).")}</p>
      </div>
    {:else}
    <div class="field">
      <span>{t("Mod-Loader")}</span>
      <div class="segmented">
        {#each LOADERS as l}
          <button type="button" class:active={loader === l.id} onclick={() => (loader = l.id)}>{l.label}</button>
        {/each}
      </div>
    </div>

    <label>
      <span>{t("Minecraft-Version")}</span>
      {#if loadError}
        <div class="error">{t("Versionen konnten nicht geladen werden: {loadError}", { loadError })}</div>
      {:else if versions.length === 0}
        <div class="loading">{t("Lade Versionen von Mojang …")}</div>
      {:else}
        <!-- The newest release of each recent update as a picture card; every version stays in the list below. -->
        <div class="dropcards">
          {#each dropCards as c (c.version)}
            <button type="button" class="dropcard" class:active={version === c.version} onclick={() => (version = c.version)}>
              <InstanceCover name={c.drop} gameVersion={c.version} height={58} />
              <span class="dc-text"><b>{c.version}</b><i>{c.drop}</i></span>
            </button>
          {/each}
        </div>
        <Select full bind:value={version} label={t("Minecraft-Version")} options={shown.map((v) => ({ value: v.id, label: v.id, hint: v.kind === "snapshot" ? t("Snapshot") : undefined }))} />
      {/if}
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={showSnapshots} />
      {t("Snapshots anzeigen")}
    </label>

    {#if loader !== "vanilla"}
      <label>
        <span>{t("{v}-Version", { v: loaderLabel(loader) })}</span>
        {#if loaderLoading}
          <div class="loading">{t("Lade {v}-Versionen …", { v: loaderLabel(loader) })}</div>
        {:else if loaderError}
          <div class="error">{loaderError}</div>
        {:else}
          <Select full bind:value={loaderVersion} label={t("{v}-Version", { v: loaderLabel(loader) })} options={loaderVersions.map((lv) => ({ value: lv.id, label: lv.label, hint: lv.recommended ? t("empfohlen") : undefined }))} />
        {/if}
      </label>
    {/if}

    {/if}

    {#if progress}<div class="loading">{progress}</div>{/if}
    {#if saveError}<div class="error">{saveError}</div>{/if}

    <div class="buttons">
      <button type="button" class="btn" onclick={onClose}>{t("Abbrechen")}</button>
      <button type="submit" class="btn primary" disabled={saving || !ready}>
        {saving ? t("Erstelle …") : t("Erstellen")}
      </button>
    </div>
  </form>
</div>

<style>
  .dropcards { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--s2); margin-bottom: var(--s2); }
  .dropcard { display: flex; flex-direction: column; border-radius: var(--radius-sm); overflow: hidden; border: 1px solid var(--border); background: var(--bg-card); text-align: left; transition: border-color 0.15s; }
  .dropcard:hover { border-color: var(--border-strong); }
  .dropcard.active { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .dc-text { display: flex; flex-direction: column; padding: 5px 8px 6px; line-height: 1.25; }
  .dc-text b { font-size: 13px; }
  .dc-text i { font-style: normal; font-size: 11px; color: var(--text-dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .preview { border-radius: var(--radius); overflow: hidden; }
  .preview-text { position: absolute; left: var(--s4); bottom: var(--s3); display: flex; flex-direction: column; max-width: 70%; }
  .preview-text b { font-size: 17px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .preview-text span { font-size: 13px; color: rgb(255 255 255 / 0.75); }
  /* Pinned near the top, not centered: the FPS pack makes the dialog taller, and a centered
     dialog would jump up so the "Eigene Instanz" tab is no longer under the mouse. */
  .overlay { position: fixed; inset: 0; display: grid; justify-items: center; align-items: start; padding-top: 8dvh; overflow-y: auto; z-index: 50; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.6); cursor: default; }
  .dialog {
    position: relative;
    width: min(480px, calc(100vw - 32px));
    margin-bottom: 8dvh;
    background: var(--bg-raised);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--s5);
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    box-shadow: 0 20px 60px rgb(0 0 0 / 0.5);
  }
  h2 { margin: 0; font-size: 20px; }
  label, .field { display: flex; flex-direction: column; gap: 6px; }
  label > span, .field > span { font-size: 13px; font-weight: 600; color: var(--text-dim); }
  .check { flex-direction: row; align-items: center; gap: var(--s2); margin-top: -8px; font-size: 14px; color: var(--text-dim); }

  .segmented { display: flex; flex-wrap: wrap; gap: 6px; }
  .segmented button { padding: 7px var(--s4); border-radius: var(--radius-sm); background: var(--bg-field); border: 1px solid var(--border); font-size: 14px; }
  .segmented button.active { background: var(--accent); color: var(--accent-text); border-color: var(--accent); font-weight: 600; }

  .loading { color: var(--text-dim); padding: 9px 0; }
  .modes { margin-top: calc(-1 * var(--s2)); }
  .packlist { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; max-height: 240px; overflow-y: auto; }
  .packmod { flex-direction: row; align-items: flex-start; gap: var(--s2); font-size: 13px; color: var(--text-dim); padding: 4px 0; cursor: pointer; }
  .packmod input { margin-top: 2px; accent-color: var(--accent); }
  .inclient { font-style: normal; font-size: 11px; color: var(--accent-soft); margin-left: 4px; }
  .packnote { margin: var(--s1) 0 0; font-size: 12px; color: var(--text-dim); }
  .packmod b { color: var(--text); font-weight: 600; }
  .error { color: var(--danger); font-size: 14px; }
  .buttons { display: flex; justify-content: flex-end; gap: var(--s3); margin-top: var(--s1); }
</style>
