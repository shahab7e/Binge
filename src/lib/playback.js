// What the picture and speed controls mean in mpv's own words.

const fit = (name, what, panscan, keepaspect) => ({ name, what, values: [["panscan", panscan], ["keepaspect", keepaspect]] });
export const FITS = [
  fit("Fit", "The whole picture, with bars where it does not fill the screen.", 0, "yes"),
  fit("Fill", "No bars. The edges of the picture are cut off.", 1, "yes"),
  fit("Stretch", "No bars and nothing cut off, but shapes are distorted.", 0, "no"),
];
export const fitOf = (props) => (props["keepaspect"] === false ? FITS[2] : props["panscan"] > 0.5 ? FITS[1] : FITS[0]);

export const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 2];
export const nudgeSpeed = (speed, by) => Math.min(3, Math.max(0.3, Math.round((speed + by) * 100) / 100));

// mpv counts zoom in doublings: 1 is twice as large.
export const zoomOf = (percent) => Math.log2(percent / 100).toFixed(4);
export const percentOf = (zoom) => Math.round(2 ** zoom * 100);

/** "On time", "0.3 s later", "0.3 s earlier" */
export function lag(seconds) {
  const s = Math.round((seconds ?? 0) * 1000) / 1000;
  return s ? `${Math.abs(s).toFixed(2).replace(/0$/, "")} s ${s > 0 ? "later" : "earlier"}` : "On time";
}

/** Set for one video only; the others, such as the volume, outlive it. */
export const PER_FILE = new Set(["speed", "sub-delay", "audio-delay", "panscan", "video-zoom", "keepaspect", "deinterlace"]);

/** The choices worth taking along to the next episode, as options for `loadfile`. */
export function carried(props, chosen = {}) {
  const list = [];
  // By language: the same number may be another language in the next file.
  const wish = (name, text) => list.push(`${name}=%${text.length}%${text}`);
  if (chosen.audio) wish("alang", chosen.audio);
  if (chosen.sub) wish("slang", `${chosen.sub},fas,per,fa`);
  if (props["speed"] && props["speed"] !== 1) list.push(`speed=${props["speed"]}`);
  if (props["panscan"] > 0) list.push(`panscan=${props["panscan"]}`);
  if (props["keepaspect"] === false) list.push("keepaspect=no");
  if (props["video-zoom"]) list.push(`video-zoom=${props["video-zoom"]}`);
  if (props["sid"] === "no") list.push("sid=no");
  if (props["deinterlace"] && props["deinterlace"] !== "no") list.push(`deinterlace=${props["deinterlace"]}`);
  return list;
}
