<script>
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import Picture from "./Picture.svelte";
  import { art, main } from "./app.svelte.js";

  let { card, onclose } = $props();

  let dialog;
  // Starting values only: the user edits them from here.
  // svelte-ignore state_referenced_locally
  let query = $state(card.title);
  // svelte-ignore state_referenced_locally
  let year = $state(card.year ?? "");
  let results = $state.raw(null);
  let busy = $state(false);
  let error = $state(null);

  onMount(() => {
    dialog.showModal();
    search();
  });

  async function run(task) {
    busy = true;
    error = null;
    try {
      await task();
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }
  const search = () =>
    run(async () => {
      results = await invoke("match_search", { kind: card.kind, query, year: Number(year) || null });
    });
  const choose = (hit) =>
    run(async () => {
      await invoke("match_fix", { titleId: card.id, tmdbId: hit.tmdb_id });
      await main.load();
      dialog.close();
    });
</script>

<dialog bind:this={dialog} {onclose} aria-labelledby="fix-heading">
  <h2 id="fix-heading">Which {card.kind === "show" ? "series" : "film"} is this?</h2>
  <form onsubmit={(e) => (e.preventDefault(), search())}>
    <input class="field" aria-label="Title" bind:value={query} dir="auto" required />
    <input class="field year figures" aria-label="Year" placeholder="Year" inputmode="numeric" maxlength="4" bind:value={year} />
    <button class="btn" disabled={busy}>Search</button>
  </form>
  {#if error}<p class="problem" role="alert">{error}</p>{/if}
  <ul class="scroll" aria-busy={busy}>
    {#each results ?? [] as hit (hit.tmdb_id)}
      <li>
        <button disabled={busy} onclick={() => choose(hit)}>
          <span class="thumb"><Picture src={art(hit.poster, "w185")} title={hit.title} /></span>
          <span><b dir="auto">{hit.title}</b><small class="figures">{hit.year ?? "Year unknown"}</small>
            {#if hit.original_title && hit.original_title !== hit.title}<small dir="auto">{hit.original_title}</small>{/if}</span>
        </button>
      </li>
    {:else}
      {#if results && !busy}<li class="note">Nothing found. Try the original title, or leave the year empty.</li>{/if}
    {/each}
  </ul>
  <button class="btn quiet" onclick={() => dialog.close()}>Cancel</button>
</dialog>

<style>
  dialog { width: min(620px, 92vw); max-height: 82vh; padding: 26px; border: 1px solid var(--band-3); border-radius: 20px; background: var(--band); color: var(--ink); }
  dialog[open] { display: flex; flex-direction: column; gap: 16px; }
  dialog::backdrop { background: oklch(0.08 0.01 0 / 0.66); }
  form { display: flex; gap: 8px; }
  form .field { flex: 1; background: var(--ground); min-width: 0; }
  form .year { flex: 0 0 86px; }
  ul { min-height: 180px; }
  li button { display: grid; grid-template-columns: 54px 1fr; gap: 16px; align-items: center; width: 100%; padding: 8px; border-radius: 12px; }
  li button:hover:not(:disabled) { background: var(--band-2); }
  b, small { display: block; }
  b { font-weight: 540; }
  small { color: var(--ink-2); font-size: 0.87em; }
  dialog > .quiet { align-self: flex-end; }
</style>
