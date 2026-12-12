<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  import { KIND_TEXT } from "$lib/content";
  // "Zu Modpack hinzufügen": a mod from Entdecken goes into an instance the player picks here.
  // Instances the mod has a version for come first; Kubiq picks the newest fitting version
  // on its own, but every version can be chosen by hand (with a warning if it doesn't fit).
  // The same version can also just be saved as a .jar file ("Als Datei speichern").
  import {
    downloadModFile,
    installMod,
    installContent,
    listInstalledMods,
    loaderLabel,
    projectVersions,
    type Instance,
    type VersionInfo,
  } from "$lib/api";
  import { toast } from "$lib/toast.svelte";
  import { untrack } from "svelte";
  import { instanceHue } from "./InstanceCover.svelte";
  import Icon from "./Icon.svelte";
  import ModIcon from "./ModIcon.svelte";

  let {
    project,
    kind = "mod",
    instances,
    onClose,
    onInstalled,
  }: {
    project: { id: string; title: string; iconUrl: string | null };
    /** Resource packs only depend on the Minecraft version and work in every instance. */
    kind?: "mod" | "resourcepack" | "shader";
    /** Instances with a mod loader. */
    instances: Instance[];
    onClose: () => void;
    onInstalled?: (instanceId: string) => void;
  } = $props();

  let versions = $state<VersionInfo[] | null>(null);
  let loadError = $state("");
  // The dialog is opened for one project; it is closed, not reused, for another one.
  projectVersions(untrack(() => project.id))
    .then((v) => (versions = v))
    .catch((e) => (loadError = String(e)));

  /** Does this version run on that instance? Quilt also loads Fabric mods. */
  function fits(v: VersionInfo, i: Instance) {
    if (kind !== "mod") return v.game_versions.includes(i.gameVersion);
    const loaderOk = v.loaders.includes(i.loader) || (i.loader === "quilt" && v.loaders.includes("fabric"));
    return loaderOk && v.game_versions.includes(i.gameVersion);
  }
  /** Newest fitting version, releases before betas (Modrinth lists newest first). */
  function best(i: Instance) {
    const ok = (versions ?? []).filter((v) => fits(v, i));
    return ok.find((v) => v.version_type === "release") ?? ok[0];
  }

  // Instances that already have this mod.
  let has = $state(new Set<string>());
  for (const i of untrack(() => instances)) {
    listInstalledMods(i.id)
      .then((list) => {
        if (list.some((m) => m.projectId === untrack(() => project.id))) has = new Set([...has, i.id]);
      })
      .catch(() => {});
  }

  const rows = $derived(
    instances
      .map((i) => ({ inst: i, pick: versions ? best(i) : undefined }))
      .sort((a, b) => Number(!!b.pick) - Number(!!a.pick)),
  );

  let chosenId = $state<string | null>(null);
  let versionId = $state("");
  const chosen = $derived(instances.find((i) => i.id === chosenId) ?? null);
  const version = $derived(versions?.find((v) => v.id === versionId) ?? null);
  const mismatch = $derived(!!chosen && !!version && !fits(version, chosen));

  // Without a chosen instance the version box shows the newest release for "Als Datei speichern".
  $effect(() => {
    if (!versions || versionId) return;
    versionId = (versions.find((v) => v.version_type === "release") ?? versions[0])?.id ?? "";
  });

  function choose(i: Instance) {
    chosenId = i.id;
    const b = best(i);
    if (b) versionId = b.id;
  }

  let working = $state<"install" | "file" | null>(null);

  async function install() {
    if (!chosen || !version) return;
    working = "install";
    try {
      if (kind !== "mod") {
        await installContent(kind, chosen.id, project.id, version.id);
        toast(t("{title} liegt jetzt in „{name}“. {enable}", { title: project.title, name: chosen.name, enable: t(KIND_TEXT[kind].enable) }));
      } else {
        const added = await installMod(chosen.id, project.id, version.id);
        const deps = added.filter((m) => m.dependency).map((m) => m.title);
        toast(t("{title} ist jetzt in „{name}“.", { title: project.title, name: chosen.name }) + (deps.length ? t(" Automatisch dazu: {list}.", { list: deps.join(", ") }) : ""));
      }
      onInstalled?.(chosen.id);
      onClose();
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      working = null;
    }
  }

  async function saveFile() {
    if (!version) return;
    working = "file";
    try {
      const path = await downloadModFile(version.id);
      if (path) toast(t("Gespeichert: {path}", { path }));
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      working = null;
    }
  }

  function label(v: VersionInfo) {
    const games = v.game_versions.length > 2 ? `${v.game_versions[0]} – ${v.game_versions[v.game_versions.length - 1]}` : v.game_versions.join(", ");
    const tag = v.version_type === "release" ? "" : ` (${v.version_type === "beta" ? "Beta" : "Alpha"})`;
    if (kind !== "mod") return `${v.version_number}${tag} · ${games}`;
    return `${v.version_number}${tag} · ${games} · ${v.loaders.map((l) => loaderLabel(l as Instance["loader"])).join("/")}`;
  }
</script>

<div class="overlay">
  <button class="backdrop" aria-label={t("Schließen")} onclick={onClose}></button>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={t("Zu Modpack hinzufügen")}>
    <header>
      <ModIcon url={project.iconUrl} title={project.title} size={44} />
      <div>
        <span class="eyebrow">{kind === "mod" ? t("Zu Modpack hinzufügen") : t("{kind} hinzufügen", { kind: t(KIND_TEXT[kind].one) })}</span>
        <h2>{project.title}</h2>
      </div>
      <button class="icon-btn" aria-label={t("Schließen")} onclick={onClose}><Icon name="close" /></button>
    </header>

    {#if loadError}
      <p class="error">{loadError}</p>
    {:else if !versions}
      <p class="dim">{t("Lade Versionen …")}</p>
    {:else}
      <div class="list" role="listbox" aria-label={t("Instanz")}>
        {#if instances.length === 0}
          <p class="dim">{kind !== "mod" ? t("Noch keine Instanz. Du kannst die Datei aber speichern.") : t("Noch keine Instanz mit Mod-Loader. Du kannst die Mod aber als Datei speichern.")}</p>
        {/if}
        {#each rows as r (r.inst.id)}
          <button class="row" class:on={chosenId === r.inst.id} class:off={!r.pick} role="option" aria-selected={chosenId === r.inst.id} onclick={() => choose(r.inst)}>
            <span class="tile" style="background: hsl({instanceHue(r.inst.name)} 32% 30%)">{r.inst.name.charAt(0).toUpperCase()}</span>
            <span class="text">
              <b>{r.inst.name}</b>
              <span>{loaderLabel(r.inst.loader)} {r.inst.gameVersion}</span>
            </span>
            <span class="state">
              {#if has.has(r.inst.id)}{t("Schon drin")}{:else if r.pick}{r.pick.version_number}{:else}{t("Keine passende Version")}{/if}
            </span>
          </button>
        {/each}
      </div>

      <label class="version">
        <span>{t("Version")}</span>
        <select bind:value={versionId}>
          {#each versions as v (v.id)}
            <option value={v.id}>{label(v)}{chosen && fits(v, chosen) ? "  ✓" : ""}</option>
          {/each}
        </select>
      </label>
      {#if mismatch && chosen && version}
        <p class="warn">
          {t("Diese Version ist nicht für {v} {gameVersion} gemacht und startet dort vielleicht nicht. Der Mod-Check zeigt dir danach, ob es Probleme gibt.", { v: loaderLabel(chosen.loader), gameVersion: chosen.gameVersion })}
        </p>
      {/if}

      <footer>
        <button class="btn" disabled={!version || working !== null} onclick={saveFile}>
          <Icon name="download" size={16} /> {working === "file" ? t("Lade …") : t("Als Datei speichern")}
        </button>
        <button class="btn primary" disabled={!chosen || !version || working !== null || (chosen && has.has(chosen.id))} onclick={install}>
          <Icon name="plus" size={16} /> {working === "install" ? t("Installiere …") : chosen ? t("In „{name}“ installieren", { name: chosen.name }) : t("Instanz wählen")}
        </button>
      </footer>
    {/if}
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 50; }
  .backdrop { position: absolute; inset: 0; background: oklch(0 0 0 / 0.6); cursor: default; }
  /* Dialog radius 20, padding 20: rows inside use 12 (concentric-ish, rows sit 8px in the list). */
  .dialog {
    position: relative;
    width: min(560px, calc(100vw - 48px));
    max-height: calc(100dvh - 48px);
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    padding: 20px;
    background: var(--bg-raised);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--depth-pop);
  }
  header { display: flex; align-items: center; gap: var(--s3); }
  header > div { flex: 1; min-width: 0; }
  .eyebrow { font-size: 12px; font-weight: 600; color: var(--text-faint); }
  h2 { margin: 0; font-size: 18px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .list { display: flex; flex-direction: column; gap: 4px; overflow-y: auto; max-height: 320px; padding: 4px; margin: -4px; }
  .row { display: flex; align-items: center; gap: var(--s3); padding: 8px; border-radius: 12px; text-align: left; border: 1px solid transparent; }
  .row:hover { background: var(--bg-hover); }
  .row.on { background: var(--bg-hover); border-color: var(--accent); }
  .row.off .text, .row.off .tile { opacity: 0.55; }
  .tile { width: 36px; height: 36px; border-radius: 8px; display: grid; place-items: center; font-weight: 700; color: #fff; flex: none; }
  .text { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .text b { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .text span, .state { font-size: 12px; color: var(--text-dim); }
  .state { white-space: nowrap; }
  .version { display: flex; flex-direction: column; gap: 4px; }
  .version span { font-size: 12px; font-weight: 600; color: var(--text-faint); }
  .version select { width: 100%; }
  /* Not orange: green/orange/red belong to the mod check only. */
  .warn { margin: 0; font-size: 13px; color: var(--accent-soft); }
  .error { color: var(--danger); margin: 0; }
  .dim { color: var(--text-dim); margin: 0; }
  footer { display: flex; justify-content: space-between; gap: var(--s2); }
  footer .btn.primary { max-width: 70%; overflow: hidden; text-overflow: ellipsis; }
</style>
