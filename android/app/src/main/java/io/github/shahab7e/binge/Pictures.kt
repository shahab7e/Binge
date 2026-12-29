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
    private val dir = File(context.cacheDir, "pictures")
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

    private fun file(size: String, path: String): File {
        val file = File(dir, "$size/${path.trimStart('/').filter { it.isLetterOrDigit() || it in "._-" }}")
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
