<script lang="ts">
  import { artUrl } from "../lib/api";
  import Icon from "./Icon.svelte";

  let {
    hash = null,
    collage = [],
    small = false,
    round = false,
    label = "",
    icon = "music",
    radius = "var(--radius-s)",
  }: {
    hash?: string | null;
    collage?: string[];
    small?: boolean;
    round?: boolean;
    label?: string;
    icon?: string;
    radius?: string;
  } = $props();

  let failed = $state(false);
  const src = $derived(failed ? null : artUrl(hash ?? collage[0], small));
  const tiles = $derived(collage.length >= 4 ? collage.slice(0, 4) : []);

  // Deterministic placeholder hue from the label so empty covers aren't all identical.
  const hue = $derived([...label].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 17));
</script>

<div
  class="cover"
  style:border-radius={round ? "50%" : radius}
  style:--hue={hue}
  role="img"
  aria-label={label ? `Artwork: ${label}` : "Artwork"}
>
  {#if tiles.length}
    <div class="grid">
      {#each tiles as t (t)}
        <img src={artUrl(t, true)} alt="" loading="lazy" draggable="false" />
      {/each}
    </div>
  {:else if src}
    <img {src} alt="" loading="lazy" draggable="false" onerror={() => (failed = true)} />
  {:else}
    <div class="ph"><Icon name={icon} size={28} /></div>
  {/if}
</div>

<style>
  .cover {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    overflow: hidden;
    background: var(--bg-3);
    flex-shrink: 0;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    width: 100%;
    height: 100%;
  }
  .ph {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    color: hsl(var(--hue) 30% 70% / 0.7);
    background: linear-gradient(135deg, hsl(var(--hue) 28% 26%), hsl(calc(var(--hue) + 40) 24% 16%));
  }
  .ph :global(svg) {
    width: 34%;
    height: 34%;
    max-width: 64px;
    max-height: 64px;
  }
</style>
