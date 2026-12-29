// Takes the colour of a mount from the picture inside it.

const cache = new Map();
const SIZE = 28;
const BINS = 24;

function toLinear(v) {
  v /= 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
}

/** sRGB (0-255) to OKLCH. */
export function oklch(r, g, b) {
  const [lr, lg, lb] = [toLinear(r), toLinear(g), toLinear(b)];
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return {
    l: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    c: Math.hypot(A, B),
    h: ((Math.atan2(B, A) * 180) / Math.PI + 360) % 360,
  };
}

/** The hue that covers most of a picture, weighted by how vivid it is. */
export function dominant(pixels) {
  const bins = Array.from({ length: BINS }, () => ({ weight: 0, x: 0, y: 0, chroma: 0 }));
  let seen = 0;
  let total = 0;
  for (let i = 0; i < pixels.length; i += 4) {
    const { l, c, h } = oklch(pixels[i], pixels[i + 1], pixels[i + 2]);
    seen++;
    total += c;
    if (l < 0.12 || l > 0.97) continue; // letterbox bars and blown-out whites
    const weight = c * c;
    const bin = bins[Math.floor((h / 360) * BINS) % BINS];
    const a = (h * Math.PI) / 180;
    bin.weight += weight;
    bin.x += Math.cos(a) * weight;
    bin.y += Math.sin(a) * weight;
    bin.chroma += c * weight;
  }
  const best = bins.reduce((a, b) => (b.weight > a.weight ? b : a));
  if (!seen || total / seen < 0.012 || !best.weight) return { h: 70, c: 0.012 }; // black and white film
  return {
    h: ((Math.atan2(best.y, best.x) * 180) / Math.PI + 360) % 360,
    c: Math.min(0.105, Math.max(0.035, (best.chroma / best.weight) * 0.75)),
  };
}

export function fromImage(img) {
  const key = img.currentSrc || img.src;
  if (cache.has(key)) return cache.get(key);
  let tone = null;
  try {
    const canvas = new OffscreenCanvas(SIZE, SIZE);
    const context = canvas.getContext("2d", { willReadFrequently: true });
    context.drawImage(img, 0, 0, SIZE, SIZE);
    tone = dominant(context.getImageData(0, 0, SIZE, SIZE).data);
  } catch {
    return null; // a picture that may not be read keeps the title's own tone
  }
  cache.set(key, tone);
  return tone;
}

/** A steady tone for titles that have no picture. */
export function fromText(text) {
  let hash = 2166136261;
  for (const char of text) hash = Math.imul(hash ^ char.codePointAt(0), 16777619);
  return { h: (hash >>> 0) % 360, c: 0.062 };
}

/** The same hue, written so that fading from `from` takes the short way round. */
export function nearest(h, from) {
  return from + ((((h - from) % 360) + 540) % 360) - 180;
}

function pixels(img, width, height) {
  const canvas = new OffscreenCanvas(width, height);
  const context = canvas.getContext("2d", { willReadFrequently: true });
  context.drawImage(img, 0, 0, width, height);
  return context.getImageData(0, 0, width, height).data;
}
const luminance = (d, i) => 0.2126 * toLinear(d[i]) + 0.7152 * toLinear(d[i + 1]) + 0.0722 * toLinear(d[i + 2]);

/**
 * True when the part of a wide picture that the title would cover holds more of
 * what there is to see than the part beside it. Detail is where neighbouring
 * pixels differ: faces and figures have a lot of it, sky and haze very little.
 */
export function busyBehindText(data, width, height) {
  const light = Float32Array.from({ length: width * height }, (_, i) => Math.sqrt(luminance(data, i * 4)));
  const detail = (from, to) => {
    let sum = 0;
    let count = 0;
    for (let y = Math.floor(height * 0.2); y < Math.floor(height * 0.85); y++) {
      for (let x = Math.floor(width * from); x < Math.floor(width * to); x++) {
        const here = light[y * width + x];
        sum += Math.abs(here - light[y * width + x + 1]) + Math.abs(here - light[(y + 1) * width + x]);
        count++;
      }
    }
    return sum / count;
  };
  const text = detail(0.18, 0.54);
  const beside = detail(0.56, 0.98);
  return text > 0.02 && text > beside * 0.72;
}
export function needsRoom(img) {
  try {
    return busyBehindText(pixels(img, 96, 54), 96, 54);
  } catch {
    return false;
  }
}

/** A dark logo of one colour is hard to read on a dark page and may be shown in white. */
export function darkLogo(img) {
  try {
    const d = pixels(img, 80, 40);
    const seen = [];
    for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 200) seen.push(luminance(d, i));
    if (seen.length < 20) return false;
    const mean = seen.reduce((a, b) => a + b, 0) / seen.length;
    const spread = Math.sqrt(seen.reduce((a, b) => a + (b - mean) ** 2, 0) / seen.length);
    return mean < 0.38 && spread < 0.1;
  } catch {
    return false;
  }
}
