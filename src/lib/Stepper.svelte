<!-- A value that is nudged up and down in small steps. Pressing the value resets it. -->
<script>
  import { Minus, Plus } from "@lucide/svelte";

  let { label, value, shown, less, more, onstep, onreset } = $props();
</script>

<div class="line" role="group" aria-label={label}>
  <span>{label}</span>
  <div>
    <button class="btn quiet icon" aria-label={less} title={less} onclick={() => onstep(-1)}><Minus size={18} /></button>
    <button class="value figures" title={value ? "Back to normal" : undefined} disabled={!value} onclick={onreset}>{shown}</button>
    <button class="btn quiet icon" aria-label={more} title={more} onclick={() => onstep(1)}><Plus size={18} /></button>
  </div>
</div>

<style>
  .line { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 44px; }
  span { color: var(--ink-2); }
  div div { display: flex; align-items: center; }
  .btn { min-height: 36px; }
  .btn.icon { width: 36px; }
  .value { min-width: 96px; padding: 5px 8px; border-radius: 9px; text-align: center; }
  .value:disabled { opacity: 1; }
  .value:hover:not(:disabled) { background: oklch(1 0 0 / 0.12); }
</style>
