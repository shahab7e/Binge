<script>
  import { FolderPlus, Info, Play } from "@lucide/svelte";
  import Hero from "./Hero.svelte";
  import Picture from "./Picture.svelte";
  import Poster from "./Poster.svelte";
  import Row from "./Row.svelte";
  import { art, code, go, goTop, left, length, main, play, veiled } from "./app.svelte.js";

  /** Things in progress lead. A new library leads with what arrived last. */
  let going = $derived(
    main.resume.map((entry) => ({ entry, card: main.byId.get(entry.title_id) })).filter((item) => item.card && item.card.state !== "other").slice(0, 14),
  );
  let recent = $derived(main.titles.slice(0, 24));
  let at = $state(0);
  let lead = $derived(
    going[Math.min(at, going.length - 1)] ??
      (recent.length ? { card: recent.find((c) => c.backdrop) ?? recent[0], entry: null } : null),
  );

  let genres = $derived.by(() => {
    const map = new Map();
    for (const card of main.titles) for (const g of card.genres) map.set(g, [...(map.get(g) ?? []), card]);
    return [...map].filter(([, cards]) => cards.length > 3).toSorted((a, b) => b[1].length - a[1].length).slice(0, 6);
  });

  let waiting;
  /** The picture follows the pointer only after a short rest, not on the way past. */
  function rest(index) {
    clearTimeout(waiting);
    waiting = setTimeout(() => (at = index), 160);
  }
  const label = ({ card, entry }) => (entry?.season != null ? `${card.title}, ${code(entry.season, entry.episode)}` : card.title);
  const resume = (item) => play(item.entry.path, item.card, { label: label(item) });
</script>

{#if !main.loaded}
  <div class="page" aria-busy="true"></div>
{:else if !lead && main.other.length}
  <div class="page first">
    <h1>No films or series yet</h1>
    <p class="note">What is in your folders looks like clips or courses. Films are recognised by a year in their name, series by their episodes.</p>
    <button class="btn main" onclick={() => goTop("other")}>See the {main.other.length === 1 ? "video" : `${main.other.length} videos`}</button>
  </div>
{:else if !lead}
  <div class="page first">
    <h1>Show Binge where your videos are</h1>
    <p class="note">Pick a folder on this PC, an external drive or your network. Files are only read, never moved or renamed.</p>
    <button class="btn main" onclick={() => go("settings")}><FolderPlus size={20} />Add a folder</button>
    {#if main.progress}<p class="note" role="status">Looking through your folders…</p>{/if}
    {#each main.problems as problem, i (i)}<p class="problem">{problem}</p>{/each}
  </div>
{:else}
  <Hero card={lead.card}>
    {#if lead.entry?.season != null}
      <p class="episode">{code(lead.entry.season, lead.entry.episode)}{#if lead.entry.episode_name && !veiled(lead.entry)}<span dir="auto">{lead.entry.episode_name}</span>{/if}</p>
    {/if}
    <p class="facts figures">
      {#each [lead.card.year, length(lead.card.runtime), ...lead.card.genres.slice(0, 2)].filter(Boolean) as fact (fact)}<span>{fact}</span>{/each}
      {#each [lead.card.resolution, lead.card.hdr].filter(Boolean) as tag (tag)}<span class="tag">{tag}</span>{/each}
    </p>
    {#if lead.card.overview}<p class="about" dir="auto">{lead.card.overview}</p>{/if}
    <div class="actions">
      {#if lead.entry}
        <button class="btn main" onclick={() => resume(lead)}><Play size={19} fill="currentColor" />{lead.entry.position > 0 ? "Resume" : "Play"}</button>
        <button class="btn icon more" aria-label="About {lead.card.title}" title="Details" onclick={() => go("title", { id: lead.card.id })}><Info size={21} /></button>
        <span class="figures left">{left(lead.entry)}</span>
      {:else}
        <button class="btn main" onclick={() => go("title", { id: lead.card.id })}><Info size={19} />Details</button>
      {/if}
    </div>
  </Hero>

  <div class="rows">
    {#if going.length}
      <Row heading="Continue watching" wide>
        {#each going as item, i (item.card.id)}
          <li>
            <button class={["still", { on: i === at }]} aria-label="{item.entry.position > 0 ? 'Resume' : 'Play'} {label(item)}"
              onpointerenter={() => rest(i)} onpointerleave={() => clearTimeout(waiting)} onfocus={() => (at = i)} onclick={() => resume(item)}>
              <span class="frame">
                <Picture src={art((!veiled(item.entry) && item.entry.still) || item.card.backdrop || item.card.poster, "w500")} title={item.card.title} ratio="16 / 9" />
                <span class="shade"><Play size={17} fill="currentColor" /><span class="figures">{left(item.entry)}</span></span>
                {#if item.entry.position > 0}<span class="bar"><span style:width="{(item.entry.position / item.entry.duration) * 100}%"></span></span>{/if}
              </span>
              <span class="name" dir="auto">{item.card.title}</span>
              {#if item.entry.season != null}<span class="when figures">{code(item.entry.season, item.entry.episode)}{item.entry.episode_name && !veiled(item.entry) ? `, ${item.entry.episode_name}` : ""}</span>{/if}
            </button>
          </li>
        {/each}
      </Row>
    {/if}
    <Row heading="Recently added">{#each recent as card (card.id)}<li><Poster {card} /></li>{/each}</Row>
    {#each genres as [name, cards] (name)}
      <Row heading={name} onmore={() => go("browse", { genre: name })}>{#each cards.slice(0, 24) as card (card.id)}<li><Poster {card} /></li>{/each}</Row>
    {/each}
  </div>
{/if}

<style>
  .rows { position: relative; padding: 0 var(--edge) 64px; }
  .rows > :global(.row:first-child) { margin-top: 0; }
  .episode { margin-top: 14px; font-size: 1.13em; font-weight: 500; }
  .episode span { margin-inline-start: 10px; color: var(--ink-2); font-weight: 400; }
  .facts { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 14px; margin-top: 14px; }
  .about { display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; margin-top: 12px; width: fit-content; max-width: min(54ch, 100%); color: oklch(0.9 0.008 var(--h)); }
  .actions { display: flex; align-items: center; gap: 12px; margin-top: 24px; }
  .more { width: 50px; min-height: 50px; }
  .left { margin-left: 4px; color: var(--ink-2); }

  .still { display: block; width: 100%; }
  .frame { position: relative; display: block; border-radius: 10px; overflow: hidden; transition: transform 240ms var(--ease), box-shadow 240ms var(--ease); }
  .still:hover .frame, .still:focus-visible .frame { transform: scale(1.035); box-shadow: 0 14px 32px oklch(0.06 0.01 0 / 0.5); }
  .on .frame { box-shadow: 0 0 0 2px var(--paper); }
  .shade { position: absolute; inset: 0; display: flex; align-items: flex-end; gap: 8px; padding: 0 12px 13px; background: linear-gradient(transparent 52%, oklch(0.08 0.01 0 / 0.78)); font-size: 0.87em; font-weight: 480; line-height: 1.2; }
  .bar { position: absolute; inset: auto 0 0; height: 4px; background: oklch(1 0 0 / 0.26); }
  .bar span { display: block; height: 100%; background: var(--gilt); }
  .name, .when { display: block; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { margin-top: 11px; font-weight: 480; }
  .when { font-size: 0.87em; color: var(--ink-2); }

  .first { display: grid; align-content: center; justify-items: start; gap: 18px; min-height: 100%; max-width: 760px; }
  .first h1 { font-size: clamp(40px, 4vw, 66px); }
</style>
