package io.github.shahab7e.binge

import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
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
import org.json.JSONArray
import org.json.JSONObject

/** The page of a film or a series: the picture with what matters at its foot, then episodes or versions, then people. */
class TitleScreen(ui: MainActivity, first: Card) : Screen(ui) {
    private val id = first.id
    private val old = first
    private val card get() = ui.cards[id] ?: old
    private val body = ui.column()
    private var season: Int? = null
    private var last = ""
    private var main: View? = null

    override val view = ScrollView(ui).apply {
        isVerticalScrollBarEnabled = false
        isFocusable = false
        clipToPadding = false
        clipChildren = false
        addView(body.apply { clipChildren = false; clipToPadding = false; setPadding(0, 0, 0, dp(44)) })
        setOnScrollChangeListener { _, _, y, _, _ -> scrolled = y }
    }

    override fun room() = ui.room(card, tall = true)
    override fun first() = main
    override fun toTop(): Boolean { if (scrolled == 0) return false; view.smoothScrollTo(0, 0); main?.requestFocus(); return true }

    override fun refresh() = ui.app.ask({ Core.call("details", "id" to id) as JSONObject }) { d ->
        fill(d)
        ui.ready(this)
        Unit
    }

    private fun fill(d: JSONObject) {
        // While the library is being checked this comes often. Nothing new, nothing to build.
        val card = card
        val now = "$d$season${card.facts}${card.logo}${card.backdrop}${card.overview}${ui.hideSpoilers}"
        if (now == last) return
        if (last.isNotEmpty() && ui.showing(this)) room()
        last = now
        val tag = body.findFocus()?.tag ?: focus?.tag
        val mine = body.findFocus() != null
        val y = view.scrollY
        body.removeAllViews()
        val files = d.getJSONArray("files").objects().map(::Film)
        val people = d.getJSONArray("people").objects()
        val next = ui.going.firstOrNull { it.id == id }?.let { g -> files.firstOrNull { it.path == g.path } } ?: files.firstOrNull { !it.watched && it.season != 0 } ?: files.firstOrNull()
        hero(card, d, people, next)
        val below = ui.column().apply { clipChildren = false; clipToPadding = false; setPadding(dp(MainActivity.EDGE), 0, 0, 0) }
        body.put(below, MATCH_PARENT)
        tools(below, card, files, next)
        if (card.show) series(below, card, files, next, tag) else if (files.size > 1) versions(below, card, files)
        if (people.isNotEmpty()) people(below, people)
        view.scrollTo(0, y)
        val back = tag?.let { body.findViewWithTag<View>(it) }
        if (back != null) { focus = back; if (mine) back.requestFocus() } else { focus = null; if (mine) { quiet = true; main?.requestFocus(); quiet = false } }
    }

    /** The focus only waits on the main button until the episode it belongs to is there again. */
    private var quiet = false

    private fun hero(card: Card, d: JSONObject, people: List<JSONObject>, next: Film?) {
        val hero = ui.column().apply {
            gravity = Gravity.BOTTOM
            clipChildren = false
            setPadding(dp(MainActivity.EDGE), dp(40), dp(MainActivity.EDGE), dp(10))
        }
        body.put(hero, MATCH_PARENT, ui.dp(432))
        hero.put(NameView(ui, 40f, 240, 78).apply { show(card.title, card.logo) }, ui.dp(420))
        d.text("original_title")?.takeIf { it != card.title }?.let { hero.put(ui.label(it, 14f, Look.SOFT), ui.dp(420), gap = 7) }
        hero.put(ui.line().facts(listOf(card.year?.toString(), card.runtime?.let(::length), card.rating?.takeIf { it > 0 }?.let { "★ %.1f".format(java.util.Locale.US, it) }), listOf(card.resolution, card.hdr)), gap = 10)
        val about = if (!card.known) "Binge could not tell which ${if (card.show) "series" else "film"} this is, so it left the details empty." else card.overview
        about?.let { hero.put(ui.label(it, 13f, lines = 5).apply { setLineSpacing(ui.dp(3.5f).toFloat(), 1f); alpha = 0.92f }, ui.dp(345), gap = 9) }
        val by = people.filter { it.text("role") in setOf("Director", "Creator") }.map { it.getString("name") }.take(2)
        if (card.genres.isNotEmpty() || by.isNotEmpty()) hero.put(ui.line().apply {
            clipChildren = false
            card.genres.take(5).forEach { g -> put(ui.label(g, 13f, Look.SOFT).apply {
                isFocusable = true
                isClickable = true
                paintFlags = paintFlags or android.graphics.Paint.UNDERLINE_TEXT_FLAG
                dress(Kind.QUIET, 5f)
                setPadding(dp(GAP + 1), dp(GAP), dp(GAP + 1), dp(GAP))
                this.tag = "g$g"
                setOnClickListener { ui.go(BrowseScreen(ui, g, null) { g in it.genres }) }
            }, gap = 1) }
            if (by.isNotEmpty()) put(ui.label("${if (card.show) "Created" else "Directed"} by ${by.joinToString(" and ")}", 13f, Look.SOFT), gap = 7)
        }, gap = 5).also { (hero.getChildAt(hero.childCount - 1).layoutParams as LinearLayout.LayoutParams).marginStart = -ui.dp(GAP + 1) }
        next ?: return
        val row = ui.line(gap = 3)
        main = ui.button(listOfNotNull(if (next.begun) "Resume" else "Play", next.code).joinToString(" "), Kind.MAIN, R.drawable.i_play_full) { ui.play(card, next.path) }.apply { this.tag = "play" }
        row.put(main!!)
        if (next.begun) {
            row.put(ui.iconButton(R.drawable.i_rotate_ccw, "From the start", side = 34) { ui.play(card, next.path, true) }.apply { this.tag = "start" }, ui.dp(34 + 2 * GAP), ui.dp(34 + 2 * GAP), gap = 3)
            if (next.duration > 0) row.put(ui.label("${length(maxOf(1, Math.round((next.duration - next.position) / 60).toInt()))} left", 13f, Look.SOFT), gap = 8)
        }
        hero.flush(row, gap = 9)
        // Coming back up to the buttons shows the whole picture again.
        for (i in 0 until row.childCount) row.getChildAt(i).let { v -> val before = v.onFocusChangeListener; v.setOnFocusChangeListener { w, on -> before?.onFocusChange(w, on); if (on && !quiet) view.post { view.smoothScrollTo(0, 0) } } }
    }

    private fun mark(files: List<Film>, watched: Boolean) = ui.app.ask({ Core.call("watched", "paths" to JSONArray(files.map { it.path }), "watched" to watched) }) { ui.load() }

    private fun tools(below: LinearLayout, card: Card, files: List<Film>, next: Film?) {
        val all = files.isNotEmpty() && files.all { it.watched }
        val row = ui.line(gap = 0)
        row.put(ui.button(if (all) "Mark as unwatched" else "Mark as watched", Kind.QUIET, R.drawable.i_check) { mark(files, !all) }.apply { this.tag = "watched" })
        next?.let { n -> row.put(ui.button("Find subtitles" + (n.code?.let { " for $it" } ?: ""), Kind.QUIET, R.drawable.i_captions) { ui.go(SubtitlesScreen(ui, card, n.path, n.code)) }.apply { this.tag = "find" }, gap = 0) }
        // The icons stand under the first letter of the text above.
        below.put(row)
        (row.layoutParams as LinearLayout.LayoutParams).marginStart = -ui.dp(12 + GAP)
    }

    private fun versions(below: LinearLayout, card: Card, files: List<Film>) {
        below.put(ui.label("Versions", 16f, face = Look.medium), gap = 22)
        files.forEach { f ->
            val name = listOfNotNull(f.resolution, f.hdr, f.origin).joinToString(", ").ifEmpty { "Unknown quality" }
            below.flush(ui.button("$name      ${size(f.size)}", Kind.PLAIN, R.drawable.i_play_full) { ui.play(card, f.path) }.apply { this.tag = f.path }, ui.dp(420), gap = 2)
        }
    }

    private fun series(below: LinearLayout, card: Card, files: List<Film>, next: Film?, tag: Any?) {
        val seasons = files.groupBy { it.season ?: 0 }.toSortedMap()
        val now = season?.takeIf { it in seasons } ?: next?.season ?: seasons.firstKey()
        /** Of several versions, the one begun or else the largest stands for all. */
        fun episodes(s: Int) = seasons[s].orEmpty().groupBy { it.episode }.values.map { v -> v.firstOrNull { it.position > 0 } ?: v.first() }
        fun seen(s: Int, f: Film) = seasons[s].orEmpty().any { it.episode == f.episode && it.watched }
        if (seasons.size > 1) {
            val tabs = ui.line(gap = 0)
            seasons.keys.forEach { s ->
                val rest = episodes(s).count { !seen(s, it) }
                tabs.put(ui.button((if (s == 0) "Specials" else "Season $s") + if (rest > 0) "   $rest" else "   ✓", if (s == now) Kind.CHOSEN else Kind.QUIET) { season = s; refresh() }.apply { this.tag = "s$s" }, gap = 0)
            }
            below.flush(android.widget.HorizontalScrollView(ui).apply { isHorizontalScrollBarEnabled = false; isFocusable = false; addView(tabs) }, gap = 14)
        }
        val here = episodes(now)
        val done = here.isNotEmpty() && here.all { seen(now, it) }
        val row = ui.line(gap = 0)
        row.put(ui.button("Mark ${if (now == 0) "specials" else "season $now"} as ${if (done) "unwatched" else "watched"}", Kind.PLAIN, R.drawable.i_check_check) { season = now; mark(seasons[now].orEmpty(), !done) }.apply { this.tag = "all" })
        row.put(ui.button("Hide spoilers", if (ui.hideSpoilers) Kind.PLAIN else Kind.QUIET, R.drawable.i_eye_off) { ui.hideSpoilers = !ui.hideSpoilers; refresh() }.apply { this.tag = "hide" }, gap = 0)
        below.flush(row, gap = if (seasons.size > 1) 5 else 14)
        below.put(ui.label(if (seasons.size > 1) "Episodes" else if (now == 0) "Specials" else "Season $now", 16f, face = Look.medium), gap = 12)
        val list = RecyclerView(ui).apply {
            layoutManager = LinearLayoutManager(ui, RecyclerView.HORIZONTAL, false)
            isFocusable = false
            itemAnimator = null
            clipToPadding = false
            clipChildren = false
            setPadding(0, 0, dp(MainActivity.EDGE), 0)
            addItemDecoration(Space(dp(11 - 2 * GAP), 0))
            adapter = Episodes(card, here, { seen(now, it) }) { f, w -> season = now; mark(seasons[now].orEmpty().filter { it.episode == f.episode }, w) }
        }
        below.flush(list, MATCH_PARENT, gap = 6)
        // The row begins at the episode that comes next, or the one that was just watched.
        val back = here.indexOfFirst { it.path == tag }
        (if (back >= 0) back else here.indexOfFirst { it.path == next?.path }).takeIf { it > 0 }?.let { (list.layoutManager as LinearLayoutManager).scrollToPositionWithOffset(it, 0) }
        if (back >= 0) list.post { list.post { list.findViewHolderForAdapterPosition(back)?.itemView?.let { focus = it; if (ui.showing(this)) it.requestFocus() } } }
    }

    private fun people(below: LinearLayout, all: List<JSONObject>) {
        below.put(ui.label("People", 16f, face = Look.medium), gap = 24)
        all.chunked(7).forEachIndexed { i, some ->
            val row = LinearLayout(ui).apply { clipChildren = false; clipToPadding = false }
            some.forEach { p -> row.addView(PersonTile(ui).apply { bind(p.getString("name"), p.text("photo"), p.text("role")); this.tag = "p${p.getString("name")}${p.text("role")}" }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)) }
            repeat(7 - some.size) { row.addView(View(ui), LinearLayout.LayoutParams(0, 1, 1f)) }
            below.put(row, MATCH_PARENT, gap = if (i == 0) 6 else 12)
            (row.layoutParams as LinearLayout.LayoutParams).marginEnd = ui.dp(MainActivity.EDGE - 8)
        }
    }

    /** The episodes of a season side by side. A long press marks one as watched. */
    private inner class Episodes(private val card: Card, private val all: List<Film>, private val seen: (Film) -> Boolean, private val mark: (Film, Boolean) -> Unit) : RecyclerView.Adapter<Hold>() {
        override fun getItemCount() = all.size
        override fun onCreateViewHolder(parent: ViewGroup, type: Int) = Hold(One())
        override fun onBindViewHolder(hold: Hold, at: Int) = (hold.itemView as One).bind(all[at])

        inner class One : Tile(ui) {
            private val frame = Framed(ui)
            private val badge = ImageView(ui).apply { setImageDrawable(ui.icon(R.drawable.i_check, 10, Look.ON_PAPER)); setPadding(dp(4), dp(4), dp(4), dp(4)); background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Look.PAPER) } }
            private val back = View(ui).apply { setBackgroundColor(Color.argb(66, 255, 255, 255)) }
            private val bar = View(ui).apply { setBackgroundColor(Look.GILT) }
            private val number = ui.label("", 11f, Look.SOFT)
            private val name = ui.label("", 13f, face = Look.medium)
            private val about = ui.label("", 11.5f, Look.SOFT, lines = 3).apply { setLineSpacing(ui.dp(2).toFloat(), 1f) }
            private val when_ = ui.label("", 11f, Look.SOFT)
            private lateinit var film: Film

            init {
                frame.inner.addView(badge, FrameLayout.LayoutParams(dp(18), dp(18), Gravity.END or Gravity.TOP).apply { setMargins(0, dp(6), dp(6), 0) })
                frame.inner.addView(back, FrameLayout.LayoutParams(MATCH_PARENT, dp(2.5f), Gravity.BOTTOM))
                frame.inner.addView(bar, FrameLayout.LayoutParams(0, dp(2.5f), Gravity.BOTTOM))
                put(frame, dp(177 + 2 * GAP), dp(100 + 2 * GAP))
                text(number, 3); text(name, 3); text(about, 4); text(when_, 4)
                layoutParams = RecyclerView.LayoutParams(dp(177 + 2 * GAP), WRAP_CONTENT)
                setOnFocusChangeListener { _, on -> frame.on(on) }
                setOnClickListener { ui.play(card, film.path) }
                setOnLongClickListener { mark(film, !seen(film)); true }
            }

            fun bind(f: Film) {
                film = f
                tag = f.path
                val watched = seen(f)
                val veiled = ui.veiled(watched, f.position)
                val several = (f.last ?: 0) > (f.episode ?: 0)
                val blur = android.os.Build.VERSION.SDK_INT >= 31
                // Strong enough that neither a face nor a word can be made out.
                if (blur) frame.picture.setRenderEffect(if (veiled) android.graphics.RenderEffect.createBlurEffect(dp(13).toFloat(), dp(13).toFloat(), android.graphics.Shader.TileMode.CLAMP) else null)
                frame.show(ui.app, f.still.takeIf { !veiled || blur }, "w300", f.code ?: "")
                badge.visibility = if (watched) View.VISIBLE else View.GONE
                back.visibility = if (f.position > 0) View.VISIBLE else View.GONE
                bar.layoutParams = bar.layoutParams.apply { width = if (f.position > 0 && f.duration > 0) (dp(177) * (f.position / f.duration)).toInt() else 0 }
                number.text = "Episode ${f.episode}" + if (several) "–${f.last}" else ""
                contentDescription = number.text
                name.text = if (veiled) "" else f.name ?: f.path.substringAfterLast('/')
                about.text = if (veiled) "" else f.overview
                when_.text = listOfNotNull(f.aired?.let(::date), f.runtime?.let(::length)).joinToString(", ")
                for (v in listOf(name, about)) v.visibility = if (v.text.isNullOrEmpty()) View.GONE else View.VISIBLE
            }
        }
    }

    private fun date(iso: String): String = runCatching { java.text.SimpleDateFormat("d MMM yyyy", java.util.Locale.UK).format(java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US).parse(iso)!!) }.getOrDefault(iso)
}
