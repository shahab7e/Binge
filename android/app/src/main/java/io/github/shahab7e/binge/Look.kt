package io.github.shahab7e.binge

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Outline
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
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

    lateinit var regular: Typeface
    lateinit var medium: Typeface
    lateinit var bold: Typeface

    fun prepare(context: Context) {
        if (::regular.isInitialized) return
        regular = Typeface.createFromAsset(context.assets, "Vazirmatn-Regular.ttf")
        medium = Typeface.createFromAsset(context.assets, "Vazirmatn-Medium.ttf")
        bold = Typeface.createFromAsset(context.assets, "Vazirmatn-Bold.ttf")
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

fun Context.button(text: String, press: (View) -> Unit) = label(text, 16f, Look.INK, Look.medium).apply {
    isFocusable = true
    isFocusableInTouchMode = false
    isClickable = true
    gravity = Gravity.CENTER
    setPadding(dp(22), dp(12), dp(22), dp(12))
    background = StateListDrawable().apply {
        addState(intArrayOf(android.R.attr.state_focused), plate(Look.PAPER, dp(12).toFloat()))
        addState(intArrayOf(), plate(Color.argb(38, 255, 255, 255), dp(12).toFloat()))
    }
    setTextColor(ColorStateList(arrayOf(intArrayOf(android.R.attr.state_focused), intArrayOf()), intArrayOf(Look.ON_PAPER, Look.INK)))
    setOnClickListener(press)
}

fun Context.field(hint: String, secret: Boolean = false) = EditText(this).apply {
    this.hint = hint
    textSize = 16f
    setTextColor(Look.INK)
    setHintTextColor(Look.SOFT)
    isSingleLine = true
    inputType = android.text.InputType.TYPE_CLASS_TEXT or if (secret) android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD else android.text.InputType.TYPE_TEXT_VARIATION_URI
    typeface = Look.regular // after the kind of input, which sets a font of its own for passwords
    setPadding(dp(16), dp(11), dp(16), dp(11))
    background = StateListDrawable().apply {
        addState(intArrayOf(android.R.attr.state_focused), plate(Color.argb(46, 255, 255, 255), dp(12).toFloat()).apply { setStroke(dp(2), Look.GILT) })
        addState(intArrayOf(), plate(Color.argb(26, 255, 255, 255), dp(12).toFloat()))
    }
}

fun Context.column(vararg views: View, gap: Int = 0) = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; views.forEach { put(it, gap = gap) } }
fun Context.line(vararg views: View, gap: Int = 10) = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL; views.forEach { put(it, gap = gap) } }

fun LinearLayout.put(view: View, width: Int = ViewGroup.LayoutParams.WRAP_CONTENT, height: Int = ViewGroup.LayoutParams.WRAP_CONTENT, gap: Int = 0) {
    addView(view, LinearLayout.LayoutParams(width, height).apply { if (childCount > 0) if (orientation == LinearLayout.VERTICAL) topMargin = dp(gap) else marginStart = dp(gap) })
}
