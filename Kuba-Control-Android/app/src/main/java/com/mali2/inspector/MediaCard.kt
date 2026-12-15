package com.mali2.inspector

import android.media.AudioManager
import android.os.Handler
import org.json.JSONObject
import java.util.function.Consumer

internal class MediaCard(
    private val audio: AudioManager?,
    private val handler: Handler,
    private val render: Consumer<String>
) {
    private var lastPayload: String? = null
    private val refresh = object : Runnable {
        override fun run() {
            update()
            handler.postDelayed(this, 1500L)
        }
    }

    fun start() {
        stop()
        lastPayload = null
        handler.post(refresh)
    }

    fun stop() {
        handler.removeCallbacks(refresh)
    }

    fun setVolume(percent: Int): Boolean {
        val manager = audio ?: return false
        return try {
            if (manager.isVolumeFixed || percent !in 0..100) return false
            val maximum = manager.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
            if (maximum <= 0) return false
            val level = Math.round(maximum * percent / 100f)
            manager.setStreamVolume(AudioManager.STREAM_MUSIC, level, 0)
            true
        } catch (denied: RuntimeException) {
            false
        } finally {
            lastPayload = null
            update()
        }
    }

    fun update() {
        val manager = audio ?: return
        val payload = try {
            val state = JSONObject()
            val maximum = manager.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
            if (maximum > 0) {
                val level = manager.getStreamVolume(AudioManager.STREAM_MUSIC)
                state.put("volume", Math.round(level * 100f / maximum))
            }
            state.put("fixed", manager.isVolumeFixed)
            state.put("playing", manager.isMusicActive)
            state.toString()
        } catch (unavailable: RuntimeException) {
            return
        }
        if (payload != lastPayload) {
            lastPayload = payload
            render.accept(payload)
        }
    }
}
