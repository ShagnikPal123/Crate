<script lang="ts">
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";

  let {
    title,
    subtitle = "",
    art = null,
    collage = [],
    round = false,
    icon = "music",
    onopen,
    onplay,
    oncontext,
  }: {
    title: string;
    subtitle?: string;
    art?: string | null;
    collage?: string[];
    round?: boolean;
    icon?: string;
    onopen: () => void;
    onplay?: () => void;
    oncontext?: (e: MouseEvent) => void;
  } = $props();
</script>

<div class="card" role="button" tabindex="0" onclick={onopen} onkeydown={(e) => e.key === "Enter" && onopen()} oncontextmenu={oncontext}>
  <div class="art" class:round>
    <Cover hash={art} {collage} {round} label={title} {icon} radius="var(--radius-m)" />
    {#if onplay}
      <button class="play" aria-label="Play {title}" onclick={(e) => { e.stopPropagation(); onplay(); }}>
        <Icon name="play" size={20} />
      </button>
    {/if}
  </div>
  <div class="title ellipsis">{title}</div>
  {#if subtitle}<div class="sub">{subtitle}</div>{/if}
</div>

<style>
  .card {
    padding: 10px;
    border-radius: var(--radius-m);
    transition: background var(--dur);
    min-width: 0;
  }
  .card:hover,
  .card:focus-visible {
    background: var(--hover);
  }
  .art {
    position: relative;
    margin-bottom: 10px;
    border-radius: var(--radius-m);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.3);
  }
  .art.round {
    border-radius: 50%;
  }
  .play {
    position: absolute;
    right: 8px;
    bottom: 8px;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--on-accent);
    box-shadow: 0 8px 18px rgba(0, 0, 0, 0.4);
    opacity: 0;
    transform: translateY(8px);
    transition: opacity var(--dur) var(--ease-out), transform var(--dur) var(--ease-out);
  }
  .card:hover .play,
  .play:focus-visible {
    opacity: 1;
    transform: none;
  }
  .play:hover {
    transform: scale(1.06) !important;
  }
  .title {
    font-weight: 600;
    font-size: 14px;
  }
  .sub {
    margin-top: 3px;
    font-size: 12px;
    color: var(--text-2);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
