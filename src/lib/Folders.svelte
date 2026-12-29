<!-- The folders the library is made of. -->
<script>
  import { SHARE } from "./system.js";
  import { onMount } from "svelte";
  import { videoDir } from "@tauri-apps/api/path";
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderPlus, RefreshCw } from "@lucide/svelte";
  import { main } from "./app.svelte.js";

  let folders = $state.raw(null);
  let typed = $state("");
  let error = $state(null);

  onMount(read);
  async function read() {
    folders = await main.call("library_sources").catch((e) => ((error = String(e)), []));
  }
  async function add(path) {
    error = null;
    try {
      await main.call("library_add", { path });
      typed = "";
      await read();
      await main.refresh();
    } catch (e) {
      error = String(e);
    }
  }
  const startIn = () => (folders?.length ? folders[0].path : videoDir().catch(() => undefined));
  async function pick() {
    const path = await open({ directory: true, multiple: false, defaultPath: await startIn() });
    if (path) add(path);
  }
  async function remove(folder) {
    await main.call("library_remove", { id: folder.id }).catch((e) => (error = String(e)));
    await read();
    await main.load();
  }
</script>

<ul>
  {#each folders ?? [] as folder (folder.id)}
    <li>
      <span class="path" dir="ltr">{folder.path}</span>
      {#if !folder.available}<span class="problem">Not connected</span>{/if}
      <button class="btn quiet" onclick={() => remove(folder)}>Remove</button>
    </li>
  {:else}
    {#if folders}<li class="note">No folders yet.</li>{/if}
  {/each}
</ul>
<div class="add">
  <button class="btn" onclick={pick}><FolderPlus size={18} />Add a folder</button>
  <form onsubmit={(e) => (e.preventDefault(), typed.trim() && add(typed))}>
    <input class="field" bind:value={typed} dir="ltr" spellcheck="false" aria-label="Network folder" placeholder={SHARE} />
    <button class="btn" disabled={!typed.trim()}>Add network folder</button>
  </form>
  <button class="btn quiet" disabled={!!main.progress || !folders?.length} onclick={() => main.refresh()}>
    <RefreshCw size={17} />{main.progress ? "Checking" : "Check for new videos"}
  </button>
</div>
{#if error}<p class="problem" role="alert">{error}</p>{/if}
{#each main.problems as problem, i (i)}<p class="problem">{problem}</p>{/each}

<style>
  li { display: flex; align-items: center; gap: 14px; padding: 8px 0; border-bottom: 1px solid var(--band-2); min-height: 57px; }
  .path { flex: 1; overflow-wrap: anywhere; }
  .add { display: flex; flex-wrap: wrap; gap: 10px; margin: 18px 0 8px; }
  form { display: flex; gap: 6px; }
  .field { width: 210px; }
</style>
