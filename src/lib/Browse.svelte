<script>
  import { onMount } from "svelte";
  import Poster from "./Poster.svelte";
  import { main, nav, setRoom, toneOf } from "./app.svelte.js";

  let { heading, kind = null, genre = null } = $props();

  const SORTS = {
    added: ["Recently added", (a, b) => b.added_at - a.added_at],
    title: ["Title", (a, b) => a.title.localeCompare(b.title)],
    year: ["Newest", (a, b) => (b.year ?? 0) - (a.year ?? 0)],
    rating: ["Best rated", (a, b) => (b.rating ?? 0) - (a.rating ?? 0)],
  };
  const saved = nav.saved;
  let sort = $state(saved.sort ?? "added");
  let chosen = $state(saved.chosen ?? "");
  let only = $state(saved.only ?? "all"); // "all" | "unwatched" | "unknown"
  $effect(() => void Object.assign(saved, { sort, chosen, only }));

  let pool = $derived(
    main.titles.filter((card) => (!kind || card.kind === kind) && (!genre || card.genres.includes(genre))),
  );
  let genres = $derived([...new Set(pool.flatMap((card) => card.genres))].sort());
  let unknown = $derived(pool.filter((card) => card.state === "unmatched").length);
  let shown = $derived(
    pool
      .filter((card) => !chosen || card.genres.includes(chosen))
      .filter((card) => (only === "unwatched" ? card.unwatched > 0 : only === "unknown" ? card.state === "unmatched" : true))
      .toSorted(SORTS[sort][1]),
  );

  onMount(() => setRoom(toneOf({ title: heading })));
</script>

<div class="page">
  <div class="top">
    <h1>{heading}</h1>
    <span class="count figures">{shown.length === pool.length ? pool.length : `${shown.length} of ${pool.length}`}</span>
    <span class="space"></span>
    <button class="btn quiet" aria-pressed={only === "unwatched"} onclick={() => (only = only === "unwatched" ? "all" : "unwatched")}>Unwatched</button>
    {#if unknown}
      <button class="btn quiet" aria-pressed={only === "unknown"} onclick={() => (only = only === "unknown" ? "all" : "unknown")}>
        Not identified <span class="figures">{unknown}</span>
      </button>
    {/if}
    {#if !genre && genres.length}
      <select class="field" aria-label="Genre" bind:value={chosen}>
        <option value="">All genres</option>
        {#each genres as g (g)}<option>{g}</option>{/each}
      </select>
    {/if}
    <select class="field" aria-label="Sort by" bind:value={sort}>
      {#each Object.entries(SORTS) as [key, [label]] (key)}<option value={key}>{label}</option>{/each}
    </select>
  </div>

  {#if shown.length}
    <div class="wall">{#each shown as card (card.id)}<Poster {card} />{/each}</div>
  {:else if pool.length}
    <p class="note none">Nothing here fits these filters.</p>
    <button class="btn" onclick={() => ((chosen = ""), (only = "all"))}>Clear filters</button>
  {:else}
    <p class="note none">
      {kind === "show"
        ? "No series yet. Episodes are recognised by names such as “Tide House S01E02”."
        : "No films yet. Add a folder in Settings, or press F5 to check your folders again."}
    </p>
  {/if}
</div>

<style>
  .top { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .count { align-self: flex-end; padding-bottom: 7px; margin-left: 6px; color: var(--ink-2); }
  .space { flex: 1; }
  .wall { margin-top: 26px; }
  .none { margin: 40px 0 18px; }
</style>
