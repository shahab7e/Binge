package io.github.shahab7e.binge

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.LruCache
import android.widget.ImageView
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.LinkedBlockingDeque
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit

/** Posters and backdrops from TMDB: fetched once, kept on the TV, held in graphics memory where Android allows it. */
class Pictures(context: Context) {
    // Not among the files Android may throw away: on some networks TMDB is out of reach most of the time.
    private val dir = File(context.filesDir, "pictures")
    init { File(context.cacheDir, "pictures").let { old -> if (old.isDirectory && !old.renameTo(dir)) old.deleteRecursively() } }
    private val main = Handler(Looper.getMainLooper())
    private val held = object : LruCache<String, Bitmap>((Runtime.getRuntime().maxMemory() / 6).toInt()) {
        override fun sizeOf(key: String, value: Bitmap) = value.allocationByteCount
    }

    /** The latest request comes first: what is on the screen now matters more than all that went past. */
    private class LastFirst : LinkedBlockingDeque<Runnable>() {
        override fun offer(e: Runnable) = offerFirst(e)
    }
    private val workers = ThreadPoolExecutor(4, 4, 5, TimeUnit.SECONDS, LastFirst()) { Thread(it, "pictures").apply { priority = Thread.MIN_PRIORITY + 1 } }

    fun show(path: String?, size: String, into: ImageView, fade: Boolean = false, done: (Boolean) -> Unit = {}) {
        val key = path?.let { "$size$it" }
        into.tag = key
        if (key == null) { into.setImageDrawable(null); return done(false) }
        held.get(key)?.let { into.setImageBitmap(it); return done(true) }
        if (!fade) into.setImageDrawable(null)
        workers.execute {
            if (into.tag != key) return@execute
            val picture = runCatching { load(size, path, key) }.getOrNull()
            main.post {
                if (into.tag != key) return@post
                if (picture == null) { into.setImageDrawable(null); return@post done(false) }
                into.setImageBitmap(picture)
                if (fade) { into.alpha = 0f; into.animate().alpha(1f).setDuration(260).start() }
                done(true)
            }
        }
    }

    private fun load(size: String, path: String, key: String): Bitmap? {
        held.get(key)?.let { return it }
        val options = BitmapFactory.Options().apply { inPreferredConfig = if (Build.VERSION.SDK_INT >= 26) Bitmap.Config.HARDWARE else Bitmap.Config.RGB_565 }
        return BitmapFactory.decodeFile(file(size, path).path, options)?.also { held.put(key, it) }
    }

    private fun place(size: String, path: String) = File(dir, "$size/${path.trimStart('/').filter { it.isLetterOrDigit() || it in "._-" }}")

    /** Fetches what is not here yet, so that everything is there when TMDB is not. Returns false once TMDB is out of reach. */
    fun fetch(wanted: List<Pair<String, String>>, step: (Int, Int) -> Unit): Boolean {
        val missing = wanted.distinct().filter { (size, path) -> place(size, path).length() == 0L }
        var failures = 0
        missing.forEachIndexed { i, (size, path) ->
            step(i, missing.size)
            try { file(size, path); failures = 0 } catch (_: java.io.FileNotFoundException) { failures = 0 } catch (_: java.io.IOException) { if (++failures == 3) return false }
        }
        return true
    }

    private fun file(size: String, path: String): File {
        val file = place(size, path)
        if (file.length() > 0) return file
        file.parentFile!!.mkdirs()
        val part = File(file.path + "." + Thread.currentThread().id)
        val http = URL("https://image.tmdb.org/t/p/$size$path").openConnection() as HttpURLConnection
        try {
            http.connectTimeout = 8000
            http.readTimeout = 20000
            http.inputStream.use { from -> part.outputStream().use { from.copyTo(it) } }
            part.renameTo(file)
        } finally {
            http.disconnect()
            part.delete()
        }
        return file
    }

    /** The lettering of a film as a picture. TMDB draws its SVG files as PNG when asked for a size. */
    fun logo(path: String): String = path.replace(Regex("\\.svg$"), ".png")
    fun lettering(path: String, done: (Bitmap?) -> Unit) {
        val key = "logo$path"
        held.get(key)?.let { return done(it) }
        workers.execute {
            val picture = runCatching {
                val plain = BitmapFactory.decodeFile(file("w500", logo(path)).path) ?: return@runCatching null
                (if (dark(plain)) white(plain) else plain).also { held.put(key, it) }
            }.getOrNull()
            main.post { done(picture) }
        }
    }

    /** Black letters would be lost on the dark page. Letters of one dark colour are shown in white. */
    private fun dark(logo: Bitmap): Boolean {
        val small = Bitmap.createScaledBitmap(logo, 80, 40, true)
        val seen = ArrayList<Float>()
        for (y in 0 until 40) for (x in 0 until 80) small.getPixel(x, y).let { if (Color.alpha(it) > 200) seen += (0.2126f * Color.red(it) + 0.7152f * Color.green(it) + 0.0722f * Color.blue(it)) / 255f }
        if (seen.size < 20) return false
        val mean = seen.average()
        return mean < 0.38 && kotlin.math.sqrt(seen.sumOf { (it - mean) * (it - mean) } / seen.size) < 0.1
    }
    private fun white(logo: Bitmap) = Bitmap.createBitmap(logo.width, logo.height, Bitmap.Config.ARGB_8888).also {
        android.graphics.Canvas(it).drawBitmap(logo, 0f, 0f, android.graphics.Paint().apply { colorFilter = android.graphics.PorterDuffColorFilter(Color.WHITE, android.graphics.PorterDuff.Mode.SRC_IN) })
    }

    private val tones = LruCache<String, Int>(400)

    /** A dark colour with the hue of the picture, for the room around it. */
    fun tone(path: String?, done: (Int) -> Unit) {
        path ?: return done(GROUND)
        tones.get(path)?.let { return done(it) }
        workers.execute {
            val tone = runCatching {
                val small = BitmapFactory.decodeFile(file("w92", path).path, BitmapFactory.Options().apply { inSampleSize = 4 })
                val hsv = FloatArray(3)
                val weight = FloatArray(24)
                for (y in 0 until small.height) for (x in 0 until small.width) {
                    Color.colorToHSV(small.getPixel(x, y), hsv)
                    weight[(hsv[0] / 15f).toInt().coerceIn(0, 23)] += hsv[1] * hsv[1] * hsv[2]
                }
                val best = weight.indices.maxBy { weight[it] }
                val vivid = (weight[best] / (small.width * small.height) * 6f).coerceIn(0.12f, 0.62f)
                Color.HSVToColor(floatArrayOf(best * 15f + 7f, vivid, 0.11f))
            }.getOrDefault(GROUND)
            tones.put(path, tone)
            main.post { done(tone) }
        }
    }

    companion object { val GROUND = Color.rgb(11, 13, 20) }
}
