package io.github.shahab7e.binge

import java.net.Inet4Address
import java.net.NetworkInterface
import java.net.ServerSocket
import java.net.Socket
import java.net.URLDecoder
import java.security.SecureRandom

/**
 * Typing a key of 32 letters with a remote control is no fun. While Settings is open,
 * a small page on the home network takes it from a phone or a PC. It answers only to
 * the code on the TV, never shows what is saved, and closes together with Settings.
 */
class PhoneSetup(private val given: (Map<String, String>) -> String) {
    private val door = ServerSocket(0, 8)
    val code: String = "%06d".format(java.util.Locale.US, SecureRandom().nextInt(1_000_000))
    val address: String? = home()?.let { "http://$it:${door.localPort}" }
    val port get() = door.localPort
    /** The address with the code behind "#", a part that browsers keep to themselves. */
    fun square(size: Int): android.graphics.Bitmap? = address?.let {
        val bits = com.google.zxing.qrcode.QRCodeWriter().encode("$it/#$code", com.google.zxing.BarcodeFormat.QR_CODE, size, size, mapOf(com.google.zxing.EncodeHintType.MARGIN to 2))
        val dots = IntArray(bits.width * bits.height) { i -> if (bits[i % bits.width, i / bits.width]) android.graphics.Color.BLACK else android.graphics.Color.WHITE }
        android.graphics.Bitmap.createBitmap(dots, bits.width, bits.height, android.graphics.Bitmap.Config.RGB_565)
    }
    private var wrong = 0

    init {
        Thread({
            while (!door.isClosed) runCatching { door.accept().use { it.soTimeout = 8000; serve(it) } }
        }, "phone setup").apply { isDaemon = true }.start()
    }

    fun close() = runCatching { door.close() }

    private fun serve(socket: Socket) {
        val from = socket.getInputStream().buffered()
        fun line(): String { val b = StringBuilder(); while (b.length < 4000) { val c = from.read(); if (c < 0 || c == '\n'.code) break; if (c != '\r'.code) b.append(c.toChar()) }; return b.toString() }
        val first = line()
        var length = 0
        while (true) { val l = line(); if (l.isEmpty()) break; if (l.startsWith("content-length:", true)) length = l.substringAfter(':').trim().toIntOrNull() ?: 0 }
        var said: String? = null
        if (first.startsWith("POST ")) {
            if (length !in 1..20_000) return
            val body = ByteArray(length)
            var got = 0
            while (got < length) { val n = from.read(body, got, length - got); if (n < 0) return; got += n }
            val fields = String(body).split('&').associate { URLDecoder.decode(it.substringBefore('='), "UTF-8") to URLDecoder.decode(it.substringAfter('=', ""), "UTF-8").trim() }
            said = when {
                wrong >= 5 -> "Too many wrong codes. Open Settings on the TV again."
                fields["code"].orEmpty().map { if (it.isDigit()) Character.digit(it, 10).digitToChar() else it }.joinToString("") != code -> { wrong++; "This is not the code on the TV." }
                else -> given(fields)
            }
        }
        val page = PAGE.replace("<!--SAID-->", said?.let { "<p class=said>${it.replace("&", "&amp;").replace("<", "&lt;")}</p>" } ?: "").toByteArray()
        socket.getOutputStream().apply {
            write("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: ${page.size}\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n".toByteArray())
            write(page)
            flush()
        }
    }

    private fun home(): String? = runCatching {
        NetworkInterface.getNetworkInterfaces().toList().filter { it.isUp && !it.isLoopback }.sortedBy { if (it.name.startsWith("eth") || it.name.startsWith("wlan")) 0 else 1 }
            .flatMap { it.inetAddresses.toList() }.filterIsInstance<Inet4Address>().firstOrNull { it.isSiteLocalAddress }?.hostAddress
    }.getOrNull()

    private companion object {
        const val PAGE = """<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>Binge on your TV</title>
<style>body{margin:0 auto;padding:28px 20px 60px;max-width:440px;background:#0b0d14;color:#f8f8fa;font:16px/1.5 system-ui,sans-serif}h1{font-size:24px;margin:0 0 6px}h2{font-size:17px;margin:30px 0 4px}p{color:#b9bdca;margin:4px 0 12px}label{display:block;margin:12px 0 4px}input{box-sizing:border-box;width:100%;padding:12px 14px;border:1px solid #333847;border-radius:11px;background:#161922;color:inherit;font:inherit}button{width:100%;margin-top:24px;padding:14px;border:0;border-radius:12px;background:#f4eedc;color:#1e1b12;font:600 16px system-ui}.said{padding:12px 14px;border-radius:11px;background:#262b38;color:#f8f8fa}a{color:#e8cb88}</style>
<h1>Binge on your TV</h1><p>What you enter goes straight to the TV over your home network.</p><!--SAID-->
<form method=post autocomplete=off><label>Code shown on the TV</label><input name=code inputmode=numeric required maxlength=6>
<h2>A folder on your PC or NAS</h2><label>Folder</label><input name=folder placeholder="\\192.168.1.20\films" autocapitalize=off><label>User name</label><input name=user autocapitalize=off><label>Password</label><input name=password type=password>
<h2>Posters</h2><p>A free TMDB key, from <a href="https://www.themoviedb.org/settings/api">themoviedb.org</a>.</p><label>TMDB key or token</label><input name=tmdb type=password autocapitalize=off>
<h2>Subtitles</h2><p>A free key from <a href="https://subdl.com">subdl.com</a> finds subtitles in many languages. OpenSubtitles is optional.</p><label>SubDL key</label><input name=subdl type=password autocapitalize=off><label>OpenSubtitles key</label><input name=opensubtitles type=password autocapitalize=off>
<button>Send to the TV</button></form><script>var c=location.hash.slice(1);if(/^[0-9]{6}${'$'}/.test(c))document.querySelector("[name=code]").value=c</script></html>"""
    }
}
