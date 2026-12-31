package com.mali2.inspector

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.media.*
import android.os.Handler
import android.os.Looper
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.Executors
import kotlin.math.*

internal object AudioReadings {
    fun level(x: Double) = 20 * log10(x.coerceAtLeast(0.00001))
    fun spectrum(pcm: ShortArray, count: Int, rate: Int): List<Double> {
        val n = min(4096, count)
        val window = DoubleArray(n) { i ->
            pcm[count-n+i] / 32768.0 * (0.5 - 0.5*cos(2*PI*i/n))
        }
        return listOf(63,125,250,500,1000,2000,4000,8000,16000).map { f ->
            if (2*f >= rate || n < 128) return@map -100.0
            val k = 2*cos(2*PI*f/rate)
            var a = 0.0
            var b = 0.0
            for (x in window) {
                val next = x + k*a - b
                b = a
                a = next
            }
            level(4*sqrt(max(0.0,a*a+b*b-k*a*b))/n)
        }
    }
}

internal class MicTest(private val activity: Activity, private val event: (JSONObject) -> Unit) {
    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    @Volatile private var version = 0
    private var clip: ShortArray? = null
    private var player: AudioTrack? = null
    private val rate = 44100

    var adaptive = false
        private set
    fun monitor(address: String, change: (AncIdentity.Mode) -> Unit) {
        clear()
        adaptive = true
        val id = version
        val gate = Ambient()
        event(JSONObject().put("state","ambient"))
        worker.execute {
            val result = try {
                monitorMali(activity, address, { version == id }) { sec, db ->
                    val time = android.os.SystemClock.elapsedRealtime()
                    main.post {
                        if (version == id && android.os.SystemClock.elapsedRealtime()-time < 1000) {
                            event(JSONObject().put("state","ambient").put("seconds",sec).put("rms",db))
                            gate.tick(db)?.let(change)
                        }
                    }
                }
                "ended"
            } catch (_: RuntimeException) { "noRoute" }
            main.post {
                if (version == id) {
                    adaptive = false
                    event(JSONObject().put("state", result))
                }
            }
        }
    }

    fun clear() {
        adaptive = false
        version++
        player?.release()
        player = null
        clip = null
        event(JSONObject().put("state","idle"))
    }
    fun close() {
        clear()
        worker.shutdownNow()
    }
    fun listen() {
        val audio = clip ?: return
        player?.release()
        player = null
        try {
            val track = AudioTrack.Builder()
                .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build())
                .setAudioFormat(AudioFormat.Builder().setSampleRate(rate)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_MONO).setEncoding(AudioFormat.ENCODING_PCM_16BIT).build())
                .setTransferMode(AudioTrack.MODE_STATIC).setBufferSizeInBytes(audio.size*2).build()
            player = track
            check(track.write(audio,0,audio.size) == audio.size)
            track.play()
        } catch (_: RuntimeException) { clear(); event(JSONObject().put("state","error")) }
    }

    /** Reports the room level heard by the phone's own microphone once per second, until [clear]. */
    fun level() {
        clear()
        val id = version
        event(JSONObject().put("state","level"))
        worker.execute {
            var source: AudioRecord? = null
            try {
                if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                    throw SecurityException()
                }
                val mono = AudioFormat.CHANNEL_IN_MONO
                val pcm = AudioFormat.ENCODING_PCM_16BIT
                val size = AudioRecord.getMinBufferSize(rate, mono, pcm)
                check(size > 0)
                val input = AudioRecord(MediaRecorder.AudioSource.MIC, rate, mono, pcm, max(size, 16384))
                source = input
                check(input.state == AudioRecord.STATE_INITIALIZED)
                activity.getSystemService(AudioManager::class.java).getDevices(AudioManager.GET_DEVICES_INPUTS)
                    .firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_MIC }?.let(input::setPreferredDevice)
                input.startRecording()
                val block = ShortArray(4410)
                var count = 0
                var sum = 0.0
                while (version == id) {
                    val n = input.read(block, 0, block.size)
                    check(n > 0)
                    for (i in 0 until n) sum += (block[i] / 32768.0).pow(2)
                    count += n
                    if (count < rate) continue
                    val rms = AudioReadings.level(sqrt(sum / count))
                    count = 0
                    sum = 0.0
                    main.post { if (version == id) event(JSONObject().put("state","level").put("rms",rms)) }
                }
            } catch (_: RuntimeException) {
                main.post { if (version == id) event(JSONObject().put("state","error")) }
            } finally {
                source?.release()
            }
        }
    }

    fun start() {
        clear()
        val id = version
        event(JSONObject().put("state","recording"))
        worker.execute {
            var source: AudioRecord? = null
            try {
                if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                    throw SecurityException()
                }
                val mono = AudioFormat.CHANNEL_IN_MONO
                val pcm = AudioFormat.ENCODING_PCM_16BIT
                val minSize = AudioRecord.getMinBufferSize(rate, mono, pcm)
                check(minSize > 0)
                if (version != id) return@execute
                val input = AudioRecord(MediaRecorder.AudioSource.MIC, rate, mono, pcm, max(minSize,16384))
                source = input
                check(input.state == AudioRecord.STATE_INITIALIZED)
                input.startRecording()
                check(input.recordingState == AudioRecord.RECORDSTATE_RECORDING)
                val samples = ShortArray(rate*5)
                var n = 0
                var peak = 0.0
                var sum = 0.0
                while (version == id && n < samples.size) {
                    val size = input.read(samples,n,min(4410,samples.size-n))
                    check(size > 0)
                    for (i in n until n+size) {
                        val v = samples[i] / 32768.0
                        peak = max(peak,abs(v))
                        sum += v*v
                    }
                    n += size
                    val done = n == samples.size
                    val data = JSONObject()
                        .put("state", if (done) "ready" else "recording")
                        .put("input",input.routedDevice?.productName?.toString().orEmpty())
                        .put("seconds",n.toDouble()/rate)
                        .put("rms",AudioReadings.level(sqrt(sum/n)))
                        .put("peak",AudioReadings.level(peak))
                        .put("bands",JSONArray(AudioReadings.spectrum(samples,n,rate)))
                    main.post {
                        if (version == id) {
                            if (done) clip = samples
                            event(data)
                        }
                    }
                }
            } catch (_: RuntimeException) {
                main.post { if (version == id) event(JSONObject().put("state","error")) }
            } finally {
                source?.release()
            }
        }
    }
}
