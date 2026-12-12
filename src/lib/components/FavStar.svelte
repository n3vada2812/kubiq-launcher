<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Star button: marks a mod / modpack / resource pack / crosshair as favorite (Manager page).
  import type { Favorite } from "$lib/api";
  import { isFavorite, loadFavorites, toggle } from "$lib/favorites.svelte";
  import Icon from "./Icon.svelte";

  let { fav, size = 18 }: { fav: Favorite; size?: number } = $props();
  loadFavorites();
  const on = $derived(isFavorite(fav.kind, fav.id));
  // Only animate after a click here, not when a list of stars first appears.
  let touched = $state(false);
</script>

<button
  type="button"
  class="star"
  class:on
  class:touched
  aria-pressed={on}
  aria-label={on ? t("Aus Favoriten entfernen") : t("Zu Favoriten")}
  title={on ? t("Aus Favoriten entfernen") : t("Zu Favoriten (im Manager)")}
  onclick={(e) => { e.stopPropagation(); touched = true; toggle(fav); }}
>
  <!-- {#key} re-creates the icon when the state flips, so the pop below plays on each click. -->
  {#key on}<span class="ic"><Icon name={on ? "star-filled" : "star"} {size} /></span>{/key}
</button>

<style>
  .star { display: inline-grid; place-items: center; width: 32px; height: 32px; border-radius: 8px; color: var(--text-faint); }
  .star:hover { background: var(--bg-hover); color: var(--text); }
  .star.on { color: var(--accent-soft); }
  .ic { display: grid; place-items: center; }
  /* Like-button moment: marking a favorite pops once (this is the one place a small overshoot
     is fine: it's a reward, not everyday UI). Removing it just shrinks back in quietly. */
  :global(html[data-motion="calm"]) .star.touched.on .ic { animation: fav-pop 0.32s var(--ease-out); }
  :global(html[data-motion="calm"]) .star.touched:not(.on) .ic { animation: fav-out 0.16s var(--ease-out); }
  @keyframes fav-pop { 0% { transform: scale(0.6); } 55% { transform: scale(1.2); } 100% { transform: scale(1); } }
  @keyframes fav-out { from { transform: scale(0.85); opacity: 0.6; } }
</style>
