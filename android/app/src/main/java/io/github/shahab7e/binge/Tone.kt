package io.github.shahab7e.binge

import android.graphics.Bitmap
import android.graphics.Color
import kotlin.math.atan2
import kotlin.math.cbrt
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * The room takes its tint from the picture on show, by the same rules as the desktop
 * version: hue and chroma change, lightness is fixed for each role, so text stays readable.
 */
class Tone(val h: Float, val c: Float) {
    val ground = oklch(0.172f, c * 0.4f, h)
    val band = oklch(0.232f, c * 0.46f, h)
    val band2 = oklch(0.296f, c * 0.5f, h)
    val band3 = oklch(0.372f, c * 0.55f, h)
    val ink2 = oklch(0.79f, c * 0.22f, h)

    companion object {
        val NONE = Tone(190f, 0.05f)
        private const val SIZE = 28
        private const val BINS = 24

        fun oklch(l: Float, c: Float, h: Float): Int {
            val (a, b) = c * cos(Math.toRadians(h.toDouble())) to c * sin(Math.toRadians(h.toDouble()))
            val x = (l + 0.3963377774 * a + 0.2158037573 * b).pow(3)
            val y = (l - 0.1055613458 * a - 0.0638541728 * b).pow(3)
            val z = (l - 0.0894841775 * a - 1.2914855480 * b).pow(3)
            fun out(v: Double): Int = ((if (v <= 0.0031308) 12.92 * v else 1.055 * v.pow(1 / 2.4) - 0.055) * 255 + 0.5).toInt().coerceIn(0, 255)
            return Color.rgb(
                out((4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z).coerceAtLeast(0.0)),
                out((-1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z).coerceAtLeast(0.0)),
                out((-0.0041960863 * x - 0.7034186147 * y + 1.7076147010 * z).coerceAtLeast(0.0)),
            )
        }

        private val linear = FloatArray(256) { val v = it / 255f; if (v <= 0.04045f) v / 12.92f else ((v + 0.055f) / 1.055f).pow(2.4f) }

        /** The hue that covers most of a picture, weighted by how vivid it is. */
        fun of(picture: Bitmap): Tone {
            val small = Bitmap.createScaledBitmap(picture, SIZE, SIZE, true)
            val pixels = IntArray(SIZE * SIZE).also { small.getPixels(it, 0, SIZE, 0, 0, SIZE, SIZE) }
            val (weight, x, y, chroma) = List(4) { FloatArray(BINS) }
            var total = 0f
            for (p in pixels) {
                val (r, g, b) = Triple(linear[Color.red(p)], linear[Color.green(p)], linear[Color.blue(p)])
                val l = cbrt(0.4122214708f * r + 0.5363325363f * g + 0.0514459929f * b)
                val m = cbrt(0.2119034982f * r + 0.6806995451f * g + 0.1073969566f * b)
                val s = cbrt(0.0883024619f * r + 0.2817188376f * g + 0.6299787005f * b)
                val light = 0.2104542553f * l + 0.793617785f * m - 0.0040720468f * s
                val a = 1.9779984951f * l - 2.428592205f * m + 0.4505937099f * s
                val bb = 0.0259040371f * l + 0.7827717662f * m - 0.808675766f * s
                val c = hypot(a, bb)
                total += c
                if (light < 0.12f || light > 0.97f) continue // letterbox bars and blown-out whites
                val hue = (Math.toDegrees(atan2(bb, a).toDouble()).toFloat() + 360f) % 360f
                val bin = (hue / 360f * BINS).toInt() % BINS
                val w = c * c
                weight[bin] += w
                x[bin] += (cos(Math.toRadians(hue.toDouble())) * w).toFloat()
                y[bin] += (sin(Math.toRadians(hue.toDouble())) * w).toFloat()
                chroma[bin] += c * w
            }
            val best = weight.indices.maxBy { weight[it] }
            if (total / pixels.size < 0.012f || weight[best] == 0f) return Tone(70f, 0.012f) // black and white film
            return Tone((Math.toDegrees(atan2(y[best], x[best]).toDouble()).toFloat() + 360f) % 360f, (chroma[best] / weight[best] * 0.75f).coerceIn(0.035f, 0.105f))
        }

        /** A steady tone for titles that have no picture. */
        fun of(text: String): Tone {
            var hash = 2166136261L.toInt()
            text.codePoints().forEach { hash = (hash xor it) * 16777619 }
            return Tone((hash.toUInt() % 360u).toFloat(), 0.062f)
        }

        /**
         * True when the part of a wide picture that the title would cover holds more of what
         * there is to see than the part beside it. Then the picture moves aside.
         */
        fun busyBehindText(picture: Bitmap): Boolean {
            val (w, h) = 96 to 54
            val small = Bitmap.createScaledBitmap(picture, w, h, true)
            val light = FloatArray(w * h)
            for (i in light.indices) small.getPixel(i % w, i / w).let { light[i] = sqrt(0.2126f * linear[Color.red(it)] + 0.7152f * linear[Color.green(it)] + 0.0722f * linear[Color.blue(it)]) }
            fun detail(from: Float, to: Float): Float {
                var sum = 0f
                var count = 0
                for (y in (h * 0.2f).toInt() until (h * 0.85f).toInt()) for (x in (w * from).toInt() until (w * to).toInt()) {
                    val here = light[y * w + x]
                    sum += kotlin.math.abs(here - light[y * w + x + 1]) + kotlin.math.abs(here - light[(y + 1) * w + x])
                    count++
                }
                return sum / count
            }
            val text = detail(0.18f, 0.54f)
            return text > 0.02f && text > detail(0.56f, 0.98f) * 0.72f
        }
    }
}
