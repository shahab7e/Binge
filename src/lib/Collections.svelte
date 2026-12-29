<script>
  import { onMount } from "svelte";
  import Poster from "./Poster.svelte";
  import Row from "./Row.svelte";
  import { main, setRoom, toneOf } from "./app.svelte.js";

  let groups = $derived.by(() => {
    const map = new Map();
    for (const card of main.titles) {
      if (!card.collection) continue;
      if (!map.has(card.collection)) map.set(card.collection, []);
      map.get(card.collection).push(card);
    }
    return [...map]
      .map(([name, cards]) => ({ name, cards: cards.toSorted((a, b) => (a.year ?? 0) - (b.year ?? 0)) }))
      .toSorted((a, b) => b.cards.length - a.cards.length || a.name.localeCompare(b.name));
  });
  onMount(() => setRoom(toneOf({ title: "Collections" })));
</script>

<div class="page">
  <h1>Collections</h1>
  {#each groups as { name, cards } (name)}
    <Row heading={name}>{#each cards as card (card.id)}<li><Poster {card} /></li>{/each}</Row>
  {:else}
    <p class="note">Films that belong together, such as a trilogy, gather here once Binge has identified them.</p>
  {/each}
</div>

<style>
  .note { margin-top: 26px; }
</style>
