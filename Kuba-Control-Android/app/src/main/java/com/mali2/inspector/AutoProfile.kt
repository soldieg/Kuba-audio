package com.mali2.inspector

import android.content.ComponentName
import android.content.Context
import android.media.AudioAttributes
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.service.notification.NotificationListenerService

/** Chooses a rule from the app or from the kind of sound the phone is playing. */
internal object AutoProfile {
    enum class Kind { CALL, GAME, MEDIA }

    /** Applies the profile slot [room], the EQ [curve], or both, while [app] or [kind] is playing. */
    class Rule(val kind: Kind?, val app: String?, val room: Int?, val curve: MusicEq.Curve?)

    val defaultCycle = listOf(AncIdentity.Mode.NORMAL, AncIdentity.Mode.TRANSPARENCIA, AncIdentity.Mode.ANC)

    /** Calls win, then the exact app, then games, then any music or video. */
    fun choose(rules: List<Rule>, usages: Collection<Int>, inCall: Boolean, app: String?): Rule? {
        fun of(kind: Kind) = rules.firstOrNull { it.kind == kind }
        if (inCall || AudioAttributes.USAGE_VOICE_COMMUNICATION in usages) return of(Kind.CALL)
        rules.firstOrNull { it.app != null && it.app == app }?.let { return it }
        return when {
            AudioAttributes.USAGE_GAME in usages -> of(Kind.GAME)
            AudioAttributes.USAGE_MEDIA in usages -> of(Kind.MEDIA)
            else -> null
        }
    }

    fun next(cycle: List<AncIdentity.Mode>, current: AncIdentity.Mode?) =
        cycle[(cycle.indexOf(current) + 1) % cycle.size]

    fun access(context: Context) = ComponentName(context, MediaWatch::class.java)

    fun hasAccess(context: Context) = try {
        context.getSystemService(MediaSessionManager::class.java).getActiveSessions(access(context))
        true
    } catch (denied: SecurityException) {
        false
    }

    /** Package of the app that is playing, or null without the access that the user grants in Android settings. */
    fun playingApp(context: Context): String? = try {
        context.getSystemService(MediaSessionManager::class.java).getActiveSessions(access(context))
            .firstOrNull { it.playbackState?.state == PlaybackState.STATE_PLAYING }?.packageName
    } catch (denied: SecurityException) {
        null
    }
}

/** Android only tells which app is playing to apps with this access. No notification is read. */
class MediaWatch : NotificationListenerService()
