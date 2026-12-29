<script>
  import { VAULT, windows } from "./system.js";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Folders from "./Folders.svelte";
  import KeyHelp from "./KeyHelp.svelte";
  import SubtitleServices from "./SubtitleServices.svelte";
  import SubtitleStyle from "./SubtitleStyle.svelte";
  import { main, prefs, setHideSpoilers, setRoom, toneOf } from "./app.svelte.js";

  let hasKey = $state(null);
  let key = $state("");
  let busy = $state(false);
  let error = $state(null);

  onMount(async () => {
    setRoom(toneOf({ title: "Settings" }));
    hasKey = await invoke("tmdb_has_key");
  });

  let refused = $state(null);
  let chosen = $state(false);
  const chooseDefault = () => invoke("default_player").then(() => ((refused = null), (chosen = true)), (e) => (refused = String(e)));

  async function save(value) {
    busy = true;
    error = null;
    try {
      await invoke("tmdb_set_key", { key: value });
      hasKey = Boolean(value);
      key = "";
      if (value) main.refresh();
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }

  const KEYS = [
    ["Space", "Play or pause"],
    ["← →", "Back or forward 10 seconds"],
    ["↑ ↓", "Volume"],
    ["F", "Full screen"],
    ["A, S, V, I", "Audio, subtitles, video, playback info"],
    ["Z", "Fit, fill or stretch the picture"],
    ["[ ]", "Slower or faster"],
    ["G, H", "Subtitles earlier or later"],
    ["N, P", "Next or previous episode"],
    ["Ctrl F", "Search"],
    ["Alt ←", "Back"],
    ["F5", "Check folders for new videos"],
  ];
</script>

<div class="page">
  <h1>Settings</h1>

  <section>
    <h2>Folders</h2>
    <div>
      <p class="note">Films and series are recognised by their names. Your files are only read, never moved, renamed or changed.</p>
      <Folders />
    </div>
  </section>

  <section>
    <h2>Opening videos</h2>
    <div>
      {#if windows}
        <p class="note">If you like, Binge can open when you double-click a video. Windows has its own page for this choice: press <b>Set default</b> there, or pick single file types. Until then nothing changes.</p>
        <button class="btn" onclick={chooseDefault}>Choose in Windows Settings</button>
      {:else}
        <p class="note">If you like, Binge can open when you double-click a video. Until then nothing changes.</p>
        <button class="btn" disabled={chosen} onclick={chooseDefault}>{chosen ? "Binge opens your videos now" : "Open videos with Binge"}</button>
      {/if}
      {#if refused}<p class="problem" role="alert">{refused}</p>{/if}
    </div>
  </section>

  <section>
    <h2>Series</h2>
    <label class="check">
      <input type="checkbox" checked={prefs.hideSpoilers} onchange={(e) => setHideSpoilers(e.currentTarget.checked)} />
      <span>Hide spoilers<small>Blurs the picture, name and summary of episodes you have not seen. The eye on an episode shows just that one.</small></span>
    </label>
  </section>

  <section>
    <h2>Subtitles</h2>
    <div><SubtitleStyle sample /></div>
  </section>

  <section>
    <h2>Find subtitles</h2>
    <div><SubtitleServices /></div>
  </section>

  <section>
    <h2>Posters and details <KeyHelp service="tmdb" /></h2>
    <div>
      {#if hasKey}
        <p>A TMDB key is saved in {VAULT}.</p>
        <button class="btn quiet pull" disabled={busy} onclick={() => save("")}>Remove the key</button>
      {:else if hasKey === false}
        <p class="note">
          Posters, cast and summaries come from TMDB, with a free key of your own. The question mark shows how to get one in two
          minutes. Only titles and years are sent, never file paths.
        </p>
        <form onsubmit={(e) => (e.preventDefault(), save(key))}>
          <input class="field" type="password" bind:value={key} aria-label="TMDB key" placeholder="TMDB key or token" autocomplete="off" />
          <button class="btn" disabled={busy || !key.trim()}>{busy ? "Checking" : "Save key"}</button>
        </form>
      {/if}
      {#if error}<p class="problem" role="alert">{error}</p>{/if}
      <p class="note small">This product uses the TMDB API but is not endorsed or certified by TMDB.</p>
    </div>
  </section>

  <section>
    <h2>Keyboard</h2>
    <dl>{#each KEYS as [keys, what] (keys)}<dt>{keys}</dt><dd>{what}</dd>{/each}</dl>
  </section>
</div>

<style>
  .page { max-width: 1120px; }
  section { display: grid; grid-template-columns: 220px minmax(0, 1fr); gap: 36px; padding: 32px 0; border-top: 1px solid var(--band-2); }
  h1 + section { margin-top: 24px; }
  .note { margin-bottom: 16px; }
  .small { margin: 16px 0 0; font-size: 0.87em; }
  .pull { margin-left: -17px; }
  form { display: flex; gap: 8px; }
  .check { display: grid; grid-template-columns: 20px 1fr; gap: 14px; cursor: pointer; }
  .check input { width: 18px; height: 18px; margin: 3px 0 0; accent-color: var(--paper); }
  small { display: block; color: var(--ink-2); max-width: 62ch; }
  form .field { width: min(380px, 100%); }
  dl { display: grid; grid-template-columns: 110px 1fr; gap: 9px 20px; }
  dt { font-weight: 500; }
  dd { color: var(--ink-2); }
  @media (max-width: 1100px) { section { grid-template-columns: 1fr; gap: 14px; } }
</style>
