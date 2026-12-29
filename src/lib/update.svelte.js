// New versions: asked for in the background, installed only on a press.
import { invoke } from "@tauri-apps/api/core";

const SIX_HOURS = 6 * 60 * 60 * 1000;

export const update = $state({
  version: "",
  on: false,
  auto: localStorage.getItem("updates") !== "off",
  found: null,
  busy: false,
  asked: false,
  later: false,
  error: "",
});

export async function lookForUpdate() {
  if (!update.on || update.busy) return;
  update.busy = true;
  update.error = "";
  try {
    update.found = await invoke("update_fetch");
    update.asked = true;
  } catch (e) {
    update.error = String(e);
  }
  update.busy = false;
}

export function setAutoUpdate(auto) {
  update.auto = auto;
  localStorage.setItem("updates", auto ? "on" : "off");
  if (auto) lookForUpdate();
}

export async function installUpdate() {
  update.error = "";
  try {
    await invoke("update_install");
  } catch (e) {
    update.error = String(e);
  }
}

export async function startUpdates() {
  const about = await invoke("update_about").catch(() => null);
  if (!about) return;
  Object.assign(update, about);
  if (update.auto) lookForUpdate();
  // A copy that is left open for days still hears about it.
  setInterval(() => update.auto && !update.found && lookForUpdate(), SIX_HOURS);
}
