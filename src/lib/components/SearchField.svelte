<script lang="ts">
  // Search / filter field with a small × on the right that appears as soon as there is text.
  // Clicking it (or Esc) clears the field: the old text dissolves (fades + blurs) for a moment,
  // then the field is empty and keeps the focus, so you can type the next search right away.
  import { t } from "$lib/i18n.svelte";
  import { dur } from "$lib/motion";
  import Icon from "./Icon.svelte";

  let {
    value = $bindable(""),
    placeholder = "",
    style = "",
    bare = false,
  }: {
    value?: string;
    placeholder?: string;
    /** Size of the field, e.g. "width: 240px". Default: 100 % wide, 36 px high. */
    style?: string;
    /** No own border/background: for a field that sits inside a styled search box. */
    bare?: boolean;
  } = $props();

  let input: HTMLInputElement;
  let clearing = $state(false);

  function clear() {
    if (!value || clearing) return;
    clearing = true;
    setTimeout(() => {
      value = "";
      clearing = false;
      input.focus();
    }, dur(140));
  }
</script>

<div class="sf" class:bare {style}>
  <input
    bind:this={input}
    bind:value
    {placeholder}
    spellcheck="false"
    class:dissolve={clearing}
    onkeydown={(e) => { if (e.key === "Escape" && value) { e.stopPropagation(); clear(); } }}
  />
  {#if value}
    <button type="button" class="x" aria-label={t("Suche leeren")} title={t("Suche leeren")} onclick={clear}>
      <Icon name="close" size={14} />
    </button>
  {/if}
</div>

<style>
  .sf { position: relative; display: flex; align-items: center; width: 100%; height: 36px; }
  .sf input { width: 100%; height: 100%; padding-right: 32px; }
  .sf.bare input { border: none; background: transparent; padding-left: 0; font-size: inherit; }
  .x {
    position: absolute;
    right: 6px;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    color: var(--text-faint);
  }
  .x:hover { background: var(--bg-hover); color: var(--text); }
  /* The × arrives from 0.95 like every other small popup, 120 ms. */
  :global(html[data-motion="calm"]) .x { animation: pop-in-095 0.12s var(--ease-out); }
  /* Clearing: text dissolves instead of vanishing in one frame. */
  :global(html[data-motion="calm"]) input { transition: filter 0.14s var(--ease-out), opacity 0.14s var(--ease-out), border-color 0.12s ease; }
  input.dissolve { filter: blur(4px); opacity: 0; }
</style>
