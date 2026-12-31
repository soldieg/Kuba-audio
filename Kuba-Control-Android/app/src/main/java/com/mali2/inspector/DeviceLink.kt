package com.mali2.inspector

import android.Manifest
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothSocket
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import java.io.IOException
import java.util.concurrent.Executors

/** Short control sessions that work without the main screen: tile, reconnection and automatic profiles. */
internal object DeviceLink {
    private const val TIMEOUT_MS = 15_000L
    private val io = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    /** Last mode the earbuds confirmed to this app. Only touched on the main thread. */
    var lastMode: AncIdentity.Mode? = null
    var listener: (() -> Unit)? = null

    fun allowed(context: Context) = Build.VERSION.SDK_INT < 31 ||
        context.checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

    private fun outputs(context: Context): List<AudioDeviceInfo> =
        context.getSystemService(AudioManager::class.java).getDevices(AudioManager.GET_DEVICES_OUTPUTS).filter {
            it.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP && MainActivity.isMali2Name(it.productName?.toString())
        }

    fun connected(context: Context) = outputs(context).isNotEmpty()

    /** The Mali 2 that is currently an audio output, or null. */
    fun device(context: Context): BluetoothDevice? {
        if (!allowed(context)) return null
        val active = outputs(context).ifEmpty { return null }
        return try {
            val paired = context.getSystemService(BluetoothManager::class.java)?.adapter?.bondedDevices.orEmpty()
                .filter(MainActivity::isMali2)
            val known = if (Build.VERSION.SDK_INT < 28) null
            else paired.firstOrNull { device -> active.any { it.address == device.address } }
            known ?: paired.singleOrNull()
        } catch (denied: SecurityException) {
            null
        }
    }

    /** Runs [action] away from the main thread, trying twice. [done] is called on the main thread. */
    fun run(device: BluetoothDevice, action: (AncIdentity.Session) -> Unit, done: (Boolean) -> Unit) {
        io.execute {
            var ok = attempt(device, action)
            if (!ok) {
                Thread.sleep(1_500)
                ok = attempt(device, action)
            }
            main.post { done(ok) }
        }
    }

    private fun attempt(device: BluetoothDevice, action: (AncIdentity.Session) -> Unit): Boolean {
        var socket: BluetoothSocket? = null
        val timeout = Runnable { close(socket) }
        return try {
            socket = device.createRfcommSocketToServiceRecord(MainActivity.SPP_UUID)
            main.postDelayed(timeout, TIMEOUT_MS)
            socket.connect()
            action(AncIdentity.connect(socket.inputStream, socket.outputStream))
            true
        } catch (denied: SecurityException) {
            false
        } catch (error: IOException) {
            Log.w("DeviceLink", "Control session failed", error)
            false
        } finally {
            main.removeCallbacks(timeout)
            close(socket)
        }
    }

    private fun close(socket: BluetoothSocket?) {
        try {
            socket?.close()
        } catch (ignored: IOException) {
            // Already closed by the earbuds.
        }
    }

    fun setMode(context: Context, device: BluetoothDevice, mode: AncIdentity.Mode, done: (Boolean) -> Unit) =
        run(device, { it.setMode(mode) }) { ok ->
            if (ok) {
                SavedProfiles.rememberMode(context, device.address, mode)
                confirm(mode)
            }
            done(ok)
        }

    fun confirm(mode: AncIdentity.Mode?) {
        if (mode != null) lastMode = mode
        listener?.invoke()
    }
}
