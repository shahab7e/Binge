<!-- One horizontal row with a heading. Arrows appear when there is more to see. -->
<script>
  import { ChevronLeft, ChevronRight } from "@lucide/svelte";
  import { glide } from "./keys.js";

  let { heading, onmore = null, wide = false, children } = $props();

  let list = $state();
  let before = $state(false);
  let after = $state(false);

  function look() {
    before = list.scrollLeft > 8;
    after = list.scrollLeft + list.clientWidth < list.scrollWidth - 8;
  }
  $effect(() => {
    const watch = new ResizeObserver(look);
    watch.observe(list);
    for (const item of list.children) watch.observe(item);
    return () => watch.disconnect();
  });
  const move = (way) => list.scrollBy({ left: way * list.clientWidth * 0.82, behavior: glide() });
</script>

<section class="row">
  <header>
    <h2>{#if onmore}<button onclick={onmore}>{heading}<ChevronRight size={18} strokeWidth={2.4} /></button>{:else}{heading}{/if}</h2>
    <div class="arrows">
      <button class="btn quiet icon" aria-label="Earlier in {heading}" disabled={!before} onclick={() => move(-1)}><ChevronLeft size={20} /></button>
      <button class="btn quiet icon" aria-label="Further in {heading}" disabled={!after} onclick={() => move(1)}><ChevronRight size={20} /></button>
    </div>
  </header>
  <ul class={{ wide }} bind:this={list} onscroll={look}>{@render children()}</ul>
</section>

<style>
  .row { margin-top: 34px; }
  header { display: flex; align-items: center; justify-content: space-between; min-height: 42px; }
  h2 button { display: inline-flex; align-items: center; gap: 3px; }
  h2 button :global(svg) { color: var(--ink-2); transition: transform 200ms var(--ease); }
  h2 button:hover :global(svg) { transform: translateX(4px); }
  .arrows { display: flex; gap: 2px; }
  .arrows button:disabled { opacity: 0; }
  ul {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: clamp(146px, 11.6vw, 226px);
    gap: 18px;
    overflow-x: auto;
    scrollbar-width: none;
    /* Room for cards to grow, and cards may run on to the window edge. */
    margin: 0 calc(var(--edge) * -1);
    padding: 10px var(--edge) 14px;
    scroll-padding-inline: var(--edge);
    scroll-snap-type: x proximity;
  }
  ul.wide { grid-auto-columns: clamp(232px, 18.4vw, 356px); }
  ul > :global(*) { scroll-snap-align: start; }
</style>
