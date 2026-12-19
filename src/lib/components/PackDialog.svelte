<script lang="ts">
  import Select from "./Select.svelte";
  import { t } from "$lib/i18n.svelte";
  // Own pack → somewhere: into an existing instance, or a brand-new instance built from it
  // (Minecraft version + loader chosen here, then every item goes in one after another).
  import { createInstance, listGameVersions, listLoaderVersions, loaderLabel, type Collection, type GameVersion, type Instance, type Loader } from "$lib/api";
  import { canTake, installMany, summary } from "$lib/content";
  import { toast } from "$lib/toast.svelte";
  import { untrack } from "svelte";
  import Icon from "./Icon.svelte";
  import { confetti } from "$lib/confetti";

  let {
    pack,
    instances,
    onClose,
    onInstancesChanged,
    onOpenInstance,
  }: {
    pack: Collection;
    instances: Instance[];
    onClose: () => void;
    onInstancesChanged: () => Promise<void>;
    onOpenInstance: (i: Instance) => void;
  } = $props();

  const hasMods = untrack(() => pack.items.some((f) => f.kind === "mod"));
  let where = $state<"existing" | "new">(untrack(() => (instances.length ? "existing" : "new")));
  let targetId = $state(untrack(() => instances.find((i) => !hasMods || canTake(i, "mod"))?.id ?? ""));

  // New instance
  let name = $state(untrack(() => pack.name));
  let versions = $state<GameVersion[]>([]);
  let gameVersion = $state("");
  // Shaders only run with Iris (Fabric/Quilt) or OptiFine, so suggest Fabric for them too.
  const hasShaders = untrack(() => pack.items.some((f) => f.kind === "shader"));
  let loader = $state<Loader>(hasMods || hasShaders ? "fabric" : "vanilla");
  listGameVersions()
    .then((v) => {
      versions = v.filter((x) => x.kind === "release");
      gameVersion ||= versions[0]?.id ?? "";
    })
    .catch((e) => toast(String(e), "bad"));
  const LOADER_CHOICES: Loader[] = hasMods ? ["fabric", "quilt", "neoforge", "forge"] : ["vanilla", "fabric", "quilt", "neoforge", "forge"];

  let busy = $state(false);
  let progress = $state("");
  let failed = $state<{ title: string; reason: string }[]>([]);

  async function go() {
    busy = true;
    failed = [];
    try {
      let inst: Instance | undefined;
      if (where === "existing") {
        inst = instances.find((i) => i.id === targetId);
        if (!inst) return;
      } else {
        progress = t("Lege Instanz an …");
        let lv: string | null = null;
        if (loader !== "vanilla") {
          const list = await listLoaderVersions(loader, gameVersion);
          lv = (list.find((l) => l.recommended) ?? list[0])?.id ?? null;
          if (!lv) throw new Error(t("{v} gibt es nicht für Minecraft {gameVersion}.", { v: loaderLabel(loader), gameVersion }));
        }
        inst = await createInstance(name.trim() || pack.name, gameVersion, loader, lv);
        await onInstancesChanged();
      }
      const target = inst;
      const r = await installMany(target, pack.items, (n, total, title) => (progress = title ? `${n + 1}/${total}: ${title}` : ""));
      toast(summary(target.name, r), r.failed.length ? "bad" : "ok", { label: t("Öffnen"), run: () => onOpenInstance(target) });
      if (r.failed.length) failed = r.failed;
      else { confetti(); onClose(); } // everything arrived: celebrate once
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      busy = false;
      progress = "";
    }
  }
</script>

<div class="backdrop" role="presentation" onclick={(e) => { if (e.target === e.currentTarget && !busy) onClose(); }}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={t("Pack verwenden")}>
    <div class="top">
      <div>
        <span class="eyebrow">{t("Pack verwenden")}</span>
        <h2>{pack.name}</h2>
        <span class="dim">{pack.items.length} {pack.items.length === 1 ? t("Eintrag") : t("Einträge")}</span>
      </div>
      <button class="icon-btn" aria-label={t("Schließen")} disabled={busy} onclick={onClose}><Icon name="close" size={18} /></button>
    </div>

    <div class="seg" role="radiogroup" aria-label={t("Wohin")}>
      <button type="button" role="radio" aria-checked={where === "existing"} class:on={where === "existing"} disabled={!instances.length} onclick={() => (where = "existing")}>{t("In eine Instanz")}</button>
      <button type="button" role="radio" aria-checked={where === "new"} class:on={where === "new"} onclick={() => (where = "new")}>{t("Neue Instanz")}</button>
    </div>

    {#if where === "existing"}
      <label class="field">
        <span>{t("Instanz")}</span>
        <Select full bind:value={targetId} label={t("Instanz")} options={instances.map((i) => ({ value: i.id, label: i.name, hint: hasMods && !canTake(i, "mod") ? t("keine Mods möglich") : `${loaderLabel(i.loader)} ${i.gameVersion}`, disabled: hasMods && !canTake(i, "mod") }))} />
      </label>
      <p class="dim small">{t("Für jede Mod wird die passende Version gesucht. Was es für diese Instanz nicht gibt, wird übersprungen.")}</p>
    {:else}
      <label class="field"><span>{t("Name")}</span><input maxlength="60" bind:value={name} /></label>
      <div class="row">
        <label class="field"><span>{t("Minecraft")}</span>
          <Select full bind:value={gameVersion} label={t("Minecraft")} options={versions.map((v) => ({ value: v.id, label: v.id }))} />
        </label>
        <label class="field"><span>{t("Loader")}</span>
          <Select full bind:value={loader} label={t("Loader")} options={LOADER_CHOICES.map((l) => ({ value: l, label: loaderLabel(l) }))} />
        </label>
      </div>
      <p class="dim small">{t("Tipp: Nimm eine Version, für die es deine Mods gibt. Neueste Versionen haben oft noch nicht alle.{v}", { v: hasShaders ? t(" Für Shader brauchst du noch Iris als Mod.") : "" })}</p>
    {/if}

    {#if failed.length}
      <div class="failed">
        <b>{t("Nicht passend ({length}):", { length: failed.length })}</b>
        <ul>{#each failed as f (f.title)}<li><span>{f.title}</span> <i>{f.reason}</i></li>{/each}</ul>
      </div>
    {/if}

    <div class="actions">
      <button class="btn" disabled={busy} onclick={onClose}>{failed.length ? t("Fertig") : t("Abbrechen")}</button>
      <button class="btn primary" disabled={busy || (where === "existing" ? !targetId : !gameVersion)} onclick={go}>
        {#if busy}{progress || t("Arbeite …")}{:else if where === "existing"}<Icon name="download" size={16} /> {t("Installieren")}{:else}<Icon name="plus" size={16} /> {t("Instanz erstellen")}{/if}
      </button>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; background: oklch(0.1 0.01 295 / 0.55); }
  .dialog { width: min(520px, calc(100vw - 32px)); max-height: calc(100dvh - 48px); overflow-y: auto; display: flex; flex-direction: column; gap: var(--s4); padding: var(--s5); background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--depth-pop); }
  .top { display: flex; justify-content: space-between; align-items: flex-start; }
  .eyebrow { font-size: 12px; font-weight: 600; color: var(--text-faint); }
  h2 { margin: 2px 0; font-size: 20px; }
  .dim { color: var(--text-dim); font-size: 13px; }
  .small { margin: 0; font-size: 12px; }
  .seg { display: flex; gap: 2px; background: var(--bg-field); border: 1px solid var(--border); border-radius: 12px; padding: 3px; }
  .seg button { flex: 1; padding: 8px 0; border-radius: 9px; font-weight: 600; color: var(--text-dim); }
  .seg button.on { background: var(--selected); color: var(--selected-text); border-color: transparent; }
  .field { display: flex; flex-direction: column; gap: 6px; flex: 1; }
  .field span { font-size: 12px; font-weight: 600; color: var(--text-dim); }
  .row { display: flex; gap: var(--s3); }
  .failed { padding: var(--s3) var(--s4); border-radius: var(--radius); background: var(--bg-hover); font-size: 13px; }
  .failed ul { margin: 6px 0 0; padding-left: 18px; }
  .failed i { color: var(--text-faint); font-style: normal; font-size: 12px; }
  .actions { display: flex; justify-content: flex-end; gap: var(--s2); }
</style>
