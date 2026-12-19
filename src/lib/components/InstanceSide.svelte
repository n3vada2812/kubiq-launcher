<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Side panel of the library (Prism style): the selected instance with a big Play button
  // and every action below it. Replaces the old per-tile "…" menu.
  import { loaderLabel, pickInstanceCover, playtime, timeAgo, removeInstanceCover, shortLoaderVersion, type Instance } from "$lib/api";
  import { forgetCover, loadCover } from "$lib/covers";
  import { toast } from "$lib/toast.svelte";
  import type { InstanceRun } from "$lib/game.svelte";
  import Icon from "./Icon.svelte";
  import InstanceCover from "./InstanceCover.svelte";

  let {
    instance,
    run,
    updates = 0,
    coverVersion = 0,
    onPlay,
    onStop,
    onOpen,
    onShowLog,
    onShowCrash,
    onOpenFolder,
    onDuplicate,
    onMoveToFolder,
    onDelete,
    onCoverChanged,
  }: {
    instance: Instance;
    run: InstanceRun | undefined;
    /** Number of mod updates found in the background (0 = no hint). */
    updates?: number;
    coverVersion?: number;
    onPlay: () => void;
    onStop: () => void;
    /** Opens the instance page (mods, configs, worlds …). */
    onOpen: () => void;
    onShowLog: () => void;
    onShowCrash: () => void;
    onOpenFolder: () => void;
    onDuplicate: () => void;
    onMoveToFolder: () => void;
    onDelete: () => void;
    /** The picture was changed or reset: grid icons reload it. */
    onCoverChanged: () => void;
  } = $props();

  let coverUrl = $state<string | null>(null);
  $effect(() => {
    const id = instance.id;
    void coverVersion;
    if (!instance.hasCover) { coverUrl = null; return; }
    loadCover(id).then((url) => { if (instance.id === id) coverUrl = url; });
  });

  async function changeCover() {
    try {
      if (await pickInstanceCover(instance.id)) {
        forgetCover(instance.id);
        onCoverChanged();
        toast(t("Neues Bild für „{name}“.", { name: instance.name }));
      }
    } catch (e) {
      toast(String(e), "bad");
    }
  }
  async function resetCover() {
    await removeInstanceCover(instance.id).catch(() => {});
    forgetCover(instance.id);
    onCoverChanged();
  }

  const check = $derived(instance.loader === "vanilla" ? null : instance.lastCheck);
  const checkTone = $derived(!check ? null : check.errors > 0 ? "bad" : check.warnings > 0 ? "warn" : "ok");
  const checkText = $derived(
    !check ? "" : check.errors === 1 ? t("Mod-Check: 1 Fehler") : check.errors > 0 ? t("Mod-Check: {errors} Fehler", { errors: check.errors }) : check.warnings > 0 ? t("Mod-Check: {warnings} {v}", { warnings: check.warnings, v: check.warnings === 1 ? t("Warnung") : t("Warnungen") }) : "", // all good = say nothing (owner: no "all good" line)
  );
  const busy = $derived(run?.state === "preparing" || run?.state === "running");
  const percent = $derived(run && run.total > 0 ? Math.round((run.done / run.total) * 100) : null);
  const played = $derived(playtime(instance.playtimeSecs ?? 0));
</script>

<aside class="side">
  <div class="art">
    {#if coverUrl}<img src={coverUrl} alt="" />{:else}<InstanceCover name={instance.name} height="100%" variant="panel" gameVersion={instance.gameVersion} />{/if}
  </div>
  <div class="body">
  <h2 title={instance.name}>{instance.name}</h2>
  <p class="facts" title={instance.loaderVersion ? `${loaderLabel(instance.loader)} ${shortLoaderVersion(instance)}` : ""}>
    {loaderLabel(instance.loader)} {instance.gameVersion}{instance.loader !== "vanilla" ? `, ${instance.modCount} ${instance.modCount === 1 ? t("Mod") : t("Mods")}` : ""}
  </p>
  <p class="when">{timeAgo(instance.lastPlayed)}{played ? `, ${played}` : ""}</p>
  {#if checkText}<p class="check {checkTone}">{checkText}</p>{/if}

  <!-- While the game runs, the button becomes "Beenden": never a second start. -->
  {#if run?.state === "preparing"}
    <div class="progress">
      <div class="stage">{run.stage}{percent !== null ? ` (${percent} %)` : ""}</div>
      <div class="bar"><div class="fill" class:indeterminate={percent === null} style="width: {percent ?? 30}%"></div></div>
    </div>
  {:else if run?.state === "running"}
    <button class="btn big stop" onclick={onStop}><Icon name="stop" size={16} /> {t("Beenden")}</button>
  {:else}
    <button class="btn big primary" onclick={onPlay}><Icon name="play" size={18} /> {t("Spielen")}</button>
  {/if}
  {#if run?.state === "crashed"}
    <button class="btn warnbtn" onclick={onShowCrash}><Icon name="alert" size={16} /> {t("Abgestürzt? Daran lag's")}</button>
  {:else if run?.state === "failed" && run.message}
    <p class="failed" title={run.message}>{run.message}</p>
  {/if}

  <div class="actions">
    <button class="act" onclick={onOpen}><Icon name="cube" size={16} /> {t("Mods & Einstellungen")}</button>
    {#if updates > 0}
      <button class="act upd" onclick={onOpen}><Icon name="download" size={16} /> {updates === 1 ? t("1 Mod-Update") : t("{n} Mod-Updates", { n: updates })}</button>
    {/if}
    <hr />
    <button class="act" onclick={onShowLog}><Icon name="log" size={16} /> {t("Log anzeigen")}</button>
    <button class="act" onclick={onOpenFolder}><Icon name="folder" size={16} /> {t("Ordner öffnen")}</button>
    <hr />
    <button class="act" onclick={onDuplicate}><Icon name="copy" size={16} /> {t("Duplizieren")}</button>
    <button class="act" onclick={onMoveToFolder}><Icon name="folder" size={16} /> {t("In Ordner …")}</button>
    <button class="act" onclick={changeCover}><Icon name="import" size={16} /> {t("Bild ändern …")}</button>
    {#if coverUrl}<button class="act" onclick={resetCover}><Icon name="undo" size={16} /> {t("Standardbild")}</button>{/if}
    <hr />
    <button class="act danger" disabled={busy} onclick={onDelete}><Icon name="trash" size={16} /> {t("Löschen")}</button>
  </div>
  </div>
</aside>

<style>
  .side {
    position: sticky;
    top: var(--s4);
    width: 288px;
    flex: none;
    align-self: flex-start;
    display: flex;
    flex-direction: column;
    max-height: calc(100dvh - 84px);
    scrollbar-width: none;
    overflow-y: auto;
    background: var(--bg-raised, var(--bg-card));
    border-radius: var(--radius-lg, 16px);
    box-shadow: var(--depth);
  }
  .art { height: 120px; flex: none; }
  .body { display: flex; flex-direction: column; padding: var(--s4); }
  .art img { width: 100%; height: 100%; object-fit: cover; display: block; }
  h2 { margin: 0; font-size: 20px; line-height: 1.25; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .facts { margin: 4px 0 0; font-size: 13px; color: var(--text-dim); }
  .when { margin: 2px 0 0; font-size: 13px; color: var(--text-faint); }
  .check { margin: var(--s2) 0 0; font-size: 13px; font-weight: 700; }
  .check.ok { color: var(--ok); }
  .check.warn { color: var(--warn-text); }
  .check.bad { color: var(--danger-text); }

  .btn.big { margin-top: var(--s4); flex: none; height: 46px; border-radius: 12px; justify-content: center; font-size: 16px; font-weight: 700; }
  .btn.stop { background: var(--bg-active); }
  .btn.stop:hover { background: oklch(0.45 0.15 25); color: #fff; }
  .warnbtn { margin-top: var(--s2); justify-content: center; color: var(--danger-text); }
  .failed { margin: var(--s2) 0 0; font-size: 12.5px; color: var(--text-dim); padding: 8px 10px; border-radius: 10px; background: var(--bg-hover); overflow: hidden; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; }
  .progress { margin-top: var(--s4); display: flex; flex-direction: column; gap: 6px; }
  .stage { font-size: 12.5px; color: var(--text-dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .bar { height: 6px; background: var(--bg-active); border-radius: 3px; overflow: hidden; }
  .fill { height: 100%; background: var(--accent); transition: width 0.25s ease; }
  .fill.indeterminate { animation: slide 1.2s ease-in-out infinite; }
  @keyframes slide { from { transform: translateX(-100%); } to { transform: translateX(330%); } }

  .actions { display: flex; flex-direction: column; gap: 1px; margin: var(--s3) calc(var(--s2) * -1) calc(var(--s2) * -1); }
  hr { width: calc(100% - var(--s4)); margin: 4px auto; border: 0; border-top: 1px solid var(--border); }
  .act { display: flex; align-items: center; gap: var(--s2); flex: none; height: 30px; padding: 0 var(--s2); border-radius: var(--radius-sm); color: var(--text-dim); font-size: 13.5px; text-align: left; }
  .act:hover:not(:disabled) { background: var(--bg-hover); color: var(--text); }
  .act:disabled { opacity: 0.5; cursor: default; }
  .act.upd { color: var(--accent-soft); font-weight: 600; }
  .act.danger { color: var(--danger-text); }
  @media (max-width: 960px) { .side { width: 232px; } }
</style>
