package io.github.shahab7e.binge

import org.json.JSONArray
import org.json.JSONObject

/** The Rust side, shared with the desktop version: names, library, TMDB. Never on the main thread. */
object Core {
    init { System.loadLibrary("binge_core") }

    @JvmStatic private external fun ask(wish: String): String

    class Problem(message: String) : Exception(message)

    fun call(wish: String, vararg more: Pair<String, Any?>): Any? {
        val json = JSONObject().put("do", wish)
        for ((name, value) in more) json.put(name, value)
        val reply = JSONObject(ask(json.toString()))
        if (reply.has("err")) throw Problem(reply.getString("err"))
        return reply.opt("ok").takeIf { it != JSONObject.NULL }
    }

    fun list(wish: String, vararg more: Pair<String, Any?>): List<JSONObject> = (call(wish, *more) as? JSONArray).objects()
}

fun JSONArray?.objects(): List<JSONObject> = if (this == null) emptyList() else List(length()) { getJSONObject(it) }
fun JSONObject.text(name: String): String? = if (isNull(name)) null else optString(name).takeIf { it.isNotEmpty() }
fun JSONObject.number(name: String): Int? = if (isNull(name)) null else optInt(name)

class Card(json: JSONObject) {
    val id = json.getLong("id")
    val show = json.getString("kind") == "show"
    val title: String = json.getString("title")
    val year = json.number("year")
    val other = json.getString("state") == "other"
    val rating = if (json.isNull("rating")) null else json.getDouble("rating")
    val poster = json.text("poster")
    val backdrop = json.text("backdrop")
    val logo = json.text("logo")
    val collection = json.text("collection")
    val known = json.getString("state") != "unmatched"
    val overview = json.text("overview")
    val runtime = json.number("runtime")
    val genres: List<String> = json.getJSONArray("genres").let { a -> List(a.length()) { a.getString(it) } }
    val added = json.getLong("added_at")
    val resolution = json.text("resolution")
    val hdr = json.text("hdr")
    val unwatched = json.getInt("unwatched")

    /** "2017 · 2h 44m · ★ 7.6 · 4K · HDR" */
    val facts: String
        get() = listOfNotNull(year?.toString(), runtime?.let(::length), rating?.takeIf { it > 0 }?.let { "★ %.1f".format(java.util.Locale.US, it) }, resolution, hdr, genres.take(2).joinToString(", ").takeIf { it.isNotEmpty() }).joinToString("   ")
}

class Film(json: JSONObject) {
    val path: String = json.getString("path")
    val season = json.number("season")
    val episode = json.number("first_episode")
    val last = json.number("last_episode")
    val resolution = json.text("resolution")
    val origin = json.text("origin")
    val hdr = json.text("hdr")
    val size = json.getLong("size")
    val position = json.getDouble("position")
    val duration = json.getDouble("duration")
    val watched = json.getBoolean("watched")
    val name = json.text("name")
    val overview = json.text("overview")
    val still = json.text("still")
    val aired = json.text("aired")
    val runtime = json.number("runtime")

    val code: String? get() = code(season, episode, last)
    val begun get() = position >= 60
    val version get() = listOfNotNull(resolution, hdr, origin, if (size > 1e9) "%.1f GB".format(java.util.Locale.US, size / 1e9) else "${size / 1_000_000} MB").joinToString("  ")
}

/** What "Continue watching" knows about a title: a video that was begun, or the next episode. */
class Going(json: JSONObject) {
    val id = json.getLong("title_id")
    val path: String = json.getString("path")
    val season = json.number("season")
    val episode = json.number("episode")
    val name = json.text("episode_name")
    val still = json.text("still")
    val position = json.getDouble("position")
    val duration = json.getDouble("duration")
    val code: String? get() = code(season, episode, episode)
    val left get() = if (position > 0 && duration > 0) "${length(maxOf(1, Math.round((duration - position) / 60).toInt()))} left" else "Up next"
}

fun code(season: Int?, episode: Int?, last: Int?): String? = when (season) {
    null -> null
    0 -> "Special $episode"
    else -> "S$season E$episode" + if ((last ?: 0) > (episode ?: 0)) "–$last" else ""
}
fun size(bytes: Long) = if (bytes >= 1e9) "%.1f GB".format(java.util.Locale.US, bytes / 1e9) else "${maxOf(1, bytes / 1_000_000)} MB"
fun length(minutes: Int) = if (minutes >= 60) "${minutes / 60}h ${"%02d".format(java.util.Locale.US, minutes % 60)}m" else "${minutes}m"
fun clock(ms: Long): String {
    val s = maxOf(0, ms / 1000)
    return if (s >= 3600) "%d:%02d:%02d".format(java.util.Locale.US, s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(java.util.Locale.US, s / 60, s % 60)
}
