<!-- Searches the subtitle services for the video that is playing. Nothing is sent before the user asks. -->
<script>
  import { onDestroy, onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { Download } from "@lucide/svelte";
  import SubtitleServices from "./SubtitleServices.svelte";
  import { code } from "./app.svelte.js";
  import { languageName, loadSubs, subs } from "./subs.svelte.js";

  let { path, onadded, onfailed } = $props();

  let query = $state(null);
  let text = $state("");
  let answer = $state.raw(null);
  let searching = $state(false);
  let getting = $state(null); // id of the hit being downloaded
  let error = $state(null);
  let ready = $derived(subs.subdl || subs.opensubtitles);
  let several = $derived(new Set(answer?.hits.map((h) => h.service)).size > 1);

  const FITS = { "this-file": "Made for this file", "same-release": "Same release", "same-source": "Same source" };

  onMount(async () => {
    try {
      await loadSubs();
      query = await invoke("subs_query", { path });
      text = query.text;
    } catch (e) {
      error = String(e);
    }
  });

  async function search() {
    searching = true;
    [error, answer] = [null, null];
    try {
      answer = await invoke("subs_search", { path, text });
    } catch (e) {
      error = String(e);
    }
    searching = false;
  }
  let here = true;
  onDestroy(() => (here = false));
  async function get(hit) {
    getting = hit.id;
    error = null;
    try {
      if (await invoke("subs_attach", { path, id: hit.id })) onadded(hit);
    } catch (e) {
      error = String(e);
      if (!here) onfailed(error);
    }
    getting = null;
  }
  const about = (h) => [
    languageName(h.language),
    FITS[h.fit],
    h.machine && "Machine translation",
    h.hearing_impaired && "For the hard of hearing",
    several && h.service,
  ].filter(Boolean).join(" · ");
</script>

{#if query && !ready}
  <SubtitleServices short />
{:else if query}
  <form onsubmit={(e) => (e.preventDefault(), search())}>
    <input class="field" aria-label="Title to search for" bind:value={text} dir="auto" spellcheck="false" />
    <button class="btn" disabled={searching || !text.trim()}>{searching ? "Searching" : "Search"}</button>
  </form>
  <p class="note">
    {[query.season != null && code(query.season, query.episode), text === query.text && query.season == null && query.year, subs.languages.map(languageName).join(", ")].filter(Boolean).join(" · ")}
  </p>
{/if}
{#if error}<p class="problem" role="alert">{error}</p>{/if}
{#each answer?.problems ?? [] as problem, i (i)}<p class="problem" role="alert">{problem}</p>{/each}

{#if answer}
  <ul aria-label="Results" aria-busy={!!getting}>
    {#each answer.hits as hit (hit.id)}
      <li>
        <button disabled={!!getting} class={{ busy: getting === hit.id }} onclick={() => get(hit)}>
          <span><b dir="auto">{hit.name}</b><small>{getting === hit.id ? "Downloading" : about(hit)}</small></span>
          <Download size={17} />
        </button>
      </li>
    {:else}
      {#if !answer.problems.length}<li class="note">Nothing found. Try the original title, or a shorter one.</li>{/if}
    {/each}
  </ul>
{/if}

<style>
  form { display: flex; gap: 8px; }
  .field { flex: 1; min-width: 0; background: oklch(0 0 0 / 0.35); border-color: oklch(1 0 0 / 0.18); }
  .note, .problem { margin: 10px 4px 0; font-size: 0.87em; }
  ul { margin: 10px -8px 0; }
  li.note { margin-inline: 12px; }
  li button { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 14px; width: 100%; padding: 9px 12px; border-radius: 11px; }
  li button:hover:not(:disabled), .busy { background: oklch(1 0 0 / 0.1); }
  li button.busy { opacity: 1; }
  li button :global(svg) { color: var(--ink-2); }
  b { display: block; font-weight: 450; overflow-wrap: anywhere; }
  small { color: var(--ink-2); font-size: 0.87em; }
</style>
