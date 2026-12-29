<!-- Videos that are neither a film nor a series: courses, clips, phone videos. -->
<script>
  import { onMount } from "svelte";
  import WideCard from "./WideCard.svelte";
  import { main, setRoom, toneOf } from "./app.svelte.js";

  let query = $state("");

  let groups = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const map = new Map();
    for (const card of main.other) {
      if (!words.every((w) => `${card.title} ${card.folder ?? ""}`.toLowerCase().includes(w))) continue;
      // Two library folders may each have a folder of the same name.
      const id = card.folder === null ? "" : `${card.root}|${card.folder}`;
      map.set(id, [...(map.get(id) ?? []), card]);
    }
    return [...map]
      .map(([id, cards]) => ({ id, folder: cards[0].folder, cards: cards.toSorted((a, b) => a.title.localeCompare(b.title, undefined, { numeric: true })) }))
      .toSorted((a, b) => (a.folder === null) - (b.folder === null) || a.folder.localeCompare(b.folder));
  });
  onMount(() => setRoom(toneOf({ title: "Other videos" })));

</script>

<div class="page">
  <div class="top">
    <h1>Other videos</h1>
    <span class="space"></span>
    <input class="field" type="text" aria-label="Filter other videos" placeholder="Filter" bind:value={query} dir="auto" />
  </div>
  <p class="note">Courses, clips and anything that does not look like a film or a series. They stay out of Home and search, and are never looked up online.</p>
  {#each groups as { id, folder, cards } (id)}
    <section>
      <header>
        <h2 dir="auto">{folder ?? "Not in a folder"}</h2><span class="figures count">{cards.length}</span>
      </header>
      <div class="wide-wall">{#each cards as card (card.id)}<WideCard {card} />{/each}</div>
    </section>
  {/each}
</div>

<style>
  .top { display: flex; align-items: center; gap: 12px; }
  .space { flex: 1; }
  .note { margin-top: 12px; }
  section { margin-top: 38px; content-visibility: auto; contain-intrinsic-size: auto 420px; }
  header { display: flex; align-items: center; gap: 12px; margin-bottom: 14px; }
  .count { color: var(--ink-2); }
</style>
