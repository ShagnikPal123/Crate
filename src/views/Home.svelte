<script lang="ts">
  import { untrack } from "svelte";
  import { api, type Card as HomeCard, type Section } from "../lib/api";
  import { store } from "../lib/state.svelte";
  import { addFolder } from "../lib/actions";
  import { greeting } from "../lib/greeting";
  import { openMenu, collectionMenu } from "../lib/menus";
  import Card from "../components/Card.svelte";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";

  let sections = $state<Section[]>([]);
  let timer: ReturnType<typeof setTimeout>;

  $effect(() => {
    store.tracks; // reload when the library changes (debounced)
    clearTimeout(timer);
    // Untracked: reading `sections` here would make every reload trigger the next one.
    const wait = untrack(() => sections.length) ? 800 : 0;
    timer = setTimeout(() => api.home().then((s) => (sections = s)), wait);
    return () => clearTimeout(timer);
  });

  // Checked every minute, so it moves on with the day if Home stays open.
  let greet = $state(greeting());
  $effect(() => {
    const clock = setInterval(() => (greet = greeting()), 60_000);
    return () => clearInterval(clock);
  });

  /** Groups that have a full page of their own. */
  const more: Record<string, { label: string; route: "albums" | "artists" }> = {
    recent: { label: "All albums", route: "albums" },
    artists: { label: "All artists", route: "artists" },
  };

  function open(c: HomeCard) {
    if (c.kind === "album") store.go({ name: "album", key: c.id });
    else if (c.kind === "artist") store.go({ name: "artist", key: c.id });
    else store.go({ name: "mix", title: c.title, subtitle: c.subtitle, ids: c.trackIds, art: c.art, color: c.color });
  }

  // Quick picks: Liked Songs plus the first few cards across sections.
  const quick = $derived.by(() => {
    const seen = new Set<string>();
    const out: HomeCard[] = [];
    for (const s of sections)
      for (const c of s.cards.slice(0, 3)) {
        if (out.length >= 7 || seen.has(c.id)) continue;
        seen.add(c.id);
        out.push(c);
      }
    return out;
  });

  const formats = ["MP3", "FLAC", "WAV", "AAC", "M4A", "ALAC", "OGG", "AIFF", "Opus*", "WMA*"];
</script>

{#if store.loaded && store.tracks.length === 0}
  <div class="welcome" class:drag={store.dragOver}>
    <div class="drop">
      <div class="disc" aria-hidden="true"><Icon name="drop" size={40} /></div>
      <h1>Bring your music</h1>
      <p>
        Drop a folder of songs anywhere in this window, or choose one. Crate finds every track, works out what it is,
        and fetches cover art. Your files stay exactly where they are.
      </p>
      <button class="pill primary big" onclick={addFolder}><Icon name="folder" size={18} /> Choose a music folder</button>
      {#if store.scan.scanning}
        <p class="scanning">Scanning… {store.scan.done.toLocaleString()} {store.scan.total ? `of ${store.scan.total.toLocaleString()}` : ""}</p>
      {/if}
      <div class="formats">
        {#each formats as f}<span>{f}</span>{/each}
      </div>
      <p class="foot">*Opus and WMA play when FFmpeg is installed. No account, no subscription, nothing uploaded.</p>
    </div>
  </div>
{:else}
  <div class="home">
    <div class="glow" style:--c={store.current?.color ?? "var(--coral)"}></div>
    <h1 class="greet">{greet}</h1>

    <div class="quick">
      <button class="qp" onclick={() => store.go({ name: "liked" })} ondblclick={() => store.playIds(store.liked.map((t) => t.id), 0, "Liked Songs")}>
        <div class="qart liked"><Icon name="heart-fill" size={22} /></div>
        <span class="ellipsis">Liked Songs</span>
        <span
          class="qplay"
          role="button"
          tabindex="-1"
          aria-label="Play Liked Songs"
          onclick={(e) => { e.stopPropagation(); store.playIds(store.liked.map((t) => t.id), 0, "Liked Songs"); }}
          onkeydown={() => {}}><Icon name="play" size={16} /></span
        >
      </button>
      {#each quick as c (c.id)}
        <button class="qp" onclick={() => open(c)} oncontextmenu={(e) => openMenu(e, collectionMenu(c.trackIds, c.title))}>
          <div class="qart"><Cover hash={c.art.length < 4 ? c.art[0] : null} collage={c.art.length >= 4 ? c.art : []} small round={c.kind === "artist"} label={c.title} /></div>
          <span class="ellipsis">{c.title}</span>
          <span
            class="qplay"
            role="button"
            tabindex="-1"
            aria-label="Play {c.title}"
            onclick={(e) => { e.stopPropagation(); store.playIds(c.trackIds, 0, c.title); }}
            onkeydown={() => {}}><Icon name="play" size={16} /></span
          >
        </button>
      {/each}
    </div>

    {#each sections as s (s.id)}
      <section>
        <div class="head">
          <h2 class="section-title">{s.title}</h2>
          {#if more[s.id]}
            <button class="more link" onclick={() => store.go({ name: more[s.id].route })}>{more[s.id].label}</button>
          {/if}
        </div>
        <div class="card-grid">
          {#each s.cards as c (c.id)}
            <Card
              title={c.title}
              subtitle={c.subtitle}
              art={c.art.length < 4 ? c.art[0] : null}
              collage={c.art.length >= 4 ? c.art : []}
              round={c.kind === "artist"}
              icon={c.kind === "artist" ? "user" : c.kind === "album" ? "disc" : "sparkle"}
              onopen={() => open(c)}
              onplay={() => store.playIds(c.trackIds, 0, c.title)}
              oncontext={(e) => openMenu(e, collectionMenu(c.trackIds, c.title))}
            />
          {/each}
        </div>
      </section>
    {/each}
  </div>
{/if}

<style>
  .home {
    position: relative;
    padding: 20px 28px 48px;
  }
  .glow {
    position: absolute;
    inset: 0 0 auto 0;
    height: 320px;
    background: linear-gradient(180deg, color-mix(in srgb, var(--c) 30%, transparent), transparent);
    pointer-events: none;
    transition: background 800ms;
  }
  .greet {
    position: relative;
    font-size: 30px;
    font-weight: 800;
    margin: 8px 0 18px;
  }
  .quick {
    position: relative;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 230px), 1fr));
    gap: 8px;
    margin-bottom: 18px;
  }
  .qp {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    height: 56px;
    padding-right: 52px;
    border-radius: var(--radius-s);
    background: color-mix(in srgb, var(--text-1) 8%, transparent);
    overflow: hidden;
    text-align: left;
    font-weight: 700;
    transition: background var(--dur-fast);
  }
  .qp:hover {
    background: color-mix(in srgb, var(--text-1) 16%, transparent);
  }
  .qart {
    width: 56px;
    height: 56px;
    flex-shrink: 0;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
  }
  .qart.liked {
    display: grid;
    place-items: center;
    color: #fff;
    background: linear-gradient(135deg, #ff5266, #b8338a 60%, #4b2bbd);
  }
  .qplay {
    position: absolute;
    right: 10px;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--on-accent);
    opacity: 0;
    transition: opacity var(--dur);
    box-shadow: 0 6px 14px rgba(0, 0, 0, 0.35);
  }
  .qp:hover .qplay {
    opacity: 1;
  }
  section {
    position: relative;
  }
  @container page (max-width: 620px) {
    .home {
      padding: 12px 18px 32px;
    }
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 16px;
  }
  .more {
    color: var(--text-2);
    font-weight: 600;
  }

  .welcome {
    height: 100%;
    display: grid;
    place-items: center;
    padding: 32px;
  }
  .drop {
    max-width: 560px;
    text-align: center;
    padding: 48px 40px;
    border-radius: 24px;
    border: 1.5px dashed var(--sep);
    transition: border-color var(--dur), background var(--dur), transform var(--dur) var(--ease-spring);
  }
  .welcome.drag .drop {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
    transform: scale(1.02);
  }
  .disc {
    width: 88px;
    height: 88px;
    margin: 0 auto 20px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--on-accent);
    background: radial-gradient(circle at 30% 30%, #ff9a7c, var(--coral) 55%, #c23c5e);
    box-shadow: 0 16px 40px color-mix(in srgb, var(--coral) 35%, transparent);
  }
  .drop h1 {
    font-size: 34px;
    font-weight: 800;
    margin-bottom: 10px;
  }
  .drop p {
    color: var(--text-2);
    font-size: 15px;
    line-height: 1.55;
    margin: 0 0 24px;
  }
  .pill.big {
    height: 44px;
    padding: 0 22px;
    font-size: 15px;
  }
  .scanning {
    margin-top: 16px !important;
    color: var(--accent) !important;
  }
  .formats {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    margin-top: 28px;
  }
  .formats span {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    color: var(--text-2);
    border: 1px solid var(--sep);
    border-radius: 4px;
    padding: 2px 7px;
  }
  .foot {
    font-size: 12px !important;
    color: var(--text-3) !important;
    margin-top: 14px !important;
  }
</style>
