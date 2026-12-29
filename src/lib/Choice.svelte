<!--
  A list to choose from, part of the page and in its own look. A long one can be
  searched by typing.
-->
<script>
  import { tick } from "svelte";
  import { ChevronDown, Check } from "@lucide/svelte";
  import { folded } from "./text.js";

  /** options: [{ value, label, note?, group? }]. `shown` replaces the label on the button. */
  let { label, value, options, onchange, shown = null, set = false } = $props();

  let open = $state(false);
  let at = $state(0);
  let typed = $state("");
  let button = $state(), list = $state(), input = $state();
  let place = $state({});

  const long = $derived(options.length > 14);
  let fitting = $derived(typed.trim() ? options.filter((o) => folded(o.label).includes(folded(typed.trim()))) : options);
  let chosen = $derived(options.find((o) => o.value === value));
  const id = $props.id();

  async function show() {
    const r = button.getBoundingClientRect();
    const [below, above] = [innerHeight - r.bottom - 16, r.top - 16];
    const up = below < 220 && above > below;
    place = { left: Math.min(r.left, innerWidth - 270), width: r.width, up, top: r.bottom + 6, bottom: innerHeight - r.top + 6, room: Math.min(up ? above : below, 420) };
    typed = "";
    at = Math.max(0, options.findIndex((o) => o.value === value));
    open = true;
    await tick();
    list.showPopover();
    (input ?? list).focus({ preventScroll: true });
    reveal();
  }
  function hide(back = true) {
    if (!open) return;
    open = false;
    if (back) button?.focus({ preventScroll: true });
  }
  const reveal = () => tick().then(() => list?.querySelector(`[data-at="${at}"]`)?.scrollIntoView({ block: "nearest" }));
  function take(option) {
    hide();
    if (option && option.value !== value) onchange(option.value);
  }
  let word = "", wordTimer;
  function onkeydown(event) {
    const steps = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: fitting.length - 1 };
    if (event.key in steps && !(input && /Home|End/.test(event.key))) at = Math.max(0, Math.min(fitting.length - 1, steps[event.key]));
    else if (event.key === "Enter" || (event.key === " " && !input)) take(fitting[at]);
    else if (event.key === "Escape") hide();
    else if (event.key === "Tab") return hide();
    else if (!input && event.key.length === 1 && !event.ctrlKey && !event.altKey) {
      // Typing jumps to a name, as in any list.
      clearTimeout(wordTimer);
      word += event.key;
      wordTimer = setTimeout(() => (word = ""), 700);
      const found = fitting.findIndex((o) => folded(o.label).startsWith(folded(word)));
      if (found >= 0) at = found;
    } else {
      // Keys that mean something to the whole app go on to it.
      if (input && !event.ctrlKey) event.stopPropagation();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    reveal();
  }
  const away = (event) => open && !list?.contains(event.target) && !button.contains(event.target) && hide(false);
</script>

<svelte:window onpointerdown={away} onblur={() => hide(false)} onresize={() => hide(false)} onscrollcapture={away} />

<button type="button" class={["field", "choice", { set }]} bind:this={button} role="combobox" data-value={value} aria-label={label} aria-haspopup="listbox" aria-expanded={open} aria-controls={id}
  onclick={() => (open ? hide() : show())} onkeydown={(e) => !open && /^Arrow(Down|Up)$/.test(e.key) && (e.preventDefault(), e.stopPropagation(), show())}>
  <span dir="auto">{shown ?? chosen?.label ?? ""}</span><ChevronDown size={16} />
</button>
{#if open}
  <div {id} class="list" popover="manual" role="listbox" tabindex="-1" aria-label={label} bind:this={list} {onkeydown}
    style:left="{place.left}px" style:min-width="{Math.max(place.width, 200)}px" style:max-height="{place.room}px"
    style:top={place.up ? "auto" : `${place.top}px`} style:bottom={place.up ? `${place.bottom}px` : "auto"}>
    {#if long}<input class="field" type="text" bind:this={input} bind:value={typed} oninput={() => (at = 0)} aria-label="Find in {label}" placeholder="Find" autocomplete="off" spellcheck="false" />{/if}
    <div class="all">
      {#each fitting as option, i (i)}
        {#if option.group && option.group !== fitting[i - 1]?.group}<p>{option.group}</p>{/if}
        <button type="button" tabindex="-1" role="option" data-value={option.value} aria-selected={option.value === value} data-at={i} class={{ here: i === at }} onpointerenter={() => (at = i)} onclick={() => take(option)}>
          <span dir="auto">{option.label}</span>{#if option.note}<small class="figures">{option.note}</small>{/if}{#if option.value === value}<Check size={15} strokeWidth={3} />{/if}
        </button>
      {:else}<p>Nothing fits.</p>{/each}
    </div>
  </div>
{/if}

<style>
  .choice { display: inline-flex; align-items: center; justify-content: space-between; gap: 10px; max-width: 100%; padding-inline: 14px 11px; }
  .choice span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .choice :global(svg) { flex: none; color: var(--ink-2); }
  .set { border-color: var(--gilt); }
  .list { position: fixed; inset: auto; margin: 0; padding: 6px; border: 1px solid var(--band-3); border-radius: 14px; background: var(--band); color: var(--ink); box-shadow: 0 18px 44px oklch(0 0 0 / 0.5); max-width: 380px; overflow: hidden; }
  .list:popover-open { display: flex; flex-direction: column; }
  .list:focus { outline: none; }
  .list .field { flex: none; min-height: 38px; margin-bottom: 6px; background: var(--ground); }
  .all { overflow-y: auto; min-height: 0; }
  .all button { display: flex; align-items: center; gap: 10px; width: 100%; padding: 8px 11px; border-radius: 9px; text-align: start; }
  .all button span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .here { background: color-mix(in oklab, var(--ink) 14%, transparent); }
  [aria-selected="true"] { font-weight: 540; }
  small { color: var(--ink-2); font-weight: 400; }
  p { padding: 8px 11px 4px; color: var(--ink-2); font-size: 0.87em; }
</style>
