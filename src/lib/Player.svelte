<script>
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open as choose } from "@tauri-apps/plugin-dialog";
  import {
    ArrowLeft, AudioLines, Captions, FilePlus2, Info, Palette, Maximize, Minimize, Pause, Play, RotateCcw, RotateCw, Search, SkipBack, SkipForward,
    SlidersHorizontal, Trash2, Volume2, VolumeX,
  } from "@lucide/svelte";
  import FindSubtitles from "./FindSubtitles.svelte";
  import Stepper from "./Stepper.svelte";
  import SubtitleStyle from "./SubtitleStyle.svelte";
  import VideoPanel from "./VideoPanel.svelte";
  import WindowButtons from "./WindowButtons.svelte";
  import { carried, FITS, PER_FILE, fitOf, lag, nudgeSpeed } from "./playback.js";
  import { code, main, play, stopPlaying, veiled } from "./app.svelte.js";
  import { keyOf } from "./keys.js";
  import { loadStyle, style } from "./style.svelte.js";

  let { now } = $props();

  const appWindow = getCurrentWindow();
  const HIDE_AFTER = 2600;

  let props = $state({});
  let loaded = $state(false);
  let pictured = $state(false); // the first frame is there
  let error = $state(null);
  let controls = $state(true);
  let menu = $state(null); // a key of MENUS
  let fullscreen = $state(false);
  let scrub = $state(null); // seconds while dragging the timeline
  let aim = $state(null); // seconds that were chosen, until the picture has arrived there
  let hover = $state(null); // { x, seconds } under the pointer
  let stats = $state(null);
  let episodes = $state.raw([]);
  // svelte-ignore state_referenced_locally
  let chosen = { ...now.chosen }; // languages picked for this series
  let own = $state.raw([]); // subtitle files that were added to this video
  let problem = $state(null); // about a subtitle file; playback goes on
  let said = $state(null); // a short word about what a key has just done
  let hideTimer, saidTimer, aimTimer;

  const MENUS = { audio: "Audio", subs: "Subtitles", find: "Find subtitles", style: "Subtitle style", video: "Video", info: "Playback info" };

  let name = $derived(now.title ?? now.path.split(/[\\/]/).pop());
  let duration = $derived(props["duration"] ?? 0);
  let position = $derived(scrub ?? aim ?? props["time-pos"] ?? 0);
  let tracks = $derived(parse(props["track-list"]));
  let audio = $derived(tracks.filter((t) => t.type === "audio").map(describe));
  let subs = $derived(tracks.filter((t) => t.type === "sub").map(describe));
  let chapters = $derived(parse(props["chapter-list"]).filter((c) => c.time > 1));
  let busy = $derived(!error && (!loaded || props["paused-for-cache"]));
  let ended = $derived(props["eof-reached"] === true);
  let place = $derived(episodes.findIndex((f) => f.path === now.path));
  // An episode may be there in several versions, listed one after the other, the
  // largest first. The same quality is preferred, else the largest.
  const near = (step) => {
    const here = episodes[place];
    if (!here) return null;
    const other = (f) => f.season !== here.season || f.first_episode !== here.first_episode;
    const rest = step > 0 ? episodes.slice(place + 1) : episodes.slice(0, place).reverse();
    const first = rest.find(other);
    if (!first) return null;
    const versions = episodes.filter((f) => f.season === first.season && f.first_episode === first.first_episode);
    return versions.find((f) => f.resolution === here.resolution) ?? versions[0];
  };
  let before = $derived(near(-1));
  let after = $derived(near(1));
  let several = $derived(Boolean(before || after));

  const command = (...args) => invoke("player_command", { args: args.map(String) }).catch(report);
  const latest = {}; // what was asked for last, and when
  const set = (key, value) => {
    // With no video open, it would become the usual value for all the next ones.
    if (error && PER_FILE.has(key)) return;
    latest[key] = { value, at: performance.now() };
    return invoke("player_set", { name: key, value: String(value) }).catch(report);
  };
  /** The value to count on from. The player reports a change a moment later, so
      quick presses would otherwise all start from the same old value. */
  const current = (key, usual) => (performance.now() - latest[key]?.at < 700 ? latest[key].value : (props[key] ?? usual));
  const report = (e) => (error = String(e));

  function parse(json) {
    try {
      return JSON.parse(json || "[]") ?? [];
    } catch {
      return [];
    }
  }

  function onEvent({ payload }) {
    if (payload.kind === "property") {
      props[payload.name] = payload.value;
      if (payload.name === "eof-reached" && payload.value) aim = null;
    }
    else if (payload.kind === "file-loaded") loaded = true;
    else if (payload.kind === "playback-restart") {
      pictured = loaded;
      // After several quick choices the first ones arrive too, and are not meant any more.
      if (aim !== null && Math.abs(props["time-pos"] - aim) < 2) aim = null;
    }
    else if (payload.kind === "problem") say(payload.text);
    else if (payload.kind === "end-file" && payload.reason === "error") {
      const why = `This video could not be played: ${payload.error}.`;
      error = why;
      invoke("player_why", { path: now.path }).then((reason) => reason && (error = `This video could not be played. ${reason}`)).catch(() => {});
    }
  }

  onMount(() => {
    let unlisten;
    let alive = true;
    (async () => {
      const stop = await listen("mpv", onEvent);
      if (!alive) return stop();
      unlisten = stop;
      // Only changes are reported, and the volume may have been set long ago.
      props = { ...(await invoke("player_state")), ...props };
      fullscreen = await appWindow.isFullscreen().catch(() => false);
      await loadStyle();
      await set("pause", "no");
      if (!alive) return; // left in the meantime
      await command("loadfile", now.path, "replace", -1, ["sid=auto", "aid=auto", now.start > 0 && `start=${now.start}`, ...(now.keep ?? [])].filter(Boolean).join(","));
      readOwn();
      if (now.card?.kind === "show") {
        const details = await main.call("library_details", { id: now.card.id });
        episodes = details.files;
      }
    })().catch(report);
    wake();
    const poll = setInterval(async () => {
      if (menu === "info") stats = (await invoke("player_stats")).values;
    }, 1000);
    return () => {
      alive = false;
      clearInterval(poll);
      clearTimeout(hideTimer);
      clearTimeout(saidTimer);
      clearTimeout(aimTimer);
      unlisten?.();
      command("stop");
    };
  });

  function wake() {
    controls = true;
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => {
      if (!menu && !props["pause"] && !error && scrub === null) controls = false;
      else wake();
    }, HIDE_AFTER);
  }

  // How low subtitles can be without touching the timeline, as mpv counts it: from
  // 100 at its usual place, which is 34 of 720 lines above the edge.
  let timeline = $state();
  let height = $state(window.innerHeight);
  let clear = $derived.by(() => {
    if (!timeline || !height) return 88;
    // offsetTop is not moved by the controls gliding in and out.
    const top = timeline.offsetParent.offsetTop + timeline.offsetTop;
    return Math.round(100 - Math.max(0, ((height - top + 12) / height - 34 / 720) * 100));
  });

  // Subtitles move up while the controls are showing, so neither hides the other.
  // While their look is being changed they stay where they will really be.
  $effect(() => {
    const usual = 100 - style.raise;
    set("sub-pos", controls && menu !== "style" ? Math.min(usual, clear) : usual);
  });

  async function leave() {
    if (fullscreen) await appWindow.setFullscreen(false);
    stopPlaying();
  }
  const open = (file) =>
    play(file.path, now.card, {
      keep: carried(props, chosen),
      chosen,
      label: `${now.card.title}, ${code(file.season, file.first_episode, file.last_episode)}`,
    });

  function togglePause() {
    if (ended) return command("seek", 0, "absolute").then(() => set("pause", "no"));
    return set("pause", props["pause"] ? "no" : "yes");
  }
  let closing = false;
  /** A click on the picture. The second of a double click does not count if the first closed a panel. */
  function press(event) {
    if (event.detail === 2 && closing) return;
    closing = Boolean(menu);
    if (menu) menu = null;
    else togglePause();
  }
  const seekBy = (seconds) => ((aim = null), command("seek", seconds, "relative+exact"));
  const setVolume = (value) => set("volume", Math.max(0, Math.min(100, value)));
  const toggleMute = () => set("mute", props["mute"] ? "no" : "yes");

  async function toggleFullscreen() {
    fullscreen = !fullscreen;
    await appWindow.setFullscreen(fullscreen);
  }
  function say(text) {
    said = text;
    clearTimeout(saidTimer);
    saidTimer = setTimeout(() => (said = null), 1400);
  }
  function setSpeed(value) {
    set("speed", value);
    say(`${value.toFixed(2)}×`);
  }
  function nextFit() {
    const next = FITS[(FITS.indexOf(fitOf(props)) + 1) % FITS.length];
    next.values.forEach(([key, value]) => set(key, value));
    say(next.name);
  }
  function delay(what, name, value) {
    set(what, value);
    say(`${name}: ${lag(value).toLowerCase()}`);
  }
  const moved = (what, by) => Math.round((current(what, 0) + by) * 1000) / 1000;
  const shift = (what, name, by) => delay(what, name, moved(what, by));

  const readOwn = async () => (own = await invoke("subs_kept", { path: now.path }).catch(() => []));
  async function addFile() {
    problem = null;
    try {
      const file = await choose({ multiple: false, defaultPath: now.path.replace(/[\\/][^\\/]*$/, ""), filters: [{ name: "Subtitles", extensions: ["srt", "ass", "ssa", "vtt", "sub", "idx", "sup", "smi"] }] });
      if (!file) return;
      await invoke("subs_add_file", { path: now.path, file });
      await readOwn();
    } catch (e) {
      problem = String(e);
    }
  }
  async function takeOff(track) {
    problem = null;
    await invoke("subs_forget", { path: now.path, file: track.file }).catch((e) => (problem = String(e)));
    await readOwn();
  }
  async function added() {
    await readOwn();
    if (menu === "find") menu = "subs";
    else say("Subtitle added");
  }

  let panel = $state();
  async function toggleMenu(which, byKey = true) {
    menu = menu === which ? null : which;
    // Opened by keyboard, the panel gets the keyboard as well.
    if (menu && byKey) tick().then(() => panel?.focus());
    problem = null;
    if (menu === "info") stats = (await invoke("player_stats")).values;
  }
  function commitScrub(event) {
    // Until the player reports the new place, the old one would show for a moment.
    aim = Number(event.target.value);
    scrub = null;
    clearTimeout(aimTimer);
    aimTimer = setTimeout(() => (aim = null), 6000);
    command("seek", aim, "absolute");
  }
  function point(event) {
    const box = event.currentTarget.getBoundingClientRect();
    // The thumb, 16 pixels wide, stops half its width before either end.
    const share = Math.max(0, Math.min(1, (event.clientX - box.left - 8) / (box.width - 16)));
    hover = { x: event.clientX - box.left, seconds: share * duration };
  }

  function onkeydown(event) {
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    // A focused slider or button keeps its own keys.
    const tag = event.target.tagName;
    wake(); // whatever is used by keyboard has to be seen
    const slider = event.target.type === "range" && !/^(Arrow|Page|Home|End)/.test(event.key);
    if (/INPUT|SELECT/.test(tag) && event.key !== "Escape" && !slider) return;
    if (tag === "BUTTON" && event.target.tabIndex >= 0 && (event.key === " " || event.key === "Enter")) return;
    const actions = {
      " ": togglePause,
      ArrowLeft: () => seekBy(-10),
      ArrowRight: () => seekBy(10),
      ArrowUp: () => setVolume(current("volume", 100) + 5),
      ArrowDown: () => setVolume(current("volume", 100) - 5),
      f: toggleFullscreen,
      m: toggleMute,
      a: () => toggleMenu("audio"),
      s: () => toggleMenu("subs"),
      v: () => toggleMenu("video"),
      i: () => toggleMenu("info"),
      z: nextFit,
      "[": () => setSpeed(nudgeSpeed(current("speed", 1), -0.1)),
      "]": () => setSpeed(nudgeSpeed(current("speed", 1), 0.1)),
      g: () => shift("sub-delay", "Subtitles", -0.1),
      h: () => shift("sub-delay", "Subtitles", 0.1),
      n: () => after && open(after),
      p: () => before && open(before),
      Escape: () => (menu ? (menu = null) : fullscreen ? toggleFullscreen() : now.alone ? appWindow.close() : leave()),
    };
    const action = actions[keyOf(event)];
    if (!action) return;
    event.preventDefault();
    action();
  }

  function clock(seconds) {
    const s = Math.max(0, Math.floor(seconds || 0));
    const h = Math.floor(s / 3600);
    const m = String(Math.floor((s % 3600) / 60)).padStart(h ? 2 : 1, "0");
    return `${h ? h + ":" : ""}${m}:${String(s % 60).padStart(2, "0")}`;
  }

  const languages = new Intl.DisplayNames(["en"], { type: "language" });
  function language(tag) {
    // Matroska uses bibliographic codes that Intl does not map.
    const fixed = { per: "fa", fre: "fr", ger: "de", chi: "zh", dut: "nl", gre: "el", rum: "ro", cze: "cs" };
    try {
      return languages.of(fixed[tag] ?? tag);
    } catch {
      return tag;
    }
  }

  const CHANNELS = { 1: "Mono", 2: "Stereo", 6: "5.1", 8: "7.1" };
  const SUBTITLES = { subrip: "SRT", ass: "ASS", webvtt: "WebVTT", mov_text: "Text", hdmv_pgs_subtitle: "PGS", dvd_subtitle: "VobSub" };
  function describe(track) {
    const sub = track.type === "sub";
    // mpv titles an external file by its extension, which says nothing useful.
    const named = track.external && /^[a-z0-9]{2,4}$/i.test(track.title ?? "") ? null : track.title;
    const label = track.lang ? language(track.lang) : (named ?? (track.external ? "External file" : `Track ${track.id}`));
    const detail = [
      track.lang && named,
      sub ? (SUBTITLES[track.codec] ?? track.codec) : (/^(LC|HE-?AAC)/i.test(track["codec-profile"] ?? "LC") ? track.codec?.toUpperCase() : track["codec-profile"]),
      CHANNELS[track["demux-channel-count"]],
      track.forced && "Forced",
      track.external && label !== "External file" && "External file",
    ];
    return { id: track.id, selected: track.selected, lang: track.lang, label, detail: detail.filter(Boolean).join(" · "), file: track["external-filename"] };
  }

  const TRANSFER = { pq: "HDR (PQ)", hlg: "HDR (HLG)" };
  let info = $derived.by(() => {
    if (!stats) return [];
    const video = parse(stats["video-params"]);
    const target = parse(stats["video-target-params"]);
    const sound = parse(stats["audio-params"]);
    const output = parse(stats["audio-out-params"]);
    const depth = /10/.test(video["hw-pixelformat"] ?? video.pixelformat ?? "") ? "10-bit" : null;
    const range = (p) => [TRANSFER[p.gamma] ?? (p.gamma && "SDR"), p.primaries].filter(Boolean).join(", ");
    return [
      ["Picture", [`${video.w ?? "?"} × ${video.h ?? "?"}`, depth].filter(Boolean).join(", ")],
      ["Codec", stats["video-codec"]?.replace(/ \(.*/, "")],
      ["In the file", range(video)],
      ["On your screen", range(target)],
      ["Decoded by", stats["hwdec-current"] === "no" ? "Processor" : "Graphics card"],
      ["Bitrate", stats["video-bitrate"] && `${(stats["video-bitrate"] / 1e6).toFixed(1)} Mbit/s`],
      ["Frame rate", stats["container-fps"] && Number(stats["container-fps"]).toFixed(3)],
      ["Dropped frames", String(Number(stats["frame-drop-count"] ?? 0) + Number(stats["decoder-frame-drop-count"] ?? 0))],
      ["Sound", stats["audio-codec"]?.replace(/ \(.*/, "")],
      ["Channels", sound["hr-channels"] && `${sound["hr-channels"]} in the file, ${output["hr-channels"] ?? "?"} out`],
    ].filter(([, value]) => value);
  });
</script>

<svelte:window {onkeydown} bind:innerHeight={height} />

{#snippet choice(track, pick)}
  <button class="row" aria-pressed={track.selected} onclick={pick}>
    <b dir="auto">{track.label}</b>{#if track.detail}<small dir="auto">{track.detail}</small>{/if}
  </button>
{/snippet}

<!-- After a click the keyboard belongs to the film again. Focus that came by
     keyboard stays where it is. -->
<div class={["player", { away: !controls, dark: !pictured || error || !tracks.some((t) => t.type === "video" && !t.albumart) }]} onpointermove={wake} role="presentation"
  onclick={(e) => e.detail > 0 && e.target.closest("button")?.blur()}
  onpointerup={(e) => e.target.type === "range" && setTimeout(() => ((scrub = null), e.target.blur()))} onpointercancel={() => (scrub = null)}>
  <button class="surface" aria-label="Play or pause" tabindex="-1"
    onclick={press} ondblclick={toggleFullscreen}></button>

  {#if error}
    <div class="notice" role="alert"><p>{error}</p><button class="btn main" onclick={leave}>Back to the library</button></div>
  {:else if busy}
    <div class="notice" role="status"><p>Loading</p></div>
  {:else if ended && after}
    <div class="notice"><button class="btn main" onclick={() => open(after)}><SkipForward size={18} />Next: {code(after.season, after.first_episode)}{after.name && !veiled(after) ? `, ${after.name}` : ""}</button></div>
  {/if}

  {#if said}<p class="said figures" role="status">{said}</p>{/if}

  <header data-tauri-drag-region>
    <button class="btn quiet icon" aria-label="Back to the library" onclick={leave}><ArrowLeft size={21} /></button>
    <h1 dir="auto">{name}</h1>
    {#if !fullscreen}<div class="window"><WindowButtons /></div>{/if}
  </header>

  {#if menu}
    <aside tabindex="-1" bind:this={panel} class={{ roomy: menu === "style" || menu === "find" }} aria-label={MENUS[menu]}>
      {#if menu === "audio"}
        <h2>Audio</h2>
        {#each audio as track (track.id)}{@render choice(track, () => ((chosen.audio = track.lang), set("aid", track.id)))}{:else}<p class="note">This video has no sound.</p>{/each}
        <div class="more">
          <Stepper label="Sound" value={props["audio-delay"] ?? 0} shown={lag(props["audio-delay"])} less="Sound earlier" more="Sound later" onstep={(way) => set("audio-delay", moved("audio-delay", way * 0.05))} onreset={() => set("audio-delay", 0)} />
        </div>
      {:else if menu === "subs"}
        <h2>Subtitles</h2>
        {@render choice({ label: "Off", selected: !subs.some((t) => t.selected) }, () => set("sid", "no"))}
        {#each subs as track (track.id)}
          <div class="track-line">
            {@render choice(track, () => ((chosen.sub = track.lang), set("sid", track.id)))}
            {#if own.includes(track.file)}<button class="btn quiet icon" aria-label="Remove {track.label}, {track.detail}" title="Remove" onclick={() => takeOff(track)}><Trash2 size={17} /></button>{/if}
          </div>
        {/each}
        {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
        <div class="more">
          <Stepper label="Timing" value={props["sub-delay"] ?? 0} shown={lag(props["sub-delay"])} less="Subtitles earlier (G)" more="Subtitles later (H)" onstep={(way) => set("sub-delay", moved("sub-delay", way * 0.1))} onreset={() => set("sub-delay", 0)} />
          <button class="btn look" onclick={() => (menu = "find")}><Search size={18} />Find subtitles online</button>
          <button class="btn look" onclick={addFile}><FilePlus2 size={18} />Add a subtitle file</button>
          <button class="btn look" onclick={() => (menu = "style")}><Palette size={18} />Font, size and colours</button>
        </div>
      {:else if menu === "find"}
        <h2><button class="up" onclick={() => (menu = "subs")}><ArrowLeft size={18} />Find subtitles</button></h2>
        <FindSubtitles path={now.path} onadded={added} onfailed={say} />
      {:else if menu === "video"}
        <h2>Video</h2>
        <VideoPanel {props} {set} />
      {:else if menu === "style"}
        <h2><button class="up" onclick={() => (menu = "subs")}><ArrowLeft size={18} />Subtitle style</button></h2>
        <SubtitleStyle />
      {:else}
        <h2>Playback info</h2>
        <dl>{#each info as [term, value] (term)}<dt>{term}</dt><dd class="figures">{value}</dd>{/each}</dl>
      {/if}
    </aside>
  {/if}

  <footer>
    <div class="timeline" bind:this={timeline}>
      <time>{clock(position)}</time>
      <div class="track" role="presentation" onpointermove={point} onpointerleave={() => (hover = null)}>
        {#if duration}{#each chapters as chapter, i (i)}<i style:left="{(chapter.time / duration) * 100}%"></i>{/each}{/if}
        <input type="range" aria-label="Position" aria-valuetext={clock(position)} min="0" max={duration || 1} step="0.1" value={position}
          style:--fill="{duration ? (position / duration) * 100 : 0}%"
          oninput={(e) => (scrub = Number(e.target.value))} onchange={commitScrub} />
        {#if hover && duration}<output style:left="{hover.x}px">{clock(hover.seconds)}</output>{/if}
      </div>
      <time>{clock(duration)}</time>
    </div>
    <div class="buttons">
      <div class="side">
        <button class="btn quiet icon" aria-label={props["mute"] ? "Unmute" : "Mute"} title="Mute (M)" onclick={toggleMute}>
          {#if props["mute"]}<VolumeX size={21} />{:else}<Volume2 size={21} />{/if}
        </button>
        <input class="volume" type="range" aria-label="Volume" min="0" max="100" value={props["volume"] ?? 100}
          style:--fill="{props['volume'] ?? 100}%" oninput={(e) => setVolume(Number(e.target.value))} />
      </div>
      <div class="middle">
        {#if several}
          <button class="btn quiet icon" aria-label="Previous episode" disabled={!before} onclick={() => open(before)}><SkipBack size={21} /></button>
        {/if}
        <button class="btn quiet icon" aria-label="Back 10 seconds" title="Back 10 seconds" onclick={() => seekBy(-10)}><RotateCcw size={21} /></button>
        <button class="btn main go" aria-label={props["pause"] || ended ? "Play" : "Pause"} onclick={togglePause}>
          {#if props["pause"] || ended}<Play size={23} fill="currentColor" />{:else}<Pause size={23} fill="currentColor" />{/if}
        </button>
        <button class="btn quiet icon" aria-label="Forward 10 seconds" title="Forward 10 seconds" onclick={() => seekBy(10)}><RotateCw size={21} /></button>
        {#if several}
          <button class="btn quiet icon" aria-label="Next episode" disabled={!after} onclick={() => open(after)}><SkipForward size={21} /></button>
        {/if}
      </div>
      <div class="side end">
        <button class="btn quiet icon" aria-label="Audio" title="Audio (A)" aria-expanded={menu === "audio"} onclick={(e) => toggleMenu("audio", e.detail === 0)}><AudioLines size={21} /></button>
        <button class="btn quiet icon" aria-label="Subtitles" title="Subtitles (S)" aria-expanded={["subs", "find", "style"].includes(menu)} onclick={(e) => toggleMenu("subs", e.detail === 0)}><Captions size={21} /></button>
        <button class="btn quiet icon" aria-label="Video" title="Size and speed (V)" aria-expanded={menu === "video"} onclick={(e) => toggleMenu("video", e.detail === 0)}><SlidersHorizontal size={21} /></button>
        <button class="btn quiet icon" aria-label="Playback info" title="Playback info (I)" aria-expanded={menu === "info"} onclick={(e) => toggleMenu("info", e.detail === 0)}><Info size={21} /></button>
        <button class="btn quiet icon" aria-label={fullscreen ? "Leave full screen" : "Full screen"} title="Full screen (F)" onclick={toggleFullscreen}>
          {#if fullscreen}<Minimize size={21} />{:else}<Maximize size={21} />{/if}
        </button>
      </div>
    </div>
  </footer>
</div>

<style>
  .player { position: relative; height: 100%; user-select: none; }
  /* The video window is light grey until there is a picture in it. */
  .dark { background: oklch(0 0 0); }
  .away { cursor: none; }
  .surface { position: absolute; inset: 0; cursor: inherit; }
  header, footer { position: absolute; transition: opacity 200ms var(--ease), transform 300ms var(--ease); }
  .away header, .away footer { opacity: 0; pointer-events: none; }
  .away header { transform: translateY(-10px); }
  .away footer { transform: translateY(10px); }

  /* Neutral black here, not the room's tint: a colour cast next to the picture
     would change how the picture itself looks. */
  header .btn { flex: none; }
  header { inset: 0 0 auto; display: flex; align-items: center; gap: 12px; padding: 16px 156px 60px 26px; background: linear-gradient(oklch(0 0 0 / 0.66), transparent); }
  .window { position: absolute; top: 0; right: 0; display: flex; }
  h1 { min-width: 0; line-height: 1.55; font-size: 20px; font-weight: 540; letter-spacing: -0.01em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  footer { inset: auto 0 0; padding: 88px 36px 22px; background: linear-gradient(transparent, oklch(0 0 0 / 0.5) 45%, oklch(0 0 0 / 0.84)); }
  .timeline { display: flex; align-items: center; gap: 18px; }
  time { min-width: 60px; font-size: 0.93em; }
  time:last-child { text-align: end; }
  .track { position: relative; flex: 1; display: flex; }
  .track i { position: absolute; z-index: 1; top: 50%; width: 3px; height: 6px; margin: -3px 0 0 -1.5px; background: oklch(0 0 0 / 0.75); pointer-events: none; }
  output { position: absolute; bottom: 28px; padding: 4px 11px; border-radius: 9px; background: var(--paper); color: var(--on-paper); font-size: 0.9em; font-weight: 500; font-variant-numeric: tabular-nums; transform: translateX(-50%); pointer-events: none; }
  .buttons { display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; margin-top: 10px; }
  .side, .middle { display: flex; align-items: center; gap: 6px; }
  .end { justify-content: flex-end; }
  .btn.quiet:hover:not(:disabled), .btn.quiet[aria-expanded="true"] { background: oklch(1 0 0 / 0.17); }
  .btn.go { width: 60px; min-height: 60px; padding: 0; margin: 0 10px; border-radius: 50%; }

  .timeline input, .volume { appearance: none; flex: 1; height: 24px; margin: 0; background: transparent; cursor: pointer; }
  .timeline input::-webkit-slider-runnable-track, .volume::-webkit-slider-runnable-track {
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(to right, var(--gilt) var(--fill), oklch(1 0 0 / 0.28) var(--fill));
    transition: height 160ms var(--ease);
  }
  .timeline input::-webkit-slider-thumb, .volume::-webkit-slider-thumb { appearance: none; width: 16px; height: 16px; margin-top: -5px; border-radius: 50%; background: oklch(1 0 0); }
  .volume { flex: 0 0 116px; }

  /* Above the footer, whose shade reaches up behind the panel. */
  aside:focus { outline: none; }
  aside { position: absolute; z-index: 1; right: 36px; bottom: 148px; width: 340px; max-height: calc(100% - 228px); overflow: auto; padding: 16px; border-radius: 18px; background: oklch(0.2 0.006 var(--h) / 0.95); }
  aside.roomy { width: 500px; padding: 18px 22px; }
  aside :global(.btn:not(.quiet, .look)) { background: oklch(1 0 0 / 0.14); }
  aside :global(.btn:not(.quiet, .look):hover:not(:disabled)) { background: oklch(1 0 0 / 0.22); }
  aside :global(.field) { background: oklch(0 0 0 / 0.35); border-color: oklch(1 0 0 / 0.18); }
  aside::-webkit-scrollbar-thumb { background-color: oklch(1 0 0 / 0.25); }
  aside h2 { margin: 2px 8px 10px; font-size: 1.13em; }
  .roomy h2 { margin-left: -4px; }
  .up { display: inline-flex; align-items: center; gap: 9px; }
  .row { display: grid; width: 100%; padding: 9px 12px; border-radius: 11px; }
  .row:hover { background: oklch(1 0 0 / 0.1); }
  .row[aria-pressed="true"] { background: var(--paper); color: var(--on-paper); }
  .row b { font-weight: 500; }
  .track-line { display: flex; align-items: center; gap: 4px; }
  .more { margin-top: 8px; padding: 8px 0 0 8px; border-top: 1px solid oklch(1 0 0 / 0.12); }
  .more .look { margin-inline-start: -8px; width: calc(100% + 8px); }
  .problem { margin: 8px; font-size: 0.93em; }
  .said { position: absolute; z-index: 1; top: 84px; left: 50%; padding: 8px 18px; border-radius: 12px; background: oklch(0.2 0.006 var(--h) / 0.9); font-weight: 500; transform: translateX(-50%); pointer-events: none; }
  .look { width: 100%; margin-top: 8px; background: oklch(1 0 0 / 0.12); }
  .look:hover:not(:disabled) { background: oklch(1 0 0 / 0.2); }
  small, dt { color: var(--ink-2); font-size: 0.87em; }
  .row[aria-pressed="true"] small { color: inherit; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 8px 18px; margin: 0 8px 6px; }
  dd { font-size: 0.93em; overflow-wrap: anywhere; }

  .notice { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 18px; padding: 0 80px; text-align: center; pointer-events: none; }
  .notice p { padding: 9px 18px; background: oklch(0.2 0.006 var(--h) / 0.9); border-radius: 12px; }
  .notice button { pointer-events: auto; }
</style>
