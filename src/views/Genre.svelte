<script lang="ts">
  import { store } from "../lib/state.svelte";
  import Collection from "./Collection.svelte";
  import { genreColor } from "../lib/genre";

  let { genre }: { genre: string } = $props();
  const tracks = $derived(
    store.tracks
      .filter((t) => t.genre.split(/[;,/]/).some((g) => g.trim().toLowerCase() === genre.toLowerCase()))
      .sort((a, b) => b.plays - a.plays || a.artist.localeCompare(b.artist)),
  );
  const arts = $derived([...new Set(tracks.map((t) => t.art).filter((a): a is string => !!a))].slice(0, 4));
</script>

<Collection kind="Genre" title={genre} {tracks} art={arts[0] ?? null} collage={arts} color={genreColor(genre)} />
