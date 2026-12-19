<script lang="ts">
  // Bell next to the logo. Above: what is waiting right now (new Kubiq version, mod updates per
  // instance). Below: the history of notices (every toast, see notify.svelte.ts).
  import { t } from "$lib/i18n.svelte";
  import type { Instance } from "$lib/api";
  import { clearNotes, markSeen, notes, unread } from "$lib/notify.svelte";
  import { updateCounts } from "$lib/updates.svelte";
  import { selfUpdate } from "$lib/selfupdate.svelte";
  import Icon from "./Icon.svelte";

  let { instances, onOpenInstance }: { instances: Instance[]; onOpenInstance: (i: Instance) => void } = $props();

  let open = $state(false);
  const pending = $derived(instances.filter((i) => (updateCounts[i.id] ?? 0) > 0));
  const kubiqUpdate = $derived(selfUpdate.info ? selfUpdate.info.version : null);
  const count = $derived(unread() + pending.length + (kubiqUpdate ? 1 : 0));

  function toggle() {
    open = !open;
    if (open) markSeen();
  }

  function ago(ms: number): string {
    const min = Math.floor((Date.now() - ms) / 60000);
    if (min < 1) return t("gerade eben");
    if (min < 60) return t("vor {n} Min.", { n: min });
    const h = Math.floor(min / 60);
    if (h < 24) return t("vor {n} Std.", { n: h });
    return new Date(ms).toLocaleDateString();
  }
</script>

<svelte:window onkeydown={(e) => open && e.key === "Escape" && (open = false)} />

<div class="wrap">
  <button class="bell" class:on={open} aria-label={t("Mitteilungen")} title={t("Mitteilungen")} aria-expanded={open} onclick={toggle}>
    <Icon name="bell" size={18} />
    {#if count}<span class="badge">{count > 9 ? "9+" : count}</span>{/if}
  </button>
  {#if open}
    <button class="menu-backdrop" aria-label={t("Schließen")} onclick={() => (open = false)}></button>
    <div class="panel menu" role="dialog" aria-label={t("Mitteilungen")}>
      <div class="head">
        <b>{t("Mitteilungen")}</b>
        {#if notes.list.length}<button class="clear" onclick={clearNotes}>{t("Leeren")}</button>{/if}
      </div>
      {#if kubiqUpdate}
        <div class="item wait"><Icon name="download" size={16} /><span>{t("Kubiq {version} ist raus. Unten links installieren.", { version: kubiqUpdate })}</span></div>
      {/if}
      {#each pending as i (i.id)}
        <button class="item wait" onclick={() => { open = false; onOpenInstance(i); }}>
          <Icon name="refresh" size={16} />
          <span>{updateCounts[i.id] === 1 ? t("1 Mod-Update für „{name}“", { name: i.name }) : t("{n} Mod-Updates für „{name}“", { n: updateCounts[i.id], name: i.name })}</span>
        </button>
      {/each}
      {#if notes.list.length}
        <div class="list">
          {#each notes.list as n (n.id)}
            <div class="item" class:bad={n.tone === "bad"}>
              <Icon name={n.tone === "bad" ? "alert" : "check"} size={16} />
              <span class="text">{n.text}</span>
              <span class="time">{ago(n.time)}</span>
            </div>
          {/each}
        </div>
      {:else if !pending.length && !kubiqUpdate}
        <p class="empty">{t("Nichts Neues. Installationen, Fehler und Updates tauchen hier auf.")}</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .wrap { position: relative; }
  .bell { position: relative; width: 34px; height: 34px; display: grid; place-items: center; border-radius: var(--radius-sm); color: var(--text-dim); }
  .bell:hover, .bell.on { background: var(--bg-hover); color: var(--text); }
  .badge { position: absolute; top: 2px; right: 1px; min-width: 16px; height: 16px; padding: 0 4px; border-radius: 999px; background: var(--accent); color: #fff; font-size: 10px; font-weight: 700; display: grid; place-items: center; }
  .menu-backdrop { position: fixed; inset: 0; z-index: 40; cursor: default; background: none; border: none; }
  .panel { position: absolute; right: 0; top: calc(100% + 6px); z-index: 41; width: 340px; max-height: 440px; overflow-y: auto; background: var(--bg-raised); border: 1px solid var(--border); border-radius: 14px; box-shadow: var(--depth-pop); padding: 6px; display: flex; flex-direction: column; gap: 2px; }
  .head { display: flex; justify-content: space-between; align-items: center; padding: 6px 8px 8px; }
  .clear { font-size: 12px; color: var(--text-faint); }
  .clear:hover { color: var(--text); }
  .item { display: flex; align-items: flex-start; gap: var(--s2); padding: 8px; border-radius: 8px; font-size: 13px; color: var(--text-dim); text-align: left; }
  .item :global(svg) { flex-shrink: 0; margin-top: 1px; }
  .item.wait { color: var(--text); background: var(--bg-tint); }
  button.item:hover { background: var(--bg-hover); }
  .item.bad :global(svg) { color: var(--danger); }
  .text { flex: 1; min-width: 0; white-space: pre-line; overflow-wrap: anywhere; }
  .time { font-size: 11px; color: var(--text-faint); white-space: nowrap; }
  .list { display: flex; flex-direction: column; gap: 2px; margin-top: 4px; }
  .empty { margin: 0; padding: 8px 8px 12px; font-size: 13px; color: var(--text-faint); }
</style>
