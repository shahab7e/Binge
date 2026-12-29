import { mount } from "svelte";
import "@fontsource-variable/readex-pro";
import "./fonts.css";
import "./app.css";

// Opened in a plain browser during development: use made-up titles and artwork.
if (import.meta.env.DEV && !window.__TAURI_INTERNALS__) {
  await import("./dev/mock.js");
}
const { default: App } = await import("./App.svelte");

mount(App, { target: document.getElementById("app") });
