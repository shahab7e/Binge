package io.github.shahab7e.binge

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.datasource.BaseDataSource
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.FileDataSource
import androidx.media3.datasource.TransferListener
import com.hierynomus.msdtyp.AccessMask
import com.hierynomus.msfscc.FileAttributes
import com.hierynomus.mssmb2.SMB2CreateDisposition
import com.hierynomus.mssmb2.SMB2ShareAccess
import com.hierynomus.smbj.SMBClient
import com.hierynomus.smbj.SmbConfig
import com.hierynomus.smbj.auth.AuthenticationContext
import com.hierynomus.smbj.share.DiskShare
import com.hierynomus.smbj.share.File
import java.io.IOException
import java.util.ArrayDeque
import java.util.EnumSet
import java.util.concurrent.Callable
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.TimeUnit

/** A folder on a server is written `/smb/server/share/folder`, so the library can treat it like any other path. */
class SmbPath(path: String) {
    private val parts = path.split('/').filter { it.isNotEmpty() }
    val host = parts.getOrElse(1) { "" }
    val share = parts.getOrElse(2) { "" }
    val inside = parts.drop(3).joinToString("\\")

    companion object {
        fun isSmb(path: String) = path.startsWith("/smb/")
        /** What a person types: `\\nas\films\new`, `smb://nas/films` or `nas/films`. */
        fun from(typed: String) = "/smb/" + typed.trim().removePrefix("smb://").replace('\\', '/').split('/').filter { it.isNotEmpty() }.joinToString("/")
        fun shown(path: String) = if (isSmb(path)) "\\\\" + path.removePrefix("/smb/").replace('/', '\\') else path
    }
}

class Smb(private val vault: Vault) {
    class Entry(val name: String, val folder: Boolean, val size: Long, val modified: Long)

    private val client = SMBClient(
        SmbConfig.builder().withMultiProtocolNegotiate(true).withBufferSize(CHUNK).withTransactTimeout(20, TimeUnit.SECONDS)
            .withTimeout(20, TimeUnit.SECONDS).withSoTimeout(0, TimeUnit.SECONDS).build(),
    )
    private val shares = HashMap<String, DiskShare>()

    fun remember(host: String, user: String, password: String) = vault.write("smb:$host", if (user.isBlank()) "" else "$user\n$password")

    /** One connection for each share, made anew when the server has gone away in between. */
    @Synchronized fun share(host: String, name: String): DiskShare {
        val key = "$host/$name"
        shares[key]?.let { if (it.isConnected) return it }
        shares.remove(key)
        val (user, password) = vault.read("smb:$host")?.split('\n', limit = 2) ?: listOf("", "")
        val (domain, plain) = if ('\\' in user) user.split('\\', limit = 2) else listOf("", user)
        val who = if (plain.isEmpty()) AuthenticationContext.guest() else AuthenticationContext(plain, password.toCharArray(), domain)
        val at = host.split(':')
        val connection = client.connect(at[0], at.getOrNull(1)?.toIntOrNull() ?: SMBClient.DEFAULT_PORT)
        val share = connection.authenticate(who).connectShare(name) as? DiskShare ?: throw IOException("$name is not a folder that is shared")
        shares[key] = share
        return share
    }

    @Synchronized fun forget(host: String) {
        shares.keys.filter { it.startsWith("$host/") }.forEach { key -> shares.remove(key)?.let { runCatching { it.treeConnect.session.connection.close(true) } } }
    }

    /** Runs `work`, and once more on a new connection if the old one turns out to be dead. */
    fun <T> on(path: SmbPath, work: (DiskShare) -> T): T = try {
        work(share(path.host, path.share))
    } catch (e: Exception) {
        if (e is com.hierynomus.mssmb2.SMBApiException) throw e
        forget(path.host)
        work(share(path.host, path.share))
    }

    fun list(path: String): List<Entry> {
        val at = SmbPath(path)
        return on(at) { share ->
            share.list(at.inside).filter { it.fileName != "." && it.fileName != ".." }.map {
                Entry(it.fileName, it.fileAttributes and FileAttributes.FILE_ATTRIBUTE_DIRECTORY.value != 0L, it.endOfFile, it.lastWriteTime.toEpochMillis() / 1000)
            }
        }
    }

    fun open(path: String): File {
        val at = SmbPath(path)
        return on(at) { it.openFile(at.inside, EnumSet.of(AccessMask.GENERIC_READ), null, SMB2ShareAccess.ALL, SMB2CreateDisposition.FILE_OPEN, null) }
    }

    fun bytes(path: String, limit: Int): ByteArray = open(path).use { file ->
        val size = file.fileInformation.standardInformation.endOfFile
        if (size > limit) throw IOException("the file is too large")
        ByteArray(size.toInt()).also { fill(file, it, 0, size.toInt()) }
    }

    companion object {
        const val CHUNK = 1 shl 20
        /** What has come from servers since the start, and how large the film is that was opened last. */
        val brought = java.util.concurrent.atomic.AtomicLong()
        @Volatile var film = 0L
        /** One answer may be shorter than what was asked for. */
        fun fill(file: File, into: ByteArray, at: Long, wanted: Int): Int {
            var got = 0
            while (got < wanted) {
                val n = file.read(into, at + got, got, wanted - got)
                if (n <= 0) break
                got += n
                brought.addAndGet(n.toLong())
            }
            return got
        }
        val readers = Executors.newFixedThreadPool(3) { Thread(it, "smb").apply { priority = Thread.MAX_PRIORITY - 2 } }
    }
}

/**
 * Reads a file from a server ahead of the player. Several parts are on their way at
 * the same time: with one after the other, the time a request travels, and not the
 * network, would decide how large a film may be.
 */
class SmbSource(private val smb: Smb) : BaseDataSource(true) {
    private class Part(val bytes: ByteArray, val length: Int)

    private var uri: Uri? = null
    private var file: File? = null
    private var left = 0L
    private var next = 0L // where the next part to ask for begins
    private var end = 0L
    private val coming = ArrayDeque<Future<Part>>()
    private val spare = ArrayDeque<ByteArray>()
    private var part: Part? = null
    private var at = 0

    override fun open(spec: DataSpec): Long {
        transferInitializing(spec)
        uri = spec.uri
        try {
            val open = smb.open(spec.uri.path!!)
            file = open
            end = open.fileInformation.standardInformation.endOfFile
            Smb.film = end
        } catch (e: Exception) {
            throw IOException(e)
        }
        if (spec.position > end) throw IOException("beyond the end of the file")
        left = if (spec.length == C.LENGTH_UNSET.toLong()) end - spec.position else minOf(spec.length, end - spec.position)
        end = spec.position + left
        next = spec.position
        transferStarted(spec)
        return left
    }

    private fun ask() {
        // The first part is small, so that a jump shows its picture soon.
        val ahead = if (part == null && next == end - left) 1 else AHEAD
        while (coming.size < ahead && next < end) {
            val length = minOf(if (part == null && coming.isEmpty()) FIRST else Smb.CHUNK, (end - next).toInt().takeIf { end - next < Int.MAX_VALUE } ?: Smb.CHUNK)
            val (from, open, bytes) = Triple(next, file!!, spare.poll() ?: ByteArray(Smb.CHUNK))
            coming.add(Smb.readers.submit(Callable { Part(bytes, Smb.fill(open, bytes, from, length)) }))
            next += length
        }
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (left == 0L) return C.RESULT_END_OF_INPUT
        var now = part
        if (now == null || at == now.length) {
            now?.let { spare.add(it.bytes) }
            ask()
            now = try { coming.poll()!!.get() } catch (e: ExecutionException) { throw IOException(e.cause) } catch (e: InterruptedException) { throw java.io.InterruptedIOException() }
            part = now
            at = 0
            if (now!!.length == 0) throw IOException("the server ended the file early")
            ask()
        }
        val n = minOf(length.toLong(), left, (now.length - at).toLong()).toInt()
        System.arraycopy(now.bytes, at, buffer, offset, n)
        at += n
        left -= n
        bytesTransferred(n)
        return n
    }

    override fun getUri() = uri
    override fun close() {
        val open = file
        file = null
        uri = null
        val waiting = coming.toList()
        coming.clear()
        part = null
        if (open != null) {
            transferEnded()
            // Closed behind the parts that are still on their way.
            Smb.readers.execute { waiting.forEach { runCatching { it.get() } }; runCatching { open.closeSilently() } }
        }
    }

    private companion object {
        const val AHEAD = 4
        const val FIRST = 256 * 1024
    }
}

/** Files on the TV and its USB drives go the usual way, all others through SMB. */
class Sources(private val smb: Smb) : DataSource.Factory {
    override fun createDataSource(): DataSource = object : DataSource {
        private val listeners = ArrayList<TransferListener>()
        private var inner: DataSource? = null
        override fun addTransferListener(listener: TransferListener) { listeners.add(listener) }
        override fun open(spec: DataSpec): Long {
            val source = if (SmbPath.isSmb(spec.uri.path ?: "")) SmbSource(smb) else FileDataSource()
            listeners.forEach(source::addTransferListener)
            inner = source
            return source.open(spec)
        }
        override fun read(buffer: ByteArray, offset: Int, length: Int) = inner!!.read(buffer, offset, length)
        override fun getUri() = inner?.uri
        override fun close() { inner?.close(); inner = null }
    }
}
