package com.mali2.inspector

import android.media.*
import android.os.Build
import android.os.SystemClock
import kotlin.math.sqrt

internal class Ambient {
    private var high = 0
    private var low = 0
    fun tick(db: Double): AncIdentity.Mode? {
        high = if (db in -35.0..-3.0) high + 1 else 0
        low = if (db in -85.0..-50.0) low + 1 else 0
        val next = when {
            high >= 4 -> AncIdentity.Mode.ANC
            low >= 10 -> AncIdentity.Mode.NORMAL
            else -> return null
        }
        high = 0
        low = 0
        return next
    }
}

// Only accept the communication endpoint of the current paired Mali 2.
internal fun monitorMali(context: android.content.Context, address: String, active: () -> Boolean,
                         sample: (Int, Double) -> Unit) {
    if (Build.VERSION.SDK_INT < 31 || address.isBlank()) error("Bluetooth input unavailable")
    val manager = context.getSystemService(AudioManager::class.java)
    if (context.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) != android.content.pm.PackageManager.PERMISSION_GRANTED)
        throw SecurityException()
    fun matches(device: AudioDeviceInfo?) = device != null &&
        Build.VERSION.SDK_INT >= 31 && (device.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO || device.type == AudioDeviceInfo.TYPE_BLE_HEADSET) &&
        device.address.equals(address, true)
    val route = manager.availableCommunicationDevices.single { matches(it) }
    check(manager.mode == AudioManager.MODE_NORMAL && active())
    val rate = 16000
    val mono = AudioFormat.CHANNEL_IN_MONO
    val pcm = AudioFormat.ENCODING_PCM_16BIT
    val size = AudioRecord.getMinBufferSize(rate, mono, pcm)
    check(size > 0)
    val input = AudioRecord(MediaRecorder.AudioSource.VOICE_COMMUNICATION, rate, mono, pcm, maxOf(size, 8192))
    var selected = false
    val start = SystemClock.elapsedRealtime()
    try {
        check(input.state == AudioRecord.STATE_INITIALIZED)
        selected = manager.setCommunicationDevice(route)
        check(selected)
        while (active() && !matches(manager.communicationDevice) && SystemClock.elapsedRealtime()-start < 4500) {
            SystemClock.sleep(50)
        }
        check(active() && matches(manager.communicationDevice))
        val source = manager.getDevices(AudioManager.GET_DEVICES_INPUTS).single { matches(it) }
        check(input.setPreferredDevice(source))
        input.startRecording()
        val block = ShortArray(rate/10)
        var count = 0
        var power = 0.0
        var seconds = 0
        val deadline = SystemClock.elapsedRealtime()+60000
        while (active() && seconds < 60 && SystemClock.elapsedRealtime() < deadline) {
            val n = input.read(block,0,minOf(block.size,rate-count),AudioRecord.READ_NON_BLOCKING)
            check(n >= 0 && manager.mode == AudioManager.MODE_NORMAL && matches(manager.communicationDevice))
            if (n == 0) {
                SystemClock.sleep(20)
                continue
            }
            check(matches(input.routedDevice))
            for (i in 0 until n) {
                val x = block[i]/32768.0
                power += x*x
            }
            count += n
            if (count == rate) {
                sample(++seconds,AudioReadings.level(sqrt(power/rate)))
                power = 0.0
                count = 0
            }
        }
        check(!active() || seconds > 0)
    } finally {
        input.release()
        if (selected) manager.clearCommunicationDevice()
    }
}
