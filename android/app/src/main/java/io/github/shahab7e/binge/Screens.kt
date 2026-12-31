package io.github.shahab7e.binge

import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import java.text.Normalizer

/** For searching: accents, case, the two forms of Persian ی and ک, and the script of the digits make no difference. */
fun folded(text: String): String = Normalizer.normalize(text, Normalizer.Form.NFD).replace(Regex("\\p{M}"), "").replace('ي', 'ی').replace('ك', 'ک')
    .map { if (it in '۰'..'۹') '0' + (it - '۰') else if (it in '٠'..'٩') '0' + (it - '٠') else it }.joinToString("").lowercase()

/** "2017  2h 44m  Drama  [4K] [HDR]" */
fun LinearLayout.facts(words: List<String?>, tags: List<String?>) = apply {
    removeAllViews()
    words.filterNotNull().forEach { put(context.label(it, 13f), gap = 9) }
    tags.filterNotNull().forEach { put(context.chip(it), gap = 9) }
}

// ------------------------------------------------------------------ Home
/** Things in progress lead, with the picture of the one that is chosen. A new library leads with what arrived last. */
class HomeScreen(ui: MainActivity) : Screen(ui) {
    override val tab = "Home"
    /** Set before a film is played: Home begins at its top again afterwards, with what was just watched. */
    var again = false
    private var at = 0
    private var going = emptyList<Pair<Card, Going>>()
    private var lead: Pair<Card, Going?>? = null
    private var seen: Any? = null

    private val name = NameView(ui, 40f, 240, 78)
    private val episode = ui.label("", 14.5f, face = Look.medium)
    private val facts = ui.line()
    private val about = ui.label("", 13f, Look.INK, lines = 3).apply { setLineSpacing(ui.dp(3.5f).toFloat(), 1f); alpha = 0.9f }
    private val main = ui.button("Resume", Kind.MAIN, R.drawable.i_play_full) { lead?.let { (card, going) -> if (going != null) ui.play(card, going.path) else ui.go(TitleScreen(ui, card)) } }
    private val more = ui.iconButton(R.drawable.i_info, "Details", side = 34) { lead?.let { ui.go(TitleScreen(ui, it.first)) } }
    private val rest = ui.label("", 13f, Look.SOFT)
    private val hero = ui.column().apply {
        layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(400))
        gravity = Gravity.BOTTOM
        clipChildren = false
        setPadding(dp(MainActivity.EDGE), dp(40), dp(MainActivity.EDGE), dp(12))
        put(name, dp(400))
        put(episode, gap = 9)
        put(facts, gap = 9)
        put(about, dp(330), gap = 8)
        flush(ui.line(main, more, rest, gap = 3), gap = 10)
        (rest.layoutParams as LinearLayout.LayoutParams).marginStart = dp(8)
    }
    private val rows = Shelves(ui, this, hero).apply { reached = { pause(it) } }
    private val empty = ui.column()
    override val view = FrameLayout(ui).apply {
        clipChildren = false
        addView(rows, MATCH_PARENT, MATCH_PARENT)
        addView(empty.apply { visibility = View.GONE; gravity = Gravity.START }, FrameLayout.LayoutParams(dp(480), WRAP_CONTENT, Gravity.CENTER_VERTICAL).apply { marginStart = dp(MainActivity.EDGE) })
    }

    override fun room() { lead?.let { ui.room(it.first, tall = false) } ?: ui.room(Tone.NONE) }
    override fun first() = if (empty.visibility == View.VISIBLE) empty.getFocusables(View.FOCUS_DOWN).firstOrNull() else if (going.isNotEmpty()) rows.first() else main
    override fun toTop(): Boolean {
        if (scrolled == 0) return false
        rows.toTop()
        focus = null
        view.post { first()?.requestFocus() }
        return true
    }

    /** The picture follows the focus only after a short rest, not on the way past. */
    private var waiting: Runnable? = null
    private fun pause(index: Int) {
        waiting?.let(view::removeCallbacks)
        if (index == at) return
        waiting = Runnable { at = index; follow() }.also { view.postDelayed(it, 160) }
    }

    private fun follow() {
        val recent = ui.titles.take(24)
        lead = going.getOrNull(at.coerceAtMost(going.size - 1)) ?: (recent.firstOrNull { it.backdrop != null } ?: recent.firstOrNull())?.let { it to null }
        val (card, going) = lead ?: return
        name.show(card.title, card.logo)
        episode.text = going?.code?.let { code -> listOfNotNull(code, going.name?.takeIf { !ui.veiled(false, going.position) }).joinToString("   ") }
        episode.visibility = if (episode.text.isNullOrEmpty()) View.GONE else View.VISIBLE
        facts.facts(listOf(card.year?.toString(), card.runtime?.let(::length)) + card.genres.take(2), listOf(card.resolution, card.hdr))
        about.text = card.overview
        about.visibility = if (card.overview == null) View.GONE else View.VISIBLE
        main.text = if (going == null) "Details" else if (going.position > 0) "Resume" else "Play"
        main.setCompoundDrawables(ui.icon(if (going == null) R.drawable.i_info else R.drawable.i_play_full, 14, Look.ON_PAPER), null, null, null)
        more.visibility = if (going == null) View.GONE else View.VISIBLE
        rest.text = going?.left
        if (ui.showing(this)) room()
    }

    override fun refresh() {
        if (ui.places < 0) return
        val none = ui.places == 0 || (ui.titles.isEmpty() && ui.others.isEmpty())
        empty.visibility = if (none) View.VISIBLE else View.GONE
        rows.visibility = if (none) View.GONE else View.VISIBLE
        if (none) return hello()
        going = ui.going.mapNotNull { g -> ui.cards[g.id]?.takeIf { !it.other }?.let { it to g } }.take(14)
        if (again) { again = false; at = 0; focus = null; rows.toTop() }
        follow()
        val shelves = ArrayList<Shelf>()
        if (going.isNotEmpty()) shelves += Shelf("Continue watching", going = going)
        if (ui.titles.isNotEmpty()) shelves += Shelf("Recently added", cards = ui.titles.take(24))
        ui.titles.flatMap { c -> c.genres.map { it to c } }.groupBy({ it.first }, { it.second }).filter { it.value.size > 3 }.entries.sortedByDescending { it.value.size }.take(6)
            .forEach { (genre, of) -> shelves += Shelf(genre, cards = of.take(24), more = { ui.go(BrowseScreen(ui, genre, null) { genre in it.genres }) }) }
        if (ui.titles.isEmpty()) shelves += Shelf("Other videos", cards = ui.others.take(24))
        rows.set(shelves)
        ui.ready(this)
    }

    private fun hello() {
        val now = ui.places == 0
        if (seen == now && empty.childCount > 0) return
        seen = now
        empty.removeAllViews()
        empty.put(ui.label(if (now) "Show Binge where your videos are" else "Looking through your folders", 34f, face = Look.bold, lines = 3))
        empty.put(ui.label(if (now) "Add a shared folder of your PC or NAS, or a USB drive. Files are only read, never moved or renamed." else "Films are recognised by a year in their name, series by their episodes. This takes a moment.", 14f, Look.SOFT, lines = 3).apply { setLineSpacing(ui.dp(3).toFloat(), 1f) }, gap = 12)
        if (now) empty.flush(ui.button("Add a folder", Kind.MAIN, R.drawable.i_folder_plus) { ui.top("Settings") }, gap = 16)
        ui.ready(this)
    }
}

// ------------------------------------------------------------------ Films, Series and genres
class BrowseScreen(ui: MainActivity, private val heading: String, override val tab: String?, private val belongs: (Card) -> Boolean) : Screen(ui) {
    private class Kept(var sort: Int = 0, var genre: String? = null, var only: Int = 0)
    private val kept = saved.getOrPut(heading) { Kept() }
    private val count = ui.label("", 13f, Look.SOFT)
    private val tools = ui.line(gap = 0)
    private val note = ui.label("", 14f, Look.SOFT, lines = 3)
    private val header = ui.column().apply {
        clipChildren = false
        put(ui.line().apply {
            clipChildren = false
            put(ui.label(heading, 28f, face = Look.bold).apply { setPadding(dp(GAP), 0, 0, 0) })
            put(count.apply { setPadding(0, dp(9), 0, 0) }, gap = 9)
            addView(View(ui), LinearLayout.LayoutParams(0, 0, 1f))
            put(tools)
        }, MATCH_PARENT)
        put(note.apply { setPadding(dp(GAP), dp(14), 0, 0) })
        setPadding(0, 0, dp(12 - GAP), dp(4))
    }
    private val wall = Wall(ui, this, header)
    override val view = wall
    private var tone = Tone.of(heading)

    override fun room() = ui.room(tone)
    override fun first(): View? = wall.layoutManager?.findViewByPosition(1)
    override fun toTop(): Boolean { if (scrolled == 0) return false; wall.scrollToPosition(0); return true }

    override fun refresh() {
        val pool = (if (tab == "Other videos") ui.others else ui.titles).filter(belongs)
        val unknown = pool.count { !it.known }
        val shown = pool.filter { (kept.genre == null || kept.genre in it.genres) && when (kept.only) { 1 -> it.unwatched > 0; 2 -> !it.known; else -> true } }.let { list ->
            when (kept.sort) {
                1 -> list.sortedWith(compareBy(java.text.Collator.getInstance(java.util.Locale.ENGLISH)) { it.title })
                2 -> list.sortedByDescending { it.year ?: 0 }
                3 -> list.sortedByDescending { it.rating ?: 0.0 }
                else -> list.sortedByDescending { it.added }
            }
        }
        count.text = if (shown.size == pool.size) "${pool.size}" else "${shown.size} of ${pool.size}"
        note.visibility = if (shown.isEmpty()) View.VISIBLE else View.GONE
        note.text = if (pool.isNotEmpty()) "Nothing here fits these filters." else if (tab == "Series") "No series yet. Episodes are recognised by names such as “Tide House S01E02”." else "No films yet. Add a folder in Settings."
        fill(pool, unknown)
        wall.set(shown)
        ui.ready(this)
    }

    private var made = ""
    private fun fill(pool: List<Card>, unknown: Int) {
        val genres = pool.flatMap { it.genres }.distinct().sorted()
        val now = "${kept.only}${kept.genre}${kept.sort}$unknown$genres"
        if (made == now) return
        made = now
        val at = tools.findFocus()?.let(tools::indexOfChild) ?: -1
        tools.removeAllViews()
        fun pick(only: Int) { kept.only = if (kept.only == only) 0 else only; refresh() }
        tools.put(ui.button("Unwatched", if (kept.only == 1) Kind.PLAIN else Kind.QUIET) { pick(1) })
        if (unknown > 0) tools.put(ui.button("Not identified $unknown", if (kept.only == 2) Kind.PLAIN else Kind.QUIET) { pick(2) }, gap = 0)
        fun drop(text: String, title: String, options: List<String>, now: Int, take: (Int) -> Unit) = tools.put(ui.button(text, Kind.FIELD) { ui.choose(title, options, now) { take(it); refresh() } }.apply {
            setCompoundDrawables(null, null, ui.icon(R.drawable.i_chevron_down, 12, Look.tone.ink2), null)
            compoundDrawablePadding = ui.dp(9)
        }, gap = 0)
        if (tab != null && genres.isNotEmpty()) drop(kept.genre ?: "All genres", "Genre", listOf("All genres") + genres, genres.indexOf(kept.genre) + 1) { kept.genre = genres.getOrNull(it - 1) }
        drop(SORTS[kept.sort], "Sort by", SORTS, kept.sort) { kept.sort = it }
        if (at >= 0) tools.getChildAt(at)?.requestFocus()
    }

    private companion object {
        val SORTS = listOf("Recently added", "Title", "Newest", "Best rated")
        val saved = HashMap<String, Kept>()
    }
}

// ------------------------------------------------------------------ Collections
class CollectionsScreen(ui: MainActivity) : Screen(ui) {
    override val tab = "Collections"
    private val note = ui.label("Films that belong together, such as a trilogy, gather here once Binge has identified them.", 14f, Look.SOFT, lines = 3)
    private val header = ui.column().apply {
        layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        setPadding(dp(MainActivity.EDGE), dp(28), dp(MainActivity.EDGE), dp(16))
        put(ui.label("Collections", 28f, face = Look.bold))
        put(note, gap = 14)
    }
    private val rows = Shelves(ui, this, header)
    override val view = rows
    override fun room() = ui.room(Tone.of("Collections"))
    override fun first(): View? = rows.first()
    override fun toTop(): Boolean { if (scrolled == 0) return false; rows.toTop(); return true }
    override fun refresh() {
        val groups = ui.titles.filter { it.collection != null }.groupBy { it.collection!! }.entries.sortedWith(compareBy({ -it.value.size }, { it.key }))
        note.visibility = if (groups.isEmpty()) View.VISIBLE else View.GONE
        rows.set(groups.map { (name, cards) -> Shelf(name, cards = cards.sortedBy { it.year ?: 0 }) })
        ui.ready(this)
    }
}

// ------------------------------------------------------------------ Search
class SearchScreen(ui: MainActivity) : Screen(ui) {
    override val tab = "Search"
    private val ask = ui.field("A title, a person, a genre").apply {
        inputType = android.text.InputType.TYPE_CLASS_TEXT
        imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH
        textSize = 16f
        setPadding(dp(13 + GAP), dp(10 + GAP), dp(13 + GAP), dp(10 + GAP))
        setCompoundDrawables(ui.icon(R.drawable.i_search, 17, Look.SOFT), null, null, null)
        compoundDrawablePadding = dp(11)
    }
    private val note = ui.label("", 14f, Look.SOFT, lines = 2)
    private val header = ui.column(ask).apply {
        ask.layoutParams = LinearLayout.LayoutParams(dp(500), WRAP_CONTENT)
        put(note.apply { setPadding(dp(GAP), dp(14), 0, 0) })
    }
    private val wall = Wall(ui, this, header)
    override val view = wall
    private var turn = 0
    private val look = Runnable { refresh() }

    init {
        ask.addTextChangedListener(object : android.text.TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun afterTextChanged(s: android.text.Editable?) { wall.removeCallbacks(look); wall.postDelayed(look, 120) }
        })
    }
    override fun room() = ui.room(Tone.of("Search"))
    override fun first(): View = ask
    override fun toTop(): Boolean { if (scrolled == 0) return false; wall.scrollToPosition(0); return true }

    override fun refresh() {
        val query = ask.text.toString().trim()
        val words = folded(query).split(Regex("\\s+")).filter { it.isNotEmpty() }
        val found = if (words.isEmpty()) emptyList() else (ui.titles + ui.others).filter { c -> folded("${c.title} ${c.year ?: ""} ${c.genres.joinToString(" ")} ${c.collection ?: ""}").let { text -> words.all { it in text } } }
        val mine = ++turn
        ui.app.ask({ Core.list("people", "query" to query) }) { people ->
            if (mine != turn) return@ask // the person has typed on
            val list = ArrayList<Any>()
            if (found.isNotEmpty()) { list += Wall.Heading("Titles"); list.addAll(found.take(120)) }
            if (people.isNotEmpty()) {
                list += Wall.Heading(if (query.isEmpty()) "People you have most of" else "People")
                people.take(if (query.isEmpty()) 28 else 60).forEach { p -> val n = p.getJSONArray("titles").length(); list += Wall.Someone(p.getString("name"), p.text("photo"), if (n == 1) "1 title" else "$n titles") }
            }
            note.text = "Nothing in your library matches “$query”."
            note.visibility = if (query.isNotEmpty() && list.isEmpty()) View.VISIBLE else View.GONE
            wall.set(list)
        }
    }
}

/** What the library has with one person. */
class PersonScreen(ui: MainActivity, private val name: String) : Screen(ui) {
    private val photo = Framed(ui, round = true)
    private val many = ui.label("", 13f, Look.SOFT)
    private val header = ui.line().apply {
        setPadding(0, 0, 0, dp(14))
        put(photo, dp(101 + 2 * GAP), dp(101 + 2 * GAP))
        put(ui.column(ui.label(name, 32f, face = Look.bold, lines = 2), many, gap = 7), dp(480), gap = 16)
    }
    private val wall = Wall(ui, this, header)
    override val view = wall
    override fun room() = ui.room(Tone.of(name))
    override fun first(): View? = wall.layoutManager?.findViewByPosition(1)
    override fun refresh() = ui.app.ask({ Core.list("people", "query" to name).firstOrNull { it.getString("name") == name } }) { person ->
        photo.show(ui.app, person?.text("photo"), "w185", name)
        val ids = person?.getJSONArray("titles")
        val theirs = List(ids?.length() ?: 0) { ids!!.getLong(it) }.mapNotNull { ui.cards[it] }
        many.text = if (theirs.size == 1) "1 title in your library" else "${theirs.size} titles in your library"
        wall.set(theirs)
        ui.ready(this)
        Unit
    }
}

// ------------------------------------------------------------------ Subtitles for one video
class SubtitlesScreen(ui: MainActivity, card: Card, path: String, code: String?) : Screen(ui) {
    override val view = ScrollView(ui).apply {
        isVerticalScrollBarEnabled = false
        isFocusable = true
        addView(ui.column().apply {
            setPadding(dp(MainActivity.EDGE), dp(28), dp(MainActivity.EDGE), dp(40))
            put(ui.label("Find subtitles", 28f, face = Look.bold))
            put(ui.label(listOfNotNull(card.title, code).joinToString(", "), 13.5f, Look.SOFT), gap = 7)
            flush(Finder(ui, ui.app, path) {}, dp(560), gap = 14)
        })
    }
    override fun room() = ui.room(Look.tone)
}

// ------------------------------------------------------------------ Support
/** A quiet page for those who want to give something back. Nothing in the app ever asks. */
class SupportScreen(ui: MainActivity) : Screen(ui) {
    override val tab = "Support"
    override val view = ScrollView(ui).apply {
        isVerticalScrollBarEnabled = false
        isFocusable = true
        addView(ui.column().apply {
            setPadding(dp(MainActivity.EDGE), dp(28), dp(MainActivity.EDGE), dp(40))
            put(ui.label("Support Binge", 28f, face = Look.bold))
            put(ui.label("Binge is free, open source and made in spare time. No ads, no account, no tracking. If it made your evenings better, you can help keep it going. Point the camera of your phone at a square.", 13.5f, Look.SOFT, lines = 4).apply { setLineSpacing(dp(3.5f).toFloat(), 1f) }, dp(560), gap = 9)
            put(ui.line().apply {
                gravity = Gravity.TOP
                for ((name, net, text) in GIVE) put(ui.column().apply {
                    setPadding(dp(12), dp(12), dp(12), dp(12))
                    background = android.graphics.drawable.GradientDrawable().apply { setColor(ink(7)); cornerRadius = dp(11).toFloat() }
                    put(android.widget.ImageView(ui).apply { setImageBitmap(square(text, dp(112))); outlineProvider = Look.round(dp(7).toFloat()); clipToOutline = true }, dp(136), dp(136))
                    put(ui.line(ui.label(name, 13.5f, face = Look.medium), ui.chip(net), gap = 7), gap = 10)
                    put(ui.label(text.removePrefix("https://"), 9.5f, Look.SOFT, lines = 3), dp(136), gap = 6)
                }, gap = 12)
            }, gap = 20)
            put(ui.label("Send each coin on its own network only. A transfer cannot be taken back.", 12.5f, Look.SOFT), gap = 16)
        })
    }
    override fun room() = ui.room(Tone.of("Support"))

    private companion object {
        val GIVE = listOf(
            Triple("Star it on GitHub", "Free", "https://github.com/shahab7e/Binge"),
            Triple("Bitcoin", "BTC", "bc1qzlv8u8cc5205kwlk8s95xsz7eusl946hvze0uk"),
            Triple("Solana", "SOL", "AZW2vYQEMj1Cuw5tpGTJ3gPkQ2sDKMrxSoDKwFQGJx8M"),
            Triple("BNB Chain", "BEP-20", "0xbC32f485567755977DDd13937534E72eD117B38E"),
        )
    }
}

/** A QR code. */
fun square(text: String, size: Int): android.graphics.Bitmap {
    val bits = com.google.zxing.qrcode.QRCodeWriter().encode(text, com.google.zxing.BarcodeFormat.QR_CODE, size, size, mapOf(com.google.zxing.EncodeHintType.MARGIN to 2))
    val dots = IntArray(bits.width * bits.height) { i -> if (bits[i % bits.width, i / bits.width]) android.graphics.Color.BLACK else android.graphics.Color.WHITE }
    return android.graphics.Bitmap.createBitmap(dots, bits.width, bits.height, android.graphics.Bitmap.Config.RGB_565)
}

/** Whose work Binge is built on. */
class LicensesScreen(ui: MainActivity) : Screen(ui) {
    override val view = ScrollView(ui).apply {
        isVerticalScrollBarEnabled = false
        isFocusable = true
        addView(ui.column().apply {
            setPadding(dp(MainActivity.EDGE), dp(28), dp(MainActivity.EDGE), dp(60))
            put(ui.label("Licenses", 28f, face = Look.bold))
            put(ui.label("Binge is free software under the GNU General Public License, version 3. It is built with Media3, RecyclerView, smbj, Bouncy Castle and ZXing (Apache 2.0 and MIT), FFmpeg (LGPL 2.1), and SQLite, reqwest, rustls and other Rust libraries (MIT, Apache 2.0, public domain).", 13f, Look.SOFT, lines = 6).apply { setLineSpacing(dp(3).toFloat(), 1f) }, dp(600), gap = 12)
            for (name in listOf("ReadexPro", "Vazirmatn", "Lucide")) {
                put(ui.label(if (name == "ReadexPro") "Readex Pro" else name, 16f, face = Look.medium), gap = 22)
                put(ui.label(runCatching { ui.assets.open("LICENSE-$name.txt").bufferedReader().readText().trim() }.getOrDefault(""), 10.5f, Look.SOFT, lines = 200), dp(640), gap = 8)
            }
        })
    }
    override fun first(): View = view
    override fun room() = ui.room(Tone.of("Settings"))
}
