package io.github.shahab7e.binge

import android.content.Context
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
import android.widget.TextView
import androidx.recyclerview.widget.GridLayoutManager
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView

/** A picture with rounded corners. Without one, the title is set on a tone of its own, as in the desktop version. */
class Framed(context: Context, private val radius: Float = 6f, private val round: Boolean = false) : FrameLayout(context) {
    private val words = context.label("", 15f, face = Look.bold, lines = 4)
    val picture = ImageView(context).apply { scaleType = ImageView.ScaleType.CENTER_CROP }
    val inner = FrameLayout(context)
    private var named: String? = null

    init {
        setPadding(dp(GAP), dp(GAP), dp(GAP), dp(GAP))
        inner.outlineProvider = if (round) object : android.view.ViewOutlineProvider() { override fun getOutline(v: View, o: android.graphics.Outline) = o.setOval(0, 0, v.width, v.height) } else Look.round(dp(radius).toFloat())
        inner.clipToOutline = true
        words.setPadding(dp(9), dp(9), dp(9), dp(11))
        inner.addView(words.apply { gravity = if (round) Gravity.CENTER else Gravity.BOTTOM or Gravity.START }, MATCH_PARENT, MATCH_PARENT)
        inner.addView(picture, MATCH_PARENT, MATCH_PARENT)
        addView(inner, MATCH_PARENT, MATCH_PARENT)
    }

    fun show(app: App, path: String?, size: String, title: String) {
        if (named != title) {
            named = title
            val tone = Tone.of(title)
            words.text = if (round) title.split(' ').filter { it.isNotEmpty() }.take(2).joinToString("") { it.take(1) } else title
            words.setTextColor(if (round) Look.SOFT else Look.INK)
            inner.background = if (round) GradientDrawable().apply { setColor(ink(12)) }
            else GradientDrawable(GradientDrawable.Orientation.TL_BR, intArrayOf(Tone.oklch(0.47f, 0.09f, tone.h), Tone.oklch(0.27f, 0.072f, tone.h + 24)))
        }
        words.visibility = VISIBLE
        app.pictures.show(path, size, picture) { if (it) words.visibility = INVISIBLE }
    }

    /** Keeps the title clear of what else stands at the foot of the picture. */
    fun raise(by: Int) = words.setPadding(dp(9), dp(9), dp(9), dp(by))

    fun on(focused: Boolean) {
        background = if (focused) context.ring(radius, round) else null
        // The ring sets a padding of its own.
        setPadding(dp(GAP), dp(GAP), dp(GAP), dp(GAP))
        val size = if (focused) 1.045f else 1f
        animate().scaleX(size).scaleY(size).setDuration(160).start()
    }
}

private fun Context.badge() = ImageView(this).apply {
    setImageDrawable(icon(R.drawable.i_check, 9, Look.ON_PAPER))
    setPadding(dp(3), dp(3), dp(3), dp(3))
    background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Look.PAPER) }
    contentDescription = "Watched"
}

/** Presses and focus for a tile that consists of a picture and lines of text. */
abstract class Tile(context: Context) : LinearLayout(context) {
    init { orientation = VERTICAL; isFocusable = true; isClickable = true; clipChildren = false; clipToPadding = false }
    protected fun text(view: TextView, gap: Number) = put(view.apply { setPadding(dp(GAP), 0, dp(GAP), 0) }, MATCH_PARENT, gap = gap)
}

class PosterTile(private val ui: MainActivity, width: Int = 111) : Tile(ui) {
    private val frame = Framed(ui)
    private val seen = ui.badge()
    private val title = ui.label("", 12.5f)
    private val sub = ui.label("", 11f)
    private var card: Card? = null

    init {
        frame.inner.addView(seen, FrameLayout.LayoutParams(dp(15), dp(15), Gravity.END or Gravity.BOTTOM).apply { setMargins(0, 0, dp(5), dp(5)) })
        put(frame, dp(width + 2 * GAP), dp(width * 1.5f + 2 * GAP))
        text(title, 3)
        text(sub, 4)
        layoutParams = RecyclerView.LayoutParams(dp(width + 2 * GAP), WRAP_CONTENT)
        setOnFocusChangeListener { _, on -> frame.on(on) }
        setOnClickListener { card?.let { ui.go(TitleScreen(ui, it)) } }
    }

    fun bind(new: Card) {
        card = new
        contentDescription = new.title
        frame.show(ui.app, new.poster, "w342", new.title)
        seen.visibility = if (new.unwatched == 0) View.VISIBLE else View.GONE
        title.text = new.title
        sub.setTextColor(Look.SOFT)
        sub.text = if (new.show && new.unwatched > 0) "${new.unwatched} to watch" else new.year?.toString() ?: if (!new.known) "Not identified" else ""
    }
}

/** A video that was begun, or the next episode. */
class GoingTile(private val ui: MainActivity) : Tile(ui) {
    private val frame = Framed(ui)
    private val left = ui.label("", 11.5f, face = Look.medium)
    private val back = View(ui)
    private val bar = View(ui)
    private val title = ui.label("", 12.5f, face = Look.medium)
    private val sub = ui.label("", 11f, Look.SOFT)
    private var pressed: () -> Unit = {}
    var focused: () -> Unit = {}

    init {
        frame.raise(30)
        left.apply {
            gravity = Gravity.BOTTOM
            setCompoundDrawables(ui.icon(R.drawable.i_play_full, 10), null, null, null)
            compoundDrawablePadding = dp(5)
        }
        frame.inner.addView(View(ui).apply { background = GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, intArrayOf(Color.TRANSPARENT, Color.TRANSPARENT, Color.argb(200, 6, 4, 5))) }, MATCH_PARENT, MATCH_PARENT)
        frame.inner.addView(left, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM).apply { setMargins(dp(8), 0, dp(8), dp(9)) })
        frame.inner.addView(back.apply { setBackgroundColor(Color.argb(66, 255, 255, 255)) }, FrameLayout.LayoutParams(MATCH_PARENT, dp(2.5f), Gravity.BOTTOM))
        frame.inner.addView(bar.apply { setBackgroundColor(Look.GILT) }, FrameLayout.LayoutParams(0, dp(2.5f), Gravity.BOTTOM))
        put(frame, dp(WIDTH + 2 * GAP), dp(100 + 2 * GAP))
        text(title, 3)
        text(sub, 4)
        layoutParams = RecyclerView.LayoutParams(dp(WIDTH + 2 * GAP), WRAP_CONTENT)
        setOnFocusChangeListener { _, on -> frame.on(on); if (on) focused() }
        setOnClickListener { pressed() }
    }

    fun bind(card: Card, going: Going, press: () -> Unit) {
        pressed = press
        contentDescription = card.title
        frame.show(ui.app, going.still?.takeIf { !ui.veiled(false, going.position) } ?: card.backdrop ?: card.poster, "w300", card.title)
        left.text = going.left
        val share = if (going.duration > 0) (going.position / going.duration).coerceIn(0.0, 1.0) else 0.0
        back.visibility = if (share > 0) View.VISIBLE else View.GONE
        bar.layoutParams = bar.layoutParams.apply { width = (dp(WIDTH) * share).toInt() }
        title.text = card.title
        sub.text = going.code?.let { code -> listOfNotNull(code, going.name?.takeIf { !ui.veiled(false, going.position) }).joinToString(", ") } ?: ""
    }
    private companion object { const val WIDTH = 177 }
}

class PersonTile(private val ui: MainActivity, width: Int = 84) : Tile(ui) {
    private val frame = Framed(ui, round = true)
    private val name = ui.label("", 12f, face = Look.medium, lines = 2)
    private val under = ui.label("", 11f, Look.SOFT, lines = 2)
    private var who = ""

    init {
        gravity = Gravity.CENTER_HORIZONTAL
        put(frame, dp(width + 2 * GAP), dp(width + 2 * GAP))
        text(name.apply { gravity = Gravity.CENTER_HORIZONTAL }, 4)
        text(under.apply { gravity = Gravity.CENTER_HORIZONTAL }, 3)
        layoutParams = RecyclerView.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        setOnFocusChangeListener { _, on -> frame.on(on) }
        setOnClickListener { ui.go(PersonScreen(ui, who)) }
    }
    fun bind(name: String, photo: String?, under: String?) {
        who = name
        contentDescription = name
        this.name.text = name
        this.under.text = under
        this.under.visibility = if (under == null) View.GONE else View.VISIBLE
        frame.show(ui.app, photo, "w185", name)
    }
}

class Hold(view: View) : RecyclerView.ViewHolder(view)

/** One horizontal row with a heading. */
class Shelf(val name: String, val going: List<Pair<Card, Going>> = emptyList(), val cards: List<Card> = emptyList(), val more: (() -> Unit)? = null)

/** A page of rows below a header, which is part of the page and moves with it. */
class Shelves(private val ui: MainActivity, private val screen: Screen, private val header: View) : RecyclerView(ui) {
    private var shelves = emptyList<Shelf>()
    var reached: (Int) -> Unit = {}
    private val spare = RecycledViewPool().apply { setMaxRecycledViews(0, 30); setMaxRecycledViews(1, 10) }
    private val rows = Rows()

    init {
        layoutManager = object : LinearLayoutManager(ui) {
            /** The row with the focus comes to a steady place. The first one stays below the header, where the page begins. */
            override fun requestChildRectangleOnScreen(parent: RecyclerView, child: View, rect: android.graphics.Rect, immediate: Boolean, focused: Boolean): Boolean {
                val at = getPosition(child)
                val want = when (at) {
                    0 -> 0
                    1 -> minOf(header.height, parent.height - child.height - dp(8)).coerceAtLeast(dp(20)).let { if (shelves.firstOrNull()?.going?.isNotEmpty() == true) header.height else it }
                    else -> dp(20)
                }
                val by = child.top - want
                if (by == 0) return false
                if (immediate) parent.scrollBy(0, by) else parent.smoothScrollBy(0, by, null, 240)
                return true
            }
            override fun calculateExtraLayoutSpace(state: State, extra: IntArray) { extra[0] = dp(200); extra[1] = dp(260) }
        }
        isFocusable = false
        itemAnimator = null
        clipToPadding = false
        clipChildren = false
        setPadding(0, 0, 0, dp(330))
        adapter = rows
        addOnScrollListener(object : OnScrollListener() {
            override fun onScrolled(list: RecyclerView, dx: Int, dy: Int) { screen.scrolled = if (header.isAttachedToWindow && header.parent === list) -header.top else maxOf(screen.scrolled, header.height) }
        })
    }

    fun set(new: List<Shelf>) {
        val same = new.size == shelves.size && new.indices.all { new[it].name == shelves[it].name }
        shelves = new
        // Rows stay in place while pictures arrive, and with them the focus.
        if (same) for (i in new.indices) (findViewHolderForAdapterPosition(i + 1)?.itemView as? Row)?.bind(new[i], keep = true) ?: rows.notifyItemChanged(i + 1)
        else rows.change()
    }
    fun first(): View? = (layoutManager?.findViewByPosition(1) as? Row)?.first()
    fun toTop() { stopScroll(); (layoutManager as LinearLayoutManager).scrollToPositionWithOffset(0, 0); screen.scrolled = 0 }

    private inner class Rows : Adapter<Hold>() {
        private var count = 0
        init { setHasStableIds(true) }
        /** The header itself never changes, so it keeps its views and the focus. */
        fun change() { val old = count; count = shelves.size; if (old > 0) notifyItemRangeRemoved(1, old); if (count > 0) notifyItemRangeInserted(1, count) }
        override fun getItemCount() = 1 + count
        override fun getItemViewType(at: Int) = if (at == 0) 0 else 1
        override fun getItemId(at: Int) = if (at == 0) -1L else shelves[at - 1].name.hashCode().toLong()
        override fun onCreateViewHolder(parent: ViewGroup, type: Int) = if (type == 0) Hold(header).apply { setIsRecyclable(false) } else Hold(Row())
        override fun onBindViewHolder(hold: Hold, at: Int) { if (at > 0) (hold.itemView as Row).bind(shelves[at - 1], keep = false) }
    }

    private inner class Row : LinearLayout(ui) {
        private val head = ui.label("", 16f, face = Look.medium)
        private val list = RecyclerView(ui)
        private val tiles = Tiles()
        init {
            orientation = VERTICAL
            layoutParams = LayoutParams(MATCH_PARENT, WRAP_CONTENT)
            clipChildren = false
            clipToPadding = false
            setPadding(0, 0, 0, dp(18))
            put(head.apply { setPadding(dp(MainActivity.EDGE), dp(3), 0, 0) })
            put(list, MATCH_PARENT, gap = 6)
            list.layoutManager = LinearLayoutManager(ui, HORIZONTAL, false).apply { initialPrefetchItemCount = 6 }
            list.isFocusable = false
            list.setRecycledViewPool(spare)
            list.itemAnimator = null
            list.clipToPadding = false
            list.clipChildren = false
            list.setPadding(dp(MainActivity.EDGE - GAP), 0, dp(MainActivity.EDGE), 0)
            list.addItemDecoration(Space(dp(11 - 2 * GAP), 0))
            list.adapter = tiles
        }
        fun bind(shelf: Shelf, keep: Boolean) { head.text = shelf.name; tiles.set(shelf, keep) }
        fun first(): View? = list.layoutManager?.findViewByPosition(0)
    }

    private inner class Tiles : Adapter<Hold>() {
        private var shelf = Shelf("")
        private fun key(s: Shelf, at: Int) = s.going.getOrNull(at)?.first?.id ?: s.cards.getOrNull(at)?.id ?: -1L
        fun set(new: Shelf, keep: Boolean) {
            val old = shelf
            val before = itemCount
            shelf = new
            if (keep && before == itemCount && (0 until before).all { key(old, it) == key(new, it) }) notifyItemRangeChanged(0, itemCount, "same") else notifyDataSetChanged()
        }
        override fun getItemCount() = shelf.going.size + shelf.cards.size + if (shelf.more != null) 1 else 0
        override fun getItemViewType(at: Int) = if (shelf.going.isNotEmpty()) 1 else if (at < shelf.cards.size) 0 else 2
        override fun onCreateViewHolder(parent: ViewGroup, type: Int) = Hold(when (type) {
            0 -> PosterTile(ui)
            1 -> GoingTile(ui)
            else -> FrameLayout(ui).apply {
                layoutParams = LayoutParams(WRAP_CONTENT, ui.dp(167 + 2 * GAP))
                addView(ui.button("See all", Kind.PLAIN, R.drawable.i_chevron_right) { shelf.more?.invoke() }, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER_VERTICAL))
            }
        })
        override fun onBindViewHolder(hold: Hold, at: Int) {
            when (val v = hold.itemView) {
                is PosterTile -> v.bind(shelf.cards[at])
                is GoingTile -> {
                    val (card, going) = shelf.going[at]
                    v.bind(card, going) { ui.play(card, going.path) }
                    v.focused = { reached(at) }
                }
            }
        }
    }
}

class Space(private val x: Int, private val y: Int) : RecyclerView.ItemDecoration() {
    override fun getItemOffsets(out: android.graphics.Rect, view: View, parent: RecyclerView, state: RecyclerView.State) { out.set(0, 0, x, y) }
}

/** Posters and people in a grid below a header. */
class Wall(private val ui: MainActivity, private val screen: Screen, private val header: View) : RecyclerView(ui) {
    class Heading(val text: String)
    class Someone(val name: String, val photo: String?, val under: String?)
    private var items = emptyList<Any>()
    private val all = All()

    init {
        val grid = GridLayoutManager(ui, 42)
        grid.spanSizeLookup = object : GridLayoutManager.SpanSizeLookup() { override fun getSpanSize(at: Int) = when (if (at == 0) null else items[at - 1]) { is Card -> 7; is Someone -> 6; else -> 42 } }
        layoutManager = grid
        isFocusable = false
        itemAnimator = null
        clipToPadding = false
        clipChildren = false
        setPadding(dp(MainActivity.EDGE - GAP), dp(28), dp(MainActivity.EDGE - 12 + GAP), dp(40))
        addItemDecoration(Space(0, dp(12)))
        adapter = all
        addOnScrollListener(object : OnScrollListener() { override fun onScrolled(list: RecyclerView, dx: Int, dy: Int) { screen.scrolled = list.computeVerticalScrollOffset() } })
    }
    fun set(new: List<Any>) { all.change(new) }
    override fun requestChildFocus(child: View?, focused: View?) {
        super.requestChildFocus(child, focused)
        // Going back up shows the heading and the filters again.
        if (child != null && getChildAdapterPosition(child).let { it in 0..6 }) post { smoothScrollToPosition(0) }
    }

    private inner class All : Adapter<Hold>() {
        fun change(new: List<Any>) {
            val same = new.size == items.size && new.indices.all { key(new[it]) == key(items[it]) }
            val old = items.size
            items = new
            if (same) return notifyItemRangeChanged(1, new.size, "same")
            if (old > 0) notifyItemRangeRemoved(1, old)
            if (new.isNotEmpty()) notifyItemRangeInserted(1, new.size)
        }
        private fun key(item: Any): Any = when (item) { is Card -> item.id; is Someone -> item.name; is Heading -> item.text; else -> item }
        override fun getItemCount() = items.size + 1
        override fun getItemViewType(at: Int) = if (at == 0) 0 else when (items[at - 1]) { is Card -> 1; is Someone -> 2; else -> 3 }
        override fun onCreateViewHolder(parent: ViewGroup, type: Int) = when (type) {
            0 -> Hold(header.apply { layoutParams = LayoutParams(MATCH_PARENT, WRAP_CONTENT) }).apply { setIsRecyclable(false) }
            1 -> Hold(PosterTile(ui, 109))
            2 -> Hold(PersonTile(ui))
            else -> Hold(ui.label("", 16f, face = Look.medium).apply { setPadding(ui.dp(GAP), ui.dp(12), 0, 0); layoutParams = LayoutParams(MATCH_PARENT, WRAP_CONTENT) })
        }
        override fun onBindViewHolder(hold: Hold, at: Int) {
            if (at == 0) return
            when (val item = items[at - 1]) {
                is Card -> (hold.itemView as PosterTile).bind(item)
                is Someone -> (hold.itemView as PersonTile).bind(item.name, item.photo, item.under)
                is Heading -> (hold.itemView as TextView).text = item.text
            }
        }
    }
}

/** The name of a title: its own lettering where TMDB has one, else plain text. */
class NameView(private val ui: MainActivity, size: Float, private val wide: Int, private val high: Int) : FrameLayout(ui) {
    private val text = ui.label("", size, face = Look.bold, lines = 2)
    private val picture = ImageView(ui)
    private var now: String? = null
    init {
        text.letterSpacing = -0.025f
        addView(text, LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM))
        addView(picture, LayoutParams(0, 0, Gravity.BOTTOM))
    }
    fun show(name: String, logo: String?) {
        text.text = name
        contentDescription = name
        if (now == logo && logo != null) return
        now = logo
        picture.setImageDrawable(null)
        text.visibility = if (logo == null) VISIBLE else INVISIBLE
        ui.app.pictures.lettering(logo ?: return) { bitmap ->
            if (now != logo) return@lettering
            if (bitmap == null) { now = null; text.visibility = VISIBLE; return@lettering }
            val scale = minOf(dp(wide).toFloat() / bitmap.width, dp(high).toFloat() / bitmap.height)
            picture.layoutParams = LayoutParams((bitmap.width * scale).toInt(), (bitmap.height * scale).toInt(), Gravity.BOTTOM)
            picture.setImageBitmap(bitmap)
            text.visibility = GONE
        }
    }
}
