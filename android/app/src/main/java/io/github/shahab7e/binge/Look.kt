package io.github.shahab7e.binge

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Outline
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.graphics.fonts.Font
import android.graphics.fonts.FontFamily
import android.os.Build
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewOutlineProvider
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView

/** How things look. Built in code: no layout files to read and unfold when a screen opens. */
object Look {
    val INK = Color.rgb(248, 248, 250)
    val SOFT = Color.argb(178, 236, 238, 246)
    val PAPER = Color.rgb(244, 238, 220)
    val ON_PAPER = Color.rgb(30, 27, 18)
    val GILT = Color.rgb(232, 203, 136)
    val WARN = Color.rgb(240, 180, 120)
    /** The tint of the room that is on show. */
    var tone = Tone.NONE

    lateinit var regular: Typeface
    lateinit var medium: Typeface
    lateinit var bold: Typeface
    lateinit var subtitles: Typeface

    fun prepare(context: Context) {
        if (::regular.isInitialized) return
        regular = face(context, "Regular")
        medium = face(context, "Medium")
        bold = face(context, "Bold")
        subtitles = Typeface.createFromAsset(context.assets, "Vazirmatn-Medium.ttf")
    }

    /** The face of the desktop version, with Vazirmatn for Persian and Arabic names. */
    private fun face(context: Context, weight: String): Typeface {
        val latin = "ReadexPro-$weight.ttf"
        if (Build.VERSION.SDK_INT < 29) return Typeface.createFromAsset(context.assets, latin)
        fun family(file: String) = FontFamily.Builder(Font.Builder(context.assets, file).build()).build()
        return Typeface.CustomFallbackBuilder(family(latin)).addCustomFallback(family("Vazirmatn-$weight.ttf")).setSystemFallback("sans-serif").build()
    }

    fun round(radius: Float) = object : ViewOutlineProvider() {
        override fun getOutline(view: View, outline: Outline) = outline.setRoundRect(0, 0, view.width, view.height, radius)
    }
}

fun Context.dp(n: Number) = (n.toFloat() * resources.displayMetrics.density + 0.5f).toInt()
fun View.dp(n: Number) = context.dp(n)

fun Context.label(text: String = "", size: Float = 16f, color: Int = Look.INK, face: Typeface = Look.regular, lines: Int = 1) = TextView(this).apply {
    this.text = text
    textSize = size
    setTextColor(color)
    typeface = face
    includeFontPadding = false
    maxLines = lines
    ellipsize = TextUtils.TruncateAt.END
    textDirection = View.TEXT_DIRECTION_FIRST_STRONG_LTR
}

private fun plate(color: Int, radius: Float) = GradientDrawable().apply { setColor(color); cornerRadius = radius }

/** "4K" and "HDR" in a small box. */
fun Context.chip(text: String) = label(text, 11f, Look.INK, Look.medium).apply {
    setPadding(dp(6), dp(2), dp(6), dp(2.5))
    background = plate(ink(15), dp(4).toFloat())
}

/** A name with a softer line below it. */
fun two(name: String, about: String) = android.text.SpannableStringBuilder(name).apply {
    if (about.isEmpty()) return@apply
    append("\n")
    val from = length
    append(about)
    setSpan(android.text.style.RelativeSizeSpan(0.84f), from, length, 0)
}

/** White, as strong as `percent` says. */
fun ink(percent: Int) = Color.argb(percent * 255 / 100, 248, 248, 250)

private fun plate(color: Int, radius: Float, line: Int = 0) = GradientDrawable().apply { setColor(color); cornerRadius = radius; if (line != 0) setStroke(2, line) }

/** The golden ring around whatever the remote control is on, with a small gap, as in the desktop version. */
const val GAP = 4.5f
fun Context.ring(radius: Float, oval: Boolean = false) = GradientDrawable().apply {
    if (oval) shape = GradientDrawable.OVAL else cornerRadius = dp(radius + GAP).toFloat()
    setColor(Color.TRANSPARENT)
    setStroke(dp(2.2f), Look.GILT)
}

enum class Kind { MAIN, PLAIN, QUIET, FIELD, CHOSEN }

/** The plate of a button. Around it is room for the ring, so the view is a little larger than it looks. */
fun View.dress(kind: Kind, radius: Float = 8f, oval: Boolean = false) {
    fun inside(color: Int, line: Int = 0) = android.graphics.drawable.InsetDrawable(plate(color, dp(radius).toFloat(), line).apply { if (oval) shape = GradientDrawable.OVAL }, dp(GAP))
    val (rest, on) = when (kind) {
        Kind.MAIN, Kind.CHOSEN -> inside(Look.PAPER) to inside(Color.WHITE)
        Kind.PLAIN -> inside(ink(15)) to inside(ink(26))
        Kind.QUIET -> inside(Color.TRANSPARENT) to inside(ink(13))
        Kind.FIELD -> inside(Look.tone.band, Look.tone.band3) to inside(Look.tone.band2, Look.tone.band3)
    }
    background = StateListDrawable().apply {
        addState(intArrayOf(android.R.attr.state_focused), android.graphics.drawable.LayerDrawable(arrayOf(context.ring(radius, oval), on)))
        addState(intArrayOf(), rest)
    }
}

fun Context.icon(id: Int, size: Number = 16, color: Int = Look.INK): android.graphics.drawable.Drawable = getDrawable(id)!!.mutate().apply { setTint(color); setBounds(0, 0, dp(size), dp(size)) }

fun Context.button(text: String, kind: Kind = Kind.PLAIN, icon: Int = 0, press: (View) -> Unit) = label(text, if (kind == Kind.MAIN) 14.5f else 13.5f, Look.INK, Look.medium).apply {
    val dark = kind == Kind.MAIN || kind == Kind.CHOSEN
    isFocusable = true
    isFocusableInTouchMode = false
    isClickable = true
    gravity = Gravity.CENTER_VERTICAL
    dress(kind, if (kind == Kind.MAIN) 9f else 8f)
    val (x, y) = if (kind == Kind.MAIN) 16 to 9 else 12 to 7
    setPadding(dp(x + GAP), dp(y + GAP), dp(x + GAP + if (kind == Kind.MAIN) 2 else 0), dp(y + GAP))
    if (dark) setTextColor(Look.ON_PAPER)
    if (icon != 0) {
        setCompoundDrawables(icon(icon, if (kind == Kind.MAIN) 14 else 15, if (dark) Look.ON_PAPER else Look.INK), null, null, null)
        compoundDrawablePadding = dp(7)
    }
    setOnClickListener(press)
}

/** A button that shows only an icon. `name` is for screen readers. */
fun Context.iconButton(icon: Int, name: String, kind: Kind = Kind.PLAIN, side: Number = 31, size: Number = 16, oval: Boolean = false, press: (View) -> Unit) = android.widget.ImageView(this).apply {
    contentDescription = name
    isFocusable = true
    isFocusableInTouchMode = false
    isClickable = true
    dress(kind, 9f, oval)
    setImageDrawable(icon(icon, size, if (kind == Kind.MAIN) Look.ON_PAPER else Look.INK))
    val around = ((side.toFloat() - size.toFloat()) / 2 + GAP)
    setPadding(dp(around), dp(around), dp(around), dp(around))
    val whole = dp(side.toFloat() + 2 * GAP)
    layoutParams = LinearLayout.LayoutParams(whole, whole)
    setOnClickListener(press)
}

fun Context.field(hint: String, secret: Boolean = false) = EditText(this).apply {
    this.hint = hint
    textSize = 13.5f
    setTextColor(Look.INK)
    setHintTextColor(Look.tone.ink2)
    isSingleLine = true
    inputType = android.text.InputType.TYPE_CLASS_TEXT or if (secret) android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD else android.text.InputType.TYPE_TEXT_VARIATION_URI
    typeface = Look.regular // after the kind of input, which sets a font of its own for passwords
    dress(Kind.FIELD)
    setPadding(dp(11 + GAP), dp(7 + GAP), dp(11 + GAP), dp(7 + GAP))
}

fun Context.column(vararg views: View, gap: Number = 0) = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; clipChildren = false; clipToPadding = false; views.forEach { put(it, gap = gap) } }
fun Context.line(vararg views: View, gap: Number = 10) = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL; clipChildren = false; clipToPadding = false; views.forEach { put(it, gap = gap) } }

fun LinearLayout.put(view: View, width: Int = ViewGroup.LayoutParams.WRAP_CONTENT, height: Int = ViewGroup.LayoutParams.WRAP_CONTENT, gap: Number = 0) {
    // An icon button knows its own size.
    val own = view.layoutParams?.takeIf { view is android.widget.ImageView && width == ViewGroup.LayoutParams.WRAP_CONTENT }
    addView(view, LinearLayout.LayoutParams(own?.width ?: width, own?.height ?: height).apply { if (childCount > 0) if (orientation == LinearLayout.VERTICAL) topMargin = dp(gap) else marginStart = dp(gap) })
}
/** Views with room for the ring stand a little further left, so that what one sees lines up with the text. */
fun LinearLayout.flush(view: View, width: Int = ViewGroup.LayoutParams.WRAP_CONTENT, height: Int = ViewGroup.LayoutParams.WRAP_CONTENT, gap: Number = 0) {
    put(view, width, height, gap)
    (view.layoutParams as LinearLayout.LayoutParams).marginStart = -dp(GAP)
}
