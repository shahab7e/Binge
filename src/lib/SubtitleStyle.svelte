<!--
  Every choice about how subtitles look. In the player the subtitle on screen
  changes as you drag; in Settings a sample does.
-->
<script>
  import { onMount } from "svelte";
  import Choice from "./Choice.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { style, loadStyle, saveStyle } from "./style.svelte.js";

  let { sample = false } = $props();

  let fonts = $state.raw({ bundled: [], installed: [] });
  let error = $state(null);

  onMount(async () => {
    try {
      await loadStyle();
      fonts = await invoke("subtitle_fonts");
    } catch (e) {
      error = String(e);
    }
  });

  const WEIGHTS = { 300: "Light", 400: "Regular", 500: "Medium", 600: "Semibold", 700: "Bold", 900: "Black" };
  const COLORS = [["White", "#FFFFFF"], ["Cream", "#FFF3D1"], ["Yellow", "#FFE14D"], ["Sky", "#A9DCFF"], ["Mint", "#B8F2CF"]];
  const PRESETS = [
    ["Clean", { weight: 500, color: "#FFFFFF", outline: 2, outline_color: "#000000", shadow: 1, background: 0 }],
    ["Boxed", { weight: 500, color: "#FFFFFF", outline: 0, shadow: 0, background: 65, background_color: "#000000" }],
    ["Yellow", { weight: 600, color: "#FFE14D", outline: 2.4, outline_color: "#000000", shadow: 0.6, background: 0 }],
    ["Strong", { weight: 700, size: 54, color: "#FFFFFF", outline: 3.2, outline_color: "#000000", shadow: 1.5, background: 0 }],
  ];

  let weights = $derived(fonts.bundled.find((f) => f.name === style.font)?.weights ?? [400, 700]);
  const nearest = (weight, list) => list.reduce((a, b) => (Math.abs(b - weight) < Math.abs(a - weight) ? b : a));

  function change(values) {
    Object.assign(style, values);
    error = null;
    saveStyle((e) => (error = e));
  }
  const slide = (key) => (event) => change({ [key]: Number(event.currentTarget.value) });
  const face = $derived(`"${style.font}", sans-serif`);
</script>

{#snippet slider(label, key, min, max, step, shown)}
  <label class="line">
    <span>{label}</span>
    <input type="range" {min} {max} {step} value={style[key]} oninput={slide(key)} style:--fill="{((style[key] - min) / (max - min)) * 100}%" />
    <output class="figures">{shown}</output>
  </label>
{/snippet}
{#snippet color(label, key)}
  <div class="line">
    <span>{label}</span>
    <div class="swatches">
      {#if key === "color"}
        {#each COLORS as [name, value] (value)}
          <button class="swatch" style:background={value} aria-label={name} title={name} aria-pressed={style[key] === value} onclick={() => change({ [key]: value })}></button>
        {/each}
      {/if}
      <label class="swatch any" style:background={style[key]} title="Choose any colour">
        <input type="color" aria-label="{label}, any colour" value={style[key].toLowerCase()} oninput={(e) => change({ [key]: e.currentTarget.value.toUpperCase() })} />
      </label>
    </div>
  </div>
{/snippet}

{#if sample}
  <div class="sample" aria-hidden="true">
    <p dir="rtl" style:bottom="{7 + style.raise * 0.7}%">
      <span style:font-family={face} style:font-weight={style.weight} style:font-size="{style.size * 0.62}px" style:color={style.color}
        style:-webkit-text-stroke="{style.outline * 1.25}px {style.outline_color}"
        style:background={style.background ? `color-mix(in srgb, ${style.background_color} ${style.background}%, transparent)` : "none"}
        style:text-shadow={style.background ? "none" : `${style.shadow}px ${style.shadow}px 1px rgb(0 0 0 / 0.7)`}>
        چراغ‌ها که خاموش شد، فیلم شروع شد.</span>
    </p>
  </div>
{/if}

<div class="presets" role="group" aria-label="Ready-made styles">
  {#each PRESETS as [name, values] (name)}<button class="btn" onclick={() => change(values)}>{name}</button>{/each}
</div>

<div class="lines">
  <div class="line">
    <span>Font</span>
    <Choice label="Font" value={style.font} onchange={(font) => {
      const has = fonts.bundled.find((f) => f.name === font)?.weights ?? [400, 700];
      change({ font, weight: nearest(style.weight, has) });
    }} options={[...fonts.bundled.map((f) => ({ value: f.name, label: f.name, group: "Included with Binge" })), ...fonts.installed.map((name) => ({ value: name, label: name, group: "On this PC" }))]} shown={style.font} />
  </div>
  <div class="line">
    <span>Weight</span>
    <div class="weights" role="group" aria-label="Weight">
      {#each weights as w (w)}<button aria-pressed={nearest(style.weight, weights) === w} onclick={() => change({ weight: w })}>{WEIGHTS[w]}</button>{/each}
    </div>
  </div>
  {@render slider("Size", "size", 20, 90, 1, style.size)}
  {@render color("Colour", "color")}
  {@render slider("Outline", "outline", 0, 6, 0.2, style.outline.toFixed(1))}
  {@render color("Outline colour", "outline_color")}
  {#if !style.background}{@render slider("Shadow", "shadow", 0, 6, 0.2, style.shadow.toFixed(1))}{/if}
  {@render slider("Background", "background", 0, 100, 5, style.background ? `${style.background}%` : "Off")}
  {#if style.background}{@render color("Background colour", "background_color")}{/if}
  {@render slider("Height", "raise", 0, 60, 1, style.raise ? `${style.raise}%` : "Bottom")}
  <label class="line check">
    <input type="checkbox" checked={style.force} onchange={(e) => change({ force: e.currentTarget.checked })} />
    <span>Use my style for ASS subtitles too<small>They normally bring their own look. Picture subtitles such as PGS cannot be restyled.</small></span>
  </label>
</div>
{#if error}<p class="problem" role="alert">{error}</p>{/if}

<style>
  .sample {
    position: relative;
    height: 210px;
    margin-bottom: 16px;
    border-radius: var(--radius);
    overflow: hidden;
    /* Dark, bright and coloured areas, because that is what subtitles have to survive. */
    background: linear-gradient(100deg, oklch(0.24 0.05 250), oklch(0.5 0.09 215) 38%, oklch(0.82 0.09 80) 68%, oklch(0.95 0.03 90));
  }
  .sample p { position: absolute; inset-inline: 12px; text-align: center; line-height: 1.5; }
  .sample span { padding: 0.12em 0.4em; paint-order: stroke fill; border-radius: 2px; }
  .presets { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 14px; }
  .lines { display: grid; gap: 4px; }
  .line { display: grid; grid-template-columns: 132px minmax(0, 1fr); align-items: center; gap: 14px; min-height: 44px; }
  .line:has(output) { grid-template-columns: 132px minmax(0, 1fr) 58px; }
  .line > span { color: var(--ink-2); }
  output { text-align: right; }
  .weights { display: flex; flex-wrap: wrap; gap: 4px; }
  .weights button { padding: 6px 11px; border-radius: 9px; }
  .weights button:hover { background: var(--band-3); }
  .weights [aria-pressed="true"] { background: var(--paper); color: var(--on-paper); }
  .swatches { display: flex; gap: 10px; }
  .swatch { position: relative; width: 28px; height: 28px; border-radius: 50%; box-shadow: inset 0 0 0 1px oklch(1 0 0 / 0.35); cursor: pointer; }
  .swatch[aria-pressed="true"] { outline: 2px solid var(--ink); outline-offset: 3px; }
  .any { border-radius: 8px; width: 44px; }
  .any input { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; cursor: pointer; }
  .any:focus-within { outline: 2px solid var(--gilt); outline-offset: 3px; }
  .check { grid-template-columns: 20px 1fr; align-items: start; margin-top: 10px; cursor: pointer; }
  .check input { width: 18px; height: 18px; margin: 3px 0 0; accent-color: var(--paper); }
  .check > span { color: var(--ink); }
  small { display: block; color: var(--ink-2); }
</style>
