<script lang="ts">
  import { store } from "../lib/state.svelte";
  import { fly } from "svelte/transition";
</script>

<div class="toasts" aria-live="polite">
  {#each store.toasts as t (t.id)}
    <div class="toast" class:error={t.kind === "error"} transition:fly={{ y: 12, duration: 200 }}>{t.text}</div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    left: 50%;
    bottom: 108px;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    z-index: 120;
    pointer-events: none;
  }
  .toast {
    background: var(--text-1);
    color: var(--bg-1);
    padding: 9px 16px;
    border-radius: 8px;
    font-weight: 600;
    box-shadow: var(--shadow);
    max-width: 520px;
  }
  .toast.error {
    background: #3a1714;
    color: #ffd9d2;
    border: 1px solid #6b2a22;
  }
</style>
