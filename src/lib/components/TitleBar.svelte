<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Our own window title bar (the Windows one is switched off with "decorations": false in
  // tauri.conf.json). The empty area has data-tauri-drag-region: dragging it moves the window,
  // double-clicking it maximizes, like a normal title bar. The three buttons on the right call
  // the Tauri window API (permissions in src-tauri/capabilities/default.json).
  import { onDestroy, type Snippet } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  let { brand, children }: {
    /** Left end, as wide as the sidebar: logo + name. */
    brand?: Snippet;
    /** Between the brand and the window buttons: search, notifications. */
    children?: Snippet;
  } = $props();

  const win = getCurrentWindow();
  let maximized = $state(false);
  const sync = () => win.isMaximized().then((m) => (maximized = m));
  sync();
  // Keep the maximize/restore icon right when the window is snapped or resized by Windows.
  const unlisten = win.onResized(sync);
  onDestroy(() => unlisten.then((f) => f()));
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>{@render brand?.()}</div>
  <div class="mid" data-tauri-drag-region>{@render children?.()}</div>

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
  /* Frame and sidebar share one color without a line between them: one quiet frame around the page. */
  .titlebar {
    height: 52px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    background: var(--bg-side);
    user-select: none;
  }
  .brand { width: 224px; flex: none; height: 100%; display: flex; align-items: center; padding-left: var(--s3); }
  .mid { flex: 1; min-width: 0; height: 100%; display: flex; align-items: center; justify-content: space-between; gap: var(--s3); padding-right: var(--s2); }
  .controls { display: flex; height: 100%; }
  .controls button { width: 46px; height: 100%; display: grid; place-items: center; color: var(--text-dim); border-radius: 0; }
  .controls button:hover { background: var(--bg-hover); color: var(--text); }
  /* Close turns brand purple instead of the usual Windows red (red is reserved for the mod check). */
  .controls .close:hover { background: var(--accent); color: #fff; }
</style>
