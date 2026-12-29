<!-- The buttons of the window itself, which has no title bar of its own. -->
<script>
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { Minus, Square, X } from "@lucide/svelte";

  const appWindow = getCurrentWindow();
</script>

<button aria-label="Minimise" onclick={() => appWindow.minimize()}><Minus size={16} /></button>
<button aria-label="Maximise" onclick={() => appWindow.toggleMaximize()}><Square size={13} /></button>
<button class="shut" aria-label="Close" onclick={() => appWindow.close()}><X size={17} /></button>

<style>
  button { display: grid; place-items: center; width: 46px; height: 36px; color: var(--ink); }
  button:hover { background: color-mix(in oklab, var(--ink) 16%, transparent); }
  .shut:hover { background: oklch(0.55 0.19 27); }
  button:focus-visible { outline-offset: -3px; }
</style>
