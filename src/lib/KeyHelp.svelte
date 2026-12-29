<!-- The small question mark beside a key: what it is for, how to get one, and where it goes. -->
<script>
  import { VAULT } from "./system.js";
  import { tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { ExternalLink, X } from "@lucide/svelte";
  import { GUIDES } from "./guides.js";

  let { service } = $props();

  let guide = $derived(GUIDES[service]);
  let open = $state(false);
  let button = $state(), card = $state();
  let place = $state({});
  let error = $state(null);
  const id = $props.id();

  async function show() {
    const r = button.getBoundingClientRect();
    const wide = Math.min(390, innerWidth - 32);
    const left = Math.max(16, Math.min(r.left - 14, innerWidth - wide - 16));
    const up = innerHeight - r.bottom < 400 && r.top > innerHeight - r.bottom;
    place = { left, wide, top: up ? "auto" : `${r.bottom + 8}px`, bottom: up ? `${innerHeight - r.top + 8}px` : "auto", room: (up ? r.top : innerHeight - r.bottom) - 24 };
    [open, error] = [true, null];
    await tick();
    card.showPopover();
    card.focus({ preventScroll: true });
  }
  function hide(back = true) {
    open = false;
    if (back) button?.focus({ preventScroll: true });
  }
  function onkeydown(event) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    hide();
  }
  const away = (event) => open && !card?.contains(event.target) && !button.contains(event.target) && hide(false);
</script>

<svelte:window onpointerdown={away} onresize={() => (open = false)} onscrollcapture={away} />

<button type="button" class="ask" bind:this={button} aria-label="How to get a {guide.name} key" title="How to get a {guide.name} key" aria-expanded={open} aria-controls={id} onclick={() => (open ? hide() : show())}>?</button>
{#if open}
  <div {id} class="card" popover="manual" role="dialog" tabindex="-1" aria-label="{guide.name} key" bind:this={card} {onkeydown}
    style:left="{place.left}px" style:width="{place.wide}px" style:top={place.top} style:bottom={place.bottom} style:max-height="{place.room}px">
    <header><h4>{guide.name} key</h4><button type="button" class="shut" aria-label="Close" onclick={() => hide()}><X size={16} /></button></header>
    <p>{guide.why}</p>
    <ol>{#each guide.steps as step, i (i)}<li>{step}</li>{/each}</ol>
    <button type="button" class="btn" onclick={() => invoke("open_link", { name: service }).catch((e) => (error = String(e)))}><ExternalLink size={16} />Open {guide.site}</button>
    {#if error}<p class="problem" role="alert">{error}</p>{/if}
    <p class="safe">Your key stays on this PC, in {VAULT}. It is sent to {guide.name} only.</p>
  </div>
{/if}

<style>
  .ask { display: inline-grid; place-items: center; width: 22px; height: 22px; border-radius: 50%; background: color-mix(in oklab, var(--ink) 16%, transparent); font-size: 13px; font-weight: 600; line-height: 1; vertical-align: 2px; }
  .ask:hover, .ask[aria-expanded="true"] { background: var(--paper); color: var(--on-paper); }
  .card { position: fixed; inset: auto; margin: 0; padding: 18px 20px 20px; border: 1px solid var(--band-3); border-radius: 16px; background: var(--band); color: var(--ink); box-shadow: 0 18px 44px oklch(0 0 0 / 0.5); overflow-y: auto; font-size: 15px; font-weight: 350; line-height: 1.5; letter-spacing: 0; }
  .card:focus { outline: none; }
  header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 6px; }
  h4 { margin: 0; font-size: 1.07em; font-weight: 560; }
  .shut { display: grid; place-items: center; width: 30px; height: 30px; margin: -4px -8px 0 0; border-radius: 8px; color: var(--ink-2); }
  .shut:hover { background: color-mix(in oklab, var(--ink) 13%, transparent); color: var(--ink); }
  p { color: var(--ink-2); }
  ol { display: grid; gap: 7px; margin: 12px 0 16px; padding-inline-start: 20px; list-style: decimal; }
  li::marker { color: var(--gilt); font-weight: 560; }
  .problem { margin-top: 10px; color: var(--warn); }
  .safe { margin-top: 14px; font-size: 0.87em; }
</style>
