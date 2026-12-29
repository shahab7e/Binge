/**
 * The key by its place on the keyboard. With a Persian layout the P key types
 * "ح", so what a key types says nothing about which shortcut is meant.
 */
export function keyOf(event) {
  if (/^Key[A-Z]$/.test(event.code)) return event.code[3].toLowerCase();
  if (event.code === "Slash" && !event.shiftKey) return "/";
  if (event.code === "BracketLeft") return "[";
  if (event.code === "BracketRight") return "]";
  // On-screen keyboards and remotes may not say which place was pressed.
  return event.key.length === 1 ? event.key.toLowerCase() : event.key;
}

/** Scrolling glides, unless the system is set to less motion. */
export const glide = () => (matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth");

/** Things a web page can do that make no sense in a player: print, reload, save, view source. */
const BROWSER = new Set(["p", "r", "s", "u", "j", "g", "h", "o", "f"]);
export const isBrowserShortcut = (event) => (event.ctrlKey && !event.altKey && BROWSER.has(keyOf(event))) || ["F3", "F5", "F7"].includes(event.key);
