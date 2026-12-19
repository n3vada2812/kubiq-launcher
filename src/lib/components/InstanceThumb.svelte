<script lang="ts">
  // Small square picture of an instance: its own cover, or its block island.
  import type { Instance } from "$lib/api";
  import { loadCover } from "$lib/covers";
  import InstanceCover from "./InstanceCover.svelte";

  let { instance, size = 24, coverVersion = 0 }: { instance: Instance; size?: number; coverVersion?: number } = $props();

  let url = $state<string | null>(null);
  $effect(() => {
    const id = instance.id;
    void coverVersion; // bumped when a picture changes
    if (!instance.hasCover) { url = null; return; }
    loadCover(id).then((u) => { if (instance.id === id) url = u; });
  });
</script>

<span class="thumb" style:width="{size}px" style:height="{size}px">
  {#if url}<img src={url} alt="" />{:else}<InstanceCover name={instance.name} height="100%" variant="icon" gameVersion={instance.gameVersion} />{/if}
</span>

<style>
  .thumb { flex: none; display: block; border-radius: 6px; overflow: hidden; }
  img { width: 100%; height: 100%; object-fit: cover; display: block; }
</style>
