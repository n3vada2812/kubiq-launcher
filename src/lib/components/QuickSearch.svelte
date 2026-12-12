<script lang="ts">
  // Strg+K: one box to jump anywhere. Type a few letters, Enter opens the highlighted entry:
  // an instance, a page, or "search mods for …" in Entdecken. Arrow keys move, Esc closes.
  import { t } from "$lib/i18n.svelte";
  import type { Instance } from "$lib/api";
  import Icon, { type IconName } from "./Icon.svelte";

  type Page = "client" | "library" | "browse" | "manager" | "settings";
  let {
    instances,
    onGo,
    onOpen,
    onSearchMods,
    onNewInstance,
    onClose,
  }: {
    instances: Instance[];
    onGo: (p: Page) => void;
    onOpen: (i: Instance) => void;
    onSearchMods: (q: string) => void;
    onNewInstance: () => void;
    onClose: () => void;
  } = $props();

  let q = $state("");
  let active = $state(0);
  let input: HTMLInputElement;
  $effect(() => input.focus()); // autofocus doesn't work on elements added later (webview)

  interface Entry { key: string; label: string; hint: string; icon: IconName; run: () => void }

  const PAGES: { id: Page; label: string; icon: IconName }[] = [
    { id: "client", label: "Kubiq Client", icon: "cube" },
    { id: "library", label: "Bibliothek", icon: "library" },
    { id: "browse", label: "Entdecken", icon: "search" },
    { id: "manager", label: "Manager", icon: "star" },
    { id: "settings", label: "Einstellungen", icon: "settings" },
  ];

  // Lowercase without accents/umlauts, so "uber" finds "Über".
  const norm = (s: string) => s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");

  const entries = $derived.by<Entry[]>(() => {
    const n = norm(q.trim());
    const hit = (s: string) => !n || norm(s).includes(n);
    const list: Entry[] = [];
    for (const i of instances.filter((i) => !i.managed && hit(i.name)).slice(0, 6)) {
      list.push({ key: "i:" + i.id, label: i.name, hint: `${i.gameVersion} · ${t("Instanz")}`, icon: "cube", run: () => onOpen(i) });
    }
    for (const p of PAGES.filter((p) => hit(t(p.label)))) {
      list.push({ key: "p:" + p.id, label: t(p.label), hint: t("Seite"), icon: p.icon, run: () => onGo(p.id) });
    }
    if (hit(t("Neue Instanz"))) list.push({ key: "new", label: t("Neue Instanz"), hint: t("Aktion"), icon: "plus", run: onNewInstance });
    // Always offered once something is typed: search Modrinth for it.
    if (n) list.push({ key: "mods", label: t("Mods suchen: „{q}“", { q: q.trim() }), hint: t("Entdecken"), icon: "search", run: () => onSearchMods(q.trim()) });
    return list;
  });

  // Typing changes the list: start again at the top.
  $effect(() => { q; active = 0; });

  function choose(e: Entry | undefined) {
    if (!e) return;
    onClose();
    e.run();
  }

  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") { e.preventDefault(); active = (active + 1) % Math.max(1, entries.length); }
    else if (e.key === "ArrowUp") { e.preventDefault(); active = (active - 1 + entries.length) % Math.max(1, entries.length); }
    else if (e.key === "Enter") { e.preventDefault(); choose(entries[active]); }
    else if (e.key === "Escape") { e.preventDefault(); onClose(); }
  }
</script>

<div class="overlay qs">
  <button class="backdrop" aria-label={t("Schließen")} onclick={onClose}></button>
  <div class="dialog" role="dialog" aria-label={t("Schnellsuche")}>
    <div class="field">
      <Icon name="search" size={18} />
      <input bind:this={input} bind:value={q} onkeydown={key} spellcheck="false" placeholder={t("Wohin? Instanz, Seite oder Mod …")} aria-controls="qs-list" />
      <kbd>Esc</kbd>
    </div>
    <ul id="qs-list" role="listbox">
      {#each entries as e, i (e.key)}
        <li role="option" aria-selected={i === active}>
          <button class:on={i === active} onmouseenter={() => (active = i)} onclick={() => choose(e)}>
            <Icon name={e.icon} size={16} />
            <span class="label">{e.label}</span>
            <span class="hint">{e.hint}</span>
          </button>
        </li>
      {:else}
        <li class="none">{t("Nichts gefunden")}</li>
      {/each}
    </ul>
  </div>
</div>

<style>
  /* Hangs near the top (like every quick search), so the list can grow downward. */
  .overlay { position: fixed; inset: 0; display: flex; justify-content: center; align-items: flex-start; padding-top: 14vh; z-index: 80; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.45); cursor: default; }
  .dialog {
    position: relative;
    width: min(560px, calc(100vw - 48px));
    background: var(--bg-raised);
    border: 1px solid var(--border);
    padding: var(--s2);
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }
  .field { display: flex; align-items: center; gap: var(--s3); padding: 0 var(--s3); height: 48px; color: var(--text-faint); border-bottom: 1px solid var(--border); }
  .field input { flex: 1; border: none; background: transparent; padding: 0; font-size: 16px; }
  kbd { font: inherit; font-size: 11px; padding: 2px 6px; border-radius: 6px; border: 1px solid var(--border-strong); color: var(--text-faint); }
  ul { list-style: none; margin: 0; padding: 0; max-height: 360px; overflow-y: auto; }
  li button { width: 100%; display: flex; align-items: center; gap: var(--s3); padding: 10px var(--s3); border-radius: 12px; text-align: left; color: var(--text-dim); }
  li button.on { background: var(--bg-hover); color: var(--text); }
  .label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text); }
  .hint { font-size: 12px; color: var(--text-faint); }
  .none { padding: var(--s4); text-align: center; color: var(--text-faint); }
</style>
