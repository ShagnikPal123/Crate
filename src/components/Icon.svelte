<script lang="ts" module>
  // One icon language: 24px grid, 1.8 stroke, round caps. Transport controls are filled.
  const STROKE: Record<string, string> = {
    home: "M3.5 10.5 12 3.8l8.5 6.7V20a1 1 0 0 1-1 1h-4.8v-6.2H9.3V21H4.5a1 1 0 0 1-1-1z",
    search: "M10.8 18.1a7.3 7.3 0 1 0 0-14.6 7.3 7.3 0 0 0 0 14.6zM16 16l4.5 4.5",
    library: "M4 3.5v17M9 3.5v17M14 4.2l5.6 15.6",
    plus: "M12 5v14M5 12h14",
    heart: "M12 20.3s-7.8-4.6-8.9-10A4.9 4.9 0 0 1 12 6.6a4.9 4.9 0 0 1 8.9 3.7c-1.1 5.4-8.9 10-8.9 10z",
    shuffle: "M3 17h3.5c2 0 3.2-1 4.3-2.6l2.4-4.8C14.3 8 15.5 7 17.5 7H21M18 4l3 3-3 3M3 7h3.5c1.4 0 2.4.5 3.2 1.4M21 17h-3.5c-1.4 0-2.4-.5-3.2-1.4M18 14l3 3-3 3",
    repeat: "M17 2.5 20.5 6 17 9.5M3.5 11V9.5A3.5 3.5 0 0 1 7 6h13.5M7 21.5 3.5 18 7 14.5M20.5 13v1.5A3.5 3.5 0 0 1 17 18H3.5",
    queue: "M3.5 6h11M3.5 12h11M3.5 18h7M17.5 14.5v6M14.5 17.5h6",
    lyrics: "M4 5.5h16v10H9.5L5.5 19v-3.5H4zM8 9h8M8 12h5",
    eq: "M6 4v5M6 13v7M12 4v9M12 17v3M18 4v3M18 11v9M3.8 11h4.4M9.8 15h4.4M15.8 9h4.4",
    mini: "M3.5 5.5h17v13h-17zM12.5 12h6v4.5h-6z",
    expand: "M14 4h6v6M10 20H4v-6M20 4l-6.5 6.5M4 20l6.5-6.5",
    collapse: "M19.5 9.5h-5v-5M4.5 14.5h5v5M14.5 9.5 20 4M9.5 14.5 4 20",
    close: "M6 6l12 12M18 6 6 18",
    minimize: "M5 12h14",
    maximize: "M5.5 5.5h13v13h-13z",
    back: "M15 5l-7 7 7 7",
    forward: "M9 5l7 7-7 7",
    down: "M6 9l6 6 6-6",
    more: "M5 12h.01M12 12h.01M19 12h.01",
    folder: "M3.5 6.5a1 1 0 0 1 1-1h4.7l2 2h8.3a1 1 0 0 1 1 1v9.5a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1z",
    music: "M9 18.5V5.5l11-2v13M9 18.5a2.8 2.8 0 1 1-5.6 0 2.8 2.8 0 0 1 5.6 0zM20 16.5a2.8 2.8 0 1 1-5.6 0 2.8 2.8 0 0 1 5.6 0z",
    disc: "M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM12 14.2a2.2 2.2 0 1 0 0-4.4 2.2 2.2 0 0 0 0 4.4z",
    user: "M12 12a4.2 4.2 0 1 0 0-8.4 4.2 4.2 0 0 0 0 8.4zM4 20.5c.9-3.9 4-6 8-6s7.1 2.1 8 6",
    clock: "M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM12 7.5V12l3 2",
    settings: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 13.5l1.6 1.3-1.8 3.1-2-.7a7 7 0 0 1-2 1.2L14.8 21h-3.6l-.4-2.1a7 7 0 0 1-2-1.2l-2 .7-1.8-3.1 1.6-1.3a7 7 0 0 1 0-2.4L5 10.2l1.8-3.1 2 .7a7 7 0 0 1 2-1.2L11.2 3h3.6l.4 2.1a7 7 0 0 1 2 1.2l2-.7 1.8 3.1-1.6 1.3a7 7 0 0 1 0 2.5z",
    radio: "M8.5 8.5a5 5 0 0 0 0 7M15.5 8.5a5 5 0 0 1 0 7M5.6 5.6a9 9 0 0 0 0 12.8M18.4 5.6a9 9 0 0 1 0 12.8M12 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2z",
    trash: "M4.5 7h15M9.5 7V4.5h5V7M6.5 7l.8 13h9.4l.8-13",
    check: "M5 12.5l4.5 4.5L19 7.5",
    list: "M8.5 6h12M8.5 12h12M8.5 18h12M3.5 6h.01M3.5 12h.01M3.5 18h.01",
    grid: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    vol0: "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM16 9.5l5 5M21 9.5l-5 5",
    vol1: "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15.5 9.5a3.5 3.5 0 0 1 0 5",
    vol2: "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15.5 9.5a3.5 3.5 0 0 1 0 5M18 7a7 7 0 0 1 0 10",
    speaker: "M7 3.5h10a1 1 0 0 1 1 1v15a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1v-15a1 1 0 0 1 1-1zM12 17.3a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM12 7.4h.01",
    boost: "M13.2 3 5.5 13.4h5.2L9.8 21l8.2-11h-5.4z",
    speed: "M4.9 18.2a9 9 0 1 1 14.2 0M12 13.2l3.8-4.4M12 14.4a1.2 1.2 0 1 0 0-2.4 1.2 1.2 0 0 0 0 2.4z",
    headphones: "M4 15.5V12a8 8 0 0 1 16 0v3.5M4 14.5h2.2a1 1 0 0 1 1 1v3.7a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1zM20 14.5h-2.2a1 1 0 0 0-1 1v3.7a1 1 0 0 0 1 1H19a1 1 0 0 0 1-1z",
    wave: "M3 12h2M7 8v8M11 4v16M15 7v10M19 10v4M21 12h0",
    reveal: "M14 4h6v6M20 4l-8.5 8.5M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5",
    edit: "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4",
    sparkle: "M12 3.5l1.8 5 5 1.8-5 1.8-1.8 5-1.8-5-5-1.8 5-1.8zM18.5 16l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z",
    sort: "M7 4v16M3.5 16.5 7 20l3.5-3.5M17 20V4M13.5 7.5 17 4l3.5 3.5",
    up: "M12 19.5V5M5.5 11.5 12 5l6.5 6.5",
    top: "M12 20V8.5M6 14.5l6-6 6 6M5 4h14",
    end: "M12 4v11.5M6 9.5l6 6 6-6M5 20h14",
    handle: "M4.5 9h15M4.5 15h15",
    phone: "M8 3h8a1.5 1.5 0 0 1 1.5 1.5v15A1.5 1.5 0 0 1 16 21H8a1.5 1.5 0 0 1-1.5-1.5v-15A1.5 1.5 0 0 1 8 3zM11 18h2",
    drop: "M12 4v11M7.5 10.5 12 15l4.5-4.5M4.5 15.5v3a1.5 1.5 0 0 0 1.5 1.5h12a1.5 1.5 0 0 0 1.5-1.5v-3",
  };
  const FILL: Record<string, string> = {
    play: "M8 5.2v13.6a.9.9 0 0 0 1.4.8l10.4-6.8a.9.9 0 0 0 0-1.6L9.4 4.4A.9.9 0 0 0 8 5.2z",
    pause: "M7 4.5h3.2v15H7zM13.8 4.5H17v15h-3.2z",
    next: "M5.5 5.6v12.8a.8.8 0 0 0 1.3.6l8.7-6.4a.8.8 0 0 0 0-1.2L6.8 5a.8.8 0 0 0-1.3.6zM16.8 5h2.4v14h-2.4z",
    prev: "M18.5 5.6v12.8a.8.8 0 0 1-1.3.6l-8.7-6.4a.8.8 0 0 1 0-1.2L17.2 5a.8.8 0 0 1 1.3.6zM4.8 5h2.4v14H4.8z",
    "home-fill": "M3.5 10.5 12 3.8l8.5 6.7V20a1 1 0 0 1-1 1h-4.8v-6.2H9.3V21H4.5a1 1 0 0 1-1-1z",
    "heart-fill": "M12 20.3s-7.8-4.6-8.9-10A4.9 4.9 0 0 1 12 6.6a4.9 4.9 0 0 1 8.9 3.7c-1.1 5.4-8.9 10-8.9 10z",
  };
</script>

<script lang="ts">
  let { name, size = 20, class: cls = "" }: { name: string; size?: number; class?: string } = $props();
</script>

<svg
  class={cls}
  width={size}
  height={size}
  viewBox="0 0 24 24"
  aria-hidden="true"
  fill={FILL[name] ? "currentColor" : "none"}
  stroke={FILL[name] && name !== "home-fill" ? "none" : "currentColor"}
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <path d={FILL[name] ?? STROKE[name] ?? ""} />
  {#if name === "repeat-one"}
    <path d={STROKE.repeat} />
    <circle cx="18.5" cy="6" r="6" fill="currentColor" stroke="none" />
    <path d="M17 4.6 18.9 3.3v5.6" stroke="var(--bg-1)" stroke-width="1.9" />
  {/if}
</svg>
