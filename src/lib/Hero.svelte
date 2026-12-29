<!--
  The large picture behind the top of a page. It runs the full width of the
  window, under the sidebar, and melts into the page below. Changing `src`
  fades from one film to the next.
-->
<script>
  import { darkLogo, fromImage, fromText, needsRoom } from "./tone.js";
  import { art, setRoom } from "./app.svelte.js";

  let { card, tall = false, children } = $props();

  // A frame of the video or a picture beside it serves when there is no backdrop.
  let src = $derived(art(card.backdrop ?? (card.poster?.startsWith("@beside") ? card.poster : null), "w1280"));
  let logo = $derived(art(card.logo, "w500"));
  let layers = $state.raw([]); // the picture on show, with the previous one beneath it
  let badLogo = $state(null);
  let whiteLogo = $state(null);

  $effect(() => {
    if (!src) {
      layers = [];
      setRoom(fromText(card.title));
      return;
    }
    const wanted = src;
    const image = new Image();
    image.crossOrigin = "anonymous";
    image.onload = () => {
      if (wanted !== src) return; // the user has moved on
      setRoom(fromImage(image) ?? fromText(card.title));
      const layer = { src: wanted, aside: needsRoom(image) };
      layers = [...layers.filter((l) => l.src !== wanted).slice(-1), layer];
    };
    image.onerror = () => wanted === src && ((layers = []), setRoom(fromText(card.title)));
    image.src = wanted;
  });
</script>

<section class={["hero", { tall, bare: !src }]} aria-label={card.title}>
  <div class="art" aria-hidden="true">
    {#each layers as layer (layer.src)}
      <div class={["layer", { aside: layer.aside }]}>
        <!-- The same picture, soft, carries on under the sidebar when the sharp one moves aside. -->
        {#if layer.aside}<img class="soft" src={layer.src} alt="" crossorigin="anonymous" />{/if}
        <img class="sharp" src={layer.src} alt="" crossorigin="anonymous" />
      </div>
    {/each}
  </div>
  <div class="text">
    {#if logo && badLogo !== logo}
      <h1 class="logo"><img class={{ white: whiteLogo === logo }} src={logo} alt={card.title} crossorigin="anonymous"
        onload={(e) => (whiteLogo = darkLogo(e.currentTarget) ? logo : null)} onerror={() => (badLogo = logo)} /></h1>
    {:else}
      <h1 dir="auto">{card.title}</h1>
    {/if}
    {@render children()}
  </div>
</section>

<style>
  .hero { position: relative; display: flex; align-items: flex-end; min-height: min(74vh, 980px); padding: 120px var(--edge) 34px; }
  .hero.tall { min-height: min(80vh, 1060px); }
  .art {
    position: absolute;
    inset: 0 0 -90px calc(var(--rail) * -1);
    background: radial-gradient(90% 120% at 78% 10%, var(--band-3), transparent 72%);
    mask-image: linear-gradient(#000 52%, transparent);
    pointer-events: none;
  }
  .layer { position: absolute; inset: 0; overflow: hidden; animation: arrive 700ms var(--ease); }
  .layer img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: 50% 22%; }
  .aside .sharp { left: 27%; width: 73%; object-position: 30% 22%; mask-image: linear-gradient(90deg, transparent, oklch(0 0 0 / 0.5) 13%, #000 30%); }
  .aside .soft { transform: scale(1.12); filter: blur(34px) brightness(0.72); }
  .art::after {
    content: "";
    position: absolute;
    inset: 0;
    /* Shade only where text and navigation sit; the rest of the picture stays clean. */
    background:
      linear-gradient(90deg, color-mix(in oklab, var(--ground) 84%, transparent), color-mix(in oklab, var(--ground) 70%, transparent) 18%,
        color-mix(in oklab, var(--ground) 46%, transparent) 36%, color-mix(in oklab, var(--ground) 22%, transparent) 52%,
        color-mix(in oklab, var(--ground) 7%, transparent) 66%, transparent 80%),
      linear-gradient(0deg, color-mix(in oklab, var(--ground) 72%, transparent), transparent 46%),
      linear-gradient(color-mix(in oklab, var(--ground) 46%, transparent), transparent 96px);
  }
  @keyframes arrive { from { opacity: 0; transform: scale(1.025); } }
  .text { position: relative; width: min(560px, 100%); }
  /* In a narrow window the text reaches past the shade of the picture. */
  @media (max-width: 1500px) {
    .text::before {
      content: "";
      position: absolute;
      z-index: -1;
      inset: -130px -190px -90px calc((var(--edge) + var(--rail)) * -1);
      background: color-mix(in oklab, var(--ground) 76%, transparent);
      mask-image: linear-gradient(90deg, #000 62%, oklch(0 0 0 / 0.5) 82%, transparent), linear-gradient(transparent, oklch(0 0 0 / 0.55) 70px, #000 150px, #000 calc(100% - 90px), transparent);
      mask-composite: intersect;
      pointer-events: none;
    }
    .text { isolation: isolate; }
  }
  /* A Persian title begins where everything else does. */
  h1 { text-align: left; font-size: clamp(42px, 4.5vw, 92px); line-height: 1.02; letter-spacing: -0.032em; overflow-wrap: anywhere; text-shadow: 0 2px 26px color-mix(in oklab, var(--ground) 60%, transparent); }
  .logo .white { filter: brightness(0) invert(1); }
  .logo img { max-width: min(380px, 100%); max-height: 128px; object-fit: contain; object-position: left bottom; }
  @media (min-width: 1880px) { .text { width: 720px; } }
</style>
