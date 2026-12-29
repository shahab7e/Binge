<!-- Keys and languages for finding subtitles online. Used by Settings and, before the first search, by the player. -->
<script>
  import { VAULT } from "./system.js";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { X } from "@lucide/svelte";
  import KeyHelp from "./KeyHelp.svelte";
  import { languageName, loadSubs, subs } from "./subs.svelte.js";

  let { short = false } = $props();

  let typed = $state({ subdl: "", opensubtitles: "" });
  let busy = $state(null);
  let error = $state(null); // [service, text]

  const SERVICES = [
    ["subdl", "SubDL", "Has many Persian subtitles. A free account at subdl.com gives you an API key."],
    ["opensubtitles", "OpenSubtitles", "Optional. The key comes from opensubtitles.com, under API consumers. Its account decides how much you may download."],
  ];

  onMount(() => loadSubs().catch((e) => (error = [null, String(e)])));

  async function save(service, key) {
    busy = service;
    error = null;
    try {
      await invoke("subs_set_key", { service, key });
      typed[service] = "";
      await loadSubs();
    } catch (e) {
      error = [service, String(e)];
    }
    busy = null;
  }
  async function choose(languages) {
    try {
      subs.languages = await invoke("subs_set_languages", { languages });
    } catch (e) {
      error = [null, String(e)];
    }
  }
</script>

{#if subs.ready}
  <p class="note">
    Binge sends the title, year and episode number, plus a fingerprint of the file to OpenSubtitles. File names and folders are never sent,
    and downloads are kept in Binge's own folder.
  </p>
  {#each short ? SERVICES.slice(0, 1) : SERVICES as [id, name, about] (id)}
    <div class="service">
      <h3>{name} <KeyHelp service={id} /></h3>
      {#if subs[id]}
        <p>The key is saved in {VAULT}. <button class="btn quiet" disabled={busy} onclick={() => save(id, "")}>Remove the key</button></p>
      {:else}
        <p class="note">{about}</p>
        <form onsubmit={(e) => (e.preventDefault(), save(id, typed[id]))}>
          <input class="field" type="password" bind:value={typed[id]} aria-label="{name} key" placeholder="{name} key" autocomplete="off" />
          <button class="btn" disabled={busy || !typed[id].trim()}>{busy === id ? "Checking" : "Save key"}</button>
        </form>
      {/if}
      {#if error?.[0] === id}<p class="problem" role="alert">{error[1]}</p>{/if}
    </div>
  {/each}
  {#if !short}
    <div class="service">
      <h3 id="languages">Languages</h3>
      <p class="note">Results in the first language come first.</p>
      <div class="chips" role="group" aria-labelledby="languages">
        {#each subs.languages as code (code)}
          <button class="btn" disabled={subs.languages.length < 2} title="Remove {languageName(code)}" aria-label="Remove {languageName(code)}" onclick={() => choose(subs.languages.filter((c) => c !== code))}>
            {languageName(code)}<X size={15} />
          </button>
        {/each}
        <select class="field" aria-label="Add a language" value="" onchange={(e) => { choose([...subs.languages, e.currentTarget.value]); e.currentTarget.value = ""; }}>
          <option value="" disabled>Add a language</option>
          {#each subs.known.filter(([code]) => !subs.languages.includes(code)) as [code, name] (code)}<option value={code}>{name}</option>{/each}
        </select>
      </div>
    </div>
  {/if}
{/if}
{#if error && error[0] === null}<p class="problem" role="alert">{error[1]}</p>{/if}

<style>
  .service { margin-top: 20px; }
  h3 { margin-bottom: 5px; font-size: 1em; font-weight: 540; letter-spacing: 0; }
  .service .note { margin-bottom: 12px; }
  form { display: flex; gap: 8px; }
  form .field { flex: 1; min-width: 0; max-width: 380px; }
  .service p .btn { min-height: 34px; padding: 0 12px; }
  .chips { display: flex; flex-wrap: wrap; gap: 8px; }
  .chips .btn { gap: 6px; }
  .chips .btn:disabled { opacity: 1; }
  .chips .btn:disabled :global(svg) { display: none; }
  .problem { margin-top: 10px; }
</style>
