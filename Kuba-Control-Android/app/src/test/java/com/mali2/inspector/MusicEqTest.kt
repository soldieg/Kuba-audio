package com.mali2.inspector

import android.media.AudioAttributes
import com.mali2.inspector.AncIdentity.Mode
import com.mali2.inspector.MusicEq.Curve
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MusicEqTest {
    private fun flat(size: Int, gain: Double = 0.0) = List(size) { gain }

    @Test fun everyBandContainsItsCentre() {
        assertEquals(setOf(10, 15, 31), MusicEq.sizes)
        for (size in MusicEq.sizes) {
            val hz = MusicEq.centres(size)
            val edges = MusicEq.cutoffs(size)
            for (band in 0 until size) {
                assertTrue(hz[band] < edges[band])
                if (band > 0) assertTrue(hz[band] > edges[band - 1])
            }
        }
    }

    @Test fun headroomIsSharedAndBalanceLowersOneEar() {
        val left = listOf(5.0) + flat(9)
        assertEquals(-5f, MusicEq.inputGain(Curve(left, flat(10)), 0), 0f)
        assertEquals(-5f, MusicEq.inputGain(Curve(left, flat(10)), 1), 0f)
        assertEquals(-3f, MusicEq.inputGain(Curve(flat(15), flat(15), 3.0), 0), 0f)
        assertEquals(0f, MusicEq.inputGain(Curve(flat(15), flat(15), 3.0), 1), 0f)
        assertEquals(-2f, MusicEq.inputGain(Curve(flat(31), flat(31), -2.0), 1), 0f)
        assertEquals(0f, MusicEq.inputGain(Curve(flat(10, -3.0), flat(10, -3.0)), 0), 0f)
    }

    @Test fun rejectsInvalidCurves() {
        assertTrue(MusicEq.valid(Curve(flat(31, 0.5), flat(31, -12.0), 12.0)))
        assertFalse(MusicEq.valid(Curve(flat(9), flat(9))))
        assertFalse(MusicEq.valid(Curve(flat(10), flat(15))))
        assertFalse(MusicEq.valid(Curve(flat(10, 12.5), flat(10))))
        assertFalse(MusicEq.valid(Curve(flat(10, Double.NaN), flat(10))))
        assertFalse(MusicEq.valid(Curve(flat(10), flat(10), 13.0)))
    }

    @Test fun toneStaysInTheChosenEarAndLevel() {
        for (ear in 0..1) {
            val data = ToneTest.samples(1000.0, ear, -40.0)
            val chosen = data.filterIndexed { i, _ -> i % 2 == ear }.maxOf { kotlin.math.abs(it) }
            assertEquals(0.01f, chosen, 0.0002f)
            assertTrue(data.filterIndexed { i, _ -> i % 2 != ear }.all { it == 0f })
        }
        assertEquals(0.1f, ToneTest.samples(1000.0, 0, 20.0).max(), 0.002f)
    }

    @Test fun callsWinThenTheAppThenTheKindOfSound() {
        val media = AudioAttributes.USAGE_MEDIA
        val game = AudioAttributes.USAGE_GAME
        val rules = AutoProfile.Kind.entries.map { AutoProfile.Rule(it, null, it.ordinal, null) } +
            AutoProfile.Rule(null, "music.app", 3, null)
        fun room(usages: List<Int>, call: Boolean, app: String?) = AutoProfile.choose(rules, usages, call, app)?.room
        assertEquals(0, room(listOf(media, game), true, "music.app"))
        assertEquals(3, room(listOf(media, game), false, "music.app"))
        assertEquals(1, room(listOf(media, game), false, "other.app"))
        assertEquals(2, room(listOf(media), false, null))
        assertNull(room(listOf(AudioAttributes.USAGE_NOTIFICATION), false, null))
    }

    @Test fun cycleWrapsAndStartsAtTheFirstMode() {
        val cycle = listOf(Mode.NORMAL, Mode.ANC)
        assertEquals(Mode.NORMAL, AutoProfile.next(cycle, null))
        assertEquals(Mode.NORMAL, AutoProfile.next(cycle, Mode.TRANSPARENCIA))
        assertEquals(Mode.ANC, AutoProfile.next(cycle, Mode.NORMAL))
        assertEquals(Mode.NORMAL, AutoProfile.next(cycle, Mode.ANC))
    }
}
