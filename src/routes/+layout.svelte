<script lang="ts">
  // Heading font, bundled into the app (no internet needed). Free OFL license.
  import "@fontsource-variable/manrope";
  import "../app.css";
  let { children } = $props();
</script>

{@render children()}
