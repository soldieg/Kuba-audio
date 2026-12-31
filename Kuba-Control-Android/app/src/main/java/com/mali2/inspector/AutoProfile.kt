package com.mali2.inspector

import android.media.AudioAttributes

/** Chooses a profile from the kind of sound the phone is playing. No extra permission is needed. */
internal object AutoProfile {
    /** In order of priority. */
    enum class Kind { CALL, GAME, MEDIA }

    val defaultCycle = listOf(AncIdentity.Mode.NORMAL, AncIdentity.Mode.TRANSPARENCIA, AncIdentity.Mode.ANC)

    fun kind(usages: Collection<Int>, inCall: Boolean): Kind? = when {
        inCall || AudioAttributes.USAGE_VOICE_COMMUNICATION in usages -> Kind.CALL
        AudioAttributes.USAGE_GAME in usages -> Kind.GAME
        AudioAttributes.USAGE_MEDIA in usages -> Kind.MEDIA
        else -> null
    }

    fun next(cycle: List<AncIdentity.Mode>, current: AncIdentity.Mode?) =
        cycle[(cycle.indexOf(current) + 1) % cycle.size]
}
