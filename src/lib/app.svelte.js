// Shared state: where the user is, what is in the library, what colour the room is.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { fromText, nearest } from "./tone.js";

/** Address of a picture. "@..." paths are served by the app, others come from TMDB. */
export function art(path, size) {
  if (!path) return null;
  if (/^(data|blob):/.test(path)) return path;
  return path.startsWith("@") ? `http://art.localhost/${path.slice(1)}` : `http://art.localhost/${size}${path}`;
}

// ---------------------------------------------------------------- the room's colour
export const room = $state({ h: 190, c: 0.05 });
export function setRoom(tone) {
  if (!tone) return;
  room.h = nearest(tone.h, room.h);
  room.c = tone.c;
}
export const toneOf = (card) => fromText(card?.title ?? "");

/** Hidden unless the user turns it off: what happens in episodes not seen yet. */
export const prefs = $state({ hideSpoilers: localStorage.getItem("spoilers") !== "show" });
export function setHideSpoilers(hide) {
  prefs.hideSpoilers = hide;
  localStorage.setItem("spoilers", hide ? "hide" : "show");
}
/** An episode that was begun is no longer a surprise. */
export const veiled = (file) => prefs.hideSpoilers && !file.watched && !(file.position > 0);

// ---------------------------------------------------------------- navigation
/** `saved` is what a page wants to find again when the user comes back to it,
    such as the words typed into the search. */
export const nav = $state({ view: "home", params: {}, back: [], scroll: 0, saved: {}, /** counts requests for the search field */ ask: 0 });
const scrolledTo = () => document.querySelector("main")?.scrollTop ?? 0;
export function go(view, params = {}) {
  nav.back.push({ view: nav.view, params: nav.params, scroll: scrolledTo(), saved: nav.saved });
  nav.scroll = 0;
  nav.saved = {};
  if (nav.back.length > 50) nav.back.shift();
  nav.view = view;
  nav.params = params;
}
/** Top-level destinations start a new trail. */
export function goTop(view, params = {}) {
  nav.back = [];
  nav.scroll = 0;
  nav.saved = {};
  nav.view = view;
  nav.params = params;
}
export function goBack() {
  const last = nav.back.pop();
  if (!last) return false;
  nav.scroll = last.scroll; // back to where the page was left
  nav.saved = last.saved;
  nav.view = last.view;
  nav.params = last.params;
  return true;
}

// ---------------------------------------------------------------- the library
class Library {
  cards = $state.raw([]);
  resume = $state.raw([]);
  loaded = $state(false);
  error = $state(null);
  /** null, or the step of a running refresh */
  progress = $state(null);
  problems = $state.raw([]);
  byId = $derived(new Map(this.cards.map((card) => [card.id, card])));
  /** Films and series. Clips and courses have a page of their own. */
  titles = $derived(this.cards.filter((card) => card.state !== "other"));
  other = $derived(this.cards.filter((card) => card.state === "other"));
  /** Counts the requests for the lists: an older answer never replaces a newer one. */
  #turn = 0;

  call(command, args = {}) {
    return invoke(command, args);
  }
  async load() {
    const turn = ++this.#turn;
    try {
      const [cards, resume] = await Promise.all([this.call("library_cards"), this.call("library_resume")]);
      if (turn !== this.#turn) return;
      Object.assign(this, { cards, resume, error: null });
    } catch (e) {
      if (turn !== this.#turn) return;
      this.error = String(e);
    }
    this.loaded = true;
  }
  async refresh() {
    // Set before asking: a quick check can be over before the answer is back.
    const before = this.progress;
    this.progress ??= { step: "starting" };
    try {
      await this.call("library_refresh");
    } catch (e) {
      this.progress = before;
      this.problems = [String(e)];
    }
  }
}
export const main = new Library();

let lastReload = 0;
let waiting = false; // the library has not been read yet, because a video came first
/** `file` is a video to begin with. */
export async function start(file) {
  // The page can be loaded anew while the rest of the app goes on. Then nothing
  // may keep playing behind it.
  await invoke("player_command", { args: ["stop"] }).catch(() => {});
  if (file) {
    waiting = true;
    await play(file, null, { alone: true });
  }
  await listen("library", ({ payload }) => {
    if (payload.step === "finished") {
      main.progress = null;
      main.problems = payload.problems;
      main.load();
      return;
    }
    main.progress = payload;
    // Titles appear while matching runs, without redrawing for every single one.
    if (Date.now() - lastReload > 2500) {
      lastReload = Date.now();
      main.load();
    }
  });
  if (waiting) return;
  await main.load();
  main.refresh();
}

// ---------------------------------------------------------------- playback
/** null, or { path, title, card, start, keep, alone }. `keep` holds mpv options
    that go along to the next episode, such as the speed. `alone`: Binge was started
    with this video, so Escape closes the window instead of showing the library. */
export const playing = $state({ now: null });
let plays = 0;
export async function play(path, card, { fromStart = false, label = null, keep = [], chosen = {}, alone = false } = {}) {
  const turn = ++plays;
  const start = fromStart ? 0 : await main.call("library_start_position", { path }).catch(() => 0);
  if (turn !== plays) return; // something else was chosen in the meantime
  if (!playing.now) nav.scroll = scrolledTo();
  playing.now = { path, title: label ?? card?.title ?? null, card, start, keep, chosen, alone };
}
let resting;
/** Some time after a film its graphics memory is given back. */
function restLater() {
  clearTimeout(resting);
  resting = setTimeout(() => !playing.now && invoke("player_warm").catch(() => {}), 15000);
}
export async function stopPlaying() {
  restLater();
  playing.now = null;
  // The position is saved as mpv closes the file; read it back after that.
  await new Promise((done) => setTimeout(done, 250));
  await main.load();
  if (waiting) main.refresh();
  waiting = false;
}

// ---------------------------------------------------------------- wording
export function length(minutes) {
  if (!minutes) return null;
  const h = Math.floor(minutes / 60);
  return h ? `${h}h ${String(minutes % 60).padStart(2, "0")}m` : `${minutes}m`;
}
/** Under a minute was only a peek: the film then starts from the beginning. */
export const begun = (file) => file.position >= 60;
/** 1:02:45 or 24:10 */
export function clock(seconds) {
  const s = Math.max(0, Math.round(seconds || 0));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return `${h ? `${h}:${String(m).padStart(2, "0")}` : m}:${String(s % 60).padStart(2, "0")}`;
}
export const bytes = (n) => (n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(n / 1e6))} MB`);
export function left(entry) {
  const minutes = Math.max(1, Math.round((entry.duration - entry.position) / 60));
  return entry.position > 0 ? `${length(minutes)} left` : "Up next";
}
export const code = (season, episode, last = episode) =>
  season == null ? null : season === 0 ? `Special ${episode}` : `S${season} E${episode}${last > episode ? `–${last}` : ""}`;
export const facts = (card) =>
  [card.year, length(card.runtime), card.rating && card.rating.toFixed(1), card.resolution, card.hdr].filter(Boolean);
