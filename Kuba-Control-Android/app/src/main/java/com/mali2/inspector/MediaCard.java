package com.mali2.inspector;

import android.media.AudioManager;
import android.os.Handler;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.function.Consumer;

final class MediaCard {
    private final AudioManager audio;
    private final Handler handler;
    private final Consumer<String> render;
    private String lastPayload;
    private final Runnable refresh = new Runnable() {
        @Override public void run() {
            update();
            handler.postDelayed(this, 1500);
        }
    };

    MediaCard(AudioManager audio, Handler handler, Consumer<String> render) {
        this.audio = audio;
        this.handler = handler;
        this.render = render;
    }

    void start() {
        stop();
        lastPayload = null;
        handler.post(refresh);
    }

    void stop() {
        handler.removeCallbacks(refresh);
    }

    boolean setVolume(int percent) {
        try {
            if (audio == null || audio.isVolumeFixed() || percent < 0 || percent > 100) return false;
            int maximum = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
            if (maximum <= 0) return false;
            audio.setStreamVolume(AudioManager.STREAM_MUSIC, Math.round(maximum * percent / 100f), 0);
            return true;
        } catch (RuntimeException denied) {
            return false;
        } finally {
            lastPayload = null;
            update();
        }
    }

    void update() {
        if (audio == null) return;
        try {
            JSONObject state = new JSONObject();
            int maximum = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
            if (maximum > 0) {
                state.put("volume", Math.round(audio.getStreamVolume(AudioManager.STREAM_MUSIC) * 100f / maximum));
            }
            state.put("fixed", audio.isVolumeFixed());
            state.put("playing", audio.isMusicActive());
            String payload = state.toString();
            if (!payload.equals(lastPayload)) {
                lastPayload = payload;
                render.accept(payload);
            }
        } catch (JSONException | RuntimeException ignored) { }
    }

}
