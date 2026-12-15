<script lang="ts">
  import { store } from "../lib/state.svelte";

  let value = $state("");
  let input = $state<HTMLInputElement>();
  let yes = $state<HTMLButtonElement>();

  $effect(() => {
    if (store.dialog) {
      value = store.dialog.value;
      queueMicrotask(() => (store.dialog?.text ? yes?.focus() : input?.select()));
    }
  });

  function submit(e: Event) {
    e.preventDefault();
    const d = store.dialog;
    store.dialog = null;
    d?.onSubmit(value);
  }
</script>

{#if store.dialog}
  <div class="backdrop" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && (store.dialog = null)}>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <form class="dialog" onsubmit={submit} onkeydown={(e) => e.key === "Escape" && (store.dialog = null)}>
      <h2>{store.dialog.title}</h2>
      {#if store.dialog.text}<p>{store.dialog.text}</p>{:else}
      <input bind:this={input} bind:value aria-label={store.dialog.title} maxlength="100" />
      {/if}
      <div class="actions">
        <button type="button" class="pill" onclick={() => (store.dialog = null)}>Cancel</button>
        <button type="submit" class="pill primary" bind:this={yes}>{store.dialog.confirm}</button>
      </div>
    </form>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 110;
    background: rgba(0, 0, 0, 0.5);
    display: grid;
    place-items: center;
    animation: fade 160ms;
  }
  .dialog {
    width: 420px;
    background: var(--bg-2);
    border: 1px solid var(--sep);
    border-radius: var(--radius-l);
    padding: 22px;
    box-shadow: var(--shadow);
    display: grid;
    gap: 16px;
    animation: rise 220ms var(--ease-out);
  }
  h2 {
    font-size: 20px;
  }
  p {
    margin: 0;
    color: var(--text-2);
    font-size: 14px;
    line-height: 1.5;
  }
  input {
    height: 40px;
    border-radius: var(--radius-s);
    border: 1px solid var(--sep);
    background: var(--bg-3);
    padding: 0 12px;
    font-size: 14px;
    outline: none;
  }
  input:focus {
    border-color: var(--focus);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(8px) scale(0.98);
    }
  }
</style>
