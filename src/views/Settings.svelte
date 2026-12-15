<script lang="ts">
  import { api, type SystemInfo } from "../lib/api";
  import { store, applyMotion, applyTheme } from "../lib/state.svelte";
  import { addFolder } from "../lib/actions";
  import { plural } from "../lib/format";
  import { outputIcon } from "../lib/menus";
  import Icon from "../components/Icon.svelte";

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
</script>

<div class="view-pad settings">
  <h1>Settings</h1>

  <section>
    <h2 id="output-title">Play through</h2>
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
    <h2>Music folders</h2>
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
    <h2>Song info and artwork</h2>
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
    <h2>Appearance</h2>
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
    <h2>Lyrics</h2>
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
    <h2>Window</h2>
    <label class="toggle">
      <div>
        <div class="label">Keep playing in the tray when I close the window</div>
        <div class="desc">Use the tray icon to bring Crate back or quit.</div>
      </div>
      <input type="checkbox" role="switch" checked={tray} onchange={(e) => set("close_to_tray", e.currentTarget.checked ? "1" : "0")} />
    </label>
  </section>

  <section>
    <h2>Audio</h2>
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
    <h2>Keyboard shortcuts</h2>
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
    <h2>About</h2>
    <p class="desc">
      Crate plays music you already own. It never downloads songs, never needs an account, and keeps your library on this computer.
      {#if info}Library data is stored in <code class="path">{info.dataDir}</code>.{/if}
    </p>
  </section>
</div>

<style>
  .settings {
    max-width: 820px;
  }
  h1 {
    font-size: 30px;
    font-weight: 800;
    margin: 12px 0 8px;
  }
  section {
    padding: 22px 0;
    border-bottom: 1px solid var(--sep);
  }
  h2 {
    font-size: 17px;
    font-weight: 700;
    margin-bottom: 8px;
  }
  .desc {
    color: var(--text-2);
    font-size: 13px;
    line-height: 1.55;
    margin: 0 0 12px;
  }
  .outputs {
    border-radius: var(--radius-m);
    background: var(--bg-2);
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
    background: var(--bg-2);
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
    background: var(--bg-2);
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
    background: var(--bg-2);
  }
  .seg button {
    padding: 6px 14px;
    border-radius: 7px;
    color: var(--text-2);
    font-weight: 600;
    font-size: 13px;
  }
  .seg button.on {
    background: var(--bg-3);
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
