<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Our own window title bar (the Windows one is switched off with "decorations": false in
  // tauri.conf.json). The empty area has data-tauri-drag-region: dragging it moves the window,
  // double-clicking it maximizes, like a normal title bar. The three buttons on the right call
  // the Tauri window API (permissions in src-tauri/capabilities/default.json).
  import { onDestroy } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  let { title }: { title: string } = $props();

  const win = getCurrentWindow();
  let maximized = $state(false);
  const sync = () => win.isMaximized().then((m) => (maximized = m));
  sync();
  // Keep the maximize/restore icon right when the window is snapped or resized by Windows.
  const unlisten = win.onResized(sync);
  onDestroy(() => unlisten.then((f) => f()));
</script>

<header class="titlebar" data-tauri-drag-region>
  <span class="title" data-tauri-drag-region>
    <b data-tauri-drag-region>{t("Kubiq")}</b>
    {#if title}<span class="sep" data-tauri-drag-region>/</span><span data-tauri-drag-region>{title}</span>{/if}
  </span>

  <div class="controls">
    <button aria-label={t("Minimieren")} title={t("Minimieren")} onclick={() => win.minimize()}>
      <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor" /></svg>
    </button>
    <button aria-label={maximized ? t("Wiederherstellen") : t("Maximieren")} title={maximized ? t("Wiederherstellen") : t("Maximieren")} onclick={() => win.toggleMaximize()}>
      {#if maximized}
        <!-- two overlapping squares = "restore" -->
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor"><rect x="0.5" y="2.5" width="7" height="7" rx="1" /><path d="M2.5 2.5V1.5a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-1" /></svg>
      {:else}
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor"><rect x="0.5" y="0.5" width="9" height="9" rx="1.5" /></svg>
      {/if}
    </button>
    <button class="close" aria-label={t("Schließen")} title={t("Schließen")} onclick={() => win.close()}>
      <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0.5 0.5l9 9M9.5 0.5l-9 9" stroke="currentColor" /></svg>
    </button>
  </div>
</header>

<style>
  .titlebar {
    height: 36px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    background: var(--bg-side); /* same as the icon rail, so both read as one frame */
    border-bottom: 1px solid var(--border);
    user-select: none;
  }
  .title { flex: 1; height: 100%; display: flex; align-items: center; gap: var(--s2); padding-left: var(--s4); font-size: 12px; color: var(--text-faint); }
  .title b { font-family: var(--font-display); font-size: 13px; font-weight: 700; color: var(--text-dim); letter-spacing: 0.02em; }
  .sep { color: var(--border-strong); }
  .controls { display: flex; height: 100%; }
  .controls button { width: 46px; height: 100%; display: grid; place-items: center; color: var(--text-dim); border-radius: 0; }
  .controls button:hover { background: var(--bg-hover); color: var(--text); }
  /* Close turns brand purple instead of the usual Windows red (red is reserved for the mod check). */
  .controls .close:hover { background: var(--accent); color: #fff; }
</style>
