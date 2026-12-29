// The subtitle style, shared by the player and Settings. Rust checks and stores it.
import { invoke } from "@tauri-apps/api/core";

export const style = $state({
  font: "Vazirmatn", weight: 500, size: 44, color: "#FFFFFF", outline: 2, outline_color: "#000000", shadow: 1,
  background: 0, background_color: "#000000", raise: 0, force: false,
});

export async function loadStyle() {
  Object.assign(style, await invoke("subtitle_style"));
}

let timer;
/** Applies at once while dragging, but no more than about 16 times a second. */
export function saveStyle(onerror) {
  if (timer) return;
  timer = setTimeout(() => {
    timer = null;
    invoke("subtitle_set", { style: $state.snapshot(style) }).catch((e) => onerror(String(e)));
  }, 60);
}
