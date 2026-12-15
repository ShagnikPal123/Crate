<script lang="ts">
  import { store } from "../lib/state.svelte";
  import Collection from "./Collection.svelte";

  let { title, subtitle, ids, art, color }: { title: string; subtitle: string; ids: number[]; art: string[]; color: string | null } = $props();
  const tracks = $derived(ids.map((i) => store.byId.get(i)).filter((t) => t != null));
</script>

<Collection kind="Made for you" {title} {tracks} art={art[0] ?? null} collage={art.length >= 4 ? art : []} {color} icon="sparkle">
  {#snippet byline()}<span>{subtitle}</span>{/snippet}
</Collection>
