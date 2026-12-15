<script lang="ts">
  import { api, type SystemInfo } from "../lib/api";
  import { store, applyMotion, applyTheme } from "../lib/state.svelte";
  import { addFolder } from "../lib/actions";
  import { ago, plural } from "../lib/format";
  import { outputIcon } from "../lib/menus";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import SendButton from "../components/SendButton.svelte";
  import Slider from "../components/Slider.svelte";

  let info = $state<SystemInfo | null>(null);
  $effect(() => {
    api.systemInfo().then((i) => (info = i));
    api.folders().then((f) => (store.folders = f));
  });

  // Keep the list right while it is on screen, as devices come and go.
  $effect(() => {
    store.loadOutputs();
    const timer = setInterval(() => store.loadOutputs(), 3000);
    return () => clearInterval(timer);
  });
  const out = $derived(store.outputs);
  const missing = $derived(out.selected && !out.devices.includes(out.selected) ? out.selected : null);

  async function set(key: string, value: string) {
    store.settings[key] = value;
    await api.setSetting(key, value);
    if (key === "theme") applyTheme(value);
    if (key === "motion") applyMotion(value);
  }

  async function removeFolder(id: number, path: string) {
    await api.removeFolder(id);
    store.folders = await api.folders();
    store.toast(`Removed ${path.split(/[\\/]/).pop()} from your library. The files were not touched.`);
  }

  const online = $derived(store.settings.online_lookup !== "0");
  const tray = $derived(store.settings.close_to_tray === "1");
  const theme = $derived(store.settings.theme ?? "system");
  const motion = $derived(store.settings.motion ?? "system");
  const translation = $derived(store.settings.lyrics_translation ?? "below");

  // ---------- playback ----------
  const on = (key: string) => store.settings[key] !== "0";
  const tenth = (v: number) => Math.round(v * 10) / 10;
  let sliding = $state<number | null>(null);
  const gap = $derived(sliding ?? Number(store.settings.gap ?? 0.3));
  const seconds = (v: number) => (v < 0.05 ? "No gap" : `${v.toFixed(1)} s`);

  // ---------- your phone ----------
  let url = $state("");
  let key = $state("");
  let connecting = $state(false);
  let problem = $state("");
  async function connect(e: SubmitEvent) {
    e.preventDefault();
    connecting = true;
    problem = "";
    try {
      await api.setSite(url, key);
      await store.loadSite();
      store.toast("Connected to your phone's Crate");
    } catch (err) {
      problem = String(err);
    }
    key = "";
    connecting = false;
  }
  async function disconnect() {
    await api.forgetSite();
    await store.loadSite();
  }

  // ---------- what you enjoy ----------
  let loved = $state<[number, number][]>([]);
  $effect(() => {
    store.tracks;
    api.favorites().then((l) => (loved = l));
  });
  function startOver() {
    store.confirm("Start over?", "Crate forgets how often you finished, repeated and skipped songs. Your likes and play counts stay.", "Forget it", async () => {
      await api.forgetHabits();
      loved = await api.favorites();
    });
  }
  const hours = $derived(store.tracks.reduce((n, t) => n + t.duration, 0) / 3600);
</script>

{#snippet choice(key: string, title: string, text: string)}
  <label class="toggle">
    <div>
      <div class="label">{title}</div>
      <div class="desc">{text}</div>
    </div>
    <input type="checkbox" role="switch" checked={on(key)} onchange={(e) => set(key, e.currentTarget.checked ? "1" : "0")} />
  </label>
{/snippet}
{#snippet song()}
  <span class="gap-song">{#each [5, 9, 14, 8, 12, 17, 10, 6] as n, i}<i style:--h="{n * 5}%" style:--i={i}></i>{/each}</span>
{/snippet}

<div class="view-pad settings">
  <header>
    <h1>Settings</h1>
    <p>{plural(store.tracks.length, "song")}, {hours < 1 ? `${Math.round(hours * 60)} minutes` : `${hours.toFixed(1)} hours`} of music</p>
  </header>

  <section>
    <h2><i><Icon name="play" size={14} /></i>Playback</h2>
    <div class="line">
      <span class="label">Gap between songs</span>
      <output>{seconds(gap)}</output>
    </div>
    <div class="gap-view" style:--g={gap / 3} aria-hidden="true">{@render song()}<span class="gap-dot"></span>{@render song()}</div>
    <Slider value={gap} max={3} label="Gap between songs" format={seconds} onchange={(v) => (sliding = tenth(v))} oncommit={(v) => { set("gap", String(tenth(v))); sliding = null; }} />
    <p class="desc below">Crate also cuts the silence many songs start and end with down to this. Choose no gap for albums whose songs run into each other.</p>
    {@render choice("skip_plays", "Play when I skip", "Next and previous start the song, even if the music was paused.")}
    {@render choice("keep_going", "Keep the music going", "When a list ends, songs you are likely to enjoy follow.")}
  </section>

  <section>
    <h2><i><Icon name="phone" size={16} /></i>Your phone</h2>
    {#if store.site.connected}
      <div class="line">
        <div class="fmeta">
          <div class="label ellipsis">{store.site.url.replace("https://", "")}</div>
          <div class="sub">{store.sending?.state === "sending" ? store.sending.text : store.site.lastSent ? `Last sent ${ago(store.site.lastSent)}` : "Nothing sent yet"}</div>
        </div>
        <SendButton />
        <button class="pill" onclick={disconnect}>Disconnect</button>
      </div>
      {#if store.sending?.state === "error"}<p class="problem">{store.sending.text}</p>{/if}
      {@render choice("site_auto", "Send new songs by themselves", "Whenever you add songs, or press Rescan all. Songs you delete on your phone move to this PC's Recycle Bin.")}
    {:else}
      <p class="desc">Connect the Crate website on your phone once. Then new songs get there by themselves, and songs you delete on your phone are deleted here too.</p>
      <form onsubmit={connect}>
        <input bind:value={url} placeholder="https://crate-web.yourname.workers.dev" aria-label="Your site's address" spellcheck="false" autocomplete="off" required />
        <input bind:value={key} type="password" placeholder="Your key" aria-label="Your key" autocomplete="off" required />
        <button class="pill primary" disabled={connecting}>{connecting ? "Checking…" : "Connect"}</button>
      </form>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      <p class="desc below">The key is the one you open the site with. Windows keeps it in its own password store, and Crate only sends it to that address.</p>
    {/if}
  </section>

  <section>
    <h2><i><Icon name="heart-fill" size={15} /></i>What you enjoy</h2>
    <p class="desc">Crate notices what you add, finish, repeat and skip. Songs you enjoy come up a bit more often in mixes and after a list ends. Every other song still gets its turn. This stays on your PC and your own site.</p>
    {#each loved as [id, most] (id)}
      {@const t = store.byId.get(id)}
      {#if t}
        <div class="love">
          <div class="love-art"><Cover hash={t.art} small label={t.title} /></div>
          <div class="fmeta">
            <div class="ellipsis path">{t.title}</div>
            <span class="meter" style:--p={most}><i></i></span>
          </div>
        </div>
      {/if}
    {:else}
      <p class="desc">Play a few songs and your favorites show up here.</p>
    {/each}
    {#if loved.length}<div class="row-actions over"><button class="pill small" onclick={startOver}>Start over</button></div>{/if}
  </section>


  <section>
    <h2 id="output-title"><i><Icon name="speaker" size={16} /></i>Play through</h2>
    <div class="outputs" role="radiogroup" aria-labelledby="output-title">
      <button role="radio" aria-checked={out.selected == null} class:on={out.selected == null} onclick={() => store.setOutput(null)}>
        <Icon name="speaker" size={18} />
        <span class="fmeta">
          <span class="path">System default</span>
          <span class="sub ellipsis">{out.default ?? "No output found"}</span>
        </span>
        {#if out.selected == null}<Icon name="check" size={18} />{/if}
      </button>
      {#each out.devices as d (d)}
        <button role="radio" aria-checked={out.selected === d} class:on={out.selected === d} onclick={() => store.setOutput(d)}>
          <Icon name={outputIcon(d)} size={18} />
          <span class="fmeta path ellipsis">{d}</span>
          {#if out.selected === d}<Icon name="check" size={18} />{/if}
        </button>
      {/each}
    </div>
    {#if missing}
      <p class="desc missing">{missing} isn't connected, so Crate is using {out.active ?? "the default output"}. It switches back when you reconnect it.</p>
    {/if}
  </section>

  <section>
    <h2><i><Icon name="folder" size={16} /></i>Music folders</h2>
    <p class="desc">Crate watches these folders and picks up new songs automatically. Removing a folder only removes it from Crate; your files stay where they are.</p>
    <ul class="folders">
      {#each store.folders as f (f.id)}
        <li>
          <Icon name="folder" size={18} />
          <div class="fmeta">
            <div class="ellipsis path" title={f.path}>{f.path}</div>
            <div class="sub">{plural(f.tracks, "song")}</div>
          </div>
          <button class="pill small" onclick={() => removeFolder(f.id, f.path)}>Remove</button>
        </li>
      {:else}
        <li class="none">No folders yet.</li>
      {/each}
    </ul>
    <div class="row-actions">
      <button class="pill primary" onclick={addFolder}><Icon name="plus" size={16} /> Add folder</button>
      <button class="pill" onclick={() => { api.rescan(); store.toast("Rescanning your music…"); }}>Rescan all</button>
    </div>
  </section>

  <section>
    <h2><i><Icon name="sparkle" size={16} /></i>Song info and artwork</h2>
    <label class="toggle">
      <div>
        <div class="label">Look up missing info online</div>
        <div class="desc">
          When a song has no tags or cover, Crate asks the free MusicBrainz and Cover Art Archive databases, and LRCLIB for lyrics.
          Only the artist, title and album names are sent. No account or key is needed.
        </div>
      </div>
      <input type="checkbox" role="switch" checked={online} onchange={(e) => set("online_lookup", e.currentTarget.checked ? "1" : "0")} />
    </label>
    <div class="row-actions">
      <button class="pill" disabled={!online} onclick={() => { api.identifyNow(); store.toast("Looking up missing info…"); }}>Look up now</button>
    </div>
  </section>

  <section>
    <h2><i><Icon name="grid" size={16} /></i>Appearance</h2>
    <div class="seg" role="radiogroup" aria-label="Theme">
      {#each [["system", "Match system"], ["dark", "Dark"], ["light", "Light"]] as [k, l]}
        <button role="radio" aria-checked={theme === k} class:on={theme === k} onclick={() => set("theme", k)}>{l}</button>
      {/each}
    </div>
    <div class="label motion" id="motion-label">Animations</div>
    <div class="seg" role="radiogroup" aria-labelledby="motion-label">
      {#each [["system", "Match Windows"], ["on", "On"], ["off", "Off"]] as [k, l]}
        <button role="radio" aria-checked={motion === k} class:on={motion === k} onclick={() => set("motion", k)}>{l}</button>
      {/each}
    </div>
  </section>

  <section>
    <h2><i><Icon name="lyrics" size={16} /></i>Lyrics</h2>
    <div class="label" id="tr-label">Translate lyrics to English</div>
    <p class="desc">For songs in another alphabet, such as Korean or Japanese. Only the lyrics are sent, to the free MyMemory service.</p>
    <div class="seg" role="radiogroup" aria-labelledby="tr-label">
      {#each [["below", "Below"], ["beside", "Beside"], ["first", "Translation first"], ["off", "Off"]] as [k, l]}
        <button role="radio" aria-checked={translation === k} class:on={translation === k} onclick={() => set("lyrics_translation", k)}>{l}</button>
      {/each}
    </div>
    <div class="sample" aria-hidden="true">
      {#if translation === "below"}안녕하세요<small>Hello</small>
      {:else if translation === "beside"}안녕하세요 <span>(Hello)</span>
      {:else if translation === "first"}Hello <span>(안녕하세요)</span>
      {:else}안녕하세요{/if}
    </div>
  </section>

  <section>
    <h2><i><Icon name="mini" size={16} /></i>Window</h2>
    <label class="toggle">
      <div>
        <div class="label">Keep playing in the tray when I close the window</div>
        <div class="desc">Use the tray icon to bring Crate back or quit.</div>
      </div>
      <input type="checkbox" role="switch" checked={tray} onchange={(e) => set("close_to_tray", e.currentTarget.checked ? "1" : "0")} />
    </label>
  </section>

  <section>
    <h2><i><Icon name="eq" size={16} /></i>Audio</h2>
    <dl>
      <dt>Quality</dt>
      <dd>{info ? `${(info.sampleRate / 1000).toFixed(1)} kHz, 32-bit float, resampled with a high-quality sinc filter only when needed` : "…"}</dd>
      <dt>Extra formats</dt>
      <dd>
        {#if info?.ffmpeg}
          FFmpeg found. Opus, WMA, APE, WavPack and other formats play too.
        {:else}
          FFmpeg not found. MP3, FLAC, WAV, AAC/M4A, ALAC, OGG Vorbis and AIFF play built-in. For Opus, WMA, APE and WavPack, install FFmpeg (for example <code>winget install ffmpeg</code>) and restart Crate.
        {/if}
      </dd>
      <dt>Equalizer</dt>
      <dd><button class="pill small" onclick={() => (store.eqOpen = true)}>Open equalizer</button></dd>
    </dl>
  </section>

  <section>
    <h2><i><Icon name="list" size={16} /></i>Keyboard shortcuts</h2>
    <dl class="keys">
      <dt><kbd>Space</kbd></dt><dd>Play or pause</dd>
      <dt><kbd>Ctrl</kbd> <kbd>→</kbd> / <kbd>←</kbd></dt><dd>Next / previous song</dd>
      <dt><kbd>Shift</kbd> <kbd>→</kbd> / <kbd>←</kbd></dt><dd>Seek 5 seconds</dd>
      <dt><kbd>Ctrl</kbd> <kbd>↑</kbd> / <kbd>↓</kbd></dt><dd>Volume</dd>
      <dt><kbd>Ctrl</kbd> <kbd>K</kbd></dt><dd>Search</dd>
      <dt><kbd>Ctrl</kbd> <kbd>L</kbd></dt><dd>Like the current song</dd>
      <dt><kbd>Ctrl</kbd> <kbd>E</kbd></dt><dd>Equalizer</dd>
      <dt><kbd>Ctrl</kbd> <kbd>M</kbd></dt><dd>Mini player</dd>
      <dt><kbd>Alt</kbd> <kbd>←</kbd> / <kbd>→</kbd></dt><dd>Back / forward</dd>
    </dl>
  </section>

  <section>
    <h2><i><Icon name="music" size={16} /></i>About</h2>
    <p class="desc">
      Crate plays music you already own. It never downloads songs, never needs an account, and keeps your library on this computer{store.site.connected ? " and your own site" : ""}.
      {#if info}Library data is stored in <code class="path">{info.dataDir}</code>.{/if}
    </p>
  </section>
</div>

<style>
  .settings {
    max-width: 820px;
  }
  header {
    margin: -16px -28px 18px;
    padding: 34px 28px 24px;
    background: radial-gradient(90% 150% at 0 0, color-mix(in srgb, var(--accent) 34%, transparent), transparent 70%);
  }
  header p {
    margin: 4px 0 0;
    color: var(--text-2);
    font-size: 14px;
  }
  h1 {
    font-size: 32px;
    font-weight: 800;
  }
  section {
    margin-bottom: 14px;
    padding: 18px 20px;
    border-radius: var(--radius-l);
    background: var(--bg-2);
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 16px;
    font-weight: 700;
    margin-bottom: 14px;
  }
  h2 i {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    color: #fff;
    background: linear-gradient(135deg, #ff7a59, #d9367a);
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .line .label {
    flex: 1;
    margin: 0;
  }
  output {
    color: var(--accent);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .desc.below {
    margin: 14px 0 0;
  }
  .toggle .desc {
    margin: 0;
  }
  .toggle {
    padding-top: 14px;
    margin-top: 14px;
    border-top: 1px solid var(--sep);
  }
  h2 + .toggle {
    padding-top: 0;
    margin-top: 0;
    border-top: 0;
  }
  .toggle + .row-actions {
    margin-top: 12px;
  }
  form {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  form input {
    flex: 1 1 220px;
    min-width: 0;
    height: 36px;
    padding: 0 12px;
    border-radius: var(--radius-s);
    border: 1px solid var(--sep);
    background: var(--bg-3);
    outline: none;
  }
  form input:focus {
    border-color: var(--focus);
  }
  form .pill {
    height: 36px;
  }
  .problem {
    margin: 10px 0 0;
    color: var(--accent);
  }
  .love {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 0;
  }
  .love-art {
    width: 38px;
    height: 38px;
    flex: none;
  }
  .meter {
    display: block;
    height: 5px;
    margin-top: 6px;
    overflow: hidden;
    border-radius: 3px;
    background: var(--bg-3);
  }
  .meter i {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: linear-gradient(90deg, #ff7a59, #d9367a);
    transform-origin: left;
    transform: scaleX(var(--p));
    animation: grow 700ms var(--ease-out);
  }
  @keyframes grow {
    from {
      transform: scaleX(0);
    }
  }
  .over {
    margin-top: 10px;
  }
  /* Two songs that part as the gap grows; the dot is the music crossing it. */
  .gap-view {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: calc(6px + var(--g) * 190px);
    height: 64px;
    margin: 10px 0;
    transition: gap 160ms var(--ease-out);
  }
  .gap-song {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 100%;
  }
  .gap-song i {
    width: 4px;
    height: var(--h);
    border-radius: 2px;
    background: #ff7a59;
    animation: hum 900ms ease-in-out calc(var(--i) * -170ms) infinite alternate;
  }
  .gap-song:last-child i {
    background: #d9367a;
  }
  @keyframes hum {
    to {
      transform: scaleY(0.55);
    }
  }
  .gap-dot {
    position: absolute;
    left: 50%;
    width: 5px;
    height: 5px;
    margin-left: -2.5px;
    border-radius: 50%;
    background: var(--text-1);
    animation: cross 1.5s var(--ease-out) infinite;
  }
  @keyframes cross {
    from {
      transform: translateX(calc(var(--g) * -95px - 3px));
      opacity: 0;
    }
    25%,
    75% {
      opacity: 1;
    }
    to {
      transform: translateX(calc(var(--g) * 95px + 3px));
      opacity: 0;
    }
  }
  .desc {
    color: var(--text-2);
    font-size: 13px;
    line-height: 1.55;
    margin: 0 0 12px;
  }
  .outputs {
    border-radius: var(--radius-m);
    background: var(--bg-3);
    overflow: hidden;
  }
  .outputs button {
    width: 100%;
    min-height: 48px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 14px;
    text-align: left;
    color: var(--text-2);
    transition: background var(--dur-fast);
  }
  .outputs button + button {
    border-top: 1px solid var(--sep);
  }
  .outputs button:hover {
    background: var(--hover);
  }
  .outputs button:focus-visible {
    outline-offset: -2px;
  }
  .outputs button.on,
  .outputs .on .path {
    color: var(--accent);
  }
  .outputs .fmeta > span {
    display: block;
  }
  .missing {
    margin: 10px 0 0;
  }
  .folders {
    list-style: none;
    padding: 0;
    margin: 0 0 12px;
    border-radius: var(--radius-m);
    background: var(--bg-3);
    overflow: hidden;
  }
  .folders li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    color: var(--text-2);
  }
  .folders li + li {
    border-top: 1px solid var(--sep);
  }
  .folders .none {
    color: var(--text-3);
  }
  .fmeta {
    flex: 1;
    min-width: 0;
  }
  .path {
    color: var(--text-1);
    font-size: 13px;
  }
  .sub {
    font-size: 12px;
  }
  .row-actions {
    display: flex;
    gap: 8px;
  }
  .row-actions .pill {
    gap: 6px;
  }
  .toggle {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 24px;
    cursor: pointer;
  }
  .label {
    font-weight: 600;
    margin-bottom: 4px;
  }
  input[role="switch"] {
    appearance: none;
    flex-shrink: 0;
    width: 40px;
    height: 24px;
    border-radius: 999px;
    background: var(--bg-3);
    position: relative;
    cursor: pointer;
    transition: background var(--dur);
    margin-top: 2px;
  }
  input[role="switch"]::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.3);
    transition: transform var(--dur) var(--ease-spring);
  }
  input[role="switch"]:checked {
    background: var(--accent);
  }
  input[role="switch"]:checked::after {
    transform: translateX(16px);
  }
  .sample {
    margin-top: 12px;
    padding: 12px 16px;
    border-radius: var(--radius-m);
    background: var(--bg-3);
    font: 700 17px/1.3 var(--font-display);
  }
  .sample small,
  .sample span {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-2);
  }
  .sample small {
    display: block;
  }
  .motion {
    margin-top: 16px;
  }
  .seg {
    display: inline-flex;
    padding: 3px;
    border-radius: 10px;
    background: var(--bg-3);
  }
  .seg button {
    padding: 6px 14px;
    border-radius: 7px;
    color: var(--text-2);
    font-weight: 600;
    font-size: 13px;
  }
  .seg button.on {
    background: var(--bg-1);
    color: var(--text-1);
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.2);
  }
  dl {
    display: grid;
    grid-template-columns: minmax(90px, 160px) minmax(0, 1fr);
    gap: 10px 16px;
    margin: 0;
    font-size: 13px;
  }
  dt {
    color: var(--text-2);
  }
  dd {
    margin: 0;
    line-height: 1.5;
  }
  .keys dt {
    white-space: nowrap;
  }
  kbd {
    font: 11px var(--font);
    border: 1px solid var(--sep);
    border-bottom-width: 2px;
    border-radius: 4px;
    padding: 1px 6px;
    color: var(--text-1);
  }
  code {
    background: var(--bg-3);
    padding: 1px 5px;
    border-radius: 4px;
    font-size: 12px;
    word-break: break-all;
  }
</style>
