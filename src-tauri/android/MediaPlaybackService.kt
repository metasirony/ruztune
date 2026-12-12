package app.ruztune.player

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.PowerManager
import android.util.Log
import org.json.JSONObject

class MediaPlaybackService : Service() {
    companion object {
        private const val CHANNEL = "playback"
        private const val ID = 1
        // Activity and service share the main looper. Avoid sending every
        // progress tick through startForegroundService or a Binder parcel.
        private var current: MediaPlaybackService? = null
        private var latest: JSONObject? = null

        fun sync(context: Context, state: JSONObject) {
            latest = state
            current?.let {
                it.update(state)
                return
            }
            if (!state.getBoolean("playing")) return
            val intent = Intent(context, MediaPlaybackService::class.java)
            try {
                if (Build.VERSION.SDK_INT >= 26) context.startForegroundService(intent)
                else context.startService(intent)
            } catch (error: IllegalStateException) {
                // Android 12+ can reject a start if the activity just lost visibility.
                Log.w("RuzTune", "Cannot start playback service", error)
            }
        }
    }

    private lateinit var session: MediaSession
    private lateinit var wake: PowerManager.WakeLock
    private var previous: JSONObject? = null
    private external fun playerCommand(message: String)

    private fun send(cmd: String, position: Long? = null) {
        val message = JSONObject().put("cmd", cmd)
        if (position != null) message.put("position", position / 1000.0)
        playerCommand(message.toString())
    }

    override fun onCreate() {
        super.onCreate()
        if (Build.VERSION.SDK_INT >= 26) {
            requireNotNull(getSystemService(NotificationManager::class.java)).createNotificationChannel(
                NotificationChannel(CHANNEL, "RuzTune", NotificationManager.IMPORTANCE_LOW)
            )
        }
        wake = requireNotNull(getSystemService(PowerManager::class.java))
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "RuzTune:Playback")
        session = MediaSession(this, "RuzTune")
        session.setCallback(object : MediaSession.Callback() {
            override fun onPlay() = send("resume")
            override fun onPause() = send("pause")
            override fun onSkipToNext() = send("next")
            override fun onSkipToPrevious() = send("prev")
            override fun onSeekTo(pos: Long) = send("seek", pos)
        })
        session.isActive = true
        current = this
    }

    override fun onBind(intent: Intent) = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val state = latest
        if (state == null) {
            stopSelf()
        } else {
            if (previous == null) update(state)
            when (val action = intent?.action) {
                "prev", "resume", "pause", "next" -> send(action)
            }
        }
        return START_NOT_STICKY
    }

    private fun update(state: JSONObject) {
        val playing = state.getBoolean("playing")
        val duration = (state.getDouble("duration") * 1000).toLong()
        val seekable = !state.getBoolean("radio") && duration > 0
        val actions = PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_SKIP_TO_PREVIOUS or
            PlaybackState.ACTION_SKIP_TO_NEXT
        session.setPlaybackState(PlaybackState.Builder()
            .setActions(if (seekable) actions or PlaybackState.ACTION_SEEK_TO else actions)
            .setState(
                if (playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
                (state.getDouble("position") * 1000).toLong(), if (playing) 1f else 0f
            ).build())

        val old = previous
        previous = state
        if (old != null && listOf("title", "artist", "album", "playing", "duration", "radio")
                .all { old.get(it) == state.get(it) }) return

        val title = state.getString("title")
        val artist = state.getString("artist")
        val album = state.getString("album")
        session.setMetadata(MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, if (seekable) duration else -1L)
            .build())

        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE)
        @Suppress("DEPRECATION")
        val builder = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, CHANNEL)
            else Notification.Builder(this)
        val notification = builder.setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(title).setContentText(artist).setSubText(album)
            .setContentIntent(open).setOnlyAlertOnce(true).setShowWhen(false)
            .setVisibility(Notification.VISIBILITY_PUBLIC).setOngoing(playing)
            .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken)
                .setShowActionsInCompactView(0, 1, 2))
            .addAction(control("prev", android.R.drawable.ic_media_previous))
            .addAction(if (playing) control("pause", android.R.drawable.ic_media_pause)
                else control("resume", android.R.drawable.ic_media_play))
            .addAction(control("next", android.R.drawable.ic_media_next))
            .build()
        startForeground(ID, notification)
        if (playing && !wake.isHeld) wake.acquire()
        if (!playing && wake.isHeld) wake.release()
    }

    @Suppress("DEPRECATION")
    private fun control(action: String, icon: Int): Notification.Action {
        val intent = Intent(this, MediaPlaybackService::class.java).setAction(action)
        return Notification.Action.Builder(icon, action,
            PendingIntent.getService(this, 0, intent, PendingIntent.FLAG_IMMUTABLE)).build()
    }

    override fun onDestroy() {
        current = null
        latest = null
        session.release()
        if (wake.isHeld) wake.release()
        stopForeground(STOP_FOREGROUND_REMOVE)
        super.onDestroy()
    }
}
