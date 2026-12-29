// Which subtitle services and languages are set up. Keys themselves never come back from Rust.
import { invoke } from "@tauri-apps/api/core";

export const subs = $state({ ready: false, subdl: false, opensubtitles: false, languages: [], known: [] });
export async function loadSubs() {
  Object.assign(subs, await invoke("subs_setup"), { ready: true });
}
export const languageName = (code) => subs.known.find(([known]) => known === code)?.[1] ?? code;
