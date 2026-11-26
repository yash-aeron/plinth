package com.plinth.music

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.IBinder

/**
 * Foreground MediaSession service keeping Plinth audio alive when backgrounded
 * and exposing lock-screen, Quick Settings media player, and Bluetooth controls.
 */
class PlinthMediaService : Service() {

    private var mediaSession: MediaSession? = null

    override fun onCreate() {
        super.onCreate()
        instance = this
        ensureChannel()
        mediaSession = MediaSession(this, "PlinthMediaSession").apply {
            setCallback(object : MediaSession.Callback() {
                override fun onPlay() {
                    dispatchToNative("PLAY", 0L)
                }

                override fun onPause() {
                    dispatchToNative("PAUSE", 0L)
                }

                override fun onSkipToNext() {
                    dispatchToNative("NEXT", 0L)
                }

                override fun onSkipToPrevious() {
                    dispatchToNative("PREV", 0L)
                }

                override fun onSeekTo(pos: Long) {
                    dispatchToNative("SEEK", pos.coerceAtLeast(0L))
                }

                override fun onStop() {
                    dispatchToNative("STOP", 0L)
                    stopServiceGracefully()
                }
            })
            isActive = true
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_PREV -> dispatchToNative("PREV", 0L)
            ACTION_PLAY_PAUSE -> dispatchToNative("TOGGLE", 0L)
            ACTION_NEXT -> dispatchToNative("NEXT", 0L)
            ACTION_STOP -> {
                dispatchToNative("STOP", 0L)
                stopServiceGracefully()
                return START_NOT_STICKY
            }
        }

        applyCurrentState(startAsForeground = true)
        return START_STICKY
    }

    override fun onDestroy() {
        if (instance === this) {
            instance = null
        }
        mediaSession?.let {
            it.isActive = false
            it.release()
        }
        mediaSession = null
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun stopServiceGracefully() {
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun applyCurrentState(startAsForeground: Boolean) {
        val snap = synchronized(stateLock) { currentState }
        val session = mediaSession ?: return

        val metaBuilder = MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, snap.title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, snap.artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, snap.album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, snap.durationMs)
        snap.artwork?.let { bmp ->
            metaBuilder.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, bmp)
            metaBuilder.putBitmap(MediaMetadata.METADATA_KEY_DISPLAY_ICON, bmp)
        }
        session.setMetadata(metaBuilder.build())

        val stateCode = when (snap.statusCode) {
            STATUS_PLAYING -> PlaybackState.STATE_PLAYING
            STATUS_PAUSED -> PlaybackState.STATE_PAUSED
            else -> PlaybackState.STATE_STOPPED
        }
        val playbackSpeed = if (snap.statusCode == STATUS_PLAYING) 1.0f else 0.0f
        val actions =
            PlaybackState.ACTION_PLAY or
                PlaybackState.ACTION_PAUSE or
                PlaybackState.ACTION_PLAY_PAUSE or
                PlaybackState.ACTION_SKIP_TO_NEXT or
                PlaybackState.ACTION_SKIP_TO_PREVIOUS or
                PlaybackState.ACTION_SEEK_TO or
                PlaybackState.ACTION_STOP

        session.setPlaybackState(
            PlaybackState.Builder()
                .setActions(actions)
                .setState(stateCode, snap.positionMs, playbackSpeed)
                .build(),
        )
        session.isActive = snap.statusCode != STATUS_STOPPED

        val notification = buildNotification(session, snap)
        if (startAsForeground) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
                )
            } else {
                startForeground(NOTIFICATION_ID, notification)
            }
        } else {
            val mgr = getSystemService(NotificationManager::class.java)
            mgr?.notify(NOTIFICATION_ID, notification)
        }
    }

    private fun buildNotification(session: MediaSession, snap: MediaSnapshot): Notification {
        val launchIntent = packageManager.getLaunchIntentForPackage(packageName)
        val contentIntent = PendingIntent.getActivity(
            this,
            0,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val prevAction = Notification.Action.Builder(
            Icon.createWithResource(this, R.drawable.ic_media_prev),
            "Previous",
            servicePendingIntent(ACTION_PREV, 101),
        ).build()

        val isPlaying = snap.statusCode == STATUS_PLAYING
        val toggleAction = Notification.Action.Builder(
            Icon.createWithResource(
                this,
                if (isPlaying) R.drawable.ic_media_pause else R.drawable.ic_media_play,
            ),
            if (isPlaying) "Pause" else "Play",
            servicePendingIntent(ACTION_PLAY_PAUSE, 102),
        ).build()

        val nextAction = Notification.Action.Builder(
            Icon.createWithResource(this, R.drawable.ic_media_next),
            "Next",
            servicePendingIntent(ACTION_NEXT, 103),
        ).build()

        val style = Notification.MediaStyle()
            .setMediaSession(session.sessionToken)
            .setShowActionsInCompactView(0, 1, 2)

        val builder = Notification.Builder(this, CHANNEL_ID)
            .setContentTitle(snap.title)
            .setContentText(
                if (snap.album.isNotBlank() && snap.album != "Unknown Album") {
                    "${snap.artist} — ${snap.album}"
                } else {
                    snap.artist
                },
            )
            .setSmallIcon(R.drawable.ic_plinth_notif)
            .setContentIntent(contentIntent)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setCategory(Notification.CATEGORY_TRANSPORT)
            .setOngoing(isPlaying)
            .setOnlyAlertOnce(true)
            .addAction(prevAction)
            .addAction(toggleAction)
            .addAction(nextAction)
            .setStyle(style)

        snap.artwork?.let { builder.setLargeIcon(it) }
        return builder.build()
    }

    private fun servicePendingIntent(action: String, requestCode: Int): PendingIntent {
        val intent = Intent(this, PlinthMediaService::class.java).apply {
            this.action = action
        }
        return PendingIntent.getService(
            this,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val mgr = getSystemService(NotificationManager::class.java)
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Plinth Playback",
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = "Active audio playback and lock-screen controls"
                setShowBadge(false)
                lockscreenVisibility = Notification.VISIBILITY_PUBLIC
            }
            mgr?.createNotificationChannel(channel)
        }
    }

    private fun dispatchToNative(action: String, seekMs: Long) {
        try {
            nativeOnMediaAction(action, seekMs)
        } catch (_: UnsatisfiedLinkError) {
        }
    }

    private external fun nativeOnMediaAction(action: String, seekMs: Long)

    private data class MediaSnapshot(
        val title: String = "Plinth",
        val artist: String = "Local Hi-Fi Deck",
        val album: String = "",
        val durationMs: Long = 0L,
        val positionMs: Long = 0L,
        val statusCode: Int = STATUS_PAUSED,
        val artwork: Bitmap? = null,
    )

    companion object {
        private const val CHANNEL_ID = "plinth_playback"
        private const val NOTIFICATION_ID = 1001
        private const val STATUS_STOPPED = 0
        private const val STATUS_PLAYING = 1
        private const val STATUS_PAUSED = 2

        private const val ACTION_PREV = "com.plinth.music.ACTION_PREV"
        private const val ACTION_PLAY_PAUSE = "com.plinth.music.ACTION_PLAY_PAUSE"
        private const val ACTION_NEXT = "com.plinth.music.ACTION_NEXT"
        private const val ACTION_STOP = "com.plinth.music.ACTION_STOP"

        private val stateLock = Any()
        private var currentState = MediaSnapshot()

        @Volatile
        private var instance: PlinthMediaService? = null

        /**
         * Called from Rust via JNI whenever metadata or playback state changes.
         * coverAction: -1 = keep current artwork, 0 = clear artwork, 1 = decode coverBytes.
         */
        @JvmStatic
        fun updatePlaybackFromNative(
            context: Context,
            title: String,
            artist: String,
            album: String,
            durationMs: Long,
            positionMs: Long,
            statusCode: Int,
            coverAction: Int,
            coverBytes: ByteArray?,
        ) {
            if (statusCode == STATUS_STOPPED) {
                synchronized(stateLock) {
                    currentState = currentState.copy(statusCode = STATUS_STOPPED, positionMs = 0L)
                }
                val running = instance
                if (running != null) {
                    running.stopServiceGracefully()
                } else {
                    context.stopService(Intent(context, PlinthMediaService::class.java))
                }
                return
            }

            val nextArt: Bitmap? = synchronized(stateLock) {
                when {
                    coverAction == 1 && coverBytes != null && coverBytes.isNotEmpty() -> {
                        BitmapFactory.decodeByteArray(coverBytes, 0, coverBytes.size)
                    }
                    coverAction == 0 -> null
                    else -> currentState.artwork
                }
            }

            synchronized(stateLock) {
                currentState = MediaSnapshot(
                    title = title.ifBlank { "Plinth" },
                    artist = artist.ifBlank { "Unknown Artist" },
                    album = album,
                    durationMs = durationMs.coerceAtLeast(0L),
                    positionMs = positionMs.coerceAtLeast(0L),
                    statusCode = statusCode,
                    artwork = nextArt,
                )
            }

            val running = instance
            if (running != null) {
                running.applyCurrentState(startAsForeground = false)
            } else {
                val intent = Intent(context, PlinthMediaService::class.java).apply {
                    action = "com.plinth.music.ACTION_SYNC"
                }
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    context.startForegroundService(intent)
                } else {
                    context.startService(intent)
                }
            }
        }
    }
}
