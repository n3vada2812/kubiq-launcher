<script lang="ts">
  // Shows the question from ask.svelte.ts (e.g. "Trotzdem installieren?" after the dry run).
  import { t } from "$lib/i18n.svelte";
  import { current } from "$lib/ask.svelte";
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape" && current.answer) current.answer(false); }} />

{#if current.q}
  {@const q = current.q}
  <div class="overlay">
    <button class="backdrop" aria-label={t("Abbrechen")} onclick={() => current.answer?.(false)}></button>
    <div class="confirm" role="alertdialog" aria-labelledby="ask-title">
      <h2 id="ask-title">{q.title}</h2>
      <p>{q.text}</p>
      {#if q.items.length}
        <ul class="problems">{#each q.items as item (item)}<li>{item}</li>{/each}</ul>
      {/if}
      <div class="buttons">
        <button class="btn" onclick={() => current.answer?.(true)}>{q.yes}</button>
        <button class="btn primary" onclick={() => current.answer?.(false)}>{q.no}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 70; }
  .backdrop { position: absolute; inset: 0; background: var(--scrim, rgb(0 0 0 / 0.6)); border: 0; cursor: default; }
  .confirm { position: relative; width: min(480px, calc(100vw - var(--s6))); background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s5); }
  h2 { margin: 0 0 var(--s2); font-size: 18px; }
  p { color: var(--text-dim); margin: 0 0 var(--s4); }
  .problems { margin: 0 0 var(--s5); padding: var(--s3) var(--s3) var(--s3) var(--s6); background: var(--bg-field); border-radius: var(--radius-sm); display: flex; flex-direction: column; gap: var(--s2); }
  .problems li::marker { color: var(--danger); }
  .buttons { display: flex; justify-content: flex-end; gap: var(--s2); }
</style>
