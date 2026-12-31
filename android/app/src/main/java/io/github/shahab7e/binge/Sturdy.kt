package io.github.shahab7e.binge

import android.net.Uri
import android.util.Log
import androidx.media3.common.C
import androidx.media3.common.ParserException
import androidx.media3.common.util.UnstableApi
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorInput
import androidx.media3.extractor.ExtractorOutput
import androidx.media3.extractor.ExtractorsFactory
import androidx.media3.extractor.PositionHolder
import androidx.media3.extractor.mkv.MatroskaExtractor
import androidx.media3.extractor.text.DefaultSubtitleParserFactory
import androidx.media3.extractor.text.SubtitleParser
import java.io.EOFException

/**
 * Plays MKV files with damaged places. Media3 stops at the first byte that makes no
 * sense. Here the reader looks for the beginning of the next cluster instead, as mpv
 * does in the desktop version: a moment is missing, and the film goes on.
 */
@androidx.annotation.OptIn(UnstableApi::class)
class SturdyMatroska(parser: SubtitleParser.Factory) : Extractor {
    private val inner = object : MatroskaExtractor(parser) {
        /** Where the cluster that is being read ends, or 0 between clusters. */
        var end = 0L
        var begun = false

        override fun getElementType(id: Int): Int {
            val type = super.getElementType(id)
            // An unknown element is skipped with the length it claims, which in a damaged place can be gigabytes.
            if (type == 0 && end > 0 && id !in HARMLESS) throw torn("unknown element")
            return type
        }

        override fun startMasterElement(id: Int, contentPosition: Long, contentSize: Long) {
            if (id == CLUSTER) {
                begun = true
                end = if (contentSize < 0 || contentSize > Long.MAX_VALUE - contentPosition) Long.MAX_VALUE else contentPosition + contentSize
            } else if (end > 0 && contentPosition + contentSize > end) throw torn("group")
            super.startMasterElement(id, contentPosition, contentSize)
        }

        override fun endMasterElement(id: Int) {
            if (id == CLUSTER) end = 0
            super.endMasterElement(id)
        }

        override fun binaryElement(id: Int, contentSize: Int, input: ExtractorInput) {
            if (contentSize < 0 || (end > 0 && input.position + contentSize > end)) throw torn("block")
            super.binaryElement(id, contentSize, input)
        }

        private fun torn(what: String) = ParserException.createForMalformedContainer("$what does not fit", null)
    }
    private var looking = false
    private var last = 0 // the last three bytes that were looked at
    private val bytes = ByteArray(1 shl 16)

    override fun sniff(input: ExtractorInput) = inner.sniff(input)
    override fun init(output: ExtractorOutput) = inner.init(output)
    override fun release() = inner.release()
    override fun getUnderlyingImplementation(): Extractor = inner
    override fun seek(position: Long, timeUs: Long) { looking = false; inner.end = 0; inner.seek(position, timeUs) }

    override fun read(input: ExtractorInput, seekPosition: PositionHolder): Int {
        if (looking) return look(input, seekPosition)
        try {
            return inner.read(input, seekPosition)
        } catch (e: EOFException) {
            if (!inner.begun) throw e
            return Extractor.RESULT_END_OF_INPUT
        } catch (e: ParserException) {
            tear(e, input)
        } catch (e: IllegalStateException) {
            tear(e, input)
        } catch (e: IllegalArgumentException) {
            tear(e, input)
        } catch (e: IndexOutOfBoundsException) {
            tear(e, input)
        }
        return Extractor.RESULT_CONTINUE
    }

    private fun tear(e: Exception, input: ExtractorInput) {
        // What is wrong before the film has begun is not a damaged place.
        if (!inner.begun) throw e
        Log.w(PlayerActivity.TAG, "damaged at ${input.position}: ${e.message}")
        looking = true
        last = 0
    }

    private fun look(input: ExtractorInput, seekPosition: PositionHolder): Int {
        val from = input.position
        val n = input.read(bytes, 0, bytes.size)
        if (n == C.RESULT_END_OF_INPUT) return Extractor.RESULT_END_OF_INPUT
        for (i in 0 until n) {
            last = (last shl 8) or (bytes[i].toInt() and 0xFF)
            if (last == CLUSTER) {
                val at = from + i - 3
                Log.i(PlayerActivity.TAG, "goes on at $at")
                seek(at, 0)
                seekPosition.position = at
                return Extractor.RESULT_SEEK
            }
        }
        return Extractor.RESULT_CONTINUE
    }

    private companion object {
        const val CLUSTER = 0x1F43B675
        /** Void, checksum, place and size of clusters, silent tracks, and rarely used parts of blocks. */
        val HARMLESS = setOf(0xEC, 0xBF, 0xA7, 0xAB, 0x5854, 0xFA, 0xFD, 0xA4, 0x8E, 0x75A2, 0xC8)
    }
}

/** The usual readers, with the sturdy one for MKV. */
@androidx.annotation.OptIn(UnstableApi::class)
class Readers : ExtractorsFactory {
    private val usual = DefaultExtractorsFactory()
    private var parser: SubtitleParser.Factory = DefaultSubtitleParserFactory()
    override fun setSubtitleParserFactory(subtitleParserFactory: SubtitleParser.Factory): ExtractorsFactory { parser = subtitleParserFactory; usual.setSubtitleParserFactory(subtitleParserFactory); return this }
    override fun createExtractors(): Array<Extractor> = mend(usual.createExtractors())
    override fun createExtractors(uri: Uri, responseHeaders: MutableMap<String, MutableList<String>>): Array<Extractor> = mend(usual.createExtractors(uri, responseHeaders))
    private fun mend(all: Array<Extractor>): Array<Extractor> = Array(all.size) { if (all[it] is MatroskaExtractor) SturdyMatroska(parser) else all[it] }
}
