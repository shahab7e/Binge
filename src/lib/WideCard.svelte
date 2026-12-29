<!-- A 16:9 card for clips and lessons. -->
<script>
  import { Check } from "@lucide/svelte";
  import Picture from "./Picture.svelte";
  import { art, go } from "./app.svelte.js";

  let { card } = $props();
</script>

<button class="card" onclick={() => go("title", { id: card.id })}>
  <span class="frame">
    <Picture src={art(card.backdrop ?? card.poster, "w500")} title={card.title} ratio="16 / 9" />
    {#if card.unwatched === 0}<span class="seen"><Check size={14} strokeWidth={3} aria-label="Watched" /></span>{/if}
  </span>
  <span class="title" dir="auto">{card.title}</span>
  <span class="sub figures">{card.year ?? ""}</span>
</button>

<style>
  .card { display: block; width: 100%; }
  .frame { position: relative; display: block; border-radius: 10px; transition: box-shadow 200ms var(--ease); }
  .card:hover .frame, .card:focus-visible .frame { box-shadow: 0 0 0 2px var(--paper); }
  .seen { position: absolute; right: 8px; top: 8px; display: grid; place-items: center; width: 24px; height: 24px; border-radius: 50%; background: var(--paper); color: var(--on-paper); }
  .title, .sub { display: block; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .title { margin-top: 11px; font-weight: 450; }
  .sub { min-height: 20px; font-size: 0.87em; color: var(--ink-2); }
</style>
