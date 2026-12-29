<!-- A poster, still or portrait. Without a picture, the title is set on a tone of its own. -->
<script>
  import { fromImage, fromText } from "./tone.js";

  let { src = null, title, ratio = "2 / 3", sub = null, eager = false, round = false, ontone = null } = $props();

  let failed = $state(null);
  let shown = $state(null);
  let picture = $derived(src && failed !== src);
  let tone = $derived(fromText(title));

  $effect(() => {
    if (!picture) ontone?.(tone);
  });
  function onload(event) {
    shown = src;
    ontone?.(fromImage(event.currentTarget) ?? tone);
  }
  const initials = (name) => name.split(/\s+/).slice(0, 2).map((w) => w[0]).join("");
</script>

<span class={["picture", { round }]} style:aspect-ratio={ratio}>
  {#if picture}
    <img {src} alt="" crossorigin="anonymous" loading={eager ? "eager" : "lazy"} decoding="async"
      class={{ ready: shown === src }} {onload} onerror={() => (failed = src)} />
  {:else if round}
    <span class="initials" aria-hidden="true">{initials(title)}</span>
  {:else}
    <span class="words" style:--h={tone.h} style:--c="0.09">
      <span class="name" dir="auto">{title}</span>
      {#if sub}<span class="figures">{sub}</span>{/if}
    </span>
  {/if}
</span>

<style>
  .picture { display: block; position: relative; width: 100%; overflow: hidden; border-radius: 10px; background: var(--band); container-type: inline-size; }
  .round { border-radius: 50%; }
  img { width: 100%; height: 100%; object-fit: cover; opacity: 0; transition: opacity 280ms var(--ease); }
  img.ready { opacity: 1; }
  .words {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: 4px;
    height: 100%;
    padding: 9cqw;
    background: linear-gradient(165deg, oklch(0.47 var(--c) var(--h)), oklch(0.27 calc(var(--c) * 0.8) calc(var(--h) + 24)));
    color: oklch(0.98 0.01 var(--h));
  }
  .name {
    display: -webkit-box;
    -webkit-line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
    font-size: clamp(13px, 12cqw, 30px);
    font-weight: 620;
    line-height: 1.14;
    overflow-wrap: anywhere;
  }
  .words .figures { font-size: clamp(11px, 7.5cqw, 16px); color: oklch(0.9 0.03 var(--h)); }
  .initials { display: grid; place-items: center; height: 100%; font-size: 30cqw; font-weight: 520; color: var(--ink-2); background: var(--band-2); }
</style>
