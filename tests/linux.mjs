// Uses the installed app on Linux like a person would, on a made-up library.
//   node tests/linux.mjs <program> <folder with the clips> <folder for the results>
// Needs WebKitWebDriver, a screen (Xvfb will do), a window manager and ImageMagick.
// The app gets a data folder of its own; the user's library and keys are out of reach.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";

const [program, clips, out] = process.argv.slice(2).map((p) => path.resolve(p));
const work = path.join(out, "work"), lib = path.join(work, "lib"), data = path.join(work, "data"), log = path.join(out, "app.log");
rmSync(work, { recursive: true, force: true });
mkdirSync(data, { recursive: true });
const put = (clip, to) => { const at = path.join(lib, to); mkdirSync(path.dirname(at), { recursive: true }); copyFileSync(path.join(clips, clip), at); return at; };
const film = put("bars.mkv", "Lantern Road (2015) 1080p.mkv");
put("poster.jpg", "Lantern Road (2015) 1080p.jpg");
put("hdr.mkv", "Harbour (2017) 1080p HDR.mkv");
put("bars.mkv", "lantern road (2015) 1080p.mkv"); // another file: case matters here
for (const e of [1, 2]) put("bars.mkv", `Tide House/Season 1/Tide.House.S01E0${e}.mkv`);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const start = path.join(work, "start.sh");
writeFileSync(start, `#!/bin/sh\nexport BINGE_DATA='${data}'\nexec '${program}' "$@" 2>>'${log}'\n`, { mode: 0o755 });
writeFileSync(log, "");

const driver = spawn("WebKitWebDriver", ["--port=4567"], { env: { ...process.env, TAURI_AUTOMATION: "true", TAURI_WEBVIEW_AUTOMATION: "true" }, stdio: "ignore" });
process.on("exit", () => driver.kill());
const ask = async (method, at, body) => {
  const reply = await fetch(`http://127.0.0.1:4567${at}`, { method, body: body && JSON.stringify(body) });
  const { value } = await reply.json();
  if (!reply.ok) throw new Error(`${at}: ${value.error}: ${value.message}`);
  return value;
};
let session;
async function open(args = []) {
  for (let i = 0; ; i++) {
    try {
      session = `/session/${(await ask("POST", "/session", { capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: start, args } } } })).sessionId}`;
      break;
    } catch (e) {
      if (i > 20) throw e;
      await sleep(500);
    }
  }
  await until("!!window.__TAURI_INTERNALS__?.invoke && (!!document.querySelector('nav') || !!document.querySelector('.player'))", "the first page");
}
const js = (expression) => ask("POST", `${session}/execute/async`, { script: `const done = arguments[0]; Promise.resolve().then(() => (${expression})).then((v) => done({ ok: v }), (e) => done({ err: String(e) }));`, args: [] }).then((r) => { if (r.err) throw new Error(r.err); return r.ok; });
const until = async (expression, what, ms = 20000) => { let last; for (const t0 = Date.now(); Date.now() - t0 < ms; await sleep(120)) { try { if (await js(expression)) return; } catch (e) { last = e; } } shot("stuck"); throw new Error(`waited too long for ${what}${last ? ` (${last.message})` : ""}`); };
const call = (command, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`);
const stats = async () => (await call("player_stats")).values;
const element = async (expression) => (await ask("POST", `${session}/execute/sync`, { script: `return ${expression}`, args: [] }));
const click = async (expression) => { const e = await element(expression); if (!e) throw new Error(`nothing to click: ${expression}`); await ask("POST", `${session}/element/${Object.values(e)[0]}/click`, {}); };
const button = (text) => `[...document.querySelectorAll("button")].find((b) => b.innerText.trim().startsWith(${JSON.stringify(text)}) || b.ariaLabel === ${JSON.stringify(text)})`;
const press = async (text) => { await until(`!!${button(text)}`, `the button "${text}"`); await click(button(text)); };
/** A real key press through the X server, as from a keyboard. */
const key = (name) => execFileSync("xdotool", ["key", name]);
/** What is really on the screen, film and controls together. */
const shot = (name) => { const file = path.join(out, `${name}.png`); execFileSync("import", ["-window", "root", file]); return file; };
const colour = (file, x, y) => execFileSync("convert", [file, "-format", `%[fx:int(255*p{${x},${y}}.r)] %[fx:int(255*p{${x},${y}}.g)] %[fx:int(255*p{${x},${y}}.b)]`, "info:"], { encoding: "utf8" }).split(" ").map(Number);
const near = (a, b, by) => a.every((v, i) => Math.abs(v - b[i]) <= by);
const place = () => js("({ x: window.screenX, y: window.screenY, w: innerWidth, h: innerHeight })");
const windowAt = () => { const id = execFileSync("xdotool", ["search", "--onlyvisible", "--name", "^Binge$"], { encoding: "utf8" }).trim().split("\n").at(-1); const g = Object.fromEntries(execFileSync("xdotool", ["getwindowgeometry", "--shell", id], { encoding: "utf8" }).trim().split("\n").map((l) => l.split("="))); return { x: +g.X, y: +g.Y, w: +g.WIDTH, h: +g.HEIGHT }; };

/** The three bars of the clip, as FFmpeg reads them from the file. */
const BARS = [[176, 27, 34], [25, 166, 55], [36, 56, 186]];
/** Moves the pointer a little, which brings the controls back. */
let moved = 0;
const wake = async () => { const at = windowAt(); execFileSync("xdotool", ["mousemove", String(at.x + 300 + (moved = 40 - moved)), String(at.y + 250)]); await sleep(500); };

let failed = 0;
const check = async (what, test) => { const begun = Date.now(); const took = () => ` (${((Date.now() - begun) / 1000).toFixed(1)} s)`; try { const r = await test(); if (r === false) throw new Error("not so"); console.log(`ok    ${what}${typeof r === "string" ? `: ${r}` : ""}${took()}`); } catch (e) { failed++; console.log(`FAIL  ${what}: ${e.message}${took()}`); } };
const same = (a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${JSON.stringify(a)} instead of ${JSON.stringify(b)}`); };

await open();
await check("the library is read", async () => {
  await call("library_add", { path: lib + "/" });
  await call("library_refresh");
  await sleep(1500);
  const cards = await call("library_cards");
  same(cards.map((c) => `${c.kind} ${c.title}`).sort(), ["movie Harbour", "movie Lantern Road", "show Tide House"]);
});
await check("a folder is known by one name only", async () => { const a = await call("library_add", { path: lib }); same(a, await call("library_add", { path: `${lib}//` })); same((await call("library_sources")).length, 1); });
await js("location.reload()").catch(() => {});
await sleep(1500);
await until("!!document.querySelector('nav')", "the page again");
await check("the poster beside a film shows, and its colours can be read", async () => {
  await press("Films");
  await until("document.querySelectorAll('.poster img').length > 0 && [...document.querySelectorAll('.poster img')].every((i) => i.complete && i.naturalWidth)", "the posters");
  const mean = await js(`(async () => { const i = new Image(); i.crossOrigin = "anonymous"; i.src = [...document.querySelectorAll(".poster")].find((p) => p.innerText.includes("Lantern")).querySelector("img").src; await i.decode(); const c = document.createElement("canvas"); c.width = c.height = 1; const x = c.getContext("2d"); x.drawImage(i, 0, 0, 1, 1); return [...x.getImageData(0, 0, 1, 1).data].slice(0, 3); })()`);
  if (!near(mean, [32, 96, 160], 14)) throw new Error(`colour ${mean}`);
  shot("films");
});
await check("a picture is made from a video, HDR too", async () => { const c = (await call("library_cards")).find((c) => c.title === "Harbour"); const size = await js(`new Promise((y, n) => { const i = new Image(); i.onload = () => y([i.naturalWidth, i.naturalHeight]); i.onerror = () => n(new Error("no picture")); i.src = "art://localhost/${c.poster.slice(1)}"; })`); return size.join(" x "); });
await check("the window has rounded text and fonts to choose from", async () => { const f = await call("subtitle_fonts"); same(f.bundled.length, 5); if (!f.installed.length) throw new Error("no installed fonts"); return `${f.installed.length} installed`; });

await press("Films");
await click(`[...document.querySelectorAll(".poster")].find((p) => p.innerText.includes("Lantern"))`);
await press("Play");
await check("a film plays under the controls", async () => {
  await until("!!document.querySelector('.player') && !document.querySelector('.dark')", "the first picture");
  const a = +(await stats())["time-pos"];
  await sleep(2500);
  const s = await stats();
  if (!(+s["time-pos"] > a + 1)) throw new Error(`stands still at ${s["time-pos"]}`);
  return `mpv ${s["mpv-version"]}, vo ${s["current-vo"]}, hwdec ${s["hwdec-current"]}, dropped ${s["frame-drop-count"]}`;
});
await check("the colours of the film arrive", async () => {
  await call("player_set", { name: "pause", value: "yes" });
  await sleep(500);
  await wake();
  const file = shot("player"), at = windowAt();
  // The clip has three bars of one colour each; the middle of the window is well inside the picture.
  const got = [1, 3, 5].map((n) => colour(file, Math.round(at.x + (at.w * n) / 6), Math.round(at.y + at.h * 0.42)));
  BARS.forEach((want, i) => { if (!near(got[i], want, 4)) throw new Error(`bar ${i + 1}: ${got[i]} instead of ${want}`); });
  return got.join(" | ");
});
await check("the controls lie over the picture", async () => {
  const r = await js(`(() => { const r = [...document.querySelectorAll("button")].find((b) => /^(Play|Pause)$/.test(b.ariaLabel ?? "")).getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + 6 }; })()`);
  const at = windowAt(), c = colour(path.join(out, "player.png"), Math.round(at.x + r.x), Math.round(at.y + r.y));
  if (Math.min(...c) < 180) throw new Error(`the play button is ${c}`);
});
await check("subtitles show, with and without a box", async () => {
  await call("player_command", { args: ["seek", "3", "absolute+exact"] });
  await call("player_set", { name: "sid", value: "1" });
  await sleep(900);
  if (!(await stats())["sub-text"]) throw new Error("no text");
  const style = await call("subtitle_style");
  const files = [];
  for (const [name, background] of [["plain", 0], ["box", 90]]) { await call("subtitle_set", { style: { ...style, background, raise: 30 } }); await sleep(700); files.push(shot(`subtitle-${name}`)); }
  await call("subtitle_set", { style });
  const at = windowAt(), region = `${Math.round(at.w * 0.6)}x${Math.round(at.h * 0.22)}+${Math.round(at.x + at.w * 0.2)}+${Math.round(at.y + at.h * 0.52)}`;
  const share = (file, what) => +execFileSync("convert", [file, "-crop", region, "+repage", "-fx", what, "-format", "%[fx:mean]", "info:"], { encoding: "utf8" });
  const dark = files.map((f) => share(f, "(r+g+b)<0.35?1:0")), white = files.map((f) => share(f, "min(r,min(g,b))>0.85?1:0"));
  if (white.some((w) => w < 0.002)) throw new Error(`hardly any white: ${white}`);
  if (dark[0] > 0.12 || dark[1] < dark[0] + 0.05) throw new Error(`dark share without box ${dark[0]}, with box ${dark[1]}`);
  return `white ${white.map((v) => v.toFixed(3))}, dark ${dark.map((v) => v.toFixed(3))}`;
});
await check("keys work: space, arrows, full screen", async () => {
  const before = await call("player_state");
  await call("player_set", { name: "pause", value: "yes" });
  await call("player_command", { args: ["seek", "5", "absolute+exact"] });
  await sleep(500);
  key("Right"); await sleep(700);
  const t = +(await stats())["time-pos"];
  if (Math.abs(t - 15) > 0.6) throw new Error(`Right went to ${t}`);
  key("Down"); await sleep(400);
  same((await call("player_state")).volume, before.volume - 5);
  key("f"); await sleep(1500);
  const full = windowAt(), [w, h] = execFileSync("xdotool", ["getdisplaygeometry"], { encoding: "utf8" }).trim().split(" ").map(Number);
  same([full.w, full.h], [w, h]);
  const c = colour(shot("fullscreen"), Math.round(w / 2), Math.round(h * 0.4));
  if (!near(c, BARS[1], 4)) throw new Error(`full screen shows ${c}`);
  key("Escape"); await sleep(1200);
  if (windowAt().w === w) throw new Error("Escape did not leave full screen");
  key("space"); await sleep(1300);
  if (!(+(await stats())["time-pos"] > t + 0.5)) throw new Error("space did not go on");
});
await check("all panels open without an error", async () => { for (const [k, word] of [["a", "Audio"], ["s", "Subtitles"], ["v", "Video"], ["i", "Playback info"]]) { key(k); await until(`document.querySelector(".player").innerText.includes(${JSON.stringify(word)})`, word, 4000); await sleep(300); if (k === "i") shot("info"); key("Escape"); await sleep(250); } });
await check("HDR plays", async () => { key("Escape"); await until("!!document.querySelector('nav')", "the way back"); await press("Films"); await click(`[...document.querySelectorAll(".poster")].find((p) => p.innerText.includes("Harbour"))`); await press("Play"); await until("!!document.querySelector('.player') && !document.querySelector('.dark')", "the first picture", 30000); await sleep(2500); const colours = +execFileSync("convert", [shot("hdr"), "-gravity", "center", "-crop", "900x400+0+0", "-format", "%k", "info:"], { encoding: "utf8" }); if (colours < 300) throw new Error(`only ${colours} colours on the screen`); const p = JSON.parse((await stats())["video-params"]); return `${p.w}x${p.h} ${p.gamma}`; });
const toLibrary = async () => { key("Escape"); await until("!!document.querySelector('nav')", "the library"); };
await check("three quick starts and stops in a row", async () => { for (let i = 0; i < 3; i++) { await toLibrary(); await press("Home"); await press("Films"); await click(`[...document.querySelectorAll(".poster")].find((p) => p.innerText.includes("Lantern"))`); await until("!!document.querySelector('.btn.main')", "the page of the film"); await click("document.querySelector('.btn.main')"); await until("!!document.querySelector('.player') && !document.querySelector('.dark')", "the picture"); await sleep(700); } });
await check("closing in the middle keeps the place and ends the program", async () => {
  await call("player_command", { args: ["seek", "21", "absolute+exact"] });
  await sleep(600);
  await js(`(window.__TAURI_INTERNALS__.invoke("plugin:window|close", { label: "main" }), 1)`).catch(() => {});
  for (let i = 0; i < 80; i++) { await sleep(100); try { execFileSync("pgrep", ["-f", `^${program}`]); } catch { const db = new DatabaseSync(path.join(data, "library.db"), { readOnly: true }); const row = db.prepare("SELECT position FROM progress WHERE path = ?").get(film) ?? db.prepare("SELECT max(position) position FROM progress").get(); db.close(); if (!(row.position > 20)) throw new Error(`kept ${row.position}`); return `gone after ${(i + 1) / 10} s, kept ${row.position.toFixed(1)}`; } }
  throw new Error("still running after 8 s");
});
await ask("DELETE", session).catch(() => {});
await check("a file named on the command line plays", async () => { await open([film]); await until("!!document.querySelector('.player') && !document.querySelector('.dark')", "the first picture"); await ask("DELETE", session).catch(() => {}); });

const said = readFileSync(log, "utf8").trim();
console.log(`\nThe app said:\n${said || "(nothing)"}`);
if (/panicked|CRITICAL/i.test(said)) { failed++; console.log("FAIL  the app complained"); }
console.log(failed ? `\n${failed} failed` : "\nall passed");
process.exit(failed ? 1 : 0);
