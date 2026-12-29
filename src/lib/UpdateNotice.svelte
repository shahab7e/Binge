<script>
  import { invoke } from "@tauri-apps/api/core";
  import { installUpdate, update } from "./update.svelte.js";
</script>

{#if update.found && !update.later}
  <aside role="status">
    {#if update.found.installable}
      <p><b>Binge {update.found.version} is ready</b><small>It restarts to finish. Your library stays as it is.</small></p>
    {:else}
      <p><b>Binge {update.found.version} is out</b><small>This copy was not installed, so get the new one from GitHub.</small></p>
    {/if}
    {#if update.error}<p class="problem" role="alert">{update.error}</p>{/if}
    <div>
      <button class="btn quiet" onclick={() => (update.later = true)}>Later</button>
      {#if update.found.installable}
        <button class="btn yes" onclick={installUpdate}>Restart and update</button>
      {:else}
        <button class="btn yes" onclick={() => invoke("open_link", { name: "releases" }).catch((e) => (update.error = String(e)))}>Open the page</button>
      {/if}
    </div>
  </aside>
{/if}

<style>
  aside { position: absolute; z-index: 25; right: 20px; bottom: 20px; display: grid; gap: 12px; max-width: 340px; padding: 16px 16px 12px 18px; border-radius: 14px; background: var(--band); box-shadow: 0 12px 40px oklch(0 0 0 / 0.45); }
  small { display: block; margin-top: 4px; color: var(--ink-2); }
  div { display: flex; justify-content: flex-end; gap: 8px; }
  .yes { background: var(--paper); color: var(--on-paper); font-weight: 560; }
  .yes:hover { background: oklch(1 0 0); }
</style>
