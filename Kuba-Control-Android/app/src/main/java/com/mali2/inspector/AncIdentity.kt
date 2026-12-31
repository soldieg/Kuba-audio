package com.mali2.inspector

import java.io.DataInputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.EnumMap
import java.util.Locale
import kotlin.math.abs
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.roundToLong

internal class AncIdentity private constructor(val protocol: String, val chipCode: Int) {
    enum class Fault {
        VERSION_FORMAT, FAMILY_FORMAT, UNSUPPORTED_CHIP, MODE_REJECTED, GAIN_FORMAT,
        GAIN_VALUE, GAIN_RANGE, GAIN_PAIR, INCOMPLETE_PROFILE, PROFILE_RANGE, INTERRUPTED,
        FILTER_SIZE, HEADER, LENGTH, CHECKSUM, UNEXPECTED, UNSUPPORTED_VERSION,
        GAIN_MISMATCH, REJECTED, RECOVERED, PARTIAL
    }

    class Failure(val fault: Fault, val detail: Any? = null) :
        IOException(fault.name, detail as? Throwable)

    val family: String? get() = if (chipCode == 0x07 || chipCode == 0xA7) "JL710N" else null

    enum class Mode(val command: Int) {
        NORMAL(0x13), ANC(0x14), TRANSPARENCIA(0x15)
    }

    // This order also indexes the localized gain names.
    enum class Gain(val id: Int, val original: Float = 1f) {
        FF_LEFT(0x14, Float.fromBits(0x3E00E9F9)),
        FB_LEFT(0x1F),
        TRANS_LEFT(0x44, Float.fromBits(0x3F004DCE)),
        COMP_LEFT(0x57),
        FF_RIGHT(0x58, Float.fromBits(0x3E00E9F9)),
        FB_RIGHT(0x59),
        TRANS_RIGHT(0x5A, Float.fromBits(0x3F004DCE)),
        COMP_RIGHT(0x5B)
    }

    companion object {
        // Preserve the existing cache order even though the wire table groups by side.
        private val profile = listOf(Gain.FF_LEFT, Gain.FF_RIGHT, Gain.TRANS_LEFT, Gain.TRANS_RIGHT)

        /** Version, ANC structure, filter size, chip, ANC channel, filter count and all gains. */
        val READ_ONLY = listOf(0x04, 0x2E, 0x30, 0x39, 0x3E, 0x43, 0x2C)

        fun connect(source: InputStream, output: OutputStream) = Session(source, output)

        fun db(value: Float): Double =
            if (value > 0) 20 * log10(value.toDouble()) else Double.NEGATIVE_INFINITY

        private fun little(count: Int) = ByteBuffer.allocate(count).order(ByteOrder.LITTLE_ENDIAN)

        private fun crc16(initial: Int, bytes: ByteArray, length: Int = bytes.size): Int {
            var crc = initial
            for (i in 0 until length) {
                crc = crc xor ((bytes[i].toInt() and 0xff) shl 8)
                repeat(8) {
                    val polynomial = if (crc and 0x8000 != 0) 0x1021 else 0
                    crc = ((crc shl 1) xor polynomial) and 0xffff
                }
            }
            return crc
        }
    }

    class Session(source: InputStream, private val output: OutputStream) {
        private val input = DataInputStream(source)
        private var sequence = 2
        val identity: AncIdentity

        init {
            val version = query(4)
            if (version.size != 8 || version[7].toInt() != 0) throw Failure(Fault.VERSION_FORMAT)
            val protocol = String(version, 1, 6, Charsets.US_ASCII)
            if (protocol != "V2.1.1") throw Failure(Fault.UNSUPPORTED_VERSION, protocol)
            val chip = query(0x39)
            if (chip.size != 2) throw Failure(Fault.FAMILY_FORMAT)
            identity = AncIdentity(protocol, chip[1].toInt() and 0xff)
        }

        private fun requireControlProfile() {
            if (identity.chipCode != 0x07) throw Failure(Fault.UNSUPPORTED_CHIP)
        }

        fun setMode(mode: Mode) {
            requireControlProfile()
            if (query(mode.command).size != 1) throw Failure(Fault.MODE_REJECTED)
        }

        fun readGain(gain: Gain): Float {
            requireControlProfile()
            val data = query(0x2A, little(4).putInt(gain.id).array())
            if (data.size != 5) throw Failure(Fault.GAIN_FORMAT)
            val value = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN).getFloat(1)
            if (!value.isFinite()) throw Failure(Fault.GAIN_VALUE)
            return value
        }

        fun readGains(names: Array<String>, linearLabel: String): String =
            Gain.entries.joinToString("\n") { gain ->
                val value = readGain(gain)
                val formatted = if (value > 0) {
                    String.format(Locale.ROOT, "%.2f dB", db(value))
                } else {
                    String.format(Locale.ROOT, "%s %.6f", linearLabel, value)
                }
                names[gain.ordinal] + ": " + formatted
            }

        private fun pairValue(decibels: Double, transparency: Boolean): Float {
            val max = if (transparency) 0.0 else 3.0
            if (!decibels.isFinite() || decibels !in -30.0..max) throw Failure(Fault.GAIN_RANGE)
            if (transparency && decibels == -6.0) return Gain.TRANS_LEFT.original
            if (!transparency && decibels == -18.0) return Gain.FF_LEFT.original
            return 10.0.pow(decibels / 20).toFloat()
        }

        fun setPair(transparency: Boolean, requested: Double, relative: Boolean): Float {
            requireControlProfile()
            val left = if (transparency) Gain.TRANS_LEFT else Gain.FF_LEFT
            val right = if (transparency) Gain.TRANS_RIGHT else Gain.FF_RIGHT
            if (relative && abs(requested) != 1.0) throw Failure(Fault.GAIN_RANGE)
            if (!relative) pairValue(requested, transparency)
            val before = mapOf(left to readGain(left), right to readGain(right))
            val target = if (relative) {
                val leftDb = db(before.getValue(left))
                val rightDb = db(before.getValue(right))
                if (!leftDb.isFinite() || !rightDb.isFinite() || abs(leftDb - rightDb) > 0.01) {
                    throw Failure(Fault.GAIN_PAIR)
                }
                val next = (leftDb * 100).roundToLong() / 100.0 + requested
                next.coerceIn(-30.0, if (transparency) 0.0 else 3.0)
            } else requested
            val value = pairValue(target, transparency)
            writeVerified(mapOf(left to value, right to value), before)
            return value
        }

        fun setAbsoluteGains(anc: Double?, trans: Double?): IntArray =
            setSides(anc?.let { doubleArrayOf(it, it) }, trans?.let { doubleArrayOf(it, it) })

        /** Gains in dB as left and right. A null pair stays unchanged. */
        fun setSides(anc: DoubleArray?, trans: DoubleArray?): IntArray {
            requireControlProfile()
            val target = EnumMap<Gain, Float>(Gain::class.java)
            if (anc != null) {
                target[Gain.FF_LEFT] = pairValue(anc[0], false)
                target[Gain.FF_RIGHT] = pairValue(anc[1], false)
            }
            if (trans != null) {
                target[Gain.TRANS_LEFT] = pairValue(trans[0], true)
                target[Gain.TRANS_RIGHT] = pairValue(trans[1], true)
            }
            writeVerified(target)
            return readProfileGains()
        }

        fun readProfileGains() = IntArray(profile.size) { readGain(profile[it]).toBits() }

        fun applyProfileGains(bits: IntArray) {
            requireControlProfile()
            if (bits.size != profile.size) throw Failure(Fault.INCOMPLETE_PROFILE)
            val target = EnumMap<Gain, Float>(Gain::class.java)
            for ((index, gain) in profile.withIndex()) {
                val value = Float.fromBits(bits[index])
                val maximum = if (index < 2) 10.0.pow(3.0 / 20).toFloat() else 1f
                if (!value.isFinite() || value !in 10.0.pow(-1.5).toFloat()..maximum) {
                    throw Failure(Fault.PROFILE_RANGE)
                }
                target[gain] = value
            }
            writeVerified(target)
        }

        fun restoreGains() {
            requireControlProfile()
            writeVerified(Gain.entries.associateWith { it.original })
        }

        private fun writeVerified(
            target: Map<Gain, Float>,
            before: Map<Gain, Float> = target.keys.associateWith(::readGain)
        ) {
            val changed = mutableListOf<Gain>()
            try {
                for ((gain, value) in target) {
                    if (value.toBits() == before.getValue(gain).toBits()) continue
                    changed.add(gain)
                    writeGain(gain, value)
                }
            } catch (error: IOException) {
                var recovered = true
                for (gain in changed.asReversed()) {
                    try {
                        writeGain(gain, before.getValue(gain))
                    } catch (restore: IOException) {
                        recovered = false
                        error.addSuppressed(restore)
                    }
                }
                throw Failure(if (recovered) Fault.RECOVERED else Fault.PARTIAL, error)
            }
        }

        private fun writeGain(gain: Gain, value: Float) {
            query(0x29, little(8).putInt(gain.id).putFloat(value).array())
            // Usually confirmed on the first reading. The last one still allows the original 120 ms.
            repeat(4) {
                try {
                    Thread.sleep(30)
                } catch (error: InterruptedException) {
                    Thread.currentThread().interrupt()
                    throw Failure(Fault.INTERRUPTED, error)
                }
                if (readGain(gain).toBits() == value.toBits()) return
            }
            throw Failure(Fault.GAIN_MISMATCH, gain)
        }

        /** Writes the current value again to prove that this unit accepts and confirms gain writes. */
        fun checkGainWrite() {
            requireControlProfile()
            writeGain(Gain.FF_LEFT, readGain(Gain.FF_LEFT))
        }

        /** Sends one of the commands known to only read. Returns the reply without the opcode. */
        fun probe(command: Int): ByteArray {
            require(command in READ_ONLY)
            return query(command).let { it.copyOfRange(1, it.size) }
        }

        fun readFilters(): List<List<Double>> = FilterResponse.decode(readFilterFile())

        fun readFilterFile(): ByteArray {
            requireControlProfile()
            query(0x3F, "123456".toByteArray(Charsets.US_ASCII))
            val header = query(0x34, little(4).putInt(0).array())
            if (header.size != 5 || ByteBuffer.wrap(header).order(ByteOrder.LITTLE_ENDIAN).getInt(1) != 496)
                throw Failure(Fault.FILTER_SIZE)
            val raw = ByteArray(496)
            for (offset in raw.indices step 200) {
                val n = minOf(200, raw.size-offset)
                val part = query(0x35, little(8).putInt(offset).putInt(n).array())
                if (part.size != n+1) throw Failure(Fault.FILTER_SIZE)
                part.copyInto(raw, offset, 1)
            }
            return raw
        }

        fun readFilterSize(): Long {
            requireControlProfile()
            val data = query(0x30)
            if (data.size != 5) throw Failure(Fault.FILTER_SIZE)
            return ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN).getInt(1).toLong() and 0xffffffffL
        }

        private fun query(command: Int, params: ByteArray = byteArrayOf()): ByteArray {
            val seq = sequence
            sequence = if (seq == 255) 1 else seq + 1
            val request = little(params.size + 9)
            request.putShort(0x55AA).put(seq.toByte()).put(0)
            request.putShort((1 + params.size).toShort()).put(command.toByte()).put(params)
            request.putShort(crc16(0, request.array(), request.position()).toShort())
            output.write(request.array())
            output.flush()

            val header = ByteArray(6)
            input.readFully(header)
            val fields = ByteBuffer.wrap(header).order(ByteOrder.LITTLE_ENDIAN)
            if (fields.getShort(0).toInt() != 0x55AA || (header[2].toInt() and 255) != seq) {
                throw Failure(Fault.HEADER)
            }
            val length = fields.getShort(4).toInt()
            if (length !in 1..256) throw Failure(Fault.LENGTH)
            val data = ByteArray(length)
            input.readFully(data)
            val received = input.readUnsignedByte() or (input.readUnsignedByte() shl 8)
            if (received != crc16(crc16(0, header), data)) throw Failure(Fault.CHECKSUM)
            val opcode = data[0].toInt() and 255
            if (opcode == 0xFE) {
                val detail = if (length > 1) String.format(Locale.ROOT, " (0x%02X)", data[1].toInt() and 255) else ""
                throw Failure(Fault.REJECTED, detail)
            }
            if (opcode != command) throw Failure(Fault.UNEXPECTED)
            return data
        }
    }
}
