<script lang="ts">
  import { store } from "../lib/state.svelte";
  import PlayerBar from "../components/PlayerBar.svelte";
</script>

<div class="mini" data-tauri-drag-region style:--tint={store.current?.color ?? "#2a2a30"}>
  <PlayerBar mini />
</div>

<style>
  .mini {
    height: 100vh;
    background: linear-gradient(135deg, color-mix(in srgb, var(--tint) 55%, var(--bg-1)), var(--bg-1));
    overflow: hidden;
  }
</style>
