package com.mali2.inspector;

import android.Manifest;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.bluetooth.BluetoothA2dp;
import android.bluetooth.BluetoothDevice;
import android.bluetooth.BluetoothProfile;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;

public final class MaliConnectionReceiver extends BroadcastReceiver {
    private static final String CHANNEL = "mali_audio_connection";
    private static final int NOTICE_ID = 1;

    @Override
    public void onReceive(Context context, Intent intent) {
        if (!BluetoothA2dp.ACTION_CONNECTION_STATE_CHANGED.equals(intent.getAction())) return;
        if (intent.getIntExtra(BluetoothProfile.EXTRA_STATE, -1) != BluetoothProfile.STATE_CONNECTED ||
            intent.getIntExtra(BluetoothProfile.EXTRA_PREVIOUS_STATE, -1) == BluetoothProfile.STATE_CONNECTED) return;
        if (Build.VERSION.SDK_INT >= 33 &&
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return;
        BluetoothDevice device = Build.VERSION.SDK_INT >= 33
            ? intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE, BluetoothDevice.class)
            : intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE);
        if (device == null || !MainActivity.isMali2(device)) return;

        NotificationManager manager = context.getSystemService(NotificationManager.class);
        if (manager == null || !manager.areNotificationsEnabled()) return;
        NotificationChannel channel = new NotificationChannel(
            CHANNEL, "Conexão do Kuba Mali 2", NotificationManager.IMPORTANCE_HIGH);
        channel.setSound(null, null);
        manager.createNotificationChannel(channel);
        Intent openApp = new Intent(context, MainActivity.class)
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        PendingIntent open = PendingIntent.getActivity(context, 0, openApp, PendingIntent.FLAG_IMMUTABLE);
        manager.notify(NOTICE_ID, new Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_kuba_notification)
            .setContentTitle("Kuba Mali 2 conectado")
            .setContentIntent(open)
            .setAutoCancel(true)
            .setTimeoutAfter(8_000)
            .build());
    }
}
