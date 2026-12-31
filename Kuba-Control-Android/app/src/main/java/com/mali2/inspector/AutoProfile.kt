package com.mali2.inspector

import android.media.AudioAttributes

/** Chooses a rule from the kind of sound the phone is playing. */
internal object AutoProfile {
    enum class Kind { CALL, GAME, MEDIA }

    /** Applies the profile slot [room], the EQ [curve], or both, while [kind] is playing. */
    class Rule(val kind: Kind, val room: Int?, val curve: MusicEq.Curve?)

    val defaultCycle = listOf(AncIdentity.Mode.NORMAL, AncIdentity.Mode.TRANSPARENCIA, AncIdentity.Mode.ANC)

    /** Calls win, then games, then any music or video. */
    fun choose(rules: List<Rule>, usages: Collection<Int>, inCall: Boolean): Rule? {
        fun of(kind: Kind) = rules.firstOrNull { it.kind == kind }
        if (inCall || AudioAttributes.USAGE_VOICE_COMMUNICATION in usages) return of(Kind.CALL)
        return when {
            AudioAttributes.USAGE_GAME in usages -> of(Kind.GAME)
            AudioAttributes.USAGE_MEDIA in usages -> of(Kind.MEDIA)
            else -> null
        }
    }

    fun next(cycle: List<AncIdentity.Mode>, current: AncIdentity.Mode?) =
        cycle[(cycle.indexOf(current) + 1) % cycle.size]
}
