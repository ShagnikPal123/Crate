<script lang="ts">
  import { store } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  const busy = $derived(store.sending?.state === "sending");
  const part = $derived(store.sending?.total ? store.sending.done / store.sending.total : 0);
</script>

<button class="send" disabled={busy} style:--p={busy ? part : 0} title={busy ? store.sending?.text : "Send new songs, lyrics and playlists to your phone"} onclick={() => store.sendToPhone()}>
  <Icon name="phone" size={17} />
  <span>{busy ? (store.sending?.total ? `Sending ${store.sending.done + 1} of ${store.sending.total}` : "Checking…") : "Send to phone"}</span>
</button>

<style>
  .send {
    position: relative;
    isolation: isolate;
    overflow: hidden;
    height: 36px;
    padding: 0 16px 0 12px;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    border-radius: 999px;
    font-weight: 600;
    background: color-mix(in srgb, var(--text-1) 11%, transparent);
    transition: background var(--dur-fast);
  }
  .send:hover:enabled {
    background: color-mix(in srgb, var(--text-1) 18%, transparent);
  }
  .send::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    background: color-mix(in srgb, var(--accent) 55%, transparent);
    transform-origin: left;
    transform: scaleX(var(--p));
    transition: transform 400ms var(--ease-out);
  }
</style>
