package io.github.shahab7e.binge

import android.app.Activity
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import org.json.JSONObject

/** Home, the page of a title, and Settings. One activity, so going from one to the other builds nothing anew. */
class MainActivity : Activity() {
    private lateinit var app: App
    private val main = Handler(Looper.getMainLooper())
    private lateinit var root: FrameLayout
    private lateinit var ground: View
    private lateinit var backdrop: ImageView
    private lateinit var stage: FrameLayout
    private lateinit var home: Home
    private var page: Page? = null
    private var cards: Map<Long, Card> = emptyMap()

    /** Something that lies over Home until Back is pressed. */
    private abstract class Page(val view: View) { open fun close() {}; open fun refresh() {} }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        app = App.of(this)
        Look.prepare(this)
        root = FrameLayout(this)
        ground = View(this).apply { setBackgroundColor(Pictures.GROUND) }
        root.addView(ground, MATCH_PARENT, MATCH_PARENT)
        backdrop = ImageView(this).apply { scaleType = ImageView.ScaleType.CENTER_CROP }
        // The picture fills the upper right. Two plain gradients lead over to the room, no blur, nothing that costs time.
        root.addView(backdrop, FrameLayout.LayoutParams(dp(700), dp(394), Gravity.END or Gravity.TOP))
        shade(Pictures.GROUND)
        stage = FrameLayout(this)
        home = Home()
        root.addView(home.view, MATCH_PARENT, MATCH_PARENT)
        root.addView(stage, MATCH_PARENT, MATCH_PARENT)
        setContentView(root)
        app.watchers += watcher
        app.follow()
        load(first = true)
    }

    override fun onStart() { super.onStart(); if (loaded) { load(); page?.refresh(); if (app.waiting) app.refresh() } }
    override fun onDestroy() { app.watchers -= watcher; page?.close(); super.onDestroy() }

    private var lastLoad = 0L
    private val watcher: () -> Unit = {
        home.status(app.status ?: app.problems.firstOrNull())
        page?.refresh()
        val now = android.os.SystemClock.elapsedRealtime()
        if (app.status == null || now - lastLoad > 6000) { lastLoad = now; load() }
    }

    private var loaded = false
    private fun load(first: Boolean = false) = app.ask({ Triple(Core.list("cards").map(::Card), Core.list("resume"), Core.list("sources").size) }, { home.status(it) }) { (all, resume, places) ->
        loaded = true
        cards = all.associateBy { it.id }
        home.fill(all, resume, places)
        if (first && places > 0) main.postDelayed({ app.refresh() }, 1500)
        if (first) { Log.i("Binge", "home with ${all.size} titles"); reportFullyDrawn() }
    }

    // ------------------------------------------------------------ the room
    private var tone = Pictures.GROUND
    private var shown: String? = null
    private val sides by lazy { listOf(View(this), View(this)).onEach { root.addView(it, 2, FrameLayout.LayoutParams(dp(700), dp(396), Gravity.END or Gravity.TOP)) } }
    private fun shade(color: Int) {
        tone = color
        ground.setBackgroundColor(color)
        val clear = color and 0xFFFFFF
        sides[0].background = GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT, intArrayOf(color, (0x99 shl 24) or clear, (0x22 shl 24) or clear, clear))
        sides[1].background = GradientDrawable(GradientDrawable.Orientation.BOTTOM_TOP, intArrayOf(color, (0x66 shl 24) or clear, clear, clear))
    }

    private var asked: Card? = null
    private val turn = Runnable {
        val card = asked ?: return@Runnable
        if (shown == card.backdrop && shown != null) return@Runnable
        shown = card.backdrop
        app.pictures.show(card.backdrop, "w1280", backdrop, fade = true)
        app.pictures.tone(card.backdrop ?: card.poster) { if (asked === card) shade(it) }
    }
    /** The room turns to a title only when the remote control rests on it. */
    private fun rest(card: Card) { asked = card; main.removeCallbacks(turn); main.postDelayed(turn, 260) }

    // ------------------------------------------------------------ home
    private class Shelf(val name: String, val wide: Boolean, val items: List<Item>)
    private class Item(val card: Card?, val name: String, val under: String?, val picture: String?, val share: Float, val press: () -> Unit)

    private inner class Home {
        private val title = label("", 38f, face = Look.bold, lines = 2)
        private val facts = label("", 15f, Look.INK, Look.medium)
        private val about = label("", 14.5f, Look.SOFT, lines = 3).apply { setLineSpacing(dp(3).toFloat(), 1f) }
        private val status = label("", 13f, Look.SOFT)
        private val rows = RecyclerView(this@MainActivity)
        private val empty = column()
        val view = FrameLayout(this@MainActivity)
        private val adapter = Rows()

        init {
            val words = column().apply { put(title); put(facts, gap = 10); put(about, dp(440), gap = 10) }
            view.addView(words, FrameLayout.LayoutParams(dp(480), WRAP_CONTENT).apply { leftMargin = dp(48); topMargin = dp(44) })
            view.addView(status, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.END or Gravity.TOP).apply { rightMargin = dp(48); topMargin = dp(26) })
            // The row with the focus always comes to the same place, with its name above it.
            rows.layoutManager = object : LinearLayoutManager(this@MainActivity) {
                override fun requestChildRectangleOnScreen(parent: RecyclerView, child: View, rect: android.graphics.Rect, immediate: Boolean, focused: Boolean): Boolean {
                    val by = child.top - parent.paddingTop
                    if (by == 0) return false
                    if (immediate) parent.scrollBy(0, by) else parent.smoothScrollBy(0, by, null, 220)
                    return true
                }
            }.apply { initialPrefetchItemCount = 3 }
            rows.isFocusable = false
            rows.adapter = adapter
            rows.itemAnimator = null
            rows.setHasFixedSize(true)
            rows.clipToPadding = false
            rows.setPadding(0, 0, 0, dp(140))
            view.addView(rows, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT).apply { topMargin = dp(258) })
            empty.gravity = Gravity.CENTER_HORIZONTAL
            empty.visibility = View.GONE
            empty.put(label("Where are your films?", 34f, face = Look.bold))
            empty.put(label("Add a shared folder of your PC or NAS. Binge only reads it and changes nothing.", 16f, Look.SOFT, lines = 2), gap = 12)
            empty.put(button("Add a folder") { open(Settings()) }, gap = 26)
            view.addView(empty, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER))
        }

        fun status(text: String?) { status.text = text }

        private fun describe(item: Item) {
            val card = item.card
            title.text = card?.title ?: item.name
            facts.text = listOfNotNull(item.under.takeIf { item.share > 0 || card?.show == true }, card?.facts).joinToString("   ")
            about.text = card?.overview
            card?.let(::rest)
        }

        fun fill(all: List<Card>, resume: List<JSONObject>, places: Int) {
            val films = all.filter { !it.show && !it.other }
            val shows = all.filter { it.show }
            fun item(card: Card) = Item(card, card.title, card.year?.toString(), card.poster, 0f) { open(Title(card)) }
            val shelves = ArrayList<Shelf>()
            val byId = all.associateBy { it.id }
            resume.mapNotNull { r ->
                val card = byId[r.getLong("title_id")] ?: return@mapNotNull null
                val whole = r.getDouble("duration")
                val code = r.number("season")?.let { "S$it E${r.number("episode")}" }
                val left = if (r.getDouble("position") > 0 && whole > 0) "${length(maxOf(1, ((whole - r.getDouble("position")) / 60).toInt()))} left" else "Up next"
                Item(card, card.title, listOfNotNull(code, left).joinToString("  "), r.text("still") ?: card.backdrop ?: card.poster, if (whole > 0) (r.getDouble("position") / whole).toFloat() else 0f) { play(card, r.getString("path")) }
            }.takeIf { it.isNotEmpty() }?.let { shelves += Shelf("Continue watching", true, it) }
            if (films.isNotEmpty()) shelves += Shelf("New films", false, films.sortedByDescending { it.added }.take(40).map(::item))
            if (shows.isNotEmpty()) shelves += Shelf("Series", false, shows.sortedByDescending { it.added }.map(::item))
            films.flatMap { c -> c.genres.map { it to c } }.groupBy({ it.first }, { it.second }).filter { it.value.size >= 4 }.entries.sortedByDescending { it.value.size }.take(8)
                .forEach { (genre, of) -> shelves += Shelf(genre, false, of.sortedByDescending { it.rating ?: 0.0 }.take(40).map(::item)) }
            if (films.size > 12) shelves += Shelf("All films", false, films.sortedBy { it.title.lowercase() }.map(::item))
            all.filter { it.other }.takeIf { it.isNotEmpty() }?.let { o -> shelves += Shelf("Other videos", false, o.sortedBy { it.title }.map(::item)) }
            shelves += Shelf("", false, listOf(Item(null, "Check for new videos", null, null, 0f) { app.refresh() }, Item(null, "Settings", null, null, 0f) { open(Settings()) }))
            val none = places == 0
            empty.visibility = if (none) View.VISIBLE else View.GONE
            rows.visibility = if (none) View.GONE else View.VISIBLE
            adapter.set(shelves)
            if (page != null) return
            if (none) empty.getChildAt(2).requestFocus()
            else if (seen) {
                // After a film, Home begins at its top again, with what was just watched.
                seen = false
                currentFocus?.clearFocus()
                rows.scrollToPosition(0)
                rows.post { rows.post { rows.layoutManager?.findViewByPosition(0)?.getFocusables(View.FOCUS_DOWN)?.firstOrNull { it.isClickable }?.requestFocus() ?: focus() } }
            } else focus()
        }

        /** Something always has the focus, or the remote control would do nothing. */
        fun focus() = rows.post {
            val now = currentFocus
            if (page == null && (now == null || !now.isShown || now is RecyclerView)) rows.getFocusables(View.FOCUS_DOWN).firstOrNull { it.isClickable }?.requestFocus()
        }

        private val spare = RecyclerView.RecycledViewPool().apply { setMaxRecycledViews(0, 24); setMaxRecycledViews(1, 10); setMaxRecycledViews(2, 4) }

        private inner class Rows : RecyclerView.Adapter<Rows.Row>() {
            var shelves: List<Shelf> = emptyList()
                private set
            init { setHasStableIds(true) }
            fun set(new: List<Shelf>) {
                val same = new.size == shelves.size && new.indices.all { new[it].name == shelves[it].name }
                shelves = new
                // The rows stay in place while posters arrive, and with them the focus.
                if (same) for (i in new.indices) (rows.findViewHolderForAdapterPosition(i) as? Row)?.bind(new[i], keep = true) ?: notifyItemChanged(i) else notifyDataSetChanged()
            }
            override fun getItemId(at: Int) = shelves[at].name.hashCode().toLong()
            override fun getItemCount() = shelves.size
            override fun onCreateViewHolder(parent: ViewGroup, type: Int) = Row()
            override fun onBindViewHolder(row: Row, at: Int) = row.bind(shelves[at], keep = false)

            inner class Row : RecyclerView.ViewHolder(LinearLayout(this@MainActivity)) {
                private val head = label("", 17f, face = Look.medium)
                private val line = RecyclerView(this@MainActivity)
                private val tiles = Tiles()
                init {
                    (itemView as LinearLayout).apply {
                        orientation = LinearLayout.VERTICAL
                        layoutParams = RecyclerView.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
                        clipChildren = false
                        clipToPadding = false
                        addView(head, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { leftMargin = dp(48); topMargin = dp(4) })
                        addView(line, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
                    }
                    line.layoutManager = LinearLayoutManager(this@MainActivity, RecyclerView.HORIZONTAL, false).apply { initialPrefetchItemCount = 7 }
                    line.isFocusable = false
                    line.setRecycledViewPool(spare)
                    line.itemAnimator = null
                    line.clipToPadding = false
                    line.clipChildren = false
                    line.setPadding(dp(40), dp(10), dp(40), dp(14))
                    line.adapter = tiles
                }
                fun bind(shelf: Shelf, keep: Boolean) {
                    head.text = shelf.name
                    head.visibility = if (shelf.name.isEmpty()) View.GONE else View.VISIBLE
                    tiles.set(shelf, keep)
                }
            }
        }

        private inner class Tiles : RecyclerView.Adapter<Tile>() {
            private var shelf = Shelf("", false, emptyList())
            fun set(new: Shelf, keep: Boolean) {
                val same = keep && new.items.size == shelf.items.size && new.items.indices.all { new.items[it].card?.id == shelf.items[it].card?.id }
                shelf = new
                if (same) notifyItemRangeChanged(0, new.items.size, "same") else notifyDataSetChanged()
            }
            override fun getItemViewType(at: Int) = if (shelf.items[at].card == null) 2 else if (shelf.wide) 1 else 0
            override fun getItemCount() = shelf.items.size
            override fun onCreateViewHolder(parent: ViewGroup, type: Int) = Tile(type)
            override fun onBindViewHolder(tile: Tile, at: Int) = tile.bind(shelf.items[at])
        }

        private inner class Tile(type: Int) : RecyclerView.ViewHolder(if (type == 2) button("") {} else FrameLayout(this@MainActivity)) {
            private val plain = type == 2
            private val wide = type == 1
            private val picture = ImageView(this@MainActivity)
            private val words = label("", if (wide) 14f else 15f, face = Look.medium, lines = 4)
            private val bar = View(this@MainActivity)
            private val barBack = View(this@MainActivity)
            private val under = label("", 12.5f, Look.INK, Look.medium)
            private lateinit var item: Item
            private val width = dp(if (wide) 208 else 118)
            private val height = dp(if (wide) 117 else 177)
            init {
                itemView.setOnClickListener { item.press() }
                if (plain) itemView.layoutParams = RecyclerView.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(8); marginEnd = dp(4) }
                else (itemView as FrameLayout).apply {
                    layoutParams = RecyclerView.LayoutParams(this@Tile.width, this@Tile.height).apply { marginStart = dp(8); marginEnd = dp(8) }
                    isFocusable = true
                    isClickable = true
                    outlineProvider = Look.round(dp(9).toFloat())
                    clipToOutline = true
                    setBackgroundColor(Color.argb(30, 255, 255, 255))
                    picture.scaleType = ImageView.ScaleType.CENTER_CROP
                    addView(words.apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(8), dp(8), dp(8)) }, MATCH_PARENT, MATCH_PARENT)
                    addView(picture, MATCH_PARENT, MATCH_PARENT)
                    if (wide) {
                        addView(under.apply { gravity = Gravity.BOTTOM; setPadding(dp(10), dp(24), dp(10), dp(12)); background = GradientDrawable(GradientDrawable.Orientation.BOTTOM_TOP, intArrayOf(Color.argb(200, 0, 0, 0), Color.TRANSPARENT)) }, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM))
                        addView(barBack.apply { setBackgroundColor(Color.argb(90, 255, 255, 255)) }, FrameLayout.LayoutParams(MATCH_PARENT, dp(4), Gravity.BOTTOM))
                        addView(bar.apply { setBackgroundColor(Look.GILT) }, FrameLayout.LayoutParams(0, dp(4), Gravity.BOTTOM))
                    }
                }
                val rim = GradientDrawable().apply { setColor(Color.TRANSPARENT); cornerRadius = dp(9).toFloat(); setStroke(dp(3), Look.PAPER) }
                itemView.setOnFocusChangeListener { v, on ->
                    if (!plain) { if (android.os.Build.VERSION.SDK_INT >= 23) v.foreground = if (on) rim else null }
                    v.animate().scaleX(if (on) 1.07f else 1f).scaleY(if (on) 1.07f else 1f).setDuration(120).start()
                    v.translationZ = if (on) 1f else 0f
                    if (on) describe(item)
                }
            }
            fun bind(new: Item) {
                item = new
                if (plain) { (itemView as android.widget.TextView).text = new.name; return }
                itemView.contentDescription = new.name
                words.text = new.name
                app.pictures.show(new.picture, if (wide) "w300" else "w342", picture)
                if (wide) {
                    under.text = new.under
                    barBack.visibility = if (new.share > 0) View.VISIBLE else View.GONE
                    bar.layoutParams = bar.layoutParams.apply { this.width = (this@Tile.width * new.share.coerceIn(0f, 1f)).toInt() }
                }
                if (itemView.isFocused) describe(new)
            }
        }
    }

    // ------------------------------------------------------------ pages over Home
    private fun open(new: Page) {
        page?.close()
        before = if (page == null) currentFocus else before
        page = new
        home.view.visibility = View.INVISIBLE
        stage.removeAllViews()
        stage.addView(new.view, MATCH_PARENT, MATCH_PARENT)
        new.view.post { if (currentFocus == null || !new.view.hasFocus()) new.view.getFocusables(View.FOCUS_DOWN).firstOrNull()?.requestFocus() }
    }
    private var before: View? = null
    private fun back() {
        page?.close()
        page = null
        stage.removeAllViews()
        home.view.visibility = View.VISIBLE
        if (before?.isAttachedToWindow != true || before?.isShown != true || before?.requestFocus() != true) home.focus()
        load()
    }
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.keyCode == KeyEvent.KEYCODE_BACK && page != null) { if (event.action == KeyEvent.ACTION_UP) back(); return true }
        return super.dispatchKeyEvent(event)
    }

    private var seen = false
    private fun play(card: Card, path: String, fromStart: Boolean = false) {
        seen = true
        if (!card.show) return PlayerActivity.start(this, listOf(path to card.title), fromStart = fromStart)
        app.ask({ Core.call("details", "id" to card.id) as JSONObject }) { d ->
            val episodes = d.getJSONArray("files").objects().map(::Film)
            val here = episodes.firstOrNull { it.path == path }
            // One file for each episode, in the quality that was chosen.
            val list = episodes.groupBy { it.season to it.episode }.map { (_, versions) -> versions.firstOrNull { it.path == path } ?: versions.firstOrNull { it.resolution == here?.resolution } ?: versions.first() }
            PlayerActivity.start(this, list.map { it.path to listOfNotNull(card.title, it.code, it.name).joinToString("  ") }, list.indexOfFirst { it.path == path }.coerceAtLeast(0), fromStart)
        }
    }

    private inner class Title(private val card: Card) : Page(ScrollView(this@MainActivity)) {
        private val body = column()
        private var season: Int? = null
        init {
            (view as ScrollView).apply { isVerticalScrollBarEnabled = false; addView(body.apply { setPadding(dp(48), dp(70), dp(48), dp(48)) }) }
            rest(card)
            refresh()
        }
        override fun refresh() = app.ask({ Core.call("details", "id" to card.id) as JSONObject }) { fill(it) }

        private fun fill(d: JSONObject) {
            val focus = body.findFocus()?.tag
            body.removeAllViews()
            val files = d.getJSONArray("files").objects().map(::Film)
            body.put(label(card.title, 42f, face = Look.bold, lines = 2), dp(560))
            body.put(label(card.facts, 15f, face = Look.medium), gap = 12)
            card.overview?.let { body.put(label(it, 15f, Look.SOFT, lines = 6).apply { setLineSpacing(dp(4).toFloat(), 1f) }, dp(520), gap = 14) }
            if (card.show) series(files) else film(files)
            val people = d.getJSONArray("people").objects().take(6).map { it.getString("name") }
            if (people.isNotEmpty()) body.put(label(people.joinToString("   "), 13.5f, Look.SOFT, lines = 2), dp(620), gap = 26)
            (focus?.let { body.findViewWithTag<View>(it) } ?: body.getFocusables(View.FOCUS_DOWN).firstOrNull())?.requestFocus()
        }

        private fun film(files: List<Film>) {
            val first = files.maxWithOrNull(compareBy({ it.position }, { it.size })) ?: return
            val row = line()
            if (first.position >= 60) {
                row.put(button("Resume, ${clock((first.position * 1000).toLong())}") { play(card, first.path) }.apply { tag = "play" })
                row.put(button("From the start") { play(card, first.path, true) }.apply { tag = "start" }, gap = 10)
            } else row.put(button("Play") { play(card, first.path) }.apply { tag = "play" })
            row.put(watched(files), gap = 10)
            body.put(row, gap = 26)
            if (files.size > 1) {
                body.put(label("Versions", 16f, face = Look.medium), gap = 26)
                files.forEach { f -> body.put(button(f.version) { play(card, f.path) }.apply { tag = f.path; gravity = Gravity.START }, dp(420), gap = 8) }
            }
        }

        private fun watched(files: List<Film>): View {
            val all = files.all { it.watched }
            return button(if (all) "Mark as not watched" else "Mark as watched") { app.ask({ Core.call("watched", "paths" to org.json.JSONArray(files.map { it.path }), "watched" to !all) }) { refresh() } }.apply { tag = "watched" }
        }

        private fun series(files: List<Film>) {
            val next = files.firstOrNull { !it.watched && it.position >= 60 } ?: files.firstOrNull { !it.watched } ?: files.firstOrNull() ?: return
            val row = line()
            row.put(button(listOfNotNull(if (next.position >= 60) "Resume" else "Play", next.code).joinToString(" ")) { play(card, next.path) }.apply { tag = "play" })
            body.put(row, gap = 26)
            val seasons = files.groupBy { it.season ?: 0 }
            val now = season ?: next.season ?: 0
            if (seasons.size > 1) {
                val tabs = line()
                seasons.keys.sorted().forEach { s -> tabs.put(button(if (s == 0) "Specials" else "Season $s") { season = s; refresh() }.apply { tag = "s$s"; alpha = if (s == now) 1f else 0.6f }, gap = 8) }
                body.put(android.widget.HorizontalScrollView(this@MainActivity).apply { isHorizontalScrollBarEnabled = false; addView(tabs) }, gap = 26)
            }
            val here = seasons[now].orEmpty().distinctBy { it.episode }
            row.put(watched(seasons[now].orEmpty()), gap = 10)
            here.forEach { f ->
                val mark = when { f.watched -> "✓  "; f.position >= 60 -> "◐  "; else -> "" }
                val name = if (f.watched || f.position >= 60 || f === next) f.name else null // no spoilers for what lies ahead
                body.put(button("$mark${listOfNotNull(f.episode?.let { "$it" }, name ?: "Episode ${f.episode}").joinToString("   ")}") { play(card, f.path) }.apply { tag = f.path; gravity = Gravity.START; maxLines = 1 }, dp(560), gap = 8)
            }
        }
    }

    // ------------------------------------------------------------ settings
    private inner class Settings : Page(ScrollView(this@MainActivity)) {
        private val said = label("", 15f, Look.WARN, lines = 6)
        private val places = column()
        private val key = label("", 14f, Look.SOFT, lines = 2)
        private val phone = runCatching { PhoneSetup { take(it) } }.getOrNull()
        init {
            backdrop.setImageDrawable(null)
            shown = null
            asked = null
            shade(Pictures.GROUND)
            val body = column().apply { setPadding(dp(48), dp(48), dp(48), dp(60)) }
            (view as ScrollView).apply { isVerticalScrollBarEnabled = false; addView(body) }
            body.put(label("Settings", 34f, face = Look.bold))
            if (App.behindVpn(this@MainActivity)) body.put(label("A VPN is on. It can keep Binge away from your home network, so that neither your phone nor your server is reached. Turn it off, or leave Binge out of it in the settings of the VPN.", 15f, Look.WARN, lines = 3), dp(660), gap = 16)
            phone?.address?.let {
                body.put(label("Easier with your phone", 18f, face = Look.medium), gap = 24)
                val words = column(
                    label("Point its camera at the square, then paste your key and your server there. The phone has to be on the same Wi-Fi.", 14.5f, Look.SOFT, lines = 3).apply { maxWidth = dp(430) },
                    label("Or open  $it", 17f, Look.GILT, Look.medium),
                    label("Code  ${phone.code}", 17f, Look.INK, Look.medium).apply { contentDescription = "code ${phone.code} port ${phone.port}" }, gap = 10,
                )
                val square = ImageView(this@MainActivity).apply { setImageBitmap(phone.square(dp(150))); outlineProvider = Look.round(dp(10).toFloat()); clipToOutline = true }
                body.put(line().apply { put(square, dp(150), dp(150)); put(words, gap = 26) }, gap = 14)
            }
            body.put(label("Folders", 18f, face = Look.medium), gap = 30)
            body.put(places, gap = 4)
            val folder = field("\\\\192.168.1.20\\films")
            val user = field("User name")
            val password = field("Password", secret = true)
            val row = line().apply { put(folder, dp(280)); put(user, dp(210), gap = 10); put(password, dp(180), gap = 10) }
            body.put(row, gap = 12)
            body.put(line(button("Add this folder") { give(mapOf("folder" to folder.text.toString(), "user" to user.text.toString(), "password" to password.text.toString())) }, button("Films on a USB drive") { usb() }), gap = 10)
            body.put(said, dp(660), gap = 10)
            body.put(label("Posters and details", 18f, face = Look.medium), gap = 30)
            body.put(key, dp(640), gap = 6)
            val tmdb = field("TMDB key or token", secret = true)
            body.put(line().apply { put(tmdb, dp(380)); put(button("Save key") { give(mapOf("tmdb" to tmdb.text.toString())) }, gap = 10); put(button("Remove key") { app.vault.write("tmdb", ""); refresh() }, gap = 10) }, gap = 10)
            body.put(label("This product uses the TMDB API but is not endorsed or certified by TMDB.   Binge ${packageManager.getPackageInfo(packageName, 0).versionName}, GPL-3.0, github.com/shahab7e/Binge", 12.5f, Look.SOFT, lines = 2), gap = 34)
            refresh()
        }

        override fun refresh() {
            key.text = if (app.vault.has("tmdb")) "A TMDB key is saved on this TV, encrypted." else "With a free key of your own from themoviedb.org, Binge finds posters, cast and summaries. Only titles and years are sent."
            app.ask({ Core.list("sources") }) { list ->
                if (places.childCount == list.size && list.indices.all { places.getChildAt(it).tag == list[it].getLong("id") }) return@ask
                places.removeAllViews()
                list.forEach { s ->
                    val id = s.getLong("id")
                    places.put(line(label(SmbPath.shown(s.getString("path")), 16f), button("Remove") { app.ask({ Core.call("remove", "id" to id) }) { refresh() } }, gap = 18).apply { tag = id }, gap = 8)
                }
            }
        }

        private fun give(fields: Map<String, String>) {
            said.text = "One moment"
            Thread { val wrong = take(fields); main.post { said.text = wrong; refresh() } }.start()
        }

        /** Tries what was entered before keeping it, and says how it went. */
        private fun take(fields: Map<String, String>): String {
            try {
                val folder = fields["folder"].orEmpty()
                val tmdb = fields["tmdb"].orEmpty()
                if (folder.isBlank() && tmdb.isBlank()) return "Not saved: nothing was entered"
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
                main.post { this.said.text = said; refresh(); app.refresh() }
                return said
            } catch (e: Exception) {
                val refused = generateSequence<Throwable>(e) { it.cause }.take(6).any { it is com.hierynomus.mssmb2.SMBApiException }
                return "Not saved: " + App.plain(e) + if (!refused && App.behindVpn(this@MainActivity)) ". A VPN is on; turn it off or leave Binge out of it" else ""
            }
        }

        private fun wait(work: () -> Any?): Any? {
            val done = java.util.concurrent.ArrayBlockingQueue<Pair<Any?, String?>>(1)
            app.ask({ work() }, { done.add(null to it) }) { done.add(it to null) }
            val (answer, wrong) = done.poll(100, java.util.concurrent.TimeUnit.SECONDS) ?: throw java.io.IOException("no answer")
            if (wrong != null) throw java.io.IOException(wrong)
            return answer
        }

        private fun usb() {
            // The app's own folder on each drive tells where the drive is.
            if (android.os.Build.VERSION.SDK_INT < 33 && checkSelfPermission(android.Manifest.permission.READ_EXTERNAL_STORAGE) != android.content.pm.PackageManager.PERMISSION_GRANTED) return requestPermissions(arrayOf(android.Manifest.permission.READ_EXTERNAL_STORAGE), 1)
            if (android.os.Build.VERSION.SDK_INT >= 33 && checkSelfPermission(android.Manifest.permission.READ_MEDIA_VIDEO) != android.content.pm.PackageManager.PERMISSION_GRANTED) return requestPermissions(arrayOf(android.Manifest.permission.READ_MEDIA_VIDEO), 1)
            val drives = getExternalFilesDirs(null).drop(1).filterNotNull().map { it.path.substringBefore("/Android/") }
            if (drives.isEmpty()) { said.text = "No USB drive was found"; return }
            app.ask({ drives.forEach { Core.call("add", "path" to it) } }, { said.text = it }) { said.text = "Added"; refresh(); app.refresh() }
        }

        override fun close() { phone?.close() }
    }
}
