package com.mali2.inspector

import com.mali2.inspector.AncIdentity.Failure
import com.mali2.inspector.AncIdentity.Fault
import com.mali2.inspector.AncIdentity.Gain
import com.mali2.inspector.AncIdentity.Mode
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.*
import org.junit.Test

class AncIdentityTest {
    private val captured = hex("AA55020008000456322E312E31002241AA55030002003907C768")
    private val sent = ByteArrayOutputStream()

    private fun hex(value: String) = value.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

    // Independent fixture encoder for simulated replies.
    private fun reply(seq: Int, payload: ByteArray): ByteArray {
        val bytes = byteArrayOf(0xaa.toByte(), 0x55, seq.toByte(), 0, payload.size.toByte(), 0) + payload
        var crc = 0
        for (value in bytes) {
            crc = crc xor ((value.toInt() and 255) shl 8)
            repeat(8) {
                crc = ((crc shl 1) xor (if (crc and 0x8000 != 0) 0x1021 else 0)) and 0xffff
            }
        }
        return bytes + byteArrayOf(crc.toByte(), (crc ushr 8).toByte())
    }

    private fun gain(value: Float) = ByteBuffer.allocate(5).order(ByteOrder.LITTLE_ENDIAN)
        .put(0x2a).putFloat(value).array()

    private fun session(vararg responses: ByteArray): AncIdentity.Session {
        val incoming = ByteArrayOutputStream()
        incoming.write(captured)
        responses.forEachIndexed { index, data -> incoming.write(reply((index + 3) % 255 + 1, data)) }
        return AncIdentity.connect(incoming.toByteArray().inputStream(), sent)
    }

    @Test fun filtersAreReadInThreeChunksAndSeparated() {
        val raw = ByteBuffer.allocate(496).order(ByteOrder.LITTLE_ENDIAN)
        raw.put(byteArrayOf(1,0,2,0,0,0,0,0,24,1,3,0,24,1,-56,0))
        repeat(12) { k ->
            raw.putDouble(if (k == 7) 0.5 else 1.0)
            repeat(4) { raw.putDouble(0.0) }
        }
        val parts = raw.array().toList().chunked(200).map { byteArrayOf(0x35)+it.toByteArray() }
        val curves = session(byteArrayOf(0x3f),byteArrayOf(0x34,-16,1,0,0),*parts.toTypedArray()).readFilters()
        assertEquals(501,curves.first().size)
        assertEquals(0.0,curves[0][100],1e-9)
        assertEquals(-6.0206,curves[1][100],1e-4)
        raw.putDouble(16,Double.NaN)
        assertThrows(Failure::class.java) { FilterResponse.decode(raw.array()) }
        assertThrows(Failure::class.java) { FilterResponse.decode(byteArrayOf()) }
    }

    @Test fun meterRecognizesSilenceAndTone() {
        val audio = ShortArray(4096) { (16384*kotlin.math.sin(2*kotlin.math.PI*it/44.1)).toInt().toShort() }
        val bins = AudioReadings.spectrum(audio,audio.size,44100)
        assertEquals(-6.02,bins[4],0.05)
        assertTrue(bins[3] < -40)
        assertTrue(AudioReadings.spectrum(ShortArray(512),512,16000).all { it == -100.0 })
    }

    @Test fun capturedHandshake() {
        val identity = session().identity
        assertEquals("V2.1.1", identity.protocol)
        assertEquals(7, identity.chipCode)
        assertEquals("JL710N", identity.family)
        assertArrayEquals(hex("AA550200010004E336AA5503000100394C7B"), sent.toByteArray())
    }

    @Test fun corruptChecksumStopsBeforeChipQuery() {
        captured[15] = (captured[15].toInt() xor 1).toByte()
        assertEquals(Fault.CHECKSUM, assertThrows(Failure::class.java) { session() }.fault)
        assertEquals(9, sent.size())
    }

    @Test fun unsupportedChipRejectsModeBeforeWriting() {
        val incoming = captured.copyOf(16) + reply(3, byteArrayOf(0x39, 0xa7.toByte()))
        val session = AncIdentity.connect(incoming.inputStream(), sent)
        assertEquals(Fault.UNSUPPORTED_CHIP, assertThrows(Failure::class.java) {
            session.setMode(Mode.NORMAL)
        }.fault)
        assertEquals(18, sent.size())
    }

    @Test fun verifyModeAndGain() {
        val session = session(byteArrayOf(0x15), gain(0.5f))
        session.setMode(Mode.TRANSPARENCIA)
        assertEquals(0.5f, session.readGain(Gain.FF_LEFT), 0f)
        assertArrayEquals(hex("AA55050005002A14000000"), sent.toByteArray().copyOfRange(27, 38))
    }

    @Test fun profileOrderIsStableAcrossUpdates() {
        val session = session(gain(.1f), gain(.2f), gain(.3f), gain(.4f))
        assertArrayEquals(intArrayOf(.1f.toBits(), .2f.toBits(), .3f.toBits(), .4f.toBits()), session.readProfileGains())
        assertEquals(listOf(0x14, 0x58, 0x44, 0x5a), (0..3).map { sent.toByteArray()[25 + 13 * it].toInt() })
    }

    @Test fun equalProfileOnlyReadsGains() {
        val session = session(*Array(4) { gain(.5f) })
        session.applyProfileGains(IntArray(4) { .5f.toBits() })
        assertEquals(18 + 4 * 13, sent.size())
    }

    @Test fun invalidProfilesNeverWrite() {
        val session = session()
        for (value in listOf(1.5f, Float.NaN, Float.POSITIVE_INFINITY, 0f)) {
            val bits = IntArray(4) { .5f.toBits() }
            bits[2] = value.toBits()
            assertEquals(Fault.PROFILE_RANGE, assertThrows(Failure::class.java) {
                session.applyProfileGains(bits)
            }.fault)
        }
        assertEquals(18, sent.size())
    }

    @Test fun changeOnlyOneSideAndVerify() {
        val session = session(gain(.5f), gain(.5f), gain(.5f), gain(.5f), byteArrayOf(0x29), gain(.25f))
        val bits = IntArray(4) { .5f.toBits() }
        bits[1] = .25f.toBits()
        session.applyProfileGains(bits)
        val bytes = sent.toByteArray()
        assertEquals(18 + 5 * 13 + 17, bytes.size)
        assertArrayEquals(hex("29580000000000803E"), bytes.copyOfRange(76, 85))
    }

    @Test fun failedPairRestoresInReverseOrder() {
        val ok = byteArrayOf(0x29)
        val session = session(gain(.5f), gain(.5f), ok, gain(1f), byteArrayOf(0xfe.toByte(), 1),
            ok, gain(.5f), ok, gain(.5f))
        val failure = assertThrows(Failure::class.java) { session.setAbsoluteGains(0.0, null) }
        assertEquals(Fault.RECOVERED, failure.fault)
        assertEquals(Fault.REJECTED, (failure.cause as Failure).fault)
        val bytes = sent.toByteArray()
        assertEquals(listOf(0x14, 0x58, 0x58, 0x14), listOf(44, 74, 91, 121).map { bytes[it + 7].toInt() })
    }

    @Test fun lostVerificationReportsPartialRecovery() {
        val session = session(gain(.5f), gain(.5f), byteArrayOf(0x29), *Array(4) { gain(.3f) })
        val failure = assertThrows(Failure::class.java) { session.setAbsoluteGains(0.0, null) }
        assertEquals(Fault.PARTIAL, failure.fault)
        assertEquals(Fault.GAIN_MISMATCH, (failure.cause as Failure).fault)
    }

    @Test fun sequenceWrapSkipsZero() {
        val session = session(*Array(253) { byteArrayOf(0x13) })
        repeat(253) { session.setMode(Mode.NORMAL) }
        assertEquals(1, sent.toByteArray()[18 + 252 * 9 + 2].toInt())
    }
}
