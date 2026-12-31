package io.github.shahab7e.binge

import android.app.Activity
import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.common.text.CueGroup
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DecoderReuseEvaluation
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.SeekParameters
import androidx.media3.exoplayer.analytics.AnalyticsListener
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.trackselection.DefaultTrackSelector
import androidx.media3.exoplayer.upstream.DefaultAllocator
import androidx.media3.ui.CaptionStyleCompat
import androidx.media3.ui.SubtitleView
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

/** Plays one video, and the episodes after it. The decoder of the TV draws straight onto the screen; nothing here touches the picture. */
@androidx.annotation.OptIn(UnstableApi::class)
class PlayerActivity : Activity() {
    private lateinit var app: App
    private lateinit var player: ExoPlayer
    private lateinit var surface: SurfaceView
    private lateinit var frame: FrameLayout
    private lateinit var captions: SubtitleView
    private lateinit var top: View
    private lateinit var controls: LinearLayout
    private lateinit var go: android.widget.ImageView
    private lateinit var before: View
    private lateinit var after: View
    private lateinit var name: android.widget.TextView
    private lateinit var time: android.widget.TextView
    private lateinit var whole: android.widget.TextView
    private lateinit var bar: Timeline
    private lateinit var note: android.widget.TextView
    private val main = Handler(Looper.getMainLooper())
    private var panel: View? = null

    private var paths = listOf<String>()
    private var names = listOf<String>()
    private var index = 0
    private var aim: Long? = null // a place that is being chosen; the film has not been sent there yet
    private var begun = 0L
    private var saved = 0L
    private var dropped = 0
    private var video: Format? = null
    private var decoder = ""
    private var audioDecoder = ""

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        begun = SystemClock.elapsedRealtime()
        app = App.of(this)
        Look.prepare(this)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        build()
        player = make()
        take(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        begun = SystemClock.elapsedRealtime()
        keep()
        take(intent)
    }

    private fun take(intent: Intent) {
        paths = intent.getStringArrayListExtra("paths") ?: return finish()
        names = intent.getStringArrayListExtra("names") ?: paths.map { it.substringAfterLast('/') }
        index = intent.getIntExtra("index", 0)
        load(intent.getBooleanExtra("fromStart", false))
    }

    // ------------------------------------------------------------ playing
    private fun make(): ExoPlayer {
        // First the decoder of the TV and, for sound, the receiver behind it. FFmpeg only steps in
        // for sound that neither understands, such as DTS on a TV without a licence for it.
        val renderers = object : DefaultRenderersFactory(this) {
            override fun buildAudioSink(context: Context, floats: Boolean, speeds: Boolean) = androidx.media3.exoplayer.audio.DefaultAudioSink.Builder(context)
                .setEnableFloatOutput(floats).setEnableAudioOutputPlaybackParameters(speeds).setAudioTrackBufferSizeProvider(SoundBuffer).build()
        }.setExtensionRendererMode(DefaultRenderersFactory.EXTENSION_RENDERER_MODE_ON).setEnableDecoderFallback(true)
        // As much ahead as the memory of this TV allows: 4K films come in waves.
        val memory = (getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).largeMemoryClass
        val bytes = (memory * 2 / 5).coerceIn(32, 208) shl 20
        val load = DefaultLoadControl.Builder().setAllocator(DefaultAllocator(true, C.DEFAULT_BUFFER_SEGMENT_SIZE)).setTargetBufferBytes(bytes)
            // Least and most are the same, so that loading never rests: on a network that is barely fast enough every second counts.
            .setPrioritizeTimeOverSizeThresholds(false).setBufferDurationsMs(90_000, 90_000, 700, 4_000).build()
        val choice = DefaultTrackSelector(this).apply { setParameters(buildUponParameters().setPreferredTextLanguage(app.languages.first().takeIf { it != "en" }).setTunnelingEnabled(false)) }
        return ExoPlayer.Builder(this, renderers).setLoadControl(load).setTrackSelector(choice).setMediaSourceFactory(DefaultMediaSourceFactory(Sources(app.smb), Readers()))
            .setSeekParameters(SeekParameters.CLOSEST_SYNC).setSeekBackIncrementMs(10_000).setSeekForwardIncrementMs(10_000).build().apply {
                setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).build(), true)
                // The TV hears the rate of the film for its own picture processing. The rate of the
                // screen itself is set below, where whole multiples are found too.
                videoChangeFrameRateStrategy = C.VIDEO_CHANGE_FRAME_RATE_STRATEGY_ONLY_IF_SEAMLESS
                setVideoSurfaceView(surface)
                setVideoFrameMetadataListener { at, _, _, _ -> main.post { listen(at) } }
                addListener(events)
                addAnalyticsListener(measure)
            }
    }

    private fun load(fromStart: Boolean) {
        val path = paths[index]
        name.text = names.getOrElse(index) { path.substringAfterLast('/') }
        dropped = 0
        aim = null
        video = null
        rate = 0f
        beat.clear()
        say(null)
        // Subtitle files are looked up at the same time. A server that is slow to list its folder does not hold up the film.
        val beside = java.util.concurrent.FutureTask { runCatching { Subtitles.beside(app, path) }.getOrDefault(emptyList()) }
        Thread(beside, "subtitles").start()
        app.ask({
            val at = if (fromStart) 0L else (Core.call("start", "path" to path) as? Number)?.toDouble()?.times(1000)?.toLong() ?: 0L
            Triple(at, runCatching { Subtitles.kept(app, path) }.getOrDefault(emptyList()), runCatching { beside.get(1500, java.util.concurrent.TimeUnit.MILLISECONDS) }.getOrDefault(emptyList()))
        }) { (at, kept, beside) ->
            if (isDestroyed || isFinishing || paths.getOrNull(index) != path) return@ask
            this.beside = beside
            wanted = kept.firstOrNull()?.id
            player.setMediaItem(item(path, kept + beside), at)
            player.prepare()
            // Whoever has left meanwhile does not want to hear it.
            player.playWhenReady = started
            show()
        }
    }

    private var beside = emptyList<MediaItem.SubtitleConfiguration>()
    private var wanted: String? = null // a subtitle that was chosen online; shown as soon as the player has it

    /** Puts a subtitle that was just downloaded on the screen, without losing the place. */
    private fun added(file: String) {
        val path = paths[index]
        app.ask({ Subtitles.kept(app, path) }) { kept ->
            if (isDestroyed || paths.getOrNull(index) != path) return@ask
            wanted = file
            player.setMediaItem(item(path, kept + beside), player.currentPosition)
            player.prepare()
            closePanel()
            show()
        }
    }

    private fun item(path: String, subtitles: List<MediaItem.SubtitleConfiguration>): MediaItem {
        val uri = if (SmbPath.isSmb(path)) Uri.Builder().scheme("binge").path(path).build() else Uri.fromFile(java.io.File(path))
        return MediaItem.Builder().setMediaId(path).setUri(uri).setSubtitleConfigurations(subtitles).build()
    }

    private val slow = object : Runnable {
        override fun run() {
            val (has, wants) = speed to needs()
            say(if (hidden()) "Loading. A VPN is on, and it can keep Binge away from your server.\nTurn it off to watch; posters that are here stay." else if (has > 0 && wants > 0 && has < wants * 1.15f) "Loading. Your network brings ${has.roundToInt()} Mbit/s, and this film needs ${wants.roundToInt()}.\nA cable, or a TV closer to the router, helps." else "Loading")
            main.postDelayed(this, 1500)
        }
    }

    /** The film lies on a server at home, and a VPN may stand in between. */
    private fun hidden() = SmbPath.isSmb(paths.getOrElse(index) { "" }) && App.behindVpn(this)

    // How fast the server delivers, in Mbit/s, counted only while something is being loaded.
    private var speed = 0f
    private var brought = 0L
    private var counted = 0L
    private fun count() {
        val (now, all) = SystemClock.elapsedRealtime() to Smb.brought.get()
        val seconds = (now - counted) / 1000f
        if (counted > 0 && player.isLoading && seconds in 0.3f..2f) { val fresh = (all - brought) * 8 / 1e6f / seconds; speed = if (speed == 0f) fresh else speed * 0.9f + fresh * 0.1f }
        counted = now
        brought = all
    }
    private fun needs() = if (SmbPath.isSmb(paths.getOrElse(index) { "" }) && player.duration > 0) Smb.film * 8f / 1000 / player.duration else 0f
    private val events = object : Player.Listener {
        override fun onPlaybackStateChanged(state: Int) {
            if (state == Player.STATE_ENDED) { keep(); if (index + 1 < paths.size) step(1) else finish() }
            main.removeCallbacks(slow)
            awake()
            if (state == Player.STATE_BUFFERING) main.postDelayed(slow, 1200) else if (state == Player.STATE_READY) say(null)
            draw()
        }
        override fun onPlayWhenReadyChanged(plays: Boolean, why: Int) = awake()
        override fun onIsPlayingChanged(playing: Boolean) { if (!playing) keep(); draw() }
        override fun onTracksChanged(tracks: Tracks) {
            val file = wanted ?: return
            // The player puts a number before the names of added files.
            val group = tracks.groups.firstOrNull { it.type == C.TRACK_TYPE_TEXT && it.getTrackFormat(0).id?.endsWith(file) == true } ?: return
            wanted = null
            player.trackSelectionParameters = player.trackSelectionParameters.buildUpon().setTrackTypeDisabled(C.TRACK_TYPE_TEXT, false).setOverrideForType(TrackSelectionOverride(group.mediaTrackGroup, 0)).build()
        }
        override fun onCues(cues: CueGroup) = captions.setCues(cues.cues)
        override fun onVideoSizeChanged(size: VideoSize) = fit(size)
        override fun onRenderedFirstFrame() { Log.i(TAG, "first picture after ${SystemClock.elapsedRealtime() - begun} ms"); say(null) }
        override fun onPlayerError(error: PlaybackException) {
            Log.w(TAG, "error", error)
            say(when (error.errorCode) {
                PlaybackException.ERROR_CODE_DECODER_INIT_FAILED, PlaybackException.ERROR_CODE_DECODING_FORMAT_UNSUPPORTED, PlaybackException.ERROR_CODE_DECODING_FORMAT_EXCEEDS_CAPABILITIES -> "This TV has no decoder for this video: ${video?.codecs ?: video?.sampleMimeType ?: "unknown"}"
                PlaybackException.ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED, PlaybackException.ERROR_CODE_PARSING_CONTAINER_MALFORMED -> "This kind of file cannot be read"
                else -> "This video could not be played: ${App.plain(error)}" + if (hidden()) ".\nA VPN is on. Turn it off, or leave Binge out of it." else ""
            })
        }
    }

    /** The TV may go to sleep over a film that stands still, but not over one that runs. */
    private fun awake() {
        val runs = player.playWhenReady && (player.playbackState == Player.STATE_READY || player.playbackState == Player.STATE_BUFFERING)
        if (runs) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }

    private val measure = object : AnalyticsListener {
        override fun onVideoInputFormatChanged(time: AnalyticsListener.EventTime, format: Format, reuse: DecoderReuseEvaluation?) { video = format; if (format.frameRate > 1) match(format.frameRate) else beat.clear() }
        override fun onVideoDecoderInitialized(time: AnalyticsListener.EventTime, name: String, at: Long, took: Long) { decoder = name }
        override fun onAudioDecoderInitialized(time: AnalyticsListener.EventTime, name: String, at: Long, took: Long) { audioDecoder = name }
        override fun onDroppedVideoFrames(time: AnalyticsListener.EventTime, count: Int, took: Long) { dropped += count }
    }

    /** MKV files do not say how many pictures a second they have. The times of the first ones tell it. */
    private val beat = java.util.TreeSet<Long>()
    private var rate = 0f
    private fun listen(at: Long) {
        if (rate > 0) return
        // A jump begins the count anew.
        if (beat.isNotEmpty() && abs(at - beat.last()) > 200_000) beat.clear()
        beat.add(at)
        if (beat.size <= BEATS) return
        val exact = (beat.size - 1) * 1_000_000f / (beat.last() - beat.first())
        val usual = floatArrayOf(23.976f, 24f, 25f, 29.97f, 30f, 47.952f, 48f, 50f, 59.94f, 60f, 100f, 119.88f, 120f).minBy { abs(it - exact) }
        // A picture that was left out spoils the count. Then the next ones are counted.
        if (abs(usual - exact) / usual < 0.004f) match(usual) else beat.clear()
    }

    /** Lets the screen run at the rate of the film, or a multiple of it. Otherwise 24 pictures a second on a
        60 Hz screen are shown for two and three beats in turn, which is the judder in slow pans. */
    private fun match(rate: Float) {
        this.rate = rate
        val screen = if (Build.VERSION.SDK_INT >= 30) display ?: return else @Suppress("DEPRECATION") windowManager.defaultDisplay
        val now = screen.mode
        fun miss(hz: Float): Float { val times = (hz / rate).roundToInt().coerceAtLeast(1); return abs(hz - times * rate) / hz }
        // Over HDMI another rate means a new connection: the screen is dark for a moment, at the start and again
        // when the film is left. So this only happens where the screen can do it quietly, or where it is wanted.
        val quiet = if (Build.VERSION.SDK_INT >= 31) now.alternativeRefreshRates else FloatArray(0)
        val best = screen.supportedModes.filter { it.physicalWidth == now.physicalWidth && it.physicalHeight == now.physicalHeight && it.refreshRate >= rate - 0.1f }
            .filter { m -> app.filmRate || m.modeId == now.modeId || quiet.any { abs(it - m.refreshRate) < 0.01f } }
            .minWithOrNull(compareBy({ (miss(it.refreshRate) * 2000).roundToInt() }, { -it.refreshRate })) ?: return
        Log.i(TAG, "film $rate, screen ${now.refreshRate} -> ${best.refreshRate}")
        if (best.modeId != now.modeId && miss(best.refreshRate) < miss(now.refreshRate) - 0.0004f) window.attributes = window.attributes.apply { preferredDisplayModeId = best.modeId }
    }

    /** The surface gets the shape of the picture, so that the TV's own scaler does the work. */
    private fun fit(size: VideoSize) {
        if (size.width == 0 || size.height == 0 || frame.width == 0) return
        val shape = size.width * size.pixelWidthHeightRatio / size.height
        val (w, h) = frame.width to frame.height
        val wide = shape > w.toFloat() / h
        // Filled, the longer side reaches over the edge of the screen, where it is cut off.
        surface.layoutParams = if (shaped == 2) FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT, Gravity.CENTER)
            else if (wide == (shaped == 0)) FrameLayout.LayoutParams(w, (w / shape).roundToInt(), Gravity.CENTER) else FrameLayout.LayoutParams((h * shape).roundToInt(), h, Gravity.CENTER)
    }
    private var shaped = 0

    /** A button that goes on to the next choice with every press and stays where it is. */
    private fun LinearLayout.turn(name: String, now: () -> String, next: () -> Unit) {
        val b = button("", Kind.PLAIN) {}
        fun write() { b.text = "$name   ${now()}" }
        b.setOnClickListener { next(); write() }
        write()
        put(b, MATCH_PARENT, gap = 4)
    }

    private fun step(by: Int) {
        if (index + by !in paths.indices) return
        keep()
        index += by
        begun = SystemClock.elapsedRealtime()
        load(false)
    }

    /** Remembers the place, on the library's own thread. */
    private fun keep() {
        val path = player.currentMediaItem?.mediaId ?: return
        val (at, all) = player.currentPosition to player.duration
        if (at <= 0 || all <= 0) return
        saved = SystemClock.elapsedRealtime()
        app.ask({ Core.call("progress", "path" to path, "position" to at / 1000.0, "duration" to all / 1000.0) }) {}
    }

    // ------------------------------------------------------------ what lies over the picture
    private fun build() {
        frame = FrameLayout(this).apply { setBackgroundColor(Color.BLACK) }
        surface = SurfaceView(this)
        frame.addView(surface, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT, Gravity.CENTER))
        frame.addOnLayoutChangeListener { _, l, t, r, b, ol, ot, or, ob -> if (r - l != or - ol || b - t != ob - ot) frame.post { fit(player.videoSize) } }
        captions = SubtitleView(this).apply {
            setStyle(CaptionStyleCompat(Color.WHITE, Color.TRANSPARENT, Color.TRANSPARENT, CaptionStyleCompat.EDGE_TYPE_OUTLINE, Color.BLACK, Look.subtitles))
            setFractionalTextSize(App.SIZES[app.letters].second)
            setBottomPaddingFraction(0.06f)
        }
        // Neutral black here, not the tint of the room: a colour beside the picture would change how it looks.
        name = label("", 16f, face = Look.medium)
        top = name.apply {
            setPadding(dp(28), dp(20), dp(28), dp(44))
            background = GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, intArrayOf(Color.argb(168, 0, 0, 0), Color.TRANSPARENT))
            visibility = View.GONE
        }
        time = label("0:00", 13f)
        whole = label("", 13f)
        bar = Timeline(this)
        val row = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(time, LinearLayout.LayoutParams(dp(56), WRAP_CONTENT))
            addView(bar, LinearLayout.LayoutParams(0, dp(16), 1f))
            addView(whole.apply { gravity = Gravity.END }, LinearLayout.LayoutParams(dp(56), WRAP_CONTENT))
        }
        go = iconButton(R.drawable.i_pause_full, "Pause", Kind.MAIN, 38, 16, oval = true) { toggle() }
        before = iconButton(R.drawable.i_skip_back, "Previous episode", Kind.QUIET, size = 15) { step(-1) }
        after = iconButton(R.drawable.i_skip_forward, "Next episode", Kind.QUIET, size = 15) { step(1) }
        val buttons = FrameLayout(this).apply {
            addView(line(
                before, iconButton(R.drawable.i_rotate_ccw, "Back 10 seconds", Kind.QUIET, size = 15) { jump(-1, 0) }, go,
                iconButton(R.drawable.i_rotate_cw, "Forward 10 seconds", Kind.QUIET, size = 15) { jump(1, 0) }, after, gap = 2,
            ), FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER))
            addView(line(
                iconButton(R.drawable.i_audio_lines, "Audio", Kind.QUIET, size = 15) { audio() }, iconButton(R.drawable.i_captions, "Subtitles", Kind.QUIET, size = 15) { subtitles() },
                iconButton(R.drawable.i_info, "Playback info", Kind.QUIET, size = 15) { info() }, gap = 0,
            ), FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.END or Gravity.CENTER_VERTICAL))
        }
        controls = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(28), dp(54), dp(28), dp(14))
            background = GradientDrawable(GradientDrawable.Orientation.BOTTOM_TOP, intArrayOf(Color.argb(214, 0, 0, 0), Color.argb(128, 0, 0, 0), Color.TRANSPARENT))
            addView(row)
            addView(buttons, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(5) })
            visibility = View.GONE
        }
        frame.addView(controls, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM))
        frame.addView(top, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.TOP))
        frame.addView(captions, MATCH_PARENT, MATCH_PARENT)
        note = label("", 14f, lines = 4).apply {
            gravity = Gravity.CENTER
            setPadding(dp(16), dp(8), dp(16), dp(8))
            background = GradientDrawable().apply { setColor(Color.argb(230, 24, 24, 26)); cornerRadius = dp(8).toFloat() }
            visibility = View.GONE
        }
        frame.addView(note, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER))
        frame.isFocusable = true
        setContentView(frame)
        frame.requestFocus()
        hideBars()
    }

    @Suppress("DEPRECATION")
    private fun hideBars() { window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or View.SYSTEM_UI_FLAG_LAYOUT_STABLE }

    private fun say(text: String?) { note.text = text; note.visibility = if (text == null) View.GONE else View.VISIBLE }

    private val hide = Runnable { if (panel == null && player.isPlaying) cover(false) else if (panel == null) show() }
    /** Subtitles move up while the controls are there, so neither hides the other. */
    private fun cover(on: Boolean) {
        if (!on && controls.hasFocus()) frame.requestFocus()
        controls.visibility = if (on) View.VISIBLE else View.GONE
        top.visibility = controls.visibility
        captions.setBottomPaddingFraction(if (on) 0.25f else 0.06f)
    }
    private fun show() {
        cover(true)
        main.removeCallbacks(hide)
        main.postDelayed(hide, if (controls.hasFocus()) 6000 else 3200)
        draw()
    }

    private val tick = object : Runnable {
        override fun run() {
            draw()
            count()
            if (player.isPlaying && SystemClock.elapsedRealtime() - saved > 10_000) {
                keep()
                Log.i(TAG, "at ${player.currentPosition} dropped $dropped buffer ${player.totalBufferedDuration} ms network ${speed.roundToInt()} of ${needs().roundToInt()} decoder $decoder audio ${audioDecoder.ifEmpty { "passed through" }} ${video?.width}x${video?.height} rate $rate")
            }
            main.postDelayed(this, 500)
        }
    }

    private fun draw() {
        if (controls.visibility != View.VISIBLE) return
        val at = aim ?: player.currentPosition
        val all = player.duration.takeIf { it > 0 } ?: 0
        val plays = player.playWhenReady
        if (go.tag != plays) { go.tag = plays; go.setImageDrawable(icon(if (plays) R.drawable.i_pause_full else R.drawable.i_play_full, 16, Look.ON_PAPER)); go.contentDescription = if (plays) "Pause" else "Play" }
        for ((view, there) in listOf(before to (index > 0), after to (index + 1 < paths.size))) { view.visibility = if (paths.size > 1) View.VISIBLE else View.GONE; view.alpha = if (there) 1f else 0.4f }
        time.text = clock(at)
        whole.text = if (all > 0) clock(all) else ""
        bar.set(if (all > 0) at.toFloat() / all else 0f, if (all > 0) player.bufferedPosition.toFloat() / all else 0f, !player.playWhenReady)
    }

    private class Timeline(context: Context) : View(context) {
        private val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
        private var at = 0f
        private var ahead = 0f
        private var paused = false
        fun set(at: Float, ahead: Float, paused: Boolean) { if (at != this.at || ahead != this.ahead || paused != this.paused) { this.at = at; this.ahead = ahead; this.paused = paused; invalidate() } }
        override fun onDraw(canvas: android.graphics.Canvas) {
            val (r, y) = dp(1.8f).toFloat() to height / 2f
            fun part(to: Float, color: Int) { paint.color = color; canvas.drawRoundRect(0f, y - r, width * to.coerceIn(0f, 1f), y + r, r, r, paint) }
            part(1f, Color.argb(60, 255, 255, 255)); part(ahead, Color.argb(70, 255, 255, 255)); part(at, Look.GILT)
            paint.color = if (paused) Look.PAPER else Color.WHITE
            canvas.drawCircle((width * at).coerceIn(dp(5).toFloat(), width - dp(5).toFloat()), y, dp(5).toFloat(), paint)
        }
    }

    // ------------------------------------------------------------ the remote control
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (panel != null) {
            if (event.keyCode == KeyEvent.KEYCODE_BACK && event.action == KeyEvent.ACTION_UP) { closePanel(); return true }
            if (event.keyCode !in PLAYING) return super.dispatchKeyEvent(event)
        }
        val down = event.action == KeyEvent.ACTION_DOWN
        if (controls.hasFocus() && event.keyCode in MOVES) {
            // Among the buttons the keys go from one to the next. Up leads back to the film.
            if (event.keyCode == KeyEvent.KEYCODE_BACK) { if (!down) cover(false); return true }
            if (event.keyCode == KeyEvent.KEYCODE_DPAD_UP) { if (down) { frame.requestFocus(); show() }; return true }
            if (down) show()
            return super.dispatchKeyEvent(event)
        }
        when (event.keyCode) {
            KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_MEDIA_REWIND -> if (down) jump(-1, event.repeatCount)
            KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_MEDIA_FAST_FORWARD -> if (down) jump(1, event.repeatCount)
            KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER, KeyEvent.KEYCODE_SPACE, KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> if (down && event.repeatCount == 0) toggle()
            KeyEvent.KEYCODE_MEDIA_PLAY -> if (down && player.currentMediaItem != null) { if (player.playbackState == Player.STATE_IDLE) again() else { player.play(); show() } }
            KeyEvent.KEYCODE_MEDIA_PAUSE -> if (down) { player.pause(); show() }
            KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_MENU, KeyEvent.KEYCODE_CAPTIONS, KeyEvent.KEYCODE_INFO -> if (down && event.repeatCount == 0) subtitles()
            KeyEvent.KEYCODE_DPAD_DOWN -> if (down && event.repeatCount == 0) { show(); go.requestFocus(); show() }
            KeyEvent.KEYCODE_MEDIA_NEXT, KeyEvent.KEYCODE_CHANNEL_UP -> if (down && event.repeatCount == 0) step(1)
            KeyEvent.KEYCODE_MEDIA_PREVIOUS, KeyEvent.KEYCODE_CHANNEL_DOWN -> if (down && event.repeatCount == 0) step(-1)
            KeyEvent.KEYCODE_MEDIA_STOP -> if (down) finish()
            KeyEvent.KEYCODE_BACK -> if (event.action == KeyEvent.ACTION_UP) { if (controls.visibility == View.VISIBLE && player.isPlaying) cover(false) else finish() }
            else -> return super.dispatchKeyEvent(event)
        }
        return true
    }

    private fun toggle() {
        // The film is still being opened. An empty player would think that it has come to its end.
        if (player.currentMediaItem == null) return
        if (player.playbackState == Player.STATE_IDLE) return again()
        player.playWhenReady = !player.playWhenReady
        show()
    }
    /** After an error: opens the film anew where it stopped. */
    private fun again() { say(null); player.prepare(); player.play(); show() }

    private val arrive = Runnable { aim?.let { player.seekTo(it) }; aim = null }
    /** While the key is held only the marker moves, faster and faster; the film goes there once it is let go. */
    private fun jump(way: Int, held: Int) {
        val all = player.duration.takeIf { it > 0 } ?: return
        val by = when { held < 8 -> 10_000L; held < 25 -> 30_000L; else -> 90_000L }
        aim = ((aim ?: player.currentPosition) + way * by).coerceIn(0, all - 1000)
        show()
        main.removeCallbacks(arrive)
        main.postDelayed(arrive, if (held == 0) 220 else 380)
    }

    private fun LinearLayout.choice(text: CharSequence, on: Boolean, press: () -> Unit) = put(button("", if (on) Kind.CHOSEN else Kind.QUIET) { press(); closePanel() }.apply { maxLines = 3; this.text = text }, MATCH_PARENT)
    private fun LinearLayout.tracks(type: Int): Boolean {
        val groups = player.currentTracks.groups.filter { it.type == type && it.isSupported }
        if (type == C.TRACK_TYPE_TEXT) choice("Off", groups.none { it.isSelected }) { player.trackSelectionParameters = player.trackSelectionParameters.buildUpon().setTrackTypeDisabled(type, true).build() }
        groups.forEach { group -> choice(describe(group), group.isSelected) { player.trackSelectionParameters = player.trackSelectionParameters.buildUpon().setTrackTypeDisabled(type, false).setOverrideForType(TrackSelectionOverride(group.mediaTrackGroup, 0)).build() } }
        return groups.isNotEmpty()
    }

    private fun audio() {
        val list = column()
        if (!list.tracks(C.TRACK_TYPE_AUDIO)) list.put(label("This video has no sound that the TV understands.", 13f, Look.SOFT, lines = 2))
        side("Audio", list)
    }

    private fun subtitles() {
        val list = column()
        list.tracks(C.TRACK_TYPE_TEXT)
        list.turn("Size", { App.SIZES[app.letters].first }) { app.letters = (app.letters + 1) % App.SIZES.size; captions.setFractionalTextSize(App.SIZES[app.letters].second) }
        list.put(View(this).apply { setBackgroundColor(ink(12)) }, MATCH_PARENT, 2, gap = 6)
        list.put(button("Find subtitles online", Kind.PLAIN, R.drawable.i_search) { find() }, MATCH_PARENT, gap = 6)
        side("Subtitles", list)
    }

    private fun find() = side("Find subtitles", Finder(this, app, paths[index]) { added(it) }, 330)

    private fun info() {
        val list = column()
        list.turn("Picture", { SHAPES[shaped] }) { shaped = (shaped + 1) % SHAPES.size; fit(player.videoSize) }
        list.turn("Speed", { "${SPEEDS[SPEEDS.indexOfFirst { it == player.playbackParameters.speed }.coerceAtLeast(0)]} ×" }) { player.setPlaybackSpeed(SPEEDS[(SPEEDS.indexOfFirst { it == player.playbackParameters.speed } + 1) % SPEEDS.size]) }
        val v = video
        listOf(
            "Picture" to v?.let { "${it.width} × ${it.height}, ${range(it)}" },
            "Rate" to if (rate > 0) "${"%.3f".format(Locale.US, rate).trimEnd('0').trimEnd('.')} pictures a second" else null,
            "Decoder" to decoder.ifEmpty { null },
            "Sound" to audioDecoder.ifEmpty { "passed on untouched" },
            "Left out" to "$dropped pictures",
            "Read ahead" to "${player.totalBufferedDuration / 1000} s",
            "Network" to if (speed > 0 && needs() > 0) "${speed.roundToInt()} Mbit/s, the film needs ${needs().roundToInt()}" else null,
        ).forEach { (term, value) ->
            if (value != null) list.put(LinearLayout(this).apply {
                addView(label(term, 12f, Look.SOFT), LinearLayout.LayoutParams(dp(72), WRAP_CONTENT))
                addView(label(value, 12.5f, lines = 2), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            }, MATCH_PARENT, gap = 7)
        }
        side("Playback info", list)
    }

    /** A card at the right, above the buttons, as in the desktop version. */
    private fun side(title: String, list: LinearLayout, wide: Int = 260) {
        panel?.let(frame::removeView)
        cover(true)
        main.removeCallbacks(hide)
        controls.descendantFocusability = LinearLayout.FOCUS_BLOCK_DESCENDANTS
        val high = dp(390)
        val scroll = object : ScrollView(this) {
            override fun onMeasure(w: Int, h: Int) = super.onMeasure(w, View.MeasureSpec.makeMeasureSpec(high, View.MeasureSpec.AT_MOST))
        }.apply {
            isVerticalScrollBarEnabled = false
            clipToPadding = false
            setPadding(dp(8), dp(12), dp(8), dp(12))
            background = GradientDrawable().apply { setColor(Color.argb(243, 23, 23, 25)); cornerRadius = dp(12).toFloat() }
            addView(column().apply {
                put(label(title, 15f, face = Look.medium).apply { setPadding(dp(GAP + 4), 0, 0, 0) })
                put(list, MATCH_PARENT, gap = 6)
                if (title == "Playback info") list.setPadding(dp(GAP + 4), 0, dp(6), dp(4))
            })
        }
        frame.addView(scroll, FrameLayout.LayoutParams(dp(wide), WRAP_CONTENT, Gravity.END or Gravity.BOTTOM).apply { setMargins(0, 0, dp(24), dp(96)) })
        panel = scroll
        scroll.isFocusable = true
        scroll.post { if (!list.hasFocus()) (list.getFocusables(View.FOCUS_DOWN).firstOrNull { it !is ScrollView } ?: scroll).requestFocus() }
    }

    private fun closePanel() { panel?.let(frame::removeView); panel = null; controls.descendantFocusability = LinearLayout.FOCUS_BEFORE_DESCENDANTS; frame.requestFocus(); show() }

    private fun range(format: Format) = when {
        format.sampleMimeType == "video/dolby-vision" -> "Dolby Vision"
        format.colorInfo?.colorTransfer == C.COLOR_TRANSFER_ST2084 -> "HDR10"
        format.colorInfo?.colorTransfer == C.COLOR_TRANSFER_HLG -> "HLG"
        else -> "SDR"
    }

    private fun describe(group: Tracks.Group): CharSequence {
        val format = group.getTrackFormat(0)
        val language = format.language?.takeIf { it != "und" }?.let { Locale(it).getDisplayLanguage(Locale.ENGLISH) }
        val kind = when (format.sampleMimeType) {
            "audio/true-hd" -> "TrueHD"; "audio/eac3-joc" -> "Dolby Atmos"; "audio/eac3" -> "Dolby Digital+"; "audio/ac3" -> "Dolby Digital"
            "audio/vnd.dts.hd" -> "DTS-HD"; "audio/vnd.dts" -> "DTS"; "audio/mp4a-latm" -> "AAC"; "audio/flac" -> "FLAC"; "audio/opus" -> "Opus"; else -> null
        }
        val channels = when (format.channelCount) { 1 -> "mono"; 2 -> "stereo"; 6 -> "5.1"; 8 -> "7.1"; else -> null }
        val rest = listOfNotNull(format.label?.takeIf { it != language }, kind, channels)
        return if (language != null) two(language, rest.joinToString("  ·  ")) else two(rest.firstOrNull() ?: "Track", rest.drop(1).joinToString("  ·  "))
    }

    // ------------------------------------------------------------ coming and going
    /** Between two packets the Wi-Fi of a TV likes to doze, and looks around for other networks. Not during a film. */
    private val radio by lazy {
        val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as android.net.wifi.WifiManager
        @Suppress("DEPRECATION") val kind = if (Build.VERSION.SDK_INT >= 29) android.net.wifi.WifiManager.WIFI_MODE_FULL_LOW_LATENCY else android.net.wifi.WifiManager.WIFI_MODE_FULL_HIGH_PERF
        wifi.createWifiLock(kind, "Binge:film").apply { setReferenceCounted(false) }
    }
    private var started = false
    /** The page below reads the place as soon as it shows again, so it is kept before that. */
    override fun onPause() { keep(); super.onPause() }
    override fun onStart() { super.onStart(); started = true; runCatching { radio.acquire() }; main.post(tick) }
    override fun onStop() { started = false; super.onStop(); runCatching { radio.release() }; main.removeCallbacksAndMessages(null); keep(); player.pause() }
    override fun onDestroy() { player.release(); super.onDestroy() }

    /** A film starts once the buffer for its sound is full. For DTS-HD the usual one is made for the highest rate
        there is, and at the quiet beginning of a film it takes many seconds to fill. */
    private object SoundBuffer : androidx.media3.exoplayer.audio.DefaultAudioSink.AudioTrackBufferSizeProvider {
        override fun getBufferSizeInBytes(least: Int, encoding: Int, mode: Int, frame: Int, rate: Int, bits: Int, speed: Double): Int {
            val usual = androidx.media3.exoplayer.audio.DefaultAudioSink.AudioTrackBufferSizeProvider.DEFAULT.getBufferSizeInBytes(least, encoding, mode, frame, rate, bits, speed)
            return if (encoding == C.ENCODING_DTS_HD) (usual / 5).coerceAtLeast(least) else usual
        }
    }

    companion object {
        const val TAG = "BingePlayer"
        private const val BEATS = 72
        private val SHAPES = listOf("Fit", "Fill", "Stretch")
        private val SPEEDS = listOf(1f, 1.25f, 1.5f, 2f, 0.75f)
        private val PLAYING = setOf(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, KeyEvent.KEYCODE_MEDIA_PLAY, KeyEvent.KEYCODE_MEDIA_PAUSE)
        private val MOVES = setOf(KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER, KeyEvent.KEYCODE_BACK)
        fun start(from: Activity, films: List<Pair<String, String>>, index: Int = 0, fromStart: Boolean = false) = from.startActivity(
            Intent(from, PlayerActivity::class.java).putStringArrayListExtra("paths", ArrayList(films.map { it.first })).putStringArrayListExtra("names", ArrayList(films.map { it.second })).putExtra("index", index).putExtra("fromStart", fromStart),
        )
    }
}
