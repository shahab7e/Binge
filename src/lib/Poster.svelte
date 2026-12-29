<script>
  import { Check } from "@lucide/svelte";
  import Picture from "./Picture.svelte";
  import { art, go } from "./app.svelte.js";

  let { card } = $props();

  let seen = $derived(card.unwatched === 0);
  let sub = $derived(
    card.kind === "show" && card.unwatched > 0 ? `${card.unwatched} to watch` : (card.year ?? (card.state === "unmatched" ? "Not identified" : "")),
  );
</script>

<button class="poster" onclick={() => go("title", { id: card.id })}>
  <span class="lift"><Picture src={art(card.poster, "w342")} title={card.title} sub={card.year} />
    {#if seen}<span class="seen"><Check size={14} strokeWidth={3} aria-label="Watched" /></span>{/if}</span>
  <span class="title" dir="auto">{card.title}</span>
  <span class="sub figures">{sub}</span>
</button>

<style>
  .poster { display: block; width: 100%; }
  .lift { display: block; position: relative; border-radius: 10px; transition: transform 240ms var(--ease), box-shadow 240ms var(--ease); }
  .poster:hover .lift, .poster:focus-visible .lift { transform: scale(1.045); box-shadow: 0 14px 32px oklch(0.06 0.01 0 / 0.5); }
  .seen { position: absolute; right: 8px; bottom: 8px; display: grid; place-items: center; width: 24px; height: 24px; border-radius: 50%; background: var(--paper); color: var(--on-paper); }
  .title, .sub { display: block; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .title { margin-top: 11px; font-weight: 450; }
  .sub { min-height: 20px; font-size: 0.87em; color: var(--ink-2); }
</style>
