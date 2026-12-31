package io.github.shahab7e.binge

import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView

class SettingsScreen(ui: MainActivity) : Screen(ui) {
    override val tab = "Settings"
    private val app = ui.app
    private val said = ui.label("", 13f, Look.WARN, lines = 6)
    private val places = ui.column()
    private val key = ui.label("", 13f, Look.SOFT, lines = 3)
    private val words = ui.label("", 13f, Look.SOFT, lines = 3)
    private val phone = runCatching { PhoneSetup { take(it) } }.getOrNull()
    private val folder = ui.field("\\\\192.168.1.20\\films")
    private val spoilers = ui.line(gap = 0)
    private val sizes = ui.line(gap = 0)
    private val rates = ui.line(gap = 0)
    private val tongues = ui.line(gap = 0)
    private val body = ui.column().apply { clipChildren = false; setPadding(dp(MainActivity.EDGE), dp(28), dp(MainActivity.EDGE), dp(60)) }

    override val view = ScrollView(ui).apply { isVerticalScrollBarEnabled = false; isFocusable = false; clipToPadding = false; addView(body) }
    override fun room() = ui.room(Tone.of("Settings"))
    override fun first(): View = folder
    override fun toTop(): Boolean { if (view.scrollY == 0) return false; view.smoothScrollTo(0, 0); folder.requestFocus(); return true }
    override fun close() { phone?.close() }

    /** A line across, the name of the section at the left, its contents beside it. */
    private fun section(name: String, vararg contents: View, gap: Number = 8) {
        body.put(View(ui).apply { setBackgroundColor(ink(11)) }, MATCH_PARENT, 2, gap = 18)
        body.put(LinearLayout(ui).apply {
            clipChildren = false
            addView(ui.label(name, 15.5f, face = Look.medium, lines = 2), LinearLayout.LayoutParams(dp(132), WRAP_CONTENT))
            addView(ui.column().apply {
                clipChildren = false
                contents.forEach { v -> if (v is LinearLayout || v is android.widget.EditText || v.isFocusable) flush(v, gap = gap) else put(v, MATCH_PARENT, gap = gap) }
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(18) })
        }, MATCH_PARENT, gap = 18)
    }

    init {
        body.put(ui.label("Settings", 28f, face = Look.bold))
        body.put(said.apply { visibility = View.GONE }, ui.dp(600), gap = 10)
        val away = App.behindVpn(ui)
        phone?.address?.let {
            val lines = ui.column(
                ui.label("Point its camera at the square, then enter your server and your keys there. The phone has to be on the same Wi-Fi.", 13f, Look.SOFT, lines = 3),
                ui.label("Or open  $it", 14.5f, Look.GILT, Look.medium),
                ui.label("Code  ${phone.code}", 14.5f, Look.INK, Look.medium).apply { contentDescription = "code ${phone.code} port ${phone.port}" }, gap = 8,
            )
            val code = ImageView(ui).apply { setImageBitmap(square("$it/#${phone.code}", ui.dp(118))); outlineProvider = Look.round(ui.dp(7).toFloat()); clipToOutline = true }
            section("With your phone", *listOfNotNull<View>(
                if (away) ui.label("A VPN is on. It can keep Binge away from your home network, so that neither your phone nor your server is reached. Turn it off, or leave Binge out of it in the settings of the VPN.", 13f, Look.WARN, lines = 4) else null,
                ui.line().apply { put(code, dp(118), dp(118)); put(lines, dp(360), gap = 18); setPadding(dp(GAP), 0, 0, 0) },
            ).toTypedArray())
        }
        val user = ui.field("User name")
        val password = ui.field("Password", secret = true)
        section(
            "Folders",
            ui.label("Films and series are recognised by their names. Your files are only read, never moved, renamed or changed.", 13f, Look.SOFT, lines = 2),
            places,
            ui.line().apply { put(folder, dp(214)); put(user, dp(150), gap = 0); put(password, dp(150), gap = 0) },
            ui.line(
                ui.button("Add this folder", Kind.PLAIN, R.drawable.i_folder_plus) { give(mapOf("folder" to folder.text.toString(), "user" to user.text.toString(), "password" to password.text.toString())) },
                ui.button("Films on a USB drive") { usb() },
                ui.button("Check for new videos") { app.refresh(); say("Checking your folders") }, gap = 0,
            ),
            gap = 5,
        )
        section("Series", spoilers, ui.label("Blurs the picture, name and summary of episodes you have not seen.", 12.5f, Look.SOFT, lines = 2), gap = 4)
        section("Picture", rates, ui.label("Smoother motion, but the screen goes dark for a moment when a film begins and when you leave it.", 12.5f, Look.SOFT, lines = 2), gap = 4)
        section("Subtitles", ui.label("The size of the letters", 13f, Look.SOFT), sizes, gap = 4)
        section("Find subtitles", *(listOf<View>(words, tongues) + SERVICES.map { (name, shown) -> keyLine(name, shown) }).toTypedArray(), gap = 4)
        section("Posters and details", key, keyLine("tmdb", "TMDB"), ui.label("This product uses the TMDB API but is not endorsed or certified by TMDB.", 11.5f, Look.SOFT), gap = 5)
        section("About", ui.label("Binge ${ui.packageManager.getPackageInfo(ui.packageName, 0).versionName}, free software under GPL-3.0. github.com/shahab7e/Binge", 13f, Look.SOFT, lines = 2),
            licenses())
        switches()
        refresh()
    }

    private fun licenses(): View = ui.button("Licenses") { ui.go(LicensesScreen(ui)) }

    private fun keyLine(name: String, shown: String): View {
        val typed = ui.field(if (name == "tmdb") "TMDB key or token" else "$shown key", secret = true)
        return ui.line().apply {
            put(typed, dp(270))
            put(ui.button("Save key") { give(mapOf(name to typed.text.toString())) }, gap = 0)
            put(ui.button("Remove", Kind.QUIET) { app.vault.write(name, ""); refresh() }, gap = 0)
        }
    }

    private fun switches() {
        spoilers.removeAllViews()
        spoilers.put(ui.button("Hide spoilers", if (ui.hideSpoilers) Kind.CHOSEN else Kind.PLAIN, if (ui.hideSpoilers) R.drawable.i_check else R.drawable.i_eye_off) { ui.hideSpoilers = !ui.hideSpoilers; switches(); spoilers.getChildAt(0).requestFocus() })
        rates.removeAllViews()
        rates.put(ui.button("Match the frame rate of films", if (app.filmRate) Kind.CHOSEN else Kind.PLAIN, if (app.filmRate) R.drawable.i_check else R.drawable.i_tv) { app.filmRate = !app.filmRate; switches(); rates.getChildAt(0).requestFocus() })
        tongues.removeAllViews()
        app.tongues.forEachIndexed { i, code ->
            val on = code in app.languages
            tongues.put(ui.button(java.util.Locale(code).getDisplayLanguage(java.util.Locale.ENGLISH), if (on) Kind.CHOSEN else Kind.QUIET) {
                // One has to remain, or nothing would ever be found.
                val new = if (on) app.languages - code else app.languages + code
                if (new.isNotEmpty()) { app.languages = new; switches(); tongues.getChildAt(i).requestFocus() }
            }, gap = 0)
        }
        sizes.removeAllViews()
        App.SIZES.forEachIndexed { i, (name, _) -> sizes.put(ui.button(name, if (i == app.letters) Kind.CHOSEN else Kind.QUIET) { app.letters = i; switches(); sizes.getChildAt(i).requestFocus() }, gap = 0) }
    }

    override fun refresh() {
        key.text = if (app.key("tmdb") != null) "A TMDB key is saved on this TV, encrypted." else "Posters, cast and summaries come from TMDB, with a free key of your own from themoviedb.org. Only titles and years are sent, never file paths."
        val have = SERVICES.filter { app.key(it.first) != null }.map { it.second }
        words.text = if (have.isEmpty()) "SubDL has subtitles in many languages. A free account at subdl.com gives you a key. OpenSubtitles is optional. The title, year and episode are sent, never the name of a file." else "Saved on this TV, encrypted: the key for ${have.joinToString(" and ")}."
        app.ask({ Core.list("sources") }) { list ->
            if (places.childCount == list.size && list.indices.all { places.getChildAt(it).tag == list[it].getLong("id") }) return@ask
            places.removeAllViews()
            list.forEach { s ->
                val id = s.getLong("id")
                places.put(ui.line(ui.label(SmbPath.shown(s.getString("path")), 14f, face = Look.medium).apply { setPadding(dp(GAP), 0, 0, 0) }, ui.button("Remove", Kind.QUIET, R.drawable.i_x) { app.ask({ Core.call("remove", "id" to id) }) { refresh(); ui.load(); folder.requestFocus() } }, gap = 8).apply { tag = id })
            }
        }
    }

    private fun say(text: String) { said.text = text; said.visibility = View.VISIBLE; view.smoothScrollTo(0, 0) }

    private fun give(fields: Map<String, String>) {
        say("One moment")
        Thread { val wrong = take(fields); ui.main.post { say(wrong); refresh() } }.start()
    }

    /** Tries what was entered before keeping it, and says how it went. */
    private fun take(fields: Map<String, String>): String {
        try {
            val folder = fields["folder"].orEmpty()
            val tmdb = fields["tmdb"].orEmpty()
            if (folder.isBlank() && tmdb.isBlank() && SERVICES.all { fields[it.first].isNullOrBlank() }) return "Not saved: nothing was entered"
            if (folder.isNotBlank()) {
                val path = SmbPath.from(folder)
                val at = SmbPath(path)
                if (at.host.isEmpty() || at.share.isEmpty()) return "Not saved: write the server and the folder, such as \\\\192.168.1.20\\films"
                val old = app.vault.read("smb:${at.host}")
                if (!fields["user"].isNullOrBlank()) app.smb.remember(at.host, fields["user"]!!, fields["password"].orEmpty())
                app.smb.forget(at.host)
                try { app.smb.list(path) } catch (e: Exception) { app.vault.write("smb:${at.host}", old.orEmpty()); throw e }
                wait { Core.call("add", "path" to path) }
            }
            var said = "Saved."
            if (tmdb.isNotBlank()) {
                val away = wait { Core.call("check", "key" to tmdb) }
                app.vault.write("tmdb", tmdb)
                if (away is String) said = "Saved, but TMDB cannot be reached from here now: $away.\nIf your network blocks TMDB, open Binge once with a VPN turned on, until it no longer says that it is fetching. It keeps all posters and details on this TV, so the VPN can go off again."
            }
            for ((name, shown) in SERVICES) {
                val key = fields[name]?.trim().orEmpty()
                if (key.isEmpty()) continue
                try { Core.call("subs_check", "service" to name, "key" to key) } catch (e: Core.Problem) {
                    if ("could not be reached" !in e.message.orEmpty()) throw Core.Problem("$shown: ${e.message}")
                    said += "\n${e.message}. The key is saved all the same."
                }
                app.vault.write(name, key)
            }
            ui.main.post { say(said); refresh(); ui.load(); app.refresh() }
            return said
        } catch (e: Exception) {
            val refused = generateSequence<Throwable>(e) { it.cause }.take(6).any { it is com.hierynomus.mssmb2.SMBApiException }
            return "Not saved: " + App.plain(e) + if (!refused && App.behindVpn(ui)) ". A VPN is on; turn it off or leave Binge out of it" else ""
        }
    }

    private fun wait(work: () -> Any?): Any? {
        val done = java.util.concurrent.ArrayBlockingQueue<Pair<Any?, String?>>(1)
        app.ask({ work() }, { done.add(null to it) }) { done.add(it to null) }
        val (answer, wrong) = done.poll(100, java.util.concurrent.TimeUnit.SECONDS) ?: throw java.io.IOException("no answer")
        if (wrong != null) throw java.io.IOException(wrong)
        return answer
    }

    fun answered(yes: Boolean) { if (yes) usb() else say("Binge may not read videos on this TV. Allow it in the settings of the TV, under Apps.") }
    private fun usb() {
        // The app's own folder on each drive tells where the drive is.
        val right = if (android.os.Build.VERSION.SDK_INT >= 33) android.Manifest.permission.READ_MEDIA_VIDEO else android.Manifest.permission.READ_EXTERNAL_STORAGE
        if (ui.checkSelfPermission(right) != android.content.pm.PackageManager.PERMISSION_GRANTED) return ui.requestPermissions(arrayOf(right), 1)
        val drives = ui.getExternalFilesDirs(null).drop(1).filterNotNull().map { it.path.substringBefore("/Android/") }
        if (drives.isEmpty()) return say("No USB drive was found")
        app.ask({ drives.forEach { Core.call("add", "path" to it) } }, { say(it) }) { say("Added"); refresh(); ui.load(); app.refresh() }
    }

    private companion object {
        val SERVICES = listOf("subdl" to "SubDL", "opensubtitles" to "OpenSubtitles")
    }
}
