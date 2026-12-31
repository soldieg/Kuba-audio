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
 * It also owns the notification panel and carries out the buttons of the panel and of the widget.
 */
class ProfileService : Service() {
    enum class Eq { OFF, ACTIVE, WAITING, UNSUPPORTED, OLD }

    companion object {
        private const val CHANNEL = "mali_panel"
        private const val CHANNEL_HIDDEN = "mali_panel_hidden"
        private const val NOTICE = 2
        const val ACTION_EQ = "com.mali2.inspector.EQ"
        const val ACTION_MODE = "com.mali2.inspector.MODE"
        const val ACTION_ROOM = "com.mali2.inspector.ROOM"
        const val ACTION_LINK = "com.mali2.inspector.LINK"
        const val EXTRA_VALUE = "value"
        private const val ACTION_CONNECTED = "com.mali2.inspector.CONNECTED"
        private const val LEAVE_MS = 20_000L
        private const val ROUTE_MS = 300L
        private const val ROUTE_ATTEMPTS = 25
        private const val RULE_MS = 500L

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
            sync(context)
        }

        /** Starts, updates or stops the service to match what is saved. */
        fun sync(context: Context) {
            if (running == null && !needed(context)) listener?.invoke()
            else context.startForegroundService(Intent(context, ProfileService::class.java))
            PanelWidget.update(context)
        }

        fun onConnected(context: Context, address: String) {
            // The audio route is not ready yet, so do not ask whether the earbuds are connected.
            if (!needed(context) && !shown(context) && SavedProfiles.pinned(context, address) == null) return
            try {
                context.startForegroundService(
                    Intent(context, ProfileService::class.java).setAction(ACTION_CONNECTED)
                )
            } catch (refused: IllegalStateException) {
                Log.w("ProfileService", "Android refused the background start", refused)
            }
        }

        fun redraw() {
            running?.showNotice()
        }

        private fun needed(context: Context) = SavedProfiles.curve(context) != null ||
            SavedProfiles.rules(context).isNotEmpty() ||
            (shown(context) && DeviceLink.connected(context))

        private fun shown(context: Context) = SavedProfiles.panel(context) || PanelWidget.installed(context)
    }

    private val main = Handler(Looper.getMainLooper())
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    private var effect: EqEffect? = null
    private var eqOn = false
    private var lastStart = 0
    private var jobs = 0

    /** Rule in charge, or null while the pinned profile is. [before] is what the rule replaced. */
    private var rule: AutoProfile.Rule? = null
    private var ruleKey = ""
    private var before: SavedProfiles.Pinned? = null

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
        val manager = getSystemService(NotificationManager::class.java)
        for ((id, name, level) in listOf(
            Triple(CHANNEL, R.string.keep_channel, NotificationManager.IMPORTANCE_LOW),
            Triple(CHANNEL_HIDDEN, R.string.keep_channel_hidden, NotificationManager.IMPORTANCE_MIN)
        )) {
            manager.createNotificationChannel(NotificationChannel(id, getString(name), level).apply {
                setShowBadge(false)
            })
        }
        audio.registerAudioDeviceCallback(routes, main)
        audio.registerAudioPlaybackCallback(playback, main)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        lastStart = startId
        // Always enter the foreground first: Android ends the app if a foreground start skips this call.
        showNotice()
        val value = intent?.getIntExtra(EXTRA_VALUE, -1) ?: -1
        when (intent?.action) {
            ACTION_EQ -> {
                refused = false
                val on = SavedProfiles.curve(this) != null
                SavedProfiles.saveCurve(this, if (on) null else SavedProfiles.lastCurve(this))
            }
            ACTION_MODE -> AncIdentity.Mode.entries.getOrNull(value)?.let(::useMode)
            ACTION_ROOM -> useRoom(value)
            ACTION_LINK -> DeviceLink.paired(this).firstOrNull()?.let { device ->
                DeviceLink.setAudio(this, device, true) { }
            }
            ACTION_CONNECTED -> {
                forgetRule()
                // An open screen reads the earbuds by itself and may already have fresh values.
                if (!MainActivity.visible) {
                    DeviceLink.forget()
                    applyPinned()
                }
            }
        }
        refresh()
        scheduleRule()
        return START_NOT_STICKY
    }

    private fun forgetRule() {
        rule = null
        ruleKey = ""
        before = null
    }

    private fun refresh() {
        val connected = DeviceLink.connected(this)
        main.removeCallbacks(leave)
        updateEq(connected)
        listener?.invoke()
        PanelWidget.update(this)
        if (!connected) {
            if (jobs == 0) main.postDelayed(leave, LEAVE_MS)
        } else if (!needed(this) && jobs == 0) {
            stopSelf(lastStart)
            return
        }
        showNotice()
    }

    /** The rule's own curve, then the curve of its profile, then the pinned one. */
    private fun curve(): MusicEq.Curve? {
        val saved = SavedProfiles.curve(this) ?: return null
        val active = rule ?: return saved
        return active.curve ?: active.room?.let { SavedProfiles.room(this, it)?.curve } ?: saved
    }

    private fun updateEq(connected: Boolean) {
        eqOn = false
        if (Build.VERSION.SDK_INT < 28 || refused) return
        val curve = curve()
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

    private fun <T> job(action: (AncIdentity.Session) -> T, done: (T) -> Unit) {
        val device = DeviceLink.device(this) ?: return
        jobs++
        DeviceLink.run(device, action) { result ->
            jobs--
            result.onSuccess(done)
            if (running === this) refresh()
        }
    }

    private fun useMode(mode: AncIdentity.Mode) {
        val device = DeviceLink.device(this) ?: return
        jobs++
        DeviceLink.setMode(applicationContext, device, mode) {
            jobs--
            if (running === this) refresh()
        }
    }

    /** Applies a saved profile and pins it, like the button in the app. */
    private fun useRoom(index: Int) {
        val profile = SavedProfiles.room(this, index) ?: return
        val device = DeviceLink.device(this) ?: return
        forgetRule()
        SavedProfiles.saveCurve(this, profile.curve)
        job({ session ->
            val gains = session.setSides(profile.anc, profile.trans)
            profile.mode?.let(session::setMode)
            gains
        }) { gains ->
            SavedProfiles.pin(this, device.address, profile.mode ?: DeviceLink.lastMode, gains)
            DeviceLink.confirm(this, profile.mode, gains)
        }
    }

    /** The audio route appears a moment after the connection broadcast. */
    private fun applyPinned(attempt: Int = 0) {
        val device = DeviceLink.device(this)
        if (device == null) {
            if (attempt >= ROUTE_ATTEMPTS) return
            jobs++
            main.postDelayed({
                jobs--
                applyPinned(attempt + 1)
            }, ROUTE_MS)
            return
        }
        if (MainActivity.visible) return
        val pinned = SavedProfiles.pinned(this, device.address)
        if (pinned != null) apply(pinned) else DeviceLink.warm(this)
    }

    private fun apply(pinned: SavedProfiles.Pinned) = job({ session ->
        pinned.gains?.let(session::applyProfileGains)
        pinned.mode?.let(session::setMode)
    }) { DeviceLink.confirm(this, pinned.mode, pinned.gains) }

    private fun scheduleRule() {
        main.removeCallbacks(decide)
        main.postDelayed(decide, RULE_MS)
    }

    private fun applyRule() {
        val device = DeviceLink.device(this)
        if (paused || device == null) return
        val rules = SavedProfiles.rules(this)
        val inCall = audio.mode == AudioManager.MODE_IN_CALL || audio.mode == AudioManager.MODE_IN_COMMUNICATION
        val usages = audio.activePlaybackConfigurations.map { it.audioAttributes.usage }
        val app = if (rules.any { it.app != null }) AutoProfile.playingApp(this) else null
        val next = AutoProfile.choose(rules, usages, inCall, app)
        val key = next?.let { "${it.kind}|${it.app}|${it.room}" }.orEmpty()
        val changed = key != ruleKey
        val hadRoom = rule?.room != null
        rule = next
        ruleKey = key
        if (!changed) return refresh()
        val profile = next?.room?.let { SavedProfiles.room(this, it) }
        if (profile != null) {
            val mode = DeviceLink.lastMode
            job({ session ->
                val old = session.readProfileGains()
                val gains = session.setSides(profile.anc, profile.trans)
                profile.mode?.let(session::setMode)
                old to gains
            }) { (old, gains) ->
                if (before == null) before = SavedProfiles.Pinned(mode, old)
                DeviceLink.confirm(this, profile.mode, gains)
            }
        } else if (hadRoom) {
            (SavedProfiles.pinned(this, device.address) ?: before)?.let(::apply)
            before = null
        }
        refresh()
    }

    private fun showNotice() {
        val hidden = SavedProfiles.hideIcon(this)
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE
        )
        val notice = Notification.Builder(this, if (hidden) CHANNEL_HIDDEN else CHANNEL)
            // Android always reserves an icon for a running service, so the hidden option uses an empty one.
            .setSmallIcon(if (hidden) R.drawable.ic_empty else R.drawable.ic_kuba_notification)
            .setContentTitle(getString(R.string.keep_title))
            .setContentText(getString(if (eqOn) R.string.eq_active else R.string.keep_text))
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
        if (SavedProfiles.panel(this)) {
            notice.setStyle(Notification.DecoratedCustomViewStyle())
                .setCustomContentView(Panel.views(this, Panel.Size.LINE))
                .setCustomBigContentView(Panel.views(this, Panel.Size.FULL))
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
        PanelWidget.update(this)
        super.onDestroy()
    }
}
