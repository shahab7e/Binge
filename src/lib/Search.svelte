<script>
  import { onMount, untrack } from "svelte";
  import { Search } from "@lucide/svelte";
  import Picture from "./Picture.svelte";
  import Poster from "./Poster.svelte";
  import { folded } from "./text.js";
  import { art, go, main, nav, setRoom, toneOf } from "./app.svelte.js";

  const saved = nav.saved;
  let query = $state(saved.query ?? "");
  $effect(() => void (saved.query = query));
  let people = $state.raw([]);
  let error = $state(null);
  let input = $state();

  let person = $derived(nav.params.person ?? null);
  // "Search" pressed again on this page.
  $effect(() => {
    if (nav.ask) untrack(() => input)?.select();
  });

  onMount(() => {
    setRoom(toneOf({ title: "Search" }));
    if (!person) input?.focus();
  });

  let titles = $derived.by(() => {
    const words = folded(query).split(/\s+/).filter(Boolean);
    if (!words.length) return [];
    return main.titles.filter((card) => {
      const text = folded(`${card.title} ${card.year ?? ""} ${card.genres.join(" ")} ${card.collection ?? ""}`);
      return words.every((word) => text.includes(word));
    });
  });

  let timer;
  let asked = 0;
  $effect(() => {
    const wanted = person ?? query.trim();
    const ticket = ++asked;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      try {
        const found = await main.call("library_people", { query: wanted });
        if (ticket === asked) people = found; // ignore answers that arrive late
      } catch (e) {
        error = String(e);
      }
    }, person ? 0 : 120);
  });

  let exact = $derived(person && people.find((p) => p.name === person));
  let theirs = $derived((exact?.titles ?? []).map((id) => main.byId.get(id)).filter(Boolean));
</script>

{#snippet wall(cards)}
  <div class="wall">{#each cards as card (card.id)}<Poster {card} />{/each}</div>
{/snippet}

<div class="page">
  {#if person}
    <div class="person">
      <div class="portrait"><Picture src={art(exact?.photo, "w342")} title={person} ratio="1" round eager ontone={setRoom} /></div>
      <div>
        <h1 dir="auto">{person}</h1>
        <p class="figures">{theirs.length === 1 ? "1 title in your library" : `${theirs.length} titles in your library`}</p>
      </div>
    </div>
    {@render wall(theirs)}
  {:else}
    <label class="ask">
      <Search size={24} aria-hidden="true" />
      <input bind:this={input} bind:value={query} type="text" dir="auto" spellcheck="false" autocomplete="off"
        placeholder="A title, a person, a genre" aria-label="Search" />
    </label>
    {#if error}<p class="problem" role="alert">{error}</p>{/if}

    {#if titles.length}
      <section>
        <h2>Titles</h2>
        {@render wall(titles.slice(0, 120))}
      </section>
    {/if}
    {#if people.length}
      <section>
        <h2>{query.trim() ? "People" : "People you have most of"}</h2>
        <ul class="people">
          {#each people.slice(0, query.trim() ? 60 : 24) as p (p.name)}
            <li>
              <button onclick={() => go("search", { person: p.name })}>
                <Picture src={art(p.photo, "w185")} title={p.name} ratio="1" round />
                <span class="who" dir="auto">{p.name}</span>
                <span class="many figures">{p.titles.length === 1 ? "1 title" : `${p.titles.length} titles`}</span>
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if query.trim() && !titles.length && !people.length}
      <p class="note none">Nothing in your library matches “{query.trim()}”.</p>
    {/if}
  {/if}
</div>

<style>
  .ask { display: flex; align-items: center; gap: 16px; max-width: 820px; padding: 0 20px; border-radius: 16px; background: var(--band); border: 1px solid var(--band-2); color: var(--ink-2); }
  .ask:focus-within { border-color: var(--gilt); }
  .ask input { flex: 1; min-width: 0; padding: 17px 0; border: 0; background: none; font-size: 21px; color: var(--ink); outline: none; }
  .ask input::placeholder { color: var(--ink-2); }
  section { margin-top: 40px; }
  .wall { margin-top: 16px; }
  .people { display: grid; grid-template-columns: repeat(auto-fill, minmax(8.1em, 1fr)); gap: 28px 26px; margin-top: 18px; }
  .people button { display: block; width: 100%; text-align: center; }
  .people button :global(.picture) { transition: transform 240ms var(--ease); }
  .people button:hover :global(.picture) { transform: scale(1.05); }
  .who { display: block; overflow-wrap: anywhere; margin-top: 11px; font-weight: 480; line-height: 1.35; }
  .many { font-size: 0.87em; color: var(--ink-2); }
  .person { display: flex; align-items: center; gap: 32px; margin-bottom: 40px; }
  .portrait { flex: none; width: 168px; }
  .person h1 { font-size: 52px; }
  .person p { margin-top: 10px; color: var(--ink-2); }
  .none { margin-top: 40px; }
</style>
