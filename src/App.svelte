<script>
  import { onMount, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { ArrowLeft, Clapperboard, Compass, Heart, Layers, Minus, PanelLeft, Search as SearchIcon, Settings as Gear, Shapes, Square, Tv, X } from "@lucide/svelte";
  import Browse from "./lib/Browse.svelte";
  import Collections from "./lib/Collections.svelte";
  import Home from "./lib/Home.svelte";
  import Other from "./lib/Other.svelte";
  import Player from "./lib/Player.svelte";
  import Search from "./lib/Search.svelte";
  import Settings from "./lib/Settings.svelte";
  import Support from "./lib/Support.svelte";
  import Title from "./lib/Title.svelte";
  import { isBrowserShortcut, keyOf } from "./lib/keys.js";
  import { goBack, goTop, main, nav, play, playing, room, start } from "./lib/app.svelte.js";

  const appWindow = getCurrentWindow();
  let page = $state();
  let scrolled = $state(false);
  let slim = $state(localStorage.getItem("slim") === "1");

  $effect(() => {
    document.documentElement.classList.toggle("slim", slim);
    localStorage.setItem("slim", slim ? "1" : "0");
  });

  onMount(async () => {
    const ready = start();
    const file = await invoke("startup_file");
    await ready;
    if (file) play(file, null);
    invoke("player_warm");
    // Opened from the file manager while Binge is running already.
    listen("open-file", ({ payload }) => play(payload, null));
  });

  // A new page starts at its top; going back returns to where it was.
  $effect(() => {
    nav.view, nav.params;
    if (!page) return;
    // The keyboard goes along to the new page, so that it can be scrolled at once.
    if (!page.contains(document.activeElement)) page.focus({ preventScroll: true });
    const [wanted, begun] = [untrack(() => nav.scroll), performance.now()];
    let frame;
    // Some pages grow only once their details are there.
    const settle = () => {
      page?.scrollTo(0, wanted);
      if (page && page.scrollTop < wanted - 1 && performance.now() - begun < 900) frame = requestAnimationFrame(settle);
    };
    settle();
    return () => cancelAnimationFrame(frame);
  });

  /** The B of the icon. */
  const MARK = "M12.6 2.0L24.7 9.0A3.5 3.5 0 0 1 24.7 15.0L23.0 16.0L24.6 17.0A3.5 3.5 0 0 1 24.6 23.0L12.6 30.0L12.6 24.0L16.1 22.0L16.1 24.0L21.6 20.8A0.9 0.9 0 0 0 21.6 19.2L19.5 18.0L5.6 26.1L5.6 12.0A3.5 3.5 0 0 1 10.8 9.0L17.8 13.0L14.3 15.0L10.4 12.8A0.9 0.9 0 0 0 9.1 13.6L9.1 20.0L21.6 12.8A0.9 0.9 0 0 0 21.6 11.2L12.6 6.0Z";

  const TABS = [
    ["search", "Search", SearchIcon],
    ["home", "Home", Compass],
    ["films", "Films", Clapperboard],
    ["series", "Series", Tv],
    ["collections", "Collections", Layers],
  ];

  let status = $derived.by(() => {
    const p = main.progress;
    if (!p) return null;
    return p.step === "matching" ? `Identifying ${p.done} of ${p.total}` : "Checking folders";
  });

  function onkeydown(event) {
    // A dialog has the keyboard to itself.
    if (playing.now || document.querySelector("dialog[open]")) return;
    const typing = /INPUT|SELECT|TEXTAREA/.test(event.target.tagName);
    const key = keyOf(event);
    if ((event.ctrlKey && key === "f") || (key === "/" && !typing && !event.ctrlKey)) {
      event.preventDefault();
      if (nav.view !== "search" || nav.params.person) goTop("search");
      else nav.ask++;
    } else if ((event.altKey && event.key === "ArrowLeft") || (event.key === "Backspace" && !typing)) {
      event.preventDefault();
      goBack();
    } else if (event.key === "F5") {
      event.preventDefault();
      main.refresh();
    }
  }
  function onscroll() {
    scrolled = page.scrollTop > 12;
  }
  /** Before anything else gets the key, whatever is open or focused. */
  function onkeydowncapture(event) {
    if (isBrowserShortcut(event)) event.preventDefault();
  }
  // The thumb button many mice have for "back".
  const onmouseup = (event) => event.button === 3 && !playing.now && goBack();
</script>

<!-- The browser's own menu offers printing and reloading; text fields keep theirs. -->
<svelte:window oncontextmenu={(e) => !/INPUT|TEXTAREA/.test(e.target.tagName) && e.preventDefault()} {onkeydowncapture} {onkeydown} {onmouseup} />

{#snippet item(view, label, Icon, params = {})}
  <button aria-current={nav.view === view && !nav.params.person ? "page" : undefined} aria-label={label} title={label} onclick={() => goTop(view, params)}>
    <Icon size={20} strokeWidth={1.9} /><span>{label}</span>
  </button>
{/snippet}

<div class={["app", "toned", { playing: playing.now }]} style:--h={room.h} style:--c={room.c}>
  {#if playing.now}
    {#key playing.now.path}<Player now={playing.now} />{/key}
  {:else}
    <div class="ground"></div>
    <main class="scroll" tabindex="-1" bind:this={page} onscroll={onscroll}>
      {#if main.error}<p class="problem page-problem" role="alert">{main.error}</p>{/if}
      {#if nav.view === "home"}<Home />
      {:else if nav.view === "films"}{#key "films"}<Browse heading="Films" kind="movie" />{/key}
      {:else if nav.view === "series"}{#key "series"}<Browse heading="Series" kind="show" />{/key}
      {:else if nav.view === "browse"}{#key nav.params}<Browse heading={nav.params.genre} {...nav.params} />{/key}
      {:else if nav.view === "collections"}<Collections />
      {:else if nav.view === "other"}<Other />
      {:else if nav.view === "title"}{#key nav.params}<Title {...nav.params} />{/key}
      {:else if nav.view === "search"}{#key nav.params}<Search />{/key}
      {:else if nav.view === "support"}<Support />
      {:else}<Settings />{/if}
    </main>

    <div class={["drag", { scrolled }]} data-tauri-drag-region>
      {#if nav.back.length}
        <button class="btn icon back" aria-label="Back" title="Back (Alt+←)" onclick={goBack}><ArrowLeft size={20} /></button>
      {/if}
    </div>

    <nav aria-label="Library">
      <button class="brand" aria-label="Binge, home" onclick={() => goTop("home")}>
        <svg viewBox="0 0 32 32" width="28" height="28" aria-hidden="true">
          <path d={MARK} fill="var(--ink)" />
        </svg>
        <span>Binge</span>
      </button>
      {#each TABS as [view, label, Icon] (view)}{@render item(view, label, Icon)}{/each}
      {#if main.other.length}{@render item("other", "Other videos", Shapes)}{/if}
      <span class="push"></span>
      {#if status}<p class="status figures" role="status">{status}</p>{/if}
      {@render item("support", "Support", Heart)}
      {@render item("settings", "Settings", Gear)}
      <button class="collapse" aria-label={slim ? "Show names" : "Narrow the sidebar"} aria-expanded={!slim} onclick={() => (slim = !slim)}><PanelLeft size={20} strokeWidth={1.9} /><span>Collapse</span></button>
    </nav>

    <div class="window">
      <button aria-label="Minimise" onclick={() => appWindow.minimize()}><Minus size={16} /></button>
      <button aria-label="Maximise" onclick={() => appWindow.toggleMaximize()}><Square size={13} /></button>
      <button class="shut" aria-label="Close" onclick={() => appWindow.close()}><X size={17} /></button>
    </div>
  {/if}
</div>

<style>
  .ground { position: absolute; inset: 0; background: var(--ground); }
  .app { position: relative; height: 100%; color: var(--ink); overflow: hidden; transition: --h 900ms var(--ease), --c 900ms var(--ease); }
  /* The page spans the window, so a picture can run on beneath the sidebar. */
  main { position: absolute; inset: 0; padding-left: var(--rail); overflow-x: hidden; scroll-padding-block: 92px 24px; }

  nav { position: absolute; inset: 0 auto 0 0; display: flex; flex-direction: column; gap: 3px; width: var(--rail); padding: 26px 14px 16px; }
  nav button { display: flex; align-items: center; gap: 14px; min-height: 42px; padding: 0 13px; border-radius: 11px; font-weight: 450; color: color-mix(in oklab, var(--ink) 84%, transparent); transition: background-color 160ms var(--ease), color 160ms var(--ease); }
  nav .brand { gap: 11px; min-height: 52px; margin-bottom: 14px; padding-left: 11px; font-size: 1.25em; font-weight: 640; letter-spacing: -0.02em; color: var(--ink); }
  nav button:hover { background: color-mix(in oklab, var(--ink) 9%, transparent); color: var(--ink); }
  nav [aria-current] { background: color-mix(in oklab, var(--ink) 15%, transparent); color: var(--ink); font-weight: 540; }
  nav [aria-current] :global(svg) { color: var(--gilt); }
  nav :global(svg) { flex: none; }
  .push { flex: 1; }
  .status { padding: 0 13px 8px; font-size: 0.87em; color: var(--ink-2); }
  :global(:root.slim) nav button span, :global(:root.slim) .brand span, :global(:root.slim) .status { display: none; }

  /* The scrollbar starts below the window buttons and ends clear of the corner. */
  main::-webkit-scrollbar-track { margin-block: 48px 10px; }

  .drag { position: absolute; inset: 0 138px auto var(--rail); height: 58px; }
  /* Once the page moves, whatever passes under the top fades out, so the back
     and window buttons stay readable over any picture. */
  .drag::before {
    content: "";
    position: absolute;
    inset: 0 -138px auto calc(var(--rail) * -1);
    height: 84px;
    background: linear-gradient(var(--ground) 34%, color-mix(in oklab, var(--ground) 72%, transparent) 62%, transparent);
    opacity: 0;
    transition: opacity 200ms var(--ease);
    pointer-events: none;
  }
  .drag.scrolled::before { opacity: 1; }
  .back { position: absolute; top: 14px; left: calc(var(--edge) - 10px); backdrop-filter: blur(14px); }
  .window { position: absolute; z-index: 30; top: 0; right: 0; display: flex; border-end-start-radius: 12px; background: color-mix(in oklab, var(--ground) 52%, transparent); }
  .window button { display: grid; place-items: center; width: 46px; height: 36px; color: var(--ink); }
  .window button:hover { background: color-mix(in oklab, var(--ink) 16%, transparent); }
  .window .shut:hover { background: oklch(0.55 0.19 27); }
  .window button:focus-visible { outline-offset: -3px; }
  .page-problem { padding: 70px var(--edge) 0; }
  @media (max-width: 1020px) {
    nav button span, .brand span, .status { display: none; }
    :global(:root) { --rail: 76px; }
    .collapse { display: none !important; }
  }
</style>
