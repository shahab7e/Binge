<!-- How the picture fills the screen, and how fast it runs. For the video that is playing only. -->
<script>
  import { SPEEDS, fitOf, FITS, percentOf, zoomOf } from "./playback.js";

  let { props, set } = $props();

  let speed = $derived(props["speed"] ?? 1);
  let fit = $derived(fitOf(props));
  let percent = $derived(percentOf(props["video-zoom"] ?? 0));
  const DEINTERLACE = [["no", "Off"], ["auto", "Automatic"], ["yes", "Always"]];
</script>

<section>
  <h3 id="size">Size</h3>
  <div class="segments" role="group" aria-labelledby="size">
    {#each FITS as f (f.name)}<button aria-pressed={fit === f} title={f.what} onclick={() => f.values.forEach(([k, v]) => set(k, v))}>{f.name}</button>{/each}
  </div>
  <p class="note">{fit.what}</p>
  <label>
    <span>Zoom in</span>
    <input type="range" min="100" max="160" step="1" value={percent} style:--fill="{((percent - 100) / 60) * 100}%" oninput={(e) => set("video-zoom", zoomOf(Number(e.currentTarget.value)))} />
    <output class="figures">{percent}%</output>
  </label>
</section>
<section>
  <h3 id="speed">Speed <span class="figures">{speed.toFixed(2)}×</span></h3>
  <div class="segments even" role="group" aria-labelledby="speed">
    {#each SPEEDS as s (s)}<button aria-pressed={Math.abs(speed - s) < 0.005} onclick={() => set("speed", s)}>{s}×</button>{/each}
  </div>
</section>
<section>
  <h3 id="lines">Deinterlace</h3>
  <div class="segments" role="group" aria-labelledby="lines">
    {#each DEINTERLACE as [value, name] (value)}<button aria-pressed={(props["deinterlace"] ?? "no") === value} onclick={() => set("deinterlace", value)}>{name}</button>{/each}
  </div>
  <p class="note">For old TV recordings and DVDs that show comb-like lines in motion.</p>
</section>

<style>
  section { padding: 4px 8px 14px; }
  h3 { margin-bottom: 8px; font-size: 1em; font-weight: 500; letter-spacing: 0; }
  h3 span { margin-inline-start: 6px; color: var(--ink-2); font-weight: 400; }
  .segments { margin-inline: -8px; }
  .even { display: grid; grid-auto-flow: column; justify-content: space-between; gap: 0; }
  .even button { padding-inline: 9px; }
  .note { margin-top: 6px; font-size: 0.87em; }
  label { display: grid; grid-template-columns: auto 1fr 48px; align-items: center; gap: 14px; margin-top: 8px; }
  label span { color: var(--ink-2); }
  output { text-align: end; }
</style>
