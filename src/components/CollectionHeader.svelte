<script lang="ts">
  import type { Snippet } from "svelte";
  import Cover from "./Cover.svelte";

  let {
    kind,
    title,
    art = null,
    collage = [],
    color = null,
    round = false,
    icon = "music",
    special,
    meta,
  }: {
    kind: string;
    title: string;
    art?: string | null;
    collage?: string[];
    color?: string | null;
    round?: boolean;
    icon?: string;
    special?: Snippet;
    meta?: Snippet;
  } = $props();

  // Long titles step down in size so they never wrap past two lines.
  const size = $derived(title.length > 40 ? 36 : title.length > 22 ? 52 : 76);
</script>

<header class="hdr" style:--c={color ?? "#5a5a66"}>
  <div class="cover" class:round>
    {#if special}
      {@render special()}
    {:else}
      <Cover hash={art} {collage} {round} label={title} {icon} radius="var(--radius-m)" />
    {/if}
  </div>
  <div class="text">
    <span class="kind">{kind}</span>
    <h1 style:font-size="min({size}px, {size / 9.5}cqi)">{title}</h1>
    {#if meta}<div class="meta">{@render meta()}</div>{/if}
  </div>
</header>

<style>
  .hdr {
    container-type: inline-size;
    display: flex;
    align-items: flex-end;
    gap: 24px;
    padding: 72px 28px 24px;
    background: linear-gradient(180deg, color-mix(in srgb, var(--c) 82%, #141416) 0%, color-mix(in srgb, var(--c) 42%, #141416) 100%);
    margin-bottom: 0;
  }
  .cover {
    width: 216px;
    flex-shrink: 0;
    box-shadow: 0 16px 48px rgba(0, 0, 0, 0.45);
    border-radius: var(--radius-m);
    overflow: hidden;
  }
  .cover.round {
    border-radius: 50%;
  }
  .text {
    min-width: 0;
    color: #fff;
    text-shadow: 0 1px 12px rgba(0, 0, 0, 0.18);
  }
  .kind {
    font-size: 12px;
    font-weight: 600;
  }
  h1 {
    font-weight: 800;
    line-height: 1.02;
    letter-spacing: -0.035em;
    margin: 6px 0 12px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    padding-bottom: 0.06em;
  }
  .meta {
    font-size: 13px;
    color: rgba(255, 255, 255, 0.85);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  @container page (max-width: 760px) {
    .hdr {
      padding: 48px 24px 22px;
    }
    .cover {
      width: 168px;
    }
  }
  @container page (max-width: 540px) {
    .hdr {
      gap: 16px;
      padding: 28px 18px 18px;
    }
    .cover {
      width: 112px;
    }
  }
</style>
