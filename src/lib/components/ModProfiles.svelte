<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Mod profiles: save which mods are on/off as "PvP", "Bauen" …, switch back with one click.
  // Logic in src-tauri/src/mods.rs (mod-profiles.json next to instance.json).
  import { applyModProfile, deleteModProfile, listModProfiles, saveModProfile } from "$lib/api";
  import { toast } from "$lib/toast.svelte";
  import Icon from "./Icon.svelte";

  let { instanceId, disabled = false, onApplied }: { instanceId: string; disabled?: boolean; onApplied: () => void } = $props();

  let open = $state(false);
  let names = $state<string[]>([]);
  let newName = $state("");
  let busy = $state(false);
  let input = $state<HTMLInputElement>();

  async function load() {
    names = await listModProfiles(instanceId).catch(() => []);
  }
  $effect(() => {
    void instanceId;
    load();
  });
  // autofocus doesn't work on elements added later in the webview: focus by hand.
  $effect(() => {
    if (open) input?.focus();
  });

  async function run(job: () => Promise<void>, ok: string) {
    busy = true;
    try {
      await job();
      toast(ok, "ok");
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      busy = false;
    }
  }

  const save = () => {
    const name = newName.trim();
    if (!name) return;
    run(async () => {
      await saveModProfile(instanceId, name);
      newName = "";
      await load();
    }, t("Profil „{name}“ gespeichert.", { name }));
  };
  const apply = (name: string) =>
    run(async () => {
      await applyModProfile(instanceId, name);
      open = false;
      onApplied();
    }, t("Profil „{name}“ ist aktiv.", { name }));
  const remove = (name: string) =>
    run(async () => {
      await deleteModProfile(instanceId, name);
      await load();
    }, t("Profil „{name}“ gelöscht.", { name }));
</script>

<div class="wrap">
  <button class="btn" class:on={open} {disabled} aria-expanded={open} onclick={() => (open = !open)} title={t("Gespeicherte Mod-Auswahlen, z. B. PvP oder Bauen")}>
    <Icon name="sliders" size={16} /> {t("Profile")}{#if names.length} <span class="n">{names.length}</span>{/if}
  </button>
  {#if open}
    <button class="menu-backdrop" aria-label={t("Schließen")} onclick={() => (open = false)}></button>
    <div class="menu" role="menu">
      {#if names.length}
        {#each names as name (name)}
          <div class="item">
            <button class="apply" role="menuitem" disabled={busy} onclick={() => apply(name)}>{name}</button>
            <button class="x" disabled={busy} aria-label={t("„{name}“ löschen", { name })} title={t("Löschen")} onclick={() => remove(name)}><Icon name="close" size={14} /></button>
          </div>
        {/each}
        <div class="sep"></div>
      {:else}
        <p class="hint">{t("Speichere, welche Mods gerade an und aus sind. Später schaltest du mit einem Klick zurück.")}</p>
      {/if}
      <form class="new" onsubmit={(e) => { e.preventDefault(); save(); }}>
        <input bind:this={input} bind:value={newName} maxlength="40" placeholder={t("Name, z. B. PvP")} aria-label={t("Name des Profils")} />
        <button class="btn small primary" disabled={busy || !newName.trim()}>{t("Speichern")}</button>
      </form>
    </div>
  {/if}
</div>

<style>
  .wrap { position: relative; }
  .n { color: var(--text-faint); font-weight: 500; }
  .menu-backdrop { position: fixed; inset: 0; background: none; border: 0; z-index: 20; cursor: default; }
  .menu {
    position: absolute; right: 0; top: calc(100% + var(--s1)); z-index: 21; width: 260px;
    background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius);
    box-shadow: 0 12px 32px rgb(0 0 0 / 0.35); padding: var(--s2); display: flex; flex-direction: column; gap: 2px;
    transform-origin: top right;
  }
  .item { display: flex; align-items: center; }
  .apply { flex: 1; text-align: left; background: none; border: 0; color: var(--text); font: inherit; padding: var(--s2); border-radius: 8px; cursor: pointer; }
  .apply:hover { background: var(--bg-tint); }
  .x { background: none; border: 0; color: var(--text-faint); padding: var(--s2); border-radius: 8px; cursor: pointer; display: inline-flex; }
  .x:hover { color: var(--danger); }
  .sep { height: 1px; background: var(--border); margin: var(--s1) 0; }
  .hint { margin: var(--s1) var(--s2) var(--s2); color: var(--text-dim); font-size: 13px; }
  .new { display: flex; gap: var(--s2); padding: var(--s1); }
  .new input { flex: 1; min-width: 0; }
</style>
