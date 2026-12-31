package com.mali2.inspector

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import kotlin.math.PI
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin

/** Pulsed sine in one ear for the hearing test. Float samples keep very quiet tones clean. */
internal class ToneTest {
    companion object {
        const val RATE = 48_000
        private const val FADE = RATE / 50

        /** One second: 0.6 s of tone with soft edges, then silence. Interleaved stereo. */
        fun samples(hz: Double, ear: Int, db: Double): FloatArray {
            val level = 10.0.pow(db.coerceIn(-90.0, -20.0) / 20)
            val length = RATE * 6 / 10
            return FloatArray(RATE * 2).also { out ->
                for (i in 0 until length) {
                    val edge = min(1.0, min(i, length - i).toDouble() / FADE)
                    out[2 * i + ear] = (level * edge * sin(2 * PI * hz * i / RATE)).toFloat()
                }
            }
        }
    }

    private var track: AudioTrack? = null

    fun play(hz: Double, ear: Int, db: Double) {
        stop()
        val data = samples(hz, ear, db)
        val next = AudioTrack.Builder()
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build())
            .setAudioFormat(
                AudioFormat.Builder().setSampleRate(RATE).setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).build()
            )
            .setTransferMode(AudioTrack.MODE_STATIC).setBufferSizeInBytes(data.size * 4).build()
        track = next
        check(next.write(data, 0, data.size, AudioTrack.WRITE_BLOCKING) == data.size)
        next.setLoopPoints(0, RATE, -1)
        next.play()
    }

    fun stop() {
        track?.release()
        track = null
    }
}
