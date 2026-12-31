package com.mali2.inspector

import android.annotation.TargetApi
import android.media.audiofx.DynamicsProcessing

/**
 * Music EQ on the phone's global output mix (session 0). Nothing is written to the earbuds.
 * Android marks that session as deprecated, so some phones refuse it with a RuntimeException.
 */
@TargetApi(28)
internal class EqEffect {
    private companion object {
        /** Long enough to tell bass bands apart. The Android default of 10 ms blurs everything under 100 Hz. */
        const val FRAME_MS = 40f
    }

    private var effect: DynamicsProcessing? = null
    private var applied: MusicEq.Curve? = null

    fun apply(curve: MusicEq.Curve) {
        val current = effect
        if (current != null && applied == curve) return
        if (current != null && applied?.size == curve.size) {
            for (ear in 0..1) {
                current.setInputGainbyChannel(ear, MusicEq.inputGain(curve, ear))
                current.setPreEqByChannelIndex(ear, bands(curve, ear))
            }
            applied = curve
            return
        }
        release()
        effect = DynamicsProcessing(0, 0, config(curve))
        applied = curve
    }

    fun enable(on: Boolean) {
        val current = effect ?: return
        current.enabled = on
        check(!on || current.enabled) { "effect stayed disabled" }
    }

    fun release() {
        effect?.release()
        effect = null
        applied = null
    }

    private fun bands(curve: MusicEq.Curve, ear: Int): DynamicsProcessing.Eq {
        val edges = MusicEq.cutoffs(curve.size)
        return DynamicsProcessing.Eq(true, true, curve.size).apply {
            curve.ear(ear).forEachIndexed { band, gain ->
                setBand(band, DynamicsProcessing.EqBand(true, edges[band], gain.toFloat()))
            }
        }
    }

    private fun config(curve: MusicEq.Curve): DynamicsProcessing.Config {
        val builder = DynamicsProcessing.Config.Builder(
            DynamicsProcessing.VARIANT_FAVOR_FREQUENCY_RESOLUTION,
            2, true, curve.size, false, 0, false, 0, true
        ).setPreferredFrameDuration(FRAME_MS)
        for (ear in 0..1) {
            builder.setInputGainByChannelIndex(ear, MusicEq.inputGain(curve, ear))
            builder.setPreEqByChannelIndex(ear, bands(curve, ear))
        }
        return builder.build()
    }
}
