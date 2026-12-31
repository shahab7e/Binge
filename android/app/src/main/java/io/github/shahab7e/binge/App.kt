package io.github.shahab7e.binge

import android.content.Context
import android.os.Handler
import android.os.Looper
import org.json.JSONArray
import java.io.File
import java.util.concurrent.Executors

/** What the screens share. Made when first needed, so that opening a video waits for as little as possible. */
class App private constructor(val context: Context) {
    val vault = Vault(context)
    val smb = Smb(vault)
    val pictures by lazy { Pictures(context) }

    /** Everything about the library happens here, one thing after the other. */
    private val worker = Executors.newSingleThreadExecutor { Thread(it, "library") }
    private val scanner = Executors.newSingleThreadExecutor { Thread(it, "scanner").apply { priority = Thread.MIN_PRIORITY } }
    private val main = Handler(Looper.getMainLooper())
    private var opened = false

    fun <T> ask(work: () -> T, failed: (String) -> Unit = {}, done: (T) -> Unit) = worker.execute {
        try {
            open()
            val answer = work()
            main.post { done(answer) }
        } catch (e: Exception) {
            main.post { failed(plain(e)) }
        }
    }

    /** For questions to other servers, which must not hold up the library. */
    private val aside = Executors.newCachedThreadPool { Thread(it, "aside") }
    fun <T> askAside(work: () -> T, failed: (String) -> Unit, done: (T) -> Unit) = aside.execute {
        try {
            open()
            val answer = work()
            main.post { done(answer) }
        } catch (e: Exception) {
            main.post { failed(plain(e)) }
        }
    }

    /** Subtitles are wanted in the language of the TV first, then in English. */
    val language: String = java.util.Locale.getDefault().language.let { if (it == "iw") "he" else it }
    var languages: List<String>
        get() = prefs.getString("languages", null)?.split(',')?.filter { it.isNotEmpty() }?.takeIf { it.isNotEmpty() } ?: listOf(language, "en").distinct()
        set(value) = prefs.edit().putString("languages", value.joinToString(",")).apply()
    /** Those one can choose from, with the one of the TV first. */
    val tongues = (listOf(language) + listOf("fa", "en", "ar", "tr", "de", "fr", "es")).distinct()
    private val prefs = context.getSharedPreferences("look", Context.MODE_PRIVATE)
    /** Whether the screen may change its rate for a film although it goes dark for that. */
    var filmRate: Boolean
        get() = prefs.getBoolean("film rate", false)
        set(value) = prefs.edit().putBoolean("film rate", value).apply()
    var letters: Int
        get() = prefs.getInt("letters", 1).coerceIn(SIZES.indices)
        set(value) = prefs.edit().putInt("letters", value).apply()
    fun key(name: String) = vault.read(name)?.takeIf { it.isNotBlank() }

    @Synchronized private fun open() {
        if (opened) return
        Core.call("open", "dir" to File(context.filesDir, "library").path)
        opened = true
    }

    // ------------------------------------------------------------ looking for videos
    var status: String? = null
        private set
    var problems: List<String> = emptyList()
        private set
    /** Called on the main thread whenever there may be something new to show. */
    val watchers = LinkedHashSet<() -> Unit>()
    @Volatile private var looking = false
    @Volatile private var again = false

    private fun tell(text: String?) = main.post { status = text; watchers.toList().forEach { it() } }

    fun refresh() {
        if (looking) { again = true; return }
        looking = true
        scanner.execute {
            do {
                again = false
                val wrong = ArrayList<String>()
                try {
                    open()
                    for (source in Core.list("sources")) {
                        val path = source.getString("path")
                        tell("Checking ${SmbPath.shown(path)}")
                        try { scan(source.getLong("id"), path) } catch (e: Exception) { wrong += "${SmbPath.shown(path)}: ${plain(e)}" }
                    }
                    tell("Finding posters")
                    vault.read("tmdb")?.takeIf { it.isNotBlank() }?.let { key ->
                        waiting = true
                        enrich(key)
                        waiting = !keepPictures()
                    }
                } catch (e: Exception) {
                    wrong += plain(e)
                }
                main.post { problems = wrong }
            } while (again)
            looking = false
            tell(null)
        }
    }

    /** Details or pictures are still missing, because TMDB could not be reached. */
    @Volatile var waiting = false
        private set

    /** Another network, or a VPN that was turned on, may lead to TMDB. */
    private val newNetwork = Runnable { if (waiting) refresh() }
    fun follow() {
        if (android.os.Build.VERSION.SDK_INT < 24) return
        val net = context.getSystemService(Context.CONNECTIVITY_SERVICE) as android.net.ConnectivityManager
        runCatching {
            net.registerDefaultNetworkCallback(object : android.net.ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: android.net.Network) { main.removeCallbacks(newNetwork); main.postDelayed(newNetwork, 4000) }
            })
        }
    }

    private fun keepPictures(): Boolean {
        val wanted = ArrayList<Pair<String, String>>()
        for (card in Core.list("cards").map(::Card)) {
            card.poster?.let { wanted += "w342" to it }
            card.backdrop?.let { wanted += "w300" to it; wanted += "w1280" to it }
            card.logo?.let { wanted += "w500" to pictures.logo(it) }
            val more = Core.call("details", "id" to card.id) as? org.json.JSONObject ?: continue
            more.optJSONArray("people").objects().take(12).mapNotNull { it.text("photo") }.forEach { wanted += "w185" to it }
            if (card.show) more.optJSONArray("files").objects().mapNotNull { it.text("still") }.forEach { wanted += "w300" to it }
        }
        return pictures.fetch(wanted) { done, all -> if (done % 5 == 0) tell("Fetching pictures, $done of $all") }
    }

    private fun enrich(key: String) {
        val watch = Thread {
            try {
                while (true) {
                    Thread.sleep(2500)
                    val s = Core.call("status") as org.json.JSONObject
                    if (s.getInt("total") > 0) tell("Finding posters, ${s.getInt("done")} of ${s.getInt("total")}")
                }
            } catch (_: InterruptedException) {}
        }.apply { start() }
        try { Core.call("enrich", "key" to key) } finally { watch.interrupt() }
    }

    private fun scan(id: Long, root: String) {
        val files = JSONArray()
        val unreadable = JSONArray()
        val waiting = ArrayDeque(listOf(root))
        while (waiting.isNotEmpty()) {
            val dir = waiting.removeLast()
            val entries = try { list(dir) } catch (e: Exception) {
                if (dir == root) throw e
                unreadable.put(dir)
                continue
            }
            for (entry in entries) {
                val path = "$dir/${entry.name}"
                if (!entry.folder) files.put(JSONArray().put(path).put(entry.size).put(entry.modified))
                else if (!hidden(entry.name)) waiting.add(path)
            }
        }
        Core.call("absorb", "id" to id, "files" to files, "unreadable" to unreadable)
    }

    fun list(dir: String): List<Smb.Entry> = if (SmbPath.isSmb(dir)) smb.list(dir) else {
        val found = File(dir).listFiles() ?: throw java.io.IOException("this folder cannot be read")
        found.map { Smb.Entry(it.name, it.isDirectory, it.length(), it.lastModified() / 1000) }
    }

    /** Recycle bins and the thumbnails of a NAS. */
    private fun hidden(name: String): Boolean {
        val n = name.lowercase()
        return (n.startsWith(".") && n.getOrElse(1) { '.' }.isLetterOrDigit()) || n.startsWith("\$recycle") || n in setOf("#recycle", "@eadir", "@recycle", "#snapshot", "system volume information", "lost+found")
    }

    companion object {
        @Volatile private var one: App? = null
        fun of(context: Context): App = one ?: synchronized(this) { one ?: App(context.applicationContext).also { one = it } }

        /** The letters of subtitles, as a part of the height of the screen. */
        val SIZES = listOf("Small" to 0.047f, "Medium" to 0.058f, "Large" to 0.071f, "Very large" to 0.088f)

        /** A VPN takes the home network away from the apps it covers: no server answers, and no phone reaches the TV. */
        fun behindVpn(context: Context): Boolean = runCatching {
            val net = context.getSystemService(Context.CONNECTIVITY_SERVICE) as android.net.ConnectivityManager
            net.getNetworkCapabilities(net.activeNetwork)?.hasTransport(android.net.NetworkCapabilities.TRANSPORT_VPN) == true
        }.getOrDefault(false)

        /** What went wrong, for a person. */
        fun plain(e: Throwable): String {
            val all = generateSequence(e) { it.cause }.take(6).toList()
            val smb = all.filterIsInstance<com.hierynomus.mssmb2.SMBApiException>().firstOrNull()
            return when {
                smb != null -> when (smb.status.name) {
                    "STATUS_LOGON_FAILURE", "STATUS_ACCESS_DENIED", "STATUS_WRONG_PASSWORD" -> "the server refused this user name or password"
                    "STATUS_ACCOUNT_DISABLED", "STATUS_ACCOUNT_RESTRICTION", "STATUS_LOGON_TYPE_NOT_GRANTED" -> "the server wants a user name and a password; for a PC, those of your Windows account"
                    "STATUS_PASSWORD_EXPIRED", "STATUS_PASSWORD_MUST_CHANGE", "STATUS_ACCOUNT_LOCKED_OUT" -> "the server has locked this user name"
                    "STATUS_BAD_NETWORK_NAME" -> "the server has no shared folder of this name"
                    "STATUS_OBJECT_NAME_NOT_FOUND", "STATUS_OBJECT_PATH_NOT_FOUND" -> "it is not there any more"
                    else -> "the server answered ${smb.status.name}"
                }
                all.any { it is java.net.UnknownHostException } -> "no server of this name was found; try its number, such as 192.168.1.20"
                all.any { it is java.net.ConnectException || it is java.net.SocketTimeoutException || it is java.net.NoRouteToHostException || it is java.util.concurrent.TimeoutException } -> "the server does not answer"
                else -> all.last().message ?: all.last().javaClass.simpleName
            }
        }
    }
}
