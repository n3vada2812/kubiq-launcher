<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Renders the notices from toast.svelte.ts, stacked in the bottom-right corner.
  import { dismiss, hold, resume, toasts } from "$lib/toast.svelte";
  import Icon from "./Icon.svelte";
  import GoArrow from "./GoArrow.svelte";
  import { flip } from "svelte/animate";
  import { fly } from "svelte/transition";
  import { dur, easeOut } from "$lib/motion";
</script>

<div class="stack" aria-live="polite">
  {#each toasts as item (item.id)}
    <!-- In: slides up from below (where it comes from), out: slides off to the right, 20 % faster.
         flip = the other notices glide to their new place instead of jumping. -->
    <div
      class="toast"
      class:bad={item.tone === "bad"}
      role={item.tone === "bad" ? "alert" : "status"}
      onmouseenter={() => hold(item.id)}
      onmouseleave={() => resume(item.id)}
      in:fly={{ y: 10, duration: dur(220), easing: easeOut }}
      out:fly={{ x: 24, duration: dur(170), easing: easeOut }}
      animate:flip={{ duration: dur(200), easing: easeOut }}
    >
      <!-- Good news: the check draws itself. Bad news: the whole notice shakes once. -->
      <span class="ic" class:draw-check={item.tone !== "bad"}><Icon name={item.tone === "bad" ? "alert" : "check"} size={16} /></span>
      <span class="text">{item.text}</span>
      {#if item.action}
        {@const a = item.action}
        <button class="btn small" onclick={() => { a.run(); dismiss(item.id); }}>{a.label} <GoArrow size={12} /></button>
      {/if}
      <button class="icon-btn" aria-label={t("Schließen")} onclick={() => dismiss(item.id)}><Icon name="close" size={16} /></button>
    </div>
  {/each}
</div>

<style>
  .stack { position: fixed; right: var(--s5); bottom: var(--s5); z-index: 90; display: flex; flex-direction: column; gap: var(--s2); align-items: flex-end; pointer-events: none; }
  .toast {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: var(--s3);
    max-width: 460px;
    padding: var(--s2) var(--s2) var(--s2) var(--s3);
    background: var(--bg-raised);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    box-shadow: var(--depth-pop);
    white-space: pre-line;
  }
  .ic { display: grid; place-items: center; color: var(--accent-soft); flex-shrink: 0; }
  .bad .ic { color: var(--danger); }
  .text { flex: 1; font-size: 14px; }
  .btn.small { font-size: 12px; flex-shrink: 0; }
  /* Errors shake once (after the slide-in), so you notice them. */
  :global(html[data-motion="calm"]) .toast.bad { animation: shake 0.35s var(--ease-out) 0.2s; }
</style>
