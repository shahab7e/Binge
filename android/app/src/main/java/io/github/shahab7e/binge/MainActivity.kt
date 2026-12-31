package io.github.shahab7e.binge

import android.animation.ArgbEvaluator
import android.animation.ValueAnimator
import android.app.Activity
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import org.json.JSONObject

/** Something to look at beside the menu. It stays alive while others lie over it, with its place and its focus. */
abstract class Screen(val ui: MainActivity) {
    abstract val view: View
    /** The entry of the menu this belongs to. */
    open val tab: String? = null
    /** How far the page has moved up; the picture behind it moves along. */
    var scrolled = 0
        set(value) { field = value; ui.moved(this) }
    var focus: View? = null
    /** Sets the picture or the tint of the room. */
    abstract fun room()
    /** The library may have changed. */
    open fun refresh() {}
    open fun close() {}
    /** What gets the focus at first. */
    open fun first(): View? = null
    /** Moves to the beginning. False if it is there already. */
    open fun toTop(): Boolean = false
}

/** The frame of the app, laid out like the desktop version: the menu at the left, a screen beside it, and the large picture beneath both. */
class MainActivity : Activity() {
    lateinit var app: App
        private set
    val main = Handler(Looper.getMainLooper())
    private lateinit var root: FrameLayout
    private lateinit var behind: FrameLayout
    private lateinit var pictures: List<ImageView>
    private lateinit var stage: FrameLayout
    private lateinit var rail: Rail
    private val stack = ArrayList<Screen>()
    private val home by lazy { HomeScreen(this) }
    private var panel: View? = null
    private var beforePanel: View? = null

    var cards: Map<Long, Card> = emptyMap()
        private set
    /** Films and series, the newest first; clips and courses are apart. */
    var titles: List<Card> = emptyList()
        private set
    var others: List<Card> = emptyList()
        private set
    var going: List<Going> = emptyList()
        private set
    var places = -1
        private set
    private val prefs by lazy { getSharedPreferences("look", MODE_PRIVATE) }
    var hideSpoilers: Boolean
        get() = prefs.getBoolean("spoilers", true)
        set(value) = prefs.edit().putBoolean("spoilers", value).apply()
    /** Hidden unless the user turns it off: what happens in episodes not seen yet. One that was begun is no longer a surprise. */
    fun veiled(watched: Boolean, position: Double) = hideSpoilers && !watched && position <= 0

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        app = App.of(this)
        Look.prepare(this)
        root = FrameLayout(this).apply { setBackgroundColor(Look.tone.ground) }
        pictures = List(2) { ImageView(this).apply { scaleType = ImageView.ScaleType.FIT_XY; alpha = 0f } }
        behind = FrameLayout(this).apply { pictures.forEach { addView(it, FrameLayout.LayoutParams(MATCH_PARENT, 0)) } }
        root.addView(behind, MATCH_PARENT, MATCH_PARENT)
        // Decided before the focus moves, so that the ring is never seen where it does not stay: only the left key
        // leads to the menu, and there straight to the page that is open.
        stage = object : FrameLayout(this) {
            override fun focusSearch(focused: View?, direction: Int): View? {
                val next = super.focusSearch(focused, direction)
                if (next == null || !inside(next, rail)) return next
                return if (direction == View.FOCUS_LEFT) rail.current() else android.view.FocusFinder.getInstance().findNextFocus(this, focused, direction)
            }
        }.apply { clipChildren = false }
        root.addView(stage, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT).apply { marginStart = dp(RAIL) })
        rail = Rail()
        root.addView(rail, FrameLayout.LayoutParams(dp(RAIL), MATCH_PARENT))
        setContentView(root)
        // The menu is entered at the page that is open, whatever stood nearest.
        root.viewTreeObserver.addOnGlobalFocusChangeListener { old, new ->
            if (new == null) return@addOnGlobalFocusChangeListener
            if (inside(new, stage)) stack.lastOrNull()?.focus = new
            else if (!turning && old != null && inside(new, rail) && inside(old, stage)) {
                // Only the left key leads to the menu. Where a page ends, up and down stay where they are.
                val to = if (lastKey == KeyEvent.KEYCODE_DPAD_UP || lastKey == KeyEvent.KEYCODE_DPAD_DOWN) old else rail.current()
                if (to !== new) to.post { to.requestFocus() }
            }
        }
        // Something always has the focus, or the remote control would do nothing.
        root.viewTreeObserver.addOnGlobalLayoutListener { if (!turning && panel == null && hasWindowFocus() && tries == 0 && currentFocus.let { it == null || !it.isShown }) root.post { if (!turning && panel == null && !settled()) enter() } }
        app.watchers += watcher
        app.follow()
        show(home, clear = true)
        load(first = true)
    }

    private fun inside(view: View, parent: View): Boolean { var v: Any? = view; while (v is View) { if (v === parent) return true; v = v.parent }; return false }

    /** After a film Home begins at its top again, with what was just watched. */
    private var played = false
    override fun onStart() { super.onStart(); if (played) { played = false; home.again = true }; if (places >= 0) { load(); if (app.waiting) app.refresh() } }
    override fun onDestroy() { app.watchers -= watcher; (stack + home).distinct().forEach { it.close() }; super.onDestroy() }

    // ------------------------------------------------------------ the library
    private var lastLoad = 0L
    private val watcher: () -> Unit = {
        rail.say(app.status ?: app.problems.firstOrNull())
        val now = android.os.SystemClock.elapsedRealtime()
        if (app.status == null || now - lastLoad > 6000) { lastLoad = now; load() }
    }

    fun load(first: Boolean = false) = app.ask({ Triple(Core.list("cards").map(::Card), Core.list("resume").map(::Going), Core.list("sources").size) }, { rail.say(it) }) { (all, resume, places) ->
        cards = all.associateBy { it.id }
        titles = all.filter { !it.other }
        others = all.filter { it.other }
        going = resume
        this.places = places
        rail.fill()
        home.refresh()
        stack.lastOrNull()?.takeIf { it !== home }?.refresh()
        if (first && places > 0) main.postDelayed({ app.refresh() }, 1500)
        if (first) { Log.i("Binge", "home with ${all.size} titles"); reportFullyDrawn(); if (currentFocus == null || inside(currentFocus!!, rail)) enter() }
    }

    // ------------------------------------------------------------ from screen to screen
    private var turning = false
    private var lastKey = 0

    fun go(screen: Screen) = show(screen)
    fun top(tab: String) {
        if (tab != "Home") Look.tone = Tone.of(tab)
        show(screenOf(tab), clear = true)
    }
    private fun screenOf(tab: String) = when (tab) {
        "Home" -> home
        "Search" -> SearchScreen(this)
        "Films" -> BrowseScreen(this, "Films", tab) { !it.show }
        "Series" -> BrowseScreen(this, "Series", tab) { it.show }
        "Collections" -> CollectionsScreen(this)
        "Other videos" -> BrowseScreen(this, "Other videos", tab) { true }
        "Support" -> SupportScreen(this)
        else -> SettingsScreen(this)
    }

    private fun show(screen: Screen, clear: Boolean = false) {
        turning = true
        if (clear) { stack.filter { it !== screen }.forEach { it.close() }; stack.clear() }
        stack += screen
        put(screen)
    }

    private fun back() {
        if (stack.size > 1) {
            turning = true
            stack.removeAt(stack.lastIndex).close()
            put(stack.last())
        } else if (stack.last() !== home) top("Home")
        else home.toTop()
    }
    private fun canGoBack() = panel != null || stack.size > 1 || stack.lastOrNull() !== home || home.scrolled > 0

    private fun put(screen: Screen) {
        val focus = screen.focus
        stage.removeAllViews()
        stage.addView(screen.view, MATCH_PARENT, MATCH_PARENT)
        rail.mark(screen.tab)
        moved(screen)
        screen.room()
        screen.focus = focus
        screen.refresh() // may begin at the top again, and then forgets the old place
        val back = screen.focus
        screen.view.post {
            if (stack.lastOrNull() === screen) { screen.focus = back; enter() }
            turning = false
        }
    }

    /** Puts the focus into the screen: where it was, or at its beginning. */
    private fun enter() {
        val screen = stack.lastOrNull() ?: return
        parked = false
        val old = screen.focus?.takeIf { it.isAttachedToWindow && it.isShown && it.isFocusable && inside(it, stage) }
        if (old?.requestFocus() == true) return
        val first = screen.first()?.takeIf { it.isAttachedToWindow }
        // A list that was just filled has its first tile a moment later.
        if (first == null && tries < 8) { tries++; parked = true; screen.view.postDelayed({ if (!showing(screen) || panel != null || settled()) tries = 0 else enter() }, 60); return }
        tries = 0
        if (first?.requestFocus() == true) return
        if (screen.view.getFocusables(View.FOCUS_DOWN).firstOrNull { it.isClickable || it is android.widget.EditText }?.requestFocus() != true) { parked = true; rail.current().requestFocus() }
    }
    /** Something one can see and press has the focus. A list as a whole does not count, unless the page is nothing but text. */
    private fun settled(): Boolean {
        val now = currentFocus ?: return false
        return now.isShown && !astray(now) && !(parked && inside(now, rail)) && (now.isClickable || now is android.widget.EditText || now === stack.lastOrNull()?.first())
    }
    /** It has the focus, but the page came to rest somewhere else: nobody can see where they are. */
    private fun astray(view: View): Boolean {
        if (!inside(view, stage) || view.getGlobalVisibleRect(android.graphics.Rect())) return false
        var v: Any? = view.parent
        while (v is View) { if (v is androidx.recyclerview.widget.RecyclerView && v.scrollState != androidx.recyclerview.widget.RecyclerView.SCROLL_STATE_IDLE) return false; v = v.parent }
        return true
    }
    /** The page has moved to its beginning, and the focus goes there too. */
    fun begin(screen: Screen) { screen.focus = null; screen.view.post { if (showing(screen) && panel == null) enter() } }
    /** The focus waits in the menu, because the page has nothing to give it yet. */
    private var parked = false
    private var tries = 0
    /** For screens that fill themselves a moment after they were opened. */
    fun ready(screen: Screen) = screen.view.post { if (showing(screen) && panel == null && !settled()) enter() }

    fun showing(screen: Screen) = stack.lastOrNull() === screen
    fun moved(screen: Screen) { if (stack.lastOrNull() === screen) behind.translationY = -screen.scrolled.toFloat() }

    override fun onRequestPermissionsResult(code: Int, names: Array<String>, answers: IntArray) {
        super.onRequestPermissionsResult(code, names, answers)
        (stack.lastOrNull() as? SettingsScreen)?.answered(answers.firstOrNull() == android.content.pm.PackageManager.PERMISSION_GRANTED)
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val down = event.action == KeyEvent.ACTION_DOWN
        // While a page is on its way the focus waits in the menu. A second press meant the page, not the menu.
        if ((event.keyCode == KeyEvent.KEYCODE_DPAD_CENTER || event.keyCode == KeyEvent.KEYCODE_ENTER) && panel == null && (turning || tries > 0 || parked) && currentFocus?.let { inside(it, rail) } == true) return true
        if (down) { lastKey = event.keyCode; parked = false }
        if (event.keyCode == KeyEvent.KEYCODE_BACK && canGoBack()) {
            if (!down) if (panel != null) closePanel() else back()
            return true
        }
        if (panel == null && down && currentFocus?.let { inside(it, rail) } == true) when (event.keyCode) {
            KeyEvent.KEYCODE_DPAD_RIGHT -> { enter(); return true }
            KeyEvent.KEYCODE_DPAD_UP -> { rail.move(-1); return true }
            KeyEvent.KEYCODE_DPAD_DOWN -> { rail.move(1); return true }
        }
        if (panel == null && down) currentFocus?.takeIf(::astray)?.let { it.requestRectangleOnScreen(android.graphics.Rect(0, 0, it.width, it.height), true) }
        return super.dispatchKeyEvent(event)
    }

    // ------------------------------------------------------------ the room
    private var wanted: Any? = null
    private var front = 0

    /** The large picture of a title behind the page, and its colour all around. */
    fun room(card: Card, tall: Boolean) {
        val turn = Any().also { wanted = it }
        app.pictures.art(card.backdrop, card.title, tall) { art ->
            if (wanted !== turn) return@art
            tint(art.tone)
            val old = pictures[front]
            val height = resources.displayMetrics.widthPixels * art.picture.height / art.picture.width
            if (old.tag === art.picture && old.alpha == 1f) return@art
            front = 1 - front
            pictures[front].apply {
                animate().cancel()
                layoutParams = layoutParams.apply { this.height = height }
                tag = art.picture
                setImageBitmap(art.picture)
                alpha = 0f
                bringToFront()
                animate().alpha(1f).setDuration(420).withEndAction { if (pictures[front] !== old) { old.alpha = 0f; old.setImageDrawable(null); old.tag = null } }.start()
            }
        }
    }
    /** A page without a picture has a steady tint of its own. */
    fun room(tone: Tone) {
        wanted = null
        tint(tone)
        pictures.forEach { p -> p.tag = null; p.animate().cancel(); p.animate().alpha(0f).setDuration(260).withEndAction(null).start() }
    }

    private var fading: ValueAnimator? = null
    private fun tint(tone: Tone) {
        val from = (root.background as? android.graphics.drawable.ColorDrawable)?.color ?: Look.tone.ground
        Look.tone = tone
        fading?.cancel()
        if (from == tone.ground) return
        fading = ValueAnimator.ofObject(ArgbEvaluator(), from, tone.ground).apply { duration = 420; addUpdateListener { root.setBackgroundColor(it.animatedValue as Int) }; start() }
    }

    // ------------------------------------------------------------ choices
    /** A list at the right, for what is a drop-down on the desktop. */
    fun choose(title: String, options: List<String>, at: Int, pick: (Int) -> Unit) {
        closePanel()
        beforePanel = currentFocus
        val list = column()
        list.put(label(title, 15f, face = Look.medium).apply { setPadding(dp(GAP + 4), 0, 0, dp(6)) })
        options.forEachIndexed { i, option -> list.put(button(option, if (i == at) Kind.CHOSEN else Kind.QUIET) { closePanel(); pick(i) }, MATCH_PARENT) }
        val scroll = ScrollView(this).apply {
            isVerticalScrollBarEnabled = false
            clipToPadding = false
            setPadding(dp(12), dp(16), dp(12), dp(16))
            background = android.graphics.drawable.GradientDrawable().apply { setColor(Look.tone.band); cornerRadius = dp(14).toFloat(); setStroke(2, Look.tone.band3) }
            addView(list)
        }
        panel = FrameLayout(this).apply {
            setBackgroundColor(Color.argb(120, 0, 0, 0))
            addView(scroll, FrameLayout.LayoutParams(dp(260), WRAP_CONTENT, Gravity.END or Gravity.CENTER_VERTICAL).apply { setMargins(0, dp(24), dp(26), dp(24)) })
        }
        rail.descendantFocusability = LinearLayout.FOCUS_BLOCK_DESCENDANTS
        stage.descendantFocusability = FrameLayout.FOCUS_BLOCK_DESCENDANTS
        root.addView(panel, MATCH_PARENT, MATCH_PARENT)
        list.getChildAt(at + 1)?.let { it.post { it.requestFocus() } }
    }
    private fun closePanel() {
        val old = panel ?: return
        panel = null
        rail.descendantFocusability = LinearLayout.FOCUS_BEFORE_DESCENDANTS
        stage.descendantFocusability = FrameLayout.FOCUS_BEFORE_DESCENDANTS
        beforePanel?.requestFocus()
        root.removeView(old)
    }

    // ------------------------------------------------------------ playing
    fun play(card: Card, path: String, fromStart: Boolean = false) {
        played = true
        if (!card.show) return PlayerActivity.start(this, listOf(path to card.title), fromStart = fromStart)
        app.ask({ Core.call("details", "id" to card.id) as JSONObject }) { d ->
            val episodes = d.getJSONArray("files").objects().map(::Film)
            val here = episodes.firstOrNull { it.path == path }
            // One file for each episode, in the quality that was chosen.
            val list = episodes.groupBy { it.season to it.episode }.map { (_, versions) -> versions.firstOrNull { it.path == path } ?: versions.firstOrNull { it.resolution == here?.resolution } ?: versions.first() }
            PlayerActivity.start(this, list.map { it.path to listOfNotNull(card.title, it.code).joinToString(", ") }, list.indexOfFirst { it.path == path }.coerceAtLeast(0), fromStart)
        }
    }

    // ------------------------------------------------------------ the menu
    private inner class Rail : LinearLayout(this@MainActivity) {
        private val status = label("", 10.5f, Look.SOFT, lines = 5)
        private val upper = column()
        private val entries = LinkedHashMap<String, android.widget.TextView>()
        private var now = "Home"

        init {
            orientation = VERTICAL
            setPadding(dp(9 - GAP), dp(17), dp(9 - GAP), dp(12))
            put(label("Binge", 16.5f, face = Look.bold).apply {
                gravity = Gravity.CENTER_VERTICAL
                setCompoundDrawables(icon(R.drawable.i_mark, 19), null, null, null)
                compoundDrawablePadding = dp(8)
                setPadding(dp(8 + GAP), dp(6), 0, dp(6))
            })
            put(upper, MATCH_PARENT, gap = 8)
            addView(View(context), LayoutParams(0, 0, 1f))
            put(status.apply { setPadding(dp(8 + GAP), 0, dp(6), dp(5)) }, MATCH_PARENT)
            for ((name, icon) in listOf("Support" to R.drawable.i_heart, "Settings" to R.drawable.i_settings)) put(entry(name, icon), MATCH_PARENT)
            fill()
        }

        fun fill() {
            val names = listOfNotNull("Search" to R.drawable.i_search, "Home" to R.drawable.i_compass, "Films" to R.drawable.i_clapperboard, "Series" to R.drawable.i_tv, "Collections" to R.drawable.i_layers, ("Other videos" to R.drawable.i_shapes).takeIf { others.isNotEmpty() })
            if (upper.childCount == names.size) return
            upper.removeAllViews()
            names.forEach { (name, icon) -> upper.put(entry(name, icon), MATCH_PARENT) }
            mark(now)
        }

        private fun entry(name: String, icon: Int) = label(name, 13.5f, Look.INK, Look.regular).apply {
            isFocusable = true
            isClickable = true
            gravity = Gravity.CENTER_VERTICAL
            setTag(icon)
            setOnClickListener { if (now != name || stack.size > 1) top(name) else enter() }
            compoundDrawablePadding = dp(10)
            entries[name] = this
            paint(this, false)
        }
        private fun paint(view: android.widget.TextView, on: Boolean) = view.apply {
            dress(if (on) Kind.PLAIN else Kind.QUIET, 7f)
            setPadding(dp(8 + GAP), dp(6.5f + GAP), dp(4), dp(6.5f + GAP))
            typeface = if (on) Look.medium else Look.regular
            setTextColor(if (on) Look.INK else ink(84))
            setCompoundDrawables(icon(tag as Int, 15, if (on) Look.GILT else ink(84)), null, null, null)
        }

        fun mark(name: String?) {
            entries[now]?.let { paint(it, false) }
            if (name != null) now = name
            entries[now]?.let { paint(it, true) }
        }
        /** Up and down stay within the menu. */
        fun move(by: Int) {
            val all = (0 until upper.childCount).map(upper::getChildAt) + listOf("Support", "Settings").mapNotNull { entries[it] }
            all.getOrNull(all.indexOf(findFocus()) + by)?.requestFocus()
        }
        fun current(): View = entries[now] ?: entries.values.first()
        fun say(text: String?) { status.text = text }
    }

    companion object {
        /** The width of the menu, and the room between it and the page. */
        const val RAIL = 148
        const val EDGE = 26
    }
}
