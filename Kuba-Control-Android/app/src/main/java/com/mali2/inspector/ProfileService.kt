package com.mali2.inspector

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.media.AudioPlaybackConfiguration
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.util.Log

/**
 * Keeps what the user pinned while the Mali 2 is connected: music EQ, mode, gains and automatic profiles.
 * It starts with the earbuds' connection broadcast and stops shortly after they leave.
 */
class ProfileService : Service() {
    enum class Eq { OFF, ACTIVE, WAITING, UNSUPPORTED, OLD }

    companion object {
        private const val CHANNEL = "mali_music_eq"
        private const val NOTICE = 2
        private const val ACTION_EQ_OFF = "com.mali2.inspector.EQ_OFF"
        private const val ACTION_CONNECTED = "com.mali2.inspector.CONNECTED"
        private const val LEAVE_MS = 45_000L
        private const val SETTLE_MS = 2_000L

        // Everything below is only touched on the main thread.
        private var running: ProfileService? = null
        private var refused = false
        var listener: (() -> Unit)? = null

        /** Bypasses the EQ and the automatic profiles while the hearing test plays its tones. */
        var paused = false
            set(value) {
                if (field == value) return
                field = value
                running?.refresh()
            }

        fun eqState(context: Context): Eq = when {
            Build.VERSION.SDK_INT < 28 -> Eq.OLD
            refused -> Eq.UNSUPPORTED
            SavedProfiles.curve(context) == null -> Eq.OFF
            running?.eqOn == true -> Eq.ACTIVE
            else -> Eq.WAITING
        }

        fun setCurve(context: Context, curve: MusicEq.Curve?) {
            refused = false
            SavedProfiles.saveCurve(context, curve)
            running?.autoCurve = curve
            sync(context)
        }

        /** Starts, updates or stops the service to match what is saved. */
        fun sync(context: Context) {
            if (running == null && !needed(context)) listener?.invoke()
            else start(context, null)
        }

        fun onConnected(context: Context, address: String) {
            if (needed(context) || SavedProfiles.pinned(context, address) != null) start(context, ACTION_CONNECTED)
        }

        private fun needed(context: Context) =
            SavedProfiles.curve(context) != null || SavedProfiles.rules(context).isNotEmpty()

        private fun start(context: Context, action: String?) {
            context.startForegroundService(Intent(context, ProfileService::class.java).setAction(action))
        }
    }

    private val main = Handler(Looper.getMainLooper())
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    private var effect: EqEffect? = null
    private var eqOn = false
    private var lastStart = 0
    private var jobs = 0

    /** Slot applied by a rule, or null while the pinned profile is in charge. */
    private var autoSlot: Int? = null
    private var autoCurve: MusicEq.Curve? = null

    private val leave = Runnable { if (!DeviceLink.connected(this)) stopSelf(lastStart) }
    private val decide = Runnable { applyRule() }
    private val routes = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(added: Array<out AudioDeviceInfo>) = refresh()
        override fun onAudioDevicesRemoved(removed: Array<out AudioDeviceInfo>) = refresh()
    }
    private val playback = object : AudioManager.AudioPlaybackCallback() {
        override fun onPlaybackConfigChanged(configs: MutableList<AudioPlaybackConfiguration>?) = scheduleRule()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        running = this
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, getString(R.string.keep_channel), NotificationManager.IMPORTANCE_LOW)
        )
        audio.registerAudioDeviceCallback(routes, main)
        audio.registerAudioPlaybackCallback(playback, main)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        lastStart = startId
        // Always enter the foreground first: Android ends the app if a foreground start skips this call.
        showNotice()
        if (intent?.action == ACTION_EQ_OFF) SavedProfiles.saveCurve(this, null)
        if (intent?.action == ACTION_CONNECTED) {
            autoSlot = null
            autoCurve = null
            if (!MainActivity.visible) applyPinned()
        }
        refresh()
        scheduleRule()
        return START_NOT_STICKY
    }

    private fun refresh() {
        val connected = DeviceLink.connected(this)
        main.removeCallbacks(leave)
        updateEq(connected)
        listener?.invoke()
        if (!needed(this) && jobs == 0) {
            stopSelf(lastStart)
            return
        }
        if (!connected) main.postDelayed(leave, LEAVE_MS)
        showNotice()
    }

    private fun updateEq(connected: Boolean) {
        eqOn = false
        if (Build.VERSION.SDK_INT < 28 || refused) return
        val curve = if (autoSlot != null) autoCurve else SavedProfiles.curve(this)
        try {
            if (curve == null) {
                effect?.release()
                effect = null
                return
            }
            val current = effect ?: EqEffect().also { effect = it }
            current.apply(curve)
            current.enable(connected && !paused)
            eqOn = connected && !paused
        } catch (error: RuntimeException) {
            Log.w("ProfileService", "Global equalizer refused", error)
            effect?.release()
            effect = null
            refused = true
        }
    }

    private fun job(action: (AncIdentity.Session) -> Unit, done: (Boolean) -> Unit) {
        val device = DeviceLink.device(this) ?: return
        jobs++
        DeviceLink.run(device, action) { ok ->
            jobs--
            done(ok)
            if (running === this) refresh()
        }
    }

    /** The audio route appears a moment after the connection broadcast. */
    private fun applyPinned(attempt: Int = 0) {
        jobs++
        main.postDelayed({
            jobs--
            val device = DeviceLink.device(this)
            if (device == null && attempt < 4) applyPinned(attempt + 1)
            else {
                val pinned = device?.let { SavedProfiles.pinned(this, it.address) }
                if (pinned != null && !MainActivity.visible) {
                    job({ session ->
                        pinned.gains?.let(session::applyProfileGains)
                        pinned.mode?.let(session::setMode)
                    }) { ok -> if (ok) DeviceLink.confirm(pinned.mode) }
                }
                if (running === this) refresh()
            }
        }, SETTLE_MS)
    }

    private fun scheduleRule() {
        main.removeCallbacks(decide)
        main.postDelayed(decide, SETTLE_MS)
    }

    private fun applyRule() {
        if (paused || !DeviceLink.connected(this)) return
        val rules = SavedProfiles.rules(this)
        val inCall = audio.mode == AudioManager.MODE_IN_CALL || audio.mode == AudioManager.MODE_IN_COMMUNICATION
        val slot = AutoProfile.kind(audio.activePlaybackConfigurations.map { it.audioAttributes.usage }, inCall)
            ?.let(rules::get)
        if (slot == autoSlot) return
        autoSlot = slot
        val profile = slot?.let { SavedProfiles.room(this, it) }
        autoCurve = profile?.curve
        if (profile == null) {
            autoSlot = null
            applyPinned()
        } else {
            job({ session ->
                session.setSides(profile.anc, profile.trans)
                profile.mode?.let(session::setMode)
            }) { ok -> if (ok) DeviceLink.confirm(profile.mode) }
        }
        refresh()
    }

    private fun showNotice() {
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE
        )
        val notice = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_kuba_notification)
            .setContentTitle(getString(R.string.keep_title))
            .setContentText(getString(if (eqOn) R.string.eq_active else R.string.keep_text))
            .setContentIntent(open)
            .setOngoing(true)
        if (eqOn) {
            val off = PendingIntent.getService(
                this, 1, Intent(this, ProfileService::class.java).setAction(ACTION_EQ_OFF),
                PendingIntent.FLAG_IMMUTABLE
            )
            notice.addAction(Notification.Action.Builder(null, getString(R.string.eq_off), off).build())
        }
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(NOTICE, notice.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else startForeground(NOTICE, notice.build())
    }

    override fun onDestroy() {
        running = null
        main.removeCallbacksAndMessages(null)
        audio.unregisterAudioDeviceCallback(routes)
        audio.unregisterAudioPlaybackCallback(playback)
        effect?.release()
        effect = null
        eqOn = false
        listener?.invoke()
        super.onDestroy()
    }
}
