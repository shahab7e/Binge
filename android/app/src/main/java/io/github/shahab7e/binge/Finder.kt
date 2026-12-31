package io.github.shahab7e.binge

import android.content.Context
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.widget.LinearLayout
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale

/** Searches SubDL and OpenSubtitles for one video, on its page and over the film. Nothing is sent before it is opened. */
class Finder(context: Context, private val app: App, private val path: String, private val got: (String) -> Unit) : LinearLayout(context) {
    private val said = context.label("", 13f, Look.SOFT, lines = 5)
    private val list = context.column()
    private val other = context.field("Another title")
    private var busy = false

    init {
        orientation = VERTICAL
        put(said.apply { setPadding(dp(GAP), 0, 0, 0) }, MATCH_PARENT)
        if (app.key("subdl") == null && app.key("opensubtitles") == null) {
            said.text = "Binge needs a key for this. SubDL has many subtitles in many languages, and a free account at subdl.com gives you one.\nOpen Settings in the menu and enter it there, best with your phone."
        } else {
            put(list, MATCH_PARENT, gap = 2)
            put(other, MATCH_PARENT, gap = 12)
            put(context.button("Search for this title", Kind.PLAIN, R.drawable.i_search) { if (other.text.isNotBlank()) search(other.text.toString()) }, gap = 0)
            search(null)
        }
    }

    private fun search(text: String?) {
        if (busy) return
        busy = true
        said.text = "Searching"
        list.removeAllViews()
        app.askAside({
            val open = app.key("opensubtitles")
            Core.call(
                "subs_search", "path" to path, "text" to text, "languages" to JSONArray(app.languages), "subdl" to app.key("subdl"), "opensubtitles" to open,
                "fingerprint" to open?.let { Subtitles.fingerprint(app, path) },
            ) as JSONObject
        }, { busy = false; said.text = it }) { answer ->
            busy = false
            val hits = answer.getJSONArray("hits").objects()
            val problems = answer.getJSONArray("problems").let { a -> List(a.length()) { a.getString(it) } }
            said.text = (problems + if (hits.isEmpty() && problems.isEmpty()) listOf("Nothing found. Try the original title, or a shorter one.") else if (hits.isEmpty()) emptyList() else listOf("${hits.size} found, the best first")).joinToString("\n")
            hits.forEach { h ->
                val hit = h.getJSONObject("hit")
                val name = hit.getString("name")
                list.put(context.button("", Kind.QUIET) { take(it, h.getString("id"), hit) }.apply {
                    gravity = Gravity.START
                    maxLines = 4
                    textSize = 13f
                    this.text = two(name, about(hit))
                }, MATCH_PARENT, gap = 0)
            }
            // Not while another title is being typed.
            if (isAttachedToWindow && !other.hasFocus()) list.getChildAt(0)?.requestFocus()
        }
    }

    private fun about(hit: JSONObject) = listOfNotNull(
        Locale(hit.getString("language")).getDisplayLanguage(Locale.ENGLISH),
        when (hit.getString("fit")) { "this-file" -> "Made for this file"; "same-release" -> "Same release"; "same-source" -> "Same source"; else -> null },
        "Machine translation".takeIf { hit.getBoolean("machine") },
        "For the hard of hearing".takeIf { hit.getBoolean("hearing_impaired") },
        hit.getString("service"),
    ).joinToString("  ·  ")

    private fun take(button: View, id: String, hit: JSONObject) {
        if (busy) return
        busy = true
        val text = button as android.widget.TextView
        text.text = two(hit.getString("name"), "Downloading")
        app.askAside({
            val file = Core.call("subs_get", "path" to path, "id" to id, "subdl" to app.key("subdl"), "opensubtitles" to app.key("opensubtitles")) as String
            if (file.substringAfterLast('.') !in Subtitles.TYPES) throw Core.Problem("This subtitle is of a kind the TV cannot show. Choose another")
            file.substringAfterLast('/')
        }, { busy = false; text.text = two(hit.getString("name"), it) }) { file ->
            busy = false
            text.text = two(hit.getString("name"), "✓  Added")
            got(file)
        }
    }
}
