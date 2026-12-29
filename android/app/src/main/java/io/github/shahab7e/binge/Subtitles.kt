package io.github.shahab7e.binge

import android.content.Context
import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import java.io.File
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset

/** Subtitle files that lie next to a video. */
object Subtitles {
    private val TYPES = mapOf("srt" to MimeTypes.APPLICATION_SUBRIP, "ass" to MimeTypes.TEXT_SSA, "ssa" to MimeTypes.TEXT_SSA, "vtt" to MimeTypes.TEXT_VTT)
    private val LANGUAGES = mapOf("fa" to "fa", "per" to "fa", "fas" to "fa", "farsi" to "fa", "persian" to "fa", "en" to "en", "eng" to "en", "english" to "en", "ar" to "ar", "ara" to "ar", "de" to "de", "ger" to "de", "fr" to "fr", "fre" to "fr", "es" to "es", "spa" to "es", "tr" to "tr", "tur" to "tr")

    fun beside(app: App, video: String): List<MediaItem.SubtitleConfiguration> {
        val folder = video.substringBeforeLast('/')
        val stem = video.substringAfterLast('/').substringBeforeLast('.').lowercase()
        val entries = app.list(folder)
        val inside = entries.filter { it.folder && it.name.lowercase() in setOf("subs", "subtitles") }.flatMap { d -> runCatching { app.list("$folder/${d.name}").map { "${d.name}/${it.name}" to it } }.getOrDefault(emptyList()) }
        val files = (entries.map { it.name to it } + inside).filter { (_, e) -> !e.folder && e.name.substringAfterLast('.').lowercase() in TYPES && e.name.lowercase().startsWith(stem) && e.size < 8_000_000 }
        val dir = File(app.context.cacheDir, "subtitles").apply { deleteRecursively(); mkdirs() }
        return files.take(12).mapNotNull { (name, entry) ->
            runCatching {
                val path = "$folder/$name"
                val raw = if (SmbPath.isSmb(path)) app.smb.bytes(path, 8_000_000) else File(path).readBytes()
                val extension = entry.name.substringAfterLast('.').lowercase()
                val copy = File(dir, "${name.hashCode()}.$extension").apply { writeText(read(raw)) }
                val tag = entry.name.lowercase().removeSuffix(".$extension").removePrefix(stem).trim('.', '-', '_', ' ', '[', ']')
                val language = tag.split('.', '-', '_', ' ').firstNotNullOfOrNull { LANGUAGES[it] }
                MediaItem.SubtitleConfiguration.Builder(Uri.fromFile(copy)).setMimeType(TYPES[extension]).setLanguage(language)
                    .setLabel(tag.ifEmpty { "Beside the video" }).setSelectionFlags(if (language == "fa" || files.size == 1) C.SELECTION_FLAG_DEFAULT else 0).build()
            }.getOrNull()
        }
    }

    /** UTF-8 or UTF-16 if it is that, else Windows-1256, the encoding of older Persian subtitles. */
    fun read(raw: ByteArray): String {
        val two = raw.take(2).map { it.toInt() and 0xFF }
        if (two == listOf(0xFF, 0xFE)) return String(raw, Charsets.UTF_16LE).removePrefix("\uFEFF")
        if (two == listOf(0xFE, 0xFF)) return String(raw, Charsets.UTF_16BE).removePrefix("\uFEFF")
        return try {
            Charsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(raw)).toString().removePrefix("\uFEFF")
        } catch (_: CharacterCodingException) {
            String(raw, Charset.forName("windows-1256")).replace('ي', 'ی').replace('ك', 'ک')
        }
    }
}
