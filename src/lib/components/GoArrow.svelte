<script lang="ts">
  // Small arrow at the end of buttons that take you somewhere else ("Öffnen", "Ansehen").
  // At rest it's a chevron ›. When the mouse is on the button, a short line grows out of it
  // and the tip moves right, so it "opens up" into an arrow →. The hover rule lives in app.css
  // (.go-arrow), so it works in every button without extra code there.
  let { size = 14 }: { size?: number } = $props();
</script>

<svg class="go-arrow" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path class="shaft" d="M5 12h13" />
  <path class="tip" d="M10 6l6 6-6 6" />
</svg>
