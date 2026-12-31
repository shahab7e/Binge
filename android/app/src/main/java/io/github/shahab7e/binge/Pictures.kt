package io.github.shahab7e.binge

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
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

    /** The large picture behind the top of a page, finished with its shades, and the tone of the room around it. */
    class Art(val picture: Bitmap, val tone: Tone)
    private val arts = object : LruCache<String, Art>((Runtime.getRuntime().maxMemory() / 16).toInt()) {
        override fun sizeOf(key: String, value: Art) = value.picture.allocationByteCount
    }

    /**
     * Everything that lies over the picture is drawn into it once, in the background: the shade
     * behind text and menu, the fade into the page, and the step aside when a face would be behind
     * the title. The screen then has one plain picture to show, which costs a weak TV nothing.
     */
    fun art(path: String?, title: String, tall: Boolean, done: (Art) -> Unit) {
        val key = "$tall${path ?: title}"
        arts.get(key)?.let { return done(it) }
        workers.execute {
            val art = runCatching {
                val source = path?.let { BitmapFactory.decodeFile(file("w1280", it).path) }
                val tone = source?.let(Tone::of) ?: Tone.of(title)
                Art(paint(source, tone, if (tall) TALL else HIGH), tone).also { arts.put(key, it) }
            }.getOrElse { Tone.of(title).let { t -> Art(paint(null, t, if (tall) TALL else HIGH), t) } }
            main.post { done(art) }
        }
    }

    private fun paint(source: Bitmap?, tone: Tone, high: Int): Bitmap {
        val (w, h) = WIDE.toFloat() to high.toFloat()
        val out = Bitmap.createBitmap(WIDE, high, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(out)
        val smooth = Paint(Paint.FILTER_BITMAP_FLAG or Paint.DITHER_FLAG)
        val ground = tone.ground
        fun shade(strength: Float) = Color.argb((strength * 255).toInt(), Color.red(ground), Color.green(ground), Color.blue(ground))
        fun cover(picture: Bitmap, left: Float, width: Float, x: Float, y: Float, grow: Float, paint: Paint) {
            val scale = maxOf(width / picture.width, h / picture.height) * grow
            val (pw, ph) = picture.width * scale to picture.height * scale
            canvas.save()
            canvas.clipRect(left, 0f, left + width, h)
            canvas.drawBitmap(picture, null, RectF(left + (width - pw) * x, (h - ph) * y, left + (width - pw) * x + pw, (h - ph) * y + ph), paint)
            canvas.restore()
        }
        fun wash(x0: Float, y0: Float, x1: Float, y1: Float, colors: IntArray, places: FloatArray) = canvas.drawPaint(Paint(Paint.DITHER_FLAG).apply { shader = LinearGradient(x0, y0, x1, y1, colors, places, Shader.TileMode.CLAMP) })
        canvas.drawColor(ground)
        if (source == null) {
            canvas.drawPaint(Paint(Paint.DITHER_FLAG).apply { shader = RadialGradient(w * 0.78f, h * 0.1f, w * 0.75f, tone.band3, ground, Shader.TileMode.CLAMP) })
        } else if (Tone.busyBehindText(source)) {
            // The same picture, soft, carries on under the menu when the sharp one moves aside.
            var soft = Bitmap.createScaledBitmap(Bitmap.createScaledBitmap(source, 160, 90, true), 32, 18, true)
            for (wide in intArrayOf(64, 128, 256, 512)) soft = Bitmap.createScaledBitmap(soft, wide, wide * 9 / 16, true)
            cover(soft, 0f, w, 0.5f, 0.22f, 1.12f, Paint(smooth).apply { colorFilter = android.graphics.LightingColorFilter(Color.rgb(184, 184, 184), 0) })
            val left = w * 0.27f
            canvas.saveLayer(left, 0f, w, h, null)
            cover(source, left, w - left, 0.3f, 0.22f, 1f, smooth)
            canvas.drawRect(left, 0f, w, h, Paint().apply {
                xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_IN)
                shader = LinearGradient(left, 0f, w, 0f, intArrayOf(0, 0x7F000000, Color.BLACK, Color.BLACK), floatArrayOf(0f, 0.13f, 0.3f, 1f), Shader.TileMode.CLAMP)
            })
            canvas.restore()
        } else cover(source, 0f, w, 0.5f, 0.22f, 1f, smooth)
        // Shade only where text and menu sit; the rest of the picture stays clean.
        wash(0f, 0f, 0f, w * 0.06f, intArrayOf(shade(0.46f), shade(0f)), floatArrayOf(0f, 1f))
        wash(0f, h, 0f, h * 0.54f, intArrayOf(shade(0.72f), shade(0f)), floatArrayOf(0f, 1f))
        wash(0f, 0f, w, 0f, intArrayOf(shade(0.84f), shade(0.7f), shade(0.46f), shade(0.22f), shade(0.07f), shade(0f), shade(0f)), floatArrayOf(0f, 0.18f, 0.36f, 0.52f, 0.66f, 0.8f, 1f))
        wash(0f, h * 0.52f, 0f, h, intArrayOf(shade(0f), shade(1f)), floatArrayOf(0f, 1f))
        return if (Build.VERSION.SDK_INT >= 26) out.copy(Bitmap.Config.HARDWARE, false)?.also { out.recycle() } ?: out else out
    }

    companion object {
        /** The picture for a screen of 960 × 540: 454 high on Home, 486 on the page of a title. */
        const val WIDE = 1280
        const val HIGH = 605
        const val TALL = 648
    }
}
