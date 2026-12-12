<script lang="ts" module>
  export type Option = { value: string; label: string; hint?: string; disabled?: boolean };
</script>

<script lang="ts">
  import Select from "./Select.svelte";
  // Our own dropdown instead of <select>: the native list is drawn by Windows (white highlight,
  // square corners, can hang out of the window) and can't be styled. This one looks like the
  // rest of Kubiq, stays inside the window (opens upwards when there is no room below) and has
  // a search box when the list is long (Minecraft versions).
  import { t } from "$lib/i18n.svelte";
  import { tick } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    value = $bindable(),
    options,
    onchange,
    label,
    placeholder = "",
    disabled = false,
    small = false,
    full = false,
    height,
  }: {
    value: string;
    options: Option[];
    onchange?: (v: string) => void;
    /** aria-label for the button. */
    label?: string;
    placeholder?: string;
    disabled?: boolean;
    small?: boolean;
    /** Take the full width of the parent. */
    full?: boolean;
    /** Own height in px (e.g. next to the big search field). */
    height?: number;
  } = $props();

  let open = $state(false);
  let button = $state<HTMLButtonElement>();
  let list = $state<HTMLDivElement>();
  let search = $state<HTMLInputElement>();
  let query = $state("");
  let active = $state(0);
  let pos = $state({ left: 0, top: 0, width: 0, maxHeight: 300, up: false });

  const current = $derived(options.find((o) => o.value === value));
  const searchable = $derived(options.length > 12);
  const shown = $derived(
    query ? options.filter((o) => (o.label + " " + (o.hint ?? "")).toLowerCase().includes(query.toLowerCase())) : options,
  );

  async function openList() {
    if (disabled || !button) return;
    const r = button.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 12;
    const above = r.top - 12;
    const up = below < 220 && above > below;
    pos = { left: r.left, top: up ? r.top - 6 : r.bottom + 6, width: Math.max(r.width, 180), maxHeight: Math.min(340, up ? above : below), up };
    query = "";
    active = Math.max(0, options.findIndex((o) => o.value === value));
    open = true;
    await tick();
    if (searchable) search?.focus();
    else list?.focus();
    list?.querySelector(".on")?.scrollIntoView({ block: "nearest" });
  }

  function close(refocus = true) {
    open = false;
    if (refocus) button?.focus();
  }

  function pick(o: Option) {
    value = o.value;
    onchange?.(o.value);
    close();
  }

  async function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); return; }
    if (e.key === "Tab") { close(false); return; }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      active = Math.min(shown.length - 1, Math.max(0, active + (e.key === "ArrowDown" ? 1 : -1)));
      await tick();
      list?.querySelectorAll(".opt")[active]?.scrollIntoView({ block: "nearest" });
    }
    if (e.key === "Enter" && shown[active] && !shown[active].disabled) { e.preventDefault(); pick(shown[active]); }
  }
  $effect(() => { void query; active = 0; });

  // The list is moved to <body>: inside an element with a filter or transform "position: fixed"
  // would be measured from the dialog instead of the window and land in the wrong place.
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }
</script>

<svelte:window onresize={() => open && close(false)} />

<button
  bind:this={button}
  type="button"
  class="sel"
  class:small
  class:full
  class:open
  {disabled}
  aria-label={label}
  aria-haspopup="listbox"
  aria-expanded={open}
  style={height ? `height:${height}px` : undefined}
  onclick={() => (open ? close() : openList())}
  onkeydown={(e) => { if ((e.key === "ArrowDown" || e.key === "Enter" || e.key === " ") && !open) { e.preventDefault(); openList(); } }}
>
  <span class="val" class:ph={!current}>{current?.label ?? placeholder}</span>
  <svg class="chev" viewBox="0 0 24 24" width="14" height="14" aria-hidden="true"><path d="M6 9l6 6 6-6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
</button>

{#if open}
  <button use:portal class="catch" tabindex="-1" aria-label={t("Schließen")} onclick={() => close()}></button>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    use:portal
    bind:this={list}
    class="menu sel-menu"
    class:up={pos.up}
    role="listbox"
    tabindex="0"
    aria-label={label}
    style="left:{pos.left}px; {pos.up ? `bottom:${window.innerHeight - pos.top}px` : `top:${pos.top}px`}; min-width:{pos.width}px; max-height:{pos.maxHeight}px"
    onkeydown={onKey}
  >
    {#if searchable}
      <div class="find"><Icon name="search" size={14} /><input bind:this={search} bind:value={query} placeholder={t("Suchen …")} onkeydown={onKey} /></div>
    {/if}
    <div class="opts">
      {#each shown as o, i (o.value)}
        <button type="button" class="opt" class:on={o.value === value} class:active={i === active} role="option" aria-selected={o.value === value} disabled={o.disabled} onclick={() => pick(o)} onmousemove={() => (active = i)}>
          <span>{o.label}{#if o.hint}<small>{o.hint}</small>{/if}</span>
          {#if o.value === value}<Icon name="check" size={14} />{/if}
        </button>
      {:else}
        <p class="none">{t("Nichts gefunden")}</p>
      {/each}
    </div>
  </div>
{/if}

<style>
  .sel { display: inline-flex; align-items: center; justify-content: space-between; gap: var(--s3); height: 36px; min-width: 150px; padding: 0 10px 0 var(--s3); border-radius: var(--radius-sm); background: var(--bg-field); border: 1px solid var(--border); color: var(--text); font-weight: 500; text-align: left; }
  .sel:hover:not(:disabled) { border-color: var(--border-strong); }
  .sel.open, .sel:focus-visible { border-color: var(--accent); outline: none; }
  .sel.small { height: 32px; font-size: 13px; }
  .sel.full { width: 100%; }
  .val { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .val.ph { color: var(--text-faint); }
  .chev { flex: none; color: var(--text-faint); transition: transform 0.15s var(--ease-out); }
  .sel.open .chev { transform: rotate(180deg); }

  .catch { position: fixed; inset: 0; z-index: 90; cursor: default; }
  .sel-menu { position: fixed; z-index: 91; display: flex; flex-direction: column; padding: 4px; border-radius: var(--radius); background: var(--bg-raised); border: 1px solid var(--border); box-shadow: var(--depth-pop); outline: none; transform-origin: top; animation: pop 0.14s var(--ease-out); }
  .sel-menu.up { transform-origin: bottom; }
  @keyframes pop { from { opacity: 0; transform: scale(0.97); } }
  :global(html[data-motion="off"]) .sel-menu { animation: none; }
  .find { display: flex; align-items: center; gap: var(--s2); padding: 0 var(--s2); margin-bottom: 4px; border-bottom: 1px solid var(--border); color: var(--text-faint); }
  .find input { flex: 1; border: 0; background: none; padding: 8px 0; }
  .opts { overflow-y: auto; min-height: 0; }
  .opts::-webkit-scrollbar { width: 6px; }
  .opt { width: 100%; display: flex; align-items: center; justify-content: space-between; gap: var(--s3); padding: 7px 10px; border-radius: 7px; text-align: left; font-size: 14px; color: var(--text-dim); }
  .opt.active { background: var(--bg-hover); color: var(--text); }
  .opt.on { color: var(--text); font-weight: 600; }
  .opt :global(svg) { color: var(--accent-soft); flex: none; }
  .opt small { margin-left: var(--s2); color: var(--text-faint); font-size: 12px; font-weight: 500; }
  .none { margin: 0; padding: var(--s3); color: var(--text-faint); font-size: 13px; }
</style>
