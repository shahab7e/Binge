<script>
  import { untrack } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { Check, CheckCheck, Eye, EyeOff, ImageUp, Play, RotateCcw, SearchCheck } from "@lucide/svelte";
  import FixMatch from "./FixMatch.svelte";
  import Hero from "./Hero.svelte";
  import Picture from "./Picture.svelte";
  import Row from "./Row.svelte";
  import { art, begun, bytes, code, go, left, length, main, nav, play, prefs, setHideSpoilers, veiled } from "./app.svelte.js";

  let { id } = $props();

  let card = $derived(main.byId.get(id));
  let details = $state.raw(null);
  let error = $state(null);
  const saved = nav.saved;
  let picked = $state(saved.season ?? null); // season chosen by the user
  $effect(() => void (saved.season = picked));
  let fixing = $state(false);

  async function load() {
    try {
      details = await main.call("library_details", { id });
    } catch (e) {
      error = String(e);
    }
  }
  // Again whenever the shelf changes, for example after watching something.
  $effect(() => {
    main.cards;
    untrack(load);
  });

  let files = $derived(details?.files ?? []);
  let show = $derived(card?.kind === "show");
  let seasons = $derived([...new Set(files.map((f) => f.season))]);
  /** What the main button plays: something begun, else the next unseen, else the start. */
  let next = $derived.by(() => {
    const entry = main.resume.find((r) => r.title_id === id);
    return files.find((f) => f.path === entry?.path) ?? files.find((f) => !f.watched && f.season !== 0) ?? files[0];
  });
  let season = $derived(picked ?? next?.season ?? seasons[0]);
  /** One entry per episode. Of several versions, the one begun or else the largest stands for all. */
  const episodes_of = (s) => {
    const map = new Map();
    for (const f of files) if (f.season === s) map.set(f.first_episode, [...(map.get(f.first_episode) ?? []), f]);
    return [...map.values()].map((versions) => ({
      ...(versions.find((v) => v.position > 0) ?? versions[0]),
      watched: versions.some((v) => v.watched),
      versions,
    }));
  };
  let episodes = $derived(show ? episodes_of(season) : []);
  let peeked = $state([]); // episodes the user chose to see anyway
  const hidden = (file) => veiled(file) && !peeked.includes(file.path);
  const left_in = (s) => episodes_of(s).filter((f) => !f.watched).length;
  let seasonSeen = $derived(episodes.length > 0 && episodes.every((f) => f.watched));
  /** Stays on this season, even when the next one to watch is in another. */
  function markEpisodes(list, watched) {
    picked = season;
    earlier = watched ? unseenBefore(list) : null;
    mark(list.flatMap((e) => e.versions), watched);
  }
  /** Episodes skipped by marking a later one. The user is asked about them, not stopped. */
  let earlier = $state.raw(null);
  function unseenBefore(list) {
    if (season === 0 || !list.length) return null; // specials stand outside the order
    const first = Math.min(...list.map((e) => e.first_episode));
    const rest = seasons
      .filter((s) => s !== 0 && s <= season)
      .flatMap(episodes_of)
      .filter((e) => !e.watched && (e.season < season || e.first_episode < first));
    return rest.length ? rest : null;
  }
  function markEarlier() {
    mark(earlier.flatMap((e) => e.versions), true);
    earlier = null;
  }
  let seen = $derived(files.length > 0 && files.every((f) => f.watched));
  let credits = $derived((details?.people ?? []).filter((p) => p.role === "Director" || p.role === "Creator").map((p) => p.name));

  const label = (file) => (show ? `${card.title}, ${code(file.season, file.first_episode, file.last_episode)}` : card.title);
  function watch(file, fromStart = false) {
    if (show) picked = file.season; // where to come back to
    return start(file, fromStart);
  }
  const start = (file, fromStart) => play(file.path, card, { fromStart, label: label(file) });
  async function mark(list, watched) {
    await main.call("library_set_watched", { paths: list.map((f) => f.path), watched }).catch((e) => (error = String(e)));
    await main.load();
  }
  async function choosePoster() {
    const path = await open({ multiple: false, defaultPath: files[0]?.path.replace(/[\\/][^\\/]*$/, ""), filters: [{ name: "Picture", extensions: ["jpg", "jpeg", "png", "webp"] }] });
    if (path) await setPoster(path);
  }
  async function setPoster(path) {
    await main.call("library_set_poster", { id, path }).catch((e) => (error = String(e)));
    await main.load();
  }
  const date = (iso) => new Date(`${iso}T12:00:00`).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
</script>

{#if !card}
  <p class="page note">This title is no longer in the library.</p>
{:else}
  <Hero {card} tall>
    {#if details?.original_title && details.original_title !== card.title}<p class="original" dir="auto">{details.original_title}</p>{/if}
    <p class="facts figures">
      {#each [card.year, length(card.runtime), card.rating && `★ ${card.rating.toFixed(1)}`].filter(Boolean) as fact (fact)}<span>{fact}</span>{/each}
      {#each [card.resolution, card.hdr].filter(Boolean) as tag (tag)}<span class="tag">{tag}</span>{/each}
    </p>
    {#if card.state === "unmatched"}
      <p class="about">Binge could not tell which {show ? "series" : "film"} this is, so it left the details empty.</p>
    {:else if card.overview}
      <p class="about" dir="auto">{card.overview}</p>
    {/if}
    {#if card.genres.length || credits.length}
      <p class="genres">
        {#each card.genres.slice(0, 5) as genre (genre)}
          <button onclick={() => go("browse", { genre })}>{genre}</button>
        {/each}
        {#if credits.length}<span class="by" dir="auto">{show ? "Created" : "Directed"} by {credits.slice(0, 2).join(" and ")}</span>{/if}
      </p>
    {/if}
    {#if next}
      <div class="actions">
        <button class="btn main" onclick={() => watch(next)}>
          <Play size={19} fill="currentColor" />{begun(next) ? "Resume" : "Play"}{show ? ` ${code(next.season, next.first_episode, next.last_episode)}` : ""}
        </button>
        {#if begun(next)}
          <button class="btn icon again" aria-label="From the start" title="From the start" onclick={() => watch(next, true)}><RotateCcw size={20} /></button>
          <span class="figures left">{left(next)}</span>
        {/if}
      </div>
    {/if}
  </Hero>

  <div class="below">
    <div class="tools">
      <button class="btn quiet" onclick={() => mark(files, !seen)}><Check size={18} />{seen ? "Mark as unwatched" : "Mark as watched"}</button>
      <button class="btn quiet" onclick={() => (fixing = true)}><SearchCheck size={18} />Fix match</button>
      <button class="btn quiet" onclick={choosePoster}><ImageUp size={18} />Choose poster</button>
      {#if card.poster?.startsWith("@custom")}<button class="btn quiet" onclick={() => setPoster(null)}><RotateCcw size={18} />Usual poster</button>{/if}
    </div>
    {#if error}<p class="problem" role="alert">{error}</p>{/if}

    {#if show}
      {#if seasons.length > 1}
        <div class="seasons" role="group" aria-label="Season">
          {#each seasons as s (s)}
            <button aria-pressed={s === season} onclick={() => ((picked = s), (earlier = null))}>
              {s === 0 ? "Specials" : `Season ${s}`}
              {#if left_in(s)}<span class="figures rest" title="{left_in(s)} not watched">{left_in(s)}</span>{:else}<Check size={15} strokeWidth={3} aria-label="All watched" />{/if}
            </button>
          {/each}
        </div>
      {/if}
      <div class="season-tools">
        <button class="btn" onclick={() => markEpisodes(episodes, !seasonSeen)}><CheckCheck size={18} />Mark {season === 0 ? "specials" : `season ${season}`} as {seasonSeen ? "unwatched" : "watched"}</button>
        <button class="btn quiet" aria-pressed={prefs.hideSpoilers} title="Blurs episodes you have not seen" onclick={() => ((peeked = []), setHideSpoilers(!prefs.hideSpoilers))}><EyeOff size={18} />Hide spoilers</button>
      </div>
      {#if earlier}
        <div class="earlier" role="status">
          <span>{earlier.length === 1 ? "1 earlier episode is" : `${earlier.length} earlier episodes are`} not marked as watched. Mark {earlier.length === 1 ? "it" : "them"} too?</span>
          <button class="btn yes" onclick={markEarlier}>Yes</button>
          <button class="btn quiet" onclick={() => (earlier = null)}>No</button>
        </div>
      {/if}
      {#key season}
        <Row heading={seasons.length > 1 ? "Episodes" : season === 0 ? "Specials" : `Season ${season}`} wide>
          {#each episodes as file (file.path)}
            <li class={["episode", { veil: hidden(file) }]}>
              <button aria-label={hidden(file) ? `Play episode ${file.first_episode}` : undefined} onclick={() => watch(file)}>
                <span class="frame"><Picture src={art(file.still, "w500")} title={code(file.season, file.first_episode, file.last_episode)} ratio="16 / 9" />
                  <span class="play"><Play size={22} fill="currentColor" /></span>
                  {#if file.position > 0}<span class="bar"><span style:width="{(file.position / file.duration) * 100}%"></span></span>{/if}</span>
                <span class="meta figures">Episode {file.first_episode}{file.last_episode > file.first_episode ? `–${file.last_episode}` : ""}</span>
                <span class="name" dir="auto">{file.name ?? file.path.split(/[\\/]/).pop()}</span>
                {#if file.overview}<span class="summary" dir="auto">{file.overview}</span>{/if}
                <span class="meta figures">{[file.aired && date(file.aired), length(file.runtime)].filter(Boolean).join(", ")}</span>
              </button>
              <button class="done" aria-label="{file.watched ? 'Mark as unwatched' : 'Mark as watched'}: episode {file.first_episode}" title={file.watched ? "Mark as unwatched" : "Mark as watched"} aria-pressed={file.watched} onclick={() => markEpisodes([file], !file.watched)}><Check size={16} strokeWidth={3} /></button>
              {#if file.versions.length > 1}
                <div class="qualities">
                  {#each file.versions as version (version.path)}<button class="tag" title="Play this version, {bytes(version.size)}" onclick={() => watch(version)}>{version.resolution ?? bytes(version.size)}{version.hdr ? ` ${version.hdr}` : ""}</button>{/each}
                </div>
              {/if}
              {#if hidden(file)}<button class="peek" aria-label="Show episode {file.first_episode} anyway" title="Show this one anyway" onclick={() => (peeked = [...peeked, file.path])}><Eye size={16} /></button>{/if}
            </li>
          {/each}
        </Row>
      {/key}
    {:else if files.length > 1}
      <section class="block">
        <h2>Versions</h2>
        <ul class="versions">
          {#each files as file (file.path)}
            <li>
              <button onclick={() => watch(file)}>
                <Play size={17} fill="currentColor" />
                <span class="kind">{[file.resolution, file.hdr, file.origin].filter(Boolean).join(", ") || "Unknown quality"}</span>
                <span class="file" dir="ltr">{file.path.split(/[\\/]/).pop()}</span>
                <span class="figures">{bytes(file.size)}</span>
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if details?.people.length}
      <section class="block">
        <h2>People</h2>
        <ul class="people">
          {#each details.people as person, i (i)}
            <li>
              <button onclick={() => go("search", { person: person.name })}>
                <Picture src={art(person.photo, "w185")} title={person.name} ratio="1" round />
                <span class="who" dir="auto">{person.name}</span>
                {#if person.role}<span class="role" dir="auto">{person.role}</span>{/if}
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
  {#if fixing}<FixMatch {card} onclose={() => (fixing = false)} />{/if}
{/if}

<style>
  .original { margin-top: 10px; font-size: 1.13em; color: var(--ink-2); }
  .facts { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 14px; margin-top: 16px; }
  .about { margin-top: 14px; width: fit-content; max-width: min(58ch, 100%); display: -webkit-box; -webkit-line-clamp: 5; -webkit-box-orient: vertical; overflow: hidden; color: oklch(0.92 0.008 var(--h)); }
  .genres { display: flex; flex-wrap: wrap; gap: 4px 16px; margin-top: 14px; color: var(--ink-2); }
  .genres button { text-decoration: underline; text-decoration-color: color-mix(in oklab, var(--ink) 30%, transparent); text-underline-offset: 5px; }
  .genres button:hover { color: var(--ink); text-decoration-color: var(--gilt); }
  .actions { display: flex; align-items: center; gap: 12px; margin-top: 26px; }
  .again { width: 50px; min-height: 50px; }
  .left { margin-left: 4px; color: var(--ink-2); }

  .below { position: relative; padding: 0 var(--edge) 72px; }
  .tools { display: flex; flex-wrap: wrap; gap: 2px; margin-left: -17px; }
  .seasons { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 30px; }
  .season-tools { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 16px; }
  .season-tools + :global(.row), .earlier + :global(.row) { margin-top: 12px; }
  .earlier { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; width: max-content; max-width: 100%; margin-top: 12px; padding: 8px 8px 8px 18px; border-radius: 14px; background: var(--band); animation: come 240ms var(--ease); }
  .earlier span { margin-right: 8px; }
  .earlier .yes { background: var(--paper); color: var(--on-paper); font-weight: 560; }
  .earlier .yes:hover { background: oklch(1 0 0); }
  @keyframes come { from { opacity: 0; transform: translateY(-6px); } }
  .rest { min-width: 21px; padding: 1px 6px; border-radius: 7px; background: color-mix(in oklab, currentColor 17%, transparent); font-size: 0.82em; text-align: center; }
  .seasons button { display: flex; align-items: center; gap: 8px; min-height: 38px; padding: 0 16px; border-radius: 11px; font-weight: 480; color: var(--ink-2); }
  .seasons button:hover { color: var(--ink); background: var(--band); }
  .seasons [aria-pressed="true"] { background: var(--paper); color: var(--on-paper); }

  .episode { position: relative; }
  .episode > button:first-child { display: block; width: 100%; }
  .frame { position: relative; display: block; margin-bottom: 12px; border-radius: 10px; overflow: hidden; transition: transform 240ms var(--ease), box-shadow 240ms var(--ease); }
  .episode button:hover .frame, .episode button:focus-visible .frame { transform: scale(1.035); box-shadow: 0 14px 32px oklch(0.06 0.01 0 / 0.5); }
  .play { position: absolute; inset: 0; display: grid; place-items: center; background: oklch(0.08 0.01 0 / 0.42); opacity: 0; transition: opacity 180ms var(--ease); }
  .episode button:hover .play, .episode button:focus-visible .play { opacity: 1; }
  .bar { position: absolute; inset: auto 0 0; height: 4px; background: oklch(1 0 0 / 0.26); }
  .bar span { display: block; height: 100%; background: var(--gilt); }
  .meta { display: block; min-height: 19px; font-size: 0.85em; color: var(--ink-2); }
  .name { display: block; text-align: left; font-weight: 520; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .summary { width: fit-content; display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; margin: 3px 0 5px; font-size: 0.9em; color: var(--ink-2); }
  .done { position: absolute; top: 9px; right: 9px; display: grid; place-items: center; width: 32px; height: 32px; border-radius: 50%; background: oklch(0.12 0.01 0 / 0.66); color: oklch(1 0 0 / 0.86); box-shadow: inset 0 0 0 1.5px oklch(1 0 0 / 0.42); transition: background-color 160ms var(--ease); }
  .done:hover { background: oklch(0.3 0.01 0 / 0.9); }
  .done[aria-pressed="true"] { background: var(--paper); color: var(--on-paper); box-shadow: none; }
  .qualities { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 7px; }
  .qualities button:hover { background: var(--band-3); }
  .peek { position: absolute; top: 9px; left: 9px; display: grid; place-items: center; width: 32px; height: 32px; border-radius: 50%; background: oklch(0.12 0.01 0 / 0.66); color: oklch(1 0 0 / 0.86); }
  .peek:hover { background: oklch(0.3 0.01 0 / 0.9); }
  /* Strong enough that neither a face nor a word can be made out. */
  .veil .frame :global(.picture) { filter: blur(22px) saturate(0.8); transform: scale(1.16); }
  .veil .name, .veil .summary { filter: blur(8px); user-select: none; }

  .block { margin-top: 44px; }
  .versions { margin-top: 12px; display: grid; gap: 6px; }
  .versions button { display: grid; grid-template-columns: 20px 230px minmax(0, 1fr) auto; align-items: center; gap: 16px; width: 100%; min-height: 54px; padding: 0 18px; border-radius: var(--radius); background: var(--band); transition: background-color 160ms var(--ease); }
  .versions button:hover { background: var(--band-2); }
  .kind { font-weight: 500; }
  .file { color: var(--ink-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .people { display: grid; grid-template-columns: repeat(auto-fill, minmax(7.5em, 1fr)); gap: 26px 24px; margin-top: 18px; }
  .people button { display: block; width: 100%; text-align: center; }
  .people button :global(.picture) { transition: transform 240ms var(--ease); }
  .people button:hover :global(.picture) { transform: scale(1.05); }
  .who, .role { display: block; overflow-wrap: anywhere; font-size: 0.92em; line-height: 1.35; }
  .who { margin-top: 11px; font-weight: 480; }
  .role { color: var(--ink-2); }
</style>
