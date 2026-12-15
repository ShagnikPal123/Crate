<script lang="ts">
  import { api, type Part } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import { openMenu, queueMenu } from "../lib/menus";
  import { plural } from "../lib/format";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";

  const cur = $derived(store.current);
  const rows = $derived(store.queue.upcoming);
  const titles: Record<Part, string> = { first: "Priority queue", list: "", more: "Then, songs picked for you", again: "Then it repeats" };

  let scroller = $state<HTMLDivElement>();
  /** The song being dragged: where it was, where it would land, and how far the pointer moved. */
  let drag = $state<{ from: number; to: number; dy: number; line: number } | null>(null);
  let start: { index: number; y: number; scroll: number } | null = null;
  let raf = 0;
  let pointerY = 0;

  function down(e: PointerEvent, index: number) {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    start = { index, y: e.clientY, scroll: scroller!.scrollTop };
  }
  function move(e: PointerEvent) {
    if (!start) return;
    if (!(e.buttons & 1)) return up(false);
    pointerY = e.clientY;
    if (!drag) {
      if (Math.abs(e.clientY - start.y) < 6) return;
      scroller!.setPointerCapture(e.pointerId);
      raf = requestAnimationFrame(roll);
    }
    place();
  }
  /** Works out between which songs it would land. */
  function place() {
    const y = pointerY - scroller!.getBoundingClientRect().top + scroller!.scrollTop;
    let to = 0;
    let line = -1;
    for (const el of scroller!.querySelectorAll<HTMLElement>("[data-q]")) {
      const i = Number(el.dataset.q);
      if (i === start!.index) continue;
      if (y < el.offsetTop + el.offsetHeight / 2) {
        if (line < 0) line = el.offsetTop;
        break;
      }
      to = i < start!.index ? i + 1 : i;
      line = el.offsetTop + el.offsetHeight;
    }
    drag = { from: start!.index, to, line, dy: pointerY - start!.y + scroller!.scrollTop - start!.scroll };
  }
  /** Scrolls while the pointer is near an edge. */
  function roll() {
    if (!start || !scroller) return;
    const r = scroller.getBoundingClientRect();
    const near = pointerY < r.top + 46 ? pointerY - r.top - 46 : pointerY > r.bottom - 46 ? pointerY - r.bottom + 46 : 0;
    if (near) {
      scroller.scrollTop += Math.max(-14, Math.min(14, near / 3));
      place();
    }
    raf = requestAnimationFrame(roll);
  }
  function up(drop: boolean) {
    cancelAnimationFrame(raf);
    if (drag && drop && drag.to !== drag.from) api.moveInQueue(drag.from, drag.to);
    drag = start = null;
  }

  const focus = (i: number) => scroller?.querySelector<HTMLElement>(`[data-q="${i}"]`)?.focus();
  function shift(from: number, to: number) {
    if (to < 0 || to >= rows.length) return;
    api.moveInQueue(from, to).then(() => setTimeout(() => focus(to), 60));
  }
  function key(e: KeyboardEvent, i: number) {
    if (e.target !== e.currentTarget) return;
    if (e.key === "Enter") api.jumpQueue(i);
    else if (e.key === "Delete") api.removeFromQueue(i);
    else if (e.key === "ArrowUp") e.altKey ? shift(i, i - 1) : focus(i - 1);
    else if (e.key === "ArrowDown") e.altKey ? shift(i, i + 1) : focus(i + 1);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && drag && up(false)} />

<div class="scroll" class:dragging={drag} role="list" bind:this={scroller} onpointermove={move} onpointerup={() => up(true)} onpointercancel={() => up(false)}>
  {#if cur}
    <h3>Now playing</h3>
    <div class="qrow">
      <div class="qart"><Cover hash={cur.art} small label={cur.album || cur.title} /></div>
      <div class="qmeta">
        <div class="qname ellipsis accent">{cur.title}</div>
        <div class="qsub ellipsis">{cur.artist || "Unknown artist"}</div>
      </div>
    </div>
  {/if}
  {#each rows as u, i (i + ":" + u.id)}
    {@const t = store.byId.get(u.id)}
    {#if u.part !== rows[i - 1]?.part}
      <h3>
        {titles[u.part] || `Next from ${store.queue.contextName || "your library"}`}
        {#if u.part === "first"}<small>{plural(rows.filter((r) => r.part === "first").length, "song")} before everything else</small>{/if}
      </h3>
    {/if}
    {#if t}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="qrow"
        class:lifted={drag?.from === i}
        class:again={u.part === "again"}
        role="listitem"
        tabindex="0"
        data-q={i}
        style:transform={drag?.from === i ? `translateY(${drag.dy}px)` : undefined}
        ondblclick={() => api.jumpQueue(i)}
        onpointerdown={(e) => down(e, i)}
        onkeydown={(e) => key(e, i)}
        oncontextmenu={(e) => openMenu(e, queueMenu(t, i, u.part))}
      >
        <div class="qart"><Cover hash={t.art} small label={t.album || t.title} /></div>
        <div class="qmeta">
          <div class="qname ellipsis">{t.title}</div>
          <div class="qsub ellipsis">{t.artist || "Unknown artist"}</div>
        </div>
        <div class="acts">
          <button
            class="icon-btn"
            aria-label={u.part === "first" ? `Play ${t.title} next` : `Move ${t.title} to the priority queue`}
            title={u.part === "first" ? "Play next" : "Move to priority queue"}
            onclick={() => api.prioritizeInQueue(i, u.part === "first")}
          ><Icon name={u.part === "first" ? "top" : "up"} size={15} /></button>
          <button class="icon-btn" aria-label="Remove {t.title} from queue" title="Remove" onclick={() => api.removeFromQueue(i)}><Icon name="close" size={14} /></button>
        </div>
        <span class="grab" title="Drag to move"><Icon name="handle" size={16} /></span>
      </div>
    {/if}
  {/each}
  {#if drag}<div class="line" style:top="{drag.line}px"></div>{/if}
  {#if !cur && !rows.length}
    <p class="empty">Your queue is empty. Right-click any song and choose <b>Add to priority queue</b>.</p>
  {:else if rows.length}
    <p class="tip">Drag a song to move it, or right-click it for more.</p>
  {/if}
</div>

<style>
  .scroll {
    position: relative;
    flex: 1;
    overflow-y: auto;
    padding: 0 8px 12px;
  }
  .scroll.dragging {
    cursor: grabbing;
  }
  h3 {
    margin: 16px 8px 6px;
    font: 700 14px var(--font);
    letter-spacing: 0;
  }
  h3 small {
    display: block;
    font-size: 12px;
    font-weight: 400;
    color: var(--text-2);
  }
  .qrow {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--radius-s);
  }
  .qrow:hover {
    background: var(--hover);
  }
  .qrow.again {
    opacity: 0.66;
  }
  .qrow.lifted {
    z-index: 3;
    opacity: 1;
    background: var(--bg-3);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.4);
    pointer-events: none;
  }
  .qart {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
  }
  .qmeta {
    flex: 1;
    min-width: 0;
  }
  .qname {
    font-size: 13px;
  }
  .accent {
    color: var(--accent);
  }
  .qsub {
    font-size: 12px;
    color: var(--text-2);
  }
  .acts {
    display: none;
  }
  .qrow:hover .acts,
  .qrow:focus-within .acts {
    display: flex;
  }
  .dragging .acts {
    display: none !important;
  }
  .acts .icon-btn {
    width: 28px;
    height: 28px;
  }
  .grab {
    color: var(--text-3);
    cursor: grab;
    display: grid;
  }
  .line {
    position: absolute;
    z-index: 4;
    left: 12px;
    right: 12px;
    height: 2px;
    margin-top: -1px;
    border-radius: 1px;
    background: var(--accent);
    pointer-events: none;
  }
  .empty,
  .tip {
    color: var(--text-2);
    padding: 24px 12px;
    line-height: 1.6;
  }
  .tip {
    padding: 12px 8px 4px;
    margin: 0;
    font-size: 12px;
  }
</style>
